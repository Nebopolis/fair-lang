//! Handles into a finished [`Terms`]: [`TermRef`], [`PatRef`], [`PlaceRef`],
//! [`LocalRef`], [`CallRef`], [`Reads`], and [`Owed`], with their structural
//! answers.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::sync::Arc;

use fair_base::{Name, Parts};
use fair_lang_base::{Arena, Diagnosed, Diags, Leaf, MapAll as _, MapVar, Rational, Reported};
use fair_names::layer::DeclaredFiles;
use fair_names::symbols::forms::{FormLocal, StatePlace};
use fair_names::symbols::{
    Callable, ConstId, FieldId, FnId, Group as _, Holder, ParamId, Sym, Symbols, ValueId, VariantId,
};
use fair_syntax::NodeRef;
use fair_types::SignedFiles;
use fair_types::asks::Ask;
use fair_types::fit::Coercion;
use fair_types::kind::{LaterPart, NoVar, TyForm, TyId, Types};
use fair_types::ways::MayBe;
use fair_value::{Interim, Value};

use crate::build::LocalMeta;
use crate::called::Callee;
use crate::forms::{
    Arose, Atom, Binder, Constructed, Domain, Fact, FieldSource, Form, HoleLimit, Kept,
    LocalBinding, LocalId, LocalRoot, MemberIn, Operation, Pat, PatId, Place, PlaceRoot, TermId,
    Test, Undecided, Version, Viewed, Written, conjuncts_of, equated_of, refers_of,
};
use crate::ops::{Binding, Logic, Modal, SetMade, TemporalOp};
use crate::{Op, ReadDepth};

mod lookup;
pub use lookup::{LookupCall, LookupKey};

impl crate::Arm<Viewed<'_>> {
    /// Whether no value both arms take: at some subject they test different variants, truths or
    /// list lengths.
    #[must_use]
    pub fn disjoint(&self, other: &Self) -> bool {
        todo!()
    }
}

/// A call visited in one body walk: the call, whether a step makes it, and
/// any enclosing collection term whose quantifier keeps it from being made per member.
type WrittenCall<'b> = (CallRef<'b>, bool, Option<TermRef<'b>>);

/// One kept term in [`Terms`].
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct KeptTerm {
    pub(crate) kind: Form<Kept>,
    pub(crate) ty: TyId,
    pub(crate) at: NodeRef,
}

/// One kept pattern in [`Terms`].
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct KeptPat {
    pub(crate) kind: Pat<Kept>,
    pub(crate) at: NodeRef,
}

/// One kept local in [`Terms`].
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct KeptLocal {
    pub(crate) meta: LocalMeta,
    pub(crate) ty: TyId,
}

/// One kept obligation in [`Terms`].
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Obligation {
    pub(crate) value: TermId,
    pub(crate) ask: Ask,
    pub(crate) facts: Box<[Fact<Kept>]>,
    pub(crate) arose: Arose,
}

/// Whether a body's terms and patterns are sound.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum BodyState {
    /// No term and no pattern is an error.
    Sound,
    /// It holds these errors, non-empty.
    Failed(Errors),
}

impl BodyState {
    pub(crate) fn of(errors: Vec<Reported>) -> BodyState {
        todo!()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Errors(Box<[Reported]>);

/// Mapper that views [`Kept`] positions as handle references over `&'b Terms`.
#[derive(Debug)]
pub(crate) struct ViewingTerms<'b>(pub(crate) &'b Terms);

impl fair_core_ids::MapStageId<fair_types::kind::Types, TyForm> for ViewingTerms<'_> {
    type ToC = fair_types::kind::Types;
    type ToK = TyForm;
    type Err = Infallible;

    fn id(&mut self, id: TyId) -> Result<TyId, Infallible> {
        todo!()
    }
}

impl MapVar<NoVar, NoVar> for ViewingTerms<'_> {
    type Err = Infallible;

    fn var(&mut self, var: &NoVar) -> Result<NoVar, Infallible> {
        todo!()
    }
}

/// Direct dependencies of a pure, total, single-state body.
#[derive(Clone, Debug, Default)]
pub struct PureBodyDeps {
    /// Direct `fn` callees named in this body.
    pub fns: Vec<FnId>,
    /// Direct `const` and declared `value` atoms named in this body.
    pub atoms: Vec<Atom>,
    /// Record or variant fields whose default body this body constructs.
    pub defaults: Vec<FieldId>,
}

