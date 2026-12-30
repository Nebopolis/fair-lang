//! How far a statement about every value has led from the terms it was first said of.
//!
//! An instance of a statement brings terms in, and the statement holds at those too. Each
//! is of one generation more than the deepest term the instance is said of.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::store::sort::TermId;
use crate::store::term::Store;

/// The generation of each term an instance brought in.
#[derive(Default)]
pub(crate) struct Generations(HashMap<TermId, usize>);

impl Generations {
    /// The generation of `t`: 0 where no instance brought it in.
    pub(crate) fn of(&self, t: TermId) -> usize {
        self.0.get(&t).copied().unwrap_or(0)
    }

    /// The deepest generation among `t` and the terms it is made of.
    pub(crate) fn deepest<K: Clone + Eq + Hash>(&self, store: &Store<K>, t: TermId) -> usize {
        let (mut seen, mut todo) = (HashSet::from([t]), vec![t]);
        let mut deepest = 0;
        while let Some(t) = todo.pop() {
            deepest = deepest.max(self.of(t));
            let parts = Store::<K>::parts(&store.get(t).node);
            todo.extend(parts.into_iter().filter(|&part| seen.insert(part)));
        }
        deepest
    }

    /// Notes each term of `holds` that none was noted of as of `generation`.
    pub(crate) fn bring<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        holds: TermId,
        generation: usize,
    ) {
        let mut todo = vec![holds];
        while let Some(t) = todo.pop() {
            if let Entry::Vacant(new) = self.0.entry(t) {
                new.insert(generation);
                todo.extend(Store::<K>::parts(&store.get(t).node));
            }
        }
    }
}
