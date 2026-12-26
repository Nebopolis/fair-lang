//! The model of a design: its files through every stage, from declaring
//! to the data flow. [`Modelled`] is the last layer and the only one a
//! caller holds of a design, read over std through `fair-elab`.

pub mod applied;
mod called_at;
pub mod declared;
pub mod effects;
pub mod finite;
pub mod fixed;
pub mod flow;
pub mod handles;
pub mod impact;
mod instance_of;
pub mod lines;
pub mod machine;
pub mod place;
mod reach;
pub mod roles;
pub mod start;
pub mod surface;
pub mod value;
pub mod view;

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock};

use fair_base::{Name, NodePath};
use fair_lang_base::{Diagnosed, Diags, Reported, Span};
use fair_syntax::{NodeRef, Parsed};

use declared::{Any, Declarations, Declared, Kind};
use fair_names::scope::occurs::NameWritten;

use applied::{Applied, HasAttrs};
use effects::{Effects, Footprint, Touch, Touches};
use flow::{DataFlow, HasFlows};
use handles::MachineRef;
use lines::LineRef;
use machine::{MachineModels, Within};
use place::{Place, Reach, ReachesAll};

use crate::HasTypes;
use crate::calls::Caller;
use crate::elaborated::{Bodies, DesignElaborated, Elaborated, HasTerms, StdElaborated};
use crate::form::{AttrSite, KeptRule};
use crate::route::{AtCalls, Promise};
use crate::std_items::Vocab;
use crate::term::{Contract, Viewed};
use fair_core_ids::{Ground, TableBase};
use fair_names::layer::DeclaredFiles;
use fair_names::symbols::{
    Callable, Doer, FieldId, FnId, Group as _, Holder, MachineId, OfHolder as _, RecordId, Routine,
    RuleId, Sym,
};
use fair_terms::{CallRef, Callee, Passed, PlaceRef, ReadBy, TermId};
use fair_types::SignedFiles;

/// Each function a `via law` attribute marks, in the order of the sites,
/// the same as a set, and those that are assumed.
#[derive(Debug)]
struct LawMarks {
    in_order: Vec<FnId>,
    marked: BTreeSet<FnId>,
    assumed: BTreeSet<FnId>,
}

/// What the stages of std or of a design stand on: the ground for std
/// itself, and std's model for a design.
pub(crate) type StageGround = TableBase<Modelled>;

/// Std's model, which only [`Modelled::over_std`] makes: the one ground a
/// design is read over, so no design is ever read over another design.
/// Parameterized by the native role vocabulary `R` whose claims marked std's
/// functions.
pub struct StdModel<R>(pub(crate) Arc<Modelled>, PhantomData<fn() -> R>);

impl<R> std::fmt::Debug for StdModel<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<R> Clone for StdModel<R> {
    fn clone(&self) -> StdModel<R> {
        todo!()
    }
}

impl<R> StdModel<R> {
    /// Std's finished model.
    #[must_use]
    pub const fn model(&self) -> &Arc<Modelled> {
        todo!()
    }
}

/// What a design's names stand on: std's last layer of names.
impl<R: 'static> Ground<DeclaredFiles> for StdModel<R> {
    fn ground(&self) -> &DeclaredFiles {
        todo!()
    }
}

/// What a design's types stand on: std's last layer of types.
impl<R: 'static> Ground<SignedFiles> for StdModel<R> {
    fn ground(&self) -> &SignedFiles {
        todo!()
    }
}

/// A layer that has what each step reads and writes: the signature of
/// every function, effect and op, and the step model of every machine.
pub(crate) trait HasMachines: HasAttrs {
    /// The signature of `of`, of this layer or of std's.
    fn signature(&self, of: Callee) -> &Footprint;

    /// The signature of `of`, if `of` is a modelled callee of this layer or std's.
    fn try_signature(&self, of: Callee) -> Option<&Footprint>;

