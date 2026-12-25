//! Attributes as written, flow lines and sends as their owner answers
//! them, each a handle borrowed from the model.

use std::collections::BTreeSet;
use std::marker::PhantomData;

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::elaborated::HasTerms as _;
use crate::flow::{FlowItem, FlowLine, FlowLineId};
use crate::form::{AttrParts, AttrSite};
use crate::model::declared::kind;
use crate::term::Opened;
use fair_names::layout::{LaidOut, Layout};
use fair_names::symbols::{
    EffectId, EnumId, FieldId, Group as _, Holder, LineAt, OfHolder as _, OpId, RecordId, Sym,
    Symbols,
};
use fair_terms::{Callee, StepMade, TermRef};
use fair_types::kind::TyId;

use super::Modelled;
use super::applied::{AttrMisuse, Effect, HasAttrs as _, WrittenAttr, WrittenId};
use super::declared::{Any, CallWait, CalleeRef, Declared, Limitable};
use super::flow::{HasFlows as _, Landing, NotTaken, Sent};
use super::handles::{MachineRef, State, StepRef};
use super::machine::{Event, Home};
use super::place::said_through;

/// What an attribute is written on: a declaration, which may have no node of its own, or a
/// line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AttrOn<'m> {
    holder: Holder,
    model: PhantomData<&'m Modelled>,
}

/// A record in effect, with its chain of attributes, nearest first.
pub type InEffect<'m> = (Declared<'m, kind::Record>, Vec<AttrRef<'m>>);

/// An attribute where it is written.
#[derive(Clone, Copy, Debug)]
pub struct AttrRef<'m> {
    model: &'m Modelled,
    id: WrittenId,
}

impl PartialEq for AttrRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for AttrRef<'_> {}

impl<'m> AttrRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, id: WrittenId) -> AttrRef<'m> {
        todo!()
    }

    fn written(&self) -> &'m WrittenAttr {
        todo!()
    }

    /// The attribute's site.
    #[must_use]
    pub fn site(&self) -> AttrSite {
        todo!()
    }

    /// Its record.
    #[must_use]
    pub fn record(&self) -> Declared<'m, kind::Record> {
        todo!()
    }

    /// The node it stands on: a declaration's own form, or a line.
    #[must_use]
    pub fn on(&self) -> NodeRef {
        todo!()
    }

    /// Whether it is written on `on`.
    #[must_use]
    pub(crate) fn stands_on(&self, on: AttrOn<'m>) -> bool {
        todo!()
    }

    /// The declaration it stands on, none for a line.
    #[must_use]
    pub fn on_declared(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// Where it is written.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// The value it gives `field`, where it gives one and its body reads.
    #[must_use]
    pub(crate) fn gives(&self, field: Declared<'_, kind::Field>) -> Option<TermRef<'m>> {
        todo!()
    }

    /// Whether it writes a value for `field`, whether or not its body reads.
    #[must_use]
    pub(crate) fn sets(&self, field: Declared<'_, kind::Field>) -> bool {
        todo!()
    }

    /// The term that gives `field` on this attribute: the value it writes
    /// where it sets `field` (none where its body does not read), else
    /// `field`'s default where it has one that reads.
    #[must_use]
    pub fn field_or_default(&self, field: Declared<'m, kind::Field>) -> Option<TermRef<'m>> {
        todo!()
    }

    /// Whether this `observed` attribute writes `by` and its body reads.
    #[must_use]
    pub fn observed_writes_by(&self) -> bool {
        todo!()
    }

    /// Where it stands, as a message says it: a declaration's path, or a line.
    #[must_use]
    pub fn on_said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The body that holds its values, where it reads.
    #[must_use]
    pub(crate) fn body(&self) -> Option<Opened<'m, AttrParts>> {
        todo!()
    }

    /// Whether a body is written for it.
    #[must_use]
    pub fn has_body(&self) -> bool {
        todo!()
    }

    /// What is wrong with it as its record's type allows it to be written
    /// where it is.
    #[must_use]
    pub fn misuse(&self) -> Option<AttrMisuse<'m>> {
        todo!()
    }

    /// Why its body does not read.
    #[must_use]
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }
}

