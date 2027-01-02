//! A list read off place by place.

use std::collections::HashSet;
use std::hash::Hash;

use super::keys::Keyed;
use super::said::{Reads, Said, number};
use super::{Part, ReadOff};
use crate::answer::{Defect, Unanswered};
use crate::linear::Linear;
use crate::store::head::{SeqOp, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::Sort;
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// Picks the list `part` place by place, where its length is stated: each place holds
    /// the first value stated of it with which what is said there holds. False where
    /// its length or no value of it is stated.
    pub(super) fn by_place(
        &mut self,
        part: Part,
        said: &[Said],
        deep: usize,
    ) -> Result<bool, Unanswered> {
        let Some((Keyed { of, keys, .. }, item)) = self.keyed(part.of)? else {
            return Ok(false);
        };
        let SortForm::Seq(sort) = self.store.sort(of).0 else {
            return Ok(false);
        };
        let length = self.store.seq_op(SeqOp::Length, &[of]);
        let length = length.map_err(|_| Defect::UNREAD)?;
        let Some(count) = self.count_of(of, length, said)? else {
            return Ok(false);
        };
        let at = self.local(Sort::INT);
        let value = self.named(item);
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut all = Vec::new();
        for one in said {
            let mut one = one.clone();
            // What is said of each member is said of what each place holds.
            let of_each = one.under.iter().position(|(_, set)| *set == Some(keys));
            if let Some(nth) = of_each {
                let (var, _) = one.under.remove(nth);
                let is_member = self.store.in_set(var, keys);
                let is_none = self.store.not(is_member);
                one.unless.retain(|part| *part != is_none);
                one = self.at(one, var, value)?;
            }
            one = self.at(one, length, count)?;
            if let Some(place) = self.one_place(&one, of, &mut reads) {
                let there = self.store.seq_built(sort, SeqOp::At, &[of, place]);
                one = self.at(one, there, value)?;
                let (mut puts, mut where_so) = (Vec::new(), Vec::new());
                self.matched(place, at, &mut one.under, &mut puts, &mut where_so)?;
                for so in where_so {
                    one.unless.push(self.store.not(so));
                }
                for (var, with) in puts {
                    one = self.at(one, var, with)?;
                }
            } else if of_each.is_none() {
                continue;
            }
            let mut parts = one.unless;
            parts.push(one.holds);
            let sets: Vec<TermId> = one.under.iter().filter_map(|(_, set)| *set).collect();
            let open = self.open.clone();
            let mut open = Reads::of(&open);
            if parts.iter().chain(&sets).all(|t| !open.is(self.store, *t)) {
                let holds = self.store.or(parts);
                all.extend(self.for_each(&one.under, holds));
            }
        }
        let (zero, no) = (self.store.int(0), self.store.konst(false));
        let (holds, held) = if all.is_empty() {
            (self.store.konst(true), None)
        } else {
            let mut holds = self.store.and(all);
            for is_past in [self.store.below(at, zero)?, self.store.at_most(count, at)?] {
                holds = self.store.subst(holds, is_past, no)?;
            }
            self.context.extend(number(self.store, at));
            let values = self.values((holds, value), deep)?;
            let held = self.first_met(value, holds, &values, None)?;
            self.context.pop();
            (holds, held)
        };
        let is_long = self.store.same(length, count)?;
        let is_none = self.store.below(count, zero)?;
        let is_long = self.store.or([is_none, is_long]);
        let Some(held) = held else {
            if self.store.truth_of(holds) != Some(true)
                || !self.reads_only_length(said, length, &mut reads)?
            {
                return Ok(false);
            }
            self.facts.push(is_long);
            return Ok(true);
        };
        self.facts.push(is_long);
        let last = self
            .store
            .linear(count)
            .plus(&Linear::constant(1.into()), (-1).into())?;
        let last = self.store.num(last);
        let set = self.store.set_sort(Sort::INT);
        let places = self.store.set_op(SetOp::range(set), &[zero, last]);
        let there = self.store.seq_built(sort, SeqOp::At, &[of, at]);
        let is_held = self.store.same(there, held)?;
        let each = self.store.every(places, at, is_held);
        self.facts.push(each);
        Ok(true)
    }

    fn reads_only_length(
        &mut self,
        said: &[Said],
        length: TermId,
        reads: &mut Reads<'_>,
    ) -> Result<bool, Unanswered> {
        let count_var = self.named(Sort::INT);
        for one in said {
            let r = self.at(one.clone(), length, count_var)?;
            let mut parts = r.unless;
            parts.push(r.holds);
            parts.extend(r.under.into_iter().filter_map(|(_, set)| set));
            if parts.iter().any(|t| reads.is(self.store, *t)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The count that what is said of the length of the list `of` alone says it is.
    fn count_of(
        &mut self,
        of: TermId,
        length: TermId,
        said: &[Said],
    ) -> Result<Option<TermId>, Unanswered> {
        let count = self.named(Sort::INT);
        let own = [of];
        let mut reads = Reads::of(&own);
        let mut all = Vec::new();
        for one in said {
            let one = self.at(one.clone(), length, count)?;
            if !reads.is(self.store, one.holds) {
                all.push(one);
            }
        }
        let around = self.open.clone();
        self.open.push(count);
        let mut found = None;
        if let Some(holds) = self.of_part(count, &all) {
            for one in self.beside(count, holds)? {
                // A bound of it is no count: with one more or one less it holds too.
                let mut is_count = true;
                for by in [1, -1] {
                    let by = Linear::constant(by.into());
                    let near = self.store.linear(one).plus(&by, 1.into())?;
                    let near = self.store.num(near);
                    let is_near = self.store.subst(holds, count, near)?;
                    is_count &= self.store.truth_of(is_near) == Some(false);
                }
                if is_count {
                    found = Some(one);
                    break;
                }
            }
        }
        self.open = around;
        Ok(found)
    }

    /// The one place that `said` reads the list `of` at, where it reads it no other way.
    fn one_place(&mut self, said: &Said, of: TermId, reads: &mut Reads<'_>) -> Option<TermId> {
        let mut found: Option<TermId> = None;
        let mut seen = HashSet::new();
        let mut todo = said.unless.clone();
        todo.push(said.holds);
        todo.extend(said.under.iter().filter_map(|(_, set)| *set));
        while let Some(t) = todo.pop() {
            if !reads.is(self.store, t) || !seen.insert(t) {
                continue;
            }
            let node = &self.store.get(t).node;
            if let Node::App(app) = node
                && let (Symbol::Seq(head), &[list, place]) = (app.head(), app.args())
                && head.op == SeqOp::At
                && list == of
            {
                if found.is_some_and(|found| found != place) || reads.is(self.store, place) {
                    return None;
                }
                found = Some(place);
                continue;
            }
            if t == of || self.store.hidden_pred(node).is_some() {
                return None;
            }
            todo.extend(Store::<K>::parts(node));
        }
        found
    }
}
