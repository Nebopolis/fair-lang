//! What a run starts with: the rules of a state each state it starts in meets,
//! and of those, the ones that bear on a rule through the places they read. Each
//! step keeps them, so a value given between two steps is given them too.

use std::collections::BTreeSet;

use fair_base::Parts as _;
use fair_names::symbols::{Group as _, MachineId, RuleId, Sym};
use fair_terms::{Owed, Terms};
use fair_types::kind::TyId;

use super::Modelled;
use super::declared::{Declared, ObligationRef, kind};
use super::handles::{MachineRef, StepRef, asked, field_ty};
use super::machine::{MachineRule, StepCase};
use super::place::{Place, Reach};
use super::rests::owner_of;
use crate::form::{BodyKey, Does};
use crate::route::NotAsked;
use crate::term::Opened;

/// Which rules a rule is given to where a run starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GivenTo {
    /// Each: it is a fact of the outside world, and no goal asks it.
    Every,
    /// Each of a machine, and those of its own kind after it by name: nothing
    /// in the design changes what it reads.
    Later,
    /// Those of a machine after it by name.
    LaterOfMachines,
}

/// A rule of a state that each state a run starts in meets.
#[derive(Clone, Debug)]
pub(super) struct AtStart {
    rule: RuleId,
    /// The machine it stands under.
    under: Option<MachineId>,
    /// That machine where it runs many instances and the rule reads the one it
    /// is of.
    of_each: Option<MachineId>,
    /// The places it reads, the instances it is of and what a type holds to a
    /// condition with one of them among them.
    reads: Reach,
    to: GivenTo,
    /// Whether it stands under a machine with one instance that may exit, after
    /// which it need not hold.
    ends: bool,
    /// Whether nothing in the design changes what it reads, so that it holds
    /// between two calls of a step too.
    stays: bool,
    /// Whether it says something only where a value of a state meets the
    /// condition a type asks of it, in its own text or in one that it reads.
    asks: bool,
}

/// What is known of the state in which a value is given where a type asks a
/// condition of it.
#[derive(Clone, Debug)]
pub struct GivenIn<'m> {
    /// The machine whose instance the names there read, none where they read none.
    pub machine: Option<MachineRef<'m>>,
    /// The steps the value is given in, one of which leaves the state: none where
    /// that is not known.
    pub steps: Vec<StepRef<'m>>,
    /// The rules that hold there and bear on the value, or on the condition.
    pub rules: Vec<StartRule<'m>>,
}

impl GivenIn<'_> {
    /// The instance that the names there read.
    #[must_use]
    pub fn instance(&self) -> Place {
        self.machine.map_or_else(Place::doer, |of| of.doer())
    }
}

/// A rule of a state, as it is given where a run starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StartRule<'m> {
    /// The rule.
    pub rule: RuleId,
    /// The machine it stands under where that runs many instances and the rule
    /// reads the one it is of.
    pub each: Option<MachineRef<'m>>,
    /// Whether a goal asks it of the states a run starts in.
    is_asked: bool,
    /// Whether a run may come to where it need not hold.
    ends: bool,
}

/// One state a rule has to hold in for a run to start, and the rules of a state
/// that bear on it there.
#[derive(Clone, Debug)]
pub struct Start<'m> {
    /// The machines in an initial state, each instance of one that runs many.
    pub first: Vec<MachineRef<'m>>,
    /// The machines that run many instances and have one there, in an initial
    /// state.
    pub there: Vec<MachineRef<'m>>,
    /// The rules given, the one asked last.
    pub rules: Vec<StartRule<'m>>,
    /// The machines the rules read, the one asked first.
    machines: Vec<MachineRef<'m>>,
}

