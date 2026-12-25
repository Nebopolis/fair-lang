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
        todo!()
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
        todo!()
    }

    /// Notes that `gate`'s variable holds exactly where every one of `all`
    /// does.
    pub(crate) fn gate(&mut self, gate: Var, all: &[Lit]) {
        todo!()
    }

    /// Notes a literal the question itself holds.
    pub(crate) fn ask(&mut self, lit: Lit) {
        todo!()
    }

    /// Notes a clause that holds of the question's terms.
    pub(crate) fn state(&mut self, clause: &[Lit]) {
        todo!()
    }

    pub(crate) fn push(&mut self) {
        todo!()
    }

    pub(crate) fn pop(&mut self, n: usize) {
        todo!()
    }

    /// The work of the walks since this was last asked.
    pub(crate) fn take_work(&mut self) -> u64 {
        todo!()
    }

    /// The literal to decide next, none where each clause is settled.
    pub(crate) fn next(&mut self, now: &Assigned<'_>) -> Option<Lit> {
        todo!()
    }

    fn gate_of(&self, v: Var) -> Option<Span> {
        todo!()
    }

    fn is_settled(&self, v: Var) -> bool {
        todo!()
    }

    /// What a span still needs for one of its literals to be settled at
    /// `as_is`, or at its negation: the first that is so, else the open one
    /// of the most activity.
    fn one(&mut self, now: &Assigned<'_>, span: Span, as_is: bool) -> Option<Lit> {
        todo!()
    }

    /// What `lit` still needs to be settled true.
    fn need(&mut self, now: &Assigned<'_>, lit: Lit) -> Option<Lit> {
        todo!()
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
        todo!()
    }

    /// What the walk decides next where `held` are true and the rest are
    /// unassigned, with the variable of the highest index the most active.
    fn next(relevant: &mut Relevant, held: &[Lit]) -> Option<Lit> {
        todo!()
    }

    #[test]
    fn a_clause_that_holds_leaves_its_other_literals_undecided() {
        todo!()
    }

    #[test]
    fn a_gate_that_holds_needs_each_part_and_one_that_fails_needs_one() {
        todo!()
    }

    #[test]
    fn what_a_level_settled_is_open_again_once_the_level_is_dropped() {
        todo!()
    }
}
