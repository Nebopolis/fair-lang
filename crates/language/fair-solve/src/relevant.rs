//! What an assignment leaves open of the facts the search was given. Each
//! fact is a clause, and a literal of it is a leaf or a gate over others, so
//! a walk from the clauses finds the literal to decide next: one an unsettled
//! clause still needs. Where each clause is settled the assignment is a model
//! of them all, whatever it leaves unassigned, and the search decides no more.

use batsat::{Lit, Var, lbool};

/// What the walk reads of the search.
pub(crate) struct Assigned<'a> {
    pub(crate) value: &'a dyn Fn(Var) -> lbool,
    pub(crate) activity: &'a dyn Fn(Var) -> f64,
}

impl Assigned<'_> {
    /// Whether the literal holds, none where it is unassigned.
    fn holds(&self, lit: Lit) -> Option<bool> {
        let value = (self.value)(lit.var());
        (value != lbool::UNDEF).then(|| (value == lbool::TRUE) == lit.sign())
    }
}

/// The literals read for one unit of work.
const READS_A_WORK: u64 = 64;

/// A run of literals in [`Relevant::lits`].
#[derive(Clone, Copy)]
struct Span {
    from: usize,
    to: usize,
}

/// The clauses and gates of a question's tree, and which the assignment
/// settles.
#[derive(Default)]
pub(crate) struct Relevant {
    lits: Vec<Lit>,
    /// By variable, the literals it holds exactly where every one of does.
    gates: Vec<Option<Span>>,
    /// The question's own clauses, which are settled first, and the rest.
    asked: Vec<Span>,
    stated: Vec<Span>,
    /// How many clauses are known settled, those of `asked` first.
    done: usize,
    /// By variable, whether its gate is known settled.
    settled: Vec<bool>,
    /// The variables settled, in order.
    trail: Vec<Var>,
    /// `done` and the length of `trail` where each level began.
    levels: Vec<(usize, usize)>,
    /// The literals read and not yet counted as work.
    read: u64,
}

impl Relevant {
    fn span(&mut self, lits: &[Lit]) -> Span {
        let from = self.lits.len();
        self.lits.extend_from_slice(lits);
        Span {
            from,
            to: self.lits.len(),
        }
    }

    /// Notes that `gate`'s variable holds exactly where every one of `all`
    /// does.
    pub(crate) fn gate(&mut self, gate: Var, all: &[Lit]) {
        let span = self.span(all);
        let at = gate.idx() as usize;
        if self.gates.len() <= at {
            self.gates.resize(at + 1, None);
            self.settled.resize(at + 1, false);
        }
        self.gates[at] = Some(span);
    }

    /// Notes a literal the question itself holds.
    pub(crate) fn ask(&mut self, lit: Lit) {
        let span = self.span(&[lit]);
        self.asked.push(span);
        self.done = 0;
    }

    /// Notes a clause that holds of the question's terms.
    pub(crate) fn state(&mut self, clause: &[Lit]) {
        let span = self.span(clause);
        self.stated.push(span);
    }

    pub(crate) fn push(&mut self) {
        self.levels.push((self.done, self.trail.len()));
    }

    pub(crate) fn pop(&mut self, n: usize) {
        let keep = self.levels.len().saturating_sub(n);
        if let Some(&(done, trail)) = self.levels.get(keep) {
            self.done = self.done.min(done);
            for v in self.trail.drain(trail..) {
                if let Some(settled) = self.settled.get_mut(v.idx() as usize) {
                    *settled = false;
                }
            }
        }
        self.levels.truncate(keep);
    }

    /// The work of the walks since this was last asked.
    pub(crate) fn take_work(&mut self) -> u64 {
        let work = self.read / READS_A_WORK;
        self.read %= READS_A_WORK;
        work
    }

    /// The literal to decide next, none where each clause is settled.
    pub(crate) fn next(&mut self, now: &Assigned<'_>) -> Option<Lit> {
        loop {
            let clause = match self.done.checked_sub(self.asked.len()) {
                None => self.asked.get(self.done),
                Some(at) => self.stated.get(at),
            };
            if let Some(open) = self.one(now, *clause?, true) {
                return Some(open);
            }
            self.done += 1;
        }
    }

    fn gate_of(&self, v: Var) -> Option<Span> {
        self.gates.get(v.idx() as usize).copied().flatten()
    }

