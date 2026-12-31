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
use crate::form::{BodyKey, Goes, KeptRule, StepOn};
use crate::model::declared::kind;
use crate::term::Viewed;
use fair_names::layout::LaidOut;
use fair_names::symbols::{
    ConstId, FieldId, Group as _, MachineId, OpId, RecordId, RuleId, Sym, VariantId,
};
use fair_terms::{CallRef, Callee, Passed, TermId, TermRef, Terms, Viewed as ViewedTerms};
use fair_types::StateSet;
use fair_types::asks::{Ask, PartStep, RefineId};

use super::declared::{Any, CalleeRef, Declared};
use super::effects::{CallReach, CallSite, Site, StopsIn};
use super::flow::{EventSource, HasFlows as _, Sent, UnmadeSend};
use super::lines::{Crossing, LineRef, Reply, SentRef};
use super::machine::{
    Event, Frame, Guard, GuardOf, HeldWhen, Home, MachineModel, MachineMove, MoveKey, NamedStep,
    Naming, StateNth, Step, StepBy, StepId, StepTake, TakerId, Unrefined, clock, process_events,
    stood,
};
use super::place::{Place, PlaceAt, Reach, ReachAt, ReachesAll, Root};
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
        self.cmp(other).is_eq()
    }
}

impl Eq for State<'_> {}

// By machine, then in the order of the machine's states, which is the order of their ids.
impl Ord for State<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let machine = |one: &Self| one.machine.declared();
        machine(self)
            .cmp(&machine(other))
            .then_with(|| self.nth.cmp(&other.nth))
    }
}

impl PartialOrd for State<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A value passed to [`MachineRef::named`] was not a variant of that machine's
/// state enum.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotState;

impl<'m> State<'m> {
    /// The variant it is.
    fn declared(&self) -> Declared<'m, kind::Variant> {
        Declared::of(self.machine.model, self.id.symbol())
    }

    /// The path of the variant it is, which a reader cites it by.
    #[must_use]
    pub fn path(&self) -> NodePath {
        self.declared().path()
    }

    /// The name of the variant it is.
    #[must_use]
    pub fn name(&self) -> &'m Name {
        let declared: Declared<'m, kind::Variant> = self.declared();
        declared.name()
    }

    /// The machine it is a state of.
    #[must_use]
    pub const fn machine(&self) -> MachineRef<'m> {
        self.machine
    }

    /// Whether its machine's line names it terminal: no step need leave
    /// it. False where its machine's terminal states do not read.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        (self.machine.of.line.terminal.as_ref()).is_ok_and(|ends| ends.contains(&self.id))
    }

    /// Whether a run may stay in it for good: it is terminal, or its machine
    /// says by `via rests` that a run may rest there.
    #[must_use]
    pub fn may_stay(&self) -> bool {
        self.is_terminal() || self.machine.rests().contains(&self.id)
    }

    /// The error a goal about it rests on: its machine's cases, initial or
    /// terminal states not reading.
    #[must_use]
    pub const fn failure(&self) -> Option<&'m Reported> {
        match &self.machine.of.known {
            Ok(()) => None,
            Err(why) => Some(why),
        }
    }

    /// The variant id of this state.
    #[must_use]
    pub const fn id(&self) -> VariantId {
        self.id
    }

    /// The `(state, event)` pair of this state on `event`.
    #[must_use]
    pub const fn on(&self, event: Event) -> Pair<'m> {
        Pair::of(*self, event)
    }

    /// Its place among its machine's states.
    pub(crate) const fn nth(&self) -> StateNth {
        self.nth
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

/// A state of one machine with an event the machine takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair<'m> {
    state: State<'m>,
    event: Event,
}

impl<'m> Pair<'m> {
    pub(crate) const fn of(state: State<'m>, event: Event) -> Pair<'m> {
        Pair { state, event }
    }

    /// The state.
    #[must_use]
    pub const fn state(&self) -> State<'m> {
        self.state
    }

    /// The event.
    #[must_use]
    pub fn event(&self) -> Declared<'m, kind::Event> {
        Declared::of(self.state.machine.model, Sym::from(self.event))
    }

    /// The steps that take it, in order, as the pairs table gives them.
    pub fn takers(&self) -> impl Iterator<Item = Taker<'m>> + use<'m> {
        let machine = self.state.machine;
        let pair = *self;
        let takers = machine.of.pairs.get(&(self.state.nth(), self.event));
        (takers.into_iter().flatten()).map(move |taker| Taker {
            step: machine.taker(*taker),
            pair,
        })
    }

    /// Whether any step of its machine takes it.
    #[must_use]
    pub fn has_takers(&self) -> bool {
        self.takers().next().is_some()
    }

    /// The error a goal about it rests on: its state's failure, else the
    /// first taker's guard not reading.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        (self.state.failure())
            .or_else(|| self.takers().find_map(|taker| taker.step().guard().err()))
    }

    /// Whether some step that takes it is taken whatever holds.
    #[must_use]
    pub fn always_taken(&self) -> bool {
        self.takers().any(|taker| taker.step().always_taken())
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
        self.step
    }

    /// The pair it takes.
    #[must_use]
    pub const fn pair(&self) -> Pair<'m> {
        self.pair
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
        (self.steps[0].at(), self.steps[1].at())
    }

    /// The first pair both take.
    #[must_use]
    pub const fn first(&self) -> Pair<'m> {
        self.first
    }

    /// The error a goal about it rests on: the first step's guard not
    /// reading, else the second's.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        let [first, second] = self.steps;
        first.guard().err().or(second.guard().err())
    }

    /// Whether both its steps are taken whatever holds.
    #[must_use]
    pub fn always_taken(&self) -> bool {
        self.steps.iter().all(StepRef::always_taken)
    }

    /// Each pair both take, as each step's taker of it, in the first step's order.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = [Taker<'m>; 2]> + use<'m> {
        let [first, second] = self.steps;
        first.takes().filter_map(move |taker| {
            let pair = taker.pair;
            second
                .takes()
                .find(|other| other.pair == pair)
                .map(|other| [taker, other])
        })
    }
}

/// The brand of one machine, which an opener gives fresh. It is
/// invariant in `'b`, so no two brands unify.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Brand<'b>(PhantomData<fn(&'b ()) -> &'b ()>);

impl<'b> Brand<'b> {
    const fn new() -> Self {
        Brand(PhantomData)
    }

    const fn own<H>(self, handle: H) -> Own<'b, H> {
        Own {
            handle,
            brand: self,
        }
    }

    fn iter<H>(self, items: impl Iterator<Item = H>) -> impl Iterator<Item = Own<'b, H>> {
        items.map(move |item| self.own(item))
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
        &self.handle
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
        self.machine
    }

    /// Its states, in the order of their ids.
    pub fn states(&self) -> impl Iterator<Item = Own<'b, State<'m>>> + use<'m, 'b> {
        self.brand.iter(self.machine.states())
    }

    /// Each step.
    pub fn steps(&self) -> impl Iterator<Item = Own<'b, StepRef<'m>>> + use<'m, 'b> {
        self.brand.iter(self.machine.steps())
    }

    /// Its initial state, or why it has none.
    ///
    /// # Errors
    /// Returns the report when its line's initial state did not read.
    pub fn initial(&self) -> Result<Own<'b, States<'m>>, &'m Reported> {
        Ok(self.brand.own(self.machine.initial()?))
    }

    /// A reader's value for each state, as `f` gives it.
    pub fn per_state<T>(
        &self,
        f: impl FnMut(Own<'b, State<'m>>) -> T,
    ) -> Per<'m, 'b, State<'m>, T> {
        Per {
            machine: self.machine,
            values: self.states().map(f).collect(),
            of: PhantomData,
        }
    }

    /// A reader's value for each step, as `f` gives it.
    pub fn per_step<T>(
        &self,
        f: impl FnMut(Own<'b, StepRef<'m>>) -> T,
    ) -> Per<'m, 'b, StepRef<'m>, T> {
        Per {
            machine: self.machine,
            values: self.steps().map(f).collect(),
            of: PhantomData,
        }
    }
}

impl<'m, 'b> Own<'b, StepRef<'m>> {
    /// Each pair it is a taker of, in the order of the pairs table.
    pub fn takes(&self) -> impl Iterator<Item = Own<'b, Taker<'m>>> + use<'m, 'b> {
        self.brand.iter(self.handle.takes())
    }

    /// The sets of states it leaves, one for each its line names.
    ///
    /// # Errors
    /// Why its line's states do not read.
    pub fn sets_left(
        &self,
    ) -> Result<impl Iterator<Item = Own<'b, States<'m>>> + use<'m, 'b>, &'m Reported> {
        Ok(self.brand.iter(self.handle.sets_left()?))
    }

    /// The states its target names, none for exit, stay or refuse.
    #[must_use]
    pub fn target_set(&self) -> Option<Own<'b, States<'m>>> {
        self.target_states().ok().flatten()
    }

    /// The states its target names, none for exit, stay or refuse.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn target_states(&self) -> Result<Option<Own<'b, States<'m>>>, &'m Reported> {
        let brand = self.brand;
        self.handle
            .target_states()
            .map(|opt| opt.map(|set| brand.own(set)))
    }

    /// The states this step can land in: the states it leaves when it stays,
    /// its target states when it moves to states, or none on exit, refuse, or error.
    #[must_use]
    pub fn entered(&self) -> Vec<Own<'b, State<'m>>> {
        self.brand.iter(self.handle.entered().into_iter()).collect()
    }
}

impl<'m, 'b> Own<'b, States<'m>> {
    /// Each state it names that is one of its machine's.
    pub fn members(&self) -> impl Iterator<Item = Own<'b, State<'m>>> + use<'m, 'b> {
        self.brand.iter(self.handle.members())
    }
}

impl<'m, 'b> Own<'b, Pair<'m>> {
    /// The state.
    #[must_use]
    pub fn state(&self) -> Own<'b, State<'m>> {
        self.brand.own(self.handle.state())
    }

    /// The steps that take it, in order.
    pub fn takers(&self) -> impl Iterator<Item = Own<'b, Taker<'m>>> + use<'m, 'b> {
        self.brand.iter(self.handle.takers())
    }
}

impl<'m, 'b> Own<'b, Taker<'m>> {
    /// The step.
    #[must_use]
    pub fn step(&self) -> Own<'b, StepRef<'m>> {
        self.brand.own(self.handle.step())
    }

    /// The pair it takes.
    #[must_use]
    pub fn pair(&self) -> Own<'b, Pair<'m>> {
        self.brand.own(self.handle.pair())
    }
}

