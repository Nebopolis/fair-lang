//! What is asked of a variable, with each call that reads it put as a term that is said
//! to be beside it. What nothing states of the variable itself, as where a guard asks
//! how much a call of it gives, is then stated of it as far as the calls are said to be.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::hash::Hash;

use crate::answer::Unanswered;
use crate::model::{Eval, Model};
use crate::read_off::Reads;
use crate::store::head::Symbol;
use crate::store::node::Node;
use crate::store::sort::{BoolS, TermId};
use crate::store::term::Store;

use super::bounded;

/// `asked`, with each call that reads the variable `of` put as a term that `said`, or the
/// body of a call that the store holds back, sets beside it, one that has its value in
/// `model`.
pub(super) fn put_as_said<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    model: &Model<'_>,
    (of, mut asked): (TermId, TermId),
    said: &[TermId],
) -> Result<TermId, Unanswered> {
    let own = [of];
    let made = calls_in(store, of, asked);
    if made.is_empty() {
        return Ok(asked);
    }
    let mut said = said.to_vec();
    said.extend(bodies_of(store, of, made));
    let mut saying = Saying {
        store,
        model,
        reads: Reads::of(&own),
    };
    let mut beside = Vec::new();
    for (call, term) in saying.beside(said)? {
        let is_same = model.whole_value(store, call)? == model.whole_value(store, term)?;
        if is_same && !is_in(store, call, term) {
            beside.push((call, term));
        }
    }
    // A call that reads another is made after it. What is asked of a call is asked of the
    // variable only by a term that reads it, best with no further call.
    beside.sort_by_cached_key(|&(call, term)| {
        let is_open = !calls_in(store, of, term).is_empty();
        (Reverse(call), !is_in(store, of, term), is_open)
    });
    while let Some(&(call, term)) = beside.iter().find(|(call, _)| is_in(store, *call, asked)) {
        asked = store.subst(asked, call, term)?;
        beside.retain(|(other, term)| *other != call && !is_in(store, call, *term));
    }
    Ok(asked)
}

/// Whether `whole` is `part` or is built of it.
fn is_in<K: Clone + Eq + Hash>(store: &Store<K>, part: TermId, whole: TermId) -> bool {
    Reads::of(&[part]).is(store, whole)
}

/// Whether `t` is what a function gives, and no part of a data value.
fn is_made<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> bool {
    let Node::App(app) = &store.get(t).node else {
        return false;
    };
    matches!(app.head(), Symbol::Fn(f) if !store.reads_data(f))
}

/// Each call in `whole` that reads the variable `of`, in the order they were made.
fn calls_in<K: Clone + Eq + Hash>(store: &Store<K>, of: TermId, whole: TermId) -> Vec<TermId> {
    let own = [of];
    let mut reads = Reads::of(&own);
    reads.is(store, whole);
    let mut calls: Vec<TermId> = reads.found().filter(|t| is_made(store, *t)).collect();
    calls.sort_unstable();
    calls
}

/// The body of each of `calls`, and of each call one of them makes, that the store holds
/// back.
fn bodies_of<K: Clone + Eq + Hash>(
    store: &Store<K>,
    of: TermId,
    mut calls: Vec<TermId>,
) -> Vec<TermId> {
    let mut bodies = Vec::new();
    let mut seen = HashSet::new();
    while let Some(call) = calls.pop() {
        if seen.insert(call)
            && let Some(body) = store.held(call)
        {
            bodies.push(body);
            calls.extend(calls_in(store, of, body));
        }
    }
    bodies
}

/// What is said in a model of the calls that read a variable.
struct Saying<'a, 's, K> {
    store: &'a mut Store<K>,
    model: &'a Model<'s>,
    /// What reads the variable.
    reads: Reads<'a>,
}

impl<K: Clone + Eq + Hash> Saying<'_, '_, K> {
    /// Each call that what holds of `said` in the model sets a term beside, with the term:
    /// one that is the same, or a bound of it.
    fn beside(&mut self, said: Vec<TermId>) -> Result<Vec<(TermId, TermId)>, Unanswered> {
        let mut found = Vec::new();
        let mut todo = said;
        let mut seen = HashSet::new();
        while let Some(t) = todo.pop() {
            if !seen.insert(t) || !self.reads.is(self.store, t) {
                continue;
            }
            let ways = match &self.store.get(t).node {
                Node::And(and) => {
                    todo.extend(and.parts());
                    continue;
                }
                Node::Or(or) => or.parts().to_vec(),
                _ => vec![t],
            };
            let mut eval = Eval::new(self.store, self.model);
            let holding = |way: &TermId| eval.of::<BoolS>(*way) == Ok(true);
            let hold: Vec<TermId> = ways.iter().copied().filter(holding).collect();
            for &way in &hold {
                let (stated, is_so) = match &self.store.get(way).node {
                    Node::Not(not) => (not.of(), false),
                    _ => (way, true),
                };
                if self.is_call(stated) {
                    // Where another way holds too, nothing says what the call gives.
                    if hold.len() == 1 {
                        let others = ways.iter().copied().filter(|other| *other != way);
                        let mut term = self.store.or(others);
                        if is_so {
                            term = self.store.not(term);
                        }
                        found.push((stated, term));
                    }
                } else if is_so && matches!(self.store.get(way).node, Node::And(_) | Node::Or(_)) {
                    todo.push(way);
                } else {
                    self.beside_in(stated, is_so, &mut found)?;
                }
            }
        }
        Ok(found)
    }

    /// Each call that the one statement `stated` sets a term beside where it `is_so`, or
    /// where it is not.
    fn beside_in(
        &mut self,
        stated: TermId,
        is_so: bool,
        found: &mut Vec<(TermId, TermId)>,
    ) -> Result<(), Unanswered> {
        match self.store.get(stated).node.clone() {
            Node::Same(same) if is_so => {
                let (a, b) = same.sides();
                for (call, term) in [(a, b), (b, a)] {
                    if self.is_call(call) {
                        found.push((call, term));
                    }
                }
            }
            Node::AtMost(at_most) => {
                let sides = at_most.sides();
                let bound = if is_so { &sides.holds } else { &sides.fails };
                for (read, _) in bound.form().terms() {
                    if self.is_call(read.id)
                        && let Some((call, sum)) = bounded(bound, &|t| *t == read.id)?
                    {
                        found.push((call, self.store.num(sum)));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether `t` is a call that reads the variable.
    fn is_call(&mut self, t: TermId) -> bool {
        is_made(self.store, t) && self.reads.is(self.store, t)
    }
}
