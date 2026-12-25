//! The step model of each machine: the values its state and its events
//! take, and its steps. A step is one way the machine moves: one case of
//! a transition for one pattern of the events it takes, or a step the
//! design implies, such as what `otherwise` answers and a restart. Each
//! is built once from the elaborated transitions and the signatures, and
//! the tables a check reads are built with it.

use crate::codes::MachinesCode;
use crate::elaborated::HasTerms;
use crate::form::stands::RuleStands;
use crate::form::{Goes, GoesKey, KeptRule, StepLine, StepOn, StepParts};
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

use super::effects::{CallReach, Effects};
use super::flow;
use super::instance_of::Whose;
use super::place::{Place, Reach, ReachesAll, Root};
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
        todo!()
    }

    /// Each value, in the order of their ids.
    #[must_use]
    pub(crate) fn values(&self) -> &[VariantId] {
        todo!()
    }
}

/// Where a process stops: after a call of a case's step.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Crash {
    /// The case's step.
    pub(crate) of: StepId,
    /// The case, by its place among its transition's cases.
    pub(crate) case: u32,
    /// The call it stops after, by its place in the step's calls.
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
        todo!()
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
        todo!()
    }

    /// Each value of `sort`, in sort order, paired with its place.
    pub(crate) fn each(sort: &FiniteSort) -> impl Iterator<Item = (StateNth, VariantId)> + '_ {
        todo!()
    }

    /// Its place, from 0.
    pub(crate) const fn index(self) -> usize {
        todo!()
    }
}

/// Makes `step` among `steps`, as a step that takes a pair.
fn alloc_taker(steps: &mut Arena<Step>, step: Step) -> TakerId {
    todo!()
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
        todo!()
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
    pub(super) symbols: &'m Symbols,
}

impl<'m> MachineMove<'m> {
    /// The name of the state it leaves.
    #[must_use]
    pub fn state_name(&self) -> &'m Name {
        todo!()
    }

    /// The name of the event it takes.
    #[must_use]
    pub fn event_name(&self) -> &'m Name {
        todo!()
    }

    /// The path of the state it leaves.
    #[must_use]
    pub fn state_path(&self) -> NodePath {
        todo!()
    }

    /// The path of the event it takes.
    #[must_use]
    pub fn event_path(&self) -> NodePath {
        todo!()
    }

    /// Where it goes, as a message says it.
    #[must_use]
    pub fn to(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The transition it is written in.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        todo!()
    }

    /// What it moves as by the names of its state, its event and its
    /// target: moves with one key are alike.
    pub(super) fn key(&self) -> MoveKey<'m> {
        todo!()
    }
}

/// A move's state, event and target, by names.
pub(super) type MoveKey<'s> = (&'s Name, &'s Name, GoesKey<'s>);

/// A rule a machine is held to: one under it, or one of the design whose
/// reads a step of the machine writes.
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
    pub(crate) known: Result<(), Reported>,
}

impl Step {
    /// Every state it may leave.
    pub(crate) fn leaves(&self) -> impl Iterator<Item = VariantId> + '_ {
        todo!()
    }

    /// Each event take of this step.
    pub(crate) fn takes(&self) -> &[StepTake] {
        todo!()
    }

    /// Each event whose occasion it completes, as rules across it see it
    /// taken: an op it refuses is not served.
    pub(crate) fn completes(&self) -> impl Iterator<Item = Event> + '_ {
        todo!()
    }

    /// Every event its guard takes.
    pub(crate) fn events(&self) -> impl Iterator<Item = Event> + '_ {
        todo!()
    }

    /// Whether it moves the instance out of the state it is in, or may.
    pub(crate) fn moves(&self) -> bool {
        todo!()
    }

    /// What it does to `place`, given the machine's `state` place.
    pub(crate) fn frame(&self, state: &Place, place: &Place) -> Frame {
        todo!()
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
        todo!()
    }

    /// Each machine of the own layer, with the values its events take or
    /// why they have none, whether it has a model or not.
    pub(crate) fn events(
        &self,
    ) -> impl Iterator<Item = (MachineId, Result<Option<&FiniteSort>, &Reported>)> {
        todo!()
    }

    /// The model of `machine`, of the layer that declares it, or why it
    /// has none; none where no layer declares it.
    pub(crate) fn get(&self, machine: MachineId) -> Option<Result<&MachineModel, &Reported>> {
        todo!()
    }

    /// The models of `layer`'s own machines, whose calls `effects` reads,
    /// over those of what `base` stands on, std's for a design.
    pub(crate) fn of<L: HasTerms + ?Sized>(
        files: &Files,
        layer: &L,
        effects: &Effects,
        base: &StageGround,
    ) -> MachineModels {
        todo!()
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
        todo!()
    }

    /// The machines that may serve `op` at `home`: those with rules on it,
    /// or else every machine of the home. One serves; several are none.
    fn candidates(&self, home: Home, op: OpId) -> Option<&BTreeSet<MachineId>> {
        todo!()
    }

    /// Each op that two or more machines of one home have rules on, with them.
    fn ambiguous(&self) -> Unserved {
        todo!()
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
    todo!()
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
        todo!()
    }
}

/// std's clock, `now`, which every step advances.
pub(crate) fn clock<L: HasTerms + ?Sized>(layer: &L) -> Reach {
    todo!()
}

/// The places the terms `terms` of `body` read after the step: each place
/// they prime.
pub(super) fn primed<P: ?Sized>(body: Viewed<'_, P>, doer: &Place, terms: &[TermId]) -> Reach {
    todo!()
}

/// The collection `machine` runs an instance for each member of, none where it
/// runs one.
fn runs_for_each(layer: &(impl HasTerms + ?Sized), machine: MachineId) -> Option<Place> {
    todo!()
}

