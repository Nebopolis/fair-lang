//! A machine, its steps and its sets of states as their owner answers
//! them, each a handle borrowed from the model, and the owner's memo of a
//! reader's value for each state or step.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::ops::Deref;

use fair_base::{Cited, CitedText, Name, NodePath};
use fair_lang_base::Reported;
use fair_syntax::{GradeWeight, NodeRef};

use crate::route::NotAsked;

use crate::elaborated::HasTerms as _;
use crate::flow::FlowItem;
use crate::form::{BodyKey, Goes, StepOn};
use crate::model::declared::kind;
use fair_names::layout::LaidOut;
use fair_names::symbols::{
    ConstId, FieldId, Group as _, MachineId, OpId, RecordId, RuleId, Sym, Symbols, VariantId,
};
use fair_terms::{CallRef, Callee, Passed, TermId, TermRef, Terms, Viewed as ViewedTerms};
use fair_types::StateSet;
use fair_types::asks::{Ask, RefineId};

use super::declared::{Any, CalleeRef, Declared};
use super::flow::{DoEntry, EventSource, HasFlows as _, UnmadeSend};
use super::lines::{Crossing, LineRef, Reply, SentRef};
use super::machine::{
    Event, Frame, Guard, GuardOf, HeldWhen, Home, MachineModel, MachineMove, MoveKey, NamedStep,
    Naming, StateNth, Step, StepBy, StepId, StepTake, TakerId, Within, clock, stood,
};
use super::place::{Place, Reach, ReachAt, ReachesAll};
use super::reach::Times;
use super::{HasMachines as _, Modelled};
use fair_types::kind::TyId;
use fair_value::EvalValue;

/// A modelled machine.
#[derive(Clone, Copy, Debug)]
pub struct MachineRef<'m> {
    pub(crate) model: &'m Modelled,
    pub(crate) of: &'m MachineModel,
}

/// A step of a modelled machine.
#[derive(Clone, Copy, Debug)]
pub struct StepRef<'m> {
    pub(crate) machine: MachineRef<'m>,
    pub(crate) id: StepId,
    pub(crate) step: &'m Step,
}

/// A state of one modelled machine: one of the values its state takes.
#[derive(Clone, Copy, Debug)]
pub struct State<'m> {
    machine: MachineRef<'m>,
    nth: StateNth,
    id: VariantId,
}

impl PartialEq for State<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for State<'_> {}

// By machine, then in the order of the machine's states, which is the order of their ids.
impl Ord for State<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        todo!()
    }
}

impl PartialOrd for State<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        todo!()
    }
}

/// A value passed to [`MachineRef::named`] was not a variant of that machine's
/// state enum.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotState;

impl<'m> State<'m> {
    /// The variant it is.
    fn declared(&self) -> Declared<'m, kind::Variant> {
        todo!()
    }

    /// The path of the variant it is, which a reader cites it by.
    #[must_use]
    pub fn path(&self) -> NodePath {
        todo!()
    }

    /// The name of the variant it is.
    #[must_use]
    pub fn name(&self) -> &'m Name {
        todo!()
    }

    /// The machine it is a state of.
    #[must_use]
    pub const fn machine(&self) -> MachineRef<'m> {
        todo!()
    }

    /// Whether its machine's line names it terminal: no step need leave
    /// it. False where its machine's terminal states do not read.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        todo!()
    }

    /// The error a goal about it rests on: its machine's cases, initial or
    /// terminal states not reading.
    #[must_use]
    pub const fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// The variant id of this state.
    #[must_use]
    pub const fn id(&self) -> VariantId {
        todo!()
    }

    /// The `(state, event)` pair of this state on `event`.
    #[must_use]
    pub const fn on(&self, event: Event) -> Pair<'m> {
        todo!()
    }

    /// Its place among its machine's states.
    pub(crate) const fn nth(&self) -> StateNth {
        todo!()
    }
}

/// The states a machine's line names at one place: fixed states, or a choice among them.
#[derive(Clone, Copy, Debug)]
pub struct States<'m> {
    pub(crate) machine: MachineRef<'m>,
    pub(crate) set: &'m StateSet,
}

/// How an event may come to a machine, by what the design says raises it.
#[derive(Clone, Debug)]
pub enum Comes<'m> {
    /// At any time: the world raises it, it comes from the outside, or nothing
    /// of the design raises it.
    Freely,
    /// Where a step of one of these machines sent it.
    Sent(Vec<Declared<'m, kind::Machine>>),
    /// As a timer, a call or a send says that no step of a machine makes.
    Unsaid,
}

/// What a machine's design says of a pair where no case takes it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum UntakenPair {
    /// `otherwise stay` takes the event with no change.
    Stays,
    /// `otherwise refuse` refuses the op.
    Refused,
    /// The state is terminal: no transition leaves it, so it does not move.
    Kept,
    /// Nothing brings the event to the machine, so the pair never comes.
    NotBrought,
    /// Something brings the event and nothing answers it: a case must take it, and an input no
    /// case takes is a question.
    Owed,
}

/// A state of one machine with an event the machine takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair<'m> {
    state: State<'m>,
    event: Event,
}

impl<'m> Pair<'m> {
    pub(crate) const fn of(state: State<'m>, event: Event) -> Pair<'m> {
        todo!()
    }

    /// The state.
    #[must_use]
    pub const fn state(&self) -> State<'m> {
        todo!()
    }

    /// The event.
    #[must_use]
    pub fn event(&self) -> Declared<'m, kind::Event> {
        todo!()
    }

    /// The steps that take it, in order, as the pairs table gives them.
    pub fn takers(&self) -> impl Iterator<Item = Taker<'m>> + use<'m> {
        todo!()
    }

    /// Whether any step of its machine takes it.
    #[must_use]
    pub fn has_takers(&self) -> bool {
        todo!()
    }

    /// The error a goal about it rests on: its state's failure, else the
    /// first taker's guard not reading.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// Whether some step that takes it is taken whatever holds.
    #[must_use]
    pub fn always_taken(&self) -> bool {
        todo!()
    }
}

