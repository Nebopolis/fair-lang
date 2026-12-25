//! The candidate at hand: which values it takes as one, and what it says of
//! the truths it rests on.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};

use batsat::{Lit, Var};
use fair_lang_base::Rational;

use crate::leaves::Groups;
use crate::numbers::{Base, Sums};
use crate::read::Reader;
use crate::truths::Stands;
use crate::values::{Form, Val};

/// How many parts deep in one another a value is told from others.
const NESTED: usize = 12;

/// How many truths deep in one another one is settled.
const SETTLED: usize = 256;

/// What the candidate at hand makes of what was read.
#[derive(Default)]
pub(crate) struct Candidate {
    pub(crate) groups: Groups,
    pub(crate) sums: Sums,
    /// The literals it rests on.
    pub(crate) rests: HashSet<Var>,
    /// For each collection it takes as one with another, the first of them.
    pub(crate) collections: Groups,
    /// What it makes of each truth asked about.
    pub(crate) settled: HashMap<Var, Option<bool>>,
    /// The tests by which it takes the values that were looked at.
    pub(crate) looked_at: RefCell<BTreeSet<Lit>>,
    /// The tokens written since the reading began.
    pub(crate) work: Cell<usize>,
}

/// One word of how a candidate shows a value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Token {
    Truth(bool),
    Arm(usize),
    Number(Base, Rational),
    /// A value only compared, by the first it is one with.
    Leaf(Val),
    /// A part nothing read.
    Unread,
    /// A part too deep to tell.
    Deep,
}

impl Reader<'_> {
    /// `values` as the candidate has them: two shown alike are one.
    pub(crate) fn shown(&self, values: &[Val]) -> Vec<Token> {
        todo!()
    }

    fn show(&self, value: Val, deep: usize, out: &mut Vec<Token>) {
        todo!()
    }

    /// `value`, past each choice the candidate makes.
    fn taken(&self, mut value: Val) -> Val {
        todo!()
    }

    /// The arm the candidate has `value` at, with the parts read of it there,
    /// where it is data.
    fn taken_parts(&self, value: Val) -> Option<(usize, Vec<Option<Val>>)> {
        todo!()
    }

    /// Whether the candidate takes `a` and `b` as one, none where they hold
    /// collections it was not asked to compare.
    pub(crate) fn is_one(&self, a: Val, b: Val) -> Option<bool> {
        todo!()
    }

    /// Whether what the candidate says of `lit` means anything: it rests on
    /// it, or the literal says all it stands for.
    fn is_meant(&self, lit: Lit) -> bool {
        todo!()
    }

    /// The first of each group of collections the candidate takes as one.
    pub(crate) fn collections(&self) -> Groups {
        todo!()
    }

    /// What the candidate makes of `lit`, none where it rests on a truth not
    /// read yet.
    pub(crate) fn settled(&mut self, lit: Lit) -> Option<bool> {
        todo!()
    }

    fn settled_in(&mut self, lit: Lit, deep: usize) -> Option<bool> {
        todo!()
    }

    fn settles(&mut self, var: Var, deep: usize) -> Option<bool> {
        todo!()
    }
}
