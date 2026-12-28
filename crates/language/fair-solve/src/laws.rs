//! Laws: a body that holds at every value of its variables, instantiated as
//! the search meets terms its triggers match (E-matching).
//!
//! A trigger is a set of terms, each an application or a product that
//! reads the law's variables. Each term that enters the tree, the body of
//! an `every` at a member included, is matched against them, and each set
//! of matching terms that binds every variable states the body at those
//! values. An instance brings its own terms in, which may match again: each
//! is of one generation more than the deepest term its trigger matched, a
//! term from elsewhere being of none. The generations are bounded. Where an
//! instance is withheld, by the bound or because it did not build, a model
//! that holds the law true is no answer, and the question ends as unknown,
//! naming why.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::answer::{Checked, Limit, Unanswered, Unknown};
use crate::axiom::Axiom;
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{Combine, DecimalOp, MapOp, Moving, SeqOp, SetOp, Symbol};
use crate::store::node::{Node, forms};
use crate::store::sort::TermId;
use crate::store::sort::held::{AnySort, Family, Sort};
use crate::store::term::Store;
use crate::theory::{
    Consistency, Enters, Levels, Lit, Refines, Steps, Theory, TheoryLeaf, Told, Var,
};

/// Head bucket for indexing E-matching trigger terms, matching `Store::one_head`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TriggerKey {
    Fn(Family),
    SetCombined(Combine),
    SetListed,
    SetRange,
    SeqMoves(Moving),
    SeqListed,
    SeqLength,
    SeqAt,
    SeqMembers,
    SeqIndex,
    SeqLastIndex,
    SeqTrimEnd,
    SeqContains,
    SeqFlatten,
    MapEmpty,
    MapKeys,
    MapGet,
    Decimal(DecimalOp),
    Product,
}

impl TriggerKey {
    fn of_term<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<TriggerKey> {
        match &store.get(t).node {
            Node::App(app) => Some(match app.head() {
                Symbol::Fn(f) => TriggerKey::Fn(store.function(f).family),
                Symbol::Set(SetOp::Combined(c)) => TriggerKey::SetCombined(c),
                Symbol::Set(SetOp::Listed(_)) => TriggerKey::SetListed,
                Symbol::Set(SetOp::Range(_)) => TriggerKey::SetRange,
                Symbol::Seq(seq) => match seq.op {
                    SeqOp::Moves(m) => TriggerKey::SeqMoves(m),
                    SeqOp::Listed => TriggerKey::SeqListed,
                    SeqOp::Length => TriggerKey::SeqLength,
                    SeqOp::At => TriggerKey::SeqAt,
                    SeqOp::Members(_) => TriggerKey::SeqMembers,
                    SeqOp::Index => TriggerKey::SeqIndex,
                    SeqOp::LastIndex => TriggerKey::SeqLastIndex,
                    SeqOp::TrimEnd => TriggerKey::SeqTrimEnd,
                    SeqOp::Contains => TriggerKey::SeqContains,
                    SeqOp::Flatten(_) => TriggerKey::SeqFlatten,
                },
                Symbol::Map(map) => match map.op {
                    MapOp::Empty => TriggerKey::MapEmpty,
                    MapOp::Keys(_) => TriggerKey::MapKeys,
                    MapOp::Get => TriggerKey::MapGet,
                },
                Symbol::Decimal(dec) => TriggerKey::Decimal(dec.op),
                Symbol::Member | Symbol::Size | Symbol::Make(_) => return None,
            }),
            Node::Product(_) => Some(TriggerKey::Product),
            _ => None,
        }
    }
}

/// The most instances one question states.
const MOST_INSTANCES: usize = 512;

/// That the law `law`, the `Forall` term `leaf`, holds.
#[derive(Clone)]
pub(crate) struct Quantified {
    pub(crate) leaf: TermId,
    pub(crate) law: forms::Forall,
}

impl TheoryLeaf for Quantified {
    type Of = Instances;
}