/// A step with a pair it takes, as the pairs table gives it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Taker<'m> {
    step: StepRef<'m>,
    pair: Pair<'m>,
}

impl<'m> Taker<'m> {
    /// The step.
    #[must_use]
    pub const fn step(&self) -> StepRef<'m> {
        todo!()
    }

    /// The pair it takes.
    #[must_use]
    pub const fn pair(&self) -> Pair<'m> {
        todo!()
    }
}

/// Two steps of different transitions that take one pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Overlap<'m> {
    steps: [StepRef<'m>; 2],
    first: Pair<'m>,
}

impl<'m> Overlap<'m> {
    /// The nodes of the two overlapping steps, the first written first.
    #[must_use]
    pub fn sites(&self) -> (NodeRef, NodeRef) {
        todo!()
    }

    /// The first pair both take.
    #[must_use]
    pub const fn first(&self) -> Pair<'m> {
        todo!()
    }

    /// The error a goal about it rests on: the first step's guard not
    /// reading, else the second's.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// Whether both its steps are taken whatever holds.
    #[must_use]
    pub fn always_taken(&self) -> bool {
        todo!()
    }

    /// Each pair both take, as each step's taker of it, in the first step's order.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = [Taker<'m>; 2]> + use<'m> {
        todo!()
    }
}

/// The brand of one machine, which an opener gives fresh. It is
/// invariant in `'b`, so no two brands unify.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Brand<'b>(PhantomData<fn(&'b ()) -> &'b ()>);

impl<'b> Brand<'b> {
    const fn new() -> Self {
        todo!()
    }

    const fn own<H>(self, handle: H) -> Own<'b, H> {
        todo!()
    }

    fn iter<H>(self, items: impl Iterator<Item = H>) -> impl Iterator<Item = Own<'b, H>> {
        todo!()
    }
}

/// A handle of the one machine that the brand `'b` names.
///
/// The brand stays public because guard levels belong to `fair-prove`.
/// `fair-prove`'s reach and progress checks are the two external readers
/// permitted to name it (together with `fair-interp`'s machine sessions opened
/// on their behalf).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Own<'b, H> {
    handle: H,
    brand: Brand<'b>,
}

impl<H> Deref for Own<'_, H> {
    type Target = H;

    fn deref(&self) -> &H {
        todo!()
    }
}

/// One machine under its brand: what it issues keeps the brand, so a
/// table or a session of it takes only its own handles.
///
/// The brand stays public because guard levels belong to `fair-prove`.
/// `fair-prove`'s reach and progress checks are the two external readers
/// permitted to name it (together with `fair-interp`'s machine sessions opened
/// on their behalf).
#[derive(Clone, Copy, Debug)]
pub struct Branded<'m, 'b> {
    machine: MachineRef<'m>,
    brand: Brand<'b>,
}

impl<'m, 'b> Branded<'m, 'b> {
    /// The machine.
    #[must_use]
    pub const fn machine(&self) -> MachineRef<'m> {
        todo!()
    }

    /// Its states, in the order of their ids.
    pub fn states(&self) -> impl Iterator<Item = Own<'b, State<'m>>> + use<'m, 'b> {
        todo!()
    }

    /// Each step.
    pub fn steps(&self) -> impl Iterator<Item = Own<'b, StepRef<'m>>> + use<'m, 'b> {
        todo!()
    }

    /// Its initial state, or why it has none.
    ///
    /// # Errors
    /// Returns the report when its line's initial state did not read.
    pub fn initial(&self) -> Result<Own<'b, States<'m>>, &'m Reported> {
        todo!()
    }

    /// A reader's value for each state, as `f` gives it.
    pub fn per_state<T>(
        &self,
        f: impl FnMut(Own<'b, State<'m>>) -> T,
    ) -> Per<'m, 'b, State<'m>, T> {
        todo!()
    }

    /// A reader's value for each step, as `f` gives it.
    pub fn per_step<T>(
        &self,
        f: impl FnMut(Own<'b, StepRef<'m>>) -> T,
    ) -> Per<'m, 'b, StepRef<'m>, T> {
        todo!()
    }
}

impl<'m, 'b> Own<'b, StepRef<'m>> {
    /// Each pair it is a taker of, in the order of the pairs table.
    pub fn takes(&self) -> impl Iterator<Item = Own<'b, Taker<'m>>> + use<'m, 'b> {
        todo!()
    }

    /// The sets of states it leaves, one for each its line names.
    ///
    /// # Errors
    /// Why its line's states do not read.
    pub fn sets_left(
        &self,
    ) -> Result<impl Iterator<Item = Own<'b, States<'m>>> + use<'m, 'b>, &'m Reported> {
        todo!()
    }

    /// The states its target names, none for exit, stay or refuse.
    #[must_use]
    pub fn target_set(&self) -> Option<Own<'b, States<'m>>> {
        todo!()
    }

    /// The states its target names, none for exit, stay or refuse.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn target_states(&self) -> Result<Option<Own<'b, States<'m>>>, &'m Reported> {
        todo!()
    }

    /// The states this step can land in: the states it leaves when it stays,
    /// its target states when it moves to states, or none on exit, refuse, or error.
    #[must_use]
    pub fn entered(&self) -> Vec<Own<'b, State<'m>>> {
        todo!()
    }
}

impl<'m, 'b> Own<'b, States<'m>> {
    /// Each state it names that is one of its machine's.
    pub fn members(&self) -> impl Iterator<Item = Own<'b, State<'m>>> + use<'m, 'b> {
        todo!()
    }
}

impl<'m, 'b> Own<'b, Pair<'m>> {
    /// The state.
    #[must_use]
    pub fn state(&self) -> Own<'b, State<'m>> {
        todo!()
    }

    /// The steps that take it, in order.
    pub fn takers(&self) -> impl Iterator<Item = Own<'b, Taker<'m>>> + use<'m, 'b> {
        todo!()
    }
}

impl<'m, 'b> Own<'b, Taker<'m>> {
    /// The step.
    #[must_use]
    pub fn step(&self) -> Own<'b, StepRef<'m>> {
        todo!()
    }

