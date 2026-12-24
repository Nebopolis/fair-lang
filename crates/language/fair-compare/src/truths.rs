//! What a candidate says is true: literals, the clauses that hold of them,
//! and what each literal stands for.

use std::collections::{HashMap, HashSet};

use batsat::{Callbacks, ClauseKind, Lit, Solver, SolverInterface, Var, lbool};

use crate::facts::FactId;
use crate::read::Later;

/// What a literal stands for.
#[derive(Clone)]
pub(crate) enum Stands<'q> {
    /// That both hold.
    Both(Lit, Lit),
    /// A term, which is read where a candidate rests on it.
    Later(Later<'q>),
    /// The same as this one.
    Same(Lit),
    /// What is said of every value.
    Fact(FactId),
}

/// How many steps ruling out one choice of the solver's takes.
const STEPS_A_CHOICE: usize = 4;

/// Counts the choices the solver rules out, and stops it at the most it may.
#[derive(Default)]
struct Choices {
    ruled_out: usize,
    most: usize,
}

impl Callbacks for Choices {
    fn on_new_clause(&mut self, _: &[Lit], kind: ClauseKind) {
        self.ruled_out += usize::from(kind != ClauseKind::Axiom);
    }

    fn stop(&self) -> bool {
        self.ruled_out >= self.most
    }
}

/// The literals of one reading and what holds of them.
pub(crate) struct Truths<'q> {
    solver: Solver<Choices>,
    yes: Lit,
    both: HashMap<(Lit, Lit), Lit>,
    stands: HashMap<Var, Stands<'q>>,
    /// The clauses the question itself asks to hold, and those that say what
    /// holds of equal values.
    asked: Vec<Vec<Lit>>,
    steps: usize,
}