impl<'m, 'b> Own<'b, Overlap<'m>> {
    /// Each pair both take, as each step's taker of it, in the first step's order.
    pub fn pairs(&self) -> impl Iterator<Item = [Own<'b, Taker<'m>>; 2]> + use<'m, 'b> {
        let brand = self.brand;
        (self.handle.pairs()).map(move |pair| pair.map(|taker| brand.own(taker)))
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
        let route = self.rule().route()?;
        Some(route.asked().map(|(_, binds)| binds))
    }
}

/// A handle a session across a step is opened from: a rule a step keeps or
/// leaves met, or the step itself.
pub trait Stepping<'m>: Clone {
    /// The step the handle is asked across.
    fn step(&self) -> StepRef<'m>;

    /// The places that hold any value of their types after the step, beside
    /// those it writes.
    fn sets(&self) -> Reach {
        Reach::NOTHING
    }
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
        StepRule {
            step,
            rule,
            kind: PhantomData,
        }
    }
}

impl<'m, K: Copy> Graded<'m> for StepRule<'m, K> {
    fn rule(&self) -> Declared<'m, kind::Rule> {
        Declared::of(self.step.machine.model, self.rule.symbol())
    }
}

impl<'m, K: Clone> Stepping<'m> for StepRule<'m, K> {
    fn step(&self) -> StepRef<'m> {
        self.step
    }

    // A start meets each rule of a state, so one is asked of the start that sets nothing.
    fn sets(&self) -> Reach {
        let mut rules = self.step.machine.of.rules.iter();
        let held = rules.find(|held| held.rule == self.rule);
        let is_across = held.is_some_and(|held| !held.over.is_state());
        let starts = self.step.starts().filter(|_| is_across);
        starts.cloned().unwrap_or(Reach::NOTHING)
    }
}

/// A step as a run takes it, which goes on from what a start of the process
/// sets.
#[derive(Clone, Copy, Debug)]
pub struct RunStep<'m>(pub StepRef<'m>);

impl<'m> Stepping<'m> for RunStep<'m> {
    fn step(&self) -> StepRef<'m> {
        self.0
    }

    fn sets(&self) -> Reach {
        self.0.starts().cloned().unwrap_or(Reach::NOTHING)
    }
}

impl<'m> Stepping<'m> for Refinement<'m> {
    fn step(&self) -> StepRef<'m> {
        Refinement::step(self)
    }
}

impl<'m> Stepping<'m> for StepRef<'m> {
    fn step(&self) -> StepRef<'m> {
        *self
    }
}

impl<'m, K: Copy> Kept<'m> for StepRule<'m, K> {}

impl<'m> HeldRule<'m> {
    /// The places it reads after the step that a start of the process sets,
    /// but for the state of the machine, which is an initial one.
    pub fn reads_of_a_start(&self) -> impl Iterator<Item = PlaceAt<'m>> + use<'m> {
        let machine = self.step.machine;
        let sets = self.sets();
        let rules = machine.of.rules.iter();
        let held = rules.filter(|held| held.rule == self.rule);
        let read = held.filter_map(|held| held.reads_after.places()).flatten();
        let is_set =
            |place: &&Place| !machine.of.state.holds(place) && sets.touches(|one| one.meets(place));
        let read: Vec<Place> = read.filter(is_set).cloned().collect();
        read.into_iter()
            .map(move |place| PlaceAt::new(machine.model, place))
    }
}

// The values are in the order of their ids.
impl<'m, 'b, T> Per<'m, 'b, State<'m>, T> {
    /// The value for `at`, a state of its machine.
    #[must_use]
    pub fn get(&self, at: Own<'b, State<'m>>) -> &T {
        &self.values[at.handle.nth.index()]
    }

    /// The value for `at`, a state of its machine, to change.
    pub fn get_mut(&mut self, at: Own<'b, State<'m>>) -> &mut T {
        &mut self.values[at.handle.nth.index()]
    }

    /// Each state with its value, in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = (Own<'b, State<'m>>, &T)> {
        let brand = Brand::new();
        brand.iter(self.machine.states()).zip(&self.values)
    }
}

impl<'m, 'b, T> Per<'m, 'b, StepRef<'m>, T> {
    /// Each step with its value, in the order of the steps.
    pub fn iter(&self) -> impl Iterator<Item = (Own<'b, StepRef<'m>>, &T)> {
        let brand = Brand::new();
        brand.iter(self.machine.steps()).zip(&self.values)
    }
}

impl PartialEq for MachineRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declared() == other.declared()
    }
}

impl Eq for MachineRef<'_> {}

impl PartialEq for StepRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for StepRef<'_> {}

