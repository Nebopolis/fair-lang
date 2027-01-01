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
use fair_names::symbols::{
    AnswerId, Callable, Doer, EnumId, FieldId, FnId, Group as _, OfHolder as _, RecordId, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{
    CallRef, Callee, Op, Operation, QuantifiedType, ReadDepth, TermRef, Terms, Written,
};
use fair_types::SignedFiles;
use fair_types::fit::Coercion;
use fair_types::kind::TyId;
use fair_types::read::Reader;

use crate::HasTypes;
use crate::calls::{Caller, Calls, CallsMade, PreCalls};
use crate::circles::{Source, circles};
use crate::conditions::running_given;
use crate::flow::FlowLines;
use crate::form::reads::RuleReads;
use crate::form::shaped::Form;
use crate::form::{
    AttrParts, AttrSite, BodyKey, CondParts, EffectParts, FnParts, KeptRule, RuleParts, StepParts,
    ValueParts, Valued,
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
        BodyTable {
            list: Arena::after(below.list.next()),
            ..BodyTable::default()
        }
    }
}

impl Owns<BodyId> for BodyTable {
    fn holds(&self, id: BodyId) -> bool {
        self.list.holds(id)
    }
}

impl BodyTable {
    fn iter(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        self.list.ids().map(|id| (id, self.list.get(id)))
    }

    fn keep(&mut self, body: Body) -> BodyId {
        let key = body.key();
        let id = self.list.alloc(body);
        self.keyed.insert(key, id);
        id
    }
}

