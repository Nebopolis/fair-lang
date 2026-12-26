//! The signature of every function, effect and op: the places it reads,
//! the places it writes, the rules under it and the calls of its `do`
//! list. They are computed once for a layer, as the least fixpoint over
//! the call graph: a call reads and writes what its callee does, with
//! the caller's arguments put in for the callee's parameters. What the
//! design does not describe reads every place.

use std::collections::BTreeMap;

use crate::elaborated::HasTerms;
use crate::form::{BodyKey, Does, EffectParts};
use crate::std_items::{GivenFn, Vocab};
use crate::term::{Viewed, Viewing};
use fair_base::NodePath;
use fair_lang_base::{Diagnosed, Diags};
use fair_names::layout::LaidOut;
use fair_names::symbols::{
    Callable, Doer, FnId, Group, Holder, MachineId, ParamId, RuleId, Sym, ValueId, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Passed, Provided, ReadsAll, StepMade, TermId, TermRef, Terms};
use fair_types::OpPlace;

use super::applied::Applied;
use super::place::{Place, Reach, ReachesAll, Root};
use crate::model::{Modelled, StageGround};
use fair_core_ids::{Layered, NoIds, Owns};
use fair_lang_derive::Layers;

/// One call of a `do` list, with what it reads and writes: its callee's
/// signature with the call's arguments put in for the parameters, and
/// what its arguments read. Only [`Effects`] makes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct CallReach {
    site: CallSite,
    reads: Reach,
    writes: Reach,
}

impl CallReach {
    /// The call.
    #[must_use]
    pub(crate) const fn site(&self) -> CallSite {
        todo!()
    }

    /// The places it reads.
    #[must_use]
    pub(crate) const fn reads(&self) -> &Reach {
        todo!()
    }

    /// The places it writes.
    #[must_use]
    pub(crate) const fn writes(&self) -> &Reach {
        todo!()
    }
}

/// What a function, an effect or an op reads and writes, through every
/// call it makes. Only [`Effects`] makes one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Footprint {
    reads: Reach,
    writes: Reach,
    declared_writes: Reach,
    rules: Vec<RuleId>,
    does: Vec<CallSite>,
    step: Option<StepOf>,
}

/// An effect marked `step_of`: a call of it is a step of the machine on
/// the event, over the instance its first parameter names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StepOf {
    /// The machine.
    pub machine: MachineId,
    /// The event.
    pub on: VariantId,
}

/// The step an effect `callee` marked `step_of` is, where it is one.
fn step_of<L: HasTerms>(layer: &L, applied: &Applied, callee: Callee) -> Option<StepOf> {
    todo!()
}

impl Footprint {
    /// The machine step a call of it is, where it is marked `step_of`.
    #[must_use]
    pub const fn step(&self) -> Option<StepOf> {
        todo!()
    }

    /// The places it writes: those its line names, and those each call
    /// of its `do` list writes. A function writes nothing.
    #[must_use]
    pub const fn writes(&self) -> &Reach {
        todo!()
    }

    /// The places its own `writes` line declares, before its `do` list's calls
    /// are joined and without splitting record places into fields.
    #[must_use]
    pub(crate) const fn declared_writes(&self) -> &Reach {
        todo!()
    }

    /// The rules under it.
    #[must_use]
    pub fn rules(&self) -> &[RuleId] {
        todo!()
    }

    /// The calls of its `do` list, in order.
    #[must_use]
    pub(crate) fn does(&self) -> &[CallSite] {
        todo!()
    }

    /// Whether it has a `do`, which alone makes its calls: a rule beside one
    /// only reads them.
    #[must_use]
    pub(crate) fn lists_calls(&self) -> bool {
        todo!()
    }
}

/// What a call waits on without bound.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Waiting {
    through: Option<NodePath>,
}

impl Waiting {
    pub(super) const fn through_path(through: Option<NodePath>) -> Waiting {
        todo!()
    }

    /// What the call reaches that waits, none where what it calls waits
    /// itself.
    #[must_use]
    pub const fn through(&self) -> Option<&NodePath> {
        todo!()
    }
}

/// The signature of every function, effect and op of a layer, and of
/// std's under it.
#[derive(Debug, Default, Layers)]
pub(crate) struct Effects(Layered<EffectTable>);

/// The signatures of one layer's own functions, effects and ops.
#[derive(Debug, Default)]
pub(crate) struct EffectTable {
    own: BTreeMap<Callee, Footprint>,
}

impl NoIds for EffectTable {}

// A signature holds no diagnostic: one that rests on an error names the
// declaration whose body holds it.
impl Diagnosed for Effects {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl Owns<Callee> for EffectTable {
    fn holds(&self, id: Callee) -> bool {
        todo!()
    }
}

impl Effects {
    /// The signature of `of`, of the layer that declares it.
    ///
    /// # Panics
    /// `of` is of no layer under this one: it is of another design.
    #[must_use]
    pub(crate) fn signature(&self, of: Callee) -> &Footprint {
        todo!()
    }

