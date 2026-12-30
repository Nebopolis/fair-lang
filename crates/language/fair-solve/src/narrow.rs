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
use crate::laws::is_met;
use crate::model::{Eval, Valuation};
use crate::store::node::Node;
use crate::store::sort::{BoolS, TermId};
use crate::store::term::{FewTold, Store, Telling};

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

/// The places in `untold` of the givens the model breaks, and of those it
/// does not value: a law is valued by no model, and what is said of every value of a
/// sort is not where it holds of the few that the model gives.
fn failing<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &[Untold],
    model: &Valuation,
) -> (Vec<usize>, Vec<usize>) {
    let (mut broken, mut unvalued) = (Vec::new(), Vec::new());
    let mut eval = Eval::new(store, model);
    for (at, one) in untold.iter().enumerate() {
        let value = match store.get(one.holds).node {
            Node::Forall(_) => None,
            _ => eval.of::<BoolS>(one.holds).ok(),
        };
        match value {
            Some(true) if !store.contains_universe(one.holds) => {}
            Some(false) => broken.push(at),
            Some(true) | None => unvalued.push(at),
        }
    }
    (broken, unvalued)
}

/// The places among `of` of the givens that read the fewest terms besides
/// `read`.
fn nearest<K: Clone + Eq + Hash>(
    store: &Store<K>,
    untold: &[Untold],
    of: impl IntoIterator<Item = usize>,
    read: &HashSet<TermId>,
) -> Vec<usize> {
    let mut ranked: Vec<(usize, usize)> = (of.into_iter())
        .filter_map(|at| {
            let new = cone(store, untold.get(at)?.holds).difference(read).count();
            Some((new, at))
        })
        .collect();
    ranked.sort_unstable();
    (ranked.into_iter().take(MOST_TOLD))
        .map(|(_, at)| at)
        .collect()
}

/// Tells each of `untold` that what is told turns on as it stands, so that it adds no
/// term to those `read`.
fn tell_what_is_read(untold: &mut Vec<Untold>, told: &mut Vec<Untold>, read: &HashSet<TermId>) {
    told.extend(untold.extract_if(.., |one| read.contains(&one.holds)));
}

/// The calls each of `untold` speaks of, but for those that say something of each
/// value of a type.
fn calls_of<K: Clone + Eq + Hash>(store: &Store<K>, untold: &[Untold]) -> HashSet<TermId> {
    (untold.iter())
        .filter(|one| !store.contains_universe(one.holds))
        .flat_map(|one| cone(store, one.holds))
        .filter(|&t| store.get(t).free.is_empty() && store.app(t).is_some())
        .collect()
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
        let (givens, goal, budget) = self.asked();
        let end = budget.remaining().saturating_sub(most);
        let mut untold = untold(engine.store, givens, goal);
        let mut told: Vec<Untold> = Vec::new();
        let mut read = cone(engine.store, goal);
        for at in (0..untold.len()).rev() {
            let leads = untold[at]
                .place
                .is_some_and(|at| self.leading.contains(&at));
            if leads {
                let one = untold.remove(at);
                read.extend(cone(engine.store, one.holds));
                told.push(one);
            }
        }
        let mut open: Option<Question<'s>> = None;
        loop {
            let left = budget.remaining().saturating_sub(end);
            if left == 0 {
                return None;
            }
            if engine.store.telling == Telling::AsFits {
                tell_what_is_read(&mut untold, &mut told, &read);
            }
            let round = if untold.is_empty() {
                left
            } else {
                left.min(ROUND_WORK)
            };
            let is_few = engine.store.telling == Telling::AsFits && !untold.is_empty();
            engine.store.few = is_few.then(|| FewTold {
                speak_of: calls_of(engine.store, &untold),
                wrong: Vec::new(),
            });
            let round = self.round(engine, computes, &mut open, (&told, round));
            let wrong = (engine.store.few.take()).map_or_default(|few| few.wrong);
            let (model, found) = match round {
                Ok(Answer::Proved(used)) => {
                    let place = |at: &usize| told.get(*at)?.place;
                    return Some(Answer::Proved(used.iter().filter_map(place).collect()));
                }
                Ok(Answer::Refuted(model)) => (Some(model), true),
                Ok(Answer::Unanswered(_)) | Err(_) => {
                    let last = open.take().and_then(|mut dropped| dropped.last_read());
                    (last, false)
                }
            };
            let (mut broken, unvalued) = match &model {
                Some(model) => failing(engine.store, &untold, model),
                None => (Vec::new(), Vec::new()),
            };
            let trails = |at: &usize| {
                let place = untold[*at].place;
                place.is_some_and(|at| self.trailing.contains(&at))
            };
            if !broken.iter().all(trails) {
                broken.retain(|at| !trails(at));
            }
            let of_wrong = |at: &usize| {
                let cone = cone(engine.store, untold[*at].holds);
                wrong.iter().any(|app| cone.contains(app))
            };
            let speaks: Vec<usize> = (0..untold.len()).filter(of_wrong).collect();
            let mut next = if !speaks.is_empty() {
                nearest(engine.store, &untold, speaks, &read)
            } else if !broken.is_empty() {
                nearest(engine.store, &untold, broken, &read)
            } else if !unvalued.is_empty() {
                let met: Vec<usize> = (unvalued.iter().copied())
                    .filter(|&at| is_few && is_met(engine.store, untold[at].holds, &read))
                    .collect();
                if met.is_empty() {
                    unvalued
                } else {
                    nearest(engine.store, &untold, met, &read)
                }
            } else if found && !is_few {
                return model.map(Answer::Refuted);
            } else {
                nearest(engine.store, &untold, 0..untold.len(), &read)
            };
            if next.is_empty() {
                return None;
            }
            next.sort_unstable();
            for at in next.into_iter().rev() {
                let one = untold.remove(at);
                read.extend(cone(engine.store, one.holds));
                told.push(one);
            }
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
