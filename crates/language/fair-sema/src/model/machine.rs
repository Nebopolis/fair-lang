//! The step model of each machine: the values its state and its events
//! take, and its steps. A step is one way the machine moves: one case of
//! a transition for one pattern of the events it takes, or a step the
//! design implies, such as what `otherwise` answers and a restart. Each
//! is built once from the elaborated transitions and the signatures, and
//! the tables a check reads are built with it.

use crate::codes::MachinesCode;
use crate::elaborated::HasTerms;
use crate::form::stands::RuleStands;
use crate::form::{Goes, GoesKey, KeptRule, RuleParts, StepLine, StepOn, StepParts};
use crate::term::{Viewed, Viewing};
use fair_base::{Cited, CitedText, Is, Name, NodePath};
use fair_core_ids::{Layered, NoIds};
use fair_lang_base::{Arena, Diagnosed, Id, Leaf, MapParts, Reported, error_code};
use fair_lang_derive::{Group, Layers};
use fair_names::language::ProcessEvent;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ComponentId, EnumId, Group, MachineId, OpId, RuleId, SubsetId, Sym, Symbols, VariantId,
};
use fair_syntax::{NodeRef, Otherwise};
use fair_terms::{PatId, TermId, Terms};
use fair_types::kind::{TyId, Types};
use fair_types::ways::Unlisted;
use fair_types::{MachineLine, MachineSig, StateSet};
use std::collections::{BTreeMap, BTreeSet};

use super::applied::Applied;
use super::effects::{CallReach, Effects, StopsIn};
use super::flow;
use super::instance_of::Whose;
use super::place::{Place, Reach, ReachesAll, Root};
use super::process::Process;
use crate::flow::FlowItem;
use crate::model::StageGround;
use fair_names::layer::Files;

use super::handles::MachineRef;

/// The values a machine's state or its events take: the variants of an
/// enum, or of the subset its type holds. A refinement on the type is not
/// read, so the sort may hold values the refinement rules out. Only
/// [`FiniteSort::of`] makes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct FiniteSort {
    of: EnumId,
    values: Box<[VariantId]>,
}

impl FiniteSort {
    /// The sort of the type `ty`, or the error that it has none, at `at`.
    pub(crate) fn of<L: HasTerms + ?Sized>(
        files: &Files,
        layer: &L,
        ty: TyId,
        at: NodeRef,
    ) -> Result<FiniteSort, Reported> {
        let none = || {
            let what = "a machine's state and events are of an enum, whose variants it steps over";
            Reported::new(
                error_code!(MachinesCode::Shape),
                files.span(at),
                what.into(),
            )
        };
        let (of, values) = match layer.signed().records().ways(layer.signed().types(), ty) {
            Ok(ways) => ways.enumerated().ok_or_else(none)?,
            Err(Unlisted::Broken(why)) => return Err(why),
            Err(Unlisted::Open) => return Err(none()),
        };
        Ok(FiniteSort { of, values })
    }

    /// Each value, in the order of their ids.
    #[must_use]
    pub(crate) fn values(&self) -> &[VariantId] {
        &self.values
    }
}

/// Where a process stops: after a call of a case's step ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Crash {
    /// The case's step.
    pub(crate) of: StepId,
    /// The case, by its place among its transition's cases.
    pub(crate) case: u32,
    /// The call that ends last, from 0, by its place among those the step
    /// makes at any depth, in the order they end.
    pub(crate) call: u32,
}

/// A step as a finding names it, with each node that makes it held as
/// `P`: its machine, and what makes the step. Only
/// [`super::handles::StepRef::named`] gives one of the model's nodes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, fair_lang_base::MapParts)]
pub struct NamedStep<P> {
    /// The machine's line.
    pub(crate) machine: P,
    /// What makes the step.
    pub(crate) by: NamedBy<P>,
}

/// The step of one case of a transition for one of the events it takes,
/// the transition's line held as `P`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, fair_lang_base::MapParts)]
pub(crate) struct NamedCase<P> {
    /// The transition's line.
    pub(crate) transition: P,
    /// The case, from 0.
    pub(crate) case: u32,
    /// The pattern of the events it takes, from 0.
    pub(crate) on: u32,
}

/// The id of a step among its machine's.
pub(crate) type StepId = Id<Step>;

/// A step that takes a pair: one a transition's case or a served op
/// makes, never one the machine implies. Only the machine's build makes
/// one, where it makes such a step.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct TakerId(StepId);

impl TakerId {
    /// The step it is.
    #[must_use]
    pub(crate) const fn step(self) -> StepId {
        self.0
    }
}

/// The place of one of a machine's states among its sort's values. Only
/// [`StateNth::nth_of`] and [`StateNth::each`] make one, so it is always a
/// state of the sort it was read from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub(crate) struct StateNth(usize);

impl StateNth {
    /// The place of `id` among the values of `sort`, none where it is none of them.
    pub(crate) fn nth_of(sort: &FiniteSort, id: VariantId) -> Option<StateNth> {
        let nth = sort.values().iter().position(|one| *one == id)?;
        Some(StateNth(nth))
    }

    /// Each value of `sort`, in sort order, paired with its place.
    pub(crate) fn each(sort: &FiniteSort) -> impl Iterator<Item = (StateNth, VariantId)> + '_ {
        (sort.values().iter())
            .enumerate()
            .map(|(nth, id)| (StateNth(nth), *id))
    }

    /// Its place, from 0.
    pub(crate) const fn index(self) -> usize {
        self.0
    }
}

/// Makes `step` among `steps`, as a step that takes a pair.
fn alloc_taker(steps: &mut Arena<Step>, step: Step) -> TakerId {
    TakerId(steps.alloc(step))
}

/// The transition a step is a case of, whose body its guard's terms are
/// of, and what the transition takes there.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct StepCase {
    /// The transition.
    pub(crate) step: StepLine,
    /// The event's pattern, or the op served, as the body reads it.
    pub(crate) on: StepOn,
}

/// One event a step takes: the event its guard tests, and the event rules
/// across the step see it taken on (the same event, except a crash step is
/// seen as `crashed`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct StepTake {
    /// The event the step's guard and pattern read.
    pub guard: Event,
    /// The event rules across the step see it taken on.
    pub taken: Event,
}

impl StepTake {
    /// A take where the guard and rules see the same `event`.
    pub(crate) const fn same(event: Event) -> StepTake {
        StepTake {
            guard: event,
            taken: event,
        }
    }
}

/// One way a machine moves.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Step {
    /// What makes it.
    pub by: StepBy,
    /// The transition it is a case of, for a case and a crash after one.
    pub line: Option<StepCase>,
    /// The states it leaves, one set for each the line names.
    pub from: Result<Box<[StateSet]>, Reported>,
    /// The events it takes, with the event rules see it taken on.
    pub on: Result<Box<[StepTake]>, Reported>,
    /// What must hold for it to be taken. An error: the transition's
    /// expressions hold it.
    pub guard: Result<Guard, Reported>,
    /// Its calls, in order.
    pub calls: Box<[CallReach]>,
    /// Each call a crash stops it in the middle of, outermost first: the
    /// last of its calls, and what that makes in turn.
    pub stops_in: Box<[StopsIn]>,
    /// The places its guard, and what it answers, read.
    pub tested: Reach,
    /// The places its guard and its calls read.
    pub reads: Reach,
    /// The places its calls write.
    pub writes: Reach,
    /// Where it goes.
    pub to: Result<Goes, Reported>,
    /// What this step answers when serving an op, if stated via `gives`.
    pub answer: Option<TermId>,
    /// The transition's line, or the machine's for a step it implies.
    pub at: NodeRef,
    /// Whether a case above it with no condition takes every input it
    /// would, so it is never taken.
    pub shadowed: bool,
}

