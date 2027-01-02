//! The model of a design: its files through every stage, from declaring
//! to the data flow. [`Modelled`] is the last layer and the only one a
//! caller holds of a design, read over std through `fair-elab`.

pub mod applied;
mod called_at;
pub mod declared;
pub mod effects;
pub mod every;
pub mod fixed;
pub mod flow;
pub mod handles;
mod held;
pub mod impact;
mod instance_of;
pub mod lifespan;
pub mod lines;
pub mod lone;
pub mod machine;
pub mod place;
pub mod query;
mod reach;
pub mod recursion;
pub mod rests;
pub mod roles;
pub mod start;
pub mod steps;
pub mod told;
pub use reach::WaitSets;
pub mod value;
mod whole;

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock};

use fair_base::{Name, NodePath};
use fair_lang_base::{Diagnosed, Diags, Reported, Span};
use fair_syntax::{NodeRef, Parsed};

use declared::{Any, Declarations, Declared, Kind, kind};
use fair_names::scope::occurs::NameWritten;

use applied::{Applied, HasAttrs};
use effects::{Effects, Footprint, Reading, Site, Touch, Touches};
use flow::{DataFlow, HasFlows};
use handles::MachineRef;
use held::Held;
use lines::LineRef;
use machine::{MachineModels, Within};
use place::{Place, Reach, ReachesAll};
use told::Shared;

use crate::HasTypes;
use crate::calls::Caller;
use crate::elaborated::{Bodies, DesignElaborated, Elaborated, HasTerms, StdElaborated};
use crate::form::{AttrSite, Does, KeptRule, Valued};
use crate::route::{AtCalls, Promise};
use crate::std_items::{GivenFn, Vocab};
use crate::term::{Contract, Viewed};
use fair_core_ids::{Ground, TableBase};
use fair_names::layer::DeclaredFiles;
use fair_names::symbols::{
    AnswerId, Callable, Doer, FieldId, FnId, Generic, Group as _, Holder, InterfaceId, MachineId,
    OfHolder as _, OpId, RecordId, Routine, RuleId, Sym, TypeParamId,
};
use fair_terms::{Atom, CallRef, Callee, Lists, Passed, PlaceRef, ReadBy, Walks};
use fair_types::SignedFiles;
use fair_types::asks::RefineId;
use fair_types::kind::TyId;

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
        f.debug_tuple("StdModel").field(&self.0).finish()
    }
}

impl<R> Clone for StdModel<R> {
    fn clone(&self) -> StdModel<R> {
        StdModel(Arc::clone(&self.0), PhantomData)
    }
}

impl<R> StdModel<R> {
    /// Std's finished model.
    #[must_use]
    pub const fn model(&self) -> &Arc<Modelled> {
        &self.0
    }
}

/// What a design's names stand on: std's last layer of names.
impl<R: 'static> Ground<DeclaredFiles> for StdModel<R> {
    fn ground(&self) -> &DeclaredFiles {
        self.0.signed().names()
    }
}

/// What a design's types stand on: std's last layer of types.
impl<R: 'static> Ground<SignedFiles> for StdModel<R> {
    fn ground(&self) -> &SignedFiles {
        self.0.signed()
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
    held: Held,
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
    /// The rules `via holds_by` names, built on the first ask.
    reasons: OnceLock<BTreeSet<RuleId>>,
    /// The circles of what is shown of each declaration, built on the first ask.
    circles: OnceLock<rests::Circles>,
    /// Each promise of every layer's rules, indexed by the target it holds on,
    /// built on the first ask.
    promises: OnceLock<std::collections::BTreeMap<ReadBy, Vec<Promise>>>,
    /// Each `may` rule that states an outcome of an op's contract, indexed by the op,
    /// built on the first ask.
    allowed_on_op: OnceLock<BTreeMap<OpId, Vec<RuleId>>>,
    /// What the conditions of the types that a callable's body names call, built on the
    /// first ask.
    called_by_conditions: OnceLock<BTreeMap<Callable, Vec<Callable>>>,
    /// Semantic impact graph for incremental design comparisons, built once.
    impact_graph: OnceLock<impact::ImpactGraph>,
    /// Declarations that directly or transitively reflect on the design, built once.
    reflecting_syms: OnceLock<BTreeSet<Sym>>,
    /// The steps no machine takes, built on the first ask.
    lone: OnceLock<Vec<lone::LoneStep>>,
    /// The lifespans of the design and their end steps, built on the first ask.
    lifespans: OnceLock<lifespan::Lifespans>,
    /// What the steps no machine takes write, built on the first ask.
    written_alone: OnceLock<lone::WrittenAlone>,
    /// What is named of the state by each callee that a rule names a call of.
    named_reads: OnceLock<BTreeMap<Callee, Reach>>,
    /// What the values of type parameters are told apart from, built on the first ask.
    told: OnceLock<told::Told>,
    /// The callables that run the conditions of the types they are given, built on the first
    /// ask.
    running_given: OnceLock<BTreeSet<Callable>>,
    /// The conditions that lead back to themselves, built on the first ask.
    circular_conditions: OnceLock<BTreeSet<RefineId>>,
    /// What has a value that rests on a place, built on the first ask.
    resting_on_a_place: OnceLock<BTreeSet<ReadBy>>,
    /// The rules that some machine is held to, built on the first ask.
    held: OnceLock<BTreeSet<RuleId>>,
    /// The rules of what no step changes that each machine's steps start by,
    /// built on the first ask.
    at_rest: OnceLock<BTreeMap<MachineId, AtRest>>,
    /// The rules of a state each state a run starts in meets, by name, built on
    /// the first ask.
    at_start: OnceLock<Vec<start::AtStart>>,
    /// The refinements of the design that `declared_refinements` checks for a
    /// value and whose predicate opened cleanly, built on the first ask.
    checked_refinements: OnceLock<BTreeSet<RefineId>>,
}

impl Diagnosed for Modelled {
    fn diags<'a>(&'a self, out: &mut Diags<'a>) {
        self.model.diags(out);
    }
}