impl<'m> Start<'m> {
    /// It with an instance of each machine that runs many, which holds only
    /// where each of [`Start::each`] does.
    #[must_use]
    pub fn at_once(&self) -> Start<'m> {
        Start {
            there: self.many().collect(),
            ..self.clone()
        }
    }

    /// The states the rule has to hold in, one at a time: one a run starts in,
    /// one it starts in with an instance of each machine that runs those it
    /// starts with alone, and one where an instance comes to each other.
    #[must_use]
    pub fn each(&self) -> Vec<Start<'m>> {
        let (later, first): (Vec<_>, Vec<_>) = self.many().partition(MachineRef::gains);
        let mut each = vec![self.clone()];
        each.extend(first.into_iter().map(|of| Start {
            there: vec![of],
            ..self.clone()
        }));
        if self.rules.last().is_some_and(|asked| !asked.ends) {
            let lasting = self.rules.iter().filter(|one| !one.ends);
            each.extend(later.into_iter().map(|of| Start {
                first: Vec::new(),
                there: vec![of],
                rules: lasting.clone().copied().collect(),
                machines: self.machines.clone(),
            }));
        }
        each
    }

    fn many(&self) -> impl Iterator<Item = MachineRef<'m>> + '_ {
        let runs_many = |of: &MachineRef<'m>| of.collection().is_some();
        self.machines.iter().copied().filter(runs_many)
    }

    /// Whether nothing but the rule asked says what the state is.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.rules.len() < 2 && self.machines.is_empty()
    }

    /// Whether another goal asks `rule` of a state a run starts in.
    #[must_use]
    pub fn is_asked_apart(&self, rule: RuleId) -> bool {
        let mut others = self.rules.iter().rev().skip(1);
        others.any(|one| one.rule == rule && one.is_asked)
    }

    /// Each rule and each machine it is of, in turn, with how it is of it.
    pub fn parts(&self) -> impl Iterator<Item = (Sym, [bool; 2])> + '_ {
        let machines = self.machines.iter();
        let machines = machines.map(|one| (one.declared().sym(), [one.gains(), one.ends()]));
        let rules = self.rules.iter();
        machines.chain(rules.map(|one| (one.rule.symbol(), [one.is_asked, one.ends])))
    }
}

impl MachineRule {
    /// Whether it is a rule of a state that a run of `machine` starts by: its
    /// own or one of no machine, and one that asks something.
    pub(super) fn is_at_start(&self, machine: MachineId, model: &Modelled) -> bool {
        self.over.is_state()
            && self.of.is_none_or(|of| of == machine)
            && !(model.not_asked(self.rule)).is_some_and(|not| not.allowed())
    }
}

impl<'m> MachineRef<'m> {
    /// Whether it runs one instance, which may exit.
    fn ends(&self) -> bool {
        self.collection().is_none() && self.steps().any(|step| step.exits())
    }

    /// Whether something in the design writes the whole of the collection it
    /// runs over, so that an instance may come after a run starts.
    fn gains(&self) -> bool {
        let Some(each) = self.collection() else {
            return false;
        };
        let adds = |reach: &Reach| reach.touches(|one| one.holds(each));
        let alone = self.model.changed_alone();
        adds(&alone.by_ops)
            || adds(&alone.by_calls)
            || self.model.modelled_machines().any(|machine| {
                let steps = &machine.of.steps;
                steps.ids().any(|id| adds(&steps.get(id).writes))
            })
    }

    /// What the rule `rule` of a state is asked with where a run of this machine
    /// starts: of the rules before it by name, those over what nothing changes
    /// and those the outside world answers for, each that reads a place it does, or that
    /// one of those does.
    #[must_use]
    pub fn starts_with(&self, rule: RuleId) -> Start<'m> {
        self.model.start_of(rule, Some(*self))
    }
}