/// One move of a machine's case: the state it leaves, the event it
/// takes, where it goes, and the transition it is written in.
#[derive(Clone, Copy, Debug)]
pub struct MachineMove<'m> {
    pub(super) state: VariantId,
    pub(super) event: Event,
    pub(super) to: &'m Goes,
    pub(super) at: NodeRef,
    /// Whether a transition graded `must` makes it.
    pub(super) is_must: bool,
    pub(super) symbols: &'m Symbols,
}

/// How a move keeps a machine from refining another.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Unrefined {
    /// The other requires it, and the machine leaves it out.
    Dropped,
    /// The other requires it, and the machine only allows it.
    Weakened,
    /// The machine has it, and the other does not allow it.
    Added,
}

impl<'m> MachineMove<'m> {
    /// The name of the state it leaves.
    #[must_use]
    pub fn state_name(&self) -> &'m Name {
        self.symbols.get(self.state.symbol()).name()
    }

    /// The name of the event it takes.
    #[must_use]
    pub fn event_name(&self) -> &'m Name {
        self.symbols.get(self.event.symbol()).name()
    }

    /// The path of the state it leaves.
    #[must_use]
    pub fn state_path(&self) -> NodePath {
        self.symbols.path(self.state.symbol())
    }

    /// The path of the event it takes.
    #[must_use]
    pub fn event_path(&self) -> NodePath {
        self.symbols.path(self.event.symbol())
    }

    /// Where it goes, as a message says it.
    #[must_use]
    pub fn to(&self) -> CitedText<Cited> {
        self.to.said(self.symbols)
    }

    /// The transition it is written in.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.at
    }

    /// What it moves as by the names of its state, its event and its
    /// target: moves with one key are alike.
    pub(super) fn key(&self) -> MoveKey<'m> {
        (
            self.state_name(),
            self.event_name(),
            self.to.key(self.symbols),
        )
    }
}

/// A move's state, event and target, by names.
pub(super) type MoveKey<'s> = (&'s Name, &'s Name, GoesKey<'s>);

/// A rule a machine is held to: one under it, or one of the design whose
/// reads a step of the machine writes or that is of what its steps leave.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct MachineRule {
    /// The rule.
    pub(crate) rule: RuleId,
    /// The machine it stands under, none for one of the design.
    pub(crate) of: Option<MachineId>,
    /// When it is asked.
    pub(crate) over: HeldWhen,
    /// The places it reads.
    pub(crate) reads: Reach,
    /// The places it reads as a step leaves them: all it reads where it is
    /// over one state, else those it primes.
    pub(crate) reads_after: Reach,
}

/// One machine as a transition system. Only the stage that models a
/// design makes one.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct MachineModel {
    pub(crate) machine: MachineId,
    pub(crate) at: NodeRef,
    pub(crate) instance: Option<TyId>,
    pub(crate) state: Place,
    pub(crate) each: Option<Place>,
    pub(crate) sort: FiniteSort,
    pub(crate) events: Option<FiniteSort>,
    pub(crate) line: MachineLine,
    pub(crate) steps: Arena<Step>,
    pub(crate) pairs: BTreeMap<(StateNth, Event), Vec<TakerId>>,
    pub(crate) rules: Box<[MachineRule]>,
    pub(crate) process: Process,
    pub(crate) known: Result<(), Reported>,
}

impl Step {
    /// Whether the process starts again in it, as a restart and a crash have it.
    pub(crate) const fn starts(&self) -> bool {
        match self.by {
            StepBy::Restart | StepBy::Crash(_) => true,
            StepBy::Case(_) | StepBy::Otherwise | StepBy::Served(_) => false,
        }
    }

    /// Every state it may leave.
    pub(crate) fn leaves(&self) -> impl Iterator<Item = VariantId> + '_ {
        let sets = self.from.as_ref().map_or(&[][..], |sets| sets);
        sets.iter().flat_map(|set| set.each().iter().copied())
    }

    /// Each event take of this step.
    pub(crate) fn takes(&self) -> &[StepTake] {
        self.on.as_ref().map_or(&[][..], |on| on)
    }

    /// Each event whose occasion it completes, as rules across it see it
    /// taken: an op it refuses is not served.
    pub(crate) fn completes(&self) -> impl Iterator<Item = Event> + '_ {
        let refuses = self.to.as_ref().is_ok_and(Goes::refuses);
        let taken = self.takes().iter().map(|take| take.taken);
        taken.filter(move |event| !(refuses && matches!(event, Event::Op(_))))
    }

    /// Every event its guard takes.
    pub(crate) fn events(&self) -> impl Iterator<Item = Event> + '_ {
        self.takes().iter().map(|take| take.guard)
    }

    /// Whether it moves the instance out of the state it is in, or may.
    pub(crate) fn moves(&self) -> bool {
        self.to.as_ref().map_or(true, Goes::moves)
    }

    /// What it does to `place`, given the machine's `state` place.
    pub(crate) fn frame(&self, state: &Place, place: &Place) -> Frame {
        if self.moves() && state.meets(place) {
            return Frame::Written;
        }
        self.writes.changes(place)
    }
}

/// Every machine of std and of a design, a design's layer over std's:
/// its model, or the error that it has none.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct MachineModels(pub(super) Layered<MachineTable>);

/// Which layers a scan of the machines reads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Within {
    /// The own layer's: a design's, or std's.
    Own,
    /// Every layer's, the design's and std's.
    Every,
}

/// The machines of one layer.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct MachineTable {
    each: BTreeMap<MachineId, ModelledMachine>,
    pub(super) ambiguous: Unserved,
}

/// Each op that several machines of one home could serve, so none does,
/// with those machines.
type Unserved = BTreeMap<OpId, Box<[MachineId]>>;

impl NoIds for MachineTable {}

/// One machine of a layer: the values its events take and its model,
/// each with why it is not there. A machine whose events have no sort
/// has no model.
#[derive(Clone, Debug, Diagnosed)]
struct ModelledMachine {
    events: Result<Option<FiniteSort>, Reported>,
    model: Result<MachineModel, Reported>,
}

impl MachineModels {
    /// Each machine of `within` that has a model, with it: the one scan of machines with a
    /// model. A machine with none holds its error, which the check of machines shows.
    pub(crate) fn modelled(
        &self,
        within: Within,
    ) -> impl Iterator<Item = (MachineId, &MachineModel)> {
        let tables: Vec<&MachineTable> = match within {
            Within::Own => vec![self.0.own()],
            Within::Every => self.0.layers().collect(),
        };
        let each = tables.into_iter().flat_map(|table| table.each.iter());
        each.filter_map(|(id, each)| Some((*id, each.model.as_ref().ok()?)))
    }