/// The rules of a state over places that nothing in the design changes that hold
/// before each step of a machine, as no step is asked to keep them.
#[derive(Debug)]
struct AtRest {
    /// Each over a place that a step of the machine or a rule it is held to says
    /// something of.
    each: Box<[RuleId]>,
    /// Those over a place that a step or a rule of a state does, which may rule
    /// a run out. What a rule across a step alone says something of does not.
    in_runs: Box<[RuleId]>,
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
        let module = self.signed().names().std_module(name)?;
        Some(Declared::of(self, module.symbol()))
    }

    /// Builds std's model over its elaborated layer.
    #[must_use]
    pub fn over_std<R>(elaborated: StdElaborated<R>) -> StdModel<R> {
        let base = elaborated.0.base.clone();
        StdModel(
            Arc::new(Modelled::of(Model::over(elaborated.0, &base))),
            PhantomData,
        )
    }

    /// Builds a design's model over its elaborated layer, continuing the std
    /// ground carried by `elaborated`.
    #[must_use]
    pub fn over(elaborated: DesignElaborated) -> Modelled {
        let base = elaborated.0.base.clone();
        Modelled::of(Model::over(elaborated.0, &base))
    }

    /// The last layer of `model`, std's or a design's.
    pub(crate) fn of(model: Model) -> Modelled {
        Modelled {
            model,
            declarations: OnceLock::new(),
            rules_under: OnceLock::new(),
            law_marks: OnceLock::new(),
            reasons: OnceLock::new(),
            circles: OnceLock::new(),
            promises: OnceLock::new(),
            allowed_on_op: OnceLock::new(),
            called_by_conditions: OnceLock::new(),
            impact_graph: OnceLock::new(),
            reflecting_syms: OnceLock::new(),
            lone: OnceLock::new(),
            lifespans: OnceLock::new(),
            written_alone: OnceLock::new(),
            named_reads: OnceLock::new(),
            told: OnceLock::new(),
            running_given: OnceLock::new(),
            circular_conditions: OnceLock::new(),
            resting_on_a_place: OnceLock::new(),
            held: OnceLock::new(),
            at_rest: OnceLock::new(),
            at_start: OnceLock::new(),
            checked_refinements: OnceLock::new(),
        }
    }

    /// The refinements of the design that `declared_refinements` asks for a
    /// value and whose predicate opened cleanly.
    pub(super) fn checked_refinements(&self) -> &BTreeSet<RefineId> {
        self.checked_refinements.get_or_init(|| {
            self.declared_refinements()
                .filter(|refined| refined.open_err().is_none())
                .map(declared::RefinedDecl::refine)
                .collect()
        })
    }

    /// Each rule of a state over places that nothing in the design changes,
    /// some of which a step or a rule of `machine` says something of: it holds
    /// before each step, as no step is asked to keep it.
    pub(crate) fn rules_at_rest(&self, machine: MachineId) -> &[RuleId] {
        self.at_rest_of(machine).map_or(&[], |rest| &rest.each)
    }

    /// Those of [`Self::rules_at_rest`] that may rule out a run of `machine`.
    pub(crate) fn rules_at_rest_in_runs(&self, machine: MachineId) -> &[RuleId] {
        self.at_rest_of(machine).map_or(&[], |rest| &rest.in_runs)
    }

    fn at_rest_of(&self, machine: MachineId) -> Option<&AtRest> {
        let each = self.at_rest.get_or_init(|| self.every_at_rest());
        each.get(&machine)
    }

    /// Each rule of a state over places that nothing in the design changes,
    /// with the places it reads.
    fn resting(&self) -> Vec<(RuleId, place::Reach)> {
        let machines: Vec<_> = (self.model.machines.modelled(machine::Within::Every)).collect();
        let rules = machines.iter().flat_map(|(_, model)| &model.rules);
        let held: BTreeSet<RuleId> = rules.map(|held| held.rule).collect();
        let changes = |place: &place::Place| {
            let is_written = |(_, model): &(MachineId, &machine::MachineModel)| {
                let mut steps = model.steps.ids().map(|id| model.steps.get(id));
                model.state.meets(place)
                    || steps.any(|step| {
                        !step.writes.is_unread() && step.writes.touches(|one| one.meets(place))
                    })
            };
            place.root().is_instance()
                || self.changes_beside_steps(place)
                || self.resets_in_lifespan(place)
                || machines.iter().any(is_written)
        };
        let clock = machine::clock(self);
        let mut rest = Vec::new();
        for (rule, viewed) in self.bodies().every::<RuleId>() {
            let parts = &viewed.parts().parts;
            let route = self.bodies().route(viewed);
            let is_state = route
                .held_depth()
                .is_some_and(fair_terms::ReadDepth::one_state)
                && !parts.names_steps()
                && parts.ops().next().is_none();
            let is_allowed = route.asked().is_err_and(|not| not.allowed());
            if held.contains(&rule) || !is_state || is_allowed || viewed.opened().is_err() {
                continue;
            }
            let terms: Vec<_> = parts.when.into_iter().chain([parts.then]).collect();
            let ours = (viewed.built().owner(), &place::Place::doer());
            let reads = self
                .model
                .effects
                .reads(self, &self.model.held, viewed, ours, &terms);
            let is_fixed =
                (reads.places()).is_some_and(|each| !each.is_empty() && !each.iter().any(changes));
            if is_fixed && !reads.meets(&clock) {
                rest.push((rule, reads));
            }
        }
        rest
    }

    fn every_at_rest(&self) -> BTreeMap<MachineId, AtRest> {
        let rest = self.resting();
        let machines = self.model.machines.modelled(machine::Within::Every);
        let said: Vec<_> = machines
            .map(|(machine, model)| {
                let is_state = |held: &&machine::MachineRule| held.over.is_state();
                let (states, across): (Vec<_>, Vec<_>) = model.rules.iter().partition(is_state);
                let mut in_runs = self.said_by_steps(machine, model);
                let (reads, calls) = self.said_by_rules(&states);
                in_runs.0.join(reads);
                in_runs.1.extend(calls);
                (machine, [in_runs, self.said_by_rules(&across)])
            })
            .collect();
        let calls = said.iter().flat_map(|(_, each)| each).flat_map(|of| &of.1);
        let through = self.read_through(calls.map(Site::callee).collect(), Reading::Said);
        let found_by = |(mut read, calls): (Reach, Vec<Site>)| {
            for call in &calls {
                if let Some(callee) = through.get(&call.callee()) {
                    read.join(call.carry(callee, false));
                }
            }
            read
        };
        let gathered = |read: &mut Reach| {
            let found = read.gather(rest.iter().collect(), |(_, reads)| reads);
            let mut found: Vec<_> = found.into_iter().map(|(rule, _)| *rule).collect();
            found.sort_unstable();
            found.into()
        };
        let of = |(machine, [in_runs, across]): (MachineId, [(Reach, Vec<Site>); 2])| {
            let mut read = found_by(in_runs);
            let in_runs = gathered(&mut read);
            read.join(found_by(across));
            let each = gathered(&mut read);
            (machine, AtRest { each, in_runs })
        };
        said.into_iter().map(of).collect()
    }

    /// The places that the transitions of `machine` say something of, and each
    /// call in them.
    fn said_by_steps(
        &self,
        machine: MachineId,
        model: &machine::MachineModel,
    ) -> (Reach, Vec<Site>) {
        let mut reads: Reach = [model.state.clone()].into_iter().collect();
        let mut calls = Vec::new();
        let doer = Place::instance(self, machine);
        let steps = model.steps.ids().map(|id| model.steps.get(id));
        let lines: BTreeSet<_> = steps
            .filter_map(|step| Some(step.line.as_ref()?.step))
            .collect();
        for viewed in lines
            .into_iter()
            .filter_map(|line| self.bodies().view(line))
        {
            let parts = viewed.parts();
            let cases = parts.cases.iter().flat_map(|case| {
                let read = case.guard.into_iter().chain(case.answer);
                read.chain(case.does.iter().filter_map(Does::call))
            });
            let terms = parts.when.into_iter().chain(cases);
            let (read, made) = effects::said(self, viewed, (machine.symbol(), &doer), terms);
            reads.join(read);
            calls.extend(made);
        }
        (reads, calls)
    }

    /// The places that `rules` say something of, and each call in them.
    fn said_by_rules(&self, rules: &[&machine::MachineRule]) -> (Reach, Vec<Site>) {
        let mut reads = Reach::NOTHING;
        let mut calls = Vec::new();
        for viewed in (rules.iter()).filter_map(|held| self.bodies().view(held.rule)) {
            let parts = &viewed.parts().parts;
            let doer = (parts.machine()).map_or_else(Place::doer, |of| Place::instance(self, of));
            let terms = parts.when.into_iter().chain([parts.then]);
            let ours = (viewed.built().owner(), &doer);
            let (read, made) = effects::said(self, viewed, ours, terms);
            reads.join(read);
            calls.extend(made);
        }
        (reads, calls)
    }

    /// Whether what `place` holds may change at no step of a machine.
    #[must_use]
    pub fn changes_beside_steps(&self, place: &place::Place) -> bool {
        self.changes_by_an_op(place) || self.changes_by_a_call(place)
    }

    /// Whether an op that rules alone serve writes some of `place`.
    #[must_use]
    pub fn changes_by_an_op(&self, place: &place::Place) -> bool {
        let by = &self.changed_alone().by_ops;
        by.touches(|one| one.meets(place))
    }

    /// Whether a call that no step makes writes some of `place`.
    #[must_use]
    pub fn changes_by_a_call(&self, place: &place::Place) -> bool {
        let by = &self.changed_alone().by_calls;
        by.touches(|one| one.meets(place))
    }

    /// What may change at no step of a machine.
    fn changed_alone(&self) -> &lone::WrittenAlone {
        self.written_alone.get_or_init(|| self.written_alone())
    }

    /// The model, every stage's tables.
    pub(crate) const fn model(&self) -> &Model {
        &self.model
    }

    /// Whether `self` and `other` are the same model instance.
    #[must_use]
    pub fn is(&self, other: &Modelled) -> bool {
        std::ptr::eq(self, other)
    }

    /// The bytes a diagnostic about `node` points at, in the files of
    /// the model or of std's under them.
    #[must_use]
    pub fn span(&self, node: NodeRef) -> Span {
        self.model.span(node)
    }

    /// The model's own files.
    #[must_use]
    pub fn parsed(&self) -> &Parsed {
        self.signed().names().files().parsed()
    }

    /// The declaration that the node `node` declares, where it declares
    /// one.
    #[must_use]
    pub fn declared_at(&self, node: NodeRef) -> Option<Declared<'_, Any>> {
        let sym = self.declarations().declared_at(node)?;
        Some(Declared::of(self, sym))
    }

    /// The declaration the name or member written at `node` names, where
    /// it names one.
    #[must_use]
    pub fn named_at(&self, node: NodeRef) -> Option<Declared<'_, Any>> {
        let sym = self.signed().names().symbol_at(node)?;
        Some(Declared::of(self, sym))
    }

    /// The index of declarations, built once.
    pub(crate) fn declarations(&self) -> &Declarations {
        self.declarations.get_or_init(|| Declarations::of(self))
    }

    /// Resolves `place` as a place bound to this model, none where its root
    /// is not a placed variable, instance, or store.
    #[must_use]
    pub fn place(&self, place: &PlaceRef<'_>) -> Option<place::PlaceAt<'_>> {
        let resolved = place::Place::of(place, &place::Place::doer())?;
        Some(place::PlaceAt::new(self, resolved))
    }

    /// Whether `function` carries `std.core.reads_held`.
    #[must_use]
    pub fn reads_held(&self, function: FnId) -> bool {
        self.model.held.reads_held(function)
    }

    /// Whether any arm of `ty` is laid out by a held record.
    #[must_use]
    pub fn is_held_ty(&self, ty: TyId) -> bool {
        self.model.held.is_held_ty(self, ty)
    }

    /// Whether the declared value `id` is laid out by a held record.
    #[must_use]
    pub fn is_held_value(&self, id: fair_names::symbols::ValueId) -> bool {
        self.model.held.is_held_value(self, id)
    }

    /// Declared held values whose type fits a held arm of `ty`.
    pub fn held_things_of(
        &self,
        ty: TyId,
    ) -> impl Iterator<Item = fair_names::symbols::ValueId> + '_ {
        self.model.held.held_things_of(self, ty)
    }

    /// Result type of `reads_held` function `fn_id` applied to a held value of `holder_ty`.
    #[must_use]
    pub fn reads_held_result(&self, fn_id: FnId, holder_ty: TyId) -> Option<TyId> {
        self.model.held.reads_held_result(self, fn_id, holder_ty)
    }

    /// The root of `held`: a var, machine instance, or declared store value.
    #[must_use]
    pub fn root(&self, held: impl Into<fair_names::symbols::forms::StatePlace>) -> place::Root {
        place::Root::of(held.into())
    }

    /// The advice text attached to `rule` via `std.core.rule_advice`, if any.
    #[must_use]
    pub fn rule_advice(&self, rule: Declared<'_, declared::kind::Rule>) -> Option<String> {
        let vocab = self.vocab();
        let (mark, field) = (vocab.rule_advice?, vocab.rule_advice_say?);
        let attr = rule.attrs().find(|attr| attr.record().id() == mark)?;
        let term = attr.field_or_default(Declared::of(self, field.symbol()))?;
        let fair_value::EvalValue::Text(text) = term
            .written(self.signed().names(), self.signed())?
            .into_whole()
            .ok()?
            .leave()
            .ok()?
        else {
            return None;
        };
        Some(text.to_string())
    }

    /// Whether `term` directly calls a `reads_held` function on a held thing.
    #[must_use]
    pub fn calls_reads_held(&self, term: fair_terms::TermRef<'_>) -> bool {
        term.calls()
            .any(|call| self.model.held.held_read(self, call).is_some())
    }

    /// Every name and member of the design's own files that names a
    /// declaration, each with the declaration it names and the place that
    /// writes it.
    pub fn names_written(&self) -> impl Iterator<Item = (Declared<'_, Any>, NameWritten)> {
        (self.signed().names().names_written())
            .map(|(sym, written)| (Declared::of(self, sym), written))
    }

    /// The node the path of names `path` selects, from the top folder down,
    /// and the member of it the path ends at, where the path names one: the
    /// rule a line's path is read by.
    #[must_use]
    pub fn selected(&self, path: &NodePath) -> Option<(NodeRef, Option<Name>)> {
        let names = self.signed().names();
        let symbol = names.reach(path.steps())?;
        names.symbols().selection(symbol, path.last())
    }

    /// The signed types and names layers under this model.
    #[must_use]
    pub fn signed(&self) -> &SignedFiles {
        self.model.elaborated.signed()
    }

    /// The elaborated bodies of std and this design.
    #[must_use]
    pub fn bodies(&self) -> &Bodies {
        self.model.elaborated.bodies()
    }

    /// Std's declarations resolved by core role vocabulary.
    #[must_use]
    pub fn vocab(&self) -> &Vocab {
        self.model.elaborated.vocab()
    }

    /// The `std.core.delivery` promise corresponding to `variant`, if any.
    #[must_use]
    pub fn delivery_of(
        &self,
        variant: fair_names::symbols::VariantId,
    ) -> Option<crate::std_items::DeliveryMode> {
        self.vocab().delivers.cases.case(variant)
    }

    /// The semantic impact graph over this model's declarations, attributes,
    /// machines, flows, provisions, and stated laws, built once.
    #[must_use]
    pub fn impact_graph(&self) -> &impact::ImpactGraph {
        self.impact_graph
            .get_or_init(|| impact::ImpactGraph::build(self))
    }

    /// Every declaration that directly or transitively reflects on the design,
    /// computed once per model.
    #[must_use]
    pub fn reflecting_syms(&self) -> &BTreeSet<Sym> {
        self.reflecting_syms
            .get_or_init(|| impact::reflecting_syms(self.impact_graph()))
    }

    /// The effect footprint of `of`, of this layer or std's.
    #[must_use]
    pub fn footprint(&self, of: Callee) -> &Footprint {
        self.model.effects.signature(of)
    }

    /// The places stated in some state by a call of `of`: its own rules and
    /// calls, plus its op's contract rules for a provider's definition.
    #[must_use]
    pub fn call_stated(&self, of: Callee) -> place::Reach {
        self.model.effects.call_stated(self.signed().sigs(), of)
    }

    /// The places stated in some state by `op`'s contract rules.
    #[must_use]
    pub fn op_contract_stated(&self, op: OpId) -> place::Reach {
        self.model
            .effects
            .try_signature(fair_terms::Provided::Contract(op).callee(true))
            .map_or(place::Reach::NOTHING, |sig| sig.stated().clone())
    }

    /// The places stated in some state by `rules`, read in `doer`, including
    /// calls those rules make.
    #[must_use]
    pub fn stated_by_rules(
        &self,
        doer: &place::Place,
        rules: impl IntoIterator<Item = RuleId>,
    ) -> place::Reach {
        self.model
            .effects
            .stated_by_rules(self, &self.model.held, doer, rules)
    }

    /// The model of `id`, of the layer that declares it, or why it has none;
    /// none where no layer declares it.
    #[must_use]
    pub fn machine(&self, id: MachineId) -> Option<Result<MachineRef<'_>, &Reported>> {
        self.model
            .machines
            .get(id)
            .map(|result| result.map(|of| MachineRef::of(self, of)))
    }

    /// The walk of every call reachable from a step, ignoring whether waited for.
    fn reaching_all(&self) -> reach::Reaching<'_, 'static> {
        let model = &self.model;
        reach::Reaching::all_calls(&model.elaborated, &model.effects)
    }

    /// The walk of what a call reaches, classifying waited calls and `waits_outside` effects.
    fn reaching_waits<'a, 'w>(&'a self, waits: &'w WaitSets) -> reach::Reaching<'a, 'w> {
        let model = &self.model;
        reach::Reaching::with_waits(&model.elaborated, &model.effects, waits)
    }

    /// Whether some step is asked to keep `rule`: one of a machine, one no
    /// machine takes, or a lifespan end step.
    pub(crate) fn is_held(&self, rule: RuleId) -> bool {
        let held = self.held.get_or_init(|| {
            (self.model.machines.modelled(Within::Every))
                .flat_map(|(_, model)| model.rules.iter().map(|held| held.rule))
                .chain(self.kept_alone())
                .chain(self.kept_by_lifespans())
                .collect()
        });
        held.contains(&rule)
    }

    /// Each machine of the design and of std that has a model.
    pub fn modelled_machines(&self) -> impl Iterator<Item = MachineRef<'_>> {
        (self.model.machines.modelled(Within::Every)).map(|(_, of)| MachineRef::of(self, of))
    }

    /// The clock reach every step advances.
    #[must_use]
    pub fn clock(&self) -> Reach {
        machine::clock(self)
    }

    /// A typed declaration handle for `id`.
    #[must_use]
    pub fn handle<K: Kind>(&self, id: K::Id) -> Declared<'_, K> {
        Declared::of(self, id.symbol())
    }

    /// An untyped declaration handle for `sym`.
    #[must_use]
    pub const fn declaration(&self, sym: Sym) -> Declared<'_, Any> {
        Declared::of(self, sym)
    }

    /// The attribute sites of `record` in effect on `node`, nearest first.
    #[must_use]
    pub fn attr_chain(&self, node: Holder, record: RecordId) -> Vec<AttrSite> {
        self.model.attrs.chain(node, record)
    }

    /// The term given to `field` by the nearest attribute of `record` inherited
    /// by `on` from a strict ancestor, or that ancestor attribute's body error
    /// if its body failed to elaborate; none where no ancestor sets `field`.
    #[must_use]
    pub fn inherited_attr_field(
        &self,
        on: Holder,
        record: RecordId,
        field: FieldId,
    ) -> Option<Result<fair_terms::TermRef<'_>, &fair_lang_base::Reported>> {
        let bodies = self.bodies();
        for site in self.attr_chain(on, record) {
            if site.on == on {
                continue;
            }
            let sets = bodies
                .view(site)
                .and_then(|v| v.parts().of())
                .is_some_and(|of| of.given.iter().any(|(one, _)| *one == field));
            if !sets {
                continue;
            }
            return match bodies.open(site) {
                Ok(Some(opened)) => opened.given(field).map(Ok),
                Ok(None) => None,
                Err(why) => Some(Err(why)),
            };
        }
        None
    }

    /// Every function in std or the design carrying the wait mark `mark`.
    pub fn wait_fns(&self, mark: crate::std_items::WaitMark) -> impl Iterator<Item = FnId> + '_ {
        let record = self.vocab().waits[mark as usize];
        self.applied().carrying(record).filter_map(FnId::of_holder)
    }

    /// Callables (`fn` or inherent `op`) marked with the optional `observed` attribute.
    pub fn observed_callables(&self) -> impl Iterator<Item = Callable> + '_ {
        let applied = &self.model.attrs;
        (self.vocab().observed.into_iter())
            .flat_map(move |record| applied.carrying(record))
            .filter_map(Sym::of_holder)
            .filter_map(Callable::of)
    }

    /// Each function a `via law` attribute marks, read once of the model.
    fn law_marks(&self) -> &LawMarks {
        self.law_marks.get_or_init(|| {
            let vocab = self.vocab();
            let in_order: Vec<FnId> = (self.bodies().every::<AttrSite>())
                .filter_map(|(_, mark)| vocab.law_of(mark))
                .collect();
            let marked = in_order.iter().copied().collect();
            let computed = |of: Sym| FnId::of(of).is_some_and(|of| vocab.fn_op(of).is_some());
            let assumed = (in_order.iter().copied())
                .filter(|of| {
                    let open = self.open_called(vec![Callee::from(Callable::Fn(*of))]);
                    open.into_iter().any(|of| !computed(of))
                })
                .collect();
            LawMarks {
                in_order,
                marked,
                assumed,
            }
        })
    }

    /// Whether the law `of` is of a function that no body gives and the
    /// checker does not compute: it is assumed, as nothing shows it.
    #[must_use]
    pub fn assumes(&self, of: FnId) -> bool {
        self.law_marks().assumed.contains(&of)
    }

    /// Each function a `via law` attribute marks, in the order of the sites.
    #[must_use]
    pub fn law_marked_fns(&self) -> &[FnId] {
        &self.law_marks().in_order
    }

    /// Whether a `via law` attribute marks the function `of`.
    pub(crate) fn law_marked(&self, of: FnId) -> bool {
        self.law_marks().marked.contains(&of)
    }

    /// Each rule that `via holds_by` names somewhere: what it rests on may not be what
    /// it shows.
    pub(crate) fn reasons(&self) -> &BTreeSet<RuleId> {
        self.reasons.get_or_init(|| {
            let carrying = self.applied().carrying(self.vocab().holds_by);
            (carrying.filter_map(Sym::of_holder))
                .flat_map(|of| self.declaration(of).named_reasons())
                .map(|rule| rule.id())
                .collect()
        })
    }

    /// Whether `goal` may take that what the body of `of` gives, and what its text passes to
    /// each call, is of its type: that rests on nothing that `goal` shows, by the rules named
    /// and by what those and the bodies called read in turn.
    #[must_use]
    pub fn are_types_apart(&self, of: Sym, goal: rests::GoalOf) -> bool {
        self.circles().are_types_apart(of, goal)
    }

    /// Whether that comes back to itself, where it does, through the calls that bodies make,
    /// which the check of a recursion finds to end, and through no const, declared value or
    /// default.
    #[must_use]
    pub fn are_types_by_calls(&self, of: Sym) -> bool {
        self.circles().are_types_by_calls(of)
    }

    fn circles(&self) -> &rests::Circles {
        self.circles.get_or_init(|| rests::Circles::of(self))
    }

    /// Every promise of every layer's rules, indexed by the target it holds on,
    /// read once of the model.
    pub(crate) fn promises(&self) -> &std::collections::BTreeMap<ReadBy, Vec<Promise>> {
        self.promises.get_or_init(|| {
            let mut by_target = std::collections::BTreeMap::<ReadBy, Vec<Promise>>::new();
            for one in self.bodies().promises() {
                by_target.entry(one.of).or_default().push(one);
            }
            by_target
        })
    }

    /// Each rule a call of `of` assumes, with what it is to the call.
    pub fn promised(&self, of: ReadBy) -> impl Iterator<Item = (RuleId, AtCalls)> + '_ {
        (self.promises().get(&of).into_iter().flatten())
            .filter_map(|one| Some((one.rule, one.at_calls()?)))
    }

    /// Each `may` rule that states an outcome of `op`'s contract.
    #[must_use]
    pub fn allowed_on_op(&self, op: OpId) -> &[RuleId] {
        let each = self.allowed_on_op.get_or_init(|| {
            let mut by_op: BTreeMap<OpId, Vec<RuleId>> = BTreeMap::new();
            for (rule, viewed) in self.bodies().each::<RuleId>() {
                let parts = &viewed.parts().parts;
                let route = self.bodies().route(viewed);
                let is_allowed = route.asked().is_err_and(|not| not.allowed());
                let is_of_design =
                    matches!(parts.stands(), crate::form::stands::RuleStands::Design);
                if !is_allowed || !is_of_design || viewed.opened().is_err() {
                    continue;
                }
                let stated = self.handle::<kind::Rule>(rule);
                for op in parts.ops().filter(|op| stated.is_of_contract(*op)) {
                    by_op.entry(op).or_default().push(rule);
                }
            }
            by_op
        });
        each.get(&op).map_or(&[], Vec::as_slice)
    }

    /// Each checked rule under `of`, assumed at recursive calls of `of` for
    /// simultaneous structural induction. One that names a rule of the same recursion
    /// is none: it takes that rule at any value, and not at a shorter one.
    pub fn inductive_rules(&self, of: ReadBy) -> impl Iterator<Item = RuleId> + '_ {
        let rules = self.promises().get(&of).into_iter().flatten();
        rules
            .map(|one| one.rule)
            .filter(move |rule| !self.names_in_recursion(*rule, of))
    }

    /// Whether `rule` names by `via holds_by`, itself or through one it names, a rule
    /// under a function of the recursion `of` is in.
    fn names_in_recursion(&self, rule: RuleId, of: ReadBy) -> bool {
        let mut next = self.handle::<declared::kind::Rule>(rule).named_reasons();
        if next.is_empty() {
            return false;
        }
        let recursion = (of.callable()).map_or_else(BTreeSet::new, |of| self.recursion_scc(of));
        let mut seen = BTreeSet::new();
        while let Some(rule) = next.pop() {
            let under = (rule.callable()).and_then(|under| Callable::of(under.sym()));
            if under.is_some_and(|under| recursion.contains(&under)) {
                return true;
            }
            if seen.insert(rule.id()) {
                next.extend(rule.named_reasons());
            }
        }
        false
    }

    /// Whether `routine` lies on a call cycle.
    #[must_use]
    pub fn is_recursive(&self, routine: Routine) -> bool {
        self.model
            .elaborated
            .calls()
            .on_cycle(Caller::Body(routine))
    }

    /// Whether the body of `of` comes back to `of` through the bodies it
    /// calls, or a rule under `of` calls it by name.
    #[must_use]
    pub fn calls_itself(&self, of: Callable) -> bool {
        self.model.elaborated.calls().calls_itself(of)
    }

    /// Whether the body of `of` comes back to `of` through the bodies it calls.
    #[must_use]
    pub fn comes_back(&self, of: Callable) -> bool {
        self.model.elaborated.calls().comes_back(of)
    }

    /// Every callable mutually reachable with `of` through the bodies they call, or
    /// empty when the body of `of` does not come back to it.
    #[must_use]
    pub fn recursion_scc(&self, of: Callable) -> BTreeSet<Callable> {
        self.model.elaborated.calls().recursion_scc(of)
    }

    /// Every callable (`fn`, inherent `op`, or `provides` answer) reachable from `of` through
    /// calls, those in the conditions of the types that a body names included.
    pub fn callables_reached(&self, of: Callable) -> impl Iterator<Item = Callable> + use<> {
        let by_conditions = self.called_by_conditions();
        let mut reached = BTreeSet::new();
        let mut from = vec![of];
        while let Some(of) = from.pop() {
            if reached.contains(&of) {
                continue;
            }
            for one in self.model.elaborated.calls().callables_reached(of) {
                if reached.insert(one) {
                    from.extend(by_conditions.get(&one).into_iter().flatten());
                }
            }
        }
        reached.into_iter()
    }

    /// The callables that the conditions of the types each callable's body names call,
    /// where they call one.
    fn called_by_conditions(&self) -> &BTreeMap<Callable, Vec<Callable>> {
        self.called_by_conditions.get_or_init(|| {
            let each = self.bodies().every::<Callable>().filter_map(|(of, body)| {
                let mut read = BTreeSet::new();
                let conditions = (body.opened().ok()?.roots())
                    .flat_map(|root| self.conditions_named(root, &mut read));
                let calls = conditions.flat_map(fair_terms::TermRef::calls);
                let called: Vec<Callable> =
                    calls.filter_map(|call| call.callee.callable()).collect();
                (!called.is_empty()).then_some((of, called))
            });
            each.collect()
        })
    }

    /// `said`, and the condition of each type that they and those conditions name.
    #[must_use]
    pub fn with_conditions<'m>(
        &'m self,
        said: impl IntoIterator<Item = fair_terms::TermRef<'m>>,
    ) -> Vec<fair_terms::TermRef<'m>> {
        let mut read = BTreeSet::new();
        let mut said: Vec<fair_terms::TermRef<'m>> = said.into_iter().collect();
        for nth in 0..said.len() {
            said.extend(self.conditions_named(said[nth], &mut read));
        }
        said
    }

    /// Each callable whose body the value of `of` rests on, `of` first: what its body calls
    /// and what those bodies do, and nothing that a rule alone calls.
    pub fn bodies_reached(&self, of: Callable) -> impl Iterator<Item = Callable> + '_ {
        self.model.elaborated.calls().bodies_reached(of)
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
        (self.given_reads(terms, false).into_iter())
            .map(|sym| Declared::of(self, sym))
            .collect()
    }

    /// Each function, definition and op whose value `terms` read that no body
    /// gives, as [`Self::open_reads`] says: the design's, and std's too where
    /// `with_std`.
    pub fn given_reads<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
        with_std: bool,
    ) -> BTreeSet<Sym> {
        let calls = (terms.into_iter())
            .flat_map(fair_terms::TermRef::calls)
            .map(|call| call.callee);
        let symbols = self.signed().names().symbols();
        let mut open = self.open_called(calls.collect());
        open.retain(|sym| with_std || symbols.is_design(*sym));
        open
    }

    /// Whether `sym` carries `via observed.observed`.
    #[must_use]
    pub fn is_observed(&self, sym: Sym) -> bool {
        self.observed_mark()
            .is_some_and(|mark| Declared::<Any>::of(self, sym).carries(mark))
    }

    /// Whether `terms` read a design function, definition or op carrying
    /// `via observed.observed` (directly or through bodies they call).
    #[must_use]
    pub fn reads_observed<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
    ) -> bool {
        self.given_reads(terms, false)
            .into_iter()
            .any(|sym| self.is_observed(sym))
    }

    /// Whether `terms` directly call a function, a definition or an op of the
    /// design that no body gives and that is not `via observed.observed`.
    #[must_use]
    pub fn calls_unbuilt_open<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
    ) -> bool {
        let sigs = self.signed().sigs();
        let symbols = self.signed().names().symbols();
        let mut called = terms.into_iter().flat_map(fair_terms::TermRef::calls);
        called.any(|call| {
            let of = match call.callee.read_by(sigs) {
                Some(ReadBy::Fn(of)) => Callable::Fn(of),
                Some(ReadBy::Method(of)) => Callable::Method(of),
                Some(ReadBy::Answer(of)) => Callable::Answer(of),
                Some(ReadBy::Op(op)) => {
                    let sym = op.symbol();
                    return symbols.is_design(sym) && !self.is_observed(sym);
                }
                None => return false,
            };
            let sym = of.symbol();
            symbols.is_design(sym) && self.is_open(of) && !self.is_observed(sym)
        })
    }

    /// Whether `rule` itself calls a function, a definition or an op of the
    /// design that no body gives and that is not `via observed.observed`.
    pub(crate) fn calls_open(&self, rule: crate::term::Contract<'_>) -> bool {
        self.calls_unbuilt_open(rule.when().into_iter().chain([rule.then()]))
    }

    /// Whether no body gives what a call of `of`, a function, a definition or an op,
    /// gives.
    #[must_use]
    pub fn is_left_open(&self, of: Sym) -> bool {
        Callable::of(of).is_none_or(|of| self.is_open(of))
    }

    /// Whether no body gives the value of `of`: it has none, or its body leaves
    /// the value open.
    fn is_open(&self, of: Callable) -> bool {
        let Some(viewed) = self.bodies().view(of) else {
            return !self.bodies().frame_writes(of);
        };
        let Ok(opened) = viewed.opened() else {
            return false;
        };
        let mut terms = (opened.roots()).flat_map(fair_terms::TermRef::descendants);
        terms.any(|term| matches!(term.form(), fair_terms::Form::Undecided(_)))
    }

    /// Whether what `terms` give is known from their locals alone: nothing they
    /// read, nor any refinement of `types` or of a type they test or range over,
    /// rests on state, an open value, or a function with no body.
    pub(crate) fn turn_on_locals<'t>(
        &self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'t>>,
        types: impl IntoIterator<Item = TyId>,
    ) -> bool {
        let deps_of = |of: Sym, body: Option<fair_terms::TermRef<'_>>| {
            if let Some(root) = body {
                return root.body().pure_deps();
            }
            let given = FnId::of(of).and_then(|of| self.vocab().given_fn(of));
            let is_computed = matches!(
                given,
                Some(
                    GivenFn::CoreNative(_)
                        | GivenFn::Native {
                            reads_design: false
                        }
                )
            );
            is_computed.then(fair_terms::PureBodyDeps::default)
        };
        let bodies = self.bodies();
        let signed = self.signed();
        let valued = |of: Valued| bodies.sound(of).map(|opened| opened.root());
        let mut seen = BTreeSet::new();
        let mut seen_refines = BTreeSet::new();
        let mut seen_types = BTreeSet::new();
        let mut open: Vec<_> = terms
            .into_iter()
            .map(fair_terms::TermRef::pure_deps)
            .collect();
        let mut pending_types: Vec<TyId> = types.into_iter().collect();
        while !open.is_empty() || !pending_types.is_empty() {
            while let Some(deps) = open.pop() {
                let Some(deps) = deps else {
                    return false;
                };
                let calls = deps.calls.into_iter().map(|of| {
                    let body = bodies.sound(of).map(|opened| opened.root());
                    (of.symbol(), body)
                });
                let atoms = deps.atoms.into_iter().map(|atom| match atom {
                    Atom::Const(of) => (Sym::from(of), valued(Valued::Const(of))),
                    Atom::Value(of) => (Sym::from(of), valued(Valued::Line(of))),
                });
                let defaults = (deps.defaults.into_iter())
                    .map(|of| (Sym::from(of), valued(Valued::Default(of))));
                for (of, body) in calls.chain(atoms).chain(defaults) {
                    if seen.insert(of) {
                        open.push(deps_of(of, body));
                    }
                }
                pending_types.extend(deps.types);
            }
            while let Some(ty) = pending_types.pop() {
                if !seen_types.insert(ty) {
                    continue;
                }
                for ask in signed.asks(ty) {
                    if !seen_refines.insert(ask.refine)
                        || !signed.shapes().apart_by(ask.refine).is_empty()
                    {
                        continue;
                    }
                    let Some(opened) = bodies.sound(ask.refine) else {
                        return false;
                    };
                    open.push(opened.root().body().pure_deps());
                }
            }
        }
        true
    }

    /// Each function, definition and op no body gives that a rule outside it
    /// states something of. A rule under what a body gives is asked of the
    /// body, and one that reads a state of the steps that lead there: neither
    /// states anything of what it calls.
    #[must_use]
    pub fn stated_outside(&self) -> BTreeSet<Sym> {
        let mut stated = BTreeSet::new();
        for rule in self.every::<declared::kind::Rule>() {
            let under = rule.callable().map(|under| under.sym());
            let by_body = under.and_then(Callable::of);
            let is_asked = by_body.is_some_and(|of| self.bodies().gives_by_body(of));
            if is_asked || under.is_none() && rule.given_law().is_none() {
                continue;
            }
            let open = rule.says_of().into_iter();
            stated.extend(open.filter(|of| Some(*of) != under));
        }
        stated
    }

    /// Whether a call of `of` reads one of `open`, which no body gives, as
    /// [`Self::open_reads`] reads one.
    #[must_use]
    pub fn reads_one(&self, of: Callable, open: &BTreeSet<Sym>) -> bool {
        (self.open_called(vec![Callee::from(of)]).iter()).any(|sym| open.contains(sym))
    }

    /// Whether the calls `calls` read an op of an interface at any depth, on a value
    /// of the interface or by a provider's definition.
    pub(crate) fn calls_an_interface(&self, calls: Vec<Callee>) -> bool {
        let (open, called) = self.called_through(calls);
        open.into_iter().any(|of| OpId::of(of).is_some())
            || (called.iter()).any(|of| matches!(of, Callable::Answer(_)))
    }

    /// Whether what its interface promises of `op` may rest on what is stated of `of`.
    #[must_use]
    pub fn promise_rests_on(&self, op: OpId, of: Callable) -> bool {
        self.one_rests_on(vec![op.symbol()], of)
    }

    /// Whether what interfaces promise of the ops that `calls` read, at any depth, may
    /// rest on what is stated of `of`.
    pub(crate) fn promises_rest_on(&self, calls: Vec<Callee>, of: Callable) -> bool {
        let (open, called) = self.called_through(calls);
        let ops = open.into_iter().filter(|sym| OpId::of(*sym).is_some());
        let kept = (called.into_iter()).filter(|of| matches!(of, Callable::Answer(_)));
        self.one_rests_on(ops.chain(kept.map(Callable::symbol)).collect(), of)
    }

    /// Whether `of` is one of `next`, or is read at any depth by what is stated of one of
    /// them or by what shows that.
    fn one_rests_on(&self, mut next: Vec<Sym>, of: Callable) -> bool {
        let mut seen = BTreeSet::new();
        while let Some(one) = next.pop() {
            if one == of.symbol() {
                return true;
            }
            if seen.insert(one) {
                next.extend(self.rests_on(one));
            }
        }
        false
    }

    /// What is read by what is stated of `of` and by what shows that: by its body, by what
    /// the type of its value asks, by the answer it states, and by each rule a call of it
    /// assumes or one of these names. Of an interface's op, each definition of it too.
    fn rests_on(&self, of: Sym) -> Vec<Sym> {
        let callable = Callable::of(of);
        let answered = |of| Some(self.handle::<kind::Answer>(of).op()?.id());
        let op = OpId::of(of).or_else(|| answered(AnswerId::of(of)?));
        let Some(by) = op.map(ReadBy::Op).or(callable.map(ReadBy::from)) else {
            return Vec::new();
        };
        let assumed = self
            .promised(by)
            .map(|(rule, _)| self.handle::<kind::Rule>(rule));
        let named = self.declaration(of).reasons_in_turn();
        let each = assumed.flat_map(|rule| [vec![rule], rule.reasons_in_turn()].concat());
        let by_rules = each.chain(named).flat_map(|rule| rule.called());

        let mut terms = self.asked_of_the_value(by);
        if let Some(of) = callable {
            terms.extend((self.bodies().sound(of).into_iter()).flat_map(|body| body.roots()));
            let stated = self.handle::<kind::CallableDecl>(of).met_by();
            terms.extend(stated.map(|answer| answer.gives));
        }
        let written = (terms.into_iter())
            .flat_map(fair_terms::TermRef::calls)
            .map(|call| call.callee);

        let defines = |one: &Declared<'_, kind::Answer>| {
            OpId::of(of).is_some_and(|op| one.op().is_some_and(|of| of.id() == op))
        };
        let definitions = self.every::<kind::Answer>().filter(defines);
        let sigs = self.signed().sigs();
        (by_rules.chain(written))
            .map(|callee| callee.read_by(sigs).map_or(callee.symbol(), Sym::from))
            .chain(definitions.map(|one| one.sym()))
            .collect()
    }

    /// Each condition the type of what a call of `by` gives asks of it.
    fn asked_of_the_value(&self, by: ReadBy) -> Vec<fair_terms::TermRef<'_>> {
        let sigs = self.signed().sigs();
        let gives = match by {
            ReadBy::Fn(of) => sigs.of(of).ok().and_then(|sig| sig.result),
            ReadBy::Method(of) => sigs.of(of).ok().and_then(|sig| sig.result),
            ReadBy::Op(of) => (sigs.of(of).ok()).and_then(|sig| Some(sig.result.as_ref()?.ty)),
            // Its op says what it gives.
            ReadBy::Answer(_) => None,
        };
        let asks = gives.map_or_else(Vec::new, |ty| self.signed().asks(ty));
        let asked = asks
            .into_iter()
            .filter_map(|ask| self.bodies().sound(ask.refine));
        asked.flat_map(|asked| asked.roots()).collect()
    }

    /// What says what a call of `of` gives: its body, and where that gives no value, each
    /// condition of the type of what it gives and each rule that a call of it assumes.
    fn says_what_it_gives(&self, of: ReadBy) -> Vec<fair_terms::TermRef<'_>> {
        let body = of.callable().and_then(|of| self.bodies().sound(of));
        let mut said: Vec<_> = body.into_iter().flat_map(|body| body.roots()).collect();
        if self.is_left_open(of.symbol()) {
            let answered = match of {
                ReadBy::Answer(of) => self.handle::<kind::Answer>(of).op(),
                _ => None,
            };
            for by in [Some(of), answered.map(|op| ReadBy::Op(op.id()))]
                .into_iter()
                .flatten()
            {
                said.extend(self.asked_of_the_value(by));
                let rules = self.promised(by);
                let rules = rules.filter_map(|(rule, _)| self.bodies().sound(rule));
                said.extend(rules.flat_map(|rule| rule.roots()));
            }
        }
        said
    }

    /// Each function, inherent op, definition and op of an interface whose value rests on a
    /// place, so that calls of it at two moments of a step may give two values: what says what
    /// it gives reads one, by the condition of a type it names too, or calls one that does. An op
    /// of an interface gives what some definition of it does.
    #[must_use]
    pub fn resting_on_a_place(&self) -> &BTreeSet<ReadBy> {
        (self.resting_on_a_place).get_or_init(|| self.every_resting_on_a_place())
    }

    /// Whether `terms` read a place: they name one, by the condition of a type they name too, or
    /// call what has a value that rests on one.
    pub(crate) fn rest_on_a_place<'m>(
        &'m self,
        terms: impl IntoIterator<Item = fair_terms::TermRef<'m>>,
    ) -> bool {
        let sigs = self.signed().sigs();
        let resting = self.resting_on_a_place();
        let rests = |callee: Callee| callee.read_by(sigs).is_some_and(|by| resting.contains(&by));
        (self.with_conditions(terms).iter()).any(|term| {
            term.reads_state()
                || self.calls_reads_held(*term)
                || term.calls().any(|call| rests(call.callee))
        })
    }

    fn every_resting_on_a_place(&self) -> BTreeSet<ReadBy> {
        let sigs = self.signed().sigs();
        let every = self.signed().names().symbols().every_id();
        let every = every.filter_map(|of| {
            let callable = Callable::of(of).map(ReadBy::from);
            callable.or_else(|| OpId::of(of).map(ReadBy::Op))
        });
        let mut read_in: BTreeMap<ReadBy, Vec<ReadBy>> = BTreeMap::new();
        let mut open = Vec::new();
        for of in every {
            if of.fn_id().is_some_and(|f| self.reads_held(f)) {
                continue;
            }
            let said = self.with_conditions(self.says_what_it_gives(of));
            let calls = said.iter().flat_map(|term| term.calls());
            for by in calls.filter_map(|call| call.callee.read_by(sigs)) {
                read_in.entry(by).or_default().push(of);
            }
            if let ReadBy::Answer(answer) = of
                && let Some(op) = self.handle::<kind::Answer>(answer).op()
            {
                read_in.entry(of).or_default().push(ReadBy::Op(op.id()));
            }
            if said
                .iter()
                .any(|term| term.reads_state() || self.calls_reads_held(*term))
            {
                open.push(of);
            }
        }
        let mut resting = BTreeSet::new();
        while let Some(of) = open.pop() {
            if resting.insert(of) {
                open.extend(read_in.remove(&of).into_iter().flatten());
            }
        }
        resting
    }

    /// How each member of the list or set that `call` gives stands to its arguments, by the
    /// body of what it calls. That is not known of `within`, whose bodies are being read.
    /// `names_end` is as [`Walks`] says.
    pub(crate) fn lists<'m>(
        &'m self,
        call: CallRef<'m>,
        within: &[Callable],
        names_end: &dyn Fn() -> bool,
    ) -> Lists {
        let of = call.callee.callable().filter(|of| !within.contains(of));
        let Some((of, body)) = of.and_then(|of| Some((of, self.bodies().sound(of)?))) else {
            return Lists::new();
        };
        let within = [within, &[of]].concat();
        body.lists(Walks {
            lists: &|call| self.lists(call, &within, names_end),
            names_end,
        })
    }

    /// Each function, definition and op whose value the calls `calls` read
    /// that no body gives, std's among them.
    fn open_called(&self, calls: Vec<Callee>) -> BTreeSet<Sym> {
        self.called_through(calls).0
    }

    /// What [`Self::open_called`] gives of `calls`, with each function, inherent op
    /// and definition they call, directly or through the bodies they call.
    fn called_through(&self, mut calls: Vec<Callee>) -> (BTreeSet<Sym>, BTreeSet<Callable>) {
        let (sigs, bodies) = (self.signed().sigs(), self.bodies());
        let mut open = BTreeSet::new();
        let mut seen = BTreeSet::new();
        while let Some(callee) = calls.pop() {
            let callable = match callee.read_by(sigs) {
                Some(ReadBy::Fn(of)) => Callable::Fn(of),
                Some(ReadBy::Method(of)) => Callable::Method(of),
                Some(ReadBy::Answer(of)) => Callable::Answer(of),
                Some(ReadBy::Op(op)) => {
                    open.insert(op.symbol());
                    continue;
                }
                None => continue,
            };
            if !seen.insert(callable) {
                continue;
            }
            if self.is_open(callable) {
                open.insert(callable.symbol());
            }
            let Some(Ok(opened)) = bodies.view(callable).map(|viewed| viewed.opened()) else {
                continue;
            };
            let terms = (opened.roots()).flat_map(fair_terms::TermRef::descendants);
            calls.extend(terms.filter_map(|term| Some(term.as_call()?.callee)));
        }
        (open, seen)
    }

    /// The flow line held by `node`, where `node` is a flow line holder.
    #[must_use]
    pub fn line_of(&self, node: Holder) -> Option<LineRef<'_>> {
        self.model
            .elaborated
            .flow_lines()
            .iter()
            .find_map(|(id, line)| (line.holder() == node).then(|| LineRef::of(self, id)))
    }

    /// The instance `machine` runs over.
    #[must_use]
    pub fn machine_instance(&self, machine: MachineId) -> Place {
        Place::instance(self, machine)
    }

    /// The machine `rule` stands on where the checks of steps and runs ask it,
    /// none for any other rule.
    #[must_use]
    pub fn rule_machine(&self, rule: Contract<'_>) -> Option<MachineId> {
        self.bodies().route(Viewed::from(rule)).machine()
    }

    /// The viewed calls of the `do` list of `doer`, an effect or a writing
    /// definition.
    #[must_use]
    pub fn effect_calls(&self, of: Doer) -> EffectCalls<'_> {
        self.model.effects.list_of(self, of)
    }

    /// Whether `doer`, an effect or a writing definition, lists the calls it
    /// makes in a `do`. A call that a rule of one names is a claim that the
    /// list makes it, and a call that a rule of any other names is made.
    #[must_use]
    pub fn lists_calls(&self, doer: Doer) -> bool {
        self.model.effects.lists_calls(doer)
    }

    /// Every callee that a call of `callee` makes a call of, at any depth.
    pub(crate) fn calls_within(&self, callee: Callee) -> BTreeSet<Callee> {
        let mut found = BTreeSet::new();
        let mut open = vec![callee];
        while let Some(next) = open.pop() {
            open.extend(
                (self.callee_calls_of(next).into_iter()).filter(|made| found.insert(*made)),
            );
        }
        found
    }

    /// Each rule that says what a call of `callee` does: those under it, and
    /// those of the op that a call through an interface reads.
    fn stated_of(&self, callee: Callee) -> impl Iterator<Item = RuleId> + '_ {
        let op = callee.stepped_on_value(self.signed().sigs());
        let promised = op
            .into_iter()
            .flat_map(|(op, _)| self.promised(ReadBy::Op(op)));
        let own = self.footprint(callee).rules().iter().copied();
        own.chain(promised.map(|(rule, _)| rule))
    }

    /// Whether some rule says what a call of `callee` does, or what a call it
    /// makes does.
    #[must_use]
    pub fn states_what_does(&self, callee: Callee) -> bool {
        let mut each = std::iter::once(callee).chain(self.calls_within(callee));
        each.any(|one| self.stated_of(one).next().is_some())
    }

    /// Whether `at` is a call that a rule under `doer` names and the `do` list
    /// of `doer` leaves out, which is an error.
    #[must_use]
    pub fn is_unlisted(&self, doer: Doer, at: NodeRef) -> bool {
        let doer = self.handle::<declared::kind::DoerDecl>(doer);
        (doer.unlisted_calls().iter()).any(|(_, _, call)| *call == at)
    }

    /// The callees that the body of `callee` makes a call of: those its `do`
    /// list names, or its rules where it has none, or those of the op a call
    /// through an interface reads.
    fn callee_calls_of(&self, callee: Callee) -> Vec<Callee> {
        let footprint = self.footprint(callee);
        if footprint.lists_calls() {
            let calls = footprint.does().iter().filter_map(|site| site.call());
            return calls.map(|call| call.callee).collect();
        }
        let mut made = Vec::new();
        for viewed in (self.stated_of(callee)).filter_map(|rule| self.bodies().view(rule)) {
            made.extend(self.calls_named(viewed).map(|call| call.callee));
        }
        made
    }

    /// Each call that `rule` says is made.
    fn calls_named<'v>(
        &'v self,
        rule: Viewed<'v, KeptRule>,
    ) -> impl Iterator<Item = CallRef<'v>> + use<'v> {
        let parts = &rule.parts().parts;
        let terms = parts.when.into_iter().chain([parts.then]);
        terms.flat_map(move |term| rule.built().term(term).step_effects(self.signed()).0)
    }

    /// The places that what is said of a call of `callee` names, through each
    /// call it makes or reads. None where no rule or `reads` effect reaches it.
    pub(crate) fn named_reads(&self, callee: Callee) -> Option<&Reach> {
        let table = self.named_reads.get_or_init(|| self.every_named_read());
        table.get(&callee)
    }

    /// Whether the values of `param` are told apart from `none`, so that what is shown of it
    /// may be false of an optional.
    #[must_use]
    pub fn tells_none(&self, param: TypeParamId) -> bool {
        let none = self.signed().types().none_alone();
        self.told().apart(param).any(|told| told == none)
    }

    /// Each type that the values of `param` are told apart from, `none` among them.
    pub fn told_apart(&self, param: TypeParamId) -> impl Iterator<Item = TyId> + '_ {
        self.told().apart(param)
    }

    /// The type parameter of a type that provides `interface` which is somewhere given a type
    /// that shares a value with one its own are told apart from, and is none that the
    /// interface's own type parameters say. The type may not keep there what is shown of its
    /// definitions, and no call through the interface tells whether it is of that type.
    #[must_use]
    pub fn unkept(&self, interface: InterfaceId) -> Option<Shared> {
        self.told().unkept(interface)
    }

    /// The type parameter by which what is shown of a text may be false where its type
    /// parameters are `types`. It is shown where each is a type of its own, and may be false of
    /// a type that shares a value with one that the parameter's own are told apart from.
    pub fn unshown_at(
        &self,
        types: impl IntoIterator<Item = (TypeParamId, TyId)>,
    ) -> Option<Shared> {
        let given = Vec::from_iter(types);
        self.told().sharing(&given, self.signed())
    }

    /// The type parameter by which what is stated of `of` may be false where its own type
    /// parameters are `types`, as [`Self::unshown_at`] says. What an interface promises is
    /// shown of each type that provides it, by that type's parameters too.
    pub fn unshown(
        &self,
        of: Generic,
        types: impl IntoIterator<Item = (TypeParamId, TyId)>,
    ) -> Option<Shared> {
        self.unshown_at(types).or_else(|| match of {
            Generic::Interface(of) => self.unkept(of),
            _ => None,
        })
    }

    /// Those type parameters of `of` that one call or type gives a type that shares a value with
    /// one that its own are told apart from, with the sum of these and any one type beside each:
    /// one run for each such call. What a text of `of` owes is asked again where they stand for
    /// those.
    pub fn given_shared(&self, of: Generic) -> impl Iterator<Item = &[(TypeParamId, TyId)]> {
        let symbols = self.signed().names().symbols();
        self.told().shared(of, symbols)
    }

    fn told(&self) -> &told::Told {
        self.told.get_or_init(|| told::Told::of(self))
    }

    /// What [`Modelled::named_reads`] says of each callee that a rule names a call of,
    /// each callee reached from an effect with a `reads` list, and each callee called
    /// by a machine step's `do` list.
    fn every_named_read(&self) -> BTreeMap<Callee, Reach> {
        let mut named: Vec<Callee> = Vec::new();
        for (_, rule) in self.bodies().every::<RuleId>() {
            named.extend(self.calls_named(rule).map(|call| call.callee));
        }
        for effect in self.declared_by_design::<declared::kind::Effect>() {
            if effect.view().is_some_and(|v| !v.parts().reads.is_empty()) {
                named.push(Callee::from(Doer::Effect(effect.id())));
            }
        }
        for machine in self.modelled_machines() {
            for step in machine.steps() {
                for (callee, call) in step.planned_calls().into_iter().flatten().flatten() {
                    named.push(callee);
                    named.extend(call.term.calls().map(|nested| nested.callee));
                }
            }
        }
        self.read_through(named, Reading::Named)
    }

    /// The places that a call of each of `open`, and of each callee such a call
    /// leads to, reads as `reading` has it: the least that grows no more.
    fn read_through(&self, mut open: Vec<Callee>, reading: Reading) -> BTreeMap<Callee, Reach> {
        let mut reads = BTreeMap::new();
        let mut sites = Vec::new();
        while let Some(callee) = open.pop() {
            if reads.contains_key(&callee) {
                continue;
            }
            let (own, calls) = effects::named(self, (callee, reading), self.stated_of(callee));
            open.extend(calls.iter().map(effects::Site::callee));
            sites.extend(calls.into_iter().map(|site| (callee, site)));
            reads.insert(callee, own);
        }
        loop {
            let mut grew = false;
            for (callee, site) in &sites {
                let carried = (reads.get(&site.callee())).map(|read| site.carry(read, false));
                if let (Some(carried), Some(own)) = (carried, reads.get_mut(callee)) {
                    grew |= own.join(carried);
                }
            }
            if !grew {
                return reads;
            }
        }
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
        let footprint = self.footprint(callee);
        let Ok(passes) = callee.passes(self.signed().sigs()) else {
            let touches = Touches {
                reads: vec![Touch::Somewhere],
                writes: vec![Touch::Somewhere],
            };
            return (Reach::all(ReachesAll::failed(callee.symbol())), touches);
        };
        let given = passes.iter().copied().zip(given.iter().cloned());
        let site = effects::Site::given((callee, at), doer.clone(), given.collect());
        let named = self.named_reads(callee).into_iter();
        let touches = Touches {
            reads: named.flat_map(|named| site.touches(named)).collect(),
            writes: site.touches(footprint.writes()),
        };
        (site.carry(footprint.writes(), true), touches)
    }

    /// Whether a call of `callee` writes some of what it is given as `passed`.
    #[must_use]
    pub fn writes_given(&self, callee: Callee, passed: Passed) -> bool {
        let writes = self.footprint(callee).writes().places();
        writes.is_some_and(|each| each.iter().any(|one| one.root().passed() == Some(passed)))
    }
}