/// The theory of laws: the laws in the tree, the terms they are matched
/// against, and what was stated or withheld.
#[derive(Default)]
pub(crate) struct Instances {
    laws: Vec<Quantified>,
    atoms: Vec<(Var, TermId)>,
    /// The terms of the tree a trigger may match, with arrival index, in arrival order.
    terms: Vec<(usize, TermId)>,
    /// Arrival index of each trigger term already registered in `terms`.
    present: HashMap<TermId, usize>,
    /// Trigger terms grouped by head key, preserving arrival order within each bucket.
    by_key: HashMap<TriggerKey, Vec<(usize, TermId)>>,
    /// How many of `terms` each law in `laws` was last matched against (indexed in parallel with `laws`).
    matched: Vec<usize>,
    done: HashSet<Instance>,
    /// What each instance stated says, with its law and whether every model has
    /// to keep the instances of that law.
    stated: Vec<(TermId, TermId, bool)>,
    /// The generation of each term an instance brought in.
    generations: HashMap<TermId, usize>,
    /// Each law some instance of which was withheld, with why.
    withheld: Vec<(TermId, Unanswered)>,
    said: Levels<(TermId, bool)>,
    /// Unreported E-matching work units accumulated since the last `Steps::work`.
    work: u64,
}

impl Theory for Instances {
    type TheoryLeaf = Quantified;

    fn watch(&mut self, atom: Var, leaf: Quantified) -> Checked<()> {
        self.atoms.push((atom, leaf.leaf));
        self.laws.push(leaf);
        self.matched.push(0);
        Ok(())
    }
}

impl Told for Instances {
    fn assert(&mut self, said: Lit) {
        let found = self.atoms.iter().find(|(atom, _)| *atom == said.var());
        if let Some(&(_, law)) = found {
            self.said.tell((law, said.sign()));
        }
    }

    fn push(&mut self) {
        self.said.open();
    }

    fn pop(&mut self, levels: usize) {
        self.said.forget(levels);
    }
}

/// A law held true is decided only where none of its instances was withheld.
impl Steps for Instances {
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        Consistency::Consistent
    }

    fn explain(&self, _: Lit) -> Option<crate::proof::Proof> {
        None
    }

    /// A fault is named before the bound.
    fn settle(&mut self) -> Consistency {
        let held =
            |law: TermId| (self.said.told().iter()).any(|(one, holds)| *one == law && *holds);
        let found = (self.withheld.iter())
            .filter(|(law, _)| held(*law))
            .min_by_key(|(_, why)| why.withheld_by_laws());
        let Some(&(withheld, why)) = found else {
            return Consistency::Consistent;
        };
        match self.atoms.iter().find(|(_, law)| *law == withheld) {
            Some(&(atom, _)) => Consistency::GaveUp {
                why,
                over: vec![Lit::new(atom, true)],
            },
            None => Consistency::Consistent,
        }
    }

    fn work(&mut self) -> u64 {
        std::mem::take(&mut self.work)
    }
}

/// A law's sort parameters and variables.
struct Over<'l> {
    params: &'l [AnySort],
    vars: &'l [TermId],
}

/// What the terms a trigger matched bind: a value of each of a law's
/// variables, and the sort each of its sort parameters stands for.
#[derive(Clone)]
struct Binding {
    values: Vec<Option<TermId>>,
    sorts: Vec<Option<Sort>>,
}

impl Binding {
    /// The instance of `law` the binding states, where it binds every
    /// variable. A sort parameter no trigger reads stays itself.
    fn instance(self, law: TermId, params: &[AnySort]) -> Option<Instance> {
        let values = self.values.into_iter().collect::<Option<_>>()?;
        let sorts = (self.sorts.into_iter().zip(params))
            .map(|(sort, param)| sort.unwrap_or(Sort::from(*param)))
            .collect();
        Some(Instance { law, values, sorts })
    }
}

/// One instance of a law: a value of each of its variables, and the sort
/// each of its sort parameters stands for.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Instance {
    law: TermId,
    values: Box<[TermId]>,
    sorts: Box<[Sort]>,
}

