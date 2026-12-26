//! Elaborated bodies and the builder interface that collects them into
//! [`Elaborated`], the stage between [`SignedFiles`] and [`Modelled`].

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::sync::Arc;

use fair_core_ids::{LayerEntries, Layered, Owns, TableBase};
use fair_lang_base::{Arena, Diagnosed, Reported, Span};
use fair_lang_derive::Layers;
use fair_names::declare::CallHead;
use fair_names::layer::Files;
use fair_names::marks::Role;
use fair_names::scope::ScopeId;
use fair_names::standard::StdError;
use fair_names::symbols::{AnswerId, Callable, Doer, EnumId, FieldId, Group as _, RecordId};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Op, Operation, Terms};
use fair_types::SignedFiles;
use fair_types::fit::Coercion;
use fair_types::read::Reader;

use crate::HasTypes;
use crate::calls::{Caller, Calls, PreCalls};
use crate::flow::FlowLines;
use crate::form::reads::RuleReads;
use crate::form::shaped::Form;
use crate::form::{
    AttrParts, AttrSite, BodyKey, Carrier, CondParts, EffectParts, FnParts, KeptRule, RuleParts,
    StepParts, ValueParts,
};
use crate::model::{Modelled, StageGround, StdModel};
use crate::std_items::role::ModelFn;
use crate::std_items::{Claims, GivenFn, Vocab};
use crate::term::{Body, BodyId, Keyed, Opened, Opens, Viewed};

/// Every body of std or of a design, each by the declaration whose line
/// writes its expression, or by the refinement whose condition it is.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub struct Bodies(Layered<BodyTable>);

/// The bodies one layer elaborates, each found by the key its form gives.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct BodyTable {
    list: Arena<Body>,
    keyed: BTreeMap<BodyKey, BodyId>,
}

impl LayerEntries for BodyTable {
    fn after(below: &BodyTable) -> BodyTable {
        todo!()
    }
}

impl Owns<BodyId> for BodyTable {
    fn holds(&self, id: BodyId) -> bool {
        todo!()
    }
}

impl BodyTable {
    fn iter(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        todo!()
    }

    fn keep(&mut self, body: Body) -> BodyId {
        todo!()
    }
}

impl Bodies {
    pub(crate) fn view_keyed<K: Keyed>(&self, of: K) -> Option<Viewed<'_, K::Parts>> {
        todo!()
    }

    /// Owning symbol of the body keyed by `key`, if elaborated.
    pub(crate) fn owner_of_key(&self, key: BodyKey) -> Option<fair_names::symbols::Sym> {
        todo!()
    }

    /// Opens the body of `of`, whether sound or holding errors.
    #[must_use]
    pub fn view<K: Opens>(&self, of: K) -> Option<Viewed<'_, K::Parts>> {
        todo!()
    }

    #[must_use]
    pub(crate) fn failure<K: Opens>(&self, of: K) -> Option<&Reported> {
        todo!()
    }

    /// Opens the body of `of`, failing if it holds errors.
    ///
    /// # Errors
    /// The body holds errors, with the error it is shown by.
    pub fn open<K: Opens>(&self, of: K) -> Result<Option<Opened<'_, K::Parts>>, &Reported> {
        todo!()
    }

    /// Opens the sound body of `of`, none where it is absent or holds errors.
    #[must_use]
    pub fn sound<K: Opens>(&self, of: K) -> Option<Opened<'_, K::Parts>> {
        todo!()
    }

    /// Whether a body is defined for `of`.
    #[must_use]
    pub fn defines<K: Opens>(&self, of: K) -> bool {
        todo!()
    }

    /// The callable whose elaborated body is `terms`, if any.
    #[must_use]
    pub(crate) fn callable_of_terms(&self, terms: &Terms) -> Option<Callable> {
        todo!()
    }

    pub(crate) fn gives_by_body(&self, of: Callable) -> bool {
        todo!()
    }

    pub(crate) fn frame_writes(&self, of: Callable) -> bool {
        todo!()
    }

    #[must_use]
    pub(crate) fn states(&self, answer: AnswerId) -> bool {
        todo!()
    }

    pub(crate) fn each<K: Keyed>(&self) -> impl Iterator<Item = (K, Viewed<'_, K::Parts>)> {
        todo!()
    }

    pub(crate) fn every<K: Keyed>(&self) -> impl Iterator<Item = (K, Viewed<'_, K::Parts>)> {
        todo!()
    }

    fn get(&self, id: BodyId) -> &Body {
        todo!()
    }

    fn iter(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        todo!()
    }

    fn settle_unread(
        &self,
        names: &mut Reader<'_>,
        within: &BTreeMap<NodeRef, NodeRef>,
        failed_pats: &[(NodeRef, Reported)],
    ) {
        todo!()
    }
}