    /// Each machine of the own layer, with the values its events take or
    /// why they have none, whether it has a model or not.
    pub(crate) fn events(
        &self,
    ) -> impl Iterator<Item = (MachineId, Result<Option<&FiniteSort>, &Reported>)> {
        let each = &self.0.own().each;
        each.iter()
            .map(|(id, each)| (*id, each.events.as_ref().map(Option::as_ref)))
    }

    /// Whether several machines of one home of the own layer could each serve `op`.
    pub(crate) fn is_ambiguous(&self, op: OpId) -> bool {
        self.0.own().ambiguous.contains_key(&op)
    }

    /// The model of `machine`, of the layer that declares it, or why it
    /// has none; none where no layer declares it.
    pub(crate) fn get(&self, machine: MachineId) -> Option<Result<&MachineModel, &Reported>> {
        let found = self.0.layers().find_map(|layer| layer.each.get(&machine));
        found.map(|each| each.model.as_ref())
    }

    /// The models of `layer`'s own machines, whose calls `effects` reads,
    /// over those of what `base` stands on, std's for a design.
    pub(crate) fn of<L: HasTerms + ?Sized>(
        files: &Files,
        layer: &L,
        (attrs, effects): (&Applied, &Effects),
        base: &StageGround,
    ) -> MachineModels {
        let bodies = layer.bodies();
        let mut transitions: BTreeMap<MachineId, Vec<(StepLine, Viewed<'_, StepParts>)>> =
            BTreeMap::new();
        for (line, viewed) in bodies.each::<StepLine>() {
            let machine = viewed.parts().machine;
            transitions.entry(machine).or_default().push((line, viewed));
        }
        // A design's steps are held to std's rules as they are to its own.
        let stated: Vec<Viewed<'_, KeptRule>> =
            bodies.every::<RuleId>().map(|(_, viewed)| viewed).collect();
        let process: Vec<Viewed<'_, KeptRule>> = (stated.iter().copied())
            .filter(|rule| process_events(layer, rule.parts()).next().is_some())
            .collect();
        let symbols = layer.signed().names().symbols();
        let servers = Servers::of(layer, &stated);
        let (mut serving, ambiguous) = served(layer, &transitions, &stated, &servers);
        let each = symbols.ids().filter_map(|id| {
            let machine = MachineId::of(id)?;
            let at = symbols.at(machine).into();
            let cx = Build {
                files,
                layer,
                attrs,
                effects,
                machine,
                at,
            };
            let lines = transitions.remove(&machine).unwrap_or_default();
            let events = cx.events();
            let serving = serving.remove(&machine).unwrap_or_default();
            let model = cx.model(&lines, &events, &serving).map(|mut model| {
                cx.stopped(&mut model, &process, &lines);
                model.rules = cx.held(&model, &stated);
                model
            });
            Some((machine, ModelledMachine { events, model }))
        });
        let mut models = MachineModels::start(base, |std| super::HasMachines::machines(std));
        models.0.own_mut().each = each.collect();
        models.0.own_mut().ambiguous = ambiguous;
        models
    }
}

/// The machines at each home, and those of a home with rules of their own
/// on each op.
struct Servers {
    at: BTreeMap<Home, BTreeSet<MachineId>>,
    ruling: BTreeMap<(Home, OpId), BTreeSet<MachineId>>,
}

impl Servers {
    fn of<L: HasTerms + ?Sized>(layer: &L, stated: &[Viewed<'_, KeptRule>]) -> Servers {
        let machines = layer
            .signed()
            .names()
            .symbols()
            .ids()
            .filter_map(MachineId::of);
        let mut at: BTreeMap<Home, BTreeSet<MachineId>> = BTreeMap::new();
        for machine in machines {
            at.entry(flow::home(layer, machine))
                .or_default()
                .insert(machine);
        }
        let mut ruling: BTreeMap<(Home, OpId), BTreeSet<MachineId>> = BTreeMap::new();
        for parts in stated.iter().map(Viewed::parts) {
            let Some(machine) = parts.parts.machine() else {
                continue;
            };
            for op in parts.parts.ops() {
                let home = flow::home(layer, machine);
                ruling.entry((home, op)).or_default().insert(machine);
            }
        }
        Servers { at, ruling }
    }

    /// The machines that may serve `op` at `home`: those with rules on it,
    /// or else every machine of the home. One serves; several are none.
    fn candidates(&self, home: Home, op: OpId) -> Option<&BTreeSet<MachineId>> {
        self.ruling.get(&(home, op)).or_else(|| self.at.get(&home))
    }

    /// Each op that two or more machines of one home have rules on, with them.
    fn ambiguous(&self) -> Unserved {
        let each = self.ruling.iter().filter(|(_, ruling)| ruling.len() > 1);
        each.map(|((_, op), ruling)| (*op, ruling.iter().copied().collect()))
            .collect()
    }
}

/// The rules on ops that serve each machine's steps: its own, and each of
/// no machine whose op goes to the machine's home where no transition of
/// the home takes it, which the one machine with rules on the op, or the
/// home's one machine, serves. With them, each op that several machines
/// of one home could serve, which none does.
fn served<'r, L: HasTerms + ?Sized>(
    layer: &L,
    transitions: &BTreeMap<MachineId, Vec<(StepLine, Viewed<'_, StepParts>)>>,
    stated: &[Viewed<'r, KeptRule>],
    servers: &Servers,
) -> (BTreeMap<MachineId, Vec<Viewed<'r, KeptRule>>>, Unserved) {
    let mut ambiguous = servers.ambiguous();
    let machines = layer
        .signed()
        .names()
        .symbols()
        .ids()
        .filter_map(MachineId::of);
    let homes: BTreeMap<MachineId, Home> = machines
        .map(|machine| (machine, flow::home(layer, machine)))
        .collect();
    let mut taken: BTreeSet<(Home, OpId)> = BTreeSet::new();
    for (machine, lines) in transitions {
        let Some(home) = homes.get(machine) else {
            continue;
        };
        for (_, viewed) in lines {
            for op in viewed.parts().on.iter().filter_map(StepOn::op) {
                taken.insert((*home, op));
            }
        }
    }
    let mut serving: BTreeMap<MachineId, Vec<Viewed<'r, KeptRule>>> = BTreeMap::new();
    for viewed in stated {
        let parts = viewed.parts();
        let ops: Vec<OpId> = parts.parts.ops().collect();
        if ops.is_empty() {
            continue;
        }
        let machines = stood(
            parts.parts.stands(),
            |machine| Some(BTreeSet::from([machine])),
            || {
                let homes = flow::served_by(layer, &parts.parts, viewed.built().owner()).homes();
                let taken = &taken;
                let open = homes.into_iter().flat_map(|home| {
                    let ops = ops.iter().filter(move |op| !taken.contains(&(home, **op)));
                    ops.map(move |op| (home, *op))
                });
                let mut one = BTreeSet::new();
                for (home, op) in open {
                    match servers.candidates(home, op) {
                        Some(each) if each.len() == 1 => one.extend(each.iter().copied()),
                        Some(each) if !each.is_empty() => {
                            ambiguous
                                .entry(op)
                                .or_insert_with(|| each.iter().copied().collect());
                        }
                        Some(_) | None => {}
                    }
                }
                Some(one)
            },
            None,
        );
        let Some(machines) = machines else {
            continue;
        };
        for machine in machines {
            serving.entry(machine).or_default().push(*viewed);
        }
    }
    (serving, ambiguous)
}

impl<L: HasTerms + ?Sized> Build<'_, L> {
    /// A step for each op the machine's rules serve that no transition of
    /// `steps` takes: taken in every state, going nowhere, writing what the
    /// rules' calls write and the places they prime.
    fn served(
        &self,
        steps: &mut Arena<Step>,
        sort: &FiniteSort,
        serving: &[Viewed<'_, KeptRule>],
    ) -> Vec<TakerId> {
        let taken: BTreeSet<Event> = (steps.ids().map(|id| steps.get(id)))
            .flat_map(Step::events)
            .collect();
        let mut ops: BTreeMap<OpId, (Reach, Reach, NodeRef)> = BTreeMap::new();
        for viewed in serving {
            let parts = viewed.parts();
            // A rule with an error states nothing a step does: its error is the finding.
            let (reads, writes) = if viewed.opened().err().is_some() {
                (Reach::NOTHING, Reach::NOTHING)
            } else {
                let terms = said_by(&parts.parts);
                let instance = Place::instance(self.layer, self.machine);
                let mine = (viewed.built().owner(), &instance);
                let reads = self.effects.reads(self.layer, *viewed, mine, &terms);
                let mut writes = self.effects.writes(self.layer, *viewed, mine, &terms);
                writes.join(primed(*viewed, mine.1, &terms));
                (reads, writes)
            };
            let at = self
                .layer
                .signed()
                .names()
                .symbols()
                .at(parts.parts.rule)
                .into();
            for op in parts.parts.ops() {
                if taken.contains(&Event::Op(op)) {
                    continue;
                }
                let entry = ops
                    .entry(op)
                    .or_insert((Reach::NOTHING, Reach::NOTHING, at));
                entry.0.join(reads.clone());
                entry.1.join(writes.clone());
            }
        }
        (ops.into_iter())
            .map(|(op, (reads, writes, at))| {
                alloc_taker(
                    steps,
                    Step {
                        by: StepBy::Served(op),
                        line: None,
                        from: Ok(Box::from([StateSet::Are(sort.values.clone())])),
                        on: Ok(Box::from([StepTake::same(Event::Op(op))])),
                        guard: Ok(Guard::ALWAYS),
                        calls: Box::default(),
                        stops_in: Box::default(),
                        tested: Reach::NOTHING,
                        reads,
                        writes,
                        to: Ok(Goes::STAY),
                        answer: None,
                        at,
                        shadowed: false,
                    },
                )
            })
            .collect()
    }
}

/// std's clock, `now`, which every step advances.
pub(crate) fn clock<L: HasTerms + ?Sized>(layer: &L) -> Reach {
    let now = Place::at(Root::of(StatePlace::Var(layer.vocab().now)), &[]);
    Reach::of_places(BTreeSet::from([now]))
}

/// Whether the rule `rule` is of `component`, or, where it is of none, of the
/// folder of `at`. Every step advances the clock, and a rule that reads it is
/// held by the steps near it alone.
pub(super) fn is_near<L: HasTerms + ?Sized>(
    layer: &L,
    rule: RuleId,
    (component, at): (Option<ComponentId>, Sym),
) -> bool {
    let symbols = layer.signed().names().symbols();
    match symbols.component_of(rule) {
        Some(of) => component == Some(of),
        None => symbols.module_of(rule.symbol()) == symbols.module_of(at),
    }
}

/// The terms of what the rule `rule` says: its `when` and its `then`.
pub(super) fn said_by(rule: &RuleParts) -> Vec<TermId> {
    rule.when.into_iter().chain([rule.then]).collect()
}

/// The places the rule `rule`, whose instance is `doer`, reads, where a step is
/// asked to keep it.
pub(super) fn kept_reads<L: HasTerms + ?Sized>(
    layer: &L,
    effects: &Effects,
    rule: Viewed<'_, KeptRule>,
    doer: &Place,
) -> Reach {
    let parts = &rule.parts().parts;
    let terms = said_by(parts);
    let reads = effects.reads(layer, rule, (rule.built().owner(), doer), &terms);
    // One that turns on no place but by what a function with no body may give is asked by
    // itself, of whatever that gives.
    if reads.places().is_none() && !parts.names_steps() {
        let said = terms.iter().map(|term| rule.built().term(*term));
        if effects.name_no_place(layer, said.collect()) {
            return Reach::NOTHING;
        }
    }
    reads
}

/// The places the terms `terms` of `body` read after the step: each place
/// they prime.
pub(super) fn primed<P: ?Sized>(body: Viewed<'_, P>, doer: &Place, terms: &[TermId]) -> Reach {
    let Viewing::Sound(opened) = body.0 else {
        return Reach::NOTHING;
    };
    let sound = opened.terms;
    let mut places = BTreeSet::new();
    for term in terms {
        for place in sound.term(*term).reads().after {
            if let Some(place) = Place::of(&place, doer) {
                places.insert(place);
            }
        }
    }
    Reach::of_places(places)
}

/// The collection `machine` runs an instance for each member of, none where it
/// runs one.
pub(super) fn runs_for_each(layer: &(impl HasTerms + ?Sized), machine: MachineId) -> Option<Place> {
    let sig = layer.signed().sigs().of(machine).ok()?;
    let (place, fields) = sig.each.as_ref()?;
    Some(Place::at(Root::of(*place), fields))
}

/// What one machine's model is built from.
struct Build<'a, L: ?Sized> {
    files: &'a Files,
    layer: &'a L,
    attrs: &'a Applied,
    effects: &'a Effects,
    machine: MachineId,
    /// The machine's line.
    at: NodeRef,
}

impl<L: HasTerms + ?Sized> Build<'_, L> {
    /// The model, or why the machine has none.
    fn model(
        &self,
        lines: &[(StepLine, Viewed<'_, StepParts>)],
        events: &Result<Option<FiniteSort>, Reported>,
        serving: &[Viewed<'_, KeptRule>],
    ) -> Result<MachineModel, Reported> {
        let (files, layer, at) = (self.files, self.layer, self.at);
        let sig = layer
            .signed()
            .sigs()
            .of(self.machine)
            .map_err(Clone::clone)?;
        let MachineSig { line, instance, .. } = sig;
        let instance = *instance;
        let each = runs_for_each(layer, self.machine);
        let line = line.as_ref().map_err(Clone::clone)?.clone();
        let root = line
            .root
            .map_or_else(|| Root::instance(Whose::of_machine(self.machine)), Root::of);
        let state = Place::at(root, &line.fields);
        let sort = FiniteSort::of(files, layer, line.ty, at)?;
        let events = events.clone()?;
        let mut steps = Arena::new();
        let mut cases: Vec<TakerId> = Vec::new();
        for (line, viewed) in lines {
            cases.extend(self.cases(&mut steps, *line, *viewed, events.as_ref()));
        }
        cases.extend(self.served(&mut steps, &sort, serving));
        let mut pairs: BTreeMap<(StateNth, Event), Vec<TakerId>> = BTreeMap::new();
        for id in &cases {
            let step: &Step = steps.get(id.step());
            for state in step.leaves() {
                let Some(nth) = StateNth::nth_of(&sort, state) else {
                    continue;
                };
                for event in step.events() {
                    pairs.entry((nth, event)).or_default().push(*id);
                }
            }
        }
        self.implied(&mut steps, line.otherwise, &sort, events.as_ref());
        let known = machine_known(&steps, &line);
        let process = Process::of(layer, self.attrs, self.machine, &state);
        Ok(MachineModel {
            machine: self.machine,
            at,
            instance,
            state,
            each,
            sort,
            events,
            line,
            steps,
            pairs,
            rules: Box::default(),
            process,
            known,
        })
    }

    /// The rules `model` is held to, of the rules `rules`: those under it,
    /// those of the design or of std whose reads one of its steps writes,
    /// and those of what a step leaves that one of its steps is asked. A
    /// rule in prose, over the model, or on an op served is not one.
    fn held(&self, model: &MachineModel, rules: &[Viewed<'_, KeptRule>]) -> Box<[MachineRule]> {
        let layer = self.layer;
        let mut written = Reach::of_places(BTreeSet::from([model.state.clone()]));
        let mine = Place::instance(layer, self.machine);
        let instance_place = |place: &Place| mine.holds(place);
        let mut writes_member = false;
        let mut starts_again = false;
        let mut ops: BTreeSet<Event> = BTreeSet::new();
        for step in model.steps.ids().map(|id| model.steps.get(id)) {
            starts_again |= step.starts();
            // A step that rests on an error is asked with the rules its machine is held to
            // without it, and brings in no other.
            if !step.writes.is_unread() {
                written.join(step.writes.clone());
                writes_member |= step.writes.touches(instance_place);
            }
            writes_member |= step.moves() && instance_place(&model.state);
            ops.extend(step.events().filter(|event| matches!(event, Event::Op(_))));
        }
        if writes_member && let Some(each) = &model.each {
            written.join(Reach::of_places(BTreeSet::from([each.clone()])));
        }
        // What happens to a process, of whichever machine it is.
        let process = layer.signed().names().process_events();
        let happens = |on: &Event| matches!(on, Event::Variant(on) if process.case(*on).is_some());
        let mut held = Vec::new();
        for viewed in rules {
            let parts = viewed.parts();
            let Some(read) = layer.bodies().route(*viewed).held_depth() else {
                continue;
            };
            let rule = parts.parts.rule;
            let doer =
                (parts.parts.machine()).map_or_else(Place::doer, |of| Place::instance(layer, of));
            let reads = kept_reads(layer, self.effects, *viewed, &doer);
            // Another machine's rule that names the steps it is asked across
            // names steps of an instance of its own, where it reads one.
            let instance = |place: &Place| place.root().is_instance();
            let reads_one = reads.touches(instance);
            let is_of_its_steps = parts.parts.names_steps() && reads_one;
            // One of many instances is what the collection says it is.
            let many = (parts.parts.machine()).and_then(|of| runs_for_each(layer, of));
            let is_of = |place: &Place| many.as_ref().is_some_and(|each| each.meets(place));
            let shared =
                !is_of_its_steps && (reads.meets(&written) || reads_one && written.touches(is_of));
            // A rule of no machine on an op is held at each step that takes the op.
            let serves = parts.parts.ops().any(|op| ops.contains(&Event::Op(op)));
            let component = flow::home(layer, self.machine).component();
            let is_near = is_near(layer, rule, (component, self.machine.symbol()));
            let clocked = reads.meets(&clock(layer));
            let timed = is_near && clocked;
            let events: Vec<Event> = (parts.parts.on.iter())
                .flat_map(|taken| taken.occasion.events(|of| subset_events(layer, model, of)))
                .collect();
            // What a run does over many steps is the progress check's.
            let named = parts.parts.names_steps().then(|| events.into());
            let Some(over) = crate::route::held_when(read, named) else {
                continue;
            };
            // A step keeps a rule of a state that reads nothing it writes. A rule across
            // steps says something of each step it is of, whatever that writes.
            let covered = (over.across()).is_some_and(|across| {
                let is_of_none = layer
                    .signed()
                    .names()
                    .symbols()
                    .component_of(rule)
                    .is_none();
                let of_any = is_of_none && !(across.is_every() && clocked);
                let mut steps = model.steps.ids().map(|id| model.steps.get(id));
                let takes = |step: &Step| across.takes(step.completes().filter(|on| !happens(on)));
                (is_near || of_any) && steps.any(takes)
            });
            // A start of the process is a step of each machine in it.
            let is_of_starts = process_events(layer, parts).next().is_some();
            let is_every = over.across().is_some_and(Across::is_every);
            let started = is_of_starts && reads.meets(&model.process.holds)
                || is_every && starts_again && reads.meets(&model.process.starts);
            let mine = stood(
                parts.parts.stands(),
                |machine| machine == self.machine || shared,
                || serves || covered || timed || started || reads.meets(&written),
                false,
            );
            if !mine {
                continue;
            }
            let reads_after = match &over {
                HeldWhen::State => reads.clone(),
                HeldWhen::Across(_) => primed(*viewed, &doer, &said_by(&parts.parts)),
            };
            let of = parts.parts.machine();
            held.push(MachineRule {
                rule,
                of,
                over,
                reads,
                reads_after,
            });
        }
        held.into()
    }

    /// A step the machine makes with no transition, on each of `on` from
    /// any state of `sort`, which calls nothing.
    fn uncalled(
        &self,
        sort: &FiniteSort,
        by: StepBy,
        on: Vec<Event>,
        guard: Guard,
        to: Result<Goes, Reported>,
    ) -> Step {
        Step {
            by,
            line: None,
            from: Ok(Box::from([StateSet::Are(sort.values.clone())])),
            on: Ok(on.into_iter().map(StepTake::same).collect()),
            guard: Ok(guard),
            calls: Box::default(),
            stops_in: Box::default(),
            tested: Reach::NOTHING,
            reads: Reach::NOTHING,
            writes: Reach::NOTHING,
            to,
            answer: None,
            at: self.at,
            shadowed: false,
        }
    }

    /// Adds after the cases in `steps` what the line's `otherwise` answers.
    fn implied(
        &self,
        steps: &mut Arena<Step>,
        otherwise: Option<Otherwise>,
        sort: &FiniteSort,
        events: Option<&FiniteSort>,
    ) {
        let cases: Vec<StepId> = steps.ids().collect();
        let ops: BTreeSet<Event> = (cases.iter().map(|id| steps.get(*id)))
            .flat_map(Step::events)
            .filter(|event| matches!(event, Event::Op(_)))
            .collect();
        let variants = events
            .into_iter()
            .flat_map(|ev| ev.values.iter().copied())
            .map(Event::Variant);
        let refuse = otherwise.is_some_and(Otherwise::refuses);
        let stay = otherwise.is_some_and(Otherwise::stays);
        if refuse {
            let on = ops.into_iter().collect();
            steps.alloc(self.uncalled(
                sort,
                StepBy::Otherwise,
                on,
                Guard::UNTAKEN,
                Ok(Goes::REFUSE),
            ));
        }
        if stay {
            let on = variants.collect();
            steps.alloc(self.uncalled(sort, StepBy::Otherwise, on, Guard::UNTAKEN, Ok(Goes::STAY)));
        }
    }

    /// Adds a restart and each crash of `model`, which go to its initial
    /// state, where a rule of `process`, the rules on what happens to a
    /// process, is under the machine or the machine is held to it.
    fn stopped(
        &self,
        model: &mut MachineModel,
        process: &[Viewed<'_, KeptRule>],
        lines: &[(StepLine, Viewed<'_, StepParts>)],
    ) {
        let held = self.held(model, process);
        let ours = |rule: &KeptRule| {
            rule.parts.machine() == Some(self.machine)
                || held.iter().any(|held| held.rule == rule.parts.rule)
        };
        let named: BTreeSet<ProcessEvent> = (process.iter().map(Viewed::parts))
            .filter(|rule| ours(rule))
            .flat_map(|rule| process_events(self.layer, rule))
            .collect();
        let events = self.layer.signed().names().process_events();
        let first = model.line.initial.clone().map(Goes::to_states);
        let cases: Vec<StepId> = model.steps.ids().collect();
        let instance = Place::instance(self.layer, self.machine);
        let ours = (self.machine.symbol(), &instance);
        for role in named {
            let event = Event::Variant(events.variant(role));
            if !role.stops_mid_step() {
                model.steps.alloc(self.uncalled(
                    &model.sort,
                    StepBy::Restart,
                    vec![event],
                    Guard::ALWAYS,
                    first.clone(),
                ));
                continue;
            }
            for id in &cases {
                let case: Step = model.steps.get(*id).clone();
                // Only a case's step makes calls.
                let (Some(nth_case), Some(line)) = (case.by.as_case(), &case.line) else {
                    continue;
                };
                let Some((_, body)) = lines.iter().find(|(one, _)| *one == line.step) else {
                    continue;
                };
                // A crash step keeps its case's guard event, and rules see it taken on `crashed`.
                let crash_on = case.on.as_ref().map_err(Clone::clone).map(|takes| {
                    takes
                        .iter()
                        .map(|one| StepTake {
                            guard: one.guard,
                            taken: event,
                        })
                        .collect()
                });
                let mut ended = 0;
                for (nth, call) in case.calls.iter().enumerate() {
                    let had = ended;
                    for stop in self.effects.stops(self.layer, *body, ours, call) {
                        ended = had + stop.ended;
                        let calls = case.calls[..nth].iter().cloned();
                        let calls: Box<[CallReach]> =
                            calls.chain([call.stopped(stop.writes)]).collect();
                        // It reads what the whole step reads, guard included.
                        let (_, writes) = reach(&Reach::NOTHING, &calls);
                        let crash = Crash {
                            of: *id,
                            case: nth_case,
                            call: ended - 1,
                        };
                        model.steps.alloc(Step {
                            by: StepBy::Crash(crash),
                            on: crash_on.clone(),
                            calls,
                            stops_in: stop.within.into(),
                            writes,
                            to: first.clone(),
                            answer: None,
                            ..case.clone()
                        });
                    }
                }
            }
        }
    }

    /// The values the machine's events take, none when it has no `on` type, or why they have none.
    fn events(&self) -> Result<Option<FiniteSort>, Reported> {
        let sig = self
            .layer
            .signed()
            .sigs()
            .of(self.machine)
            .map_err(Clone::clone)?;
        let Some(on) = sig.on else {
            return Ok(None);
        };
        FiniteSort::of(self.files, self.layer, on, self.at).map(Some)
    }

    /// The steps of one transition: one for each case and each pattern
    /// of the events it takes.
    fn cases(
        &self,
        steps: &mut Arena<Step>,
        line: StepLine,
        viewed: Viewed<'_, StepParts>,
        events: Option<&FiniteSort>,
    ) -> Vec<TakerId> {
        let mut made = Vec::new();
        let (layer, owner) = (self.layer, self.machine.symbol());
        let parts = viewed.parts();
        let failed = viewed.opened().err().cloned();
        let instance = Place::instance(layer, self.machine);
        let mut above: Vec<TermId> = Vec::new();
        let mut shadowed = false;
        for (nth, case) in parts.cases.iter().enumerate() {
            let holds: Vec<TermId> = parts.when.into_iter().chain(case.guard).collect();
            let mine = (owner, &instance);
            let calls = self.effects.calls(layer, viewed, mine, &case.does);
            let to = case.to.clone();
            let tested: Vec<TermId> = holds
                .iter()
                .chain(&above)
                .chain(case.answer.as_ref())
                .copied()
                .collect();
            let tested = self.effects.reads(layer, viewed, mine, &tested);
            let (reads, writes) = reach(&tested, &calls);
            for on in &parts.on {
                // The events a transition that holds an error takes are read as written.
                let read = (layer.signed().types(), layer.signed().names().symbols());
                let (taken, pattern) = triggered(on, read, viewed.built(), events);
                let guard = match &failed {
                    Some(why) => Err(why.clone()),
                    None => Ok(Guard::case_of(
                        holds.clone().into(),
                        above.clone().into(),
                        pattern,
                    )),
                };
                made.push(alloc_taker(
                    steps,
                    Step {
                        by: StepBy::Case(u32::try_from(nth).unwrap_or(u32::MAX)),
                        line: Some(StepCase {
                            step: line,
                            on: on.clone(),
                        }),
                        from: parts.from.clone(),
                        on: taken.map(|events| events.into_iter().map(StepTake::same).collect()),
                        guard,
                        calls: calls.clone().into(),
                        stops_in: Box::default(),
                        tested: tested.clone(),
                        reads: reads.clone(),
                        writes: writes.clone(),
                        to: to.clone(),
                        answer: case.answer,
                        at: parts.at,
                        shadowed: !case.nondet && shadowed,
                    },
                ));
            }
            if !case.nondet {
                // A case with no condition takes every input the cases below would.
                shadowed |= case.guard.is_none();
                above.extend(case.guard);
            }
        }
        made
    }
}

/// Why a machine's case states, events or targets, its initial state or its
/// terminal states did not read: the first such error, recorded once at build.
fn machine_known(steps: &Arena<Step>, line: &MachineLine) -> Result<(), Reported> {
    for step in steps.ids().map(|id| steps.get(id)) {
        if !step.by.is_case() {
            continue;
        }
        step.from.as_ref().map_err(Clone::clone)?;
        step.on.as_ref().map_err(Clone::clone)?;
        step.to.as_ref().map_err(Clone::clone)?;
    }
    line.initial.as_ref().map_err(Clone::clone)?;
    line.terminal.as_ref().map_err(Clone::clone)?;
    Ok(())
}

/// What the guard's reads `read` and the calls `calls` read and write.
fn reach(read: &Reach, calls: &[CallReach]) -> (Reach, Reach) {
    let (mut reads, mut writes) = (read.clone(), Reach::NOTHING);
    for call in calls {
        reads.join(call.reads().clone());
        writes.join(call.writes().clone());
    }
    (reads, writes)
}

/// The events what takes a transition takes, with the pattern that tests
/// them where it can fail.
fn triggered(
    on: &StepOn,
    read: (&Types, &fair_names::symbols::Symbols),
    body: &Terms,
    events: Option<&FiniteSort>,
) -> (Result<Vec<Event>, Reported>, Option<PatId>) {
    match on {
        StepOn::Event(pat) => {
            let values = events.map_or(&[][..], FiniteSort::values);
            let taken = body.pat(*pat).takes_events(read, values);
            let pattern = match &taken {
                Ok((_, true)) => Some(*pat),
                Ok((_, false)) | Err(_) => None,
            };
            (
                taken.map(|(on, _)| on.into_iter().map(Event::Variant).collect()),
                pattern,
            )
        }
        StepOn::Op(served) => {
            let fields = served.fields;
            let tests = fields.map(|pat| body.pat(pat).refutable());
            match tests.transpose() {
                Ok(tests) => (
                    Ok(vec![Event::Op(served.op)]),
                    fields.filter(|_| tests == Some(true)),
                ),
                Err(why) => (Err(why), None),
            }
        }
    }
}

/// What a rule answers by where it stands: `machine` for a machine's
/// rule, `design` for the design's, and `routine` under a routine.
pub(super) fn stood<T>(
    stands: &RuleStands,
    machine: impl FnOnce(MachineId) -> T,
    design: impl FnOnce() -> T,
    routine: T,
) -> T {
    match stands {
        RuleStands::Function(_)
        | RuleStands::Effect(_)
        | RuleStands::MethodFrame(_)
        | RuleStands::Writes(_) => routine,
        RuleStands::Machine(of) => machine(*of),
        RuleStands::Design => design(),
    }
}

/// A step as a finding names it, by what makes the step `id` of `model`.
pub(super) struct Naming<'m> {
    pub(super) machine: MachineRef<'m>,
    pub(super) id: StepId,
}

impl Naming<'_> {
    /// The case at place `case` of the step `of`, with the place of its
    /// pattern among the steps of its transition's case.
    fn case(&self, of: StepId, case: u32) -> NamedCase<NodeRef> {
        let step = self.machine.step(of).step;
        let before = (self.machine.steps())
            .take_while(|other| other.id != of)
            .filter(|other| other.step.at == step.at && other.step.by == step.by);
        NamedCase {
            transition: step.at,
            case,
            on: u32::try_from(before.count()).unwrap_or(u32::MAX),
        }
    }

    /// What makes the step, as a finding names it.
    pub(super) fn named(&self, by: StepBy) -> NamedBy<NodeRef> {
        match by {
            StepBy::Case(nth) => NamedBy::Case(self.case(self.id, nth)),
            StepBy::Otherwise => {
                let to = self.machine.step(self.id).step.to.as_ref().ok();
                NamedBy::Otherwise(
                    to.and_then(Goes::otherwise)
                        .unwrap_or(OtherwiseAnswer::Stays),
                )
            }
            StepBy::Restart => NamedBy::Restart,
            StepBy::Crash(crash) => NamedBy::Crash {
                of: self.case(crash.of, crash.case),
                call: crash.call,
            },
            StepBy::Served(op) => {
                NamedBy::Served(self.machine.model.signed().names().symbols().at(op).into())
            }
        }
    }
}

/// How `otherwise` answers a pair no case takes: it stays, for an event,
/// or refuses, for an op.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub(crate) enum OtherwiseAnswer {
    /// It stays, for an event.
    Stays,
    /// It refuses, for an op.
    Refuses,
}

/// Its word in a finding's key.
impl fair_base::Word for OtherwiseAnswer {
    fn word(&self) -> impl std::fmt::Display + '_ {
        match self {
            OtherwiseAnswer::Stays => "stays",
            OtherwiseAnswer::Refuses => "refuses",
        }
    }
}

/// Whose steps a machine's or a rule's are: a component's, or the
/// implicit component of a folder.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) enum Home {
    /// A component.
    Component(ComponentId),
    /// The implicit component of this folder, which no flow names.
    Folder(Sym),
}

impl Home {
    /// The component, none for a folder.
    pub(crate) const fn component(self) -> Option<ComponentId> {
        match self {
            Home::Component(component) => Some(component),
            Home::Folder(_) => None,
        }
    }

    /// The folder, none for a component.
    pub(crate) const fn folder(self) -> Option<Sym> {
        match self {
            Home::Folder(folder) => Some(folder),
            Home::Component(_) => None,
        }
    }
}

/// What a step does to a place: keeps it, writes it, or may write any
/// place for a reason.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frame {
    /// Nothing the step does writes it: it holds after what it held before.
    Kept,
    /// The step writes it, by its target or by a call.
    Written,
    /// A call may write any place, for this reason.
    Open(ReachesAll),
}

impl Frame {
    /// Whether the place is kept, decided for each.
    #[must_use]
    pub const fn kept(&self) -> bool {
        match self {
            Frame::Kept => true,
            Frame::Written | Frame::Open(_) => false,
        }
    }
}

/// What a case of a transition asks: each of `holds` holds, each of
/// `fails` fails, and the event matches `pattern`, where it tests more
/// than which variant the event is.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct CaseAsks {
    /// The transition's `when` and the case's own condition.
    pub holds: Box<[TermId]>,
    /// The conditions of the cases above it.
    pub fails: Box<[TermId]>,
    /// The event's pattern, where it can fail on a variant it names.
    pub pattern: Option<PatId>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Is)]
