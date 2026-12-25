//! Values that are only compared: which a candidate takes as one.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use batsat::Lit;

use crate::values::{SortId, Val};

/// The most clauses one candidate is ruled out by.
const CLAUSES: usize = 256;

/// The pairs of leaves compared, each with the literal that they are one.
#[derive(Default)]
pub(crate) struct Leaves {
    each: BTreeMap<SortId, Vec<(Val, Val, Lit)>>,
}

/// For each leaf a candidate takes as one with another, the first of them.
pub(crate) type Groups = HashMap<Val, Val>;

/// How each leaf of a group was come to: from this one, by this literal,
/// none for its first.
type Ways = HashMap<Val, Option<(Val, Lit)>>;

impl Leaves {
    pub(crate) fn compare(&mut self, sort: SortId, a: Val, b: Val, same: Lit) {
        todo!()
    }

    /// The groups of the candidate that says `said` of each literal, none of
    /// one it does not rest on.
    ///
    /// # Errors
    /// Clauses that hold of whatever is one, none of which the candidate
    /// meets: it takes two leaves of a group as two, or two that `is_written`
    /// as one.
    pub(crate) fn groups(
        &self,
        said: impl Fn(Lit) -> Option<bool>,
        is_written: impl Fn(Val) -> bool,
    ) -> Result<Groups, Vec<Vec<Lit>>> {
        todo!()
    }
}

/// That one of the literals by which `a` and `b` are in one group fails.
fn apart(ways: &Ways, a: Val, b: Val) -> Vec<Lit> {
    todo!()
}