    /// The pair it takes.
    #[must_use]
    pub fn pair(&self) -> Own<'b, Pair<'m>> {
        todo!()
    }
}

impl<'m, 'b> Own<'b, Overlap<'m>> {
    /// Each pair both take, as each step's taker of it, in the first step's order.
    pub fn pairs(&self) -> impl Iterator<Item = [Own<'b, Taker<'m>>; 2]> + use<'m, 'b> {
        todo!()
    }
}

/// A reader's value for each state or each step of one branded machine, kept
/// by the machine's owner.
///
/// Stays public with [`Own`] and [`Branded`] for `fair-prove`'s reach and
/// progress checks, the two external readers permitted to name the brand.
#[derive(Clone, Debug)]
pub struct Per<'m, 'b, H, T> {
    machine: MachineRef<'m>,
    values: Vec<T>,
    of: PhantomData<Own<'b, H>>,
}

/// A handle of one rule a goal is asked of. Sema answers its rule and
/// whether the checker asks it, with how much a break matters.
pub trait Graded<'m>: Copy {
    /// The rule.
    fn rule(&self) -> Declared<'m, kind::Rule>;

    /// How much a break of its goal matters where the checker asks it, or
    /// why it does not, as the rule's grade, `by` and body say: none
    /// where the rule is no route of the model's own.
    fn grade(&self) -> Option<Result<GradeWeight, NotAsked>> {
        todo!()
    }
}

/// A handle a session across a step is opened from: a rule a step keeps or
/// leaves met, or the step itself.
pub trait Stepping<'m>: Clone {
    /// The step the handle is asked across.
    fn step(&self) -> StepRef<'m>;
}

/// A rule a step is asked to keep, whose session asks whether the step
/// keeps it.
pub trait Kept<'m>: Graded<'m> + Stepping<'m> {}

/// Kind marker for a rule a machine is held to across one of its steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MachineHeld {}

/// Kind marker for a rule over a machine's collection asked of two instances
/// across one step of one of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemberHeld {}

/// A rule asked across one step of a machine: either a rule the machine is
/// held to ([`HeldRule`]) or a rule over its collection asked of two instances
/// ([`MemberRule`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StepRule<'m, K> {
    step: StepRef<'m>,
    rule: RuleId,
    kind: PhantomData<fn() -> K>,
}

/// A rule a machine is held to, across one of its steps.
pub type HeldRule<'m> = StepRule<'m, MachineHeld>;

/// A rule over the collection a machine runs an instance for each member
/// of, asked of two instances across one step of one of them.
pub type MemberRule<'m> = StepRule<'m, MemberHeld>;

impl<'m, K> StepRule<'m, K> {
    const fn new(step: StepRef<'m>, rule: RuleId) -> Self {
        todo!()
    }
}

impl<'m, K: Copy> Graded<'m> for StepRule<'m, K> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        todo!()
    }
}

impl<'m, K: Clone> Stepping<'m> for StepRule<'m, K> {
    fn step(&self) -> StepRef<'m> {
        todo!()
    }
}

impl<'m> Stepping<'m> for Refinement<'m> {
    fn step(&self) -> StepRef<'m> {
        todo!()
    }
}

impl<'m> Stepping<'m> for StepRef<'m> {
    fn step(&self) -> StepRef<'m> {
        todo!()
    }
}

impl<'m, K: Copy> Kept<'m> for StepRule<'m, K> {}

// The values are in the order of their ids.
impl<'m, 'b, T> Per<'m, 'b, State<'m>, T> {
    /// The value for `at`, a state of its machine.
    #[must_use]
    pub fn get(&self, at: Own<'b, State<'m>>) -> &T {
        todo!()
    }

    /// The value for `at`, a state of its machine, to change.
    pub fn get_mut(&mut self, at: Own<'b, State<'m>>) -> &mut T {
        todo!()
    }

    /// Each state with its value, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (Own<'b, State<'m>>, &T)> {
        todo!()
    }
}

impl<'m, 'b, T> Per<'m, 'b, StepRef<'m>, T> {
    /// Each step with its value, in the order of the steps.
    pub fn iter(&self) -> impl Iterator<Item = (Own<'b, StepRef<'m>>, &T)> {
        todo!()
    }
}

impl PartialEq for MachineRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for MachineRef<'_> {}

impl PartialEq for StepRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for StepRef<'_> {}

// By machine, then in the order of the machine's steps.
impl Ord for StepRef<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        todo!()
    }
}

impl PartialOrd for StepRef<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        todo!()
    }
}