/// One body's kept terms, locals, patterns and obligations.
#[derive(Clone, Debug, Diagnosed)]
#[non_exhaustive]
pub struct Terms {
    pub(crate) owner: Sym,
    pub(crate) arena: Arena<KeptTerm>,
    pub(crate) pats: Arena<KeptPat>,
    pub(crate) locals: Arena<KeptLocal>,
    pub(crate) roots: Box<[TermId]>,
    pub(crate) meets: Vec<Obligation>,
    pub(crate) state: BodyState,
}

impl Terms {
    /// The declaration whose line writes the body.
    #[must_use]
    pub const fn owner(&self) -> Sym {
        todo!()
    }

    /// Each obligation the body's values owe, in order.
    pub fn owed(&self) -> impl Iterator<Item = Owed<'_>> {
        todo!()
    }

    /// The error the body is shown by, none where the body is sound.
    #[must_use]
    pub fn error(&self) -> Option<&Reported> {
        todo!()
    }

    /// Each `const` symbol referenced by any term in this body (including pattern value tests).
    pub fn const_refs(&self) -> impl Iterator<Item = ConstId> + '_ {
        todo!()
    }

    /// Collects direct `fn`, `const`/`value`, and default-field dependencies of a
    /// sound, pure, single-state body. Returns `None` if the body holds an error
    /// or any term that reads state, primed places, step results, temporal runs,
    /// non-`fn` calls (ops, methods, answers, effects), or undecided choices/holes.
    #[must_use]
    pub fn pure_deps(&self) -> Option<PureBodyDeps> {
        todo!()
    }

    /// Each root expression of the body, in the order written.
    pub fn roots(&self) -> impl Iterator<Item = TermRef<'_>> + '_ {
        todo!()
    }

    /// The written node and error of each term under the body's roots,
    /// stopping at each error term. Lowered `≠` and `∉` place a synthetic
    /// `Not` wrapper at the same node as its operand, which is skipped so each
    /// written comparison counts once.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeRef, Option<&Reported>)> + '_ {
        todo!()
    }

    /// Every allocated term's node and error, including subterms carried under
    /// an error term, for settling unread names.
    pub fn all_term_nodes(&self) -> impl Iterator<Item = (NodeRef, Option<&Reported>)> + '_ {
        todo!()
    }

    /// The term `id` of the body.
    #[must_use]
    pub const fn term(&self, id: TermId) -> TermRef<'_> {
        todo!()
    }

    /// The pattern `id` of the body.
    #[must_use]
    pub const fn pat(&self, id: PatId) -> PatRef<'_> {
        todo!()
    }

    /// The local `id` of the body.
    #[must_use]
    pub const fn local(&self, id: LocalId) -> LocalRef<'_> {
        todo!()
    }

    /// Each local of the body.
    pub fn locals(&self) -> impl Iterator<Item = LocalRef<'_>> + '_ {
        todo!()
    }

    /// The local the form binds as `form`, where the body has one.
    #[must_use]
    pub fn form_local(&self, form: FormLocal) -> Option<LocalRef<'_>> {
        todo!()
    }

    /// Every direct `Form::Call` in the body, those under an error term too.
    pub fn calls(&self) -> impl Iterator<Item = CallRef<'_>> + '_ {
        todo!()
    }

    /// Every direct `Form::Call` in the body, with the node it was written at.
    pub fn calls_written(&self) -> impl Iterator<Item = (Callee, NodeRef)> + '_ {
        todo!()
    }

    /// Every type ranged over by a binder (`∀`, `∃`, `each`, `count`, `min`, `max`) in the body.
    pub fn domain_types(&self) -> impl Iterator<Item = TyId> + '_ {
        todo!()
    }

    /// Every direct `Form::Computed` operation in the body.
    pub fn computed_ops(&self) -> impl Iterator<Item = crate::Op> + '_ {
        todo!()
    }

    /// Every field a term in the body reads directly.
    pub fn fields_read(&self) -> impl Iterator<Item = FieldId> + '_ {
        todo!()
    }

    /// Whether every term in the body reads one state alone.
    #[must_use]
    pub fn reads_state_only(&self) -> bool {
        todo!()
    }
}

/// One obligation a body's values owe, with the body's terms.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Owed<'b> {
    terms: &'b Terms,
    /// The term of the body that the value is.
    pub value: TermRef<'b>,
    /// What is asked: the refinement and the path to the part asked of.
    pub ask: &'b Ask,
    /// The place that asks.
    pub arose: &'b Arose,
    obligation: &'b Obligation,
}

impl PartialEq for Owed<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for Owed<'_> {}

impl std::hash::Hash for Owed<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        todo!()
    }
}