impl Bodies {
    pub(crate) fn view_keyed<K: Keyed>(&self, of: K) -> Option<Viewed<'_, K::Parts>> {
        let found = self
            .0
            .layers()
            .find_map(|layer| layer.keyed.get(&of.key()))?;
        let body = self.get(*found);
        let (_, parts) = K::opened(body)?;
        Some(Viewed::of(body, parts))
    }

    /// Owning symbol of the body keyed by `key`, if elaborated.
    pub(crate) fn owner_of_key(&self, key: BodyKey) -> Option<fair_names::symbols::Sym> {
        let found = self.0.layers().find_map(|layer| layer.keyed.get(&key))?;
        Some(self.get(*found).terms.owner())
    }

    /// Opens the body of `of`, whether sound or holding errors.
    #[must_use]
    pub fn view<K: Opens>(&self, of: K) -> Option<Viewed<'_, K::Parts>> {
        of.view_in(self)
    }

    #[must_use]
    pub(crate) fn failure<K: Opens>(&self, of: K) -> Option<&Reported> {
        self.view(of)?.opened().err()
    }

    /// Opens the body of `of`, failing if it holds errors.
    ///
    /// # Errors
    /// The body holds errors, with the error it is shown by.
    pub fn open<K: Opens>(&self, of: K) -> Result<Option<Opened<'_, K::Parts>>, &Reported> {
        self.view(of).map(|viewed| viewed.opened()).transpose()
    }

    /// Opens the sound body of `of`, none where it is absent or holds errors.
    #[must_use]
    pub fn sound<K: Opens>(&self, of: K) -> Option<Opened<'_, K::Parts>> {
        self.open(of).ok().flatten()
    }

    /// Whether a body is defined for `of`.
    #[must_use]
    pub fn defines<K: Opens>(&self, of: K) -> bool {
        self.view(of).is_some()
    }

    /// The callable whose elaborated body is `terms`, if any.
    #[must_use]
    pub(crate) fn callable_of_terms(&self, terms: &Terms) -> Option<Callable> {
        let callable = Callable::of(terms.owner())?;
        let viewed = self.view(callable)?;
        std::ptr::eq(viewed.built(), terms).then_some(callable)
    }

    pub(crate) fn gives_by_body(&self, of: Callable) -> bool {
        self.frame_writes(of) || self.defines(of)
    }

    pub(crate) fn frame_writes(&self, of: Callable) -> bool {
        let frame = match of {
            Callable::Answer(answer) => Doer::Answer(answer),
            Callable::Method(method) => Doer::Method(method),
            Callable::Fn(_) => return false,
        };
        (self.view(frame)).is_some_and(|frame| !frame.parts().writes.is_empty())
    }

    #[must_use]
    pub(crate) fn states(&self, answer: AnswerId) -> bool {
        self.defines(Callable::Answer(answer)) || self.view(Doer::Answer(answer)).is_some()
    }

    pub(crate) fn each<K: Keyed>(&self) -> impl Iterator<Item = (K, Viewed<'_, K::Parts>)> {
        self.iter().filter_map(viewed)
    }

    pub(crate) fn every<K: Keyed>(&self) -> impl Iterator<Item = (K, Viewed<'_, K::Parts>)> {
        self.every_body().filter_map(viewed)
    }

    /// The terms of each body, std's too.
    pub(crate) fn every_terms(&self) -> impl Iterator<Item = &Terms> {
        self.every_body().map(|(_, body)| &body.terms)
    }

    fn every_body(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        let layers: Vec<&BodyTable> = self.0.layers().collect();
        layers.into_iter().rev().flat_map(BodyTable::iter)
    }

    fn get(&self, id: BodyId) -> &Body {
        self.0.holding(id).list.get(id)
    }

    fn iter(&self) -> impl Iterator<Item = (BodyId, &Body)> {
        let kept: Vec<&BodyTable> = self.0.kept().collect();
        kept.into_iter().rev().flat_map(BodyTable::iter)
    }

    /// Fails each const, default and declared value of the layer that comes
    /// back to itself, so nothing reads it.
    fn fail_circles(&mut self, calls: &Calls, signed: &SignedFiles, vocab: &Vocab) {
        let keys = self.0.own().keyed.keys();
        let values: Vec<Valued> = keys.filter_map(|key| key.as_value()).collect();
        let source = Source {
            bodies: self,
            signed,
            vocab,
            running_given: &running_given(self, calls, signed, vocab),
        };
        for (of, why) in circles(&values, source) {
            let own = self.0.own_mut();
            if let Some(&id) = own.keyed.get(&of.key()) {
                own.list.get_mut(id).terms.fails(why);
            }
        }
    }

    fn settle_unread(
        &self,
        names: &mut Reader<'_>,
        within: &BTreeMap<NodeRef, NodeRef>,
        failed_pats: &[(NodeRef, Reported)],
    ) {
        let left: Vec<NodeRef> = names.layer().names().unsettled().collect();
        if left.is_empty() {
            return;
        }
        let mut read: BTreeMap<NodeRef, Option<&Reported>> = BTreeMap::new();
        for (at, why) in failed_pats {
            read.insert(*at, Some(why));
        }
        for (_, body) in self.iter() {
            if body.terms.error().is_none() {
                continue;
            }
            for (at, failed) in body.terms.all_term_nodes() {
                let slot = read.entry(at).or_default();
                *slot = slot.or(failed);
            }
        }
        for node in left {
            let mut around = within.get(&node);
            let why = loop {
                match around.map(|at| (at, read.get(at))) {
                    Some((_, Some(failed))) => break failed.cloned(),
                    Some((at, None)) => around = within.get(at),
                    None => break None,
                }
            };
            if let Some(why) = why {
                names.rests_on(node, why);
            }
        }
    }
}

fn viewed<K: Keyed>((_, body): (BodyId, &Body)) -> Option<(K, Viewed<'_, K::Parts>)> {
    let (key, parts) = K::opened(body)?;
    Some((key, Viewed::of(body, parts)))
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
        callee.effect() == Some(self.0.send)
    }

    /// std's function that gives the one member of a set.
    #[must_use]
    pub fn the_one(&self) -> FnId {
        self.0.the_one
    }

    /// The computed [`Op`] that `callee` names, if it is one of std's
    /// computed functions.
    #[must_use]
    pub fn computed_op(&self, callee: Callee) -> Option<Op> {
        callee.fn_id().and_then(|of| self.0.ops.role(of.symbol()))
    }
}

impl HasTypes for Elaborated {
    fn signed(&self) -> &SignedFiles {
        &self.signed
    }
}

/// A layer that holds elaborated bodies, flows, calls and std's vocabulary.
pub(crate) trait HasTerms: HasTypes {
    fn elaborated(&self) -> &Elaborated;