// By machine, then in the order of the machine's steps.
impl Ord for StepRef<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let machine = |one: &Self| one.machine.declared();
        machine(self)
            .cmp(&machine(other))
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for StepRef<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'m> MachineRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, of: &'m MachineModel) -> MachineRef<'m> {
        MachineRef { model, of }
    }

    pub(crate) fn step(&self, id: StepId) -> StepRef<'m> {
        StepRef::of(*self, id, self.of.steps.get(id))
    }

    pub(crate) fn taker(&self, id: TakerId) -> StepRef<'m> {
        self.step(id.step())
    }

    /// The model this machine belongs to.
    #[must_use]
    pub const fn model(&self) -> &'m Modelled {
        self.model
    }

    /// The node of this machine's line.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.of.at
    }

    /// The type of this machine's state.
    #[must_use]
    pub const fn state_ty(&self) -> TyId {
        self.of.line.ty
    }

    /// The type of an instance this machine runs over, if any.
    #[must_use]
    pub const fn instance_ty(&self) -> Option<TyId> {
        self.of.instance
    }

    /// The collection place this machine runs an instance for each member of, if any.
    #[must_use]
    pub const fn collection(&self) -> Option<&'m Place> {
        self.of.each.as_ref()
    }

    /// The type of what `place` holds, through the fields of records.
    #[must_use]
    pub fn place_ty(&self, place: &Place) -> Option<TyId> {
        let layer = self.model;
        let root = place.root().ty(layer.signed().sigs(), self.of.instance)?;
        field_ty(layer, root, place.path())
    }

    /// The machine.
    #[must_use]
    pub fn declared(&self) -> Declared<'m, kind::Machine> {
        Declared::of(self.model, self.of.machine.symbol())
    }

    /// Each step.
    pub fn steps(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        let machine = *self;
        machine.of.steps.ids().map(move |id| machine.step(id))
    }

    /// Its states, in the order of their ids.
    pub fn states(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        let machine = *self;
        StateNth::each(&machine.of.sort).map(move |(nth, id)| State { machine, nth, id })
    }

    /// The states `via rests` on it names: none where it carries none, or one
    /// whose value does not read.
    fn rests(&self) -> BTreeSet<VariantId> {
        let vocab = self.model.vocab();
        let named = self.declared().names_by(vocab.rests, vocab.rests_at);
        named.into_iter().filter_map(VariantId::of).collect()
    }

    /// Each state its line and `via rests` name that is none of its states.
    pub fn misnamed(&self) -> impl Iterator<Item = Declared<'m, kind::Variant>> + use<'m> {
        let machine = *self;
        let initial = (machine.of.line.initial.as_ref().into_iter()).flat_map(StateSet::each);
        let terminal = (machine.of.line.terminal.as_ref().into_iter()).flat_map(|ends| ends.iter());
        initial
            .chain(terminal)
            .copied()
            .chain(machine.rests())
            .filter(move |id| machine.state_of(*id).is_none())
            .map(move |id| Declared::of(machine.model, id.symbol()))
    }

    /// Its state that is the variant `id`, where it is one.
    pub(crate) fn state_of(&self, id: VariantId) -> Option<State<'m>> {
        let nth = StateNth::nth_of(&self.of.sort, id)?;
        Some(State {
            machine: *self,
            nth,
            id,
        })
    }

    /// The values its events take, in order.
    pub fn events(&self) -> impl Iterator<Item = Declared<'m, kind::Event>> + use<'m> {
        let model = self.model;
        let values = self
            .of
            .events
            .as_ref()
            .map_or(&[][..], super::machine::FiniteSort::values);
        values
            .iter()
            .map(move |event| Declared::of(model, event.symbol()))
    }

    /// The record type holding this machine's state (when its state is a field of a record), if any.
    #[must_use]
    pub fn state_record(&self) -> Option<Declared<'m, kind::Record>> {
        let types = self.model.signed().types();
        let ty = match self.of.line.root {
            Some(fair_names::symbols::forms::StatePlace::Var(var)) => {
                *self.model.signed().sigs().of(var).ok()?
            }
            Some(fair_names::symbols::forms::StatePlace::Instance(m)) => {
                self.model.signed().sigs().of(m).ok()?.instance?
            }
            Some(fair_names::symbols::forms::StatePlace::Store(_)) => return None,
            None => self.of.instance?,
        };
        let record = types.ty(ty).laid_out_by()?;
        Some(Declared::of(self.model, record.symbol()))
    }

    /// The enum whose variants are its states, where they are an enum's.
    #[must_use]
    pub fn state_enum(&self) -> Option<Declared<'m, kind::Enum>> {
        let state = self.states().next()?;
        let symbols = self.model.signed().names().symbols();
        Some(Declared::of(
            self.model,
            symbols.enum_of(state.id)?.symbol(),
        ))
    }

    /// Whether a run of it has an end to come to: a state it may stay in, or a
    /// step that exits.
    #[must_use]
    pub fn has_end(&self) -> bool {
        self.states().any(|state| state.may_stay()) || self.steps().any(|step| step.exits())
    }

    /// Its initial states, or empty when its line's initial state did not read.
    #[must_use]
    pub fn initial_states(&self) -> Vec<State<'m>> {
        self.initial()
            .map_or_default(|states| states.members().collect())
    }

    /// Its initial state, or why it has none.
    ///
    /// # Errors
    /// Returns the report when its line's initial state did not read.
    pub(crate) fn initial(&self) -> Result<States<'m>, &'m Reported> {
        let machine = *self;
        (self.of.line.initial.as_ref()).map(|set| States::of(machine, set))
    }

    /// Each two steps of different transitions that take one pair, with the first pair both take.
    pub fn overlaps(&self) -> impl Iterator<Item = Overlap<'m>> + use<'m> {
        let machine = *self;
        let mut shared: BTreeMap<(StepId, StepId), Pair<'m>> = BTreeMap::new();
        for ((nth, event), takers) in &self.of.pairs {
            let Some(state) = machine.state_at(*nth) else {
                continue;
            };
            for (at, first) in takers.iter().enumerate() {
                for second in &takers[at.saturating_add(1)..] {
                    if machine.taker(*first).step.at != machine.taker(*second).step.at {
                        shared
                            .entry((first.step(), second.step()))
                            .or_insert(Pair::of(state, *event));
                    }
                }
            }
        }
        let found: Vec<Overlap<'m>> = shared
            .into_iter()
            .map(|((first, second), pair)| Overlap {
                steps: [machine.step(first), machine.step(second)],
                first: pair,
            })
            .collect();
        found.into_iter()
    }

    /// Each of its states, in declaration order (`VariantId` / `Sym` order),
    /// with each event it takes (its own events and each op a case takes),
    /// deduplicated in declaration order (`Sym` order, matching `Declared`).
    pub(crate) fn pairs(&self) -> impl Iterator<Item = Pair<'m>> + use<'m> {
        let machine = *self;
        let ops = (machine.steps())
            .filter(StepRef::is_case)
            .flat_map(|step| step.events())
            .filter(|event| event.as_kind::<kind::Op>().is_some());
        let events: BTreeSet<_> = machine
            .events()
            .chain(ops)
            .map(|event| event.id())
            .collect();
        let mut found = Vec::new();
        for state in machine.states() {
            for event in &events {
                found.push(Pair::of(state, *event));
            }
        }
        found.into_iter()
    }

    /// Each pair some case must take: of a state that is not terminal, on an
    /// event something brings it and its `otherwise` does not answer.
    ///
    /// Pairs come in declaration order: outer over the machine's states in
    /// declaration order (`VariantId` / `Sym` order), inner over its events
    /// and case-taken ops deduplicated in declaration order (`Sym` order,
    /// matching `Declared` rather than grouping variants before ops).
    pub fn owed_pairs(&self) -> impl Iterator<Item = Pair<'m>> + use<'m> {
        let machine = *self;
        self.pairs().filter(move |pair| {
            let event = pair.event();
            !machine.answers(event) && !pair.state().is_terminal() && machine.delivers(event)
        })
    }

    /// Whether `term` reads the place its state is held in, as a whole.
    #[must_use]
    pub fn is_state(&self, term: TermRef<'_>) -> bool {
        let place = term.place().and_then(|path| Place::of(&path, &self.doer()));
        place.as_ref() == Some(self.state())
    }

    /// Its state that is the place `nth` among its states.
    fn state_at(&self, nth: StateNth) -> Option<State<'m>> {
        let id = *self.of.sort.values().get(nth.index())?;
        Some(State {
            machine: *self,
            nth,
            id,
        })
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
        let mut named = Vec::new();
        for value in values {
            let EvalValue::Variant(fields) = value.raw() else {
                return Err(NotState);
            };
            let id = fields.of();
            if !self.states().any(|state| state.id == id) {
                return Err(NotState);
            }
            named.push(id);
        }
        Ok(self
            .states()
            .filter(|state| named.contains(&state.id))
            .collect())
    }

    /// Whether its `otherwise` answers `event` where no case takes it: `stay` answers a variant
    /// of its event enum, and `refuse` an op.
    #[must_use]
    fn answers(&self, event: Declared<'_, kind::Event>) -> bool {
        self.of
            .line
            .otherwise
            .is_some_and(|otherwise| match event.id() {
                Event::Variant(_) => otherwise.stays(),
                Event::Op(_) => otherwise.refuses(),
            })
    }

    /// Whether something brings `event` to it: an op a flow carries to its
    /// component, or a variant some origin raises. A flow raises a variant
    /// only from the outside or from another folder, whose components are
    /// read through their interface. From any other component, its send
    /// raises it.
    #[must_use]
    pub fn delivers(&self, event: Declared<'_, kind::Event>) -> bool {
        self.declared().brings(event.id())
    }

    /// Each place `event` may come from, as the flow line where it is one: none for a timer, the world or a send.
    pub fn origins(
        &self,
        event: Declared<'_, kind::Event>,
    ) -> impl Iterator<Item = Option<LineRef<'m>>> + use<'m> {
        let model = self.model;
        let origins = self.declared().sources(event.id());
        (origins.into_iter()).map(move |origin| origin.flow().map(|flow| LineRef::of(model, flow)))
    }

    /// How `event` may come to it.
    #[must_use]
    pub fn comes(&self, event: Event) -> Comes<'m> {
        let model = self.model;
        let sources = self.declared().sources(event);
        let is_free = |one: &EventSource| match one {
            EventSource::Observed => true,
            EventSource::Flow(line) => LineRef::of(model, *line).is_from_outside(),
            EventSource::Timer | EventSource::Send(_) => false,
        };
        if sources.iter().any(is_free) {
            return Comes::Freely;
        }
        let (mut by, mut made) = (Vec::new(), BTreeSet::new());
        let each = model.every::<kind::Machine>();
        for machine in each.filter_map(|one| one.model()?.ok()) {
            for step in machine.steps() {
                // One whose calls do not read may send it.
                let Ok(crossings) = step.crossings() else {
                    return Comes::Unsaid;
                };
                let brings = crossings.filter(|(one, _)| one.brings(event.item(), *self));
                let sites: Vec<NodeRef> = brings.map(|(one, _)| one.sent().at()).collect();
                if !sites.is_empty() && by.last() != Some(&machine.declared()) {
                    by.push(machine.declared());
                }
                made.extend(sites);
            }
        }
        // A component of another folder is read through its interface, where no
        // machine of it is seen to send the event.
        let is_apart = |one: &EventSource| match one {
            EventSource::Flow(line) => {
                let line = LineRef::of(model, *line);
                line.crosses() && !by.iter().any(|one| line.is_from(*one))
            }
            EventSource::Observed | EventSource::Timer | EventSource::Send(_) => false,
        };
        if sources.iter().any(is_apart) {
            return Comes::Freely;
        }
        let home = model.flows().home(self.of.machine);
        let is_unsaid = |one: &EventSource| match one {
            EventSource::Timer => true,
            EventSource::Send(id) => model.flows().sent().any(|(sent, row)| {
                let lands = row.landings.iter().any(|landing| Some(landing.to) == home);
                sent == *id && lands && !made.contains(&row.at)
            }),
            EventSource::Observed | EventSource::Flow(_) => false,
        };
        let is_open = match event {
            // It is taken as a part of the step that calls it.
            Event::Op(_) => !by.is_empty(),
            // A flow says something sends it, and nothing does yet.
            Event::Variant(_) => by.is_empty() && !sources.is_empty(),
        };
        // A call of an effect may stand for its step on it.
        let is_called = || {
            let mut each = model.every::<kind::Effect>();
            each.any(|effect| {
                let effect = Callee::Made(fair_terms::StepMade::Effect(effect.id()));
                let step = model.footprint(effect).step();
                step.is_some_and(|step| {
                    step.machine == self.of.machine && Event::Variant(step.on) == event
                })
            })
        };
        if is_open || sources.iter().any(is_unsaid) || is_called() {
            Comes::Unsaid
        } else if by.is_empty() {
            Comes::Freely
        } else {
            Comes::Sent(by)
        }
    }

    /// The instance its bodies read by their bare names.
    #[must_use]
    pub fn doer(&self) -> Place {
        Place::over(self.of.machine, &self.of.line)
    }

    /// Any one member of the collection it runs an instance for each of, which
    /// no step writes: a rule asked of it is asked of every member.
    #[must_use]
    pub fn any_member(&self) -> Place {
        Place::any_member(self.of.machine)
    }

    /// The state rules that hold before each of its steps, skipping rules graded
    /// `may`: those it is held to, and those over what no step changes.
    pub fn state_rules(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        let at_rest = self.model.rules_at_rest(self.of.machine);
        self.held_state_rules().chain(at_rest.iter().copied())
    }

    /// Those of [`Self::state_rules`] that may rule out a run of it: a rule over what
    /// no step changes says nothing of one where only a rule across a step reads that.
    pub fn run_rules(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        let at_rest = self.model.rules_at_rest_in_runs(self.of.machine);
        self.held_state_rules().chain(at_rest.iter().copied())
    }

    fn held_state_rules(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        let model = self.model;
        let rules = &self.of.rules;
        rules.iter().filter_map(move |held| {
            if !held.over.is_state() {
                return None;
            }
            let viewed = model.bodies().view(held.rule)?;
            if model
                .bodies()
                .route(viewed)
                .asked()
                .is_err_and(|not| not.allowed())
            {
                return None;
            }
            Some(held.rule)
        })
    }

    /// The state rules it is held to that are its own or of no machine, which
    /// each state a run of it starts in has to meet.
    pub fn start_rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        let (model, own) = (self.model, self.of.machine);
        let ours = (self.of.rules.iter()).filter(move |held| held.is_at_start(own, model));
        ours.map(move |held| Declared::of(model, held.rule.symbol()))
    }

    /// When this machine is held to `rule`, none if `rule` is not held by it.
    #[must_use]
    pub fn held_when(&self, rule: RuleId) -> Option<&'m HeldWhen> {
        let held = self.of.rules.iter().find(|held| held.rule == rule)?;
        Some(&held.over)
    }

    /// Whether a step of it rests on an error.
    pub(super) fn has_step_on_error(&self) -> bool {
        self.steps().any(|step| step.rests_on_error())
    }

    /// Whether the rule `rule`, which it is held to, reads the instance it runs
    /// over.
    #[must_use]
    pub fn rule_reads_one(&self, rule: RuleId) -> bool {
        let one = self.doer();
        let mut rules = self.of.rules.iter().filter(|held| held.rule == rule);
        rules.any(|held| held.reads.touches(|read| read.meets(&one)))
    }

    /// The place its state is held in.
    #[must_use]
    pub fn state(&self) -> &'m Place {
        &self.of.state
    }

    /// The rules it is held to.
    pub(crate) fn rules(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        let model = self.model;
        (self.of.rules.iter()).map(move |held| Declared::of(model, held.rule.symbol()))
    }

    /// Each move that keeps it from refining `refined`, the moves of both compared by names.
    #[must_use]
    pub fn unrefined(&self, refined: MachineRef<'m>) -> Vec<(Unrefined, MachineMove<'m>)> {
        let (own, theirs) = (self.moves(), refined.moves());
        let by_key = |moves: &[MachineMove<'m>]| -> BTreeMap<MoveKey<'m>, MachineMove<'m>> {
            moves.iter().map(|moved| (moved.key(), *moved)).collect()
        };
        let (kept, allowed) = (by_key(&own), by_key(&theirs));
        let required = theirs.into_iter().filter(|moved| moved.is_must);
        let unkept = required.filter_map(|moved| match kept.get(&moved.key()) {
            None => Some((Unrefined::Dropped, moved)),
            Some(mine) if !mine.is_must => Some((Unrefined::Weakened, *mine)),
            Some(_) => None,
        });
        let added = (own.into_iter())
            .filter(|moved| !allowed.contains_key(&moved.key()))
            .map(|moved| (Unrefined::Added, moved));
        unkept.chain(added).collect()
    }

    /// Each move of its cases, the first of those alike by names, and `must` where one of them
    /// is.
    fn moves(&self) -> Vec<MachineMove<'m>> {
        let symbols = self.model.signed().names().symbols();
        let mut each: Vec<MachineMove<'m>> = Vec::new();
        let mut nth: BTreeMap<MoveKey<'m>, usize> = BTreeMap::new();
        for step in self.steps().filter(StepRef::is_case) {
            let Ok(to) = step.step.to.as_ref() else {
                continue;
            };
            for state in step.step.leaves() {
                for event in step.step.events() {
                    let moved = MachineMove {
                        state,
                        event,
                        to,
                        at: step.step.at,
                        is_must: step.is_must(),
                        symbols,
                    };
                    let first = *nth.entry(moved.key()).or_insert(each.len());
                    match each.get_mut(first) {
                        Some(alike) => alike.is_must |= moved.is_must,
                        None => each.push(moved),
                    }
                }
            }
        }
        each
    }

    /// Each case step that owes a shadow check: shadowed by an earlier case or
    /// standing under a condition that may fail, deduplicated by `(at, named)`.
    pub fn owed_cases(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        let mut seen = Vec::new();
        let mut owed = Vec::new();
        for step in self.steps() {
            let below = step.guard().is_ok_and(Guard::may_fail);
            if !step.is_case() || !(step.shadowed() || below) {
                continue;
            }
            let key = (step.at(), step.named());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            owed.push(step);
        }
        owed.into_iter()
    }

    /// Whether the type of its instance holds `record`.
    #[must_use]
    pub(crate) fn instance_holds(&self, record: Declared<'_, kind::Record>) -> bool {
        let layer = self.model;
        let held = held_records(layer, record.id());
        (self.of.instance)
            .and_then(|ty| layer.signed().types().records_reached(ty).first().copied())
            .is_some_and(|own| held.contains(&own))
    }

    /// What `f` gives of it under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>) -> R) -> R {
        f(Branded {
            machine: self,
            brand: Brand::new(),
        })
    }

    fn branded_with<H, R>(
        self,
        handle: H,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, H>) -> R,
    ) -> R {
        let brand = Brand::new();
        f(
            Branded {
                machine: self,
                brand,
            },
            brand.own(handle),
        )
    }
}

