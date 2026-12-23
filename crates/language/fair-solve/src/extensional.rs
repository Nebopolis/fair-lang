//! Extensionality, the one rule of the theories whose values are made of
//! parts: two terms of one sort whose parts a model gives alike are one
//! value. Each theory reads the parts its own way and meets its terms in
//! its own order; this pairs each term with the first of its sort and
//! parts, and ties each pair once.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::store::sort::TermId;
use crate::store::sort::held::Sort;

/// Two terms of one sort whose parts a model gives alike.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Alike(pub(crate) TermId, pub(crate) TermId);

/// The pairs a theory tied.
#[derive(Default)]
pub(crate) struct Extensional {
    tied: HashSet<Alike>,
}

/// The terms met against one model, by sort and parts.
pub(crate) struct Met<'t, P> {
    tied: &'t HashSet<Alike>,
    first: HashMap<(Sort, P), TermId>,
}

impl Extensional {
    /// A meeting of terms against one model.
    pub(crate) fn meet<P: Eq + Hash>(&self) -> Met<'_, P> {
        Met {
            tied: &self.tied,
            first: HashMap::new(),
        }
    }

    /// Notes the pair as tied, so it is met no more.
    pub(crate) fn tie(&mut self, alike: Alike) -> Alike {
        self.tied.insert(alike);
        alike
    }

    /// Pairs previously tied by extensionality.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = Alike> + '_ {
        self.tied.iter().copied()
    }
}

impl<P: Eq + Hash> Met<'_, P> {
    /// `t`, of `sort` and `parts`, with the first term met of them, where
    /// one was met before it and the two are not yet tied.
    pub(crate) fn alike(&mut self, t: TermId, sort: Sort, parts: P) -> Option<Alike> {
        match self.first.entry((sort, parts)) {
            Entry::Vacant(new) => {
                new.insert(t);
                None
            }
            Entry::Occupied(one) => {
                let (x, y) = (*one.get(), t);
                let alike = if x <= y { Alike(x, y) } else { Alike(y, x) };
                (!self.tied.contains(&alike)).then_some(alike)
            }
        }
    }
}
