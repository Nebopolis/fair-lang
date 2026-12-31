//! The statements that what is asked holds through, and which terms read a variable.

use std::collections::HashMap;
use std::hash::Hash;

use crate::answer::Unanswered;
use crate::engine::Engine;
use crate::store::handle::Term;
use crate::store::head::{Combine, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::TermId;
use crate::store::term::Store;

use super::ReadOff;

/// A binder what is said stands under: its variable and the set it is of, none
/// where what is said reads that set too.
pub(super) type Binder = (TermId, Option<TermId>);

/// One statement what is asked holds through.
#[derive(Clone)]
pub(super) struct Said {
    pub(super) under: Vec<Binder>,
    /// What it does not hold beside.
    pub(super) unless: Vec<TermId>,
    pub(super) holds: TermId,
}

/// What each term reads of a few variables.
pub(crate) struct Reads<'v> {
    pub(super) of: &'v [TermId],
    pub(super) known: HashMap<TermId, bool>,
}

impl<'v> Reads<'v> {
    pub(crate) fn of(of: &'v [TermId]) -> Reads<'v> {
        let known = HashMap::new();
        Reads { of, known }
    }

    /// Each term looked at so far that reads one of them.
    pub(crate) fn found(&self) -> impl Iterator<Item = TermId> + '_ {
        let known = self.known.iter();
        known.filter(|(_, reads)| **reads).map(|(t, _)| *t)
    }

    /// Whether `root` reads one of them.
    pub(crate) fn is<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, root: TermId) -> bool {
        let mut todo = vec![(root, false)];
        while let Some((t, parts_known)) = todo.pop() {
            if self.known.contains_key(&t) {
                continue;
            }
            if self.of.contains(&t) {
                self.known.insert(t, true);
                continue;
            }
            let node = &store.get(t).node;
            let mut parts = Store::<K>::parts(node);
            parts.extend(store.hidden_pred(node).map(|(_, pred)| pred));
            if !parts_known && !parts.is_empty() {
                todo.push((t, true));
                todo.extend(parts.into_iter().map(|part| (part, false)));
                continue;
            }
            let reads = parts.iter().any(|part| self.known.get(part) == Some(&true));
            self.known.insert(t, reads);
        }
        self.known.get(&root) == Some(&true)
    }
}

/// Which terms read one variable, each looked at once.
pub struct ReadsOf<'s> {
    of: Term<'s>,
    known: HashMap<TermId, bool>,
}