impl Over<'_> {
    /// Whether a term matches a pattern of the law, growing `bound` with
    /// what it binds: a variable binds a term of its sort, a closed pattern
    /// matches itself alone, an application one of the same head part by
    /// part, and a product a product with its factors in either order.
    fn bind<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        pattern: TermId,
        term: TermId,
        bound: &mut Binding,
    ) -> bool {
        if let Some(at) = self.vars.iter().position(|var| *var == pattern) {
            return match bound.values.get(at).copied() {
                Some(Some(value)) => value == term,
                Some(None) => {
                    let (want, sort) = (store.sort(pattern), store.sort(term));
                    let fits = store.unify(want, sort, self.params, &mut bound.sorts);
                    if fits && let Some(slot) = bound.values.get_mut(at) {
                        *slot = Some(term);
                    }
                    fits
                }
                None => false,
            };
        }
        if store.get(pattern).free.is_empty() {
            return pattern == term;
        }
        let (node, other) = (&store.get(pattern).node, &store.get(term).node);
        let pairs: Vec<(TermId, TermId)> =
            if let (Node::App(app), Node::App(applied)) = (node, other) {
                let (args, values) = (app.args(), applied.args());
                let alike = store.one_head(app.head(), applied.head())
                    && args.len() == values.len()
                    && store.unify(
                        store.sort(pattern),
                        store.sort(term),
                        self.params,
                        &mut bound.sorts,
                    );
                if !alike {
                    return false;
                }
                args.iter().copied().zip(values.iter().copied()).collect()
            } else if let (Node::Product(product), Node::Product(factors)) = (node, other) {
                let ((a, b), (x, y)) = (product.factors(), factors.factors());
                let mut tried = bound.clone();
                if self.bind(store, a, x, &mut tried) && self.bind(store, b, y, &mut tried) {
                    *bound = tried;
                    return true;
                }
                vec![(a, y), (b, x)]
            } else {
                return false;
            };
        pairs
            .into_iter()
            .all(|(pattern, term)| self.bind(store, pattern, term, bound))
    }
}

impl Over<'_> {
    /// Each way a term matches a pattern of the law where equality in the model
    /// stands for being one term: [`Over::bind`] at every term alike.
    fn bind_alike<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        pattern: TermId,
        term: TermId,
        bound: Binding,
        whole: bool,
    ) -> Vec<Binding> {
        let store = held.store();
        if let Some(at) = self.vars.iter().position(|var| *var == pattern) {
            let mut bound = bound;
            return match bound.values.get(at).copied() {
                Some(Some(value)) if held.one(value, term) => vec![bound],
                Some(None)
                    if store.unify(
                        store.sort(pattern),
                        store.sort(term),
                        self.params,
                        &mut bound.sorts,
                    ) =>
                {
                    if let Some(slot) = bound.values.get_mut(at) {
                        *slot = Some(term);
                    }
                    vec![bound]
                }
                _ => Vec::new(),
            };
        }
        if store.get(pattern).free.is_empty() {
            return if held.one(pattern, term) {
                vec![bound]
            } else {
                Vec::new()
            };
        }
        let mut out = Vec::new();
        let alike: Vec<TermId> = if whole {
            vec![term]
        } else {
            held.alike(term).collect()
        };
        let mut met: HashSet<Vec<Result<usize, TermId>>> = HashSet::new();
        for term in alike {
            let pairs: Vec<Vec<(TermId, TermId)>> =
                match (&store.get(pattern).node, &store.get(term).node) {
                    (Node::App(app), Node::App(applied))
                        if store.one_head(app.head(), applied.head())
                            && app.args().len() == applied.args().len() =>
                    {
                        let class = |t: &TermId| held.class(*t).ok_or(*t);
                        if !met.insert(applied.args().iter().map(class).collect()) {
                            continue;
                        }
                        vec![app.args().iter().copied().zip(applied.args().iter().copied()).collect()]
                    }
                    (Node::Product(product), Node::Product(factors)) => {
                        let ((a, b), (x, y)) = (product.factors(), factors.factors());
                        vec![vec![(a, x), (b, y)], vec![(a, y), (b, x)]]
                    }
                    _ => continue,
                };
            let mut bound = bound.clone();
            if !store.unify(store.sort(pattern), store.sort(term), self.params, &mut bound.sorts) {
                continue;
            }
            for pairs in pairs {
                let mut each = vec![bound.clone()];
                for (pattern, term) in pairs {
                    each = (each.into_iter())
                        .flat_map(|bound| self.bind_alike(held, pattern, term, bound, false))
                        .collect();
                }
                out.extend(each);
            }
        }
        out
    }
}

