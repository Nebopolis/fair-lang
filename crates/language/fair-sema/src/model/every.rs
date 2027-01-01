//! Design-wide questions shared by lone steps and lifespan end steps:
//! which rules are held at every step, which places hold a value, which
//! rules are given before a step that reads and writes some places, and
//! the shared rule and refinement handles for steps no machine takes.

use std::collections::BTreeSet;

use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{ComponentId, FieldId, Group as _, MachineId, OpId, RuleId, Sym, VarId};
use fair_syntax::NodeRef;
use fair_types::asks::Ask;
use fair_types::kind::TyId;

use super::Modelled;
use super::declared::{Declared, kind};
use super::handles::{MachineRef, WrittenRefinement, asked_of_each, field_ty};
use super::machine::{HeldWhen, Within, is_near, kept_reads, stood};
use super::place::{Place, Reach, Root};
use super::rests::GoalOf;
use crate::route::held_when;

/// Whether a rule is asked at a step, why it is asked elsewhere or kept by scope,
/// or why it cannot be asked across the step (which the checker reports as an error).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use = "every step decision must handle Asked, Elsewhere, and Cannot"]
pub enum StepAsk {
    /// The step asks this rule.
    Asked,
    /// Not asked at this step, for an explicit reason (kept by scope or asked elsewhere).
    Elsewhere(NotHere),
    /// The rule speaks of this step, but cannot be asked across it (an error).
    Cannot(CannotAsk),
}

/// Valid reasons a rule is not asked at a particular step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotHere {
    /// `otherwise refuse` takes no step.
    NoStep,
    /// The step rests on an error (already reported) and the rule is beside the machine.
    StepOnError,
    /// State rule whose read places are not written by this step (guide section 13, Scope).
    Unwritten,
    /// State rule asked of two instances via `member_rules`.
    AskedOfMembers,
    /// State rule of an exiting one-instance machine (or reading only that exiting instance).
    InstanceExited,
    /// Step or event rule whose occasion does not match this step's completed events.
    OtherOccasion,
    /// Rule is outside this step's scope (e.g. another machine, component, or lifespan).
    OutOfScope,
    /// Lifespan end or cut: rule reads only places reset by the lifespan (speaks of one life).
    OneLife,
    /// Lifespan end or cut: start-outcome rule (`:=` / `:∈`), asked via `CanTake`.
    StartOutcome,
    /// Graded `may`, asked via `CanTake` where it states an outcome, else requires nothing.
    Allowed,
    /// Rule reads no place (law over consts/functions), asked once by `unheld_rules` or `start_rules`.
    NoPlace,
}

/// Why a rule that speaks of a step cannot be asked across it (reported as an error).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CannotAsk {
    /// A step rule reads an exiting instance primed across an exit step, which leaves no
    /// instance to read after the step.
    ExitsInstance,
}

/// A step that no machine takes: a lone step or a lifespan end step.
pub trait Unmachined<'m>: Copy {
    /// The model it is of.
    fn model(&self) -> &'m Modelled;

    /// Where the design states it.
    fn at(&self) -> NodeRef;

    /// The op it takes, if any.
    fn op(&self) -> Option<OpId> {
        None
    }

    /// What type-check goal it shows, where it is a provider's definition.
    fn shows_types(&self) -> Option<GoalOf> {
        None
    }
}

/// A rule a step no machine takes is asked to keep.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Keeps {
    pub(super) rule: RuleId,
    /// Whether it is of one state, and not of what a step does.
    pub(super) is_state: bool,
    /// The machine of whose many instances it is asked of any one.
    pub(super) any: Option<MachineId>,
}

/// A rule of the design asked across an unmachined step `S`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AskedRule<'m, S> {
    pub(super) step: S,
    pub(super) keeps: &'m Keeps,
}

impl<'m, S: Unmachined<'m>> AskedRule<'m, S> {
    /// The step it is asked across.
    #[must_use]
    pub const fn step(&self) -> S {
        self.step
    }

    /// The rule.
    #[must_use]
    pub fn rule(&self) -> Declared<'m, kind::Rule> {
        Declared::of(self.step.model(), self.keeps.rule.symbol())
    }

    /// Whether it is of one state, and not of what a step does.
    #[must_use]
    pub const fn is_state(&self) -> bool {
        self.keeps.is_state
    }

    /// The machine of whose many instances it is asked of any one.
    #[must_use]
    pub fn any(&self) -> Option<MachineRef<'m>> {
        self.step.model().machine(self.keeps.any?)?.ok()
    }
}

/// A refinement an unmachined step `S` is asked to leave true: one the type
/// of a place it writes asks, or of a place that holds one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AskedRefinement<'m, S> {
    pub(super) step: S,
    pub(super) written: WrittenRefinement<'m>,
}