impl<'m> State<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, State<'m>>) -> R) -> R {
        self.machine.branded_with(self, f)
    }
}

impl<'m> StepRef<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(
        self,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, StepRef<'m>>) -> R,
    ) -> R {
        self.machine.branded_with(self, f)
    }
}

impl<'m> Pair<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(self, f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, Pair<'m>>) -> R) -> R {
        self.state.machine.branded_with(self, f)
    }
}

impl<'m> Overlap<'m> {
    /// What `f` gives of it and its machine under a fresh brand, which `R` cannot name.
    pub fn branded<R>(
        self,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, Own<'b, Overlap<'m>>) -> R,
    ) -> R {
        self.first.state.machine.branded_with(self, f)
    }
}

impl<'m> States<'m> {
    pub(crate) const fn of(machine: MachineRef<'m>, set: &'m StateSet) -> States<'m> {
        States { machine, set }
    }

    /// Each state it names that is one of its machine's.
    /// Each state in this state set.
    pub fn members(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        let machine = self.machine;
        (self.set.each().iter()).filter_map(move |id| machine.state_of(*id))
    }

    /// Whether it names `state`, a state of its own machine, whatever a const chooses.
    #[must_use]
    pub fn contains(&self, state: State<'m>) -> bool {
        self.members().any(|one| one == state)
    }

    /// Whether a const chooses among them.
    #[must_use]
    pub fn chooses(&self) -> bool {
        self.set.choice().is_some()
    }

    /// The const that chooses among these states, if any.
    #[must_use]
    pub const fn choice(&self) -> Option<ConstId> {
        self.set.choice()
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
        self.tests_pattern
    }

    /// The viewed event or op clause matched by this transition case.
    #[must_use]
    pub fn on(&self) -> StepOn<ViewedTerms<'m>> {
        self.on.view(self.terms)
    }

    /// Conditions that must hold for this case to be taken.
    pub fn holds(&self) -> impl Iterator<Item = TermRef<'m>> + use<'m> {
        let terms = self.terms;
        self.holds.iter().map(move |id| terms.term(*id))
    }

    /// Earlier cases' conditions that must fail for this case to be taken.
    pub fn fails(&self) -> impl Iterator<Item = TermRef<'m>> + use<'m> {
        let terms = self.terms;
        self.fails.iter().map(move |id| terms.term(*id))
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
        StepRef { machine, id, step }
    }

    /// Its machine.
    #[must_use]
    pub const fn machine(&self) -> MachineRef<'m> {
        self.machine
    }

    /// Its transition's line, or the machine's for a step it implies.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        self.step.at
    }

    /// It as a finding names it.
    #[must_use]
    pub fn named(&self) -> NamedStep<NodeRef> {
        let by = Naming {
            machine: self.machine,
            id: self.id,
        }
        .named(self.step.by);
        NamedStep {
            machine: self.machine.of.at,
            by,
        }
    }

    /// This step in words, citing its states, events, target, or op.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let symbols = self.machine.model.signed().names().symbols();
        match self.step.by {
            StepBy::Case(nth) => {
                let mut out = CitedText::new();
                let left: Vec<State<'m>> = self.left().collect();
                let total = self.machine.states().count();
                if left.is_empty() {
                    out = out.text("?");
                } else if left.len() == total && total > 3 {
                    out = out.text("*");
                } else {
                    for (at, state) in left.iter().enumerate() {
                        if at > 0 {
                            out = out.text(", ");
                        }
                        out = out.cite(state.path());
                    }
                }
                out = out.text(" on ");
                match &self.step.on {
                    Ok(takes) if !takes.is_empty() => {
                        for (at, take) in takes.iter().enumerate() {
                            if at > 0 {
                                out = out.text(", ");
                            }
                            out = out.cite(symbols.path(take.taken.symbol()));
                        }
                    }
                    Ok(_) | Err(_) => {
                        out = out.text("?");
                    }
                }
                out = out.text(" → ");
                match &self.step.to {
                    Ok(goes) => {
                        out = out.then(&goes.said(symbols));
                    }
                    Err(_) => {
                        out = out.text("?");
                    }
                }
                let cases_on_line = self
                    .machine
                    .steps()
                    .filter(|other| other.step.at == self.step.at && other.step.by.is_case())
                    .count();
                if cases_on_line > 1 {
                    out = out.text(&format!(" (case {})", nth + 1));
                }
                out
            }
            StepBy::Otherwise => match &self.step.to {
                Ok(goes) => CitedText::new()
                    .text("otherwise ")
                    .then(&goes.said(symbols)),
                Err(_) => CitedText::new().text("otherwise"),
            },
            StepBy::Restart => CitedText::new().text("restart"),
            StepBy::Crash(crash) => CitedText::new()
                .text(&format!("crash after call {} of ", crash.call + 1))
                .then(&self.machine.step(crash.of).said()),
            StepBy::Served(op) => CitedText::new().text("on ").cite(symbols.path(op.symbol())),
        }
    }

    /// This step with its machine's name, as findings and ledger rows name it.
    #[must_use]
    pub fn said_of_machine(&self) -> CitedText<Cited> {
        CitedText::new()
            .text("step ")
            .then(&self.said())
            .text(" of ")
            .cite(self.machine.declared().path())
    }

    /// The sets of states it leaves, one for each its line names.
    ///
    /// # Errors
    /// Why its line's states do not read.
    pub fn sets_left(&self) -> Result<impl Iterator<Item = States<'m>> + use<'m>, &'m Reported> {
        let machine = self.machine;
        let sets = self.step.from.as_ref()?;
        Ok(sets.iter().map(move |set| States::of(machine, set)))
    }

    /// The event takes of this step, or why its line's events did not read.
    ///
    /// # Errors
    /// Returns the report when its line's events did not read.
    pub fn on_events(&self) -> Result<&'m [StepTake], &'m Reported> {
        self.step.on.as_deref()
    }

    /// Every event it takes.
    pub fn events(&self) -> impl Iterator<Item = Declared<'m, kind::Event>> + use<'m> {
        let model = self.machine.model;
        let step: &'m Step = self.step;
        step.events()
            .map(move |event| Declared::of(model, Sym::from(event)))
    }

    /// Where it goes, or why that does not read.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub(crate) fn goes(&self) -> Result<&'m Goes, &'m Reported> {
        self.step.to.as_ref()
    }

    /// Each terminal state this step leaves that its destination actually moves out of.
    pub fn leaves_terminal(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        let to = self.step.to.as_ref().ok();
        self.left().filter(move |state| {
            state.is_terminal() && to.is_some_and(|to| to.moves_out_of(*state))
        })
    }

    /// The states this step can land in: the states it leaves when it stays,
    /// its target states when it moves to states, or none on exit, refuse, or error.
    #[must_use]
    pub fn entered(&self) -> Vec<State<'m>> {
        let Ok(to) = &self.step.to else {
            return Vec::new();
        };
        let mut states = Vec::new();
        if to.stays() {
            states.extend(self.left());
        }
        if let Some(set) = self.target_set() {
            states.extend(set.members());
        }
        states
    }

    /// Whether its destination keeps the machine in the state it left.
    #[must_use]
    pub fn stays(&self) -> bool {
        self.step.to.as_ref().is_ok_and(Goes::stays)
    }

    /// Whether its destination exits or failed to read.
    #[must_use]
    pub fn exits_or_fails(&self) -> bool {
        self.step.to.as_ref().map_or(true, Goes::exits)
    }

    /// Whether its destination moves out of `state` (moves to a different state or exits).
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn moves_out_of(&self, state: State<'m>) -> Result<bool, &'m Reported> {
        self.step.to.as_ref().map(|to| to.moves_out_of(state))
    }

    /// The states its target names, none for exit, stay or refuse.
    ///
    /// # Errors
    /// Returns the report when its destination did not read.
    pub fn target_states(&self) -> Result<Option<States<'m>>, &'m Reported> {
        Ok(self
            .step
            .to
            .as_ref()?
            .state()
            .map(|set| States::of(self.machine, set)))
    }

    /// Whether this step is made by rules serving an op.
    #[must_use]
    pub const fn serves_op(&self) -> bool {
        self.step.by.served().is_some()
    }

    /// The first op event this step takes, if any.
    #[must_use]
    pub fn event_op(&self) -> Option<fair_names::symbols::OpId> {
        self.step.events().find_map(|event| match event {
            Event::Op(op) => Some(op),
            Event::Variant(_) => None,
        })
    }

    /// What this step answers when serving an op, if stated via `gives`.
    #[must_use]
    pub fn answer(&self) -> Option<TermRef<'m>> {
        let term = self.step.answer?;
        let line = self.step.line.as_ref()?;
        let opened = self.machine.model.bodies().open(line.step).ok()??;
        Some(opened.terms.term(term))
    }

    /// The viewed guard for this step, paired with its transition body's terms.
    ///
    /// # Errors
    /// Returns [`GuardError::Error`] when the guard or transition body holds an
    /// error, or [`GuardError::NoBody`] when the case has no elaborated body.
    pub fn step_guard(&self) -> Result<StepGuard<'m>, GuardError<'m>> {
        let guard = self.step.guard.as_ref().map_err(GuardError::Error)?;
        match &guard.0 {
            GuardOf::Always => Ok(StepGuard::Always),
            GuardOf::Untaken => Ok(StepGuard::Untaken),
            GuardOf::Case(case) => {
                let Some(line) = self.step.line.as_ref() else {
                    return Ok(StepGuard::Always);
                };
                match self
                    .machine
                    .model
                    .bodies()
                    .open(line.step)
                    .map_err(GuardError::Error)?
                {
                    Some(sound) => Ok(StepGuard::Case(ViewedCase {
                        terms: sound.terms,
                        on: &line.on,
                        holds: &case.holds,
                        fails: &case.fails,
                        tests_pattern: case.pattern.is_some(),
                    })),
                    None => Err(GuardError::NoBody(self.machine.declared().sym())),
                }
            }
        }
    }

    /// The viewed call sites for planning this step, none where the step has no
    /// transition body.
    #[must_use]
    pub fn planned_calls(
        &self,
    ) -> Option<impl Iterator<Item = Result<(Callee, CallRef<'m>), ReachesAll>> + use<'m>> {
        let line = self.step.line.as_ref()?;
        let viewed = self.machine.model.bodies().view(line.step)?;
        let body = viewed.built();
        let owner = self.machine.declared().sym();
        Some(
            self.step
                .calls
                .iter()
                .map(move |call| call.site().view(body, owner)),
        )
    }

    /// How many calls end in it, at any depth, before a crash stops it: none where it makes
    /// each of its calls.
    #[must_use]
    pub fn stops_after(&self) -> Option<usize> {
        match self.step.by {
            StepBy::Crash(crash) => Some(usize::try_from(crash.call).unwrap_or(usize::MAX) + 1),
            StepBy::Case(_) | StepBy::Otherwise | StepBy::Restart | StepBy::Served(_) => None,
        }
    }

    /// The places a start of the process sets in it, each to a value the design does not
    /// say: none in a step in which the process goes on.
    fn starts(&self) -> Option<&'m Reach> {
        let machine: &'m MachineModel = self.machine.of;
        self.step.starts().then_some(&machine.process.starts)
    }

    /// How its guard lets it be taken when its state and event arrive.
    #[must_use]
    pub fn taking(&self) -> StepTaking<'m> {
        match &self.step.guard {
            Ok(guard) if !guard.guarded() => StepTaking::Always,
            Ok(_) => StepTaking::Guarded,
            Err(why) => StepTaking::Failed(why),
        }
    }

    /// Whether its guard turns on its event alone: where it can hold at all, some
    /// value of the event has it hold in each state its machine may be in.
    #[must_use]
    pub fn tests_its_event_alone(&self) -> bool {
        match self.step_guard() {
            Ok(StepGuard::Always) => true,
            Ok(StepGuard::Case(case)) => {
                let model = self.machine.model;
                model.turn_on_locals(case.holds().chain(case.fails()))
            }
            Ok(StepGuard::Untaken) | Err(_) => false,
        }
    }

    /// Whether it is taken whenever its state and event come.
    #[must_use]
    pub(crate) fn always_taken(&self) -> bool {
        self.step.guard.as_ref().is_ok_and(|guard| !guard.guarded())
    }

    /// Its guard's error, else its target's, else its events'.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        self.step
            .guard
            .as_ref()
            .err()
            .or(self.step.to.as_ref().err())
            .or(self.step.on.as_ref().err())
    }

    /// Whether what it takes, where it goes or what it writes is not known for an error.
    fn rests_on_error(&self) -> bool {
        self.failure().is_some() || self.step.writes.is_unread()
    }

    /// Whether a case above it takes every input it would.
    #[must_use]
    pub fn shadowed(&self) -> bool {
        self.step.shadowed
    }

    /// Whether a case of a transition makes it.
    #[must_use]
    pub fn is_case(&self) -> bool {
        self.step.by.is_case()
    }

    /// Whether its transition is graded `must`, so the implementation offers it: a `may` or
    /// `should` transition allows it and requires nothing. A step no transition writes is `must`.
    #[must_use]
    pub fn is_must(&self) -> bool {
        let Some(line) = self.step.line.as_ref() else {
            return true;
        };
        let viewed = self.machine.model.bodies().view(line.step);
        viewed.is_none_or(|viewed| {
            (viewed.parts().grade.breaks())
                .is_some_and(|w| fair_base::Severity::from(w) == fair_base::Severity::ERROR)
        })
    }

    /// Whether its target refuses what it takes.
    #[must_use]
    pub fn refuses(&self) -> bool {
        self.step.to.as_ref().is_ok_and(Goes::refuses)
    }

    /// The states its target names, none for exit, stay or refuse.
    #[must_use]
    pub(crate) fn target_set(&self) -> Option<States<'m>> {
        let set = self.goes().ok()?.state()?;
        Some(States::of(self.machine, set))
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
        let model = self.machine.model;
        let written = self.written_in()?;
        let mut rows = Vec::new();
        // A machine with no home makes no call that crosses.
        let Some(home) = model.flows().home(self.machine.of.machine) else {
            return Ok(rows.into_iter());
        };
        for ((body, stop), times) in written {
            let sent = model.flows().written(body);
            let own = sent.filter(|(_, sent)| sent.made && self.comes_to(sent, stop));
            let made: Vec<SentRef<'m>> = own.map(|(_, sent)| SentRef::of(model, sent)).collect();
            // One row for the calls of the body the step waits for, and one for those it does not.
            for (waited, calls) in [(true, times.waited), (false, times.unwaited)] {
                if let Some(calls) = NonZeroU32::new(calls) {
                    let row =
                        |row: &SentRef<'m>| (Crossing::of(*self, *row, (home, waited)), calls);
                    rows.extend(made.iter().map(row));
                }
            }
        }
        Ok(rows.into_iter())
    }

    /// Whether it comes to `sent`, written in its transition's `do` lists, where it stands in
    /// one, or in the list a crash stops it within at `stop`. It comes to each call of its own
    /// case, and where it is a crash to none it stops before or within.
    fn comes_to(&self, sent: &Sent, stop: Option<StopsIn>) -> bool {
        if let Some(stop) = stop {
            return !self.stops_before(sent, stop);
        }
        let Some(entry) = sent.entry else {
            return true;
        };
        match self.step.by {
            StepBy::Case(case) => entry.case == case,
            StepBy::Crash(crash) => {
                let ended = u32::try_from(self.ended().len()).unwrap_or(u32::MAX);
                entry.case == crash.case && entry.call < ended
            }
            StepBy::Otherwise | StepBy::Restart | StepBy::Served(_) => false,
        }
    }

    /// Whether `sent` is written in a call of the list of `stop` that had not ended there.
    fn stops_before(&self, sent: &Sent, stop: StopsIn) -> bool {
        let model = self.machine.model;
        let list = model.footprint(Callee::from(stop.doer)).does();
        let Ok(Some(opened)) = model.bodies().open(stop.doer) else {
            return false;
        };
        let body = opened.terms();
        let mut left = list.iter().skip(stop.ended).filter_map(CallSite::call);
        left.any(|call| {
            let within = body.term(call.term).descendants();
            within.into_iter().any(|term| term.at() == sent.at)
        })
    }

    /// Its own calls that end: each, but the one a crash stops it within.
    fn ended(&self) -> &'m [CallReach] {
        let calls: &'m [CallReach] = &self.step.calls;
        let is_cut = !self.step.stops_in.is_empty();
        let ended = calls.len() - usize::from(is_cut);
        calls.get(..ended).unwrap_or_default()
    }

    /// The callees it makes straight from its bodies: its own calls, and those of the rules it
    /// serves.
    fn made(&self) -> Result<Vec<Callee>, &'m Reported> {
        let model = self.machine.model;
        let mut callees: Vec<Callee> = (self.ended().iter())
            .filter_map(|call| Some(call.site().call()?.callee))
            .collect();
        // A step that serves an op makes the calls its rules name.
        for rule in self.serves() {
            if let Some(opened) = model.bodies().open(rule.id())? {
                // A call a rule only reads is not one the step makes.
                let signed = model.signed();
                let calls = opened
                    .terms
                    .roots()
                    .flat_map(|root| root.step_effects(signed).0);
                callees.extend(calls.into_iter().map(|call| call.callee));
            }
        }
        Ok(callees)
    }

    /// The bodies its calls are written in, each with how many calls reach it, those the step
    /// waits for and those it does not: its transition's, its served rules', and those of the
    /// effects they reach with their rules, once for each call of the effect. An effect `via
    /// process.detached` is not waited for, nor is what it calls; an effect `via clock.blocking`
    /// is one call, which its limit caps, so what it calls is not waited for either. A list that
    /// a crash stops it within stands beside its body.
    fn written_in(&self) -> Result<BTreeMap<(BodyKey, Option<StopsIn>), Times>, &'m Reported> {
        let model = self.machine.model;
        let once = Times {
            waited: 1,
            unwaited: 0,
        };
        let mut bodies: BTreeMap<(BodyKey, Option<StopsIn>), Times> = BTreeMap::new();
        // Only its own calls reach effects: the other cases' effects are theirs.
        let own = (self
            .step
            .line
            .as_ref()
            .map(|line| BodyKey::Transition(line.step))
            .into_iter())
        .chain(self.serves().map(|rule| BodyKey::Rule(rule.id())));
        for body in own {
            bodies.entry((body, None)).or_default().add(once);
        }
        let mut reaching = model.reaching();
        for made in self.made()? {
            for (body, times) in &reaching.of(made).bodies {
                bodies.entry((*body, None)).or_default().add(*times);
            }
        }
        let mut waited = true;
        for stop in &self.step.stops_in {
            let (reached, waits) = reaching.stopped(*stop, waited);
            waited = waits;
            for (body, times) in &reached.bodies {
                let stop = (*body == BodyKey::from(stop.doer)).then_some(*stop);
                bodies.entry((*body, stop)).or_default().add(*times);
            }
        }
        Ok(bodies)
    }

    /// Each effect `via clock.blocking` its calls reach, at any depth, that no
    /// `process.detached` on the path cuts off, with the effect the step calls where that is
    /// another. A blocking effect is one call, so what it calls is not walked.
    ///
    /// # Errors
    /// A body of it holds errors, so its calls are not known.
    pub fn blocks(&self) -> Result<Vec<Blocking<'m>>, &'m Reported> {
        let model = self.machine.model;
        let mut reaching = model.reaching();
        let mut found: Vec<Blocking<'m>> = Vec::new();
        for made in self.made()? {
            for (effect, through, times) in CalleeRef::of(model, made).blocks(&mut reaching) {
                // Each call of the step that reaches it waits on it again.
                let same = |(known, by, _): &&mut Blocking<'m>| {
                    known.id() == effect.id() && *by == through
                };
                match found.iter_mut().find(same) {
                    Some(known) => known.2 = known.2.saturating_add(times.get()),
                    None => found.push((effect, through, times)),
                }
            }
        }
        Ok(found)
    }

    /// Each call it makes, with where it is written and what the call writes there.
    pub fn calls(&self) -> impl Iterator<Item = (CalleeRef<'m>, NodeRef, ReachAt<'m>)> + use<'m> {
        let model = self.machine.model;
        let step: &'m Step = self.step;
        (step.calls.iter()).filter_map(move |call| {
            let callee = call.site().call()?.callee;
            Some((
                CalleeRef::of(model, callee),
                step.at,
                ReachAt::borrowed(model, call.writes()),
            ))
        })
    }

    /// The places its guard, and what it answers, read.
    #[must_use]
    pub fn tests(&self) -> ReachAt<'m> {
        ReachAt::borrowed(self.machine.model, &self.step.tested)
    }

    /// The places its guard and its calls read.
    #[must_use]
    pub fn reads(&self) -> ReachAt<'m> {
        ReachAt::borrowed(self.machine.model, &self.step.reads)
    }

    /// The places its calls write.
    #[must_use]
    pub fn writes(&self) -> ReachAt<'m> {
        ReachAt::borrowed(self.machine.model, &self.step.writes)
    }

    /// What it writes: its calls', the clock, and the state where its target moves.
    #[must_use]
    pub(crate) fn written(&self) -> Reach {
        let mut all = self.step.writes.clone();
        all.join(clock(self.machine.model));
        if self.moves() {
            all.join([self.machine.of.state.clone()].into_iter().collect());
        }
        all
    }

    /// Whether it may change a place the guard of `guarded` reads, or the
    /// state of `guarded`'s machine. A step that changes neither keeps
    /// whatever that guard states of them.
    #[must_use]
    pub fn may_change_guard(&self, guarded: StepRef<'_>) -> bool {
        let mut read = guarded.step.reads.clone();
        read.join([guarded.machine.of.state.clone()].into_iter().collect());
        self.written().meets(&read)
    }

    /// What must hold for it to be taken, or why it does not read.
    ///
    /// # Errors
    /// Returns the report when its guard did not read.
    pub(crate) fn guard(&self) -> Result<&'m Guard, &'m Reported> {
        self.step.guard.as_ref()
    }

    /// What it does to `place`.
    #[must_use]
    pub(crate) fn frame(&self, place: &Place) -> Frame {
        self.step.frame(&self.machine.of.state, place)
    }

    /// The rules that state what it does where it serves an op.
    pub fn serves(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        self.on_served().filter(|rule| !rule.is_may())
    }

    /// The rules graded `may` that state an outcome of it where it serves an op.
    pub fn allows(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        self.on_served().filter(Declared::is_may)
    }

    /// The rules on the op it serves.
    fn on_served(&self) -> impl Iterator<Item = Declared<'m, kind::Rule>> + use<'m> {
        let model = self.machine.model;
        let machine = self.machine.of.machine;
        let served = self.step.by.served();
        let rules: &'m [super::machine::MachineRule] = &self.machine.of.rules;
        let on = |held: &&super::machine::MachineRule| {
            served.is_some_and(|op| {
                (held.over.across()).is_some_and(|across| across.names(Event::Op(op)))
            })
        };
        let stands = |rule: RuleId| {
            let opened = model.bodies().sound(rule);
            opened.is_some_and(|contract| {
                stood(
                    contract.parts.parts.stands(),
                    |of| of == machine,
                    || true,
                    false,
                )
            })
        };
        let found: Vec<RuleId> = (rules.iter())
            .filter(on)
            .map(|held| held.rule)
            .filter(|rule| stands(*rule))
            .collect();
        found
            .into_iter()
            .map(move |rule| Declared::of(model, rule.symbol()))
    }

    /// Whether it ends the run.
    #[must_use]
    pub fn ends_run(&self) -> bool {
        let Ok(goes) = &self.step.to else {
            return false;
        };
        self.exits()
            || goes.state().is_some_and(|set| {
                let terminal = self.machine.of.line.terminal.as_ref();
                (set.each().iter()).all(|state| terminal.is_ok_and(|ends| ends.contains(state)))
            })
    }

    /// Whether it writes the instance its machine runs over as a member of a collection.
    #[must_use]
    pub fn writes_member(&self) -> bool {
        let mine = self.machine.doer();
        let instance = |place: &Place| mine.holds(place);
        let moves = self.moves() && instance(&self.machine.of.state);
        let written = self.step.writes.touches(instance);
        self.machine.of.each.is_some() && (moves || written)
    }

    /// Whether it moves the instance out of the state it is in, or may.
    #[must_use]
    pub fn moves(&self) -> bool {
        self.step.moves()
    }

    /// Whether it changes `var` (either directly in its frame or by changing an
    /// instance holding `element`).
    #[must_use]
    pub fn changes_var(
        &self,
        var: Declared<'_, kind::Var>,
        element: Declared<'_, kind::Record>,
    ) -> bool {
        !self.step.writes.changes(&var.place()).kept()
            || self.machine.instance_holds(element) && self.changes_instance()
    }

    /// Whether it changes its instance: it moves the state, or writes a
    /// field of the instance its machine runs over.
    #[must_use]
    pub(crate) fn changes_instance(&self) -> bool {
        self.moves() || !self.frame(&self.machine.doer()).kept()
    }

    /// Each pair it is a taker of, in the order of the pairs table.
    pub(crate) fn takes(&self) -> impl Iterator<Item = Taker<'m>> + use<'m> {
        let machine = self.machine;
        let step = *self;
        let id = self.id;
        let found: Vec<Taker<'m>> = (machine.of.pairs.iter())
            .filter(|(_, takers)| takers.iter().any(|taker| taker.step() == id))
            .filter_map(|((nth, event), _)| {
                let pair = Pair::of(machine.state_at(*nth)?, *event);
                Some(Taker { step, pair })
            })
            .collect();
        found.into_iter()
    }

    /// Every state its sets leave.
    fn left(&self) -> impl Iterator<Item = State<'m>> + use<'m> {
        (self.sets_left().into_iter().flatten()).flat_map(|set| set.members())
    }

    /// Whether it leaves `state`.
    #[must_use]
    pub fn leaves(&self, state: State<'m>) -> bool {
        self.left().any(|one| one == state)
    }

    /// The first state it leaves with the first event it takes, which a finding names it by.
    #[must_use]
    pub fn first_pair(&self) -> Option<Pair<'m>> {
        let state = self.left().next()?;
        let event = self.step.events().next()?;
        Some(Pair::of(state, event))
    }

    /// Whether some rule may say what it does: one of an entry of its list of
    /// calls, or one that serves its op, beyond the op's contract.
    #[must_use]
    pub fn may_be_ruled(&self) -> bool {
        let is_served = || self.on_served().next().is_some() && !self.is_of_a_contract_alone();
        !self.step.calls.is_empty() || is_served()
    }

    /// Whether it serves an op of which the contract alone says all: that is asked of each
    /// definition of the op, or of the contract, and says nothing of this machine.
    pub(super) fn is_of_a_contract_alone(&self) -> bool {
        let served = self.step.by.served();
        served.is_some_and(|op| self.on_served().all(|rule| rule.is_of_contract(op)))
    }

    /// Each rule of its machine asked across it, in the machine's order.
    pub fn held_rules(&self) -> impl Iterator<Item = HeldRule<'m>> + use<'m> {
        let step = *self;
        (step.machine.rules())
            .filter(move |rule| step.asks(*rule))
            .map(move |rule| StepRule::new(step, rule.id()))
    }

    /// Each rule of its machine asked of two instances across it, in the
    /// machine's order.
    pub fn member_rules(&self) -> impl Iterator<Item = MemberRule<'m>> + use<'m> {
        let step = *self;
        (step.machine.rules())
            .filter(move |rule| step.asks_of_members(*rule))
            .map(move |rule| StepRule::new(step, rule.id()))
    }

    /// Whether `rule`, which its machine is held to, is asked of two instances across it:
    /// it writes its member and holds rules across, and the rule, over one state, reads
    /// the collection and none of what it writes.
    #[must_use]
    pub(crate) fn asks_of_members(&self, rule: Declared<'_, kind::Rule>) -> bool {
        let Some(each) = &self.machine.of.each else {
            return false;
        };
        if !self.writes_member() {
            return false;
        }
        let each: Reach = [each.clone()].into_iter().collect();
        let written = self.written();
        let id = rule.id();
        (self.machine.of.rules.iter()).any(|held| {
            held.rule == id
                && held.over.is_state()
                && self.leaves_held(held)
                && held.reads.meets(&each)
                && !held.reads.meets(&written)
        })
    }

    /// Whether the rule `held` says something of what it leaves: nothing of an
    /// instance that exits. A machine with one
    /// instance is over then, with its state rules, and one with many has others.
    fn leaves_held(&self, held: &super::machine::MachineRule) -> bool {
        if !self.exits() {
            return true;
        }
        let mine = self.machine.doer();
        let reads_it = held.reads_after.touches(|place| place.meets(&mine));
        if held.of != Some(self.machine.of.machine) {
            return !reads_it;
        }
        let has_others = self.machine.of.each.is_some();
        if reads_it {
            has_others && self.asked_of_any(held.rule).is_some()
        } else {
            has_others || !held.over.is_state()
        }
    }

    /// Whether `rule`, which its machine is held to, is asked across it.
    #[must_use]
    pub(crate) fn asks(&self, rule: Declared<'_, kind::Rule>) -> bool {
        let id = rule.id();
        let Some(held) = self.machine.of.rules.iter().find(|held| held.rule == id) else {
            return false;
        };
        // An op that `otherwise refuse` answers takes no step.
        if self.refuses() && self.step.by == StepBy::Otherwise {
            return false;
        }
        // The error of a step is told. A rule beside its machine that names no place, or that
        // is of each step whatever it writes, does not rest on it.
        let is_own = held.of == Some(self.machine.of.machine);
        let is_of_any = held.reads.places().is_none() || !held.over.is_state();
        if self.rests_on_error() && !is_own && is_of_any {
            return false;
        }
        let many = self.runs_many(held);
        let asked = match held.over.across() {
            // One of many instances says nothing of the step it exits by.
            Some(across) if !(self.exits() && many.is_some()) => {
                across.takes(self.step.completes())
            }
            Some(_) | None => {
                let changes = many.is_some_and(|of| self.moves_any(held, of));
                let is_written = if self.exits() {
                    held.reads.meets(&self.step.writes)
                } else {
                    held.reads.meets(&self.written())
                };
                is_written || changes && !self.asks_of_members(rule)
            }
        };
        asked && self.leaves_held(held)
    }

    /// The machine the rule `held`, which its machine is held to, stands under,
    /// where that runs many instances and the rule reads the one it is of. One
    /// that names the steps it is asked across names steps of that one.
    fn runs_many(&self, held: &super::machine::MachineRule) -> Option<MachineRef<'m>> {
        let of = self.machine.model.machine(held.of?)?.ok()?;
        let one = of.doer();
        let is_named = (held.over.across()).is_some_and(|across| !across.is_every());
        let reads_one = held.reads.touches(|read| read.meets(&one));
        (of.of.each.is_some() && reads_one && !is_named).then_some(of)
    }

    /// Whether it changes which instances the machine `of`, which runs many,
    /// has, or what one that does not take it reads of the others in `held`.
    fn moves_any(&self, held: &super::machine::MachineRule, of: MachineRef<'_>) -> bool {
        let Some(each) = &of.of.each else {
            return false;
        };
        let is_own = of.of.machine == self.machine.of.machine;
        let mine = self.machine.of.each.as_ref();
        let is_same = mine.is_some_and(|mine| mine.meets(each));
        self.step.writes.touches(|place| place.meets(each))
            || self.writes_member()
                && is_same
                && (!is_own || held.reads.touches(|read| read.meets(each)))
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is asked across the step of any one of the many instances of
    /// that machine: of another machine, or of its own where the instance that
    /// takes the step exits, or the step changes what the others read.
    #[must_use]
    pub fn asked_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let held = self
            .machine
            .of
            .rules
            .iter()
            .find(|held| held.rule == rule)?;
        let of = self.runs_many(held)?;
        let one = of.doer();
        let is_beside =
            |place: &Place| !one.holds(place) && held.reads.touches(|read| read.meets(place));
        let is_own = of.of.machine == self.machine.of.machine;
        let is_asked = !is_own
            || self.exits()
            || self.moves_any(held, of)
            || self.step.writes.touches(is_beside);
        is_asked.then_some(of)
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is given before the step of any one of the many instances of
    /// that machine: it reads one, and none of them takes the step.
    #[must_use]
    pub fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let held = self
            .machine
            .of
            .rules
            .iter()
            .find(|held| held.rule == rule)?;
        let of = self.runs_many(held)?;
        let is_own = of.of.machine == self.machine.of.machine;
        (!is_own || self.is_of_none()).then_some(of)
    }

    /// The machine the rule `rule`, which its machine is held to, stands under,
    /// where it is given before the step of every one of the many instances of
    /// that machine.
    #[must_use]
    pub fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let held = self
            .machine
            .of
            .rules
            .iter()
            .find(|held| held.rule == rule)?;
        self.runs_many(held)
    }

    /// Whether it is of none of the many instances of its machine: one on an op
    /// the machine's rules serve that writes no instance.
    #[must_use]
    pub fn is_of_none(&self) -> bool {
        self.machine.of.each.is_some() && self.serves_op() && !self.writes_member()
    }

    /// Whether it makes a send of `record`, among its crossings.
    ///
    /// # Errors
    /// A send whose value does not read.
    pub fn sends(&self, record: Declared<'_, kind::Record>) -> Result<bool, &'m Reported> {
        let item = FlowItem::Data(record.id());
        for (crossing, _) in self.crossings()? {
            if crossing.row.sends(item)? {
                return Ok(true);
            }
        }
        Ok(false)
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
        let model = self.machine.model;
        let written = self.written_in()?;
        let item = FlowItem::Data(record.id());
        for (body, stop) in written.into_keys() {
            for (_, sent) in model.flows().written(body) {
                if sent.made || !self.comes_to(sent, stop) {
                    continue;
                }
                let Some(unmade) = &sent.unmade_send else {
                    continue;
                };
                if SentRef::of(model, sent).sends(item)? {
                    return Ok(Some(unmade.clone()));
                }
            }
        }
        Ok(None)
    }

    /// Each state its sets left and gone to name that is none of its machine's states.
    pub fn misnamed(&self) -> impl Iterator<Item = Declared<'m, kind::Variant>> + use<'m> {
        let machine = self.machine;
        let named = |set: States<'m>| set.set.each().iter();
        let left = (self.sets_left().into_iter().flatten()).flat_map(named);
        let gone = self.target_set().into_iter().flat_map(named);
        left.chain(gone)
            .copied()
            .filter(move |id| machine.state_of(*id).is_none())
            .map(move |id| Declared::of(machine.model, id.symbol()))
    }

    /// Each refinement its calls' writes or the move of its state may break,
    /// nearest first: of a step of one member of a collection, what the
    /// collection is asked as a whole too.
    #[must_use]
    pub fn refinements(&self) -> Vec<Refinement<'m>> {
        let Some(places) = self.step.writes.places() else {
            return Vec::new();
        };
        let moved = self.moves().then_some(&self.machine.of.state);
        let instance = self.machine.doer();
        let exits = self.exits();
        // An instance that exits holds nothing after.
        let is_left = |written: &&Place| !(exits && instance.holds(written));
        let written: Vec<&Place> = places.iter().chain(moved).filter(is_left).collect();
        let of_one = self.writes_member() || exits;
        let among = self.machine.collection().filter(|_| of_one);
        let among = among.map(|each| (each, self.machine.instance_ty()));
        let ty = |place: &Place| self.machine.place_ty(place);
        let mut asked = asked_of_each(self.machine.model, &written, among, ty);
        let left = self.left_by_type();
        asked.retain(|(place, _, ask)| !left.contains(&asked_at(place, ask)));
        let of_step = |(place, _, ask)| Refinement {
            step: *self,
            place,
            ask,
        };
        asked.into_iter().map(of_step).collect()
    }

    /// Each refinement its one call leaves true by the type alone of a value
    /// it writes: none where it makes several, as each may write over what
    /// another reads.
    fn left_by_type(&self) -> BTreeSet<AskedAt> {
        let machine = self.machine;
        let mut calls = self.planned_calls().into_iter().flatten();
        let (Some(Ok((_, call))), None) = (calls.next(), calls.next()) else {
            return BTreeSet::new();
        };
        let doer = machine.doer();
        let site = Site::of(machine.model, (machine.declared().sym(), &doer), call);
        site.map_or_else(BTreeSet::new, |site| machine.model.left_by_type(&site))
    }

    /// Whether its target exits, so the instance holds nothing after.
    #[must_use]
    pub fn exits(&self) -> bool {
        self.step.to.as_ref().is_ok_and(Goes::exits)
    }

    /// Whether `rule`, which its machine is held to, is of what it leaves.
    pub(super) fn is_across(&self, rule: RuleId) -> bool {
        let across = self.machine.held_when(rule).and_then(HeldWhen::across);
        across.is_some_and(|across| across.takes(self.step.completes()))
    }
}

