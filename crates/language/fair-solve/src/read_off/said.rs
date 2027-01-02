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

/// The number of a bound variable.
pub(super) fn number<K: Clone + Eq + Hash>(store: &Store<K>, var: TermId) -> Option<usize> {
    store.get(var).free.first().copied()
}

/// Peels matching data constructors from `(a, b)` to solve for `var`, returning its
/// matched term and any remaining side equalities.
fn match_forall_var<K: Clone + Eq + Hash>(
    store: &Store<K>,
    var: TermId,
    var_num: usize,
    sides: (TermId, TermId),
) -> Option<(TermId, Vec<(TermId, TermId)>)> {
    let (mut pairs, mut found, mut extra) = (vec![sides], None, Vec::new());
    while let Some((x, y)) = pairs.pop() {
        if x == y {
            continue;
        }
        if let Some(val) = (x == var && !store.get(y).free.contains(&var_num))
            .then_some(y)
            .or((y == var && !store.get(x).free.contains(&var_num)).then_some(x))
        {
            if let Some(prev) = found {
                extra.push((prev, val));
            } else {
                found = Some(val);
            }
        } else if let (Some(ax), Some(ay)) = (store.app(x), store.app(y))
            && matches!(ax.head(), Symbol::Make(_))
            && ax.head() == ay.head()
            && ax.args().len() == ay.args().len()
        {
            pairs.extend(ax.args().iter().copied().zip(ay.args().iter().copied()));
        } else {
            extra.push((x, y));
        }
    }
    found.map(|val| (val, extra))
}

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
    pub(super) fn of(of: &'v [TermId]) -> Reads<'v> {
        let known = HashMap::new();
        Reads { of, known }
    }

    /// Whether `root` reads one of them.
    pub(super) fn is<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, root: TermId) -> bool {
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
                    if self.store.universe_of(every.set()).is_some()
                        && let Some(inst) =
                            self.one_point_forall(every.var(), Some(every.set()), every.body())
                    {
                        todo.push(beside(inst));
                    } else {
                        let mut inner = beside(every.body());
                        if reads.is(self.store, every.set()) {
                            let is_in = self.member_in(every.var(), every.set(), &mut reads);
                            inner.unless.push(self.store.not(is_in));
                        }
                        inner.under.push((every.var(), Some(every.set())));
                        todo.push(inner);
                    }
                }
                Node::Forall(forall) => {
                    if forall.params().is_empty()
                        && let [var] = forall.vars()
                        && let Some(inst) = self.one_point_forall(*var, None, forall.body())
                    {
                        todo.push(beside(inst));
                    } else {
                        found.push(said);
                    }
                }
                _ => found.push(said),
            }
        }
        found
    }

    /// Simplifies `∀ var · body` (or `∀ var ∈ universe · body`) by the one-point rule.
    fn one_point_forall(
        &mut self,
        var: TermId,
        universe: Option<TermId>,
        body: TermId,
    ) -> Option<TermId> {
        let var_num = number(self.store, var)?;
        let (mut disjuncts, mut stack) = (Vec::new(), vec![body]);
        while let Some(t) = stack.pop() {
            match self.store.get(t).node.clone() {
                Node::Or(or) => stack.extend(or.parts().iter().rev().copied()),
                Node::Not(not) => match self.store.get(not.of()).node.clone() {
                    Node::And(and) => {
                        stack.extend(and.parts().iter().rev().map(|&p| self.store.not(p)));
                    }
                    _ => disjuncts.push(t),
                },
                _ => disjuncts.push(t),
            }
        }
        let universe_guard = universe.map(|u| {
            let member = self.store.in_set(var, u);
            self.store.not(member)
        });
        for (idx, &lit) in disjuncts.iter().enumerate() {
            let Node::Not(not) = &self.store.get(lit).node else {
                continue;
            };
            let Node::Same(same) = &self.store.get(not.of()).node else {
                continue;
            };
            let Some((val, extra)) = match_forall_var(self.store, var, var_num, same.sides())
            else {
                continue;
            };
            let mut rest: Vec<TermId> = disjuncts
                .iter()
                .enumerate()
                .filter(|&(j, &d)| j != idx && Some(d) != universe_guard)
                .map(|(_, &d)| d)
                .collect();
            for (x, y) in extra {
                let eq = self.store.same(x, y).ok()?;
                rest.push(self.store.not(eq));
            }
            let combined = self.store.or(rest);
            let inst = self.store.subst(combined, var, val).ok()?;
            return self.store.read_made(inst).ok();
        }
        None
    }

    /// The statements that the join of `parts` is, where one part alone reads what is
    /// open or where mutually exclusive non-open guards pick among branches.
    fn split(&mut self, said: &Said, parts: &[TermId], reads: &mut Reads<'_>) -> Option<Vec<Said>> {
        let (open, rest): (Vec<_>, Vec<_>) = parts.iter().partition(|p| reads.is(self.store, **p));
        let mut unless = said.unless.clone();
        unless.extend(rest);
        match open.as_slice() {
            [holds] => Some(vec![Said {
                holds: *holds,
                unless,
                under: said.under.clone(),
            }]),
            branches if branches.len() >= 2 => {
                let arms: Option<Vec<_>> = branches
                    .iter()
                    .map(|&b| {
                        let (o, g): (Vec<_>, Vec<_>) = self
                            .store
                            .conjuncts(b)
                            .into_iter()
                            .partition(|p| reads.is(self.store, *p));
                        (!g.is_empty()).then_some((g, o))
                    })
                    .collect();
                let arms = arms?;
                if (0..arms.len()).any(|i| {
                    (i + 1..arms.len()).any(|j| !self.guards_disjoint(&arms[i].0, &arms[j].0))
                }) {
                    return None;
                }
                Some(
                    arms.into_iter()
                        .rev()
                        .map(|(g, o)| {
                            let mut branch_unless = unless.clone();
                            let guard = self.store.and(g);
                            branch_unless.push(self.store.not(guard));
                            Said {
                                holds: self.store.and(o),
                                unless: branch_unless,
                                under: said.under.clone(),
                            }
                        })
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// Whether two conjunctions of non-open guard literals cannot hold together.
    fn guards_disjoint(&mut self, a: &[TermId], b: &[TermId]) -> bool {
        let mut negates = |xs: &[TermId], ys: &[TermId]| {
            xs.iter().any(|&x| {
                ys.contains(&self.store.not(x))
                    || match &self.store.get(x).node {
                        Node::Or(or) => {
                            let parts = or.parts().to_vec();
                            !parts.is_empty()
                                && parts.iter().all(|&p| ys.contains(&self.store.not(p)))
                        }
                        Node::Not(not) => matches!(&self.store.get(not.of()).node,
                            Node::And(and) if !and.parts().is_empty() && and.parts().iter().all(|p| ys.contains(p))),
                        _ => false,
                    }
            })
        };
        if negates(a, b) || negates(b, a) {
            return true;
        }
        for &x in a {
            let Node::Same(sx) = &self.store.get(x).node else {
                continue;
            };
            let (x1, x2) = sx.sides();
            for &y in b {
                let Node::Same(sy) = &self.store.get(y).node else {
                    continue;
                };
                let (y1, y2) = sy.sides();
                if [(x1, x2), (x2, x1)].into_iter().any(|(s1, c1)| {
                    [(y1, y2), (y2, y1)].into_iter().any(|(s2, c2)| {
                        s1 == s2
                            && self
                                .store
                                .same(c1, c2)
                                .is_ok_and(|eq| self.store.truth_of(eq) == Some(false))
                    })
                }) {
                    return true;
                }
            }
        }
        false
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