fn viewed<K: Keyed>((_, body): (BodyId, &Body)) -> Option<(K, Viewed<'_, K::Parts>)> {
    todo!()
}

/// Files with every expression elaborated: the layer after [`SignedFiles`],
/// carrying its own stage ground so [`Modelled::over_std`] and
/// [`Modelled::over`] never choose the ground twice.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Elaborated {
    signed: SignedFiles,
    pub(crate) base: StageGround,
    pub(crate) vocab: Arc<Vocab>,
    bodies: Bodies,
    flows: FlowLines,
    calls: Calls,
}

/// Marker for elaborating std itself under the native role vocabulary `R`.
#[derive(Debug)]
pub struct StdLayer<R>(PhantomData<fn() -> R>);

/// Marker for elaborating a design over std.
#[derive(Debug)]
pub struct DesignLayer;

/// Std's elaborated layer, which only [`Elaborating::finish`] produces and
/// [`Modelled::over_std`] consumes, carrying the native role vocabulary `R`
/// whose claims marked its functions.
#[derive(Debug)]
pub struct StdElaborated<R>(pub(crate) Elaborated, PhantomData<fn() -> R>);

/// A design's elaborated layer, which only [`Elaborating::<DesignLayer>::finish`]
/// produces and [`Modelled::over`] consumes.
#[derive(Debug)]
pub struct DesignElaborated(pub(crate) Elaborated);

/// The std vocabulary questions elaboration asks while borrowing [`Reader`].
#[derive(Clone, Debug)]
pub struct ElabVocab(Arc<Vocab>);

impl ElabVocab {
    /// Whether `callee` is std's `send` effect.
    #[must_use]
    pub fn is_send(&self, callee: Callee) -> bool {
        todo!()
    }

    /// The computed [`Op`] that `callee` names, if it is one of std's
    /// computed functions.
    #[must_use]
    pub fn computed_op(&self, callee: Callee) -> Option<Op> {
        todo!()
    }
}

impl HasTypes for Elaborated {
    fn signed(&self) -> &SignedFiles {
        todo!()
    }
}

/// A layer that holds elaborated bodies, flows, calls and std's vocabulary.
pub(crate) trait HasTerms: HasTypes {
    fn elaborated(&self) -> &Elaborated;

    fn bodies(&self) -> &Bodies {
        todo!()
    }

    fn flow_lines(&self) -> &FlowLines {
        todo!()
    }

    fn vocab(&self) -> &Vocab {
        todo!()
    }

    fn calls(&self) -> &Calls {
        todo!()
    }
}

impl HasTerms for Elaborated {
    fn elaborated(&self) -> &Elaborated {
        todo!()
    }
}

/// Collects elaborated bodies and call edges for one layer, owning the
/// [`SignedFiles`] layer below and its stage ground.
#[derive(Debug)]
pub struct Elaborating<K> {
    signed: SignedFiles,
    base: StageGround,
    vocab: Arc<Vocab>,
    std_calls: Calls,
    bodies: Bodies,
    made: BTreeMap<Caller, Vec<(Caller, Span)>>,
    failed_pats: Vec<(NodeRef, Reported)>,
    kind: PhantomData<K>,
}

impl<R: Role> Elaborating<StdLayer<R>> {
    /// Starts elaborating std over `signed`, finding std's roles and sorting
    /// its given functions against `claims`.
    ///
    /// # Errors
    /// Std lacks a role the core reads, or an enum lacks a variant.
    pub fn std(
        signed: SignedFiles,
        claims: Claims<R>,
    ) -> Result<Elaborating<StdLayer<R>>, StdError> {
        todo!()
    }