    /// The model of each of the layer's own machines.
    fn machines(&self) -> &MachineModels;
}

/// Files with every expression elaborated, the attributes in effect on
/// each node applied, the signature of every function, effect and op
/// computed, every machine modelled and the data flow read: the last
/// layer, of std or of a design. Built over the stage ground carried by its
/// elaborated layer, so a design's stages all continue one std.
#[derive(Debug, Diagnosed)]
pub(crate) struct Model {
    pub(crate) elaborated: Elaborated,
    attrs: Applied,
    effects: Effects,
    machines: MachineModels,
    flows: DataFlow,
}

/// A design's or std's model: the last layer of a design, and the only
/// one a caller holds. Its tables go on from its std's, and its calls of
/// std's read std's.
#[derive(Debug)]
pub struct Modelled {
    model: Model,
    /// Where each declaration is declared and named, built on the first ask.
    declarations: OnceLock<Declarations>,
    /// The design's own rules by the routine each stands under, built on
    /// the first ask.
    pub(crate) rules_under: OnceLock<declared::RulesUnder>,
    /// The functions a `via law` attribute marks, built on the first ask.
    law_marks: OnceLock<LawMarks>,
    /// Each promise of every layer's rules, indexed by the target it holds on,
    /// built on the first ask.
    promises: OnceLock<std::collections::BTreeMap<ReadBy, Vec<Promise>>>,
    /// Semantic impact graph for incremental design comparisons, built once.
    impact_graph: OnceLock<impact::ImpactGraph>,
    /// Declarations that directly or transitively reflect on the design, built once.
    reflecting_syms: OnceLock<BTreeSet<Sym>>,
    /// What the rules of an op no machine takes write, built on the first ask.
    beside_steps: OnceLock<place::Reach>,
    /// What is named of the state by each callee that a rule names a call of.
    named_reads: OnceLock<BTreeMap<Callee, Reach>>,
    /// The rules of what no step changes that each machine's steps start by,
    /// built on the first ask.
    at_rest: OnceLock<BTreeMap<MachineId, Box<[RuleId]>>>,
    /// The rules of a state each state a run starts in meets, by name, built on
    /// the first ask.
    at_start: OnceLock<Vec<start::AtStart>>,
}

impl Diagnosed for Modelled {
    fn diags<'a>(&'a self, out: &mut Diags<'a>) {
        todo!()
    }
}

