//! The keys that a map or a set may hold: those the inputs reach.

use std::collections::HashSet;
use std::hash::Hash;

use crate::answer::{Defect, Unanswered};
use crate::store::head::{Combine, SeqOp, SetOp};
use crate::store::node::Node;
use crate::store::sort::held::{SetSort, Sort};
use crate::store::sort::{SortForm, Sorted, TermId};
use crate::store::term::Store;
use crate::termed::number;

use super::said::Reads;
use super::{DEEP, ReadOff};

/// The most keys of the inputs that a map or a set ranges over beside whole sets of them.
const REACH: usize = 24;

/// The keys of one sort that a map or a set may hold.
pub(super) struct Near {
    pub(super) key: Sort,
    pub(super) set: SetSort,
    /// Sets of them.
    pub(super) sets: Vec<TermId>,
    /// Some of them.
    pub(super) keys: Vec<TermId>,
    /// A key for each value of a few binders.
    pub(super) drawn: Vec<(TermId, Vec<(TermId, TermId)>)>,
}

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// A set of the keys of the sort that the inputs hold, and of those `holds` sets
    /// beside `at`: none where there are none.
    pub(super) fn reached(
        &mut self,
        holds: TermId,
        at: TermId,
        key: Sort,
    ) -> Result<Option<TermId>, Unanswered> {
        let mut near = Near {
            key,
            set: self.store.set_sort(key),
            sets: Vec::new(),
            keys: Vec::new(),
            drawn: Vec::new(),
        };
        let mut seen = HashSet::new();
        let mut todo: Vec<(TermId, Vec<(TermId, TermId)>)> = vec![(holds, Vec::new())];
        let own = [at];
        let mut reads = Reads::of(&own);
        while let Some((t, under)) = todo.pop() {
            if !seen.insert(t) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            if self.store.get(t).free.is_empty() && !matches!(node, Node::Constant(_)) {
                self.near_all(t, &mut near)?;
            }
            let mut inner = under.clone();
            match &node {
                Node::Every(every) => inner.push((every.var(), every.set())),
                Node::Same(same) => {
                    let (a, b) = same.sides();
                    let mut keys = Vec::new();
                    self.paired((at, a), b, &mut reads, &mut keys)?;
                    self.paired((at, b), a, &mut reads, &mut keys)?;
                    for key in keys {
                        self.near_key(key, &under, &mut near);
                    }
                }
                _ => {}
            }
            let parts = Store::<K>::parts(&node);
            todo.extend(parts.into_iter().map(|part| (part, inner.clone())));
        }
        // Where what is asked names none, all that the inputs hold of its type.
        if near.sets.is_empty() && near.keys.is_empty() && near.drawn.is_empty() {
            for input in self.inputs.clone() {
                self.near_in(input, &mut Vec::new(), DEEP, &mut near)?;
            }
        }
        Ok(self.union(near))
    }

    /// The set of all that `near` holds.
    fn union(&mut self, near: Near) -> Option<TermId> {
        let Near {
            set,
            mut sets,
            mut keys,
            drawn,
            ..
        } = near;
        if !drawn.is_empty() {
            let own = self.named(set.sort());
            for (key, under) in drawn.into_iter().take(REACH) {
                let mut holds = self.store.in_set(key, own);
                for (var, of) in under.into_iter().rev() {
                    holds = self.store.every(of, var, holds);
                }
                self.facts.push(holds);
            }
            sets.push(own);
        }
        keys.truncate(REACH);
        if !keys.is_empty() {
            sets.push(self.store.set_op(SetOp::listed(set), &keys));
        }
        let mut each = sets.into_iter();
        let mut all = each.next()?;
        for one in each {
            let union = SetOp::Combined(Combine::Union);
            all = self.store.set_op(union, &[all, one]);
        }
        Some(all)
    }

    /// Adds the collection `t` where it holds keys.
    fn near_all(&mut self, t: TermId, near: &mut Near) -> Result<(), Unanswered> {
        let set = match self.store.sort(t).0 {
            SortForm::Set(_) => t,
            SortForm::Seq(seq) if self.store.element_of(seq) == near.key => {
                let members = self.store.seq_op(SeqOp::Members(near.set), &[t]);
                members.map_err(|_| Defect::UNREAD)?
            }
            SortForm::Map(map) if self.store.entries_of(map).0 == near.key => {
                self.store.keys(map, t)
            }
            _ => return Ok(()),
        };
        let is_near = self.store.sort(set) == near.set.sort();
        if is_near && self.store.universe_of(set).is_none() && !near.sets.contains(&set) {
            near.sets.push(set);
        }
        Ok(())
    }

    /// Adds the key `term`, of each value of the binders it reads.
    fn near_key(&mut self, term: TermId, under: &[(TermId, TermId)], near: &mut Near) {
        let mut open: Vec<usize> = self.store.get(term).free.to_vec();
        let mut read = Vec::new();
        for (var, set) in under.iter().rev() {
            let own = number(self.store, *var);
            if own.is_some_and(|own| open.contains(&own)) {
                if self.store.universe_of(*set).is_some() {
                    return;
                }
                open.retain(|one| Some(*one) != own);
                open.extend(self.store.get(*set).free.iter().copied());
                read.push((*var, *set));
            }
        }
        read.reverse();
        if !open.is_empty() {
            return;
        }
        if read.is_empty() {
            if !near.keys.contains(&term) {
                near.keys.push(term);
            }
        } else if !near
            .drawn
            .iter()
            .any(|(one, of)| *one == term && *of == read)
        {
            near.drawn.push((term, read));
        }
    }

    /// Adds each key that a value of the type of `term` holds, at most `deep` down.
    fn near_in(
        &mut self,
        term: TermId,
        under: &mut Vec<(TermId, TermId)>,
        deep: usize,
        near: &mut Near,
    ) -> Result<(), Unanswered> {
        let sort = self.store.sort(term);
        if sort == near.key {
            self.near_key(term, under, near);
            return Ok(());
        }
        if deep == 0 || !self.may_hold(sort, near.key, deep) {
            return Ok(());
        }
        if self.store.get(term).free.is_empty() {
            self.near_all(term, near)?;
        }
        let set = match sort.0 {
            SortForm::Any(_) => {
                let data = self.store.data(sort).cloned();
                let reads = data.into_iter().flat_map(|data| data.variants().concat());
                for read in reads.collect::<Vec<_>>() {
                    let field = self.apply(read, term)?;
                    self.near_in(field, under, deep - 1, near)?;
                }
                return Ok(());
            }
            SortForm::Set(_) => term,
            SortForm::Seq(seq) => {
                let set = self.store.set_sort(self.store.element_of(seq));
                let members = self.store.seq_op(SeqOp::Members(set), &[term]);
                members.map_err(|_| Defect::UNREAD)?
            }
            SortForm::Map(map) => self.store.keys(map, term),
            _ => return Ok(()),
        };
        let member = self.store.member_sort(set).ok_or(Defect::UNREAD)?.1;
        let is_known = member == near.key && under.is_empty();
        let var = self.local(member);
        under.push((var, set));
        if !is_known {
            self.near_in(var, under, deep - 1, near)?;
        }
        if let SortForm::Map(map) = sort.0 {
            let value = self.store.get_at(map, term, var);
            let value = value.map_err(|_| Defect::UNREAD)?;
            self.near_in(value, under, deep - 1, near)?;
        }
        under.pop();
        Ok(())
    }

    /// Whether a value of the sort may hold one of `key`, at most `deep` down.
    fn may_hold(&self, sort: Sort, key: Sort, deep: usize) -> bool {
        if sort == key {
            return true;
        }
        let Some(deep) = deep.checked_sub(1) else {
            return false;
        };
        match sort.0 {
            SortForm::Any(_) => self.store.data(sort).is_some_and(|data| {
                let mut reads = data.variants().iter().flatten();
                reads.any(|read| self.may_hold(self.store.function(*read).result, key, deep))
            }),
            SortForm::Set(set) => self.may_hold(self.store.member_of(set), key, deep),
            SortForm::Seq(seq) => self.may_hold(self.store.element_of(seq), key, deep),
            SortForm::Map(map) => {
                let (of, value) = self.store.entries_of(map);
                self.may_hold(of, key, deep) || self.may_hold(value, key, deep)
            }
            _ => false,
        }
    }
}