impl<'m> MachineRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, of: &'m MachineModel) -> MachineRef<'m> {
        todo!()
    }

    pub(crate) fn step(&self, id: StepId) -> StepRef<'m> {
        todo!()
    }

    pub(crate) fn taker(&self, id: TakerId) -> StepRef<'m> {
        todo!()
    }

    /// The model this machine belongs to.
    #[must_use]
    pub const fn model(&self) -> &'m Modelled {
        todo!()
    }

    /// The node of this machine's line.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        todo!()
    }

    /// The type of this machine's state.
    #[must_use]
    pub const fn state_ty(&self) -> TyId {
        todo!()
    }

    /// The type of an instance this machine runs over, if any.
    #[must_use]
    pub const fn instance_ty(&self) -> Option<TyId> {
        todo!()
    }

    /// The collection place this machine runs an instance for each member of, if any.
    #[must_use]
    pub const fn collection(&self) -> Option<&'m Place> {
        todo!()
    }

    /// The type of what `place` holds, through the fields of records.
    #[must_use]
    pub fn place_ty(&self, place: &Place) -> Option<TyId> {
        todo!()
    }

    /// The machine.
    #[must_use]
    pub fn declared(&self) -> Declared<'m, kind::Machine> {
        todo!()
    }

    /// Each step.
    pub fn steps(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        todo!()
    }

    /// Its states, in the order of their ids.
    pub fn states(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        todo!()
    }

    /// Each state its initial and terminal states name that is none of its states.
    pub fn misnamed(&self) -> impl Iterator<Item = Declared<'m, kind::Variant>> + use<'m> {
        todo!()
    }

    /// Its state that is the variant `id`, where it is one.
    pub(crate) fn state_of(&self, id: VariantId) -> Option<State<'m>> {
        todo!()
    }

    /// The values its events take, in order.
    pub fn events(&self) -> impl Iterator<Item = Declared<'m, kind::Event>> + use<'m> {
        todo!()
    }

    /// The record type holding this machine's state (when its state is a field of a record), if any.
    #[must_use]
    pub fn state_record(&self) -> Option<Declared<'m, kind::Record>> {
        todo!()
    }

    /// The enum whose variants are its states, where they are an enum's.
    #[must_use]
    pub fn state_enum(&self) -> Option<Declared<'m, kind::Enum>> {
        todo!()
    }

    /// Its initial states, or empty when its line's initial state did not read.
    #[must_use]
    pub fn initial_states(&self) -> Vec<State<'m>> {
        todo!()
    }

    /// Its initial state, or why it has none.
    ///
    /// # Errors
    /// Returns the report when its line's initial state did not read.
    pub(crate) fn initial(&self) -> Result<States<'m>, &'m Reported> {
        todo!()
    }

    /// Each two steps of different transitions that take one pair, with the first pair both take.
    pub fn overlaps(&self) -> impl Iterator<Item = Overlap<'m>> + use<'m> {
        todo!()
    }

    /// Each of its states, in declaration order (`VariantId` / `Sym` order),
    /// with each event it takes (its own events and each op a case takes),
    /// deduplicated in declaration order (`Sym` order, matching `Declared`).
    pub(crate) fn pairs(&self) -> impl Iterator<Item = Pair<'m>> + use<'m> {
        todo!()
    }

    /// Each pair some case must take: of a state that is not terminal, on an
    /// event something brings it and its `otherwise` does not answer.
    ///
    /// Pairs come in declaration order: outer over the machine's states in
    /// declaration order (`VariantId` / `Sym` order), inner over its events
    /// and case-taken ops deduplicated in declaration order (`Sym` order,
    /// matching `Declared` rather than grouping variants before ops).
    pub fn owed_pairs(&self) -> impl Iterator<Item = Pair<'m>> + use<'m> {
        todo!()
    }

    /// Each pair of a state and an event it takes, in the order [`MachineRef::owed_pairs`]
    /// gives them, with what the design says of it where no case takes it.
    pub fn untaken_pairs(&self) -> impl Iterator<Item = (Pair<'m>, UntakenPair)> + use<'m> {
        todo!()
    }

    /// Whether `term` reads the place its state is held in, as a whole.
    #[must_use]
    pub fn is_state(&self, term: TermRef<'_>) -> bool {
        todo!()
    }

    /// Its state that is the place `nth` among its states.
    fn state_at(&self, nth: StateNth) -> Option<State<'m>> {
        todo!()
    }

    /// Its states that `values` name, as model-bound values of its state's type.
    ///
    /// # Errors
    /// A value is not a variant of this machine's state enum.
    pub fn named<'v>(
        &self,
        values: impl IntoIterator<Item = &'v super::value::ModelValue<'m>>,
    ) -> Result<Vec<State<'m>>, NotState>
    where
        'm: 'v,
    {
        todo!()
    }

    /// What its `otherwise` answers of `event` where no case takes it: `stay` answers a variant
    /// of its event enum, and `refuse` an op.
    #[must_use]
    fn answers(&self, event: Declared<'_, kind::Event>) -> Option<UntakenPair> {
        todo!()
    }

    /// Whether something brings `event` to it: an op a flow carries to its
    /// component, or a variant some origin raises. A flow raises a variant
    /// only from the outside or from another folder, whose components are
    /// read through their interface. From any other component, its send
    /// raises it.
    #[must_use]
    pub fn delivers(&self, event: Declared<'_, kind::Event>) -> bool {
        todo!()
    }

    /// Each place `event` may come from, as the flow line where it is one: none for a timer, the world or a send.
    pub fn origins(
        &self,
        event: Declared<'_, kind::Event>,
    ) -> impl Iterator<Item = Option<LineRef<'m>>> + use<'m> {
        todo!()
    }

    /// How `event` may come to it.
    #[must_use]
    pub fn comes(&self, event: Event) -> Comes<'m> {
        todo!()
    }

    /// The instance its bodies read by their bare names.
    #[must_use]
    pub fn doer(&self) -> Place {
        todo!()
    }

    /// Any one member of the collection it runs an instance for each of, which
    /// no step writes: a rule asked of it is asked of every member.
    #[must_use]
    pub fn any_member(&self) -> Place {
        todo!()
    }

    /// The state rules that hold before each of its steps, skipping rules graded
    /// `may`: those it is held to, and those over what no step changes.
    pub fn state_rules(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        todo!()
    }

    /// The state rules it is held to that are its own or of no machine, which
    /// each state a run of it starts in has to meet.
    pub fn start_rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        todo!()
    }

    /// When this machine is held to `rule`, none if `rule` is not held by it.
    #[must_use]
    pub fn held_when(&self, rule: RuleId) -> Option<&'m HeldWhen> {
        todo!()
    }

    /// Whether the rule `rule`, which it is held to, reads the instance it runs
    /// over.
    #[must_use]
    pub fn rule_reads_one(&self, rule: RuleId) -> bool {
        todo!()
    }

    /// The place its state is held in.
    #[must_use]
    pub fn state(&self) -> &'m Place {
        todo!()
    }

    /// The rules it is held to.
    pub(crate) fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        todo!()
    }

    /// Each move of its cases that no move of `refined` matches by names.
    #[must_use]
    pub fn moves_unmatched(&self, refined: MachineRef<'_>) -> Vec<MachineMove<'m>> {
        todo!()
    }

    /// Each case step that owes a shadow check: shadowed by an earlier case or
    /// standing under a condition that may fail, deduplicated by `(at, named)`.
    pub fn owed_cases(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        todo!()
    }

    /// Whether the type of its instance holds `record`.
    #[must_use]
    pub(crate) fn instance_holds(&self, record: Declared<'_, kind::Record>) -> bool {
        todo!()
    }

    /// What `f` gives of it under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>) -> R) -> R {
        todo!()
    }

    fn branded_with<H, R>(
        self,
        handle: H,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, H>) -> R,
    ) -> R {
        todo!()
    }
}