    fn is_settled(&self, v: Var) -> bool {
        self.settled.get(v.idx() as usize).copied().unwrap_or(false)
    }

    /// What a span still needs for one of its literals to be settled at
    /// `as_is`, or at its negation: the first that is so, else the open one
    /// of the most activity.
    fn one(&mut self, now: &Assigned<'_>, span: Span, as_is: bool) -> Option<Lit> {
        let (mut held, mut open): (Option<Lit>, Option<Lit>) = (None, None);
        for at in span.from..span.to {
            let lit = self.lits[at];
            let lit = if as_is { lit } else { !lit };
            self.read += 1;
            match now.holds(lit) {
                Some(true) => {
                    if self.is_settled(lit.var()) || self.gate_of(lit.var()).is_none() {
                        return None;
                    }
                    held.get_or_insert(lit);
                }
                Some(false) => {}
                None => {
                    let activity = |lit: Lit| (now.activity)(lit.var());
                    if open.is_none_or(|had| activity(lit) > activity(had)) {
                        open = Some(lit);
                    }
                }
            }
        }
        held.or(open).and_then(|lit| self.need(now, lit))
    }

    /// What `lit` still needs to be settled true.
    fn need(&mut self, now: &Assigned<'_>, lit: Lit) -> Option<Lit> {
        self.read += 1;
        let holds = now.holds(lit);
        if holds == Some(false) || self.is_settled(lit.var()) {
            return None;
        }
        let Some(all) = self.gate_of(lit.var()) else {
            return holds.is_none().then_some(lit);
        };
        if lit.sign() {
            for at in all.from..all.to {
                if let Some(open) = self.need(now, self.lits[at]) {
                    return Some(open);
                }
            }
        } else if let Some(open) = self.one(now, all, false) {
            return Some(open);
        }
        if holds.is_some() {
            self.settled[lit.var().idx() as usize] = true;
            self.trail.push(lit.var());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::search::{Clauses, sat};
    use crate::theory::Budget;

    /// Four literals of their own.
    fn lits() -> [Lit; 4] {
        let mut sat = sat(Budget::full());
        std::array::from_fn(|_| sat.fresh())
    }

    /// What the walk decides next where `held` are true and the rest are
    /// unassigned, with the variable of the highest index the most active.
    fn next(relevant: &mut Relevant, held: &[Lit]) -> Option<Lit> {
        let held: HashMap<Var, bool> = held.iter().map(|l| (l.var(), l.sign())).collect();
        relevant.next(&Assigned {
            value: &|v| match held.get(&v) {
                Some(true) => lbool::TRUE,
                Some(false) => lbool::FALSE,
                None => lbool::UNDEF,
            },
            activity: &|v| f64::from(v.idx()),
        })
    }

    #[test]
    fn a_clause_that_holds_leaves_its_other_literals_undecided() {
        let [_, one, two, _] = lits();
        let mut relevant = Relevant::default();
        relevant.state(&[one, two]);
        assert_eq!(next(&mut relevant, &[]), Some(two));
        assert_eq!(next(&mut relevant, &[one]), None);
    }

    #[test]
    fn a_gate_that_holds_needs_each_part_and_one_that_fails_needs_one() {
        let [gate, one, two, _] = lits();
        let mut relevant = Relevant::default();
        relevant.gate(gate.var(), &[one, two]);
        relevant.ask(!gate);
        assert_eq!(next(&mut relevant, &[!gate]), Some(!two));
        assert_eq!(next(&mut relevant, &[!gate, !one]), None);

        let mut relevant = Relevant::default();
        relevant.gate(gate.var(), &[one, two]);
        relevant.ask(gate);
        assert_eq!(next(&mut relevant, &[gate, one]), Some(two));
        assert_eq!(next(&mut relevant, &[gate, one, two]), None);
    }

    #[test]
    fn what_a_level_settled_is_open_again_once_the_level_is_dropped() {
        let [gate, one, _, _] = lits();
        let mut relevant = Relevant::default();
        relevant.gate(gate.var(), &[one]);
        relevant.ask(gate);
        relevant.push();
        assert_eq!(next(&mut relevant, &[gate, one]), None);
        relevant.pop(1);
        assert_eq!(next(&mut relevant, &[gate]), Some(one));
    }
}
