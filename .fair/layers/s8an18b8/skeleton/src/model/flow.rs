//! The data flow of a layer: each flow with what it carries from one
//! component to another, each component with its machines, each op with
//! who serves it, and each `send` and op call with the components whose
//! steps make it. It is built once from the elaborated bodies, the flow
//! lines and the machine models. The questions other checks ask of it
//! are methods of [`HasFlows`].

use std::collections::{BTreeMap, BTreeSet};

use crate::HasTypes;
use crate::elaborated::{Elaborated, HasTerms};
use crate::flow::{FlowItem, FlowLineId};
use crate::form::stands::RuleStands;
use crate::form::{BodyKey, RuleParts};
use crate::model::StageGround;
use fair_base::{Cited, CitedText, Is, Name};
use fair_core_ids::{LayerEntries, Layered};
use fair_lang_base::{Arena, Diagnosed, Id, Reported};
use fair_lang_derive::Layers;
use fair_names::symbols::{
    AnswerId, ComponentId, Doer, EffectId, Group, Holder, MachineId, OpId, RecordId, Sym, Symbols,
    VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Provided, StepMade, TermRef};
use fair_types::OpSig;
use fair_types::ways::MayBe;

use super::HasMachines;
use super::applied::Applied;
use super::effects::Effects;
use super::machine::{Event, Home, MachineModels, StepId, Within};
use super::reach::{Reached, Reaching};
use crate::flow::{Extent, FlowLine};
use crate::form::StepOn;

/// A component as the flows read it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Component {
    /// Whether it is the outside.
    pub side: Side,
    /// The folder it is declared in.
    pub(crate) folder: Sym,
    /// The machines whose steps are its.
    pub machines: Vec<MachineId>,
}

/// The id of a send or an op call among its layer's.
pub(super) type SentId = Id<Sent>;

/// A `send` call written under a quantifier over a collection: read and not
/// made per member.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct UnmadeSend {
    arg: Option<Name>,
    collection: Option<(Name, bool)>,
}

impl UnmadeSend {
    /// Records an unmade quantified `send` with its argument and enclosing
    /// collection, read from their written names.
    #[must_use]
    pub fn of(
        arg: Option<TermRef<'_>>,
        collection: Option<TermRef<'_>>,
        symbols: &Symbols,
    ) -> UnmadeSend {
        todo!()
    }

    /// Why a rule resting on this write is undecided, naming the call and
    /// pointing to `send(<collection>)`.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }
}

/// One entry of the `do` lists of a transition's cases.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct DoEntry {
    /// The case, by its place among the transition's cases.
    pub(crate) case: u32,
    /// The entry, by its place in the case's list.
    pub(crate) call: u32,
}

/// A `send` or a call of an op, with every home whose steps make it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Sent {
    /// The call's term.
    pub at: NodeRef,
    /// What it makes.
    pub makes: Makes,
    /// The body it is written in: a transition's, a rule's or an effect's.
    pub(crate) made_in: BodyKey,
    /// Whether a step makes it: a call a rule only reads is written, not made.
    pub(crate) made: bool,
    /// Set when a `send` is unmade because it sits under a quantifier over a
    /// collection rather than a written set or finite type.
    pub(crate) unmade_send: Option<UnmadeSend>,
    /// The error of a send's value that does not read.
    pub(crate) unread: Option<Reported>,
    /// The entry of its transition's `do` lists it is written in; none where every case
    /// reads it, and in a rule's or an effect's body.
    pub(crate) entry: Option<DoEntry>,
    /// Where it arrives, from each home whose body writes it.
    pub(crate) landings: Vec<Landing>,
    /// Each home whose body writes it, and whose steps make it where `made` holds: the
    /// machine's or the rule's, or each that reaches the effect that writes it. None for a call
    /// no step reaches.
    pub(crate) from: BTreeSet<Home>,
}