/// A field an attribute writes, against the value held by the attribute it
/// inherits, which the written value must equal or, where it is a set, be a
/// subset of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Narrowing<'m> {
    child: AttrRef<'m>,
    parent: AttrRef<'m>,
    field: FieldId,
}

impl<'m> Narrowing<'m> {
    /// Where the value is written.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// The field.
    #[must_use]
    pub fn field(&self) -> Declared<'m, kind::Field> {
        todo!()
    }

    /// The error of the first of the two attributes whose body does not
    /// read, none where both read.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// The value written, where its body reads.
    #[must_use]
    pub fn written(&self) -> Option<TermRef<'m>> {
        todo!()
    }

    /// The value inherited, where its body reads.
    #[must_use]
    pub fn inherited(&self) -> Option<TermRef<'m>> {
        todo!()
    }
}

impl Modelled {
    /// Each non-repeatable attribute written again on one node.
    pub fn repeated_attrs(&self) -> impl Iterator<Item = AttrRef<'_>> {
        todo!()
    }

    /// Each pair of conflicting attribute types in effect on one node where at
    /// least one is written on that node: the attribute on the node, the
    /// conflicting record, and the nearest attribute of that record in effect.
    pub fn attr_conflicts(
        &self,
    ) -> impl Iterator<Item = (AttrRef<'_>, Declared<'_, kind::Record>, AttrRef<'_>)> {
        todo!()
    }

    /// Each field of an attribute type in effect on one node that no attribute
    /// in its chain sets and that has no default, paired with the nearest
    /// attribute of that record in effect on the node.
    pub fn missing_attr_fields(
        &self,
    ) -> impl Iterator<Item = (AttrRef<'_>, Declared<'_, kind::Field>)> {
        todo!()
    }

    /// Each field an attribute writes where an attribute it inherits, on
    /// another node, writes it too: for each holder and each record in
    /// effect on it, the nearest attribute where it stands on the holder,
    /// against the nearest inherited attribute that writes the field.
    pub fn narrowings(&self) -> impl Iterator<Item = Narrowing<'_>> {
        todo!()
    }
}

/// One record in effect on a node with its chain of attributes, nearest first.
fn in_effect<'m>(model: &'m Modelled, effect: &Effect) -> InEffect<'m> {
    todo!()
}

/// A flow line of the design.
#[derive(Clone, Copy, Debug)]
pub struct LineRef<'m> {
    model: &'m Modelled,
    id: FlowLineId,
}

/// Why an entry written on a flow line is not raised by its sender.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unraised {
    /// Its sender has no machine and no send in the design raises the item.
    Unsent,
    /// Its sender has no machine and carries `observed`, so it should be marked `outside`.
    NotOutside,
    /// No send of its sender raises the item.
    Unraised,
}