    /// The signature of `of`, if `of` is a modelled callee of a layer under this one.
    #[must_use]
    pub(crate) fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        todo!()
    }

    /// Whether `body` is a rule of an effect or a writing definition with a
    /// `do`, which only reads the calls the list makes.
    pub(crate) fn lists_calls_of<L: HasTerms>(&self, body: BodyKey, layer: &L) -> bool {
        todo!()
    }

    /// Whether `doer` has a `do`. One that gives a value makes no step, so
    /// it has no signature of one and no `do`.
    pub(crate) fn lists_calls(&self, doer: Doer) -> bool {
        todo!()
    }

    /// Each call of the `do` list `list` of `body`, whose declaration is
    /// `owner` and whose instance is `doer`, with what it reads and writes.
    pub(crate) fn calls<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        list: &[Does],
    ) -> Vec<CallReach> {
        todo!()
    }

    /// What the terms `terms` of `body`, whose declaration is `owner` and
    /// whose instance is `doer`, read, through each call they make.
    pub(crate) fn reads<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        terms: &[TermId],
    ) -> Reach {
        todo!()
    }

    /// What the calls of effects and ops the terms `terms` of `body` make
    /// write: a rule on an op served makes each it states.
    pub(crate) fn writes<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        terms: &[TermId],
    ) -> Reach {
        todo!()
    }

    /// What a draft reads and writes once each call it makes is carried
    /// through its callee's signature.
    fn settle(&self, drafted: Drafted) -> (Reach, Reach) {
        todo!()
    }

    /// The signatures of `layer`'s own functions, effects and ops, whose
    /// calls of std's read those of what `base` stands on.
    pub(crate) fn of<L: HasTerms>(layer: &L, applied: &Applied, base: &StageGround) -> Self {
        todo!()
    }
}

/// A call of a function, an effect or an op in a body, with the place
/// each argument is where it is one.
#[derive(Clone, Debug)]
pub struct Site {
    callee: Callee,
    args: Vec<(Passed, Option<Place>)>,
    /// The instance of the body the call is written in.
    doer: Place,
    at: NodeRef,
}

impl Site {
    /// The call `call`, whose declaration is `owner` and whose instance is
    /// `doer`, makes.
    #[must_use]
    pub fn of(model: &Modelled, (owner, doer): (Sym, &Place), call: CallRef<'_>) -> Option<Site> {
        todo!()
    }

    /// The call of `callee` at `at` in a body whose instance is `doer`, each
    /// thing it is given with its place of `args`, where it is one.
    pub(crate) const fn given(
        (callee, at): (Callee, NodeRef),
        doer: Place,
        args: Vec<(Passed, Option<Place>)>,
    ) -> Site {
        todo!()
    }

    /// What it calls.
    pub(crate) const fn callee(&self) -> Callee {
        todo!()
    }

    /// The call, made where the parameters of the body it is written in
    /// are the arguments of `outer`: each argument's place as the outer
    /// call's caller names it.
    #[must_use]
    pub fn through(&self, outer: &Site) -> Site {
        todo!()
    }

    /// What the call reaches of what its callee reaches, `writes` being
    /// whether it is what the callee writes.
    #[must_use]
    pub fn carry(&self, callee: &Reach, writes: bool) -> Reach {
        todo!()
    }

    /// Each thing the call touches of what its callee reaches.
    pub(crate) fn touches(&self, callee: &Reach) -> Vec<Touch> {
        todo!()
    }
}

/// One thing that a call touches of what its callee reads or writes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Touch {
    /// This place.
    At(Place),
    /// What its argument of this number is, which names no place.
    Given(usize),
    /// Some place, which nothing says.
    Somewhere,
}

/// What a call touches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Touches {
    /// What it reads.
    pub reads: Vec<Touch>,
    /// What it writes.
    pub writes: Vec<Touch>,
}

/// A signature as its own body gives it, before its calls are followed.
#[derive(Debug)]
struct Drafted {
    reads: Reach,
    writes: Reach,
    declared_writes: Reach,
    sites: Vec<Site>,
    does: Vec<CallSite>,
}

impl Drafted {
    /// Reaching `reads` and `writes`, with no call to follow.
    fn leaf(reads: Reach, writes: Reach) -> Drafted {
        todo!()
    }

    /// What a framed doer (`effect` or framed inherent `op`) reads, writes, and calls.
    fn of_doer<L: HasTerms + ?Sized>(layer: &L, doer: Doer, symbol: Sym) -> Drafted {
        todo!()
    }

    /// What a callable whose body is `body` reads, and the calls it makes. A
    /// value the body leaves to choose is one for each set of arguments, so
    /// such a body reads each of them whole, which `given` lists.
    fn of_body<L: HasTerms + ?Sized>(
        layer: &L,
        symbol: Sym,
        body: TermRef<'_>,
        given: impl FnOnce() -> Reach,
    ) -> Drafted {
        todo!()
    }

