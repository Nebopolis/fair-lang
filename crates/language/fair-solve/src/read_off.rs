//! A value read off what is asked of it: facts that some value meets whatever the
//! inputs are. A part that is said to be a term under a condition is that term there,
//! and else the first term stated beside it with which what is asked of that part alone
//! holds. What is asked of a map, a set or a list speaks of one key or place at a time,
//! so it holds under each what is stated there, over the keys that the inputs reach.
//! Nothing says that all that is asked holds of the value: whoever asks shows it.
//!
//! The facts rule nothing out: each part is picked once, by terms of the inputs and of
//! the parts picked before it, and the keys of a collection are those of a finite set
//! that meet a condition which reads nothing of the collection.

use std::hash::Hash;

use crate::answer::{Defect, Unanswered};
use crate::engine::Engine;
use crate::store::handle::Term;
use crate::store::head::{SeqOp, SetOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::{FinValue, FnSym, Sort};
use crate::store::sort::{BoolS, SortForm, Sx, TermId};
use crate::store::term::Store;
use crate::store::value::Value;

pub use said::ReadsOf;
use said::{Reads, Said};

mod keys;
mod place;
mod reach;
mod said;
mod stated;

/// The most variants of one part that are read.
const VARIANTS: usize = 12;

/// How deep in a part the parts of its variants are read.
const DEEP: usize = 3;

/// The first number of a variable bound here, past those of what is asked.
const BOUND: usize = 1 << 20;

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// What picks a value for each variable in `parts` at any inputs `takes`, read off
    /// `asked`: some values meet all of them, whatever the inputs are. A part that nothing
    /// is read off of is its least value, or where there is none the least that a term
    /// writes. None where no part is read off.
    ///
    /// # Errors
    /// A number is out of range, or the solver's own fault.
    pub fn read_off(
        &mut self,
        (parts, asked): (&[(Term<'s>, Option<Term<'s>>)], Sx<'s, BoolS>),
        (takes, name): (&[Term<'s>], &mut dyn FnMut() -> K),
    ) -> Result<Option<ReadAs<'s>>, Unanswered> {
        let inputs = takes.iter().map(|takes| takes.id()).collect();
        let mut reading = ReadOff {
            store: self.store,
            name,
            inputs,
            open: Vec::new(),
            context: Vec::new(),
            facts: Vec::new(),
            bound: BOUND,
        };
        let parts: Vec<Part> = parts
            .iter()
            .map(|(of, least)| Part {
                of: of.id(),
                least: least.map(Term::id),
            })
            .collect();
        let picks = reading.picked(asked.id(), parts)?;
        let Some(picks) = picks else {
            return Ok(None);
        };
        let mut left = Vec::new();
        for one in self.store.conjuncts(asked.id()) {
            let each = self.store.each_of(one);
            if !each.iter().all(|one| picks.contains(one)) {
                let expanded = expand_picked_every(self.store, &picks, one)?;
                if self.store.truth_of(expanded) != Some(true) {
                    left.push(Sx::new(expanded));
                }
            }
        }
        let picks = picks.into_iter().map(Sx::new).collect();
        Ok(Some(ReadAs { picks, left }))
    }

    /// Rewrites `leads` with ground function equalities from `givens` reading `open`, and
    /// conjoins the parts of `may_be` testing variant tags or projections already in `leads`.
    ///
    /// # Errors
    /// Returns [`Unanswered`] if substituting a rewrite into `leads` exceeds the store limit.
    pub fn inline_event_guard(
        &mut self,
        may_be: Sx<'s, BoolS>,
        leads: Sx<'s, BoolS>,
        givens: &[Sx<'s, BoolS>],
        open: &[Term<'s>],
    ) -> Result<Sx<'s, BoolS>, Unanswered> {
        let open_ids: Vec<TermId> = open.iter().map(|t| t.id()).collect();
        let (mut reads, mut rewrites) = (Reads::of(&open_ids), Vec::new());
        for g in givens {
            let gid = g.id();
            if !self.store.get(gid).free.is_empty() || !reads.is(self.store, gid) {
                continue;
            }
            for (a, b) in ground_eq_pairs(self.store, gid) {
                if let Some(pair) = [(a, b), (b, a)].into_iter().find(|&(lhs, rhs)| {
                    self.store.app(lhs).is_some_and(|a| {
                        !matches!(a.head(), Symbol::Make(_)) && !a.args().is_empty()
                    }) && reads.is(self.store, lhs)
                        && !Reads::of(&[lhs]).is(self.store, rhs)
                        && !rewrites.iter().any(|(prev, _)| *prev == lhs)
                }) {
                    rewrites.push(pair);
                }
            }
        }
        let mut leads_id = leads.id();
        for _ in 0..4 {
            let before = leads_id;
            for &(lhs, rhs) in &rewrites {
                leads_id = self.store.subst(leads_id, lhs, rhs)?;
            }
            if leads_id == before {
                break;
            }
        }
        let mut leads_terms = std::collections::HashSet::new();
        walk_terms(self.store, leads_id, |t| {
            leads_terms.insert(t);
            true
        });
        let is_tag = |id: TermId| {
            self.store.app(id).is_some_and(|a| {
                matches!(a.args(), &[arg] if open_ids.contains(&arg)
                    && self.store.data(self.store.sort(arg))
                        .and_then(crate::store::data::Data::tag)
                        .map(Symbol::Fn) == Some(a.head()))
            })
        };
        let mut kept = vec![leads_id];
        for part in self.store.conjuncts(may_be.id()) {
            let mut keep = match &self.store.get(part).node {
                Node::Same(s) => is_tag(s.sides().0) || is_tag(s.sides().1),
                Node::Not(n) => is_tag(n.of()),
                _ => is_tag(part),
            };
            if !keep {
                walk_terms(self.store, part, |t| {
                    let r = reads.is(self.store, t);
                    keep |= r && leads_terms.contains(&t) && !open_ids.contains(&t);
                    r && !keep
                });
            }
            if keep {
                kept.push(part);
            }
        }
        Ok(Sx::new(self.store.and(kept)))
    }
}

fn walk_terms<K: Clone + Eq + Hash>(
    store: &Store<K>,
    root: TermId,
    mut f: impl FnMut(TermId) -> bool,
) {
    let (mut seen, mut stack) = (std::collections::HashSet::new(), vec![root]);
    while let Some(t) = stack.pop() {
        if seen.insert(t) && f(t) {
            stack.extend(Store::<K>::parts(&store.get(t).node));
        }
    }
}

fn ground_eq_pairs<K: Clone + Eq + Hash>(store: &Store<K>, root: TermId) -> Vec<(TermId, TermId)> {
    let (mut pairs, mut bounds, mut todo) = (Vec::new(), Vec::new(), vec![root]);
    while let Some(t) = todo.pop() {
        match &store.get(t).node {
            Node::And(a) => todo.extend(a.parts().iter().copied()),
            Node::Or(o) => todo.extend(
                o.parts()
                    .iter()
                    .copied()
                    .filter(|p| !matches!(store.get(*p).node, Node::Not(_))),
            ),
            Node::Same(s) => pairs.push(s.sides()),
            node => {
                let bound = match node {
                    Node::AtMost(a) => &a.sides().holds,
                    Node::Not(n) => match &store.get(n.of()).node {
                        Node::AtMost(a) => &a.sides().fails,
                        _ => continue,
                    },
                    _ => continue,
                };
                if bound.order().is_strict() || bound.limit() != 0.into() {
                    continue;
                }
                let mut ts = bound.form().terms();
                if let (Some((v1, c1)), Some((v2, c2)), None) = (ts.next(), ts.next(), ts.next())
                    && let Some(p) = (c1 == 1.into() && c2 == (-1).into())
                        .then_some((v1.id, v2.id))
                        .or((c1 == (-1).into() && c2 == 1.into()).then_some((v2.id, v1.id)))
                {
                    if bounds.contains(&(p.1, p.0)) {
                        pairs.push(p);
                    } else {
                        bounds.push(p);
                    }
                }
            }
        }
    }
    pairs
}

fn split_ite<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    cond: TermId,
    then_h: TermId,
    else_h: TermId,
) -> TermId {
    let not_cond = store.not(cond);
    let (a, b) = (store.or([not_cond, then_h]), store.or([cond, else_h]));
    store.and([a, b])
}

/// Expands `∀ var ∈ set · body` over literal lists/sets, and distributes conjuncts reading
/// an enum bound to a small `ite` tree (at most 4 leaves) over its branches.
fn expand_picked_every<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    picks: &[TermId],
    term: TermId,
) -> Result<TermId, Unanswered> {
    let bindings: Vec<(TermId, TermId)> = picks
        .iter()
        .filter_map(|&pick| {
            let Node::Same(same) = &store.get(pick).node else {
                return None;
            };
            let (a, b) = same.sides();
            [(a, b), (b, a)].into_iter().find(|&(lhs, rhs)| {
                matches!(store.get(lhs).node, Node::Own(_)) && !Reads::of(&[lhs]).is(store, rhs)
            })
        })
        .collect();
    if let Node::Every(every) = store.get(term).node.clone() {
        let (target, seq_members) = match store.seq_app(every.set()) {
            Some((SeqOp::Members(s), &[seq])) => (seq, Some(s)),
            _ => (every.set(), None),
        };
        if let Some(&(_, expr)) = bindings.iter().find(|&&(v, _)| v == target)
            && let Some(exp) =
                expand_every_branch(store, expr, seq_members, (every.var(), every.body()), 6)?
        {
            return Ok(exp);
        }
    }
    for &(var, expr) in &bindings {
        if matches!(store.get(expr).node, Node::Ite(_))
            && store
                .data(store.sort(var))
                .is_some_and(|d| d.tag().is_some())
            && Reads::of(&[var]).is(store, term)
            && let Some(exp) = expand_over_ite(store, term, var, expr, &mut 4)?
        {
            return Ok(exp);
        }
    }
    Ok(term)
}

fn expand_over_ite<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    term: TermId,
    var: TermId,
    expr: TermId,
    budget: &mut usize,
) -> Result<Option<TermId>, Unanswered> {
    let Node::Ite(ite) = &store.get(expr).node else {
        if *budget == 0 {
            return Ok(None);
        }
        *budget -= 1;
        let sub = store.subst(term, var, expr)?;
        return Ok(Some(store.read_made(sub)?));
    };
    let [cond, t, e] = ite.parts();
    let (Some(th), Some(eh)) = (
        expand_over_ite(store, term, var, t, budget)?,
        expand_over_ite(store, term, var, e, budget)?,
    ) else {
        return Ok(None);
    };
    Ok(Some(split_ite(store, cond, th, eh)))
}