/// An effect a step reaches that blocks, with the effect the step calls where that is another
/// and how many calls of the step wait on it.
pub type Blocking<'m> = (Declared<'m, kind::Effect>, Option<NodePath>, NonZeroU32);

impl<'m> State<'m> {
    /// The steps that leave it, whether they go on or stay.
    #[must_use]
    pub fn leaving(&self) -> Vec<StepRef<'m>> {
        (self.machine().steps())
            .filter(|step| step.leaves(*self))
            .collect()
    }

    /// The steps that move out of it to a state.
    #[must_use]
    pub fn leaving_moves(&self) -> Vec<StepRef<'m>> {
        let moves = |step: &StepRef<'m>| !step.stays() && !step.entered().is_empty();
        (self.leaving().into_iter()).filter(moves).collect()
    }

    /// The steps that enter it from another state.
    #[must_use]
    pub fn entries(&self) -> Vec<StepRef<'m>> {
        let enters = |step: &StepRef<'m>| !step.stays() && step.entered().contains(self);
        (self.machine().steps()).filter(enters).collect()
    }

    /// What a wait in it is for: the events of the steps that move out of it, brought back by a
    /// send or a call. None where it leaves on no event.
    #[must_use]
    pub fn reply(&self) -> Option<Reply<'m>> {
        let moving = self.leaving_moves().into_iter();
        let events: Vec<_> = moving.flat_map(|step| step.events()).collect();
        let machine = self.machine();
        (!events.is_empty()).then_some(Reply { machine, events })
    }
}