impl std::fmt::Debug for Owed<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<'b> Owed<'b> {
    /// What holds where the value stands, outermost first, viewed as handles.
    #[must_use]
    pub fn facts(self) -> Vec<Fact<Viewed<'b>>> {
        todo!()
    }

    /// Each condition `Fact::Holds` states holds directly where the value stands.
    pub fn held_terms(self) -> impl Iterator<Item = TermRef<'b>> + use<'b> {
        todo!()
    }
}

/// A term where it is read: the one thing a stage after elaboration holds.
#[derive(Clone, Copy, Debug)]
pub struct TermRef<'b> {
    pub(crate) body: &'b Terms,
    pub(crate) id: TermId,
}

impl PartialEq for TermRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for TermRef<'_> {}

impl Diagnosed for TermRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl LaterPart for TermRef<'_> {}

impl<'b> Parts<TermRef<'b>> for TermRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(TermRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<LocalRef<'b>> for TermRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(LocalRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<PatRef<'b>> for TermRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(PatRef<'b>)) {
        todo!()
    }
}

/// A pattern of a body, where it is read.
#[derive(Clone, Copy, Debug)]
pub struct PatRef<'b> {
    pub(crate) terms: &'b Terms,
    pub(crate) id: PatId,
}

impl PartialEq for PatRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for PatRef<'_> {}

impl Diagnosed for PatRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl LaterPart for PatRef<'_> {}

impl<'b> Parts<PatRef<'b>> for PatRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(PatRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<TermRef<'b>> for PatRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(TermRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<LocalRef<'b>> for PatRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(LocalRef<'b>)) {
        todo!()
    }
}

/// A local of a body, where it is read.
#[derive(Clone, Copy, Debug)]
pub struct LocalRef<'b> {
    pub(crate) id: LocalId,
    pub(crate) terms: &'b Terms,
}

impl PartialEq for LocalRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for LocalRef<'_> {}

impl Diagnosed for LocalRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl LaterPart for LocalRef<'_> {}

impl<'b> Parts<LocalRef<'b>> for LocalRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(LocalRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<TermRef<'b>> for LocalRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(TermRef<'b>)) {
        todo!()
    }
}

impl<'b> Parts<PatRef<'b>> for LocalRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(PatRef<'b>)) {
        todo!()
    }
}

impl<'b> LocalRef<'b> {
    /// Its written name.
    #[must_use]
    pub fn name(self) -> &'b Name {
        todo!()
    }

    /// Where it was written.
    #[must_use]
    pub fn at(self) -> NodeRef {
        todo!()
    }

    /// Its kept type.
    #[must_use]
    pub fn ty(self) -> TyId {
        todo!()
    }

    /// The symbol of the declaration or local it binds.
    #[must_use]
    pub fn symbol(self) -> Sym {
        todo!()
    }

    /// Whether it stands for the instance a machine runs over.
    #[must_use]
    pub fn binds_instance(self) -> bool {
        todo!()
    }
}

impl<'b> PatRef<'b> {
    /// Its viewed form.
    #[must_use]
    pub fn form(self) -> Pat<Viewed<'b>> {
        todo!()
    }

    /// The node it was read from.
    #[must_use]
    pub fn at(self) -> NodeRef {
        todo!()
    }

    /// Each local it binds, in the order it is written.
    #[must_use]
    pub fn binds(self) -> Vec<LocalRef<'b>> {
        todo!()
    }

    /// Raw kept pattern form.
    fn raw(self) -> &'b Pat<Kept> {
        todo!()
    }

    /// Whether the pattern can fail on a value of its type.
    ///
    /// # Errors
    /// The pattern, or a pattern under it, is an error.
    pub fn refutable(self) -> Result<bool, Reported> {
        todo!()
    }

    fn any_refutable(self, fields: &[(FieldId, PatId)]) -> Result<bool, Reported> {
        todo!()
    }

    /// Which variants of `events` an event pattern takes, and whether it can
    /// fail on one of them.
    ///
    /// # Errors
    /// The pattern, or a pattern under it, is an error.
    pub fn takes_events(
        self,
        (types, symbols): (&Types, &Symbols),
        events: &[VariantId],
    ) -> Result<(Vec<VariantId>, bool), Reported> {
        todo!()
    }
}

/// Where a place reaches beyond the body that binds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rooted {
    /// A state place: a var, an instance or the store.
    Held(StatePlace),
    /// The instance a machine runs over.
    Instance,
    /// A parameter of the routine.
    Param(ParamId),
    /// `this`, the value that answers an op.
    Answering,
    /// The `0`-based input parameter an op takes.
    Input(usize),
}