#[is(on = Guard)]
pub(crate) enum GuardOf {
    /// Taken where its case's asks hold.
    Case(CaseAsks),
    /// Taken on a pair (state, event) that no case of the machine takes.
    #[is(built = "pub(crate)")]
    Untaken,
    /// Taken whenever its event comes.
    #[is(built = "pub(crate)")]
    Always,
}

/// What must hold for a step to be taken: a case's conditions, nothing,
/// or no case at all.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Guard(pub(crate) GuardOf);

impl Guard {
    /// A case that asks `holds`, the failure of `fails`, and `pattern`.
    pub(crate) const fn case_of(
        holds: Box<[TermId]>,
        fails: Box<[TermId]>,
        pattern: Option<PatId>,
    ) -> Guard {
        Guard(GuardOf::Case(CaseAsks {
            holds,
            fails,
            pattern,
        }))
    }

    /// Whether a case sits below a condition of a case above it, so it may
    /// fail where that one takes the pair, decided for each.
    #[must_use]
    pub(crate) const fn may_fail(&self) -> bool {
        match &self.0 {
            GuardOf::Case(case) => !case.fails.is_empty(),
            GuardOf::Untaken | GuardOf::Always => false,
        }
    }

    /// Whether something must hold beyond the state and the event.
    #[must_use]
    pub(crate) const fn guarded(&self) -> bool {
        match &self.0 {
            GuardOf::Case(case) => {
                !case.holds.is_empty() || !case.fails.is_empty() || case.pattern.is_some()
            }
            GuardOf::Untaken => true,
            GuardOf::Always => false,
        }
    }
}

