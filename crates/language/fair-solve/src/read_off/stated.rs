//! The terms that what is said states a part to be.

use std::collections::HashSet;
use std::hash::Hash;

use crate::answer::{Defect, Unanswered};
use crate::store::head::Symbol;
use crate::store::node::Node;
use crate::store::sort::held::{AnySort, Sort};
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;
use crate::termed::bounded;

use super::said::{Reads, Said};
use super::{Part, ReadOff};

/// The most terms stated beside one part that are read.
const STATED: usize = 4;

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// The term that what is said has the part `of` be: the one it is said to be whatever
    /// else, or of what is no collection and has no variants, the first stated with
    /// which what is said holds.
    pub(super) fn stated(
        &mut self,
        of: TermId,
        said: &[Said],
    ) -> Result<Option<TermId>, Unanswered> {
        let open = self.open.clone();
        let mut reads = Reads::of(&open);
        for one in said {
            if let (Node::Same(same), true, true) = (
                &self.store.get(one.holds).node,
                one.under.is_empty(),
                one.unless.is_empty(),
            ) {
                let (a, b) = same.sides();
                for (side, term) in [(a, b), (b, a)] {
                    if side == of && !reads.is(self.store, term) {
                        return Ok(Some(term));
                    }
                }
            }
        }
        let sort = self.store.sort(of);
        let is_made = match sort.0 {
            SortForm::Set(_) | SortForm::Map(_) => true,
            SortForm::Seq(seq) => self.store.element_of(seq) != Sort::CHAR,
            SortForm::Any(_) => self
                .store
                .data(sort)
                .is_some_and(|data| data.tag().is_some()),
            _ => false,
        };
        let Some(holds) = self.of_part(of, said).filter(|_| !is_made) else {
            return Ok(None);
        };
        if sort == Sort::BOOL {
            // Where false does not do, true does if anything does.
            let no = self.store.konst(false);
            let fails = self.store.subst(holds, of, no)?;
            return Ok(Some(self.store.not(fails)));
        }
        let beside = self.beside(of, holds)?;
        self.first_met(of, holds, &beside)
    }

    /// What `holds` has `of` be under a condition, where that is so, and else the first
    /// of `terms` with which `holds` does where `of` is it, the last where none is.
    pub(super) fn first_met(
        &mut self,
        of: TermId,
        holds: TermId,
        terms: &[TermId],
    ) -> Result<Option<TermId>, Unanswered> {
        let mut musts = self.musts(of, holds)?;
        let is_must = |term: &TermId| musts.iter().any(|(_, value)| value == term);
        let others: Vec<TermId> = terms.iter().copied().filter(|t| !is_must(t)).collect();
        let mut found = match others.last().copied() {
            Some(last) => last,
            None => match musts.pop() {
                Some((_, value)) => value,
                None => return Ok(None),
            },
        };
        for term in others.iter().rev().skip(1) {
            let met = self.store.subst(holds, of, *term)?;
            found = self.store.choice(met, *term, found);
        }
        for (is_so, value) in musts.into_iter().rev() {
            found = self.store.choice(is_so, value, found);
        }
        Ok(Some(found))
    }

    /// Each value that `holds` has `of` be, with the condition under which it does.
    fn musts(&mut self, of: TermId, holds: TermId) -> Result<Vec<(TermId, TermId)>, Unanswered> {
        let holds = self.store.read_made(holds)?;
        let around = self.open.clone();
        if !self.open.contains(&of) {
            self.open.push(of);
        }
        let said = self.said(holds);
        let open = std::mem::replace(&mut self.open, around);
        let (own, mut all) = ([of], Reads::of(&open));
        let mut reads = Reads::of(&own);
        let mut found: Vec<(TermId, TermId)> = Vec::new();
        for one in said {
            let Node::Same(same) = &self.store.get(one.holds).node else {
                continue;
            };
            let (a, b) = same.sides();
            if !one.under.is_empty() || one.unless.iter().any(|t| all.is(self.store, *t)) {
                continue;
            }
            let mut values = Vec::new();
            self.paired((of, a), b, &mut reads, &mut values)?;
            self.paired((of, b), a, &mut reads, &mut values)?;
            values.retain(|value| {
                let free = &self.store.get(*value).free;
                let is_closed = free.iter().all(|number| self.context.contains(number));
                let is_of = self.store.sort(*value) == self.store.sort(of);
                is_closed && is_of && !all.is(self.store, *value)
            });
            let Some(value) = values.first() else {
                continue;
            };
            let is_none = self.store.or(one.unless);
            let is_so = self.store.not(is_none);
            found.push((is_so, *value));
            if self.store.truth_of(is_so) == Some(true) {
                break;
            }
        }
        Ok(found)
    }

    /// The values that `holds` states of the variable `of`.
    pub(super) fn values(
        &mut self,
        (holds, of): (TermId, TermId),
        deep: usize,
    ) -> Result<Vec<TermId>, Unanswered> {
        let around = self.open.clone();
        self.open.push(of);
        let mut values = self.beside(of, holds)?;
        self.open = around;
        // A term that a truth is beside may be one part of what it is.
        if values.is_empty() || self.store.sort(of) == Sort::BOOL {
            values.clear();
            let part = Part { of, least: None };
            let made = self.settled((holds, of), vec![part], deep)?;
            values.extend(made.filter(|made| !values.contains(made)));
        }
        Ok(values)
    }

    /// The terms that `holds` sets beside `of`, which read no part that is open and no
    /// variable bound in `holds`.
    pub(super) fn beside(&mut self, of: TermId, holds: TermId) -> Result<Vec<TermId>, Unanswered> {
        self.beside_where(of, (holds, true))
    }

    /// The same, of what is to hold or to fail.
    fn beside_where(
        &mut self,
        of: TermId,
        (said, is_so): (TermId, bool),
    ) -> Result<Vec<TermId>, Unanswered> {
        let open = self.open.clone();
        let (own, mut all) = ([of], Reads::of(&open));
        let mut reads = Reads::of(&own);
        let mut found: Vec<TermId> = Vec::new();
        let mut seen = HashSet::new();
        // Each term with whether it is to hold.
        let mut todo = vec![(self.store.read_made(said)?, is_so)];
        while let Some((t, is_so)) = todo.pop() {
            if !seen.insert((t, is_so)) || !reads.is(self.store, t) {
                continue;
            }
            let node = self.store.get(t).node.clone();
            for term in self.set_beside(of, (&node, is_so), &mut reads)? {
                let is_closed =
                    (self.store.get(term).free.iter()).all(|number| self.context.contains(number));
                if is_closed && !all.is(self.store, term) && !found.contains(&term) {
                    found.push(term);
                }
            }
            let is_so = is_so != matches!(node, Node::Not(_));
            let parts = Store::<K>::parts(&node).into_iter().rev();
            todo.extend(parts.map(|part| (part, is_so)));
        }
        found.truncate(STATED);
        Ok(found)
    }

    /// The terms of its sort that `node` alone sets beside `of`, where it is to hold or to
    /// fail: what it is the same as, or a bound of it.
    pub(super) fn set_beside(
        &mut self,
        of: TermId,
        (node, is_so): (&Node, bool),
        reads: &mut Reads<'_>,
    ) -> Result<Vec<TermId>, Unanswered> {
        let mut found = Vec::new();
        match node {
            Node::Same(same) => {
                let (a, b) = same.sides();
                self.paired((of, a), b, reads, &mut found)?;
                self.paired((of, b), a, reads, &mut found)?;
            }
            Node::AtMost(at_most) => {
                let sides = at_most.sides();
                let bound = if is_so { &sides.holds } else { &sides.fails };
                if let Some((_, sum)) = bounded(bound, &|t| *t == of)? {
                    found.push(self.store.num(sum));
                }
            }
            _ => {}
        }
        let sort = self.store.sort(of);
        found.retain(|term| self.store.sort(*term) == sort);
        Ok(found)
    }

    /// What of `other` stands where `of` does in `side`, where the two are one.
    fn paired(
        &mut self,
        (of, side): (TermId, TermId),
        other: TermId,
        reads: &mut Reads<'_>,
        found: &mut Vec<TermId>,
    ) -> Result<(), Unanswered> {
        if side == of {
            found.push(other);
            return Ok(());
        }
        let made = self.store.app(side).and_then(|app| match app.head() {
            Symbol::Make(head) => Some((head.sort, head.place, app.args().to_vec())),
            _ => None,
        });
        let Some((sort, place, args)) = made else {
            return Ok(());
        };
        for (nth, arg) in args.into_iter().enumerate() {
            if reads.is(self.store, arg) {
                let field = self.field_of((sort, place, nth), other)?;
                self.paired((of, arg), field, reads, found)?;
            }
        }
        Ok(())
    }

    /// The field `nth` of `of` where it is of the variant at `place`.
    pub(super) fn field_of(
        &mut self,
        (sort, place, nth): (AnySort, usize, usize),
        of: TermId,
    ) -> Result<TermId, Unanswered> {
        if let Some(app) = self.store.app(of)
            && matches!(app.head(), Symbol::Make(head) if head.place == place)
        {
            return Ok(app.args()[nth]);
        }
        if let Node::Ite(ite) = &self.store.get(of).node {
            let [cond, then, other] = ite.parts();
            let is_other = |t: TermId| {
                let app = self.store.app(t);
                app.is_some_and(
                    |app| matches!(app.head(), Symbol::Make(head) if head.place != place),
                )
            };
            // Of another variant it is read at no place that counts.
            if is_other(then) {
                return self.field_of((sort, place, nth), other);
            }
            if is_other(other) {
                return self.field_of((sort, place, nth), then);
            }
            let then = self.field_of((sort, place, nth), then)?;
            let other = self.field_of((sort, place, nth), other)?;
            return Ok(self.store.choice(cond, then, other));
        }
        let data = self.store.data(self.store.sort(of)).ok_or(Defect::UNREAD)?;
        let read = data.variants().get(place).and_then(|reads| reads.get(nth));
        let read = *read.ok_or(Defect::UNREAD)?;
        self.apply(read, of)
    }
}