fn expand_every_branch<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    expr: TermId,
    seq_members: Option<crate::store::sort::held::SetSort>,
    (var, body): (TermId, TermId),
    depth: usize,
) -> Result<Option<TermId>, Unanswered> {
    let items = if seq_members.is_some() {
        store.written(expr)
    } else {
        store.written_set(expr)
    };
    if let Some(items) = items.map(<[TermId]>::to_vec) {
        let each: Vec<_> = items
            .into_iter()
            .map(|i| store.subst(body, var, i))
            .collect::<Result<_, _>>()?;
        return Ok(Some(store.and(each)));
    }
    let Node::Ite(ite) = &store.get(expr).node else {
        return Ok(None);
    };
    if depth == 0 {
        return Ok(None);
    }
    let [cond, t, e] = ite.parts();
    let (te, ee) = (
        expand_every_branch(store, t, seq_members, (var, body), depth - 1)?,
        expand_every_branch(store, e, seq_members, (var, body), depth - 1)?,
    );
    if te.is_none() && ee.is_none() {
        return Ok(None);
    }
    let mut branch = |exp: Option<TermId>, b: TermId| -> Result<TermId, Unanswered> {
        if let Some(h) = exp {
            return Ok(h);
        }
        let set = match seq_members {
            Some(s) => store
                .seq_op(SeqOp::Members(s), &[b])
                .map_err(|_| Defect::UNREAD)?,
            None => b,
        };
        Ok(store.every(set, var, body))
    };
    let (th, eh) = (branch(te, t)?, branch(ee, e)?);
    Ok(Some(split_ite(store, cond, th, eh)))
}