/// When a rule a machine is held to is asked: in each state, or across
/// steps.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum HeldWhen {
    /// It reads one state: it is assumed before each step, and asked after
    /// each step that writes a place it reads.
    State,
    /// It reads what a step leaves, and is asked across steps.
    Across(Across),
}

impl HeldWhen {
    /// Whether it is held in each state, decided for each.
    #[must_use]
    pub(crate) const fn is_state(&self) -> bool {
        match self {
            HeldWhen::State => true,
            HeldWhen::Across(_) => false,
        }
    }

    /// The steps it is held across, none for a rule of each state.
    #[must_use]
    pub(crate) const fn across(&self) -> Option<&Across> {
        match self {
            HeldWhen::Across(across) => Some(across),
            HeldWhen::State => None,
        }
    }
}

/// What makes a step: a case of a transition, `otherwise`, a restart, a
/// crash, or the machine's rules on an op it serves.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum StepBy {
    /// A case of a transition, by its place among the transition's cases.
    Case(u32),
    /// What `otherwise` answers.
    Otherwise,
    /// The process starts again, the machine in its initial state.
    Restart,
    /// The process stops once the calls a case's step makes up to one have
    /// ended, and starts again.
    Crash(Crash),
    /// The machine's rules on an op no transition takes serve it: the
    /// step does what they state.
    Served(OpId),
}