impl<'m> State<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, State<'m>>) -> R) -> R {
        todo!()
    }
}

impl<'m> StepRef<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(
        self,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, StepRef<'m>>) -> R,
    ) -> R {
        todo!()
    }
}

impl<'m> Pair<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, Pair<'m>>) -> R) -> R {
        todo!()
    }
}

impl<'m> Overlap<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(
        self,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, Overlap<'m>>) -> R,
    ) -> R {
        todo!()
    }
}

impl<'m> States<'m> {
    pub(crate) const fn of(machine: MachineRef<'m>, set: &'m StateSet) -> States<'m> {
        todo!()
    }

    /// Each state it names that is one of its machine's.
    /// Each state in this state set.
    pub fn members(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        todo!()
    }

    /// Whether it names `state`, a state of its own machine, whatever a const chooses.
    #[must_use]
    pub fn contains(&self, state: State<'m>) -> bool {
        todo!()
    }

    /// Whether a const chooses among them.
    #[must_use]
    pub fn chooses(&self) -> bool {
        todo!()
    }

    /// The const that chooses among these states, if any.
    #[must_use]
    pub const fn choice(&self) -> Option<ConstId> {
        todo!()
    }
}

/// Why a step's guard cannot be viewed: its guard or transition body holds an
/// error, or its transition case has no elaborated body.
#[derive(Clone, Copy, Debug)]
pub enum GuardError<'m> {
    /// The guard or transition body holds an error.
    Error(&'m Reported),
    /// The transition case has no elaborated body.
    NoBody(Sym),
}

/// What must hold for a step to be taken, viewed with its transition's terms.
#[derive(Clone, Copy, Debug)]
pub enum StepGuard<'m> {
    /// Taken whenever its event comes.
    Always,
    /// Taken on a pair no case takes.
    Untaken,
    /// Taken when its case's pattern and conditions hold.
    Case(ViewedCase<'m>),
}

/// A transition case's viewed guard: its event clause and conditions.
#[derive(Clone, Copy, Debug)]
pub struct ViewedCase<'m> {
    terms: &'m Terms,
    on: &'m StepOn,
    holds: &'m [TermId],
    fails: &'m [TermId],
    tests_pattern: bool,
}

impl<'m> ViewedCase<'m> {
    /// Whether the event's pattern can fail on a variant it names, as a test of the event's
    /// fields.
    #[must_use]
    pub const fn tests_pattern(&self) -> bool {
        todo!()
    }

    /// The viewed event or op clause matched by this transition case.
    #[must_use]
    pub fn on(&self) -> StepOn<ViewedTerms<'m>> {
        todo!()
    }

    /// Conditions that must hold for this case to be taken.
    pub fn holds(&self) -> impl Iterator<Item = TermRef<'m>> + use<'m> {
        todo!()
    }

    /// Earlier cases' conditions that must fail for this case to be taken.
    pub fn fails(&self) -> impl Iterator<Item = TermRef<'m>> + use<'m> {
        todo!()
    }
}

/// How a step's guard lets it be taken when its state and event arrive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepTaking<'m> {
    /// Taken whenever its state and event come.
    Always,
    /// Taken when its guard holds.
    Guarded,
    /// Its guard failed to read.
    Failed(&'m Reported),
}

