//! Design-wide questions shared by lone steps and lifespan end steps:
//! which rules are held at every step, which places hold a value, which
//! rules are given before a step that reads and writes some places, and
//! the shared rule and refinement handles for steps no machine takes.

use std::collections::BTreeSet;

use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{FieldId, Group as _, MachineId, OpId, RuleId, VarId};
use fair_syntax::NodeRef;
use fair_types::asks::Ask;
use fair_types::kind::TyId;

use super::Modelled;
use super::declared::{Declared, kind};
use super::handles::{MachineRef, WrittenRefinement, asked_of_each, field_ty};
use super::machine::{HeldWhen, Within, kept_reads, stood};
use super::place::{Place, Reach, Root};
use super::rests::GoalOf;
use crate::route::held_when;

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
        let is_allowed = route.asked().is_err_and(|not| not.allowed());
        let is_named = parts.names_steps() || parts.ops().next().is_some();
        let is_held = stood(parts.stands(), |_| true, || true, false);
        if !is_held || is_allowed || is_named || viewed.opened().is_err() {
            continue;
        }
        let Some(over) = (route.held_depth()).and_then(|depth| held_when(depth, None)) else {
            continue;
        };
        let of = parts.machine();
        let doer = of.map_or_else(Place::doer, |of| Place::instance(model, of));
        let reads = kept_reads(
            model,
            &model.model().held,
            &model.model().effects,
            viewed,
            &doer,
        );
        // One that reads no place is a law, which no step can break.
        if reads.places().is_some_and(BTreeSet::is_empty) {
            continue;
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
        if let Some(of_field) = field_ty(model, ty, &[super::place::Part::Field(field)]) {
            fields_of(
                model,
                (&place.under_fields(&[field]), of_field),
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