impl Modelled {
    /// The step `step` of the machine `machine`, where it has a model.
    pub(crate) fn step_of(&self, machine: MachineId, step: StepId) -> Option<StepRef<'_>> {
        let machine = Declared::<kind::Machine>::of(self, Sym::from(machine));
        Some(machine.model()?.ok()?.step(step))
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
        self.step
    }

    /// The place whose type asks this refinement.
    #[must_use]
    pub const fn place(&self) -> &Place {
        &self.place
    }

    /// The refinement ask.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        &self.ask
    }

    /// The declaration that states it.
    #[must_use]
    pub fn stated_by(&self) -> Declared<'m, Any> {
        self.step.machine.model.stated_by(&self.ask)
    }
}

/// A refinement a call leaves true of a place it writes: the place, whose type
/// asks it, and the refinement of a part of it. A step's call through an op's
/// interface assumes those of the places the op's line names, and each
/// definition of the op is asked them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WrittenRefinement<'m> {
    place: Place,
    ty: TyId,
    ask: Ask,
    stated_by: Declared<'m, Any>,
}

impl<'m> WrittenRefinement<'m> {
    /// What `ask`, which `stated_by` states, asks of `place`, of the type `ty`.
    pub(super) fn new((place, ty): (Place, TyId), ask: Ask, stated_by: Declared<'m, Any>) -> Self {
        WrittenRefinement {
            place,
            ty,
            ask,
            stated_by,
        }
    }