impl<'m> StepRef<'m> {
    pub(crate) const fn of(machine: MachineRef<'m>, id: StepId, step: &'m Step) -> StepRef<'m> {
        todo!()
    }

    /// Its machine.
    #[must_use]
    pub const fn machine(&self) -> MachineRef<'m> {
        todo!()
    }

    /// Its transition's line, or the machine's for a step it implies.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// It as a finding names it.
    #[must_use]
    pub fn named(&self) -> NamedStep<NodeRef> {
        todo!()
    }

    /// This step in words, citing its states, events, target, or op.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// This step with its machine's name, as findings and ledger rows name it.
    #[must_use]
    pub fn said_of_machine(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The sets of states it leaves, one for each its line names.
    ///
    /// # Errors
    /// Why its line's states do not read.
    pub fn sets_left(&self) -> Result<impl Iterator<Item = States<'m>> + use<'m>, &'m Reported> {
        todo!()
    }

    /// The event takes of this step, or why its line's events did not read.
    ///
    /// # Errors
    /// Returns the report when its line's events did not read.
    pub fn on_events(&self) -> Result<&'m [StepTake], &'m Reported> {
        todo!()
    }

    /// Every event it takes.
    pub fn events(&self) -> impl Iterator<Item = Declared<'m, kind::Event>> + use<'m> {
        todo!()
    }

    /// Where it goes, or why that does not read.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub(crate) fn goes(&self) -> Result<&'m Goes, &'m Reported> {
        todo!()
    }

    /// Each terminal state this step leaves that its destination actually moves out of.
    pub fn leaves_terminal(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        todo!()
    }

    /// The states this step can land in: the states it leaves when it stays,
    /// its target states when it moves to states, or none on exit, refuse, or error.
    #[must_use]
    pub fn entered(&self) -> Vec<State<'m>> {
        todo!()
    }

    /// Whether its destination keeps the machine in the state it left.
    #[must_use]
    pub fn stays(&self) -> bool {
        todo!()
    }

    /// Whether its destination exits or failed to read.
    #[must_use]
    pub fn exits_or_fails(&self) -> bool {
        todo!()
    }

    /// Whether its destination moves out of `state` (moves to a different state or exits).
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn moves_out_of(&self, state: State<'m>) -> Result<bool, &'m Reported> {
        todo!()
    }

    /// The states its target names, none for exit, stay or refuse.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn target_states(&self) -> Result<Option<States<'m>>, &'m Reported> {
        todo!()
    }

    /// Whether this step is made by rules serving an op.
    #[must_use]
    pub const fn serves_op(&self) -> bool {
        todo!()
    }

    /// The first op event this step takes, if any.
    #[must_use]
    pub fn event_op(&self) -> Option<fair_names::symbols::OpId> {
        todo!()
    }

    /// What this step answers when serving an op, if stated via `gives`.
    #[must_use]
    pub fn answer(&self) -> Option<TermRef<'m>> {
        todo!()
    }

    /// The viewed guard for this step, paired with its transition body's terms.
    ///
    /// # Errors
    /// Returns [`GuardError::Error`] when the guard or transition body holds an
    /// error, or [`GuardError::NoBody`] when the case has no elaborated body.
    pub fn step_guard(&self) -> Result<StepGuard<'m>, GuardError<'m>> {
        todo!()
    }

    /// The viewed call sites for planning this step, none where the step has no
    /// transition body.
    #[must_use]
    pub fn planned_calls(
        &self,
    ) -> Option<impl Iterator<Item = Result<(Callee, CallRef<'m>), ReachesAll>> + use<'m>> {
        todo!()
    }

    /// How its guard lets it be taken when its state and event arrive.
    #[must_use]
    pub fn taking(&self) -> StepTaking<'m> {
        todo!()
    }

    /// Whether it is taken whenever its state and event come.
    #[must_use]
    pub(crate) fn always_taken(&self) -> bool {
        todo!()
    }

    /// Its guard's error, else its target's, else its events'.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// Whether a case above it takes every input it would.
    #[must_use]
    pub fn shadowed(&self) -> bool {
        todo!()
    }

    /// Whether a case of a transition makes it.
    #[must_use]
    pub fn is_case(&self) -> bool {
        todo!()
    }

    /// Whether its transition is graded `must`, so the implementation offers it: a `may` or
    /// `should` transition allows it and requires nothing. A step no transition writes is `must`.
    #[must_use]
    pub fn is_must(&self) -> bool {
        todo!()
    }

    /// Whether its target refuses what it takes.
    #[must_use]
    pub fn refuses(&self) -> bool {
        todo!()
    }

    /// The states its target names, none for exit, stay or refuse.
    #[must_use]
    pub(crate) fn target_set(&self) -> Option<States<'m>> {
        todo!()
    }

    /// Each send and op call it makes, as the flow tables hold them: those written in its own
    /// case of its transition, up to the call it stops after where it is a crash, in the rules
    /// it serves and in the effects those reach, at any depth. Each arrives only from the home of its machine, with how many times the step
    /// makes it: each is waited for in turn where the step waits for it.
    ///
    /// # Errors
    /// A body of it holds errors, so its calls are not known.
    pub fn crossings(
        &self,
    ) -> Result<impl Iterator<Item = (Crossing<'m>, NonZeroU32)> + use<'m>, &'m Reported> {
        todo!()
    }

    /// Whether it makes the call at `entry` of its transition's `do` lists: one of its own
    /// case, and none after the call it stops after where it is a crash.
    fn comes_to(&self, entry: DoEntry) -> bool {
        todo!()
    }

    /// The callees it makes straight from its bodies: its own calls, and those of the rules it
    /// serves.
    fn made(&self) -> Result<Vec<Callee>, &'m Reported> {
        todo!()
    }

    /// The bodies its calls are written in, each with how many calls reach it, those the step
    /// waits for and those it does not: its transition's, its served rules', and those of the
    /// effects they reach with their rules, once for each call of the effect. An effect `via
    /// process.detached` is not waited for, nor is what it calls; an effect `via clock.blocking`
    /// is one call, which its limit caps, so what it calls is not waited for either.
    fn written_in(&self) -> Result<BTreeMap<BodyKey, Times>, &'m Reported> {
        todo!()
    }

    /// Each effect `via clock.blocking` its calls reach, at any depth, that no
    /// `process.detached` on the path cuts off, with the effect the step calls where that is
    /// another. A blocking effect is one call, so what it calls is not walked.
    ///
    /// # Errors
    /// A body of it holds errors, so its calls are not known.
    pub fn blocks(&self) -> Result<Vec<Blocking<'m>>, &'m Reported> {
        todo!()
    }

    /// Each call it makes, with where it is written and what the call writes there.
    pub fn calls(&self) -> impl Iterator<Item = (CalleeRef<'m>, NodeRef, ReachAt<'m>)> + use<'m> {
        todo!()
    }

    /// The places its guard and its calls read.
    #[must_use]
    pub fn reads(&self) -> ReachAt<'m> {
        todo!()
    }

    /// The places its calls write.
    #[must_use]
    pub fn writes(&self) -> ReachAt<'m> {
        todo!()
    }

    /// What it writes: its calls', the clock, and the state where its target moves.
    #[must_use]
    pub(crate) fn written(&self) -> Reach {
        todo!()
    }

    /// Whether it may change a place the guard of `guarded` reads, or the
    /// state of `guarded`'s machine. A step that changes neither keeps
    /// whatever that guard states of them.
    #[must_use]
    pub fn may_change_guard(&self, guarded: StepRef<'_>) -> bool {
        todo!()
    }

    /// What must hold for it to be taken, or why it does not read.
    ///
    /// # Errors
    /// Returns the report when its guard did not read.
    pub(crate) fn guard(&self) -> Result<&'m Guard, &'m Reported> {
        todo!()
    }

    /// What it does to `place`.
    #[must_use]
    pub(crate) fn frame(&self, place: &Place) -> Frame {
        todo!()
    }

    /// The rules that state what it does where it serves an op.
    pub fn serves(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        todo!()
    }

    /// Whether it ends the run.
    #[must_use]
    pub fn ends_run(&self) -> bool {
        todo!()
    }

    /// Whether it writes the instance its machine runs over as a member of a collection.
    #[must_use]
    pub fn writes_member(&self) -> bool {
        todo!()
    }

    /// Whether it moves the instance out of the state it is in, or may.
    #[must_use]
    pub fn moves(&self) -> bool {
        todo!()
    }

    /// Whether it changes `var` (either directly in its frame or by changing an
    /// instance holding `element`).
    #[must_use]
    pub fn changes_var(
        &self,
        var: Declared<'_, kind::Var>,
        element: Declared<'_, kind::Record>,
    ) -> bool {
        todo!()
    }

    /// Whether it changes its instance: it moves the state, or writes a
    /// field of the instance its machine runs over.
    #[must_use]
    pub(crate) fn changes_instance(&self) -> bool {
        todo!()
    }

    /// Each pair it is a taker of, in the order of the pairs table.
    pub(crate) fn takes(&self) -> impl Iterator<Item = Taker<'m>> + use<'m> {
        todo!()
    }

    /// Every state its sets leave.
    fn left(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        todo!()
    }

    /// Whether it leaves `state`.
    #[must_use]
    pub fn leaves(&self, state: State<'m>) -> bool {
        todo!()
    }

    /// The first state it leaves with the first event it takes, which a finding names it by.
    #[must_use]
    pub fn first_pair(&self) -> Option<Pair<'m>> {
        todo!()
    }

    /// Whether some rule may say what it does: one of an entry of its list of
    /// calls, or one that serves its op.
    #[must_use]
    pub fn may_be_ruled(&self) -> bool {
        todo!()
    }

    /// Each rule of its machine asked across it, in the machine's order.
    pub fn held_rules(&self) -> impl Iterator<Item = HeldRule<'m>> + use<'m> {
        todo!()
    }

    /// Each rule of its machine asked of two instances across it, in the
    /// machine's order.
    pub fn member_rules(&self) -> impl Iterator<Item = MemberRule<'m>> + use<'m> {
        todo!()
    }

    /// Whether `rule`, which its machine is held to, is asked of two instances across it:
    /// it writes its member and holds rules across, and the rule, over one state, reads
    /// the collection and none of what it writes.
    #[must_use]
    pub(crate) fn asks_of_members(&self, rule: Declared<'_, kind::Rule>) -> bool {
        todo!()
    }

    /// Whether the rule `held` says something of what it leaves: nothing of an
    /// instance that exits. A machine with one
    /// instance is over then, with its state rules, and one with many has others.
    fn leaves_held(&self, held: &super::machine::MachineRule) -> bool {
        todo!()
    }

    /// Whether `rule`, which its machine is held to, is asked across it.
    #[must_use]
    pub(crate) fn asks(&self, rule: Declared<'_, kind::Rule>) -> bool {
        todo!()
    }

    /// The machine the rule `held`, which its machine is held to, stands under,
    /// where that runs many instances and the rule reads the one it is of. One
    /// that names the steps it is asked across names steps of that one.
    fn runs_many(&self, held: &super::machine::MachineRule) -> Option<MachineRef<'m>> {
        todo!()
    }

    /// Whether it changes which instances the machine `of`, which runs many,
    /// has, or what one that does not take it reads of the others in `held`.
    fn moves_any(&self, held: &super::machine::MachineRule, of: MachineRef<'_>) -> bool {
        todo!()
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is asked across the step of any one of the many instances of
    /// that machine: of another machine, or of its own where the instance that
    /// takes the step exits, or the step changes what the others read.
    #[must_use]
    pub fn asked_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        todo!()
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is given before the step of any one of the many instances of
    /// that machine: it reads one, and none of them takes the step.
    #[must_use]
    pub fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        todo!()
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is given before the step of every one of the many instances of
    /// that machine.
    #[must_use]
    pub fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        todo!()
    }

    /// Whether it is of none of the many instances of its machine: one on an op
    /// the machine's rules serve that writes no instance.
    #[must_use]
    pub fn is_of_none(&self) -> bool {
        todo!()
    }

    /// Whether it makes a send of `record`, among its crossings.
    ///
    /// # Errors
    /// A send whose value does not read.
    pub fn sends(&self, record: Declared<'_, kind::Record>) -> Result<bool, &'m Reported> {
        todo!()
    }

    /// An unmade `send` of `record` written under a quantifier over a collection
    /// in any body this step reaches, if any.
    ///
    /// # Errors
    /// A body of the step or a send's value does not read.
    pub fn unmade_send(
        &self,
        record: Declared<'_, kind::Record>,
    ) -> Result<Option<UnmadeSend>, &'m Reported> {
        todo!()
    }

    /// Each state its sets left and gone to name that is none of its machine's states.
    pub fn misnamed(&self) -> impl Iterator<Item = Declared<'m, kind::Variant>> + use<'m> {
        todo!()
    }

    /// Each refinement its calls' writes or the move of its state may break,
    /// nearest first.
    #[must_use]
    pub fn refinements(&self) -> Vec<Refinement<'m>> {
        todo!()
    }

    /// Whether its target exits, so the instance holds nothing after.
    #[must_use]
    pub fn exits(&self) -> bool {
        todo!()
    }
}