/// What one machine's model is built from.
struct Build<'a, L: ?Sized> {
    files: &'a Files,
    layer: &'a L,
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
        todo!()
    }

    /// The rules `model` is held to, of the rules of the layer: those
    /// under it, and those of the design whose reads one of its steps
    /// writes. A rule in prose, over the model, or on an op served is
    /// not one.
    fn held(&self, model: &MachineModel, rules: &[Viewed<'_, KeptRule>]) -> Box<[MachineRule]> {
        todo!()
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
        todo!()
    }

    /// Adds after the cases in `steps` what the line's `otherwise` answers.
    fn implied(
        &self,
        steps: &mut Arena<Step>,
        otherwise: Option<Otherwise>,
        sort: &FiniteSort,
        events: Option<&FiniteSort>,
    ) {
        todo!()
    }

    /// Adds a restart and each crash of `model`, which go to its initial
    /// state, where a rule of `process`, the rules on what happens to a
    /// process, is under the machine or the machine is held to it.
    fn stopped(&self, model: &mut MachineModel, process: &[Viewed<'_, KeptRule>]) {
        todo!()
    }

    /// The values the machine's events take, none when it has no `on` type, or why they have none.
    fn events(&self) -> Result<Option<FiniteSort>, Reported> {
        todo!()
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
        todo!()
    }
}

/// Why a machine's case states, events or targets, its initial state or its
/// terminal states did not read: the first such error, recorded once at build.
fn machine_known(steps: &Arena<Step>, line: &MachineLine) -> Result<(), Reported> {
    todo!()
}

/// What the guard's reads `read` and the calls `calls` read and write.
fn reach(read: &Reach, calls: &[CallReach]) -> (Reach, Reach) {
    todo!()
}

/// The events what takes a transition takes, with the pattern that tests
/// them where it can fail.
fn triggered(
    on: &StepOn,
    read: (&Types, &fair_names::symbols::Symbols),
    body: &Terms,
    events: Option<&FiniteSort>,
) -> (Result<Vec<Event>, Reported>, Option<PatId>) {
    todo!()
}

/// What a rule answers by where it stands: `machine` for a machine's
/// rule, `design` for the design's, and `routine` under a routine.
pub(super) fn stood<T>(
    stands: &RuleStands,
    machine: impl FnOnce(MachineId) -> T,
    design: impl FnOnce() -> T,
    routine: T,
) -> T {
    todo!()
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
        todo!()
    }

    /// What makes the step, as a finding names it.
    pub(super) fn named(&self, by: StepBy) -> NamedBy<NodeRef> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The folder, none for a component.
    pub(crate) const fn folder(self) -> Option<Sym> {
        todo!()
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
        todo!()
    }

    /// Whether the step surely writes it, decided for each.
    #[must_use]
    pub const fn written(&self) -> bool {
        todo!()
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
        todo!()
    }

    /// Whether a case sits below a condition of a case above it, so it may
    /// fail where that one takes the pair, decided for each.
    #[must_use]
    pub(crate) const fn may_fail(&self) -> bool {
        todo!()
    }

    /// Whether something must hold beyond the state and the event.
    #[must_use]
    pub(crate) const fn guarded(&self) -> bool {
        todo!()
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
        todo!()
    }

    /// The steps it is held across, none for a rule of each state.
    #[must_use]
    pub(crate) const fn across(&self) -> Option<&Across> {
        todo!()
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
    /// The process stops after the calls a case's step made up to one,
    /// and starts again.
    Crash(Crash),
    /// The machine's rules on an op no transition takes serve it: the
    /// step does what they state.
    Served(OpId),
}

impl StepBy {
    /// Whether a case of a transition makes it, decided for each.
    #[must_use]
    pub(crate) const fn is_case(self) -> bool {
        todo!()
    }

    /// The op served, none otherwise.
    pub(crate) const fn served(self) -> Option<OpId> {
        todo!()
    }

    /// The case's place among its transition's cases, none otherwise.
    pub(crate) const fn as_case(self) -> Option<u32> {
        todo!()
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
        /// The call it stops after, from 0.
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
        todo!()
    }
}

/// The machine's place, `~`, and how the step is made.
impl<P: fair_base::Word> fair_base::Word for NamedStep<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        todo!()
    }
}

/// The case's transition, case and events, each word parted by `~`.
impl<P: fair_base::Word> fair_base::Word for NamedCase<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Across each step that takes one of `events`.
    pub(crate) const fn on(events: Box<[Event]>) -> Across {
        todo!()
    }

    /// Whether a step that completes `events` asks it, decided for each.
    pub(crate) fn takes(&self, mut events: impl Iterator<Item = Event>) -> bool {
        todo!()
    }

    /// Whether it is across every step.
    pub(crate) const fn is_every(&self) -> bool {
        todo!()
    }

    /// Whether it names `event` among its own, decided for each: none of
    /// every step's.
    pub(crate) fn names(&self, event: Event) -> bool {
        todo!()
    }
}

/// What happens to a process that the occasion of `rule` names.
fn process_events<'l, L: HasTerms + ?Sized>(
    layer: &'l L,
    rule: &'l KeptRule,
) -> impl Iterator<Item = ProcessEvent> + 'l {
    todo!()
}

/// The events of the subset `subset` of `machine`'s events, as `layer`
/// lays them out; none where it is a subset of other events.
pub(crate) fn subset_events<'l, L: HasTerms + ?Sized>(
    layer: &'l L,
    machine: &MachineModel,
    subset: SubsetId,
) -> &'l [VariantId] {
    todo!()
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
        todo!()
    }
}