impl<'m> LineRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, id: FlowLineId) -> LineRef<'m> {
        todo!()
    }

    fn line(&self) -> &'m FlowLine {
        todo!()
    }

    /// The component it carries from.
    #[must_use]
    pub fn from(&self) -> Declared<'m, kind::Component> {
        todo!()
    }

    /// The component it carries to.
    #[must_use]
    pub fn to(&self) -> Declared<'m, kind::Component> {
        todo!()
    }

    /// Its line.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// The folder/module whose file declares this flow line.
    #[must_use]
    pub fn module(&self) -> Option<Declared<'m, kind::Module>> {
        todo!()
    }

    /// The holder naming this flow line.
    #[must_use]
    pub fn holder(&self) -> Holder {
        todo!()
    }

    /// Each item it names.
    pub fn items(&self) -> impl Iterator<Item = Declared<'m, kind::Item>> + use<'m> {
        todo!()
    }

    /// Each entry written on it, with its node and the items it names.
    pub(crate) fn entries(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Vec<Declared<'m, kind::Item>>)> + use<'m> {
        todo!()
    }

    /// Each entry written on this flow line whose items no send of its sender
    /// raises: the entry's node, its first item, and why.
    pub fn unraised(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Declared<'m, kind::Item>, Unraised)> + use<'m> {
        todo!()
    }

    /// Each entry written on it that names an item its receiver takes
    /// nowhere: the entry's node, the first such item, and why.
    pub fn refused(
        &self,
    ) -> impl Iterator<Item = (NodeRef, Declared<'m, kind::Item>, NotTaken)> + use<'m> {
        todo!()
    }

    /// Each op a call over it may be: the ops it names, and with `etc`
    /// each op its receiver takes.
    pub fn ops(&self) -> impl Iterator<Item = Declared<'m, kind::Op>> + use<'m> {
        todo!()
    }

    /// The flows to its sender whose items bring the calls this flow's fan-out multiplies:
    /// each flow to its sender carrying an item that starts a step of its sender reaching a
    /// call or send over this flow, or every flow to its sender when no step of its sender
    /// makes one or a step's body holds errors.
    #[must_use]
    pub fn feeds(&self) -> Vec<LineRef<'m>> {
        todo!()
    }

    /// Whether it may carry `item`.
    #[must_use]
    pub(crate) fn may_carry(&self, item: Declared<'_, kind::Item>) -> bool {
        todo!()
    }

    /// Whether what it carries comes from the outside.
    #[must_use]
    pub(crate) fn is_from_outside(&self) -> bool {
        todo!()
    }

    /// Whether `machine` is of the component it leaves.
    #[must_use]
    pub(crate) fn is_from(&self, machine: Declared<'_, kind::Machine>) -> bool {
        todo!()
    }

    /// Whether it crosses from another folder or the outside.
    #[must_use]
    pub fn crosses(&self) -> bool {
        todo!()
    }

    /// Each declaration `marked` picks that what it carries holds, with the path it is held through.
    #[must_use]
    pub fn held_marks(&self, marked: &dyn Fn(Declared<'m, Any>) -> bool) -> Vec<HeldMark<'m>> {
        todo!()
    }
}

/// Where a value sits within what an item holds: the item it starts at,
/// and each variant and field it goes through.
#[derive(Clone, Debug)]
struct HeldAt {
    from: Sym,
    through: Vec<Sym>,
}

impl HeldAt {
    const fn at(from: Sym) -> HeldAt {
        todo!()
    }

    fn member(&self, member: Sym) -> HeldAt {
        todo!()
    }

    fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}

/// The declarations `marked` picks that a value holds, the first path to each.
struct HeldWalk<'a, 'm> {
    model: &'m Modelled,
    marked: &'a dyn Fn(Declared<'m, Any>) -> bool,
    seen: BTreeSet<TyId>,
    found: Vec<(Sym, HeldAt)>,
}

impl<'a, 'm> HeldWalk<'a, 'm> {
    fn new(model: &'m Modelled, marked: &'a dyn Fn(Declared<'m, Any>) -> bool) -> Self {
        todo!()
    }

    fn mark(&mut self, on: Sym, path: &HeldAt) {
        todo!()
    }

    fn ty(&mut self, ty: TyId, path: &HeldAt) {
        todo!()
    }

    fn record(&mut self, of: RecordId, path: &HeldAt) {
        todo!()
    }

    fn enumeration(&mut self, of: EnumId, path: &HeldAt) {
        todo!()
    }

    fn into_marks(self, back: bool) -> Vec<HeldMark<'m>> {
        todo!()
    }
}

/// What the items a line names carry: an op its input there and its result back.
struct Carried<'a, 'm, 'o> {
    model: &'m Modelled,
    marked: &'a dyn Fn(Declared<'m, Any>) -> bool,
    start: HeldAt,
    out: &'o mut Vec<HeldMark<'m>>,
}

impl Carried<'_, '_, '_> {
    fn types(&mut self, types: Vec<TyId>, back: bool) {
        todo!()
    }

    fn carry(&mut self, item: FlowItem) {
        todo!()
    }
}

/// A `send` or a call of an op.
#[derive(Clone, Copy, Debug)]
pub struct SentRef<'m> {
    model: &'m Modelled,
    sent: &'m Sent,
}