impl StepBy {
    /// Whether a case of a transition makes it, decided for each.
    #[must_use]
    pub(crate) const fn is_case(self) -> bool {
        match self {
            StepBy::Case(_) => true,
            StepBy::Otherwise | StepBy::Restart | StepBy::Crash(_) | StepBy::Served(_) => false,
        }
    }

    /// The op served, none otherwise.
    pub(crate) const fn served(self) -> Option<OpId> {
        match self {
            StepBy::Served(op) => Some(op),
            StepBy::Case(_) | StepBy::Otherwise | StepBy::Restart | StepBy::Crash(_) => None,
        }
    }

    /// The case's place among its transition's cases, none otherwise.
    pub(crate) const fn as_case(self) -> Option<u32> {
        match self {
            StepBy::Case(nth) => Some(nth),
            StepBy::Otherwise | StepBy::Restart | StepBy::Crash(_) | StepBy::Served(_) => None,
        }
    }
}

/// What makes a step, as a finding names it, each node held as `P`: a
/// case, `otherwise`, a restart, a crash, or the rules that serve an op.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, MapParts)]
pub(crate) enum NamedBy<P> {
    /// The case's step.
    Case(NamedCase<P>),
    /// What `otherwise` answers.
    Otherwise(OtherwiseAnswer),
    /// The process starts again.
    Restart,
    /// The process stops after the calls of a case's step up to one.
    Crash {
        /// The case's step.
        of: NamedCase<P>,
        /// The call that ends last, from 0.
        call: u32,
    },
    /// The machine's rules on the op declared at this node serve it.
    Served(P),
}