impl<'q> Truths<'q> {
    pub(crate) fn new() -> Truths<'q> {
        let mut solver = Solver::<Choices>::default();
        let yes = Lit::new(solver.new_var_default(), true);
        solver.add_clause_reuse(&mut vec![yes]);
        Truths {
            solver,
            yes,
            both: HashMap::new(),
            stands: HashMap::new(),
            asked: Vec::new(),
            steps: 0,
        }
    }

    /// The literals made and the clauses stated.
    pub(crate) const fn stated(&self) -> usize {
        self.steps
    }

    /// Those, and the solver's own steps.
    pub(crate) fn steps(&self) -> usize {
        self.steps + self.solver.cb().ruled_out * STEPS_A_CHOICE
    }

    /// The literal that is always `holds`.
    pub(crate) fn always(&self, holds: bool) -> Lit {
        if holds { self.yes } else { !self.yes }
    }

    /// A literal a candidate may take either way.
    pub(crate) fn open(&mut self) -> Lit {
        self.steps += 1;
        Lit::new(self.solver.new_var_default(), true)
    }

    /// Whether `lit` holds in every candidate, none where it depends.
    pub(crate) fn known(&self, lit: Lit) -> Option<bool> {
        read(self.solver.value_lvl_0(lit))
    }

    pub(crate) fn is_never(&self, lit: Lit) -> bool {
        self.known(lit) == Some(false)
    }

    /// States that one of `clause` holds.
    pub(crate) fn state(&mut self, clause: &[Lit]) {
        self.steps += 1;
        self.solver.add_clause_reuse(&mut clause.to_vec());
    }

    /// States that one of `clause` holds, which a candidate has to rest on.
    pub(crate) fn ask(&mut self, clause: Vec<Lit>) {
        self.state(&clause);
        self.asked.push(clause);
    }

    pub(crate) fn stands(&self, var: Var) -> Option<&Stands<'q>> {
        self.stands.get(&var)
    }

    pub(crate) fn stands_for(&mut self, var: Var, what: Stands<'q>) {
        self.stands.insert(var, what);
    }

    pub(crate) fn and(&mut self, a: Lit, b: Lit) -> Lit {
        if a == b {
            return a;
        }
        if a == !b {
            return !self.yes;
        }
        match (self.known(a), self.known(b)) {
            (Some(false), _) | (_, Some(false)) => return !self.yes,
            (Some(true), _) => return b,
            (_, Some(true)) => return a,
            (None, None) => {}
        }
        let key = (a.min(b), a.max(b));
        if let Some(both) = self.both.get(&key) {
            return *both;
        }
        let both = self.open();
        self.state(&[!both, a]);
        self.state(&[!both, b]);
        self.state(&[both, !a, !b]);
        self.both.insert(key, both);
        self.stands_for(both.var(), Stands::Both(a, b));
        both
    }

    pub(crate) fn or(&mut self, a: Lit, b: Lit) -> Lit {
        !self.and(!a, !b)
    }

    pub(crate) fn implies(&mut self, a: Lit, b: Lit) -> Lit {
        self.or(!a, b)
    }

    pub(crate) fn iff(&mut self, a: Lit, b: Lit) -> Lit {
        let there = self.implies(a, b);
        let back = self.implies(b, a);
        self.and(there, back)
    }

    /// `then` where `test` holds, else `other`.
    pub(crate) fn either(&mut self, test: Lit, then: Lit, other: Lit) -> Lit {
        let taken = self.implies(test, then);
        let passed = self.or(test, other);
        self.and(taken, passed)
    }

    pub(crate) fn all(&mut self, each: impl IntoIterator<Item = Lit>) -> Lit {
        each.into_iter()
            .fold(self.yes, |all, one| self.and(all, one))
    }

    pub(crate) fn any(&mut self, each: impl IntoIterator<Item = Lit>) -> Lit {
        each.into_iter()
            .fold(!self.yes, |any, one| self.or(any, one))
    }

    /// Finds a candidate all that is stated holds in: whether there is one,
    /// none where that takes more than `left` steps.
    pub(crate) fn find(&mut self, left: usize) -> Option<bool> {
        let choices = self.solver.cb_mut();
        choices.most = choices.ruled_out + left / STEPS_A_CHOICE + 1;
        read(self.solver.solve_limited(&[]))
    }

    /// What the candidate says of `lit`, none where it was made since.
    pub(crate) fn said(&self, lit: Lit) -> Option<bool> {
        read(self.solver.value_lit(lit))
    }

    /// What the candidate says of `lit` where that means anything: it `rests`
    /// on it, or every candidate says the same.
    pub(crate) fn meant(&self, lit: Lit, rests: &HashSet<Var>) -> Option<bool> {
        let said = || self.said(lit).filter(|_| rests.contains(&lit.var()));
        self.known(lit).or_else(said)
    }

    /// Whether the candidate says `lit` holds.
    pub(crate) fn holds(&self, lit: Lit) -> bool {
        self.said(lit) == Some(true)
    }

    /// What the candidate rests on: each of `also`, of each clause asked one
    /// literal that holds, and what each of those stands for in turn. What it
    /// says of any other literal means nothing.
    ///
    /// `fact` gives the literals the candidate takes a fact by: what it says
    /// of the values it was read at, or the value it fails of.
    pub(crate) fn rests_on(&self, also: &[Lit], fact: impl Fn(FactId) -> Vec<Lit>) -> HashSet<Var> {
        let mut found = HashSet::new();
        let (sure, mut open): (Vec<_>, Vec<_>) =
            self.asked.iter().partition(|clause| clause.len() == 1);
        let mut todo: Vec<Lit> = sure.into_iter().flatten().chain(also).copied().collect();
        loop {
            while let Some(lit) = todo.pop() {
                let var = lit.var();
                if self.is_plain(lit) || !found.insert(var) {
                    continue;
                }
                match self.stands.get(&var) {
                    Some(Stands::Both(a, b)) => self.rests_both(var, [*a, *b], &found, &mut todo),
                    Some(Stands::Same(other)) => todo.push(*other),
                    Some(Stands::Fact(of)) => todo.extend(fact(*of)),
                    Some(Stands::Later(_)) | None => {}
                }
            }
            let Some(clause) = open.pop() else {
                return found;
            };
            let mut held = clause.iter().filter(|lit| self.holds(**lit));
            let met = |lit: &Lit| found.contains(&lit.var()) || self.is_plain(*lit);
            if !held.clone().any(met) {
                todo.extend(held.next());
            }
        }
    }

    /// Whether every candidate says the same of `lit`, which stands for
    /// nothing.
    fn is_plain(&self, lit: Lit) -> bool {
        self.known(lit).is_some() && !self.stands.contains_key(&lit.var())
    }

    /// What a candidate that rests on whether `each` holds rests on: both,
    /// or one that fails, found already where it can be.
    fn rests_both(&self, var: Var, each: [Lit; 2], found: &HashSet<Var>, todo: &mut Vec<Lit>) {
        if self.holds(Lit::new(var, true)) {
            todo.extend(each);
            return;
        }
        let fails = each.iter().filter(|lit| !self.holds(**lit));
        let has = |lit: &&Lit| found.contains(&lit.var());
        let is_light = |lit: &&Lit| {
            !matches!(
                self.stands.get(&lit.var()),
                Some(Stands::Later(_) | Stands::Fact(_))
            )
        };
        todo.extend(
            fails
                .clone()
                .find(has)
                .or_else(|| fails.clone().find(is_light))
                .or_else(|| fails.clone().next()),
        );
    }
}

fn read(value: lbool) -> Option<bool> {
    (value != lbool::UNDEF).then_some(value == lbool::TRUE)
}