    /// The place whose type asks this refinement, under the op's input.
    #[must_use]
    pub const fn place(&self) -> &Place {
        &self.place
    }

    /// The type of the place.
    #[must_use]
    pub const fn ty(&self) -> TyId {
        self.ty
    }

    /// The refinement ask.
    #[must_use]
    pub const fn ask(&self) -> &Ask {
        &self.ask
    }

    /// The declaration that states it.
    #[must_use]
    pub const fn stated_by(&self) -> Declared<'m, Any> {
        self.stated_by
    }
}

impl Modelled {
    /// Each refinement a call of the writing op `op` leaves true of a place
    /// its `writes` names, nearest first: each the place's type asks, and
    /// each the type of a place that holds it asks of a part that holds it.
    #[must_use]
    pub fn written_refinements(&self, op: OpId) -> Vec<WrittenRefinement<'_>> {
        let mut found = Vec::new();
        let Ok(sig) = self.signed().sigs().of(op) else {
            return found;
        };
        let ty_of = |place: &Place| match place.root().passed()? {
            Passed::Input(index) => field_ty(self, sig.inputs.get(index)?.value.ty, place.path()),
            // An interface states no refinement of the value that answers.
            Passed::Answering | Passed::Param(_) => None,
        };
        let mut seen: BTreeSet<AskedAt> = BTreeSet::new();
        for written in sig.writes.iter().map(Place::of_op) {
            for (place, ty, ask) in asked(self, &written, ty_of) {
                if seen.insert(asked_at(&place, &ask)) {
                    let stated_by = self.stated_by(&ask);
                    found.push(WrittenRefinement::new((place, ty), ask, stated_by));
                }
            }
        }
        found
    }
}

