//! What a call of an effect or an op reaches: the one walk of the calls a step makes, which the
//! flow table and the model both ask. It reads the effects' signatures, the attributes in effect
//! and the elaborated bodies, all of which stand before the flow table is built.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::HasTypes;
use crate::elaborated::{Elaborated, HasTerms};
use crate::form::BodyKey;
use fair_names::symbols::{Group as _, OpId, RuleId, Sym, VariantId};
use fair_terms::{Callee, ReadBy};

use super::effects::{CallSite, Effects, StopsIn};

/// What the design's wait functions answer of its events, ops, and effects.
#[derive(Clone, Default, Debug)]
pub struct WaitSets {
    /// Event variants raised by a `comes_within` function.
    pub timed: BTreeSet<VariantId>,
    /// Ops and effects for which a `not_waited` function answers `true`.
    pub not_waited: BTreeSet<Sym>,
    /// Effects for which a `waits_outside` function answers `true`.
    pub waits_outside: BTreeSet<Sym>,
}

/// How many calls reach a body, which the step waits for and which it does not.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Times {
    pub(super) waited: u32,
    pub(super) unwaited: u32,
}

impl Times {
    pub(super) fn add(&mut self, other: Times) {
        self.waited = self.waited.saturating_add(other.waited);
        self.unwaited = self.unwaited.saturating_add(other.unwaited);
    }
}

/// What one call of an effect or op reaches, asked once for each callee: the bodies its calls
/// are written in, and the `waits_outside` effects it waits on.
#[derive(Clone, Default, Debug)]
pub(super) struct Reached {
    /// Each body, with how many calls reach it. A body is waited for where no `not_waited`
    /// or `waits_outside` callee is on the path to it.
    pub(super) bodies: BTreeMap<BodyKey, Times>,
    /// Each `waits_outside` effect it waits on, in the order reached, with how many calls wait
    /// on it. A `not_waited` effect is not waited for, nor is what it calls.
    pub(super) blocks: Vec<(Sym, u32)>,
}

impl Reached {
    fn body(&mut self, body: BodyKey, waited: bool) {
        let times = self.bodies.entry(body).or_default();
        if waited {
            times.waited = times.waited.saturating_add(1);
        } else {
            times.unwaited = times.unwaited.saturating_add(1);
        }
    }

    /// Takes in what one call inside it reaches: its bodies as waited only where this is, and
    /// what it waits on where this call is not cut off.
    fn take(&mut self, inside: &Reached, waited: bool) {
        for (body, times) in &inside.bodies {
            let times = if waited {
                *times
            } else {
                Times {
                    waited: 0,
                    unwaited: times.waited.saturating_add(times.unwaited),
                }
            };
            self.bodies.entry(*body).or_default().add(times);
        }
        if !waited {
            return;
        }
        for &(effect, times) in &inside.blocks {
            match self.blocks.iter_mut().find(|(e, _)| *e == effect) {
                Some(known) => known.1 = known.1.saturating_add(times),
                None => self.blocks.push((effect, times)),
            }
        }
    }
}

enum WalkWaits<'w> {
    Ignore,
    Check(&'w WaitSets),
}

/// The walk, remembering each callee's answer so that no chain of effects is walked twice.
pub(super) struct Reaching<'a, 'w> {
    typed: &'a Elaborated,
    effects: &'a Effects,
    waits: WalkWaits<'w>,
    known: BTreeMap<Callee, Rc<Reached>>,
    open: BTreeSet<Callee>,
}

impl<'a, 'w> Reaching<'a, 'w> {
    fn new(typed: &'a Elaborated, effects: &'a Effects, waits: WalkWaits<'w>) -> Reaching<'a, 'w> {
        Reaching {
            typed,
            effects,
            waits,
            known: BTreeMap::new(),
            open: BTreeSet::new(),
        }
    }

    pub(super) fn all_calls(typed: &'a Elaborated, effects: &'a Effects) -> Reaching<'a, 'static> {
        Reaching::new(typed, effects, WalkWaits::Ignore)
    }

    pub(super) fn with_waits(
        typed: &'a Elaborated,
        effects: &'a Effects,
        waits: &'w WaitSets,
    ) -> Reaching<'a, 'w> {
        Reaching::new(typed, effects, WalkWaits::Check(waits))
    }

