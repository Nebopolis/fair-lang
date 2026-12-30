//! Which instance of a law tells that the value a model gives a call is
//! wrong. A trigger matches a call of the tree by its written form. Here its
//! patterns are matched against the values the call's arguments have in the
//! model, so a law of `f([m])` is found for a call `f(all)` where `all` is a
//! list of one element. An instance is stated only where the law fails of
//! the call's value, with every other call at the value the caller computes.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::hash::Hash;

use crate::laws::{Binding, Instance, Over, Quantified};
use crate::model::{Eval, Model, Reader, Wrong};
use crate::store::head::{Moving, SeqOp, Symbol};
use crate::store::node::Unfolds;
use crate::store::node::forms::App;
use crate::store::sort::TermId;
use crate::store::sort::held::Sort;
use crate::store::term::Store;
use crate::store::value::Value;

/// A model with one call at a value the caller does not compute.
pub(crate) struct AtValues<'a, K> {
    store: &'a Store<K>,
    held: &'a Reader<'a, K>,
    model: &'a Model<'a>,
    /// A term of the tree for each value the model gives one, by sort.
    named: OnceCell<HashMap<(Sort, Value), TermId>>,
}

impl<'a, K: Clone + Eq + Hash> AtValues<'a, K> {
    pub(crate) fn of(
        store: &'a Store<K>,
        held: &'a Reader<'a, K>,
        model: &'a Model<'a>,
    ) -> AtValues<'a, K> {
        AtValues {
            store,
            held,
            model,
            named: OnceCell::new(),
        }
    }

    /// The first instance of `stated`, not one of those `is_done` holds of,
    /// that fails of the value of the call `wrong`.
    pub(crate) fn contradicts(
        &self,
        stated: &Quantified,
        wrong: &Wrong,
        is_done: impl Fn(&Instance) -> bool,
    ) -> Option<Instance> {
        let over = Over {
            params: stated.law.params(),
            vars: stated.law.vars(),
        };
        let mut eval = self.held.computing(self.model, Some(wrong));
        let calls = (stated.law.triggers().iter().flatten()).filter_map(|&pattern| {
            let app = self.store.app(pattern)?;
            matches!(app.head(), Symbol::Fn(f) if f == wrong.function()).then(|| app.args())
        });
        for patterns in calls {
            let mut bound = vec![over.unbound()];
            for (&pattern, (part, value)) in patterns.iter().zip(wrong.at()) {
                bound = (bound.into_iter())
                    .flat_map(|one| {
                        self.matched(&over, &mut eval, (pattern, value), Some(part), one)
                    })
                    .collect();
            }
            for one in bound {
                let Some(instance) = one.instance(stated.leaf, over.params) else {
                    continue;
                };
                if !is_done(&instance) && self.tells(stated, wrong, &instance) {
                    return Some(instance);
                }
            }
        }
        None
    }

    /// The instances of `stated` whose triggers match calls of the tree by the values
    /// their arguments have, not one of those `is_done` holds of, that fail in the model
    /// or come to a call it has no value for. The calls a pattern may match are those
    /// `calls` gives of it.
    pub(crate) fn unmet<'c>(
        &self,
        stated: &Quantified,
        calls: impl Fn(TermId) -> &'c [(usize, TermId)],
        is_done: impl Fn(&Instance) -> bool,
    ) -> Vec<Instance> {
        let over = Over {
            params: stated.law.params(),
            vars: stated.law.vars(),
        };
        let mut eval = self.held.computing(self.model, None);
        let mut out = Vec::new();
        for trigger in stated.law.triggers() {
            let mut bound = vec![over.unbound()];
            for &pattern in trigger {
                let Some(patterns) = self.store.app(pattern).map(App::args) else {
                    bound.clear();
                    break;
                };
                bound = (calls(pattern).iter())
                    .filter(|(_, call)| self.held.reads().term(*call))
                    .filter_map(|&(_, call)| self.store.app(call))
                    .flat_map(|call| {
                        self.at_call(&over, &mut eval, (patterns, call.args()), bound.clone())
                    })
                    .collect();
            }
            for one in bound {
                let Some(instance) = one.instance(stated.leaf, over.params) else {
                    continue;
                };
                if !is_done(&instance)
                    && !out.contains(&instance)
                    && self.is_unmet(stated, &instance)
                {
                    out.push(instance);
                }
            }
        }
        out
    }

    /// What each of `bound` grows to where the arguments `patterns` have the values that
    /// `parts` have in the model.
    fn at_call(
        &self,
        over: &Over<'_>,
        eval: &mut Eval<'_, K>,
        (patterns, parts): (&[TermId], &[TermId]),
        bound: Vec<Binding>,
    ) -> Vec<Binding> {
        let mut bound = bound;
        for (&pattern, &part) in patterns.iter().zip(parts) {
            let Ok(value) = self.held.held(part).or_else(|_| eval.value(part)) else {
                return Vec::new();
            };
            bound = (bound.into_iter())
                .flat_map(|one| self.matched(over, eval, (pattern, &value), Some(part), one))
                .collect();
        }
        bound
    }

    /// Whether what `instance` says fails in the model, or comes to a call it has no
    /// value for.
    fn is_unmet(&self, stated: &Quantified, instance: &Instance) -> bool {
        let mut eval = self.held.computing(self.model, None);
        let at: Option<Vec<(TermId, Value)>> = (stated.law.vars().iter())
            .zip(instance.values())
            .map(|(&var, &with)| Some((var, self.held.held(with).ok()?)))
            .collect();
        at.is_some_and(|at| eval.holds_where(&at, stated.law.body()) != Ok(true))
            || eval.reads_untold_call()
    }

    /// Whether what `instance` says fails of the value of the call `wrong`. A
    /// definition tells it only where its reading comes to no call the tree
    /// does not hold, since such a call would have to be told in its turn.
    fn tells(&self, stated: &Quantified, wrong: &Wrong, instance: &Instance) -> bool {
        let at: Option<Vec<(TermId, Value)>> = (stated.law.vars().iter())
            .zip(instance.values())
            .map(|(&var, &with)| Some((var, self.held.held(with).ok()?)))
            .collect();
        let mut eval = self.held.computing(self.model, Some(wrong));
        at.is_some_and(|at| eval.holds_where(&at, stated.law.body()) == Ok(false))
            && (stated.law.unfolds() != Unfolds::Reached || !eval.reads_new_call())
    }

    /// What `bound` grows to where `pattern` has `value`, the value of `term`
    /// where one is given: a variable is a term of that value, and a list
    /// written or joined has its parts one after another.
    fn matched(
        &self,
        over: &Over<'_>,
        eval: &mut Eval<'_, K>,
        (pattern, value): (TermId, &Value),
        term: Option<TermId>,
        bound: Binding,
    ) -> Vec<Binding> {
        if let Some(known) = over.bound_to(pattern, &bound) {
            let holds = self.held.held(known).as_ref() == Ok(value);
            return if holds { vec![bound] } else { Vec::new() };
        }
        if over.vars.contains(&pattern) {
            let named = term.or_else(|| self.named(self.store.sort(pattern), value));
            let mut bound = bound;
            let fits = named.is_some_and(|t| over.bind(self.store, pattern, t, &mut bound));
            return if fits { vec![bound] } else { Vec::new() };
        }
        if self.store.get(pattern).free.is_empty() {
            let holds = eval.value(pattern).as_ref() == Ok(value);
            return if holds { vec![bound] } else { Vec::new() };
        }
        if let Some(term) = term {
            let mut written = bound.clone();
            if over.bind(self.store, pattern, term, &mut written) {
                return vec![written];
            }
        }
        let (Some((op, parts)), Value::Seq(items)) = (self.store.seq_app(pattern), value) else {
            return Vec::new();
        };
        match (op, parts) {
            (SeqOp::Listed, parts) if parts.len() == items.len() => {
                let mut grown = vec![bound];
                for (&part, item) in parts.iter().zip(items) {
                    grown = (grown.into_iter())
                        .flat_map(|one| self.matched(over, eval, (part, item), None, one))
                        .collect();
                }
                grown
            }
            (SeqOp::Moves(Moving::Join), &[first, rest]) => (0..=items.len())
                .flat_map(|cut| {
                    let (before, after) = items.split_at(cut);
                    let (before, after) = (Value::Seq(before.into()), Value::Seq(after.into()));
                    let begun = self.matched(over, eval, (first, &before), None, bound.clone());
                    (begun.into_iter())
                        .flat_map(|one| self.matched(over, eval, (rest, &after), None, one))
                        .collect::<Vec<_>>()
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A term of `sort` the model gives `value`.
    fn named(&self, sort: Sort, value: &Value) -> Option<TermId> {
        let named = self.named.get_or_init(|| {
            let mut named = HashMap::new();
            for t in self.held.terms().chain(self.model.atom_terms()) {
                if self.store.get(t).free.is_empty()
                    && let Ok(value) = self.held.held(t)
                {
                    named.entry((self.store.sort(t), value)).or_insert(t);
                }
            }
            named
        });
        named.get(&(sort, value.clone())).copied()
    }
}