impl<'m> SentRef<'m> {
    pub(crate) const fn of(model: &'m Modelled, sent: &'m Sent) -> SentRef<'m> {
        todo!()
    }

    /// Each component whose body writes it, a step of which makes it where a step makes it at
    /// all: a call a step only reads is written and not made.
    pub fn senders(&self) -> impl Iterator<Item = Declared<'m, kind::Component>> + use<'m> {
        todo!()
    }

    /// Whether it may carry `item`, which a send whose value does not read cannot say.
    ///
    /// # Errors
    /// The send's value does not read.
    pub(crate) fn sends(&self, item: FlowItem) -> Result<bool, &'m Reported> {
        todo!()
    }

    /// Whether it calls `op`.
    #[must_use]
    pub fn calls(&self, op: Declared<'_, kind::Op>) -> bool {
        todo!()
    }

    /// The call's term.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// Each item a send's value may be, none for a call.
    pub fn items(&self) -> impl Iterator<Item = Declared<'m, kind::Item>> + use<'m> {
        todo!()
    }

    /// The op a call calls, none for a send.
    #[must_use]
    pub fn called(&self) -> Option<Declared<'m, kind::Op>> {
        todo!()
    }

    /// Whether a flow from `from` carries an item of the send out of its component.
    #[must_use]
    pub fn leaves(&self, from: Declared<'_, kind::Component>) -> bool {
        todo!()
    }
}

/// A send or an op call as one step makes it: the row of the flow table, with where it
/// arrives from the step's home and whether the step waits for it.
#[derive(Clone, Copy, Debug)]
pub struct Crossing<'m> {
    pub(crate) row: SentRef<'m>,
    step: StepRef<'m>,
    by: Home,
    waited: bool,
}

impl<'m> Crossing<'m> {
    pub(crate) const fn of(
        step: StepRef<'m>,
        row: SentRef<'m>,
        (by, waited): (Home, bool),
    ) -> Crossing<'m> {
        todo!()
    }

    /// Whether it is a send, and not the call of an op.
    #[must_use]
    pub fn is_send(&self) -> bool {
        todo!()
    }

    /// Whether it arrives at the home of `machine`.
    #[must_use]
    pub fn reaches(&self, machine: MachineRef<'m>) -> bool {
        todo!()
    }

    /// Whether it brings `item` to `machine`.
    pub(crate) fn brings(&self, item: FlowItem, machine: MachineRef<'m>) -> bool {
        todo!()
    }

    /// The underlying sent/call row this crossing makes.
    #[must_use]
    pub const fn sent(&self) -> SentRef<'m> {
        todo!()
    }

    /// Each place it arrives at from the step's home: for a call, each component a flow from the
    /// sender carries the op to; for a send, each home whose machine takes an event it may
    /// carry, over the flow that carries it or within its folder.
    pub fn arrivals(&self) -> impl Iterator<Item = Arrival<'m>> + use<'m> {
        todo!()
    }

    /// How the step waits for it: for the answer of the op it calls, unless the op or an
    /// effect on the path from the step is `via process.detached`, or the call is written in an
    /// effect `via clock.blocking`, whose limit caps it (see `StepRef::blocks`); never for a send.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        todo!()
    }

    /// Whether the call is answered by an event that each state the step enters leaves on, so
    /// those states wait for it and the step does not.
    ///
    /// # Errors
    /// A send the answer reads does not read.
    pub fn deferred(&self) -> Result<bool, &'m Reported> {
        todo!()
    }
}

/// What a wait in a state is for: an event of the steps that move out of it, which a send or
/// a call may bring back to its machine.
#[derive(Clone, Debug)]
pub struct Reply<'m> {
    pub(crate) machine: MachineRef<'m>,
    pub(crate) events: Vec<Declared<'m, kind::Event>>,
}

