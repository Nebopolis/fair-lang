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
        todo!()
    }

    fn stop(&self) -> bool {
        todo!()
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
        todo!()
    }

    /// The literals made and the clauses stated.
    pub(crate) const fn stated(&self) -> usize {
        todo!()
    }

    /// Those, and the solver's own steps.
    pub(crate) fn steps(&self) -> usize {
        todo!()
    }

    /// The literal that is always `holds`.
    pub(crate) fn always(&self, holds: bool) -> Lit {
        todo!()
    }

    /// A literal a candidate may take either way.
    pub(crate) fn open(&mut self) -> Lit {
        todo!()
    }

    /// Whether `lit` holds in every candidate, none where it depends.
    pub(crate) fn known(&self, lit: Lit) -> Option<bool> {
        todo!()
    }

    pub(crate) fn is_never(&self, lit: Lit) -> bool {
        todo!()
    }

    /// States that one of `clause` holds.
    pub(crate) fn state(&mut self, clause: &[Lit]) {
        todo!()
    }

    /// States that one of `clause` holds, which a candidate has to rest on.
    pub(crate) fn ask(&mut self, clause: Vec<Lit>) {
        todo!()
    }

    pub(crate) fn stands(&self, var: Var) -> Option<&Stands<'q>> {
        todo!()
    }

    pub(crate) fn stands_for(&mut self, var: Var, what: Stands<'q>) {
        todo!()
    }

    pub(crate) fn and(&mut self, a: Lit, b: Lit) -> Lit {
        todo!()
    }

    pub(crate) fn or(&mut self, a: Lit, b: Lit) -> Lit {
        todo!()
    }

    pub(crate) fn implies(&mut self, a: Lit, b: Lit) -> Lit {
        todo!()
    }

    pub(crate) fn iff(&mut self, a: Lit, b: Lit) -> Lit {
        todo!()
    }

    /// `then` where `test` holds, else `other`.
    pub(crate) fn either(&mut self, test: Lit, then: Lit, other: Lit) -> Lit {
        todo!()
    }

    pub(crate) fn all(&mut self, each: impl IntoIterator<Item = Lit>) -> Lit {
        todo!()
    }

    pub(crate) fn any(&mut self, each: impl IntoIterator<Item = Lit>) -> Lit {
        todo!()
    }

    /// Finds a candidate all that is stated holds in: whether there is one,
    /// none where that takes more than `left` steps.
    pub(crate) fn find(&mut self, left: usize) -> Option<bool> {
        todo!()
    }

    /// What the candidate says of `lit`, none where it was made since.
    pub(crate) fn said(&self, lit: Lit) -> Option<bool> {
        todo!()
    }

    /// What the candidate says of `lit` where that means anything: it `rests`
    /// on it, or every candidate says the same.
    pub(crate) fn meant(&self, lit: Lit, rests: &HashSet<Var>) -> Option<bool> {
        todo!()
    }

    /// Whether the candidate says `lit` holds.
    pub(crate) fn holds(&self, lit: Lit) -> bool {
        todo!()
    }

    /// What the candidate rests on: each of `also`, of each clause asked one
    /// literal that holds, and what each of those stands for in turn. What it
    /// says of any other literal means nothing.
    ///
    /// `fact` gives the literals the candidate takes a fact by: what it says
    /// of the values it was read at, or the value it fails of.
    pub(crate) fn rests_on(&self, also: &[Lit], fact: impl Fn(FactId) -> Vec<Lit>) -> HashSet<Var> {
        todo!()
    }

    /// Whether every candidate says the same of `lit`, which stands for
    /// nothing.
    fn is_plain(&self, lit: Lit) -> bool {
        todo!()
    }

    /// What a candidate that rests on whether `each` holds rests on: both,
    /// or one that fails, found already where it can be.
    fn rests_both(&self, var: Var, each: [Lit; 2], found: &HashSet<Var>, todo: &mut Vec<Lit>) {
        todo!()
    }
}

fn read(value: lbool) -> Option<bool> {
    todo!()
}
