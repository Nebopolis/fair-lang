//! A question asked of few of its givens. A search spends its work on every
//! given it holds, and a proof rests on few of them. So a question its first
//! search does not answer is asked again of none, and each assignment that
//! search ends with, a model or not, names the givens it breaks, which are
//! told before the next round. A proof from some of the givens is one from
//! all. Where every given is told, the question is the one first asked.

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
const MOST_TOLD: usize = 2;

/// The most work one round spends while givens are left to tell.
pub(crate) const ROUND_WORK: u64 = 1_000_000;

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
    let mut all: Vec<Untold> = (givens.iter().enumerate())
        .map(|(at, &holds)| Untold {
            place: Some(at),
            holds,
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut todo: Vec<TermId> = givens.iter().copied().chain([goal]).collect();
    while let Some(t) = todo.pop() {
        if !seen.insert(t) {
            continue;
        }
        todo.extend(Store::<K>::parts(&store.get(t).node));
        if let Some(defines) = store.held(t) {
            todo.push(defines);
            all.push(Untold {
                place: None,
                holds: defines,
            });
        }
    }
    all
}

/// The terms `t` is built of, itself among them.
fn cone<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> HashSet<TermId> {
    let (mut seen, mut todo) = (HashSet::new(), vec![t]);
    while let Some(t) = todo.pop() {
        if seen.insert(t) {
            todo.extend(Store::<K>::parts(&store.get(t).node));
        }
    }
    seen
}

/// Takes from `untold` what the next round tells: of the givens the
/// assignment breaks, those that read the fewest terms besides `read`, which
/// grows by theirs. Where it breaks none, of those it does not value, and a
/// law is valued by no assignment. Where there is none of those either, or
/// no assignment was read, of all that is left.
fn told_next<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &mut Vec<Untold>,
    model: Option<&Valuation>,
    read: &mut HashSet<TermId>,
) -> Vec<Untold> {
    let (mut broken, mut unvalued) = (Vec::new(), Vec::new());
    if let Some(model) = model {
        let mut eval = Eval::new(store, model);
        for (at, one) in untold.iter().enumerate() {
            let value = match store.get(one.holds).node {
                Node::Forall(_) => None,
                _ => eval.of::<BoolS>(one.holds).ok(),
            };
            match value {
                Some(true) => {}
                Some(false) => broken.push(at),
                None => unvalued.push(at),
            }
        }
    }
    let of = if !broken.is_empty() {
        broken
    } else if !unvalued.is_empty() {
        unvalued
    } else {
        (0..untold.len()).collect()
    };
    let mut ranked: Vec<(usize, usize)> = (of.into_iter())
        .map(|at| {
            let new = cone(store, untold[at].holds).difference(read).count();
            (new, at)
        })
        .collect();
    ranked.sort_unstable();
    let mut next: Vec<usize> = (ranked.into_iter().take(MOST_TOLD))
        .map(|(_, at)| at)
        .collect();
    next.sort_unstable();
    let mut told = Vec::with_capacity(next.len());
    for at in next.into_iter().rev() {
        let one = untold.remove(at);
        read.extend(cone(store, one.holds));
        told.push(one);
    }
    told
}

impl<'s> Question<'s> {
    /// The places of the givens the goal is proved from, asked of few of
    /// them for at most `most` of the question's work. None where the rounds
    /// end with no proof: a model of some givens refutes nothing.
    ///
    /// The search goes on from one round to the next, but for a round that
    /// ends unanswered, whose search is dropped.
    pub(crate) fn proved_from_few<K: Clone + Eq + Hash>(
        &self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        most: u64,
    ) -> Option<Vec<usize>> {
        let (givens, goal, budget) = self.asked();
        let end = budget.remaining().saturating_sub(most);
        let mut untold = untold(engine.store, givens, goal);
        let mut told: Vec<Untold> = Vec::new();
        let mut read = cone(engine.store, goal);
        let mut open: Option<Question<'s>> = None;
        loop {
            let left = budget.remaining().saturating_sub(end);
            if left == 0 {
                return None;
            }
            let round = if untold.is_empty() {
                left
            } else {
                left.min(ROUND_WORK)
            };
            let model = match self.round(engine, computes, &mut open, (&told, round)) {
                Ok(Answer::Proved(used)) => {
                    let place = |at: &usize| told.get(*at)?.place;
                    return Some(used.iter().filter_map(place).collect());
                }
                Ok(Answer::Refuted(model)) => Some(model),
                Ok(Answer::Unanswered(_)) | Err(_) => {
                    open.take().and_then(|mut dropped| dropped.last_read())
                }
            };
            if untold.is_empty() {
                return None;
            }
            told.extend(told_next(
                engine.store,
                &mut untold,
                model.as_ref(),
                &mut read,
            ));
        }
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
        let holds: Vec<TermId> = told.iter().map(|one| one.holds).collect();
        let question = match open {
            Some(question) => {
                let new = question.asked().0.len();
                question.push_givens(engine, holds.get(new..).unwrap_or_default())?;
                question
            }
            None => open.insert(self.over(engine, &holds, most)?),
        };
        question.check_budgeted(engine, computes, Some(most))
    }
}