impl<'m> Reply<'m> {
    /// Whether the crossing is that reply: it sends one of the events to the machine.
    ///
    /// # Errors
    /// The send's value does not read.
    pub fn is(&self, crossing: &Crossing<'m>) -> Result<bool, &'m Reported> {
        todo!()
    }

    /// Whether `arrival`'s receiver brings one of the events back to the machine: by a flow from
    /// it, or by a send its steps make that arrives at the machine.
    ///
    /// # Errors
    /// A send the answer reads does not read.
    pub(crate) fn brought_by(&self, arrival: Arrival<'m>) -> Result<bool, &'m Reported> {
        todo!()
    }
}

/// Where a send or an op call arrives: one receiver, with the flow line it
/// crosses and the item it brings.
#[derive(Clone, Copy, Debug)]
pub struct Arrival<'m> {
    model: &'m Modelled,
    landing: &'m Landing,
}

/// One arrival is another where it crosses the same line to the same receiver with the same item.
impl PartialEq for Arrival<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for Arrival<'_> {}

impl<'m> Arrival<'m> {
    /// The least `most` of the `clock.limit`s in effect on the call it brings, the op's and its
    /// flow line's, each as `value` computes it. None for a send, and where no limit is in effect.
    ///
    /// # Errors
    /// The first limit `value` fails on.
    pub fn limit<E>(
        &self,
        value: impl FnMut(TermRef<'m>) -> Result<Rational, E>,
    ) -> Result<Option<Rational>, E> {
        todo!()
    }

    /// Each step of the receiver's machines that takes what it brings: a transition on the op or the event, or the step that serves the op by its rules. None where no machine of the receiver takes it.
    pub fn takers(&self) -> impl Iterator<Item = StepRef<'m>> + use<'m> {
        todo!()
    }

    /// The receiver, as a finding names it: its component, or the folder whose machines take it.
    #[must_use]
    pub fn receiver(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// Whether it arrives at the home of `machine`: a send there is a reply that machine can take.
    #[must_use]
    pub(crate) fn reaches(&self, machine: MachineRef<'_>) -> bool {
        todo!()
    }
}

/// A declaration a mark picks that a value carried holds.
#[derive(Clone, Debug)]
pub struct HeldMark<'m> {
    member: Declared<'m, Any>,
    said: CitedText<Cited>,
    back: bool,
}

impl<'m> HeldMark<'m> {
    /// The marked declaration.
    #[must_use]
    pub const fn member(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// The path it is held through.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// Whether it is carried back to the sender, not there.
    #[must_use]
    pub const fn back(&self) -> bool {
        todo!()
    }
}

impl<'m> Declared<'m, Any> {
    /// Each declaration `marked` picks that a value of it holds, with the path it is held through.
    #[must_use]
    pub fn held_marks(&self, marked: &dyn Fn(Declared<'m, Any>) -> bool) -> Vec<HeldMark<'m>> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Record> {
    /// Whether its `via attr` says it may not share a node with `other`.
    #[must_use]
    pub(crate) fn conflicts_with(&self, other: Declared<'_, kind::Record>) -> bool {
        todo!()
    }

    /// Where its `via attr` is written, with whether what it says computes.
    #[must_use]
    pub fn via(&self) -> Option<(NodeRef, Result<(), super::value::ModelNoValue<'m>>)> {
        todo!()
    }

    /// Its fields, a spread's included, in order.
    pub fn fields(&self) -> impl Iterator<Item = Declared<'m, kind::Field>> + use<'m> {
        todo!()
    }

    /// The records it spreads.
    pub fn spreads(&self) -> impl Iterator<Item = Declared<'m, kind::Record>> + use<'m> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Event> {
    /// The wait its timer's attribute gives, where a timer raises it; none for an op.
    #[must_use]
    pub fn timer_after(&self) -> Option<TermRef<'m>> {
        todo!()
    }
}

impl<'m, K: Limitable> Declared<'m, K> {
    /// How a call of it waits: not at all when `via process.detached` cuts it off.
    #[must_use]
    pub fn waits(&self) -> CallWait {
        todo!()
    }

    /// The terms of the `most` of each `clock.limit` in effect on a call of it, over `line`
    /// where one carries the call: the nearest the declaration's chain gives and the nearest
    /// the line's gives. None where the call is not waited for.
    fn limits(&self, line: Option<LineRef<'m>>) -> Vec<TermRef<'m>> {
        todo!()
    }

    /// Whether a `clock.limit` is in effect on a call of it over `line`, whatever its value.
    #[must_use]
    pub fn limited(&self, line: Option<LineRef<'m>>) -> bool {
        todo!()
    }

    /// The least `most` of the `clock.limit`s in effect on a call of it, over
    /// `line` where one carries the call, each as `value` computes it. None
    /// where no limit is in effect.
    ///
    /// # Errors
    /// The first limit `value` fails on.
    pub fn limit<E>(
        &self,
        line: Option<LineRef<'m>>,
        mut value: impl FnMut(TermRef<'m>) -> Result<Rational, E>,
    ) -> Result<Option<Rational>, E> {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Component> {
    /// Whether a flow line to it states `record` and carries std's `latest`.
    #[must_use]
    pub fn takes_latest(&self, record: Declared<'_, kind::Record>) -> bool {
        todo!()
    }

    /// Each flow line to it.
    pub fn flows_in(&self) -> impl Iterator<Item = LineRef<'m>> + use<'m> {
        todo!()
    }

    /// Whether it is the outside.
    #[must_use]
    pub(crate) fn is_outside(&self) -> bool {
        todo!()
    }

    /// The machines whose steps are its.
    pub fn machines(&self) -> impl Iterator<Item = Declared<'m, kind::Machine>> + use<'m> {
        todo!()
    }

    /// Whether a machine of it serves `op`.
    #[must_use]
    pub fn serves(&self, op: Declared<'_, kind::Op>) -> bool {
        todo!()
    }

    /// Whether it routes `item`: it takes `item` itself, or a flow line leaving
    /// it may carry `item`.
    #[must_use]
    pub fn routes(&self, item: Declared<'_, kind::Item>) -> bool {
        todo!()
    }
}

impl<'m> Declared<'m, kind::Machine> {
    /// The component it is a machine of, where it is one.
    #[must_use]
    pub fn home(&self) -> Option<Declared<'m, kind::Component>> {
        todo!()
    }
}

impl Declared<'_, kind::Item> {
    /// Whether a send raises it: data, or an event its own component's
    /// timer does not raise. An op is called, not sent.
    #[must_use]
    pub(crate) fn raised_by_send(&self) -> bool {
        todo!()
    }

    /// Whether it carries `observed`.
    #[must_use]
    pub fn observed(&self) -> bool {
        todo!()
    }

    /// Whether it is an event of a folder.
    #[must_use]
    pub fn folder_event(&self) -> bool {
        todo!()
    }
}

impl Modelled {
    /// Each attribute written in the design.
    pub fn written(&self) -> impl Iterator<Item = AttrRef<'_>> {
        todo!()
    }

    /// The place of each attribute line whose body holds an error, such as a record name that does not resolve, with the error, which the line already reports.
    pub fn failed_attributes(&self) -> impl Iterator<Item = (NodeRef, &Reported)> + '_ {
        todo!()
    }

    /// Each holder with the records in effect on it, each with its chain, nearest first.
    pub(crate) fn effects(&self) -> impl Iterator<Item = (AttrOn<'_>, Vec<InEffect<'_>>)> {
        todo!()
    }

    /// Each record in effect on `node`, with its chain, nearest first.
    pub fn effects_at(&self, node: NodeRef) -> impl Iterator<Item = InEffect<'_>> {
        todo!()
    }

    /// The nearest attribute of `record` in effect on `node`.
    pub fn nearest(
        &self,
        node: NodeRef,
        record: Declared<'_, kind::Record>,
    ) -> Option<AttrRef<'_>> {
        todo!()
    }

    /// The term of the `most` of the nearest `clock.limit` in effect on `node`, where one is.
    pub fn limit_at(&self, node: NodeRef) -> Option<TermRef<'_>> {
        todo!()
    }

    /// The node of each line that declares no symbol.
    pub fn line_nodes(&self) -> impl Iterator<Item = NodeRef> {
        todo!()
    }

    /// Each flow line of the design.
    pub fn lines(&self) -> impl Iterator<Item = LineRef<'_>> {
        todo!()
    }

    /// Each send and op call written in the design, those a step only reads as well.
    pub fn sends(&self) -> impl Iterator<Item = SentRef<'_>> {
        todo!()
    }

    /// Each attribute type.
    pub fn attr_types(&self) -> impl Iterator<Item = Declared<'_, kind::Record>> {
        todo!()
    }
}