/// `case~` and the case's transition, case and events, `otherwise~` and
/// its answer, `restart`, `crash~` and a case's words and the call, or
/// `served~` and the op: each word parted by `~`.
impl<P: fair_base::Word> fair_base::Word for NamedBy<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| match self {
            NamedBy::Case(of) => write!(f, "case~{}", of.word()),
            NamedBy::Otherwise(answer) => write!(f, "otherwise~{}", answer.word()),
            NamedBy::Restart => f.write_str("restart"),
            NamedBy::Crash { of, call } => write!(f, "crash~{}~{}", of.word(), call.word()),
            NamedBy::Served(op) => write!(f, "served~{}", op.word()),
        })
    }
}

/// The machine's place, `~`, and how the step is made.
impl<P: fair_base::Word> fair_base::Word for NamedStep<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| write!(f, "{}~{}", self.machine.word(), self.by.word()))
    }
}

/// The case's transition, case and events, each word parted by `~`.
impl<P: fair_base::Word> fair_base::Word for NamedCase<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| {
            write!(
                f,
                "{}~{}~{}",
                self.transition.word(),
                self.case.word(),
                self.on.word()
            )
        })
    }
}

/// How a rule is asked where a step takes an event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked<P> {
    /// It is not.
    No,
    /// It is, whatever the event carries.
    Plain,
    /// It is where the event's value matches the pattern of its fields,
    /// with what the pattern binds.
    Matching(P),
}