impl<'m, S: Copy> AskedRefinement<'m, S> {
    /// The step it is asked of.
    #[must_use]
    pub const fn step(&self) -> S {
        self.step
    }

    /// The refinement, of the place whose type asks it.
    #[must_use]
    pub const fn written(&self) -> &WrittenRefinement<'m> {
        &self.written
    }
}

/// A rule of the design or std that every step is held to.
pub(super) struct Everywhere {
    pub(super) rule: RuleId,
    pub(super) reads: Reach,
    pub(super) is_state: bool,
    /// Whether it says something of each step it is of, whatever that writes:
    /// one of what steps leave, under no machine.
    pub(super) is_of_any_step: bool,
    /// The machine it stands under and the collection of its instances, where
    /// it reads one of many.
    pub(super) many: Option<(MachineId, Place)>,
}

/// A place of the design that holds a value of a type.
pub(super) struct Holding {
    pub(super) place: Place,
    pub(super) ty: TyId,
    /// The machine of whose many instances it is one, or a part of one.
    pub(super) member: Option<MachineId>,
}

/// Each rule of the design or of std that is held at every step: of a state,
/// or of what any step does. One on an event or an op is held at the steps
/// that take it.
pub(super) fn every_rule(model: &Modelled) -> Vec<Everywhere> {
    let mut every = Vec::new();
    for (rule, viewed) in model.bodies().every::<RuleId>() {
        let parts = &viewed.parts().parts;
        let route = model.bodies().route(viewed);
        let (decision, over) = classify_every_rule(parts, &route, viewed.opened().is_ok());
        match decision {
            StepAsk::Asked => {}
            StepAsk::Elsewhere(_) | StepAsk::Cannot(_) => continue,
        }
        let Some(over) = over else {
            continue;
        };
        let of = parts.machine();
        let doer = of.map_or_else(Place::doer, |of| Place::instance(model, of));
        let reads = kept_reads(model, &model.model().effects, viewed, &doer);
        // One that reads no place is a law over consts/functions, asked once by `unheld_rules`
        // or `start_rules`.
        let ask = if reads.places().is_some_and(BTreeSet::is_empty) {
            StepAsk::Elsewhere(NotHere::NoPlace)
        } else {
            StepAsk::Asked
        };
        match ask {
            StepAsk::Asked => {}
            StepAsk::Elsewhere(_) | StepAsk::Cannot(_) => continue,
        }
        let reads_one = reads.touches(|read| read.meets(&doer));
        let many = of.filter(|_| reads_one).and_then(|of| {
            let each = model.machine(of)?.ok()?.collection()?.clone();
            Some((of, each))
        });
        let is_state = matches!(over, HeldWhen::State);
        every.push(Everywhere {
            rule,
            reads,
            is_state,
            is_of_any_step: !is_state && of.is_none(),
            many,
        });
    }
    every
}

fn classify_every_rule(
    parts: &crate::form::RuleParts,
    route: &crate::route::Route<'_>,
    is_sound: bool,
) -> (StepAsk, Option<HeldWhen>) {
    if !is_sound {
        return (StepAsk::Elsewhere(NotHere::StepOnError), None);
    }
    if route.asked().is_err_and(|not| not.allowed()) {
        return (StepAsk::Elsewhere(NotHere::Allowed), None);
    }
    if parts.names_steps() || parts.ops().next().is_some() {
        return (StepAsk::Elsewhere(NotHere::OtherOccasion), None);
    }
    if !stood(parts.stands(), |_| true, || true, false) {
        return (StepAsk::Elsewhere(NotHere::OutOfScope), None);
    }
    let Some(over) = route.held_depth().and_then(|depth| held_when(depth, None)) else {
        return (StepAsk::Elsewhere(NotHere::OutOfScope), None);
    };
    (StepAsk::Asked, Some(over))
}

/// Whether a design-wide rule `held` is asked across a lone step writing `written`
/// and standing at `near`.
pub(super) fn lone_rule_ask(
    model: &Modelled,
    held: &Everywhere,
    written: &Reach,
    clock: &Reach,
    near: (Option<ComponentId>, Sym),
) -> StepAsk {
    let symbols = model.signed().names().symbols();
    // One of many instances is what the collection says it is.
    let is_of = |(_, each): &(MachineId, Place)| written.touches(|one| one.meets(each));
    let is_written = held.reads.meets(written) || held.many.as_ref().is_some_and(is_of);
    let is_timed = held.reads.meets(clock);
    let is_of_all = held.is_of_any_step && !is_timed && symbols.component_of(held.rule).is_none();
    let is_asked_near = (is_timed || held.is_of_any_step) && is_near(model, held.rule, near);
    if is_written || is_of_all || is_asked_near {
        StepAsk::Asked
    } else if held.is_state {
        StepAsk::Elsewhere(NotHere::Unwritten)
    } else {
        StepAsk::Elsewhere(NotHere::OutOfScope)
    }
}