    /// What a function with no body that its own rules `rules` state reads:
    /// its arguments, and what those rules read. None for any other callee,
    /// and for one the world gives, whose value a step may change.
    fn stated<L: HasTerms>(
        layer: &L,
        applied: &Applied,
        callee: Callee,
        rules: Option<&Vec<RuleId>>,
    ) -> Option<Drafted> {
        todo!()
    }

    /// What `callee`'s own line and body read and write, and the calls they make.
    fn of<L: HasTerms + ?Sized>(layer: &L, callee: Callee) -> Drafted {
        todo!()
    }
}

/// What a call of an op on a value reads and writes by the op's line: the
/// value and its inputs, and the places its `writes` names.
fn contract<L: HasTerms + ?Sized>(layer: &L, provided: Provided, symbol: Sym) -> Drafted {
    todo!()
}

impl Place {
    /// The place an op's `writes` names, as a call of the op on a value reads it.
    pub(crate) fn of_op(place: &OpPlace) -> Place {
        todo!()
    }
}

/// The places that a call of `callee`, of which `rules` say what it does,
/// names, and each call it makes or reads. A function that nothing describes
/// is a value of what it is given, and what an op of another component reads
/// is no place of the caller's.
pub(crate) fn named<L: HasTerms + ?Sized>(
    layer: &L,
    callee: Callee,
    rules: impl Iterator<Item = RuleId>,
) -> (Reach, Vec<Site>) {
    todo!()
}

/// Each of the parameters `params`, read whole.
fn own(params: &[ParamId]) -> Reach {
    todo!()
}

/// What a function with no body reads: what the checker gives says.
fn leaf(vocab: &Vocab, function: FnId, params: &[ParamId]) -> Reach {
    todo!()
}

/// The calls of a `do` list.
fn does(body: &Terms, list: &[Does]) -> Vec<CallSite> {
    todo!()
}

/// Reads a sound body's terms into a draft.
struct Walker<'l, L: ?Sized> {
    layer: &'l L,
    owner: Sym,
    /// The instance the body reads.
    doer: Place,
    /// Whether a call that a step makes is read as one that names what it is
    /// given, and not as one that may read every place.
    by_name: bool,
    out: Drafted,
}

impl<'l, L: HasTerms + ?Sized> Walker<'l, L> {
    fn new(layer: &'l L, owner: Sym, doer: &Place) -> Self {
        todo!()
    }

    /// The place `term` names: a place it reads, or what the store's
    /// value it is holds.
    fn named(&self, term: TermRef<'_>) -> Option<Place> {
        todo!()
    }

    /// Reads what an effect's line names and the calls of its `do` list.
    fn effect(&mut self, effect: Sym, sound: &Terms, parts: &EffectParts) {
        todo!()
    }

    /// Reads a call: the place of each argument that is one, and the
    /// terms of each other.
    fn call(&mut self, call: CallRef<'_>) {
        todo!()
    }

    /// Reads a term that gives a value.
    fn value(&mut self, term: TermRef<'_>) {
        todo!()
    }
}

/// A call of a `do` list: the term of the body that makes it, with what it calls.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Call {
    /// What is called.
    pub(crate) callee: Callee,
    /// The call's term.
    pub(crate) term: TermId,
}

/// One entry of a `do` list, as a step's calls read it: a call, `unwind`,
/// or a call that is an error. An effect's list has no gate: each call is
/// made whenever the effect is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct CallSite(CallSiteOf);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
enum CallSiteOf {
    /// A call of a function, an effect or an op.
    Call(Call),
    /// `unwind`: the undo of each effect taken, newest first.
    Unwind,
    /// A call that is an error: its term.
    Failed(TermId),
}

impl CallSite {
    /// The call of `callee` at `term`.
    pub(crate) const fn call_of(callee: Callee, term: TermId) -> CallSite {
        todo!()
    }

    pub(crate) const UNWIND: CallSite = CallSite(CallSiteOf::Unwind);

    pub(crate) const fn failed(term: TermId) -> CallSite {
        todo!()
    }

    /// The call, none for an unwind or a failed entry.
    #[must_use]
    pub(crate) const fn call(&self) -> Option<&Call> {
        todo!()
    }

    /// The call's callee and term, or why an unwind or a failed entry of the
    /// list of `effect` may touch every place.
    ///
    /// # Errors
    /// Why an unwind or a failed entry reaches every place.
    pub(crate) const fn reach(&self, effect: Sym) -> Result<(Callee, TermId), ReachesAll> {
        todo!()
    }

    /// The call's callee and viewed call handle in `body`, or why an entry of
    /// `owner` may touch every place.
    pub(crate) fn view<'m>(
        &self,
        body: &'m fair_terms::Terms,
        owner: Sym,
    ) -> Result<(Callee, CallRef<'m>), ReachesAll> {
        todo!()
    }
}