/// A place a term reads, before or after the step, with the body's terms.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PlaceRef<'b> {
    /// The node of the read or prime.
    pub at: NodeRef,
    terms: &'b Terms,
    path: Place<Kept>,
}

impl<'b> PlaceRef<'b> {
    /// Whether it reads its root whole, through no field.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        todo!()
    }

    /// Its viewed [`Place`].
    #[must_use]
    pub fn viewed(&self) -> Place<Viewed<'b>> {
        todo!()
    }

    /// Where the place is rooted beyond the body, with the fields read of it;
    /// none where its local is bound inside the body alone.
    #[must_use]
    pub fn rooted(&self) -> Option<(Rooted, &[FieldId])> {
        todo!()
    }
}

/// A call term of a body, where it is read.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct CallRef<'b> {
    /// The call's term.
    pub term: TermRef<'b>,
    /// What it calls.
    pub callee: Callee,
    args: &'b [TermId],
}

impl<'b> CallRef<'b> {
    /// Its argument terms, in order.
    pub fn args(self) -> impl ExactSizeIterator<Item = TermRef<'b>> + use<'b> {
        todo!()
    }
}

/// Why a term's own read reaches every place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Leaf)]
pub enum ReadsAll {
    /// A call of an effect or an op read as a value.
    Made(Callee),
    /// An operator over the states of a run, at this node.
    Temporal(NodeRef),
    /// An error in the body.
    Failed,
}

/// What one term reads directly before following its calls.
#[derive(Debug)]
pub struct Reads<'b> {
    /// Each place read directly (before or after the step).
    pub places: Vec<PlaceRef<'b>>,
    /// Each non-step call reached before any place.
    pub calls: Vec<CallRef<'b>>,
    /// Each place primed anywhere under the term.
    pub after: Vec<PlaceRef<'b>>,
    /// Why the term itself reaches every place, where it does.
    pub all: Option<ReadsAll>,
}

/// The head of a law trigger term.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LawHead {
    /// `a × b`.
    Product,
    /// `a / b`.
    Quotient,
    /// `a ∪ b`, `a ∩ b` or `a ∖ b`.
    Set(SetMade),
    /// `a ++ b`.
    Concat,
    /// A call of the function or definition.
    Call(Callable),
    /// A call of a computed operation.
    Computed(Op),
}

/// What a rule claims over a run.
#[derive(Clone, Copy, Debug)]
pub enum RunClaim<'b> {
    /// `◇≤ bound · target`: the target holds within the bound.
    Within {
        /// The duration.
        bound: TermRef<'b>,
        /// What holds within it.
        target: TermRef<'b>,
    },
    /// `□ P`: in every state.
    Always(TermRef<'b>),
    /// `◇ P`: in some later state.
    Eventually(TermRef<'b>),
    /// `once P`: in some earlier state.
    Once(TermRef<'b>),
}

/// The place `term` reads before the step, where it is a local or a state place
/// and the fields read of it, peeling coercions and narrowings.
pub(crate) fn place_of<'k, V: Version + 'k>(
    term: V::Term,
    kind: impl Fn(V::Term) -> &'k Form<V>,
) -> Option<Place<V>> {
    todo!()
}

/// The most integers of a range of known ends a binder expands member by member.
const MOST_RANGE_INSTANCES: usize = 64;

/// What a caller knows about a binder's domain when asking whether it expands
/// member by member.
#[derive(Clone, Copy, Debug)]
pub enum KnownDomain<'a> {
    /// A set literal written out (`{a, b}`).
    SetLiteral,
    /// A collection, with whether its elements are known values.
    Collection {
        /// Whether every element of the collection is known.
        known: bool,
    },
    /// A type domain.
    Type(TyId),
    /// A range domain: the type of its members, and its known endpoints if
    /// available.
    Range(TyId, Option<&'a Value>, Option<&'a Value>),
}

/// Whether a binder's domain expands member by member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpandDomain {
    /// Expands over the members of the set literal or known collection.
    Members,
    /// Expands over the listed values of `ty`.
    Values(TyId),
    /// Expands over the inclusive integer range `lo..=hi`.
    Ints(i128, i128),
    /// Does not expand member by member.
    Open,
}

impl ExpandDomain {
    /// Whether the domain expands member by member.
    #[must_use]
    const fn expands(self) -> bool {
        todo!()
    }
}

/// Decides whether a binder's domain expands member by member: the one answer
/// both [`TermRef::reads_calls`] and `fair-interp`'s binder evaluation ask,
/// and the one place [`SignedFiles::lists_values`] and the integer range bound
/// are checked.
#[must_use]
pub fn expand_domain(domain: KnownDomain<'_>, types: &SignedFiles) -> ExpandDomain {
    todo!()
}