/// The viewed nested calls of an effect's `do` list.
#[derive(Debug)]
pub enum EffectCalls<'m> {
    /// The effect makes no nested calls.
    None,
    /// The effect's body cannot be opened, so its calls may touch any place.
    Open(ReachesAll),
    /// The viewed call entries of its `do` list, in order.
    Calls(Vec<Result<(Callee, CallRef<'m>), ReachesAll>>),
}

impl Modelled {
    /// The module of std named `name`, where std has one: std's own model's,
    /// or the one a design's model stands on.
    #[must_use]
    pub fn std_module(
        &self,
        name: &fair_base::Name,
    ) -> Option<Declared<'_, crate::model::declared::kind::Module>> {
        todo!()
    }

    /// Builds std's model over its elaborated layer.
    #[must_use]
    pub fn over_std<R>(elaborated: StdElaborated<R>) -> StdModel<R> {
        todo!()
    }

    /// Builds a design's model over its elaborated layer, continuing the std
    /// ground carried by `elaborated`.
    #[must_use]
    pub fn over(elaborated: DesignElaborated) -> Modelled {
        todo!()
    }

    /// The last layer of `model`, std's or a design's.
    pub(crate) fn of(model: Model) -> Modelled {
        todo!()
    }

    /// Each rule of a state over places that nothing in the design changes,
    /// some of which a step or a rule of `machine` reads: it holds before each
    /// step, as no step is asked to keep it.
    pub(crate) fn rules_at_rest(&self, machine: MachineId) -> &[RuleId] {
        todo!()
    }

    /// Each rule of a state over places that nothing in the design changes,
    /// with the places it reads.
    fn resting(&self) -> Vec<(RuleId, place::Reach)> {
        todo!()
    }

    fn every_at_rest(&self) -> BTreeMap<MachineId, Box<[RuleId]>> {
        todo!()
    }

    /// Whether what `place` holds may change at no step of a machine: where a
    /// component's rules serve an op that none of its machines takes, and they
    /// write some of it.
    #[must_use]
    pub fn changes_beside_steps(&self, place: &place::Place) -> bool {
        todo!()
    }

    /// What may change at no step of a machine.
    fn beside_steps(&self) -> &place::Reach {
        todo!()
    }

    fn written_beside_steps(&self) -> place::Reach {
        todo!()
    }

    /// The model, every stage's tables.
    pub(crate) const fn model(&self) -> &Model {
        todo!()
    }

    /// Whether `self` and `other` are the same model instance.
    #[must_use]
    pub fn is(&self, other: &Modelled) -> bool {
        todo!()
    }

    /// The bytes a diagnostic about `node` points at, in the files of
    /// the model or of std's under them.
    #[must_use]
    pub fn span(&self, node: NodeRef) -> Span {
        todo!()
    }

    /// The model's own files.
    #[must_use]
    pub fn parsed(&self) -> &Parsed {
        todo!()
    }

    /// The declaration that the node `node` declares, where it declares
    /// one.
    #[must_use]
    pub fn declared_at(&self, node: NodeRef) -> Option<Declared<'_, Any>> {
        todo!()
    }

    /// Any declaration at `node`, including unnamed declarations (`provides` and its `op` answers).
    #[must_use]
    pub fn any_declared_at(&self, node: NodeRef) -> Option<Declared<'_, Any>> {
        todo!()
    }

    /// The declaration the name or member written at `node` names, where
    /// it names one.
    #[must_use]
    pub fn named_at(&self, node: NodeRef) -> Option<Declared<'_, Any>> {
        todo!()
    }

    /// The index of declarations, built once.
    pub(crate) fn declarations(&self) -> &Declarations {
        todo!()
    }

    /// Resolves `place` as a place bound to this model, none where its root
    /// is not a placed variable, instance, or store.
    #[must_use]
    pub fn place(&self, place: &PlaceRef<'_>) -> Option<place::PlaceAt<'_>> {
        todo!()
    }

    /// The declared value whose store `root` names, none for any other root.
    #[must_use]
    pub fn store_of(&self, root: place::Root) -> Option<Declared<'_, declared::kind::Value>> {
        todo!()
    }

    /// Every name and member of the design's own files that names a
    /// declaration, each with the declaration it names and the place that
    /// writes it.
    pub fn names_written(&self) -> impl Iterator<Item = (Declared<'_, Any>, NameWritten)> {
        todo!()
    }

    /// The node the path of names `path` selects, from the top folder down,
    /// and the member of it the path ends at, where the path names one: the
    /// rule a line's path is read by.
    #[must_use]
    pub fn selected(&self, path: &NodePath) -> Option<(NodeRef, Option<Name>)> {
        todo!()
    }

    /// The signed types and names layers under this model.
    #[must_use]
    pub fn signed(&self) -> &SignedFiles {
        todo!()
    }

    /// The elaborated bodies of std and this design.
    #[must_use]
    pub fn bodies(&self) -> &Bodies {
        todo!()
    }

    /// Std's declarations resolved by core role vocabulary.
    #[must_use]
    pub fn vocab(&self) -> &Vocab {
        todo!()
    }

    /// The semantic impact graph over this model's declarations, attributes,
    /// machines, flows, provisions, and stated laws, built once.
    #[must_use]
    pub fn impact_graph(&self) -> &impact::ImpactGraph {
        todo!()
    }

    /// Every declaration that directly or transitively reflects on the design,
    /// computed once per model.
    #[must_use]
    pub fn reflecting_syms(&self) -> &BTreeSet<Sym> {
        todo!()
    }

    /// The effect footprint of `of`, of this layer or std's.
    #[must_use]
    pub fn footprint(&self, of: Callee) -> &Footprint {
        todo!()
    }

    /// The model of `id`, of the layer that declares it, or why it has none;
    /// none where no layer declares it.
    #[must_use]
    pub fn machine(&self, id: MachineId) -> Option<Result<MachineRef<'_>, &Reported>> {
        todo!()
    }

    /// The walk of what a call reaches, over this model's effects, attributes and bodies.
    fn reaching(&self) -> reach::Reaching<'_> {
        todo!()
    }

    /// Each machine of the design and of std that has a model.
    pub fn modelled_machines(&self) -> impl Iterator<Item = MachineRef<'_>> {
        todo!()
    }

    /// The clock reach every step advances.
    #[must_use]
    pub fn clock(&self) -> Reach {
        todo!()
    }

    /// A typed declaration handle for `id`.
    #[must_use]
    pub fn handle<K: Kind>(&self, id: K::Id) -> Declared<'_, K> {
        todo!()
    }

    /// An untyped declaration handle for `sym`.
    #[must_use]
    pub const fn declaration(&self, sym: Sym) -> Declared<'_, Any> {
        todo!()
    }

    /// The attribute sites of `record` in effect on `node`, nearest first.
    #[must_use]
    pub fn attr_chain(&self, node: Holder, record: RecordId) -> Vec<AttrSite> {
        todo!()
    }

    /// Functions marked with the optional `observed` attribute.
    pub fn observed_fns(&self) -> impl Iterator<Item = FnId> + '_ {
        todo!()
    }

    /// Callables (`fn` or inherent `op`) marked with the optional `observed` attribute.
    pub fn observed_callables(&self) -> impl Iterator<Item = Callable> + '_ {
        todo!()
    }

    /// Fields marked with the `unique` attribute.
    pub fn unique_fields(&self) -> impl Iterator<Item = FieldId> + '_ {
        todo!()
    }

    /// Each function a `via law` attribute marks, read once of the model.
    fn law_marks(&self) -> &LawMarks {
        todo!()
    }

    /// Whether the law `of` is of a function that no body gives and the
    /// checker does not compute: it is assumed, as nothing shows it.
    #[must_use]
    pub fn assumes(&self, of: FnId) -> bool {
        todo!()
    }

    /// Each function a `via law` attribute marks, in the order of the sites.
    #[must_use]
    pub fn law_marked_fns(&self) -> &[FnId] {
        todo!()
    }

    /// Whether a `via law` attribute marks the function `of`.
    pub(crate) fn law_marked(&self, of: FnId) -> bool {
        todo!()
    }

    /// Every promise of every layer's rules, indexed by the target it holds on,
    /// read once of the model.
    pub(crate) fn promises(&self) -> &std::collections::BTreeMap<ReadBy, Vec<Promise>> {
        todo!()
    }

    /// Each rule a call of `of` assumes, with what it is to the call.
    pub fn promised(&self, of: ReadBy) -> impl Iterator<Item = (RuleId, AtCalls)> + '_ {
        todo!()
    }

    /// Each checked rule under `of`, assumed at recursive calls of `of` for
    /// simultaneous structural induction.
    pub fn inductive_rules(&self, of: ReadBy) -> impl Iterator<Item = RuleId> + '_ {
        todo!()
    }

    /// Whether `routine` lies on a call cycle.
    #[must_use]
    pub fn is_recursive(&self, routine: Routine) -> bool {
        todo!()
    }

    /// Every callable mutually reachable with `of` on a call cycle, or empty
    /// when `of` does not lie on any cycle.
    #[must_use]
    pub fn recursion_scc(&self, of: Callable) -> BTreeSet<Callable> {
        todo!()
    }

    /// Every function reachable from `of` through calls.
    pub fn functions_reached(&self, of: FnId) -> impl Iterator<Item = FnId> + '_ {
        todo!()
    }

    /// Every callable (`fn`, inherent `op`, or `provides` answer) reachable from `of` through calls.
    pub fn callables_reached(&self, of: Callable) -> impl Iterator<Item = Callable> + '_ {
        todo!()
    }

    /// Each function, definition and op of the design whose value `terms`
    /// read that no body of the design gives, directly or through the
    /// bodies they call: one with no body, one whose body leaves its value
    /// open, and an op called on a value of its interface.
    #[must_use]
    pub fn open_reads<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
    ) -> Vec<Declared<'_, Any>> {
        todo!()
    }

    /// Each function, definition and op whose value `terms` read that no body
    /// gives, as [`Self::open_reads`] says: the design's, and std's too where
    /// `with_std`.
    pub fn given_reads<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
        with_std: bool,
    ) -> BTreeSet<Sym> {
        todo!()
    }

    /// Each function, definition and op no body gives that a rule outside it
    /// states something of. A rule under what a body gives is asked of the
    /// body, and one that reads a state of the steps that lead there: neither
    /// states anything of what it calls.
    #[must_use]
    pub fn stated_outside(&self) -> BTreeSet<Sym> {
        todo!()
    }

    /// Whether a call of `of` reads one of `open`, which no body gives, as
    /// [`Self::open_reads`] reads one.
    #[must_use]
    pub fn reads_one(&self, of: Callable, open: &BTreeSet<Sym>) -> bool {
        todo!()
    }

    /// Each function, definition and op whose value the calls `calls` read
    /// that no body gives, std's among them.
    fn open_called(&self, mut calls: Vec<Callee>) -> BTreeSet<Sym> {
        todo!()
    }

    /// The flow line held by `node`, where `node` is a flow line holder.
    #[must_use]
    pub fn line_of(&self, node: Holder) -> Option<LineRef<'_>> {
        todo!()
    }

    /// The instance `machine` runs over.
    #[must_use]
    pub fn machine_instance(&self, machine: MachineId) -> Place {
        todo!()
    }

    /// The machine `rule` stands on where the checks of steps and runs ask it,
    /// none for any other rule.
    #[must_use]
    pub fn rule_machine(&self, rule: Contract<'_>) -> Option<MachineId> {
        todo!()
    }

    /// The viewed calls of the `do` list of `doer`, an effect or a writing
    /// definition.
    #[must_use]
    pub fn effect_calls(&self, of: Doer) -> EffectCalls<'_> {
        todo!()
    }

    /// Whether `doer`, an effect or a writing definition, lists the calls it
    /// makes in a `do`. A call that a rule of one names is a claim that the
    /// list makes it, and a call that a rule of any other names is made.
    #[must_use]
    pub fn lists_calls(&self, doer: Doer) -> bool {
        todo!()
    }

    /// Every callee that a call of `callee` makes a call of, at any depth.
    pub(crate) fn calls_within(&self, callee: Callee) -> BTreeSet<Callee> {
        todo!()
    }

    /// Each rule that says what a call of `callee` does: those under it, and
    /// those of the op that a call through an interface reads.
    fn stated_of(&self, callee: Callee) -> impl Iterator<Item = RuleId> + '_ {
        todo!()
    }

    /// Whether some rule says what a call of `callee` does, or what a call it
    /// makes does.
    #[must_use]
    pub fn states_what_does(&self, callee: Callee) -> bool {
        todo!()
    }

    /// Whether `at` is a call that a rule under `doer` names and the `do` list
    /// of `doer` leaves out, which is an error.
    #[must_use]
    pub fn is_unlisted(&self, doer: Doer, at: NodeRef) -> bool {
        todo!()
    }

    /// The callees that the body of `callee` makes a call of: those its `do`
    /// list names, or its rules where it has none, or those of the op a call
    /// through an interface reads.
    fn calls_of(&self, callee: Callee) -> Vec<Callee> {
        todo!()
    }

    /// Each call that `rule` says is made.
    fn calls_named<'v>(
        &'v self,
        rule: Viewed<'v, KeptRule>,
    ) -> impl Iterator<Item = CallRef<'v>> + use<'v> {
        todo!()
    }

    /// The places that what is said of a call of `callee` names, through each
    /// call it makes or reads. None where no rule names a call of it.
    fn named_reads(&self, callee: Callee) -> Option<&Reach> {
        todo!()
    }

    /// The least that grows no more, over each callee that a rule names a call
    /// of and those such a call leads to.
    fn every_named_read(&self) -> BTreeMap<Callee, Reach> {
        todo!()
    }

    /// What the calls that the rules of `doer`, an effect or a writing
    /// definition, say are made write, as its body names each place.
    fn named_writes(&self, doer: Doer) -> Reach {
        todo!()
    }

    /// Whether a rule of `doer` states what a call of its `do` list, or one
    /// its rules name, leaves of a place the call writes.
    #[must_use]
    pub fn states_called(&self, doer: Doer) -> bool {
        todo!()
    }

    /// What `reach` gives of the `then` of each rule of `doer`, joined.
    fn of_rules(
        &self,
        doer: Doer,
        reach: impl Fn(Viewed<'_, KeptRule>, (Sym, &Place), &[TermId]) -> Reach,
    ) -> Reach {
        todo!()
    }

    /// What a call of `callee` at `at` writes, and each thing it touches, made
    /// where the instance is `doer` and each thing it is given is at its place
    /// of `given`, where it has one.
    #[must_use]
    pub fn call_reach(
        &self,
        (callee, at): (Callee, NodeRef),
        doer: &Place,
        given: &[Option<Place>],
    ) -> (Reach, Touches) {
        todo!()
    }

    /// Whether a call of `callee` writes some of what it is given as `passed`.
    #[must_use]
    pub fn writes_given(&self, callee: Callee, passed: Passed) -> bool {
        todo!()
    }
}