    /// Finishes std's elaboration layer. Std has no hold or accept line, so
    /// its empty selections are dropped here.
    #[must_use]
    pub fn finish(
        self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> StdElaborated<R> {
        todo!()
    }
}

impl Elaborating<DesignLayer> {
    /// Starts elaborating a design over `signed` and `std`, sharing std's
    /// vocabulary and layering its bodies and call graph over std's.
    #[must_use]
    pub fn design<R>(signed: SignedFiles, std: &StdModel<R>) -> Elaborating<DesignLayer> {
        todo!()
    }

    /// Finishes a design's elaboration layer.
    #[must_use]
    pub fn finish(
        self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> DesignElaborated {
        todo!()
    }
}

impl<K> Elaborating<K> {
    /// The signed layer below.
    #[must_use]
    pub const fn signed(&self) -> &SignedFiles {
        todo!()
    }

    /// Opens the mutable type reader over the owned signed layer.
    pub fn reader<'a>(&'a mut self, files: &'a Files) -> Reader<'a> {
        todo!()
    }

    /// The std vocabulary questions elaboration asks.
    #[must_use]
    pub fn vocab(&self) -> ElabVocab {
        todo!()
    }

    /// Each field that already has an elaborated default value in std's layers.
    #[must_use]
    pub fn default_fields(&self) -> BTreeSet<FieldId> {
        todo!()
    }

    /// Computes pre-elaboration call reachability by name from `heads` over
    /// the owned signed layer and std's call graph.
    #[must_use]
    pub fn pre_calls(&self, heads: Vec<CallHead>) -> PreCalls {
        todo!()
    }

    /// Records failed pattern nodes whose errors cover unread names under them.
    pub fn note_failed_pats(&mut self, pats: Vec<(NodeRef, Reported)>) {
        todo!()
    }

    /// Keeps an elaborated function or definition body.
    pub fn function(&mut self, terms: Terms, parts: FnParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated refinement condition body.
    pub fn refinement(&mut self, terms: Terms, parts: CondParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated const, field default or declared value body.
    pub fn value(&mut self, terms: Terms, parts: ValueParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated rule body, classifying what its conditions read.
    pub fn rule(&mut self, terms: Terms, parts: RuleParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated effect or frame body.
    pub fn effect(&mut self, terms: Terms, parts: EffectParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated machine transition body.
    pub fn transition(&mut self, terms: Terms, parts: StepParts, scope: ScopeId) {
        todo!()
    }

    /// Keeps an elaborated attribute body.
    pub fn attribute(
        &mut self,
        terms: Terms,
        site: AttrSite,
        carrier: Carrier,
        parts: AttrParts,
        scope: ScopeId,
    ) {
        todo!()
    }

    fn finish_layer(
        mut self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> Elaborated {
        todo!()
    }

    fn keep(&mut self, terms: Terms, form: Form, scope: ScopeId) {
        todo!()
    }
}

/// Each call of `terms` of a function that reads the design being evaluated.
pub(crate) fn calls_reading_design<'t>(
    terms: &'t Terms,
    vocab: &'t Vocab,
) -> impl Iterator<Item = CallRef<'t>> {
    todo!()
}

/// The enum whose variants alone `call` can name: a `name_of` of a value of
/// one enum. None for every other call, and for a `name_of` of a node.
pub(crate) fn enum_named(call: CallRef<'_>, signed: &SignedFiles, vocab: &Vocab) -> Option<EnumId> {
    todo!()
}

/// Whether `terms` reads the design's nodes by a computed operation, or by the
/// fields of a std record that hold a node's.
pub(crate) fn reads_nodes(terms: &Terms, signed: &SignedFiles) -> bool {
    todo!()
}

fn rule_reads(terms: &Terms, rule: &RuleParts, signed: &SignedFiles, vocab: &Vocab) -> RuleReads {
    todo!()
}

fn over_declared(then: fair_terms::TermRef<'_>, signed: &SignedFiles) -> Option<RecordId> {
    todo!()
}