/// Universal quantification over a type domain (`∀ vars ∈ ty (where filter)? · body`).
#[derive(Clone, Copy, Debug)]
pub struct QuantifiedType<'b> {
    terms: &'b Terms,
    vars: &'b [LocalId],
    /// Type ranged over.
    pub ty: TyId,
    /// Optional `where` filter.
    pub filter: Option<TermRef<'b>>,
    /// Body expression.
    pub body: TermRef<'b>,
}

/// A comparison of a bound local with another term.
#[derive(Clone, Copy, Debug)]
pub struct Threshold<'b> {
    comparison: TermRef<'b>,
    other: TermRef<'b>,
    guard: bool,
}

impl Threshold<'_> {
    /// The signed integer written opposite the local, if any.
    #[must_use]
    pub fn written_integer(self, signed: &SignedFiles) -> Option<i128> {
        todo!()
    }

    /// Whether this exact term supplies the threshold.
    #[must_use]
    pub fn is_operand(self, term: TermRef<'_>) -> bool {
        todo!()
    }

    /// Whether reaching a strict guard's claim requires the local on this side.
    #[must_use]
    pub fn requires(self, side: Ordering) -> bool {
        todo!()
    }
}

impl<'b> QuantifiedType<'b> {
    /// Bound variables, in order.
    pub fn vars(self) -> impl ExactSizeIterator<Item = LocalRef<'b>> + use<'b> {
        todo!()
    }

    /// Direct thresholds in the filter and claim, where no further binder or arithmetic
    /// requires reasoning about combinations or derived values.
    #[must_use]
    pub fn direct_thresholds(self, local: LocalRef<'b>) -> Option<Vec<Threshold<'b>>> {
        todo!()
    }
}

impl<'b> TermRef<'b> {
    /// The [`Terms`] body that owns this term.
    #[must_use]
    pub const fn body(self) -> &'b Terms {
        todo!()
    }