impl HasTypes for Modelled {
    fn signed(&self) -> &SignedFiles {
        todo!()
    }
}

impl HasTerms for Modelled {
    fn elaborated(&self) -> &Elaborated {
        todo!()
    }
}

impl HasMachines for Modelled {
    fn signature(&self, of: Callee) -> &Footprint {
        todo!()
    }

    fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        todo!()
    }

    fn machines(&self) -> &MachineModels {
        todo!()
    }
}

impl HasAttrs for Modelled {
    fn applied(&self) -> &Applied {
        todo!()
    }
}

impl HasFlows for Modelled {
    fn flows(&self) -> &DataFlow {
        todo!()
    }
}

impl Model {
    /// Builds the model stages over `elaborated` and `base`.
    fn over(elaborated: Elaborated, base: &StageGround) -> Model {
        todo!()
    }

    /// The bytes a diagnostic about `node` points at, in the own files
    /// or std's.
    pub(crate) fn span(&self, node: NodeRef) -> Span {
        todo!()
    }
}

impl HasTypes for Model {
    fn signed(&self) -> &SignedFiles {
        todo!()
    }
}

impl HasTerms for Model {
    fn elaborated(&self) -> &Elaborated {
        todo!()
    }
}

impl HasMachines for Model {
    fn signature(&self, of: Callee) -> &Footprint {
        todo!()
    }

    fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        todo!()
    }

    fn machines(&self) -> &MachineModels {
        todo!()
    }
}

impl HasAttrs for Model {
    fn applied(&self) -> &Applied {
        todo!()
    }
}

impl HasFlows for Model {
    fn flows(&self) -> &DataFlow {
        todo!()
    }
}