impl<'m> ObligationRef<'m> {
    /// The machine whose instance the names of its body read: the one of a
    /// transition, and the one a rule stands under.
    fn machine(&self) -> Option<MachineRef<'m>> {
        let id = match self.of {
            BodyKey::Transition(_) => MachineId::of(self.owed.value.body().owner())?,
            BodyKey::Rule(rule) => {
                let viewed = self.model.bodies().view(rule)?;
                self.model.bodies().route(viewed).machine()?
            }
            BodyKey::Fn(_)
            | BodyKey::Method(_)
            | BodyKey::Definition(_)
            | BodyKey::Refinement(_)
            | BodyKey::Value(_)
            | BodyKey::Effect(_)
            | BodyKey::MethodFrame(_)
            | BodyKey::Frame(_)
            | BodyKey::Attribute(_) => return None,
        };
        self.model.machine(id)?.ok()
    }

    /// The places written, where it is given, since a state between two steps:
    /// none in a rule over such states and before the first call of a step, and
    /// before a later one what the calls before it write. No answer where that is
    /// not known: a call made anywhere in a step comes to a function or an effect.
    fn written_since(&self, doer: &Place) -> Option<Reach> {
        let bodies = self.model.bodies();
        match self.of {
            BodyKey::Rule(rule) => {
                let stands = bodies.view(rule)?.parts().parts.callee();
                stands.is_none().then_some(Reach::NOTHING)
            }
            BodyKey::Transition(line) => {
                let viewed = bodies.view(line)?;
                let text = self.owed.value.body();
                let is_in = |call| text.term(call).descendants().contains(&self.owed.value);
                let mut written = Reach::NOTHING;
                for case in &viewed.parts().cases {
                    let mut calls = case.does.iter().map(Does::call);
                    if let Some(nth) = calls.position(|call| call.is_some_and(is_in)) {
                        let effects = &self.model.model.effects;
                        let ours = (text.owner(), doer);
                        let calls = effects.calls(self.model, viewed, ours, &case.does);
                        for call in calls.iter().take(nth) {
                            written.join(call.writes().clone());
                        }
                    }
                }
                Some(written)
            }
            BodyKey::Fn(_)
            | BodyKey::Method(_)
            | BodyKey::Definition(_)
            | BodyKey::Refinement(_)
            | BodyKey::Value(_)
            | BodyKey::Effect(_)
            | BodyKey::MethodFrame(_)
            | BodyKey::Frame(_)
            | BodyKey::Attribute(_) => None,
        }
    }

    /// What is known of the state it is given in. Each rule of a state holds
    /// between two steps, and after a call of a step still, where no call before
    /// wrote what it reads. One that says something only where such a value meets
    /// a condition is given to a step alone, which no rule rests on.
    #[must_use]
    pub fn given_in(&self) -> GivenIn<'m> {
        let machine = self.machine();
        let line = match self.of {
            BodyKey::Transition(line) => Some(line),
            _ => None,
        };
        let doer = machine.map_or_else(Place::doer, |of| of.doer());
        let text = self.owed.value.body();
        let mut read = self.model.reads_where(text, [self.owed], &doer);
        let written = self.written_since(&doer);
        let is_kept = |reads: &Reach| written.as_ref().is_some_and(|by| !by.meets(reads));
        let symbols = self.model.signed().names().symbols();
        let from = symbols.module_of(text.owner());
        let mut rules = Vec::new();
        if read.touches(|place| !place.root().given_by_call()) {
            let ours = machine.map(|of| of.of.machine);
            let holds = |one: &&AtStart| {
                (line.is_some() || !one.asks)
                    && (!one.ends || one.under == ours)
                    && (one.stays || is_kept(&one.reads))
                    && symbols.seen_from(one.rule.symbol(), from)
            };
            let given = self.model.at_starts().iter().filter(holds);
            rules = read.gather(given.collect(), |one| &one.reads);
        }
        rules.sort_by_key(|one| symbols.path(one.rule.symbol()));
        let mut steps = Vec::new();
        if let (Some(of), Some(line)) = (machine, line)
            && is_kept(&[of.of.state.clone()].into_iter().collect())
        {
            let all = &of.of.steps;
            let is_here = |case: &StepCase| case.step == line;
            let here = all.ids();
            let here = here.filter(|id| all.get(*id).line.as_ref().is_some_and(is_here));
            steps.extend(here.map(|id| of.step(id)));
        }
        let rules = rules.into_iter().map(|one| self.model.start_rule(one));
        GivenIn {
            machine,
            steps,
            rules: rules.collect(),
        }
    }
}