/// Where a send or an op call arrives from one home that makes it: the flow line it crosses,
/// the receiver, the item it brings and the steps of the receiver's machines that take it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Landing {
    /// The home whose step makes it.
    pub(crate) from: Home,
    /// The flow line it crosses, none for a send within its folder.
    pub(crate) line: Option<FlowLineId>,
    /// The receiver.
    pub(crate) to: Home,
    /// What it brings.
    pub(crate) item: FlowItem,
    /// The steps of the machines of the receiver that take it.
    pub(crate) takers: Box<[(MachineId, StepId)]>,
}

/// Whether the system's component `to`, with its `machines`, takes an item.
pub(super) struct TakenIn<'f> {
    pub(super) flows: &'f DataFlow,
    pub(super) to: ComponentId,
    pub(super) machines: &'f [MachineId],
}

impl TakenIn<'_> {
    /// Whether the component takes `item`.
    pub(super) fn takes(&self, item: FlowItem) -> Takes {
        todo!()
    }
}

/// A layer that has the data flow between its components, and the
/// questions other checks ask of it.
pub(crate) trait HasFlows: HasMachines {
    /// The data flow.
    fn flows(&self) -> &DataFlow;
}

/// The data flow of std and of a design: a design's layer over std's.
/// Only the stage that models a layer makes it.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct DataFlow(Layered<FlowTable>);

/// The data flow of one layer's own components, machines and steps.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct FlowTable {
    sent: Arena<Sent>,
    components: BTreeMap<ComponentId, Component>,
    homes: BTreeMap<MachineId, Home>,
    events: BTreeMap<MachineId, Result<Box<[VariantId]>, Reported>>,
    servers: BTreeMap<OpId, BTreeSet<Server>>,
    timed: BTreeSet<VariantId>,
    observed: BTreeSet<VariantId>,
    /// The sends and op calls written in each body.
    written: BTreeMap<BodyKey, Vec<SentId>>,
    /// The steps of the own layer's machines that take each item.
    taken: BTreeMap<FlowItem, Vec<(MachineId, StepId)>>,
    /// The sends of each item, by the home whose steps make them.
    senders: BTreeMap<FlowItem, BTreeMap<Home, Vec<SentId>>>,
    /// The sends and calls each writing definition makes that no rule of its op names.
    unnamed: BTreeMap<AnswerId, Vec<NodeRef>>,
}

impl LayerEntries for FlowTable {
    fn after(below: &FlowTable) -> FlowTable {
        todo!()
    }
}

impl DataFlow {
    /// Each send and op call written in the own layer, with its id, whether a step makes it
    /// or only reads it.
    pub(crate) fn sent(&self) -> impl Iterator<Item = (SentId, &Sent)> {
        todo!()
    }

    /// The sends and op calls written in the body `body` of the own layer.
    pub(crate) fn written(&self, body: BodyKey) -> impl Iterator<Item = (SentId, &Sent)> {
        todo!()
    }