    /// What a call of `callee` reaches; a callee already being walked reaches nothing again.
    pub(super) fn of(&mut self, callee: Callee) -> Rc<Reached> {
        if let Some(known) = self.known.get(&callee) {
            return Rc::clone(known);
        }
        if !self.open.insert(callee) {
            return Rc::default();
        }
        let reached = Rc::new(self.walk(callee));
        self.open.remove(&callee);
        self.known.insert(callee, Rc::clone(&reached));
        reached
    }

    fn walk(&mut self, callee: Callee) -> Reached {
        let mut reached = Reached::default();
        if callee.served().is_some() {
            return reached;
        }
        let sigs = self.typed.signed().sigs();
        // A call on a value through the op's interface makes the calls the op's rules name.
        if let (None, Some((op, _))) = (callee.body(), callee.stepped_on_value(sigs)) {
            let rules = self.contract(op);
            for rule in &rules {
                reached.body(BodyKey::Rule(*rule), true);
            }
            for made in self.named(&rules) {
                let inside = self.of(made);
                reached.take(&inside, true);
            }
            return reached;
        }
        let Some(doer) = callee.doer() else {
            return reached;
        };
        let cut = self.detached(callee);
        let blocking = self.blocks(callee);
        // A blocking effect is one call whose limit caps what it calls.
        let waited = !cut && !blocking;
        reached.body(BodyKey::from(doer), waited);
        for rule in self.effects.signature(callee).rules() {
            reached.body(BodyKey::Rule(*rule), waited);
        }
        if blocking && !cut {
            reached.blocks.push((doer.symbol(), 1));
        }
        for made in self.nested(callee) {
            let inside = self.of(made);
            reached.take(&inside, waited);
        }
        reached
    }

    /// What the calls that ended of the `do` list of `at` reach, its body among them, and
    /// whether the step waits for them, `waited` being whether it waits for the call of `at`.
    pub(super) fn stopped(&mut self, at: StopsIn, waited: bool) -> (Reached, bool) {
        let callee = Callee::from(at.doer);
        let waited = waited && !self.detached(callee) && !self.blocks(callee);
        let mut reached = Reached::default();
        reached.body(BodyKey::from(at.doer), waited);
        let list = self.effects.signature(callee).does().iter().take(at.ended);
        for made in list.filter_map(CallSite::call) {
            let inside = self.of(made.callee);
            reached.take(&inside, waited);
        }
        (reached, waited)
    }

    /// The rules of the contract of `op`, which each call of it through its interface makes.
    fn contract(&self, op: OpId) -> Vec<RuleId> {
        let of = ReadBy::Op(op);
        let promises = self.typed.bodies().promises();
        promises
            .filter(|one| one.of == of)
            .map(|one| one.rule)
            .collect()
    }

    /// Whether `callee` is an op or effect that `not_waited` says its caller goes on without.
    fn detached(&self, callee: Callee) -> bool {
        matches!(self.waits, WalkWaits::Check(waits) if waits.not_waited.contains(&callee.symbol()))
    }

    /// Whether `callee` is an effect that `waits_outside` says waits on something outside.
    fn blocks(&self, callee: Callee) -> bool {
        let Some(effect) = callee.effect() else {
            return false;
        };
        matches!(self.waits, WalkWaits::Check(waits) if waits.waits_outside.contains(&effect.symbol()))
    }

    /// The callees a step makes in the body of the effect or definition `callee`: its `do`
    /// list and the calls its rules name.
    fn nested(&self, callee: Callee) -> Vec<Callee> {
        let signature = self.effects.signature(callee);
        let mut inside: Vec<Callee> = (signature.does().iter())
            .filter_map(|site| Some(site.call()?.callee))
            .collect();
        // A call that a rule of one with a `do` names is one the list makes.
        if !signature.lists_calls() {
            inside.extend(self.named(signature.rules()));
        }
        inside
    }

    /// The callees the `when` and `then` of `rules` name, less the calls a rule only reads.
    fn named(&self, rules: &[RuleId]) -> Vec<Callee> {
        let mut inside = Vec::new();
        for rule in rules {
            let Some(viewed) = self.typed.bodies().view(*rule) else {
                continue;
            };
            let parts = viewed.parts();
            for term in parts.parts.when.into_iter().chain([parts.parts.then]) {
                let (calls, _) = viewed.built().term(term).step_effects(self.typed.signed());
                inside.extend(calls.into_iter().map(|call| call.callee));
            }
        }
        inside
    }
}
