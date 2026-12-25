//! Finite maps: a map is its keys and the value it holds under each. Its
//! keys are a set of the collections, and what it holds under a key is an
//! application under equality, so one map holds one value under one key.
//! A model gives each class of maps the keys the search holds in a set of
//! keys of the class, and under each the value a `get` of the class reads
//! there. Two classes with one value are ruled out by a key in the keys of
//! one alone, or under which the two hold two values.

use std::collections::{BTreeMap, HashSet};
use std::hash::Hash;

use crate::answer::{Checked, Defect, Limit, Unanswered, Unknown};
use crate::axiom::Axiom;
use crate::extensional::{Alike, Extensional};
use crate::model::{Reader, Valuation};
use crate::store::head::{MapOp, Symbol};
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;
use crate::store::value::Value;
use crate::theory::{Enters, Reads, Refines};

/// The maps in the tree.
#[derive(Default)]
pub(crate) struct Maps {
    /// Each map term in the tree.
    terms: Vec<TermId>,
    /// Each set of a map's keys in the tree.
    keys: Vec<TermId>,
    /// Each value under a key in the tree.
    gets: Vec<TermId>,
    /// Each empty map in the tree.
    empty: Vec<TermId>,
    tied: Extensional,
    /// Each map stated to have no key where it is an empty map.
    bare: HashSet<(TermId, TermId)>,
}

/// What a model holds otherwise than the maps do.
pub(crate) enum Differs {
    /// Two maps it holds in two classes with one value.
    Alike(Alike),
    /// A map it gives a key, which it holds one with an empty map.
    Keyed { map: TermId, empty: TermId },
}

impl Enters for Maps {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

impl Maps {
    /// What the class of the map `t` holds in the model.
    fn view<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Result<BTreeMap<Value, Value>, Unanswered> {
        todo!()
    }
}

/// A class of maps values a map.
impl Reads for Maps {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

impl Refines for Maps {
    type Differs = Differs;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    /// Each map with a key that is an empty map, and two maps the model
    /// holds in two classes with one value.
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        _: &Valuation,
    ) -> Result<Vec<Differs>, Unanswered> {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}