/// An instance of a law the model breaks: its law's place in `laws`, and its
/// generation.
pub(crate) struct Missed {
    instance: Instance,
    place: usize,
    generation: usize,
}

/// Laws are matched against the terms of the tree as they are written, and against a
/// model up to the equalities it holds: each instance so matched that the model breaks
/// is stated against it.
impl Refines for Instances {
    type Differs = Missed;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    const BINDS: bool = true;

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Missed>, Unanswered> {
        let mut eval = Eval::new(store, model);
        let key = |one: &Instance| -> (TermId, Vec<Result<usize, TermId>>, Box<[Sort]>) {
            let class = |t: &TermId| held.class(*t).ok_or(*t);
            (one.law, one.values.iter().map(class).collect(), one.sorts.clone())
        };
        let mut done: HashSet<_> = self.done.iter().map(key).collect();
        let generation = |t: TermId| self.generations.get(&t).copied().unwrap_or(0);
        let mut out = Vec::new();
        for (place, law) in self.laws.iter().enumerate() {
            if !(self.said.told().iter()).any(|(one, holds)| *one == law.leaf && *holds) {
                continue;
            }
            let over = Over {
                params: law.law.params(),
                vars: law.law.vars(),
            };
            for trigger in law.law.triggers() {
                let start = Binding {
                    values: vec![None; over.vars.len()],
                    sorts: vec![None; over.params.len()],
                };
                let mut bindings = vec![(start, 0)];
                for &pattern in trigger {
                    let bucket = match TriggerKey::of_term(store, pattern) {
                        Some(key) => self.by_key.get(&key).map_or(&[][..], Vec::as_slice),
                        None => &self.terms,
                    };
                    let mut next = Vec::new();
                    for (binding, deepest) in bindings {
                        for &(_, term) in bucket {
                            let grown = over.bind_alike(held, pattern, term, binding.clone(), true);
                            let deepest = generation(term).max(deepest);
                            next.extend(grown.into_iter().map(|one| (one, deepest)));
                        }
                    }
                    bindings = next;
                }
                for (binding, deepest) in bindings {
                    let generation = deepest + 1;
                    if generation > law.law.unfolds().generations()
                        || self.done.len() + out.len() >= MOST_INSTANCES
                    {
                        continue;
                    }
                    let Some(instance) = binding.instance(law.leaf, over.params) else {
                        continue;
                    };
                    if !done.insert(key(&instance)) {
                        continue;
                    }
                    if over.params.is_empty() {
                        let at = (over.vars.iter().zip(&instance.values))
                            .map(|(&var, &value)| Ok((var, eval.value(value)?)))
                            .collect::<Result<Vec<_>, Unanswered>>();
                        let holds = at.and_then(|at| eval.holds_where(at, law.law.body()));
                        if holds == Ok(true) {
                            continue;
                        }
                    }
                    out.push(Missed {
                        instance,
                        place,
                        generation,
                    });
                }
            }
        }
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        missed: Missed,
    ) -> Result<Vec<Axiom>, Unanswered> {
        let Missed {
            instance,
            place,
            generation,
        } = missed;
        let mut out = Vec::new();
        self.stating(store, (instance, place, generation), &mut out);
        Ok(out)
    }
}

struct MatchTarget<'a> {
    law: TermId,
    place: usize,
    over: Over<'a>,
    new: usize,
}

struct MatchOut<'a> {
    work_done: u64,
    found_set: &'a mut HashSet<Instance>,
    found: &'a mut Vec<(Instance, usize, usize)>,
}

enum TriggerSlot {
    Closed((usize, TermId)),
    Key(TriggerKey),
    All,
}