/// An effect a step reaches that blocks, with the effect the step calls where that is another
/// and how many calls of the step wait on it.
pub type Blocking<'m> = (Declared<'m, kind::Effect>, Option<NodePath>, NonZeroU32);

impl<'m> State<'m> {
    /// The steps that leave it, whether they go on or stay.
    #[must_use]
    pub fn leaving(&self) -> Vec<StepRef<'m>> {
        todo!()
    }

    /// The steps that move out of it to a state.
    #[must_use]
    pub fn leaving_moves(&self) -> Vec<StepRef<'m>> {
        todo!()
    }

    /// The steps that enter it from another state.
    #[must_use]
    pub fn entries(&self) -> Vec<StepRef<'m>> {
        todo!()
    }

    /// What a wait in it is for: the events of the steps that move out of it, brought back by a
    /// send or a call. None where it leaves on no event.
    #[must_use]
    pub fn reply(&self) -> Option<Reply<'m>> {
        todo!()
    }
}

impl Modelled {
    /// The step `step` of the machine `machine`, where it has a model.
    pub(crate) fn step_of(&self, machine: MachineId, step: StepId) -> Option<StepRef<'_>> {
        todo!()
    }
}

/// A refinement a step's writes may break: the place whose type asks it,
/// and the refinement of a part of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refinement<'m> {
    pub(crate) step: StepRef<'m>,
    pub(crate) place: Place,
    pub(crate) ask: Ask,
}