impl HasTypes for Modelled {
    fn signed(&self) -> &SignedFiles {
        self.model.elaborated.signed()
    }
}

impl HasTerms for Modelled {
    fn elaborated(&self) -> &Elaborated {
        &self.model.elaborated
    }
}

impl HasMachines for Modelled {
    fn signature(&self, of: Callee) -> &Footprint {
        self.model.effects.signature(of)
    }

    fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        self.model.effects.try_signature(of)
    }

    fn machines(&self) -> &MachineModels {
        &self.model.machines
    }
}

impl HasAttrs for Modelled {
    fn applied(&self) -> &Applied {
        &self.model.attrs
    }
}

impl HasFlows for Modelled {
    fn flows(&self) -> &DataFlow {
        &self.model.flows
    }
}

impl Model {
    /// Builds the model stages over `elaborated` and `base`.
    fn over(elaborated: Elaborated, base: &StageGround) -> Model {
        let files = elaborated.signed().names().files();
        let attrs = Applied::of(&elaborated, base);
        let held = Held::of(&elaborated, &attrs, base);
        let effects = Effects::of(&elaborated, &held, &attrs, base);
        let machines = MachineModels::of(files, &elaborated, (&attrs, &held, &effects), base);
        let flows = DataFlow::of(&elaborated, &attrs, &effects, &machines, base);
        Model {
            elaborated,
            attrs,
            held,
            effects,
            machines,
            flows,
        }
    }

    /// The bytes a diagnostic about `node` points at, in the own files
    /// or std's.
    pub(crate) fn span(&self, node: NodeRef) -> Span {
        self.elaborated.signed().names().files().span(node)
    }
}

impl HasTypes for Model {
    fn signed(&self) -> &SignedFiles {
        self.elaborated.signed()
    }
}

impl HasTerms for Model {
    fn elaborated(&self) -> &Elaborated {
        &self.elaborated
    }
}

impl HasMachines for Model {
    fn signature(&self, of: Callee) -> &Footprint {
        self.effects.signature(of)
    }

    fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        self.effects.try_signature(of)
    }

    fn machines(&self) -> &MachineModels {
        &self.machines
    }
}

impl HasAttrs for Model {
    fn applied(&self) -> &Applied {
        &self.attrs
    }
}

impl HasFlows for Model {
    fn flows(&self) -> &DataFlow {
        &self.flows
    }
}
