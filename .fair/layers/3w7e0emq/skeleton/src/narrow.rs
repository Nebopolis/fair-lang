//! A question asked of few of its givens. A search spends its work on every
//! given it holds, and a proof rests on few of them. So a question its first
//! search does not answer is asked again of none, and each assignment that
//! search ends with, a model or not, names the givens it breaks, which are
//! told before the next round. A proof from some of the givens is one from
//! all, and a model of some that holds the others is a model of all. Where
//! every given is told, the question is the one first asked.

use std::collections::{BTreeSet, HashSet};
use std::hash::Hash;

use crate::answer::{Answer, Unanswered};
use crate::computed::Computing;
use crate::engine::{Engine, Question};
use crate::model::{Eval, Valuation};
use crate::store::node::Node;
use crate::store::sort::{BoolS, TermId};
use crate::store::term::Store;

/// The most givens one round tells.
const MOST_TOLD: usize = 4;

/// The most work one round spends while givens are left to tell.
const ROUND_WORK: u64 = 1_000_000;

/// A given not told yet.
struct Untold {
    /// Its place among the question's givens, none for the definition of an
    /// application held out of the question.
    place: Option<usize>,
    holds: TermId,
}

/// The givens of a question and the held definitions its terms reach, those
/// of the fewest terms first.
fn untold<K: Clone + Eq + Hash>(store: &Store<K>, givens: &[TermId], goal: TermId) -> Vec<Untold> {
    todo!()
}

/// The terms `t` is built of, itself among them.
fn cone<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> HashSet<TermId> {
    todo!()
}

/// The places in `untold` of the givens the model breaks, and of those it
/// does not value: a law is valued by no model.
fn failing<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &[Untold],
    model: &Valuation,
) -> (Vec<usize>, Vec<usize>) {
    todo!()
}

/// The places among `of` of the givens that read the fewest terms besides
/// `read`.
fn nearest<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &[Untold],
    of: impl IntoIterator<Item = usize>,
    read: &HashSet<TermId>,
) -> Vec<usize> {
    todo!()
}

impl<'s> Question<'s> {
    /// The goal asked of few of the givens for at most `most` of the
    /// question's work: proved from those told, or refuted by a model of
    /// those told that holds each one untold. None where the rounds end with
    /// neither.
    ///
    /// The search goes on from one round to the next, but for a round that
    /// ends unanswered, whose search is dropped.
    pub(crate) fn asked_of_few<K: Clone + Eq + Hash>(
        &self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        most: u64,
    ) -> Option<Answer<Valuation>> {
        todo!()
    }

    /// One round: the goal asked of `told` for at most `most` work, in the
    /// search `open` where there is one.
    fn round<K: Clone + Eq + Hash>(
        &self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        open: &mut Option<Question<'s>>,
        (told, most): (&[Untold], u64),
    ) -> Result<Answer<Valuation>, Unanswered> {
        todo!()
    }
}