    fn raw_kind(self) -> &'b Form<Kept> {
        todo!()
    }

    fn is_lowered_negation(self) -> bool {
        todo!()
    }

    /// Its viewed core form.
    #[must_use]
    pub fn form(self) -> Form<Viewed<'b>> {
        todo!()
    }

    /// Its kept type.
    #[must_use]
    pub fn ty(self) -> TyId {
        todo!()
    }

    /// The node it was read from.
    #[must_use]
    pub fn at(self) -> NodeRef {
        todo!()
    }

    fn children(self) -> Vec<TermRef<'b>> {
        todo!()
    }

    /// `self` and each term under it, each before the terms under it.
    #[must_use]
    pub fn descendants(self) -> Vec<TermRef<'b>> {
        todo!()
    }

    fn peel(mut self) -> TermRef<'b> {
        todo!()
    }

    /// Whether `self` and `other` are structurally identical expressions (after peeling
    /// implicit narrowing and coercions).
    #[must_use]
    pub fn structurally_eq(self, other: TermRef<'b>) -> bool {
        todo!()
    }

    /// Whether `self` and `other` are structurally identical where `other` reads the local
    /// `theirs` as `self` reads `ours`: the same condition over two bound locals.
    #[must_use]
    pub fn structurally_eq_bound(
        self,
        other: TermRef<'b>,
        ours: LocalRef<'b>,
        theirs: LocalRef<'b>,
    ) -> bool {
        todo!()
    }

    /// Whether `self` or any subexpression under `self` is a pattern-matching expression
    /// where every arm folds to the exact same constant value (2+ arms or an unconditional
    /// wildcard/binding arm).
    #[must_use]
    pub fn has_constant_output_match(self) -> bool {
        todo!()
    }

    /// Whether this boolean term is a trivial syntactic contradiction (`false`,
    /// `a ∧ ¬a`, `x ≠ x`, `x < x`, `a ⇔ ¬a`, `¬true`, etc.).
    #[must_use]
    pub fn is_contradiction(self) -> bool {
        todo!()
    }

    /// Whether this boolean term is a trivial syntactic tautology (`true`, `x = x`,
    /// `a ∨ ¬a`, `a ∨ b ∨ ¬a`, `¬(a ⇔ ¬a)`, or a propositional combination trivially true).
    #[must_use]
    pub fn is_tautology(self) -> bool {
        todo!()
    }

    /// Whether this boolean guard/condition is trivially constant (syntactic tautology
    /// or contradiction, or constant-folded boolean such as `1 < 2` or `0 ≠ 1`).
    #[must_use]
    pub fn is_constant_guard(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is a reflexive equality `x = x` (excluding
    /// lowered `≠` negations).
    #[must_use]
    pub fn has_reflexive_eq(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is a tautological or contradictory boolean
    /// subexpression (`a ∨ ¬a`, `a ∨ b ∨ ¬a`, `x = x`, `x ≠ x`, `a ⇔ ¬a`, `¬true`,
    /// `false ∨ false`, `true ⇒ false`, `x < x`, `x ≤ x`, `s ⊆ s`, `a ∧ ¬a`),
    /// or a trivially constant branch/filter condition.
    #[must_use]
    pub fn has_tautological_subexpr(self) -> bool {
        todo!()
    }

    /// Whether the term is a value of an enum, read as the name of its variant.
    pub(crate) fn is_variants_name(self) -> bool {
        todo!()
    }

    /// Scans `self` iteratively and returns `(has_pure_fn_call, has_domain_or_var)` for
    /// literal-only rule detection.
    #[must_use]
    pub fn literal_rule_parts(self) -> (bool, bool) {
        todo!()
    }

    /// Whether this rule body reduces to ground literal calls with zero
    /// domain-collection, record, state, machine, const, or meaningfully used
    /// variable expressions (explicitly ignoring vacuous quantifiers whose bound
    /// variables are unused in the quantifier body).
    #[must_use]
    pub fn is_literal_only_rule_body(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is a `?` hole.
    #[must_use]
    pub fn has_hole(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is left to choose: a hole, a member of a set, or one of the
    /// first by a key.
    #[must_use]
    pub fn has_choice(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is a `where`-constrained choice (`∈ T where (...)` or
    /// `? where (...)`).
    #[must_use]
    pub fn has_where_choice(self) -> bool {
        todo!()
    }

    /// Whether any subterm of `self` is a declarative postcondition/choice (`∈ T where (...)`,
    /// `? where (...)`, or `min`/`max ... by ...`) that an implementation must realize
    /// algorithmically.
    #[must_use]
    pub fn has_declarative_choice(self) -> bool {
        todo!()
    }

    /// Whether this function body is a degenerate boolean, constant-output match,
    /// or unused-parameter wrapper:
    /// - returns a constant boolean literal (`true` / `false`),
    /// - contains a pattern-matching expression where every arm folds to the exact same constant,
    /// - with one parameter and a boolean result (`result_is_bool`), returns that parameter
    ///   unchanged (`= x`) or simply negated (`= ¬ x`),
    /// - or (for a concrete non-contract body) declares a named parameter that the body
    ///   never reads at all.
    #[must_use]
    pub fn is_degenerate_fn(
        self,
        params: &[LocalRef<'_>],
        result_is_bool: bool,
        check_unused_params: bool,
    ) -> bool {
        todo!()
    }

    /// If this term is an unconstrained type-membership choice `∈ T` (with no
    /// `where` clause, or only a tautological `where`), returns `Some(T)`.
    #[must_use]
    pub fn unconstrained_domain_ty(self) -> Option<TyId> {
        todo!()
    }

    /// The error the term itself is, where it is `Form::Error`.
    #[must_use]
    pub fn error(self) -> Option<&'b Reported> {
        todo!()
    }

    /// The first error at or under the term, stopping at each error term.
    #[must_use]
    pub fn first_error(self) -> Option<&'b Reported> {
        todo!()
    }

    /// The value the term writes, which reads nothing: a literal with its
    /// unit's scale, a template, a name, a type, a record value named, an
    /// empty map, a fieldless variant, and a list or set of these.
    #[must_use]
    pub fn written(self, names: &DeclaredFiles, types: &SignedFiles) -> Option<Interim> {
        todo!()
    }

    fn written_op(
        self,
        op: &Operation<Kept>,
        names: &DeclaredFiles,
        types: &SignedFiles,
    ) -> Option<Interim> {
        todo!()
    }

    /// Whether a call under the term is one a step reads, and does not make.
    #[must_use]
    pub fn reads_calls(self, types: &SignedFiles) -> bool {
        todo!()
    }

    /// The collection term a quantifier ranges over where calls inside its body
    /// are read and not made per member; none for any other form or an expanded quantifier.
    #[must_use]
    pub fn quantified_collection(self, types: &SignedFiles) -> Option<TermRef<'b>> {
        todo!()
    }

    /// Whether this term is a primed place (`x'`).
    #[must_use]
    pub fn is_primed_place(self) -> bool {
        todo!()
    }

    /// The short written name of a local or place term, with whether it is primed.
    #[must_use]
    pub fn written_name(self, symbols: &Symbols) -> Option<(Name, bool)> {
        todo!()
    }

    fn asks_each(self, binder: &Binder<Kept>, types: &SignedFiles) -> bool {
        todo!()
    }

    /// Whether the term, and every term under it, reads one state alone.
    #[must_use]
    pub fn reads_one_state(self) -> bool {
        todo!()
    }

    /// How much of a run the term and the terms under it read.
    #[must_use]
    pub fn extent(self) -> ReadDepth {
        todo!()
    }

    /// Whether the term, or a term under it, reads what a step may change: a
    /// var, a store, or the instance a machine runs over.
    #[must_use]
    pub fn reads_state(self) -> bool {
        todo!()
    }

    /// Direct [`CallRef`] when this term itself is `Form::Call`.
    #[must_use]
    pub fn as_call(self) -> Option<CallRef<'b>> {
        todo!()
    }

    /// Each call at or under the term, in the order written, stopping at each
    /// error term.
    pub fn calls(self) -> impl Iterator<Item = CallRef<'b>> + use<'b> {
        todo!()
    }

    /// Each step-making call outside [`Self::reads_calls`] subtrees and each
    /// primed place at or under the term, collected in one walk in written order,
    /// stopping at error terms.
    #[must_use]
    pub fn step_effects(self, signed: &SignedFiles) -> (Vec<CallRef<'b>>, Vec<PlaceRef<'b>>) {
        todo!()
    }

    /// Each call at or under the term in written order, with whether a step makes it
    /// and the enclosing collection term where a collection quantifier keeps it from
    /// being made per member.
    #[must_use]
    pub fn calls_made(self, signed: &SignedFiles) -> Vec<(CallRef<'b>, bool, Option<TermRef<'b>>)> {
        todo!()
    }

    /// Each call at or under a `do` entry's term in written order, with whether a step makes
    /// it: only the call the entry names, which is the first the walk gives, and only where the
    /// entry is itself a call. A call in its arguments is read, as the machine model's `do`
    /// list has it.
    #[must_use]
    pub fn calls_in_do(
        self,
        signed: &SignedFiles,
    ) -> Vec<(CallRef<'b>, bool, Option<TermRef<'b>>)> {
        todo!()
    }

    /// The one walk of what a step makes: each call with whether it is made and any
    /// enclosing collection quantifier, and each primed place outside an error term.
    fn written_effects(self, signed: &SignedFiles) -> (Vec<WrittenCall<'b>>, Vec<PlaceRef<'b>>) {
        todo!()
    }

    /// The node of each call on `own` under `self` that passes, for none of
    /// `params`, a strict structural subterm of that parameter.
    /// A body whose root is a free choice calls nothing.
    #[must_use]
    pub fn unshortened_recursions(self, own: Callee, params: &[LocalRef<'b>]) -> Vec<NodeRef> {
        todo!()
    }

    /// Every call under `self` (none when `self`'s root is a free choice) paired
    /// with structural subterm and equality flows from `params` into its arguments.
    #[must_use]
    pub fn recursion_calls(self, params: &[LocalRef<'b>]) -> Vec<RecursionCall> {
        todo!()
    }

    /// What the term reads directly before following its calls, and every
    /// place primed anywhere under it.
    #[must_use]
    pub fn reads(self) -> Reads<'b> {
        todo!()
    }

    fn collect_reads(self, out: &mut Reads<'b>) {
        todo!()
    }

    /// The place the term reads before the step, where it is a local or a var
    /// and the fields read of it.
    #[must_use]
    pub fn place(self) -> Option<PlaceRef<'b>> {
        todo!()
    }

    /// Symbol directly named by the term (peeling coercions and narrowings): a
    /// `const` or `value` atom, a `Call` callee, or a `Field` read.
    #[must_use]
    pub fn refers(self) -> Option<Sym> {
        todo!()
    }

    /// What items the term may send in `send(value)`: the variant or record it
    /// constructs itself, or every variant or record its type holds.
    #[must_use]
    pub fn sent_items(self, signed: &SignedFiles) -> Vec<MayBe> {
        todo!()
    }

    /// The leaf conjuncts of `a ∧ b`, in order.
    #[must_use]
    pub fn conjuncts(self) -> Vec<TermRef<'b>> {
        todo!()
    }

    /// The law trigger head of this term itself, where its form is a law head.
    #[must_use]
    pub fn law_head(self) -> Option<LawHead> {
        todo!()
    }

    fn law_head_and_operands(self) -> Option<(LawHead, LawOperands<'b>)> {
        todo!()
    }

    /// The term it reads the same value as, where it reads one at another
    /// type.
    #[must_use]
    pub fn same_value(mut self) -> TermRef<'b> {
        todo!()
    }

    /// Every law trigger `(head, parameter_indices)` at or under the term whose
    /// operands are all among `params`. A call takes each at its own type or
    /// at another it is the same value of.
    #[must_use]
    pub fn law_triggers(self, params: &[LocalRef<'b>]) -> Vec<(LawHead, Box<[usize]>)> {
        todo!()
    }

    /// What the term claims over a run at the top level, where it is a modal
    /// operator before one operand or `◇≤` with its duration and operand.
    #[must_use]
    pub fn run_claim(self) -> Option<RunClaim<'b>> {
        todo!()
    }

    /// When the term is `∀ vars ∈ ty (where filter)? · body` with a value
    /// body, returns its [`QuantifiedType`].
    #[must_use]
    pub fn quantified_type(self) -> Option<QuantifiedType<'b>> {
        todo!()
    }

    /// Whether this reads the local itself, through any narrowing and coercions.
    #[must_use]
    pub fn is_read_of(self, local: LocalRef<'_>) -> bool {
        todo!()
    }

    /// The operands of an equality or ordering in their written order.
    #[must_use]
    pub fn comparison_sides(self) -> Option<[Self; 2]> {
        todo!()
    }

    /// The two sides of `a = b`, where the term is one. `≠` is no equation.
    #[must_use]
    pub fn equated(self) -> Option<(TermRef<'b>, TermRef<'b>)> {
        todo!()
    }

    /// Each local the term reads that no binder, case or pattern under it
    /// binds, once: none where a pattern test under it binds a local, which
    /// the terms beside it may read.
    #[must_use]
    pub fn reads_locals(self) -> Option<Vec<LocalRef<'b>>> {
        todo!()
    }

    /// The element and the collection of `x ∈ S`, where the term is a
    /// membership of a collection's members. `∉` is not one.
    #[must_use]
    pub fn member_of(self) -> Option<(TermRef<'b>, TermRef<'b>)> {
        todo!()
    }
}