/// A value read off what is asked of it.
pub struct ReadAs<'s> {
    /// What picks it: some value meets all of them at any inputs.
    pub picks: Vec<Sx<'s, BoolS>>,
    /// What is asked of it that is none of those.
    pub left: Vec<Sx<'s, BoolS>>,
}

/// A part of the value that is read off, by its variable.
#[derive(Clone, Copy)]
struct Part {
    of: TermId,
    /// The least value of its type.
    least: Option<TermId>,
}

enum NextPart {
    Term(usize, Option<TermId>),
    Unpack(usize),
}

/// The value as it is read off.
struct ReadOff<'a, K> {
    store: &'a mut Store<K>,
    name: &'a mut dyn FnMut() -> K,
    /// The inputs that what is asked reads.
    inputs: Vec<TermId>,
    /// The parts that are not read off yet.
    open: Vec<TermId>,
    /// The number of each key the terms are read at.
    context: Vec<usize>,
    /// What holds of each name of its own.
    facts: Vec<TermId>,
    /// The number of the next bound variable.
    bound: usize,
}

impl<K: Clone + Eq + Hash> ReadOff<'_, K> {
    /// One step of reading off a part in `parts`: either a picked `(nth, term)` (with
    /// `None` when facts were emitted directly), a record index to unpack, or `None`.
    fn next_part(
        &mut self,
        parts: &[Part],
        said: &[Said],
        deep: usize,
        top: bool,
    ) -> Result<Option<NextPart>, Unanswered> {
        for (nth, &part) in parts.iter().enumerate() {
            if let Some(term) = self.stated_exact(part.of, said)? {
                return Ok(Some(NextPart::Term(nth, Some(term))));
            }
        }
        for require_must in [true, false] {
            for (nth, &part) in parts.iter().enumerate() {
                if let Some(term) = self.stated(part, said, require_must)? {
                    return Ok(Some(NextPart::Term(nth, Some(term))));
                }
            }
        }
        if let Some(nth) = parts.iter().position(|part| self.is_record(part.of)) {
            return match self.by_record(parts[nth], said, deep)? {
                Some(term) => Ok(Some(NextPart::Term(nth, Some(term)))),
                None => Ok(Some(NextPart::Unpack(nth))),
            };
        }
        if top {
            for (nth, &part) in parts.iter().enumerate() {
                if self.by_place(part, said, deep)? {
                    return Ok(Some(NextPart::Term(nth, None)));
                }
            }
        }
        for (nth, &part) in parts.iter().enumerate() {
            if let Some(term) = self.by_member(part, (said, top), deep)? {
                return Ok(Some(NextPart::Term(nth, (!top).then_some(term))));
            }
        }
        for (nth, &part) in parts.iter().enumerate() {
            if let Some(term) = self.by_case(part, said, deep)? {
                return Ok(Some(NextPart::Term(nth, Some(term))));
            }
        }
        Ok(None)
    }

    /// What picks each part of `parts` as `asked` states it, in the terms of `asked`.
    /// None where no part is read off.
    fn picked(
        &mut self,
        mut asked: TermId,
        mut parts: Vec<Part>,
    ) -> Result<Option<Vec<TermId>>, Unanswered> {
        let mut fields_of: Vec<(TermId, TermId)> = Vec::new();
        let mut is_read = false;
        while !parts.is_empty() {
            self.open = parts.iter().map(|part| part.of).collect();
            let said = self.said(asked);
            let (nth, term) = match self.next_part(&parts, &said, DEEP, true)? {
                Some(NextPart::Unpack(nth)) => {
                    let part = parts.remove(nth);
                    let (made, fields) = self.made(part, 0)?;
                    let reads = self.store.data(self.store.sort(part.of));
                    let reads = reads.and_then(|d| d.variants().first().cloned());
                    for (read, field) in reads.unwrap_or_default().into_iter().zip(&fields) {
                        fields_of.push((field.of, self.apply(read, part.of)?));
                    }
                    asked = self.put(asked, (part.of, 0), made, &fields)?;
                    asked = self.store.read_made(asked)?;
                    parts.splice(nth..nth, fields);
                    continue;
                }
                Some(NextPart::Term(nth, term)) => {
                    is_read = true;
                    (nth, term)
                }
                None => {
                    let nth = self.fallback_part(&parts, &said);
                    (nth, parts[nth].least.or_else(|| self.plain(parts[nth].of)))
                }
            };
            let part = parts.remove(nth);
            if let Some(term) = term {
                let is_term = self.store.same(part.of, term)?;
                self.facts.push(is_term);
                asked = self.store.subst(asked, part.of, term)?;
                asked = self.store.read_made(asked)?;
            }
        }
        let mut facts = std::mem::take(&mut self.facts);
        for (field, read) in fields_of.into_iter().rev() {
            for fact in &mut facts {
                *fact = self.store.subst(*fact, field, read)?;
            }
        }
        Ok(is_read.then_some(facts))
    }

    /// `whole` with a term for the variable of each of `parts`, as `asked` states them.
    fn settled(
        &mut self,
        (mut asked, mut whole): (TermId, TermId),
        mut parts: Vec<Part>,
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let around = self.open.clone();
        while !parts.is_empty() {
            self.open = around.clone();
            self.open.extend(parts.iter().map(|part| part.of));
            let said = self.said(asked);
            let (nth, term) = match self.next_part(&parts, &said, deep, false)? {
                Some(NextPart::Unpack(nth)) => {
                    let part = parts.remove(nth);
                    let (made, fields) = self.made(part, 0)?;
                    asked = self.put(asked, (part.of, 0), made, &fields)?;
                    asked = self.store.read_made(asked)?;
                    whole = self.store.subst(whole, part.of, made)?;
                    parts.splice(nth..nth, fields);
                    continue;
                }
                Some(NextPart::Term(nth, Some(term))) => (nth, term),
                _ => {
                    let nth = self.fallback_part(&parts, &said);
                    let Some(term) = parts[nth].least.or_else(|| self.plain(parts[nth].of)) else {
                        self.open = around;
                        return Ok(None);
                    };
                    (nth, term)
                }
            };
            let part = parts.remove(nth);
            asked = self.store.subst(asked, part.of, term)?;
            asked = self.store.read_made(asked)?;
            whole = self.store.subst(whole, part.of, term)?;
        }
        self.open = around;
        Ok(Some(whole))
    }

    /// The first part of `parts` that no statement in `said` relates to another open part.
    fn fallback_part(&self, parts: &[Part], said: &[Said]) -> usize {
        if parts.len() <= 1 {
            return 0;
        }
        let open = self.open.clone();
        let (mut reads, mut depends) = (Reads::of(&open), vec![false; parts.len()]);
        for one in said {
            match &self.store.get(one.holds).node {
                Node::Same(same) => {
                    for (side, other) in [same.sides(), (same.sides().1, same.sides().0)] {
                        if let Some(nth) = parts.iter().position(|p| p.of == side)
                            && reads.is(self.store, other)
                        {
                            depends[nth] = true;
                        }
                    }
                }
                Node::AtMost(at_most) => {
                    let vars: Vec<_> = at_most
                        .sides()
                        .holds
                        .form()
                        .terms()
                        .filter_map(|(v, _)| parts.iter().position(|p| p.of == v.id))
                        .collect();
                    if vars.len() >= 2 {
                        for nth in vars {
                            depends[nth] = true;
                        }
                    }
                }
                _ => {}
            }
        }
        depends.iter().position(|d| !*d).unwrap_or(0)
    }

    fn is_record(&self, of: TermId) -> bool {
        let data = self.store.data(self.store.sort(of));
        data.is_some_and(|data| data.tag().is_none())
    }

    /// The least value of a sort that a term writes.
    fn plain(&mut self, of: TermId) -> Option<TermId> {
        let sort = self.store.sort(of);
        self.plain_of(sort, DEEP)
    }

    /// A plain value of `sort`, up to `depth` data layers down.
    pub(super) fn plain_of(&mut self, sort: Sort, depth: usize) -> Option<TermId> {
        Some(match sort.0 {
            SortForm::Bool => self.store.konst(false),
            SortForm::Num(_) => self.store.int(0),
            SortForm::Char => self.store.char('a'),
            SortForm::Fin(fin) => self.store.value(fin.value(0)?),
            SortForm::Set(set) => self.store.set_op(SetOp::listed(set), &[]),
            SortForm::Seq(seq) => self.store.listed(seq, &[]),
            SortForm::Map(map) => self.store.empty_map(map),
            SortForm::Time => self.named(sort),
            SortForm::Any(any) => {
                let Some(data) = self.store.data(sort).cloned() else {
                    return Some(self.named(sort));
                };
                for (place, reads) in data.variants().iter().enumerate() {
                    if depth == 0 && !reads.is_empty() {
                        continue;
                    }
                    let args: Option<Vec<_>> = reads
                        .iter()
                        .map(|&r| {
                            self.plain_of(self.store.function(r).result, depth.saturating_sub(1))
                        })
                        .collect();
                    if let Some(args) = args
                        && let Ok(made) = self.store.make(any, place, &args)
                    {
                        return Some(made);
                    }
                }
                return None;
            }
        })
    }

    /// The value of the variant at `place` made of a new variable for each field, with those.
    fn made(&mut self, part: Part, place: usize) -> Result<(TermId, Vec<Part>), Unanswered> {
        let sort = self.store.sort(part.of);
        let (SortForm::Any(any), Some(data)) = (sort.0, self.store.data(sort)) else {
            return Err(Defect::UNREAD.into());
        };
        let least_args = part.least.and_then(|l| match self.store.app(l)?.head() {
            Symbol::Make(h) if h.place == place => Some(Some(self.store.app(l)?.args().to_vec())),
            Symbol::Make(_) => Some(None),
            _ => None,
        });
        let reads = data.variants().get(place).ok_or(Defect::UNREAD)?.clone();
        let mut fields = Vec::with_capacity(reads.len());
        for (nth, read) in reads.iter().enumerate() {
            let sort = self.store.function(*read).result;
            let least = match (&least_args, part.least) {
                (Some(Some(args)), _) => args.get(nth).copied(),
                (Some(None), _) | (None, None) => None,
                (None, Some(least)) => self.field_of((any, place, nth), least).ok(),
            };
            fields.push(Part {
                of: self.named(sort),
                least,
            });
        }
        let each: Vec<TermId> = fields.iter().map(|field| field.of).collect();
        Ok((
            self.store
                .make(any, place, &each)
                .map_err(|_| Defect::UNREAD)?,
            fields,
        ))
    }

    /// `asked` where the part `of` is `made`, the variant at `place` made of `fields`.
    fn put(
        &mut self,
        asked: TermId,
        (of, place): (TermId, usize),
        made: TermId,
        fields: &[Part],
    ) -> Result<TermId, Unanswered> {
        let data = self.store.data(self.store.sort(of)).cloned();
        let data = data.ok_or(Defect::UNREAD)?;
        let mut asked = asked;
        if let Some((tag, at)) = data.tagged(place) {
            let read = self.apply(tag, of)?;
            let at = match (at, self.store.sort(read).0) {
                (Value::Bool(holds), _) => self.store.konst(holds),
                (Value::Fin(at), SortForm::Fin(fin)) => {
                    let at: Option<FinValue> = fin.value(at);
                    self.store.value(at.ok_or(Defect::UNREAD)?)
                }
                _ => return Err(Defect::UNREAD.into()),
            };
            asked = self.store.subst(asked, read, at)?;
        }
        let reads = data.variants().get(place).ok_or(Defect::UNREAD)?;
        for (read, field) in reads.iter().zip(fields) {
            let read = self.apply(*read, of)?;
            asked = self.store.subst(asked, read, field.of)?;
        }
        Ok(self.store.subst(asked, of, made)?)
    }

    fn apply(&mut self, read: FnSym, of: TermId) -> Result<TermId, Unanswered> {
        let read = self.store.apply(read, &[of]);
        Ok(read.map_err(|_| Defect::UNREAD)?)
    }

    fn named(&mut self, sort: Sort) -> TermId {
        let key = (self.name)();
        self.store.var(sort, key)
    }

    fn local(&mut self, sort: Sort) -> TermId {
        self.bound += 1;
        self.store.local(sort, self.bound)
    }

    /// If `musts` together with `part.least` cover every clause of `holds` reading `part.of`,
    /// returns that `ite` directly without expanding variants or fields.
    fn musts_with_default(
        &mut self,
        part: Part,
        holds: TermId,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some(default) = part.least else {
            return Ok(None);
        };
        let holds_read = self.store.read_made(holds)?;
        let musts = self.musts(part.of, holds_read)?;
        if musts.is_empty() {
            return Ok(None);
        }
        let (own, data) = (
            [part.of],
            self.store.data(self.store.sort(part.of)).cloned(),
        );
        let mut reads = Reads::of(&own);
        let is_getter = |f: FnSym| {
            data.as_ref().is_some_and(|d| {
                d.tag() == Some(f) || d.variants().iter().any(|fields| fields.contains(&f))
            })
        };
        for one in self.said(holds_read) {
            let mut clause_parts = one.unless.clone();
            clause_parts.push(one.holds);
            if !clause_parts.iter().any(|&p| reads.is(self.store, p)) {
                continue;
            }
            let clause = self.store.or(clause_parts);
            let at_def = self.store.subst(clause, part.of, default)?;
            let at_def = self.store.read_made(at_def)?;
            let covered = self.store.truth_of(at_def) == Some(true)
                || (one.under.is_empty()
                    && one.unless.is_empty()
                    && self.store.truth_of(at_def) != Some(false)
                    && self.store.get(at_def).free.is_empty()
                    && !Reads::of(&self.inputs).is(self.store, at_def))
                || self.store.app(one.holds).is_some_and(|app| {
                    matches!(app.head(), Symbol::Fn(f) if !is_getter(f)) && app.args() == [part.of]
                })
                || (one.under.is_empty() && {
                    let rhs = match &self.store.get(one.holds).node {
                        Node::Same(s) if s.sides().0 == part.of => Some(s.sides().1),
                        Node::Same(s) if s.sides().1 == part.of => Some(s.sides().0),
                        _ => None,
                    };
                    rhs.is_some_and(|b| {
                        let is_none = self.store.or(one.unless.iter().copied());
                        musts.contains(&(self.store.not(is_none), b))
                    })
                });
            if !covered {
                return Ok(None);
            }
        }
        Ok(Some(
            musts
                .into_iter()
                .rev()
                .fold(default, |acc, (c, v)| self.store.choice(c, v, acc)),
        ))
    }

    /// A record where whole values are stated beside it, with its fields settled for the rest.
    fn by_record(
        &mut self,
        part: Part,
        said: &[Said],
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some(holds) = (deep > 0).then(|| self.of_part(part.of, said)).flatten() else {
            return Ok(None);
        };
        if let Some(found) = self.musts_with_default(part, holds)? {
            return Ok(Some(found));
        }
        let mut cases = self.candidates(part.of, holds)?;
        if cases.is_empty() {
            return Ok(None);
        }
        let musts = self.musts(part.of, holds)?;
        let (made, fields) = self.made(part, 0)?;
        let there = self.put(holds, (part.of, 0), made, &fields)?;
        let there = self.store.read_made(there)?;
        let fallback = if musts.is_empty() {
            there
        } else {
            let mut conds: Vec<TermId> = musts.iter().map(|(is_so, _)| *is_so).collect();
            conds.push(there);
            self.store.or(conds)
        };
        if self.store.truth_of(fallback) != Some(false) {
            cases.extend(self.settled((fallback, made), fields, deep - 1)?);
        }
        self.first_met(part.of, holds, &cases, None)
    }

    /// The first variant of the part with which what is said of it holds, each made of
    /// what is stated of its fields.
    fn by_case(
        &mut self,
        part: Part,
        said: &[Said],
        deep: usize,
    ) -> Result<Option<TermId>, Unanswered> {
        let Some(count) = self
            .store
            .data(self.store.sort(part.of))
            .filter(|d| d.tag().is_some() && deep > 0)
            .map(|d| d.variants().len())
        else {
            return Ok(None);
        };
        let Some(holds) = self.of_part(part.of, said) else {
            return Ok(None);
        };
        if let Some(found) = self.musts_with_default(part, holds)? {
            return Ok(Some(found));
        }
        let mut cases = self.beside(part.of, holds)?;
        let picked = if self.context.is_empty() {
            self.in_set_candidates(part.of, holds)?
        } else {
            Vec::new()
        };
        if cases.is_empty() && !picked.is_empty() && self.musts(part.of, holds)?.is_empty() {
            return self.first_met(part.of, holds, &picked, None);
        }
        for p in picked {
            if !cases.contains(&p) {
                cases.push(p);
            }
        }
        let mut tried = 0;
        for place in 0..count {
            let (made, fields) = self.made(part, place)?;
            let there = self.put(holds, (part.of, place), made, &fields)?;
            let there = self.store.read_made(there)?;
            if self.store.truth_of(there) != Some(false) {
                cases.extend(self.settled((there, made), fields, deep - 1)?);
                tried += 1;
                if tried == VARIANTS {
                    break;
                }
            }
        }
        self.first_met(part.of, holds, &cases, None)
    }
}