/// The type of the part `path` names of a value of `ty`, through the
/// record each field is read of.
pub(super) fn field_ty(layer: &Modelled, mut ty: TyId, path: &[FieldId]) -> Option<TyId> {
    for field in path {
        let record = layer.signed().types().ty(ty).laid_out_by()?;
        let laid = LaidOut::found(layer.signed().names().layouts(), record)?
            .as_ref()
            .ok()?;
        ty = *layer.signed().sigs().of(laid.member(*field)?.member).ok()?;
    }
    Some(ty)
}

/// The part of a state that a refinement is asked of: its root, the whole way
/// from there to it, and the refinement.
pub(super) type AskedAt = (Root, Vec<PartStep>, RefineId);

/// Where `ask` is asked, of the place `place` whose type asks it. The type of
/// a place that holds that one asks the same there.
pub(super) fn asked_at(place: &Place, ask: &Ask) -> AskedAt {
    let way = place.path().iter().copied().map(PartStep::Field);
    let way = way.chain(ask.path.iter().copied());
    (place.root(), way.collect(), ask.refine)
}

/// Each refinement that the writes `written` of a step may break, once each,
/// as [`asked`] gives it of each. Where the step changes one member of the
/// collection `among`, beside whose place stands the type of a member, the
/// collection is asked as a whole too.
pub(super) fn asked_of_each(
    layer: &Modelled,
    written: &[&Place],
    among: Option<(&Place, Option<TyId>)>,
    place_ty: impl Fn(&Place) -> Option<TyId>,
) -> Vec<(Place, TyId, Ask)> {
    let mut seen: BTreeSet<AskedAt> = BTreeSet::new();
    let mut found = Vec::new();
    let of_member = among.and_then(|(_, of_member)| of_member);
    let own = of_member.map_or_else(Vec::new, |ty| layer.signed().asks(ty));
    let among = among.map(|(each, _)| each);
    for one in written.iter().copied().chain(among) {
        for (place, ty, ask) in asked(layer, one, &place_ty) {
            // The member is asked what its own type says at its own place.
            if let [PartStep::Element, of_one @ ..] = &*ask.path
                && among == Some(&place)
                && !written.contains(&&place)
                && (own.iter()).any(|own| own.refine == ask.refine && *own.path == *of_one)
            {
                continue;
            }
            if seen.insert(asked_at(&place, &ask)) {
                found.push((place, ty, ask));
            }
        }
    }
    found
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
    let path = written.path();
    let mut found = Vec::new();
    for depth in (0..=path.len()).rev() {
        let place = Place::at(written.root(), &path[..depth]);
        let Some(ty) = place_ty(&place) else {
            continue;
        };
        for ask in layer.signed().asks(ty) {
            if depth < path.len() && !place.under(&ask.fields_read()).holds(written) {
                continue;
            }
            found.push((place.clone(), ty, ask));
        }
    }
    found
}

/// `record` and each record a field of it holds, at any depth.
pub(super) fn held_records(layer: &Modelled, record: RecordId) -> BTreeSet<RecordId> {
    let mut held = BTreeSet::new();
    let mut open = vec![record];
    while let Some(one) = open.pop() {
        if !held.insert(one) {
            continue;
        }
        let Some(Ok(layout)) = LaidOut::found(layer.signed().names().layouts(), one) else {
            continue;
        };
        for member in layout.members() {
            if let Ok(ty) = layer.signed().sigs().of(member.member) {
                open.extend(layer.signed().types().records_reached(*ty));
            }
        }
    }
    held
}

impl<'m> Declared<'m, kind::Machine> {
    /// Its model, or why it has none; none where no layer declares it.
    #[must_use]
    pub fn model(&self) -> Option<Result<MachineRef<'m>, &'m Reported>> {
        let model = self.model;
        let found = model.machines().get(self.id())?;
        Some(found.map(|of| MachineRef::of(model, of)))
    }

    /// Each of its events that nothing brings, whether or not its model builds.
    #[must_use]
    pub fn unbrought(&self) -> Vec<Declared<'m, kind::Variant>> {
        let model = self.model;
        let events = model.flows().events(self.id()).unwrap_or_default();
        (events.iter().copied())
            .filter(|event| !self.brings(Event::Variant(*event)))
            .map(|event| Declared::of(model, event.symbol()))
            .collect()
    }

    fn brings(&self, event: Event) -> bool {
        let model = self.model;
        (self.sources(event).into_iter()).any(|origin| {
            origin.delivers(|id| matches!(event, Event::Op(_)) || LineRef::of(model, id).crosses())
        })
    }

    /// Where `event` may come from: for a variant, its timer, the world,
    /// each send whose value may be it and each flow to the machine's
    /// component that carries it; for an op, each flow to the component
    /// that carries it.
    fn sources(&self, event: Event) -> Vec<EventSource> {
        let model = self.model;
        let flows = model.flows();
        let item = event.item();
        let mut found = Vec::new();
        if let Event::Variant(variant) = event {
            if flows.timed(variant) {
                found.push(EventSource::Timer);
            }
            if flows.observed(variant) {
                found.push(EventSource::Observed);
            }
            // A send a step only reads brings no event.
            let sends =
                (flows.sent()).filter(|(_, sent)| sent.made && sent.makes.items().contains(&item));
            found.extend(sends.map(|(id, _)| EventSource::Send(id)));
        }
        let home = flows.home(self.id()).and_then(Home::component);
        let to = (model.flow_lines().iter())
            .filter(|(_, flow)| home == Some(flow.to) && flow.states(item));
        found.extend(to.map(|(id, _)| EventSource::Flow(id)));
        found
    }

    /// The machine it refines, where it refines one.
    #[must_use]
    pub fn refines(&self) -> Option<Declared<'m, kind::Machine>> {
        let sig = self.model.signed().sigs().of(self.id()).ok()?;
        Some(Declared::of(self.model, sig.refines?.symbol()))
    }
}

impl<'m> Declared<'m, kind::Component> {
    /// Each step of its machines.
    pub(crate) fn steps(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        let model = self.model;
        let machines =
            (model.flows().component(self.id())).map_or(&[][..], |row| &row.machines[..]);
        let found: Vec<StepRef<'m>> = (machines.iter())
            .filter_map(|machine| model.machines().get(*machine)?.ok())
            .flat_map(|of| {
                let machine = MachineRef::of(model, of);
                machine.steps().collect::<Vec<_>>()
            })
            .collect();
        found.into_iter()
    }

    /// Each call its steps make, and each that a rule of an op it serves makes at the top,
    /// with where it is written and what it writes there.
    #[must_use]
    pub fn component_calls(&self) -> Vec<(CalleeRef<'m>, NodeRef, ReachAt<'m>)> {
        let model: &'m Modelled = self.model;
        let component = self.id();
        let mut out: Vec<_> = self.steps().flat_map(|step| step.calls()).collect();
        let symbols = model.signed().names().symbols();
        for (rule, viewed) in model.bodies().every::<RuleId>() {
            let parts = viewed.parts();
            let served = parts
                .parts
                .ops()
                .any(|op| model.flows().served_in(op, component));
            let home = symbols.component_of(rule);
            if !served || home != Some(component) || parts.parts.doer().is_some() {
                continue;
            }
            for term in parts.parts.when.into_iter().chain([parts.parts.then]) {
                let (calls, _) = viewed.built().term(term).step_effects(model.signed());
                for call in calls {
                    let callee = CalleeRef::of(model, call.callee);
                    out.push((callee, call.term.at(), callee.writes()));
                }
            }
        }
        out
    }
}

impl Modelled {
    /// Each rule of the own layer the steps check asks in any state.
    pub fn unheld_rules(&self) -> impl Iterator<Item = Declared<'_, kind::Rule>> {
        let bodies = self.bodies();
        (bodies.each::<RuleId>())
            .map(move |(rule, viewed)| (rule, viewed, bodies.route(viewed)))
            .filter(move |(rule, _, route)| route.in_any_state(self.is_held(*rule)))
            .filter(|(_, viewed, route)| route.over_run() || !self.is_of_a_start(*viewed))
            .map(|(rule, ..)| Declared::of(self, rule.symbol()))
    }

    /// Whether `rule` says of a place what a start or a stop of its process
    /// leaves there, which only a step of a machine shows.
    fn is_of_a_start(&self, rule: Viewed<'_, KeptRule>) -> bool {
        let parts = &rule.parts().parts;
        let named = process_events(self, rule.parts()).count();
        if named == 0 || named < parts.on.len() {
            return false;
        }
        let terms: Vec<TermId> = parts.when.into_iter().chain([parts.then]).collect();
        let ours = (rule.built().owner(), &Place::doer());
        let reads = self.model.effects.reads(self, rule, ours, &terms);
        reads.touches(|_| true)
    }

    /// Each op that several machines of one home could serve, so none does, with them.
    pub fn ambiguous_ops(
        &self,
    ) -> impl Iterator<Item = (Declared<'_, kind::Op>, Vec<Declared<'_, kind::Machine>>)> {
        let each = self.machines().0.own().ambiguous.iter();
        each.map(|(op, machines)| {
            let machines = (machines.iter())
                .map(|machine| Declared::of(self, machine.symbol()))
                .collect();
            (Declared::of(self, op.symbol()), machines)
        })
    }
}