    /// The node of each send and call of an op a flow carries that the writing definition
    /// `answer` of the own layer makes, at any depth, and that no rule of its op names.
    pub(crate) fn unnamed(&self, answer: AnswerId) -> impl Iterator<Item = NodeRef> + '_ {
        todo!()
    }

    /// The sends of `item` that a step of `home` makes.
    pub(crate) fn sent_by(
        &self,
        item: FlowItem,
        home: Home,
    ) -> impl Iterator<Item = (SentId, &Sent)> {
        todo!()
    }

    /// The steps of the machines of any layer that take `item`.
    pub(crate) fn takers(&self, item: FlowItem) -> impl Iterator<Item = (MachineId, StepId)> + '_ {
        todo!()
    }

    /// The component `id`, of any layer.
    #[must_use]
    pub(crate) fn component(&self, id: ComponentId) -> Option<&Component> {
        todo!()
    }

    /// Whether `event` is taken by a machine of the own layer that is of a folder.
    #[must_use]
    pub(crate) fn folder_event(&self, event: VariantId) -> bool {
        todo!()
    }

    /// The home of the machine `machine`, of any layer.
    #[must_use]
    pub(crate) fn home(&self, machine: MachineId) -> Option<Home> {
        todo!()
    }

    /// The variants of the events a machine takes, as the machine models
    /// read them, or the error that they have no sort.
    ///
    /// # Errors
    /// The machine's events have no sort.
    pub(crate) fn events(&self, machine: MachineId) -> Result<&[VariantId], &Reported> {
        todo!()
    }

    /// Who serves `op`.
    fn servers(&self, op: OpId) -> impl Iterator<Item = Server> + '_ {
        todo!()
    }

    /// Whether any machine or rule serves `op`.
    #[must_use]
    pub(crate) fn has_server(&self, op: OpId) -> bool {
        todo!()
    }

    /// Whether its own component's timer raises `event`.
    #[must_use]
    pub(crate) fn timed(&self, event: VariantId) -> bool {
        todo!()
    }

    /// Whether `event` is the world's to raise: it carries `observed`.
    #[must_use]
    pub(crate) fn observed(&self, event: VariantId) -> bool {
        todo!()
    }

    /// Whether a machine or a rule of `component` serves `op`.
    #[must_use]
    pub(crate) fn served_in(&self, op: OpId, component: ComponentId) -> bool {
        todo!()
    }

    /// The flow of the layer `typed`, whose nodes carry `applied` and
    /// whose machines `machines` models, over the flow of what `base`
    /// stands on.
    pub(crate) fn of(
        typed: &Elaborated,
        applied: &Applied,
        effects: &Effects,
        machines: &MachineModels,
        base: &StageGround,
    ) -> DataFlow {
        todo!()
    }

    /// Where each send and op call of the own layer arrives, from each home that makes it.
    fn landings(&self, typed: &Elaborated) -> Vec<(SentId, Vec<Landing>)> {
        todo!()
    }

    /// Where `sent` arrives from `from`: over each flow line out of its component that carries
    /// the op or an item of it, and between the machines of one folder.
    fn lands(&self, typed: &Elaborated, sent: &Sent, from: Home, out: &mut Vec<Landing>) {
        todo!()
    }

    /// Whether a call over `line` may be of `op`: it names it, or carries more and its receiver
    /// serves it.
    pub(crate) fn line_carries(&self, line: &FlowLine, op: FlowItem) -> bool {
        todo!()
    }

    /// Whether the component `to` takes `item`, which a flow carries to it: the outside takes
    /// all, a machine of it takes an event its events hold, its steps serve an op, and data is
    /// taken as it is.
    pub(crate) fn takes(&self, to: ComponentId, item: FlowItem) -> Takes {
        todo!()
    }

    /// The steps of the machines of `to` that take `item`.
    fn takers_at(&self, to: Home, item: FlowItem) -> Box<[(MachineId, StepId)]> {
        todo!()
    }
}

impl FlowTable {
    /// Reads who serves each op, and each send and op call with the homes
    /// whose steps make it.
    fn steps(&mut self, typed: &Elaborated, applied: &Applied, effects: &Effects) {
        todo!()
    }

    /// Gives each send and call of an op a flow carries that a writing definition makes, at
    /// any depth, and that no rule of its op names, so a call through the op's interface,
    /// which makes what the rules name, would hide it from its caller's component.
    fn unnamed(
        &mut self,
        typed: &Elaborated,
        reaching: &mut Reaching<'_>,
        crossings: &BTreeMap<BodyKey, Vec<(NodeRef, Makes)>>,
    ) {
        todo!()
    }

    /// Reads the steps of the own layer's machines that take each item.
    fn taken(&mut self, machines: &MachineModels) {
        todo!()
    }

    /// Gives each send and op call the places it arrives at.
    fn land(&mut self, landed: Vec<(SentId, Vec<Landing>)>) {
        todo!()
    }

