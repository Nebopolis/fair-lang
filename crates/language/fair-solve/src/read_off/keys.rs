//! A map, a set or the members of a list read off under each key.

use std::collections::HashSet;
use std::hash::Hash;

use super::said::{Binder, Reads, Said, number};
use super::{Part, ReadOff};
use crate::answer::{Defect, Unanswered};
use crate::store::head::{SeqOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::{MapSort, Sort};
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;
use crate::store::value::Value;

/// A collection that is read off by what is said of each key of it.
#[derive(Clone, Copy)]
pub(super) struct Keyed {
    pub(super) of: TermId,
    /// The set of its keys, or of what a list holds.
    pub(super) keys: TermId,
    pub(super) map: Option<MapSort>,
}

/// How a map or a set is read at one key.
#[derive(Clone, Copy)]
pub(super) struct Held {
    /// Whether the key is one of it.
    pub(super) is_key: TermId,
    /// What a map holds under it.
    pub(super) value: Option<TermId>,
}

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// The map or the set that holds under each key what is said of that key: the part's
    /// own variable where `is_part`, else a name.
    pub(super) fn by_member(
        &mut self,
        part: Part,
        (said, is_part): (&[Said], bool),
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some((read, key)) = self.keyed(part.of)? else {
            return Ok(None);
        };
        let (sort, map) = (self.store.sort(part.of), read.map);
        // What it holds under a key of another map is none of its own names.
        if !self.context.is_empty() {
            return Ok(None);
        }
        let at = self.local(key);
        let held = Held {
            is_key: self.named(Sort::BOOL),
            value: map.map(|map| self.named(self.store.entries_of(map).1)),
        };
        let stated = match self.of_part(part.of, said) {
            Some(holds) => Some((holds, self.candidates(part.of, holds)?)),
            None => None,
        };
        let stated = stated.filter(|(_, terms)| !terms.is_empty());
        let is_own = is_part && stated.is_none();
        // What is said of its keys alone is so of it as it is said.
        let (mut all, mut others, mut of_keys) = (Vec::new(), Vec::new(), Vec::new());
        let own = held.value;
        let mut of_value = Reads::of(own.as_slice());
        for one in said {
            let Some(there) = self.at_key(read, one, at, held)? else {
                continue;
            };
            all.push(there);
            if of_value.is(self.store, there) {
                continue;
            }
            match self.of_keys(read, one).filter(|_| is_own) {
                Some(said) => of_keys.push(said),
                None => others.push(there),
            }
        }
        if all.is_empty() {
            return self.stated_fallback(part.of, is_part, stated, Some(false));
        }
        let mut alone = all.clone();
        alone.retain(|there| !of_value.is(self.store, *there));
        let (holds, alone) = (self.store.and(all), self.store.and(alone));
        let (no, yes) = (self.store.konst(false), self.store.konst(true));
        let without = self.store.subst(holds, held.is_key, no)?;
        if self.store.truth_of(without) == Some(true) {
            // Nothing that is said has it hold a key.
            return self.stated_fallback(part.of, is_part, stated, Some(true));
        }
        let with = self.store.subst(holds, held.is_key, yes)?;
        let alone = self.store.subst(alone, held.is_key, yes)?;
        let mut value = None;
        if let Some(of) = held.value {
            self.context.extend(number(self.store, at));
            let values = self.values((with, of), deep)?;
            value = self.first_met(of, with, &values, None)?;
            self.context.pop();
            if value.is_none() && of_value.is(self.store, with) {
                return self.stated_fallback(part.of, is_part, stated, None);
            }
        }
        let Some(reach) = self.reached(holds, at, key)? else {
            return self.stated_fallback(part.of, is_part, stated, None);
        };
        let own = if is_own { part.of } else { self.named(sort) };
        let Some((Keyed { keys, .. }, _)) = self.keyed(own)? else {
            return self.stated_fallback(part.of, is_part, stated, None);
        };
        if let SortForm::Seq(_) = sort.0 {
            // A list may hold each member once.
            let length = self.store.seq_op(SeqOp::Length, &[own]);
            let size = self.store.size(keys);
            let is_once = self.store.same(length.map_err(|_| Defect::UNREAD)?, size)?;
            self.facts.push(is_once);
        }
        let is_key = self.store.in_set(at, keys);
        let mut there = vec![self.store.in_set(at, reach)];
        for one in others {
            there.push(self.store.subst(one, held.is_key, is_key)?);
        }
        if let (Some(value), Some(map)) = (value, map) {
            let under = self.store.get_at(map, own, at);
            let under = under.map_err(|_| Defect::UNREAD)?;
            there.push(self.store.same(under, value)?);
        }
        self.facts.extend(of_keys);
        let there = self.store.and(there);
        let each = self.store.every(keys, at, there);
        self.facts.push(each);
        // A key is left out where what is said lets it be, or keeps it out.
        let (none, fails) = (self.store.not(is_key), self.store.not(alone));
        let is_left_out = self.store.or([without, fails]);
        let is_left_out = self.store.iff(none, is_left_out);
        let each = self.store.every(reach, at, is_left_out);
        self.facts.push(each);
        let Some((holds, mut terms)) = stated else {
            return Ok(Some(own));
        };
        terms.push(own);
        self.first_of((part.of, is_part), holds, &terms)
    }

    fn stated_fallback(
        &mut self,
        of: TermId,
        is_part: bool,
        stated: Option<(TermId, Vec<TermId>)>,
        plain_mode: Option<bool>,
    ) -> Result<Option<TermId>, Unanswered> {
        let plain = plain_mode.and_then(|_| self.plain(of));
        let Some((holds, mut terms)) = stated else {
            if let Some(plain) = plain.filter(|_| plain_mode == Some(true)) {
                if is_part {
                    let eq = self.store.same(of, plain)?;
                    self.facts.push(eq);
                }
                return Ok(Some(plain));
            }
            return Ok(None);
        };
        if terms.len() < 2
            && !self.store.contains_universe(holds)
            && let Some(plain) = plain
            && !terms.contains(&plain)
        {
            let at = self.store.subst(holds, of, plain)?;
            let met = self.store.read_made(at)?;
            if plain_mode == Some(true) || self.store.truth_of(met) != Some(false) {
                terms.push(plain);
            }
        }
        self.first_of((of, is_part), holds, &terms)
    }

    /// The first of `terms` with which `holds` does, given as what the variable `of` is
    /// where it is a part of what is read off.
    fn first_of(
        &mut self,
        (of, is_part): (TermId, bool),
        holds: TermId,
        terms: &[TermId],
    ) -> Result<Option<TermId>, Unanswered> {
        let first = self.first_met(of, holds, terms, None)?;
        if let (true, Some(first)) = (is_part, first) {
            let is_first = self.store.same(of, first)?;
            self.facts.push(is_first);
        }
        Ok(first)
    }

    /// How the collection `of` is read by its keys, with the sort of those. None where
    /// it is none, or a text.
    pub(super) fn keyed(&mut self, of: TermId) -> Result<Option<(Keyed, Sort)>, Unanswered> {
        Ok(Some(match self.store.sort(of).0 {
            SortForm::Set(set) => {
                let (keys, map) = (of, None);
                (Keyed { of, keys, map }, self.store.member_of(set))
            }
            SortForm::Map(sort) => {
                let (keys, map) = (self.store.keys(sort, of), Some(sort));
                (Keyed { of, keys, map }, self.store.entries_of(sort).0)
            }
            SortForm::Seq(seq) if self.store.element_of(seq) != Sort::CHAR => {
                let member = self.store.element_of(seq);
                let set = self.store.set_sort(member);
                let keys = self.store.seq_op(SeqOp::Members(set), &[of]);
                let (keys, map) = (keys.map_err(|_| Defect::UNREAD)?, None);
                (Keyed { of, keys, map }, member)
            }
            _ => return Ok(None),
        }))
    }

    /// `said` as it is said, where it is said of each key of what is read.
    fn of_keys(&mut self, read: Keyed, said: &Said) -> Option<TermId> {
        let Keyed { of, keys, .. } = read;
        let (var, _) = *said.under.iter().find(|(_, set)| *set == Some(keys))?;
        let is_key = self.store.in_set(var, keys);
        let is_none = self.store.not(is_key);
        let mut parts = said.unless.clone();
        let count = parts.len();
        parts.retain(|part| *part != is_none);
        parts.push(said.holds);
        let holds = self.store.or(parts.iter().copied());
        let is_said = parts.len() == count && {
            let own = [of];
            let reads = Reads::of(&own).is(self.store, holds);
            !reads || self.one_key(holds, read) == Some(var)
        };
        if !is_said {
            return None;
        }
        self.for_each(&said.under, holds)
    }

    /// What `said` says of what the collection holds under `at`, where it reads it under
    /// one key alone.
    fn at_key(
        &mut self,
        read: Keyed,
        said: &Said,
        at: TermId,
        held: Held,
    ) -> Result<Option<TermId>, Unanswered> {
        let Keyed { of, keys, map } = read;
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut said = said.clone();
        // Two sets are one where they hold the same members.
        if let Node::Same(same) = &self.store.get(said.holds).node {
            let (a, b) = same.sides();
            if let Some((_, member)) = self.store.member_sort(a) {
                let var = self.local(member);
                let (a, b) = (
                    self.member_in(var, a, &mut reads),
                    self.member_in(var, b, &mut reads),
                );
                said.holds = self.store.iff(a, b);
                said.under.push((var, None));
            }
        }
        let mut parts = said.unless.clone();
        parts.push(said.holds);
        let holds = self.store.or(parts);
        let Some(key) = self.one_key(holds, read) else {
            return Ok(None);
        };
        let mut read = vec![(self.store.in_set(key, keys), held.is_key)];
        if let (Some(map), Some(value)) = (map, held.value) {
            let under = self.store.get_at(map, of, key);
            read.push((under.map_err(|_| Defect::UNREAD)?, value));
        }
        let (mut holds, mut under) = (holds, said.under);
        for (atom, with) in read {
            holds = self.store.subst(holds, atom, with)?;
            for set in under.iter_mut().filter_map(|(_, set)| set.as_mut()) {
                *set = self.store.subst(*set, atom, with)?;
            }
        }
        // A binder of the keys themselves is of what the statement says they are.
        for (_, set) in &mut under {
            *set = set.filter(|set| !reads.is(self.store, *set));
        }
        let (mut puts, mut where_so) = (Vec::new(), Vec::new());
        self.matched(key, at, &mut under, &mut puts, &mut where_so)?;
        let mut unless = Vec::with_capacity(where_so.len());
        for so in where_so {
            unless.push(self.store.not(so));
        }
        unless.push(holds);
        let mut holds = self.store.or(unless);
        for (var, with) in puts {
            holds = self.store.subst(holds, var, with)?;
            for (_, set) in &mut under {
                if let Some(set) = set {
                    *set = self.store.subst(*set, var, with)?;
                }
            }
        }
        let open = self.open.clone();
        let mut open = Reads::of(&open);
        let sets = under.iter().filter_map(|(_, set)| *set);
        if (sets.chain([holds])).any(|t| open.is(self.store, t)) {
            return Ok(None);
        }
        let free = &self.store.get(holds).free;
        if under.iter().any(|(var, set)| {
            set.is_none() && number(self.store, *var).is_some_and(|own| free.contains(&own))
        }) {
            return Ok(None);
        }
        under.retain(|(_, set)| set.is_some());
        Ok(self.for_each(&under, holds))
    }

    /// The one key that `holds` reads the collection at, where it reads it no other way.
    /// None where a variable bound inside `holds` says which key it is.
    fn one_key(&mut self, holds: TermId, read: Keyed) -> Option<TermId> {
        let Keyed { of, keys, .. } = read;
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut found: Option<TermId> = None;
        let mut seen = HashSet::new();
        let mut todo = vec![holds];
        while let Some(t) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert(t) {
                continue;
            }
            let node = &self.store.get(t).node;
            if let Node::App(app) = node
                && let &[a, b] = app.args()
            {
                let key = match app.head() {
                    Symbol::Member if b == keys => Some(a),
                    Symbol::Map(_) if a == of => Some(b),
                    _ => None,
                };
                if let Some(key) = key {
                    if found.is_some_and(|found| found != key) || reads.is(self.store, key) {
                        return None;
                    }
                    found = Some(key);
                    continue;
                }
            }
            if t == of || t == keys || self.store.hidden_pred(node).is_some() {
                return None;
            }
            todo.extend(Store::<K>::parts(node));
        }
        found.filter(|key| self.is_free_in(*key, holds))
    }

    /// What each variable of `under` is where `term` is `at`, and what else must be so
    /// for the two to be one.
    pub(super) fn matched(
        &mut self,
        term: TermId,
        at: TermId,
        under: &mut Vec<Binder>,
        puts: &mut Vec<(TermId, TermId)>,
        where_so: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        if let Some(nth) = under.iter().position(|(var, _)| *var == term) {
            let (var, set) = under.remove(nth);
            puts.push((var, at));
            if let Some(set) = set
                && self.store.universe_of(set).is_none()
            {
                where_so.push(self.store.in_set(at, set));
            }
            return Ok(());
        }
        let made = self.store.app(term).and_then(|app| match app.head() {
            Symbol::Make(head) => Some((head.sort, head.place, app.args().to_vec())),
            _ => None,
        });
        let data = self.store.data(self.store.sort(term)).cloned();
        let (Some((sort, place, args)), Some(data)) = (made, data) else {
            where_so.push(self.store.same(term, at)?);
            return Ok(());
        };
        if let Some((tag, value)) = data.tagged(place) {
            let tag = self.apply(tag, at)?;
            let is_it = match (value, self.store.sort(tag).0) {
                (Value::Bool(true), _) => tag,
                (Value::Bool(false), _) => self.store.not(tag),
                (Value::Fin(value), SortForm::Fin(fin)) => {
                    let value = fin.value(value).ok_or(Defect::UNREAD)?;
                    self.store.is(tag, value)
                }
                _ => return Err(Defect::UNREAD.into()),
            };
            where_so.push(is_it);
        }
        for (nth, arg) in args.into_iter().enumerate() {
            let field = self.field_of((sort, place, nth), at)?;
            self.matched(arg, field, under, puts, where_so)?;
        }
        Ok(())
    }
}