impl Modelled {
    /// Why no goal asks the rule `rule`, none where one does.
    fn not_asked(&self, rule: RuleId) -> Option<NotAsked> {
        let viewed = self.bodies().view(rule)?;
        self.bodies().route(viewed).asked().err()
    }

    /// What the rule `rule` over what nothing changes is asked with, none where
    /// it is no such rule.
    #[must_use]
    pub fn rests_with(&self, rule: RuleId) -> Option<Start<'_>> {
        let mut all = self.at_starts().iter();
        all.any(|one| one.rule == rule && one.to == GivenTo::Later)
            .then(|| self.start_of(rule, None))
    }

    /// Each rule a goal asks of a state a run starts in, with what it is asked
    /// with.
    pub fn starts(&self) -> impl Iterator<Item = (Declared<'_, kind::Rule>, Start<'_>)> {
        let mut seen = BTreeSet::new();
        let machines = self.declared::<kind::Machine>();
        let machines = machines.filter_map(|machine| machine.model()?.ok());
        let ours = machines.flat_map(|of| of.start_rules().map(move |rule| (rule, of)));
        let ours = ours.filter(move |(rule, _)| seen.insert(rule.id()));
        let ours = ours.map(|(rule, of)| (rule, of.starts_with(rule.id())));
        let rest = self.unheld_rules();
        ours.chain(rest.filter_map(|rule| Some((rule, self.rests_with(rule.id())?))))
    }

    fn start_of<'m>(&'m self, rule: RuleId, machine: Option<MachineRef<'m>>) -> Start<'m> {
        let all = self.at_starts();
        let nth = all.iter().position(|one| one.rule == rule);
        let asked = nth.and_then(|nth| all.get(nth));
        // Where it is asked, each machine is in an initial state.
        let stands = |machine: &MachineRef<'m>| {
            let of = machine.of;
            of.each.as_ref().unwrap_or(&of.state)
        };
        let mut read: Reach = machine.iter().map(stands).cloned().collect();
        let symbols = self.signed().names().symbols();
        let from = symbols.module_of(rule.symbol());
        let mut left = Vec::with_capacity(all.len());
        for (at, one) in all.iter().enumerate() {
            let is_before = nth.is_some_and(|nth| at < nth);
            let is_given = match one.to {
                GivenTo::Every => true,
                GivenTo::Later => machine.is_some() || is_before,
                GivenTo::LaterOfMachines => machine.is_some() && is_before,
            };
            if Some(at) == nth {
                read.join(one.reads.clone());
            } else if is_given && symbols.seen_from(one.rule.symbol(), from) {
                left.push(one);
            }
        }
        let mut given = read.gather(left, |one| &one.reads);
        given.sort_by_key(|one| symbols.path(one.rule.symbol()));
        let rules = (given.into_iter().chain(asked)).map(|one| self.start_rule(one));
        let is_read = |other: &MachineRef<'m>| {
            Some(*other) != machine && read.touches(|read| read.meets(stands(other)))
        };
        let others = self.modelled_machines().filter(is_read);
        let machines: Vec<_> = machine.into_iter().chain(others).collect();
        Start {
            first: machines.clone(),
            there: Vec::new(),
            rules: rules.collect(),
            machines,
        }
    }

    fn start_rule(&self, one: &AtStart) -> StartRule<'_> {
        StartRule {
            rule: one.rule,
            each: one.of_each.and_then(|of| self.machine(of)?.ok()),
            is_asked: one.to != GivenTo::Every,
            ends: one.ends,
        }
    }

    /// The places that each value of `owed`, all of `text`, what is known where it stands and
    /// what is asked of it read, `doer` being the instance that is read there.
    fn reads_where<'t>(
        &self,
        text: &Terms,
        owed: impl IntoIterator<Item = Owed<'t>>,
        doer: &Place,
    ) -> Reach {
        if text.error().is_some() {
            return Reach::NOTHING;
        }
        let mut terms = Vec::new();
        for owed in owed {
            terms.push(owed.value);
            for fact in owed.facts() {
                fact.parts(&mut |term| terms.push(term));
            }
            let asked = self.bodies().sound(owed.ask.refine);
            terms.extend(asked.iter().flat_map(Opened::roots));
        }
        let effects = &self.model.effects;
        effects.reads_of(self, (text.owner(), doer), terms)
    }

    /// Each declaration whose text gives a value of a state where a type asks a
    /// condition of it.
    fn asking_of_a_state(&self) -> BTreeSet<Sym> {
        let doer = Place::doer();
        let texts = self.bodies().every::<BodyKey>();
        let asking = texts.filter_map(|(key, viewed)| {
            let text = viewed.built();
            let reads = self.reads_where(text, text.owed(), &doer);
            let is_asking = reads.touches(|place| !place.root().given_by_call());
            is_asking.then(|| owner_of(key, text))?
        });
        asking.collect()
    }

    fn at_starts(&self) -> &[AtStart] {
        self.at_start.get_or_init(|| self.every_at_start())
    }

    /// The rules of a state each state a run starts in meets, by name.
    fn every_at_start(&self) -> Vec<AtStart> {
        let asks = self.circles().says_by_types(&self.asking_of_a_state());
        let is_assumed = |rule| matches!(self.not_asked(rule), Some(NotAsked::Assumed));
        let given = |rule, to| if is_assumed(rule) { GivenTo::Every } else { to };
        let mut out: Vec<AtStart> = Vec::new();
        for machine in self.modelled_machines() {
            let of = machine.of;
            for held in &of.rules {
                let is_new = out.iter().all(|one| one.rule != held.rule);
                if !is_new || !held.is_at_start(of.machine, self) {
                    continue;
                }
                let one = machine.doer();
                let each = of.each.as_ref().filter(|_| held.of.is_some());
                let each = each.filter(|_| held.reads.touches(|read| read.meets(&one)));
                let mut reads = self.tied(&held.reads, of.instance);
                reads.join(each.cloned().into_iter().collect());
                out.push(AtStart {
                    rule: held.rule,
                    under: held.of,
                    of_each: each.map(|_| of.machine),
                    reads,
                    to: given(held.rule, GivenTo::LaterOfMachines),
                    ends: held.of.is_some() && machine.ends(),
                    stays: false,
                    asks: asks(held.rule),
                });
            }
        }
        let at_rest = self.resting().into_iter().map(|(rule, reads)| AtStart {
            rule,
            under: None,
            of_each: None,
            reads: self.tied(&reads, None),
            to: given(rule, GivenTo::Later),
            ends: false,
            stays: true,
            asks: asks(rule),
        });
        out.extend(at_rest);
        let symbols = self.signed().names().symbols();
        out.sort_by_key(|one| symbols.path(one.rule.symbol()));
        out
    }

    /// `reads` with each place whose type holds a condition over one of them,
    /// `doer` being the type of the instance that is read.
    fn tied(&self, reads: &Reach, doer: Option<TyId>) -> Reach {
        let mut out = reads.clone();
        let sigs = self.signed().sigs();
        let ty = |place: &Place| field_ty(self, place.root().ty(sigs, doer)?, place.path());
        for read in reads.places().into_iter().flatten() {
            for (place, _, ask) in asked(self, read, ty) {
                out.add(place.under(&ask.fields_read()));
            }
        }
        out
    }
}