    /// Reads who serves each op the rule `rule`, whose body's declaration
    /// is `owner`, is on, and gives whose steps make its calls.
    fn rule(&mut self, typed: &Elaborated, rule: &RuleParts, owner: Sym) -> Makers {
        todo!()
    }

    fn serve(&mut self, op: OpId, server: Server) {
        todo!()
    }
}

/// Whose steps serve the ops a rule of no machine is on.
pub(crate) enum Served {
    /// Its component's.
    Component(Home),
    /// Each home's a flow carries one of them to, else its folder's.
    Carried(BTreeSet<Home>),
}

impl Served {
    /// Each home whose steps serve the ops.
    pub(crate) fn homes(self) -> BTreeSet<Home> {
        todo!()
    }
}

/// Whose steps serve the ops the rule `rule` of no machine is on, whose
/// body's declaration is `owner`.
pub(crate) fn served_by<L: HasTerms + ?Sized>(layer: &L, rule: &RuleParts, owner: Sym) -> Served {
    todo!()
}

/// The components a flow of `typed` carries one of `ops` to, or
/// `otherwise` where it carries none.
fn carried_to<L: HasTerms + ?Sized>(typed: &L, ops: &[OpId], otherwise: Home) -> BTreeSet<Home> {
    todo!()
}

impl FlowTable {
    /// Whose steps the calls of the body `key` names are made in, with who
    /// serves the ops its transition or rule takes; none where its view is
    /// gone. `owner` is the body's declaration.
    fn makers(&mut self, typed: &Elaborated, owner: Sym, key: BodyKey) -> Option<Makers> {
        todo!()
    }
}

/// Whether each op the rule `rule` is on, of which it has one at least, is made by a step on
/// a value, so no flow carries it.
fn on_values(typed: &Elaborated, rule: &RuleParts) -> bool {
    todo!()
}

/// Whose steps a body's calls are made in.
enum Makers {
    /// These homes'.
    Homes(BTreeSet<Home>),
    /// Each home's whose steps reach the body through their calls.
    Reached,
    /// No step's: a function's body or a value.
    None,
}

/// A body, whose steps make its calls, and each call written in it with whether it is made.
type BodyCalls<'a> = (BodyKey, Makers, Vec<Written<'a>>);

/// A call written in a body: whether a step makes it, and the entry of its transition's `do`
/// lists it is written in, none for any other call.
#[derive(Clone, Copy)]
struct Written<'a> {
    call: CallRef<'a>,
    made: bool,
    quantified: Option<TermRef<'a>>,
    entry: Option<DoEntry>,
}

impl<'a> Written<'a> {
    const fn of(
        call: CallRef<'a>,
        made: bool,
        quantified: Option<TermRef<'a>>,
        entry: Option<DoEntry>,
    ) -> Written<'a> {
        todo!()
    }
}

/// The homes that reach each body: through the calls of a machine's, a component's or a
/// folder's steps, the effects and definitions those call, and the rules of the ops they call
/// on a value.
fn reach(made: &[BodyCalls<'_>], reaching: &mut Reaching<'_>) -> BTreeMap<BodyKey, BTreeSet<Home>> {
    todo!()
}

/// What a call a step makes carries across a flow: a call of an op the
/// component serves, or what a `send` sends, with the error of a send's
/// value that does not read. Any other call crosses none.
fn crossing(
    typed: &Elaborated,
    send: EffectId,
    call: CallRef<'_>,
) -> Option<(Makes, Option<Reported>)> {
    todo!()
}

/// The home of `machine`: the component it is `of` or stands in, else
/// its folder's implicit component.
pub(crate) fn home<L: HasTerms + ?Sized>(typed: &L, machine: MachineId) -> Home {
    todo!()
}

/// What the value `value` of a `send` may be: the variant or record it
/// builds, or each its type holds. A send of a list or a set sends each
/// of its members.
pub(crate) fn sent(typed: &Elaborated, value: TermRef<'_>) -> Vec<FlowItem> {
    todo!()
}

/// What a step makes that leaves its component: a `send` of what its
/// value may be, or a call of an op.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Makes {
    /// `send(v)`: what the value may be. Every variant of an enum whose
    /// value is known only by its type.
    Send(Box<[FlowItem]>),
    /// A call of an op.
    Call(OpId),
}