/// Each place of the design that holds a value: each var and each instance
/// of a machine, and each field of one, at any depth.
pub(super) fn every_place(model: &Modelled) -> Vec<Holding> {
    let mut every = Vec::new();
    let symbols = model.signed().names().symbols();
    for var in symbols.design_ids().filter_map(VarId::of) {
        if let Ok(ty) = model.signed().sigs().of(var) {
            let place = Place::at(Root::of(StatePlace::Var(var)), &[]);
            fields_of(model, (&place, *ty), None, &mut Vec::new(), &mut every);
        }
    }
    for (id, machine) in model.model().machines.modelled(Within::Own) {
        let machine = MachineRef::of(model, machine);
        let doer = machine.doer();
        if let Some(ty) = machine.instance_ty().filter(|_| doer.root().is_instance()) {
            let member = machine.collection().map(|_| id);
            fields_of(model, (&doer, ty), member, &mut Vec::new(), &mut every);
        }
    }
    every
}

/// Adds `place`, of the type `ty`, and each field of it that is no part of a
/// type in `within`.
fn fields_of(
    model: &Modelled,
    (place, ty): (&Place, TyId),
    member: Option<MachineId>,
    within: &mut Vec<TyId>,
    every: &mut Vec<Holding>,
) {
    let signed = model.signed();
    let ty = signed.types().unrefined(ty);
    if within.contains(&ty) {
        return;
    }
    every.push(Holding {
        place: place.clone(),
        ty,
        member,
    });
    let Some(record) = signed.types().ty(ty).laid_out_by() else {
        return;
    };
    let Some(Ok(fields)) = signed.names().layouts().fields_of(record) else {
        return;
    };
    let fields: Vec<FieldId> = fields.collect();
    within.push(ty);
    for field in fields {
        if let Some(of_field) = field_ty(model, ty, &[field]) {
            fields_of(
                model,
                (&place.under(&[field]), of_field),
                member,
                within,
                every,
            );
        }
    }
    within.pop();
}

/// Records `held` among the rules `keeps` asked across a step changing `member`
/// (whose collection reach is `each`), adding its reads to `read`.
pub(super) fn keep_every(
    held: &Everywhere,
    member: Option<MachineId>,
    each: Option<&Reach>,
    keeps: &mut Vec<Keeps>,
    read: &mut Reach,
) {
    // One of every place is asked as it stands, and brings in no other.
    if held.reads.places().is_some() {
        read.join(held.reads.clone());
    }
    let keep = |any| Keeps {
        rule: held.rule,
        is_state: held.is_state,
        any,
    };
    let many = held.many.as_ref().map(|(of, _)| *of);
    let is_own = many.is_some() && many == member;
    if is_own || many.is_none() {
        keeps.push(keep(None));
    }
    // One that reads the others of its collection may break of one that is not changed.
    let reads_others = || each.is_some_and(|each| held.reads.meets(each));
    if many.is_some() && (!is_own || reads_others()) {
        keeps.push(keep(many));
    }
}

/// The state rules from `everywhere` given before a step that reads `read`
/// and is asked to keep `keeps`.
pub(super) fn before_rules(
    everywhere: &[Everywhere],
    keeps: &[Keeps],
    read: &mut Reach,
) -> Vec<(RuleId, Option<MachineId>)> {
    let states = everywhere.iter().filter(|held| held.is_state);
    let (told, every): (Vec<_>, Vec<_>) = states.partition(|held| held.reads.places().is_some());
    let is_kept = |held: &&Everywhere| keeps.iter().any(|k| k.rule == held.rule);
    let every = every.into_iter().filter(is_kept);
    let gathered = every.chain(read.gather(told, |held| &held.reads));
    let many = |held: &Everywhere| held.many.as_ref().map(|(of, _)| *of);
    let mut before: Vec<_> = gathered.map(|held| (held.rule, many(held))).collect();
    before.sort_unstable();
    before.dedup();
    before
}

/// Each refinement a write of `writes` may break, where that changes one
/// member of the collection `among`.
pub(super) fn asks_written(
    model: &Modelled,
    writes: &Reach,
    among: Option<(&Place, Option<TyId>)>,
    ty_of: impl Fn(&Place) -> Option<TyId>,
) -> Vec<(Place, TyId, Ask)> {
    let written: Vec<&Place> = writes.places().into_iter().flatten().collect();
    asked_of_each(model, &written, among, ty_of)
}