impl Instances {
    fn resolve_trigger_slots<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        target: &MatchTarget<'_>,
        trigger: &[TermId],
    ) -> Option<Vec<TriggerSlot>> {
        let mut slots = Vec::with_capacity(trigger.len());
        let mut any_fresh = false;
        for &pattern in trigger {
            if target.over.vars.contains(&pattern) {
                slots.push(TriggerSlot::All);
                if self.terms.last().is_some_and(|&(at, _)| at >= target.new) {
                    any_fresh = true;
                }
            } else if store.get(pattern).free.is_empty() {
                let at = self.present.get(&pattern).copied()?;
                if at >= target.new {
                    any_fresh = true;
                }
                slots.push(TriggerSlot::Closed((at, pattern)));
            } else if let Some(key) = TriggerKey::of_term(store, pattern)
                && let Some(bucket) = self.by_key.get(&key)
                && !bucket.is_empty()
            {
                if bucket.last().is_some_and(|&(at, _)| at >= target.new) {
                    any_fresh = true;
                }
                slots.push(TriggerSlot::Key(key));
            } else {
                return None;
            }
        }
        any_fresh.then_some(slots)
    }

    fn match_trigger<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        target: &MatchTarget<'_>,
        trigger: &[TermId],
        out: &mut MatchOut<'_>,
    ) {
        let Some(slots) = self.resolve_trigger_slots(store, target, trigger) else {
            return;
        };
        let generation = |t: TermId| self.generations.get(&t).copied().unwrap_or(0);
        let bucket_for = |idx: usize| -> &[(usize, TermId)] {
            match &slots[idx] {
                TriggerSlot::Closed(slot) => std::slice::from_ref(slot),
                TriggerSlot::Key(key) => self.by_key.get(key).map_or(&[], Vec::as_slice),
                TriggerSlot::All => self.terms.as_slice(),
            }
        };
        for (first_fresh, &fresh_pattern) in trigger.iter().enumerate() {
            let fresh_bucket = bucket_for(first_fresh);
            let split = fresh_bucket.partition_point(|&(at, _)| at < target.new);
            let fresh_slice = &fresh_bucket[split..];
            if fresh_slice.is_empty() {
                continue;
            }
            let start = Binding {
                values: vec![None; target.over.vars.len()],
                sorts: vec![None; target.over.params.len()],
            };
            let mut bindings: Vec<(Binding, usize)> = Vec::new();
            for &(_, term) in fresh_slice {
                out.work_done = out.work_done.saturating_add(1);
                let mut grown = start.clone();
                if target.over.bind(store, fresh_pattern, term, &mut grown) {
                    bindings.push((grown, generation(term)));
                }
            }
            if bindings.is_empty() {
                continue;
            }
            for (j, &pattern) in trigger.iter().enumerate() {
                if j == first_fresh {
                    continue;
                }
                let full = bucket_for(j);
                let candidates = if j < first_fresh {
                    let old_end = full.partition_point(|&(at, _)| at < target.new);
                    &full[..old_end]
                } else {
                    full
                };
                if candidates.is_empty() {
                    bindings.clear();
                    break;
                }
                let mut next = Vec::new();
                for (binding, deepest) in &bindings {
                    for &(_, term) in candidates {
                        out.work_done = out.work_done.saturating_add(1);
                        let mut grown = binding.clone();
                        if target.over.bind(store, pattern, term, &mut grown) {
                            next.push((grown, (*deepest).max(generation(term))));
                        }
                    }
                }
                bindings = next;
                if bindings.is_empty() {
                    break;
                }
            }
            for (binding, deepest) in bindings {
                if let Some(instance) = binding.instance(target.law, target.over.params)
                    && !self.done.contains(&instance)
                    && out.found_set.insert(instance.clone())
                {
                    out.found.push((instance, target.place, deepest + 1));
                }
            }
        }
    }
}

