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
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if matches!(store.sort(t).0, SortForm::Map(_)) {
            self.terms.push(t);
        }
        if let Some(app) = store.app(t)
            && let Symbol::Map(head) = app.head()
        {
            match head.op {
                MapOp::Keys(_) => self.keys.push(t),
                MapOp::Get => self.gets.push(t),
                MapOp::Empty => self.empty.push(t),
            }
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(Vec::new())
    }
}

impl Maps {
    /// What the class of the map `t` holds in the model.
    fn view<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Result<BTreeMap<Value, Value>, Unanswered> {
        let store = held.store();
        let (_, _, value) = store.entry_sorts(t).ok_or(Defect::UNREAD)?;
        let class = held.class(t);
        let in_class = |m: TermId| m == t || (class.is_some() && held.class(m) == class);
        let read = |of: &TermId| {
            let args = store.app(*of)?.args();
            in_class(args[0]).then_some(args)
        };
        let keys = (self.keys.iter()).find(|k| read(k).is_some());
        let mut out = BTreeMap::new();
        for key in keys.map(|&k| held.members(k)).into_iter().flatten() {
            let mut under = Value::default(value);
            for get in &self.gets {
                if let Some(args) = read(get)
                    && held.held(args[1])? == key
                {
                    under = held.held(*get)?;
                    break;
                }
            }
            out.insert(key, under);
        }
        Ok(out)
    }
}

/// A class of maps values a map.
impl Reads for Maps {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        let SortForm::Map(_) = held.store().sort(t).0 else {
            return None;
        };
        Some(self.view(held, t).map(Value::Map))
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
        let (mut met, mut out) = (self.tied.meet(), Vec::new());
        for &keys in self.keys.iter().filter(|&&keys| held.reads().term(keys)) {
            let map = store.app(keys).ok_or(Defect::UNREAD)?.args()[0];
            let empty = (self.empty.iter()).find(|&&empty| held.one(map, empty));
            if let Some(&empty) = empty
                && !self.bare.contains(&(map, empty))
                && !held.members(keys).is_empty()
            {
                out.push(Differs::Keyed { map, empty });
            }
        }
        for &m in &self.terms {
            if held.reads().term(m)
                && let Some(alike) = met.alike(m, store.sort(m), self.view(held, m)?)
                && held.class(alike.0) != held.class(alike.1)
            {
                out.push(Differs::Alike(alike));
            }
        }
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        Ok(vec![match differs {
            Differs::Alike(alike) => {
                let Alike(a, b) = self.tied.tie(alike);
                Axiom::MapExtensional(a, b)
            }
            Differs::Keyed { map, empty } => {
                self.bare.insert((map, empty));
                Axiom::MapEmpty { map, empty }
            }
        }])
    }
}
