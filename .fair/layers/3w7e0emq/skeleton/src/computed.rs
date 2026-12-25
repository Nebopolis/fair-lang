//! Functions the caller computes. A model holds each application of one at
//! the value the caller gives at its arguments' values. Of a full
//! assignment the search compares each such application's row with that
//! value. Where the two differ it states that the arguments at those values
//! give it, an instance of the function's table, and the search runs again.
//! The check computes a stated value again before the search takes it. The
//! rounds one question states such facts of one function in are bounded,
//! and a question past them ends naming the function.
//!
//! An application with a held definition is compared the same way where
//! the question rests on it, and where the two differ its definition
//! enters.

use std::collections::HashMap;
use std::hash::Hash;

use crate::answer::{MOST_COMPUTED, Unanswered, Unknown, Unsettled};
use crate::axiom::{Axiom, ComputedFact};
use crate::model::{Row, Valuation};
use crate::store::sort::TermId;
use crate::store::sort::held::FnSym;
use crate::store::term::Store;
use crate::store::value::Value;

/// What computes the value of a function the caller computes, as the
/// engine holds its functions.
pub(crate) trait Computing {
    /// The value `f` gives at `args`, where the caller computes it.
    fn compute(&mut self, f: FnSym, args: &[Value]) -> Option<Value>;

    /// The question is searched again from the start: forget what was met
    /// computing for the search before.
    fn again(&mut self);
}

/// The functions the caller computes, through one question.
pub(crate) struct Computed<'c> {
    by: &'c mut dyn Computing,
    /// The rounds each function had facts stated in.
    rounds: HashMap<FnSym, usize>,
}

impl<'c> Computed<'c> {
    pub(crate) fn new(by: &'c mut dyn Computing) -> Computed<'c> {
        todo!()
    }

    /// The facts that rule out each application in the tree whose value in
    /// the model differs from what the caller computes at its arguments'
    /// values. A value no term writes out states nothing.
    ///
    /// # Errors
    /// A function had facts stated in more rounds than one question may
    /// take.
    pub(crate) fn differs<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        rows: Vec<Row>,
        model: &Valuation,
    ) -> Result<Vec<Axiom>, Unknown> {
        todo!()
    }

    /// The value the caller computes of `f` at `args`, each whole, where it
    /// computes one.
    pub(crate) fn value(&mut self, f: FnSym, args: &[Value]) -> Option<Value> {
        todo!()
    }

    /// What a question ends as that still stated computed values after the
    /// last round it may take: the function stated in the most rounds.
    pub(crate) fn most(&self) -> Unknown {
        todo!()
    }

    /// That each argument of a computed fact keeps the value it states the
    /// function at: what the search tries true first, so a model keeps
    /// its arguments and corrects the value.
    pub(crate) fn kept<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        fact: &Axiom,
    ) -> Result<Vec<TermId>, Unanswered> {
        todo!()
    }

    /// That each of `parts` keeps the value `args` gives it, where a term
    /// writes it out.
    pub(crate) fn kept_at<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        parts: &[TermId],
        args: &[Value],
    ) -> Result<Vec<TermId>, Unanswered> {
        todo!()
    }

    /// Whether the caller computes the value a fact of a computed function
    /// states, at the values it states it at. Every other fact checks.
    pub(crate) fn checks(&mut self, fact: &Axiom) -> bool {
        todo!()
    }
}
