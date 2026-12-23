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
const MOST_TOLD: usize = 8;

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
    all.sort_by_cached_key(|one| (terms_of(store, one.holds), one.holds));
    all
}

/// How many terms `t` is built of.
fn terms_of<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> usize {
    let (mut seen, mut todo) = (HashSet::new(), vec![t]);
    while let Some(t) = todo.pop() {
        if seen.insert(t) {
            todo.extend(Store::<K>::parts(&store.get(t).node));
        }
    }
    seen.len()
}

/// Takes from `untold` what the next round tells: the first givens the
/// assignment breaks. Where it breaks none, those it does not value, and a
/// law is valued by no assignment. Where there is none of those either, or
/// no assignment was read, the first of what is left.
fn told_next<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &mut Vec<Untold>,
    model: Option<&Valuation>,
) -> Vec<Untold> {
    let (mut broken, mut unvalued) = (HashSet::new(), HashSet::new());
    if let Some(model) = model {
        let mut eval = Eval::new(store, model);
        for one in &*untold {
            if broken.len() == MOST_TOLD {
                break;
            }
            let value = match store.get(one.holds).node {
                Node::Forall(_) => None,
                _ => eval.of::<BoolS>(one.holds).ok(),
            };
            match value {
                Some(true) => {}
                Some(false) => {
                    broken.insert(one.holds);
                }
                None => {
                    unvalued.insert(one.holds);
                }
            }
        }
    }
    let mut next = if broken.is_empty() { unvalued } else { broken };
    if next.is_empty() {
        next = (untold.iter().take(MOST_TOLD))
            .map(|one| one.holds)
            .collect();
    }
    let (told, left) = (untold.drain(..)).partition(|one| next.contains(&one.holds));
    *untold = left;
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
            told.extend(told_next(engine.store, &mut untold, model.as_ref()));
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