impl Makes {
    /// The items sent, empty for a call.
    #[must_use]
    pub(crate) fn items(&self) -> &[FlowItem] {
        todo!()
    }

    /// The op called, none for a send.
    #[must_use]
    pub(crate) const fn call(&self) -> Option<OpId> {
        todo!()
    }

    /// Whether `named` makes it: calls its op, or sends each item it may send.
    fn among(&self, named: &[(NodeRef, Makes)]) -> bool {
        todo!()
    }
}

/// Who serves an op: a home's steps, or a rule of no component wherever
/// a flow carries the op.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
enum Server {
    /// The steps of this home: a transition that takes the op, or a rule
    /// of the machine or the component with the op as its occasion.
    Home(Home),
    /// A rule of no component with the op as its occasion: it serves the
    /// op wherever a flow carries it.
    Carried,
}

impl Server {
    /// The home that serves it, none where a flow carries it.
    #[must_use]
    const fn home(self) -> Option<Home> {
        todo!()
    }

    /// Whether it serves the op at `at`: its own home, or anywhere a flow
    /// carries the op.
    fn serves_at(self, at: Home) -> bool {
        todo!()
    }
}

/// Whether a component is a part of the system or the outside.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Side {
    /// A part of the system.
    System,
    /// It carries `observed.outside`: it raises what its flows carry and
    /// serves what they carry to it.
    Outside,
}

impl Side {
    /// Whether it is the outside, decided for each.
    #[must_use]
    pub(crate) const fn is_outside(self) -> bool {
        todo!()
    }
}

/// Where an event a machine takes may come from: its timer, the world, a
/// send, or a flow to its component.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EventSource {
    /// Its own component's timer.
    Timer,
    /// The world: it carries `observed`.
    Observed,
    /// A send whose value may be it.
    Send(SentId),
    /// A flow that carries it to the machine's component.
    Flow(FlowLineId),
}

impl EventSource {
    /// The flow line, none for another source.
    #[must_use]
    pub(crate) const fn flow(self) -> Option<FlowLineId> {
        todo!()
    }

    /// Whether it delivers the event: a timer, the world and a send each
    /// raise it, and a flow where `through` says so.
    pub(crate) fn delivers(self, through: impl FnOnce(FlowLineId) -> bool) -> bool {
        todo!()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
#[is(on = Takes)]
enum TakesOf {
    /// It takes it.
    #[is(built = "pub(crate)")]
    Yes,
    /// It takes it nowhere.
    #[is(built = "pub(crate)")]
    No,
    /// No machine of it that reads takes it, and a machine of it has
    /// events of no sort, whose error its line holds.
    #[is(built = "pub(crate)")]
    Unread,
}

/// Why a component refuses an item a flow carries to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotTaken {
    /// An op no step of it serves.
    Unserved,
    /// An event no machine of it takes, or data.
    Untaken,
}

impl FlowItem {
    /// Why a component that takes it nowhere refuses it.
    pub(crate) const fn refusal(self) -> NotTaken {
        todo!()
    }
}

/// Whether a component takes an item a flow carries to it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Takes(TakesOf);

impl Takes {
    /// Whether it takes it, unread counting as not.
    #[must_use]
    pub(crate) const fn taken(self) -> bool {
        todo!()
    }

    /// Whether it takes it nowhere, unread counting as not refused.
    pub(crate) const fn refused(self) -> bool {
        todo!()
    }
}