impl<'m> Refinement<'m> {
    /// The step whose writes may break it.
    #[must_use]
    pub const fn step(&self) -> StepRef<'m> {
        todo!()
    }

    /// The place whose type asks this refinement.
    #[must_use]
    pub const fn place(&self) -> &Place {
        todo!()
    }

    /// The refinement ask.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        todo!()
    }

    /// The declaration that states it.
    #[must_use]
    pub fn stated_by(&self) -> Declared<'m, Any> {
        todo!()
    }
}

/// A refinement a call of a writing op leaves true of a place its `writes`
/// names: the place, under an input, whose type as the op's line states it
/// asks it, and the refinement of a part of it. A step's call through the
/// op's interface assumes it, and each definition of the op is asked it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WrittenRefinement<'m> {
    place: Place,
    ty: TyId,
    ask: Ask,
    stated_by: Declared<'m, Any>,
}

impl<'m> WrittenRefinement<'m> {
    /// The place whose type asks this refinement, under the op's input.
    #[must_use]
    pub const fn place(&self) -> &Place {
        todo!()
    }

    /// The type of the place.
    #[must_use]
    pub const fn ty(&self) -> TyId {
        todo!()
    }

    /// The refinement ask.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        todo!()
    }

    /// The declaration that states it.
    #[must_use]
    pub const fn stated_by(&self) -> Declared<'m, Any> {
        todo!()
    }
}

impl Modelled {
    /// Each refinement a call of the writing op `op` leaves true of a place
    /// its `writes` names, nearest first: each the place's type asks, and
    /// each the type of a place that holds it asks of a part that holds it.
    #[must_use]
    pub fn written_refinements(&self, op: OpId) -> Vec<WrittenRefinement<'_>> {
        todo!()
    }
}

/// A refinement a call of a writing definition is asked to leave true: one
/// its op's call leaves true of a place it writes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DefinitionRefinement<'m> {
    answer: Declared<'m, kind::Answer>,
    written: WrittenRefinement<'m>,
}

impl<'m> DefinitionRefinement<'m> {
    /// The definition whose call is asked it.
    #[must_use]
    pub const fn answer(&self) -> Declared<'m, kind::Answer> {
        todo!()
    }

    /// The definition, as the routine its words name.
    #[must_use]
    pub fn definition(&self) -> Declared<'m, kind::CallableDecl> {
        todo!()
    }

    /// The refinement its op's call leaves true.
    #[must_use]
    pub const fn written(&self) -> &WrittenRefinement<'m> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Answer> {
    /// Each refinement a call of it is asked to leave true of a place it
    /// writes, where its op writes: each a call of its op through the op's
    /// interface leaves true.
    #[must_use]
    pub fn refinements(&self) -> Vec<DefinitionRefinement<'m>> {
        todo!()
    }
}

/// The type of the part `path` names of a value of `ty`, through the
/// record each field is read of.
pub(super) fn field_ty(layer: &Modelled, mut ty: TyId, path: &[FieldId]) -> Option<TyId> {
    todo!()
}

/// Each refinement a write of `written` may break, with the place whose
/// type asks it: each its own type asks, and each the type of a place
/// that holds it asks of a part that holds it, each place's type as
/// `place_ty` gives it. The nearest place comes first.
pub(super) fn asked(
    layer: &Modelled,
    written: &Place,
    place_ty: impl Fn(&Place) -> Option<TyId>,
) -> Vec<(Place, TyId, Ask)> {
    todo!()
}

/// Each move of the cases of `of`, the first of those alike by names.
fn moves<'a>(of: &'a MachineModel, symbols: &'a Symbols) -> Vec<MachineMove<'a>> {
    todo!()
}

/// `record` and each record a field of it holds, at any depth.
pub(super) fn held_records(layer: &Modelled, record: RecordId) -> BTreeSet<RecordId> {
    todo!()
}

impl<'m> Declared<'m, kind::Machine> {
    /// Its model, or why it has none; none where no layer declares it.
    #[must_use]
    pub fn model(&self) -> Option<Result<MachineRef<'m>, &'m Reported>> {
        todo!()
    }

    /// Each of its events that nothing brings, whether or not its model builds.
    #[must_use]
    pub fn unbrought(&self) -> Vec<Declared<'m, kind::Variant>> {
        todo!()
    }

    fn brings(&self, event: Event) -> bool {
        todo!()
    }

    /// Where `event` may come from: for a variant, its timer, the world,
    /// each send whose value may be it and each flow to the machine's
    /// component that carries it; for an op, each flow to the component
    /// that carries it.
    fn sources(&self, event: Event) -> Vec<EventSource> {
        todo!()
    }

    /// The machine it refines, where it refines one.
    #[must_use]
    pub fn refines(&self) -> Option<Declared<'m, kind::Machine>> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Component> {
    /// Each step of its machines.
    pub(crate) fn steps(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        todo!()
    }

    /// Each call its steps make, and each that a rule of an op it serves makes at the top,
    /// with where it is written and what it writes there.
    #[must_use]
    pub fn component_calls(&self) -> Vec<(CalleeRef<'m>, NodeRef, ReachAt<'m>)> {
        todo!()
    }
}

impl Modelled {
    /// Each rule of the own layer the steps check asks in any state.
    pub fn unheld_rules(&self) -> impl Iterator<Item = Declared<'_, kind::Rule>> {
        todo!()
    }

    /// Each op that several machines of one home could serve, so none does, with them.
    pub fn ambiguous_ops(
        &self,
    ) -> impl Iterator<Item = (Declared<'_, kind::Op>, Vec<Declared<'_, kind::Machine>>)> {
        todo!()
    }
}