    fn bodies(&self) -> &Bodies {
        &self.elaborated().bodies
    }

    fn flow_lines(&self) -> &FlowLines {
        &self.elaborated().flows
    }

    fn vocab(&self) -> &Vocab {
        &self.elaborated().vocab
    }

    fn calls(&self) -> &Calls {
        &self.elaborated().calls
    }

    /// The condition of each type that `said` names, and of each that those name. It passes
    /// over the types in `read`, and adds each it reads to them.
    fn conditions_named(&self, said: TermRef<'_>, read: &mut BTreeSet<TyId>) -> Vec<TermRef<'_>> {
        self.conditions_of(said.types_named(), read)
    }

    /// The condition of each of `types`, and of each that those name. It passes over the types
    /// in `read`, and adds each it reads to them.
    fn conditions_of(&self, mut types: Vec<TyId>, read: &mut BTreeSet<TyId>) -> Vec<TermRef<'_>> {
        let mut conditions = Vec::new();
        while let Some(ty) = types.pop() {
            if !read.insert(ty) {
                continue;
            }
            for asked in self.signed().asks(ty) {
                if let Some(condition) = self.bodies().sound(asked.refine) {
                    types.extend(condition.root().types_named());
                    conditions.push(condition.root());
                }
            }
        }
        conditions
    }
}

impl HasTerms for Elaborated {
    fn elaborated(&self) -> &Elaborated {
        self
    }
}

#[cfg(feature = "fixture")]
impl Modelled {
    /// All that elaboration gives of the design's own files, as text: each
    /// declaration, what it holds and states, each body and each flow line.
    /// It says no place in a file, and nothing that is kept by such a place.
    #[must_use]
    pub fn elaborated_shown(&self) -> String {
        let signed = self.signed();
        let names = signed.names();
        unplaced(&format!(
            "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            names.symbols(),
            names.scopes(),
            names.layouts(),
            signed.types(),
            signed.shapes(),
            signed.sigs(),
            self.bodies(),
            self.flow_lines(),
        ))
    }
}

/// `text`, which `Debug` wrote, without the places in a file it says and the
/// tables that are kept by such a place.
#[cfg(feature = "fixture")]
fn unplaced(text: &str) -> String {
    const PLACED: [&str; 3] = ["NodeId {", "Span {", "SettledLayer {"];
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = PLACED.iter().filter_map(|placed| rest.find(placed)).min() {
        let (before, placed) = rest.split_at(at);
        out.push_str(before);
        let mut open = 0_usize;
        let end = placed.char_indices().find_map(|(nth, mark)| {
            match mark {
                '{' => open = open.saturating_add(1),
                '}' => open = open.saturating_sub(1),
                _ => return None,
            }
            (open == 0).then_some(nth.saturating_add(1))
        });
        rest = end.and_then(|end| placed.get(end..)).unwrap_or_default();
    }
    out.push_str(rest);
    out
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
    made: CallsMade,
    /// Of `made`, the calls of the bodies of functions and definitions.
    giving: CallsMade,
    failed_pats: Vec<(NodeRef, Reported)>,
    /// Variant ids named as `ends` or `cuts` by any `via lifespan` attribute in std or this layer.
    lifespan_events: BTreeSet<VariantId>,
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
        let vocab = Arc::new(Vocab::find(signed.names(), claims)?);
        let base: StageGround = TableBase::ground();
        Ok(Elaborating {
            signed: signed.on(),
            std_calls: Calls::start(&base, |std: &Modelled| std.calls()),
            bodies: Bodies::start(&base, |std: &Modelled| std.bodies()),
            base,
            vocab,
            made: BTreeMap::new(),
            giving: BTreeMap::new(),
            failed_pats: Vec::new(),
            lifespan_events: BTreeSet::new(),
            kind: PhantomData,
        })
    }

    /// Finishes std's elaboration layer. Std has no hold or accept line, so
    /// its empty selections are dropped here.
    #[must_use]
    pub fn finish(
        self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> StdElaborated<R> {
        let elaborated = self.finish_layer(within, unread);
        StdElaborated(elaborated, PhantomData)
    }
}