impl<P> Asked<P> {
    pub(crate) fn map<Q>(self, with: impl FnOnce(P) -> Q) -> Asked<Q> {
        match self {
            Asked::No => Asked::No,
            Asked::Plain => Asked::Plain,
            Asked::Matching(pat) => Asked::Matching(with(pat)),
        }
    }
}

/// The steps a rule that reads what a step leaves is asked across: every
/// step, or each that takes one of some events.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Across {
    /// None for every step; otherwise the events whose steps ask the rule.
    on: Option<Box<[Event]>>,
}

impl Across {
    /// Across every step.
    pub(crate) const fn every() -> Across {
        Across { on: None }
    }

    /// Across each step that takes one of `events`.
    pub(crate) const fn on(events: Box<[Event]>) -> Across {
        Across { on: Some(events) }
    }

    /// Whether a step that completes `events` asks it, decided for each.
    pub(crate) fn takes(&self, mut events: impl Iterator<Item = Event>) -> bool {
        match &self.on {
            None => true,
            Some(each) => events.any(|event| each.contains(&event)),
        }
    }

    /// Whether it is across every step.
    pub(crate) const fn is_every(&self) -> bool {
        self.on.is_none()
    }

    /// Whether it names `event` among its own, decided for each: none of
    /// every step's.
    pub(crate) fn names(&self, event: Event) -> bool {
        match &self.on {
            None => false,
            Some(each) => each.contains(&event),
        }
    }
}

/// What happens to a process that the occasion of `rule` names.
pub(super) fn process_events<'l, L: HasTerms + ?Sized>(
    layer: &'l L,
    rule: &'l KeptRule,
) -> impl Iterator<Item = ProcessEvent> + 'l {
    let events = layer.signed().names().process_events();
    let named = (rule.parts.on.iter()).filter_map(|taken| taken.occasion.as_event());
    named.filter_map(|variant| events.case(variant))
}

/// The events of the subset `subset` of `machine`'s events, as `layer`
/// lays them out; none where it is a subset of other events.
pub(crate) fn subset_events<'l, L: HasTerms + ?Sized>(
    layer: &'l L,
    machine: &MachineModel,
    subset: SubsetId,
) -> &'l [VariantId] {
    let names = layer.signed().names();
    match names.layouts().held(names.symbols(), subset) {
        Ok((of, held)) if machine.events.as_ref().is_some_and(|ev| of == ev.of) => held,
        Ok(_) | Err(_) => &[],
    }
}

/// What a step takes: a variant of the machine's events, or an op served.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Group)]
pub enum Event {
    /// A variant of the machine's events, or of std's `process_event`.
    Variant(VariantId),
    /// An op served, whose input is the payload.
    Op(OpId),
}

impl Event {
    /// What a flow carries it as.
    pub(crate) const fn item(self) -> FlowItem {
        match self {
            Event::Variant(variant) => FlowItem::Event(variant),
            Event::Op(op) => FlowItem::Op(op),
        }
    }
}