impl<'s> ReadsOf<'s> {
    /// What reads `of`. None where that is no variable.
    #[must_use]
    pub fn variable<K: Clone + Eq + Hash>(
        engine: &Engine<'s, K>,
        of: Term<'s>,
    ) -> Option<ReadsOf<'s>> {
        let is_variable = matches!(engine.store.get(of.id()).node, Node::Own(_));
        let known = HashMap::new();
        is_variable.then_some(ReadsOf { of, known })
    }

    /// Whether `term` reads it.
    pub fn reads<K: Clone + Eq + Hash>(&mut self, engine: &Engine<'s, K>, term: Term<'s>) -> bool {
        let of = [self.of.id()];
        let known = std::mem::take(&mut self.known);
        let mut reads = Reads { of: &of, known };
        let is_read = reads.is(engine.store, term.id());
        self.known = reads.known;
        is_read
    }
}

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// The statements `asked` holds through that read a part.
    pub(super) fn said(&mut self, asked: TermId) -> Vec<Said> {
        let open = self.open.clone();
        let mut reads = Reads::of(&open);
        let mut found = Vec::new();
        let mut todo = vec![Said {
            under: Vec::new(),
            unless: Vec::new(),
            holds: asked,
        }];
        while let Some(said) = todo.pop() {
            if !reads.is(self.store, said.holds) {
                if said.unless.iter().any(|t| reads.is(self.store, *t)) {
                    found.push(said);
                }
                continue;
            }
            let node = self.store.get(said.holds).node.clone();
            let beside = |holds| Said {
                holds,
                ..said.clone()
            };
            match &node {
                Node::And(and) => {
                    todo.extend(and.parts().iter().rev().map(|part| beside(*part)));
                }
                Node::Or(or) => {
                    let each = self.split(&said, or.parts(), &mut reads);
                    match each {
                        Some(each) => todo.extend(each),
                        None => found.push(said),
                    }
                }
                Node::Not(not) => match self.store.get(not.of()).node.clone() {
                    Node::Or(or) => {
                        for part in or.parts().iter().rev() {
                            let not = self.store.not(*part);
                            todo.push(beside(not));
                        }
                    }
                    Node::And(and) => {
                        let parts: Vec<TermId> = and
                            .parts()
                            .iter()
                            .map(|part| self.store.not(*part))
                            .collect();
                        match self.split(&said, &parts, &mut reads) {
                            Some(each) => todo.extend(each),
                            None => found.push(said),
                        }
                    }
                    _ => found.push(said),
                },
                Node::Every(every) => {
                    let mut inner = beside(every.body());
                    if reads.is(self.store, every.set()) {
                        let is_in = self.member_in(every.var(), every.set(), &mut reads);
                        inner.unless.push(self.store.not(is_in));
                    }
                    inner.under.push((every.var(), Some(every.set())));
                    todo.push(inner);
                }
                _ => found.push(said),
            }
        }
        found
    }

    /// The statements that the join of `parts` is, where one part alone reads what is
    /// open or where a truth picks one of two.
    fn split(&mut self, said: &Said, parts: &[TermId], reads: &mut Reads<'_>) -> Option<Vec<Said>> {
        let (open, rest): (Vec<TermId>, Vec<TermId>) =
            (parts.iter()).partition(|part| reads.is(self.store, **part));
        let mut unless = said.unless.clone();
        unless.extend(rest);
        match open.as_slice() {
            [holds] => Some(vec![Said {
                holds: *holds,
                unless,
                under: said.under.clone(),
            }]),
            [one, other] => {
                let (one, other) = (self.store.conjuncts(*one), self.store.conjuncts(*other));
                let pick = one.iter().copied().find(|part| {
                    !reads.is(self.store, *part) && {
                        let not = self.store.not(*part);
                        other.contains(&not)
                    }
                })?;
                let not = self.store.not(pick);
                let mut each = Vec::new();
                for (parts, taken, unless_it) in [(other, not, pick), (one, pick, not)] {
                    let rest = parts.into_iter().filter(|part| *part != taken);
                    let mut unless = unless.clone();
                    unless.push(unless_it);
                    each.push(Said {
                        holds: self.store.and(rest),
                        unless,
                        under: said.under.clone(),
                    });
                }
                Some(each)
            }
            _ => None,
        }
    }

    /// That `member` is in `set`, by the sets it is made of where those read what is
    /// open.
    pub(super) fn member_in(
        &mut self,
        member: TermId,
        set: TermId,
        reads: &mut Reads<'_>,
    ) -> TermId {
        let app = self
            .store
            .app(set)
            .map(|app| (app.head(), app.args().to_vec()));
        match app {
            Some((Symbol::Set(SetOp::Combined(how)), args)) if reads.is(self.store, set) => {
                let a = self.member_in(member, args[0], reads);
                let b = self.member_in(member, args[1], reads);
                match how {
                    Combine::Union => self.store.or([a, b]),
                    Combine::Inter => self.store.and([a, b]),
                    Combine::Without => {
                        let not = self.store.not(b);
                        self.store.and([a, not])
                    }
                }
            }
            _ => self.store.in_set(member, set),
        }
    }

    /// `holds` for each value of the binders `under`: none where one is of a set that
    /// is read off too.
    pub(super) fn for_each(&mut self, under: &[Binder], mut holds: TermId) -> Option<TermId> {
        for (var, set) in under.iter().rev() {
            holds = self.store.every((*set)?, *var, holds);
        }
        Some(holds)
    }

    /// All that is said of the part `of` and of no other.
    pub(super) fn of_part(&mut self, of: TermId, said: &[Said]) -> Option<TermId> {
        let others: Vec<TermId> = self.open.iter().copied().filter(|t| *t != of).collect();
        let own = [of];
        let (mut reads, mut beside) = (Reads::of(&own), Reads::of(&others));
        let mut all = Vec::new();
        for one in said {
            let mut parts = one.unless.clone();
            parts.push(one.holds);
            let sets = one.under.iter().filter_map(|(_, set)| *set);
            let is_other = (parts.iter().copied().chain(sets)).any(|t| beside.is(self.store, t));
            if is_other || !parts.iter().any(|t| reads.is(self.store, *t)) {
                continue;
            }
            let holds = self.store.or(parts);
            all.extend(self.for_each(&one.under, holds));
        }
        (!all.is_empty()).then(|| self.store.and(all))
    }

    /// Whether no variable that `t` reads is bound inside `within`, where it stands.
    pub(super) fn is_free_in(&self, t: TermId, within: TermId) -> bool {
        let outer = &self.store.get(within).free;
        self.store.get(t).free.iter().all(|own| outer.contains(own))
    }

    /// `said` with `with` in the place of `t`.
    pub(super) fn at(&mut self, said: Said, t: TermId, with: TermId) -> Result<Said, Unanswered> {
        let mut said = said;
        said.holds = self.store.subst(said.holds, t, with)?;
        for part in &mut said.unless {
            *part = self.store.subst(*part, t, with)?;
        }
        for set in said.under.iter_mut().filter_map(|(_, set)| set.as_mut()) {
            *set = self.store.subst(*set, t, with)?;
        }
        Ok(said)
    }
}