impl Elaborating<DesignLayer> {
    /// Starts elaborating a design over `signed` and `std`, sharing std's
    /// vocabulary and layering its bodies and call graph over std's.
    #[must_use]
    pub fn design<R>(signed: SignedFiles, std: &StdModel<R>) -> Elaborating<DesignLayer> {
        let base: StageGround = TableBase::of(Arc::clone(&std.0));
        let vocab = Arc::clone(&std.0.elaborated().vocab);
        let bodies = Bodies::start(&base, |std: &Modelled| std.bodies());
        let mut lifespan_events = BTreeSet::new();
        for (_, viewed) in bodies.every::<AttrSite>() {
            if let Ok(opened) = viewed.opened()
                && let Some((ends, cuts)) =
                    lifespan_attr_events(opened.terms, opened.parts, &signed, &vocab)
            {
                lifespan_events.insert(ends);
                lifespan_events.extend(cuts);
            }
        }
        Elaborating {
            signed: signed.on(),
            std_calls: Calls::start(&base, |std: &Modelled| std.calls()),
            bodies,
            base,
            vocab,
            made: BTreeMap::new(),
            giving: BTreeMap::new(),
            failed_pats: Vec::new(),
            lifespan_events,
            kind: PhantomData,
        }
    }

    /// Finishes a design's elaboration layer.
    #[must_use]
    pub fn finish(
        self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> DesignElaborated {
        DesignElaborated(self.finish_layer(within, unread))
    }
}

impl<K> Elaborating<K> {
    /// The signed layer below.
    #[must_use]
    pub const fn signed(&self) -> &SignedFiles {
        &self.signed
    }

    /// Opens the mutable type reader over the owned signed layer.
    pub fn reader<'a>(&'a mut self, files: &'a Files) -> Reader<'a> {
        self.signed.reader(files)
    }

    /// The std vocabulary questions elaboration asks.
    #[must_use]
    pub fn vocab(&self) -> ElabVocab {
        ElabVocab(Arc::clone(&self.vocab))
    }

    /// Each field that already has an elaborated default value in std's layers.
    #[must_use]
    pub fn default_fields(&self) -> BTreeSet<FieldId> {
        let kept = self.bodies.0.layers().flat_map(|layer| layer.keyed.keys());
        kept.filter_map(|key| key.as_value()?.default_of())
            .collect()
    }

    /// Computes pre-elaboration call reachability by name from `heads` over
    /// the owned signed layer and std's call graph.
    #[must_use]
    pub fn pre_calls(&self, heads: Vec<CallHead>) -> PreCalls {
        let files = self.signed.names().files();
        let named = Calls::named(files, &self.signed, heads, self.std_calls.clone());
        PreCalls::of(&named)
    }

    /// Records failed pattern nodes whose errors cover unread names under them.
    pub fn note_failed_pats(&mut self, pats: Vec<(NodeRef, Reported)>) {
        self.failed_pats.extend(pats);
    }

    /// Keeps an elaborated function or definition body.
    pub fn function(&mut self, terms: Terms, parts: FnParts, scope: ScopeId) {
        self.keep(terms, Form::Function(parts), scope);
    }

    /// Keeps an elaborated refinement condition body.
    pub fn refinement(&mut self, terms: Terms, parts: CondParts, scope: ScopeId) {
        self.keep(terms, Form::Refinement(parts), scope);
    }

    /// Keeps an elaborated const, field default or declared value body.
    pub fn value(&mut self, terms: Terms, parts: ValueParts, scope: ScopeId) {
        self.keep(terms, Form::Value(parts), scope);
    }

    /// Keeps an elaborated rule body, classifying what its conditions read.
    pub fn rule(&mut self, terms: Terms, parts: RuleParts, scope: ScopeId) {
        let reads = rule_reads(&terms, &parts, &self.signed, &self.vocab);
        let depth = rule_depth(&terms, &parts, &self.vocab);
        self.keep(
            terms,
            Form::Rule(KeptRule {
                parts,
                reads,
                depth,
            }),
            scope,
        );
    }