enum LawOperands<'b> {
    Two([TermId; 2]),
    Slice(&'b [TermId]),
}

impl LawOperands<'_> {
    fn as_slice(&self) -> &[TermId] {
        todo!()
    }
}

/// How a call argument relates structurally to a caller parameter.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ArgRelation {
    /// Strictly smaller than the parameter (field, destructured payload, list
    /// element/tail, or binder element over the parameter or its fields).
    Strict,
    /// Structurally equal to the parameter (the parameter itself or an alias).
    Equal,
}

/// One call within a body paired with its parameter-to-argument structural flows.
#[derive(Clone, Debug)]
pub struct RecursionCall {
    /// The called routine.
    pub callee: Callee,
    /// Source node of the call expression.
    pub at: NodeRef,
    /// Structural relations `(caller_param_idx, callee_arg_idx, relation)`.
    pub flows: Vec<(usize, usize, ArgRelation)>,
}

/// Walks down coercions, narrowings, field projections, and list-element reads
/// to find a root `LocalId`, returning `(local, projected)` where `projected`
/// is true if at least one strict structural projection step was taken.
fn rooted_local(body: &Terms, mut term: TermId) -> Option<(LocalId, bool)> {
    todo!()
}

/// Records every local bound inside `pat` as either strictly smaller than or
/// equal to `root`, depending on `strict` and the pattern destructuring depth.
fn record_pat_subterms(
    body: &Terms,
    pat: PatId,
    root: LocalId,
    strict: bool,
    strict_parent: &mut BTreeMap<LocalId, BTreeSet<LocalId>>,
    equal_parent: &mut BTreeMap<LocalId, BTreeSet<LocalId>>,
) {
    todo!()
}

/// Maps from locals to parameter indices and strict/equal structural parents.
struct SubtermParents<'a> {
    param_index: &'a BTreeMap<LocalId, usize>,
    strict: &'a BTreeMap<LocalId, BTreeSet<LocalId>>,
    equal: &'a BTreeMap<LocalId, BTreeSet<LocalId>>,
}

/// Walks parent subterm/alias edges backwards from `start` to find every
/// parameter reachable as `Strict` or `Equal`, appending flows for `arg_idx`.
fn collect_param_flows(
    start: LocalId,
    projected: bool,
    arg_idx: usize,
    parents: &SubtermParents<'_>,
    flows: &mut Vec<(usize, usize, ArgRelation)>,
) {
    todo!()
}