impl Enters for Instances {
    /// What a leaf no instance brought in reads under a binder is as near the
    /// question as the leaf is.
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, leaf: TermId) {
        self.bring(store, leaf, 0);
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        let entry = store.get(t);
        if entry.node.triggers() && entry.free.is_empty() && !self.present.contains_key(&t) {
            let at = self.terms.len();
            self.generations.entry(t).or_insert(0);
            self.present.insert(t, at);
            self.terms.push((at, t));
            if let Some(key) = TriggerKey::of_term(store, t) {
                self.by_key.entry(key).or_default().push((at, t));
            }
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>) -> Checked<Vec<Axiom>> {
        let mut out = Vec::new();
        let total_terms = self.terms.len();
        if self.laws.is_empty() || self.matched.iter().all(|&seen| seen == total_terms) {
            return Ok(out);
        }
        // Each instance, the place of its law in `laws`, and its generation.
        let mut found: Vec<(Instance, usize, usize)> = Vec::new();
        let mut found_set: HashSet<Instance> = HashSet::new();
        let mut match_out = MatchOut {
            work_done: 0,
            found_set: &mut found_set,
            found: &mut found,
        };
        for place in 0..self.laws.len() {
            let new = self.matched.get(place).copied().unwrap_or(0);
            if new == total_terms {
                continue;
            }
            if let Some(slot) = self.matched.get_mut(place) {
                *slot = total_terms;
            }
            let law = self.laws[place].leaf;
            let stated = self.laws[place].law.clone();
            let target = MatchTarget {
                law,
                place,
                over: Over {
                    params: stated.params(),
                    vars: stated.vars(),
                },
                new,
            };
            for trigger in stated.triggers() {
                if !trigger.is_empty() {
                    self.match_trigger(store, &target, trigger, &mut match_out);
                }
            }
        }
        let work_done = match_out.work_done;
        self.work = self.work.saturating_add(work_done);
        for (instance, place, generation) in found {
            let (law, stated) = (instance.law, &self.laws[place].law);
            let unfolds = stated.unfolds();
            if generation > unfolds.generations() || self.done.len() >= MOST_INSTANCES {
                // A definition past the bound is left to whoever asked.
                if unfolds.withholds() {
                    self.withhold(law, BOUND);
                }
                continue;
            }
            self.stating(store, (instance, place, generation), &mut out);
        }
        Ok(out)
    }
}

/// Why an instance the bound stops is withheld.
const BOUND: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Laws));

impl Instances {
    /// States the instance, of the law at `place`, or withholds its law where it does not
    /// build.
    fn stating<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        (instance, place, generation): (Instance, usize, usize),
        out: &mut Vec<Axiom>,
    ) {
        let (law, stated) = (instance.law, &self.laws[place].law);
        let keeps = stated.unfolds().keeps();
        match store.instance(stated, &instance.values, &instance.sorts) {
            Ok(holds) => {
                self.bring(store, holds, generation);
                out.push(Axiom::Instance { law, holds });
                self.stated.push((law, holds, keeps));
            }
            Err(why) => self.withhold(law, why.halted()),
        }
        self.done.insert(instance);
    }

    /// What each instance says that a model has to keep, of a law held true:
    /// `every` instance stated, or each of a law every model has to keep.
    pub(crate) fn kept(&self, every: bool) -> impl Iterator<Item = TermId> {
        let laws: HashSet<TermId> = (self.said.told().iter())
            .filter_map(|(law, holds)| holds.then_some(*law))
            .collect();
        (self.stated.iter())
            .filter(move |(law, _, keeps)| (every || *keeps) && laws.contains(law))
            .map(|(_, holds, _)| *holds)
    }

    /// Notes each term of `holds` no generation was noted of as of `generation`.
    fn bring<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, holds: TermId, generation: usize) {
        let mut todo = vec![holds];
        while let Some(t) = todo.pop() {
            if let std::collections::hash_map::Entry::Vacant(new) = self.generations.entry(t) {
                new.insert(generation);
                todo.extend(Store::<K>::parts(&store.get(t).node));
            }
        }
    }

    /// Keeps that an instance of `law` was withheld, and why.
    fn withhold(&mut self, law: TermId, why: Unanswered) {
        if !self.withheld.contains(&(law, why)) {
            self.withheld.push((law, why));
        }
    }
}