    /// Keeps an elaborated effect or frame body.
    pub fn effect(&mut self, terms: Terms, parts: EffectParts, scope: ScopeId) {
        self.keep(terms, Form::Effect(parts), scope);
    }

    /// Keeps an elaborated machine transition body.
    pub fn transition(&mut self, terms: Terms, parts: StepParts, scope: ScopeId) {
        self.keep(terms, Form::Transition(parts), scope);
    }

    /// Variant ids named as `ends` or `cuts` by any elaborated `via lifespan`
    /// attribute in std or this layer so far.
    #[must_use]
    pub const fn lifespan_events(&self) -> &BTreeSet<VariantId> {
        &self.lifespan_events
    }

    /// Keeps an elaborated attribute body.
    pub fn attribute(&mut self, terms: Terms, site: AttrSite, parts: AttrParts, scope: ScopeId) {
        if terms.error().is_none()
            && let Some((ends, cuts)) =
                lifespan_attr_events(&terms, &parts, &self.signed, &self.vocab)
        {
            self.lifespan_events.insert(ends);
            self.lifespan_events.extend(cuts);
        }
        self.keep(terms, Form::Attribute(site, parts), scope);
    }

    fn finish_layer(
        mut self,
        within: &BTreeMap<NodeRef, NodeRef>,
        unread: Vec<(NodeRef, Reported)>,
    ) -> Elaborated {
        self.failed_pats.extend(unread);
        let files = self.signed.names().files().clone();
        let flows = {
            let mut reader = self.signed.reader(&files);
            self.bodies
                .settle_unread(&mut reader, within, &self.failed_pats);
            reader.fault_left();
            FlowLines::of(&reader)
        };
        let calls = Calls::typed(self.std_calls, (self.made, self.giving), &self.signed);
        self.bodies.fail_circles(&calls, &self.signed, &self.vocab);
        Elaborated {
            signed: self.signed,
            base: self.base,
            vocab: self.vocab,
            bodies: self.bodies,
            flows,
            calls,
        }
    }

    fn keep(&mut self, terms: Terms, form: Form, scope: ScopeId) {
        let names = self.signed.names();
        if let Some(from) = names.scopes().enclosing::<Caller>(scope) {
            let files = names.files();
            let edges = terms.calls_written().filter_map(|(callee, at)| {
                let to = Caller::called(callee)?;
                Some((to, files.span(at)))
            });
            let edges: Vec<(Caller, Span)> = edges.collect();
            if matches!(form, Form::Function(_)) {
                let giving = self.giving.entry(from).or_default();
                giving.extend(edges.iter().copied());
            }
            self.made.entry(from).or_default().extend(edges);
        }
        self.bodies.0.own_mut().keep(Body { terms, form });
    }
}

/// Each call of `terms` of a function that reads the design being evaluated.
pub(crate) fn calls_reading_design<'t>(
    terms: &'t Terms,
    vocab: &'t Vocab,
) -> impl Iterator<Item = CallRef<'t>> {
    terms.calls().filter(|call| {
        let function = call.callee.fn_id();
        function.is_some_and(|function| vocab.reads_design(function))
    })
}

/// The enum whose variants alone `call` can name: a `name_of` of a value of
/// one enum. None for every other call, and for a `name_of` of a node.
pub(crate) fn enum_named(call: CallRef<'_>, signed: &SignedFiles, vocab: &Vocab) -> Option<EnumId> {
    let given = vocab.given_fn(call.callee.fn_id()?);
    if !matches!(given, Some(GivenFn::Model(ModelFn::NameOf))) {
        return None;
    }
    let named = call.args().next()?;
    let of = match named.form() {
        fair_terms::Form::Op(Operation::Coerce(Coercion::Variant(_), of)) => of,
        _ => named,
    };
    let heads = signed.types().ty(of.ty()).head_syms();
    heads.into_iter().find_map(EnumId::of)
}

/// Whether `function` is std's `declared`, which gives the declared values of the type it is
/// given.
pub(crate) fn gives_declared(function: FnId, vocab: &Vocab) -> bool {
    let given = vocab.given_fn(function);
    matches!(given, Some(GivenFn::Model(ModelFn::Declared)))
}

/// The type whose declared values alone `call` can give: a `declared` of a
/// type written. None for every other call.
pub(crate) fn declared_type(call: CallRef<'_>, vocab: &Vocab) -> Option<TyId> {
    if !gives_declared(call.callee.fn_id()?, vocab) {
        return None;
    }
    match call.args().next()?.form() {
        fair_terms::Form::Known(Written::Type(ty)) => Some(ty),
        _ => None,
    }
}

/// Whether `terms` reads the design's nodes by a computed operation, or by the
/// fields of a std record that hold a node's.
pub(crate) fn reads_nodes(terms: &Terms, signed: &SignedFiles) -> bool {
    terms.computed_ops().any(Op::reads_design)
        || terms
            .fields_read()
            .any(|field| signed.roles().node_role(field).is_some())
        || terms
            .types_written()
            .any(|ty| signed.types().ty(ty).asks_kinds())
}

fn rule_reads(terms: &Terms, rule: &RuleParts, signed: &SignedFiles, vocab: &Vocab) -> RuleReads {
    let mut calls = calls_reading_design(terms, vocab);
    // The name of a value of an enum is a value, and so is a declared value.
    let reflects = calls.any(|call| {
        enum_named(call, signed, vocab).is_none() && declared_type(call, vocab).is_none()
    }) || reads_nodes(terms, signed);
    if rule.when.is_none()
        && rule.on.is_empty()
        && rule.stands.in_design()
        && over_declared(terms.term(rule.then), signed, vocab).is_some()
    {
        RuleReads::Declared
    } else if reflects {
        RuleReads::Model
    } else {
        RuleReads::Values
    }
}

/// How much of a run `rule` reads: a call of `last` or `since` reads across a
/// run, just as temporal operators do.
fn rule_depth(terms: &Terms, rule: &RuleParts, vocab: &Vocab) -> ReadDepth {
    let calls_history = terms.calls().any(|call| {
        call.callee
            .fn_id()
            .is_some_and(|fn_id| matches!(vocab.given_fn(fn_id), Some(GivenFn::History(_))))
    });
    if calls_history {
        return ReadDepth::Run;
    }
    let each = rule.when.into_iter().chain([rule.then]);
    each.map(|id| terms.term(id).extent())
        .max()
        .unwrap_or(ReadDepth::State)
}

/// Extracts `(ends, cuts)` variant ids from a `via lifespan` attribute body,
/// reading `cuts` as optional (`none` when omitted or written `none`).
pub(crate) fn lifespan_attr_events(
    terms: &Terms,
    parts: &AttrParts,
    signed: &SignedFiles,
    vocab: &Vocab,
) -> Option<(VariantId, Option<VariantId>)> {
    let of = parts.of()?;
    if of.record != vocab.lifespan.record {
        return None;
    }
    let field_val = |field: FieldId| -> Option<fair_value::Value> {
        let (_, term) = of.given.iter().find(|(id, _)| *id == field)?;
        terms
            .term(*term)
            .written(signed.names(), signed)?
            .into_whole()
            .ok()
    };
    let as_variant = |val: fair_value::Value| -> Option<VariantId> {
        let fair_value::Value::Node(holder) = val else {
            return None;
        };
        fair_names::symbols::Sym::of_holder(holder).and_then(VariantId::of)
    };
    let ends = as_variant(field_val(vocab.lifespan.ends)?)?;
    let cuts = match field_val(vocab.lifespan.cuts) {
        None | Some(fair_value::Value::None) => None,
        Some(val) => Some(as_variant(val)?),
    };
    Some((ends, cuts))
}

/// The head of `then` over the declared values of an unrefined record type,
/// with the record, where it reads no step and no run.
pub(crate) fn over_declared<'b>(
    then: TermRef<'b>,
    signed: &SignedFiles,
    vocab: &Vocab,
) -> Option<(RecordId, QuantifiedType<'b>)> {
    if !then.body().reads_state_only() {
        return None;
    }
    let head = then.quantified_members(|of| declared_type(of.as_call()?, vocab))?;
    let types = signed.types();
    let record = types.ty(head.ty).laid_out_by()?;
    (types.unrefined(head.ty) == head.ty).then_some((record, head))
}
