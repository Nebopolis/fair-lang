//! The body builder ([`Build`]), its draft term handle ([`BuiltRef`]), and its
//! finishing pass ([`Roots`]).

use std::collections::BTreeMap;
use std::convert::Infallible;

use fair_base::{Name, Parts as _};
use fair_lang_base::{Arena, Diagnosed, MapParts, MapVar, Reported};
use fair_names::scope::Named;
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{FieldId, ParamId, Sym, Symbols, VariantId};
use fair_syntax::NodeRef;
use fair_types::asks::{Ask, RefineId};
use fair_types::kind::{Holes, Infer, NoVar, OpenTy, OpenTypes, TyForm, TyId};
use fair_types::{Closing, Signatures, Unifier};

use crate::cover::{Cover, CoverCtx};
use crate::forms::{
    Arm, Arose, Building, Built, BuiltLocal, BuiltPat, CarryBuild, Constructed, Fact, Form, Kept,
    LocalBinding, LocalId, LocalRoot, MemberIn, Moment, Operation, Pat, PatId, Place, PlaceRoot,
    TermId, TypeArg, Written, conjuncts_of, equated_of, refers_of,
};
use crate::handles::{BodyState, KeptLocal, KeptPat, KeptTerm, Obligation, Terms, place_of};

#[derive(Clone, Debug)]
pub(crate) struct TermSlot {
    pub(crate) kind: Form<Building>,
    pub(crate) ty: OpenTy,
    pub(crate) at: NodeRef,
}

#[derive(Clone, Debug)]
pub(crate) struct PatSlot {
    pub(crate) kind: Pat<Building>,
    pub(crate) at: NodeRef,
    pub(crate) names: Vec<(NodeRef, Named)>,
    pub(crate) takes: OpenTy,
    pub(crate) leaves: Option<OpenTy>,
}

#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct LocalMeta {
    pub(crate) name: Name,
    pub(crate) bound_by: LocalBinding,
    pub(crate) at: NodeRef,
}

#[derive(Clone, Debug)]
pub(crate) struct LocalSlot {
    pub(crate) meta: LocalMeta,
    pub(crate) ty: OpenTy,
}

/// Which refinements asked by a target type a value owes.
#[derive(Clone, Debug)]
pub enum AskHow {
    /// Those `how` reached when coercing from `have`, omitting any `have`
    /// already asks at the same part path.
    Read {
        /// Source type of the value.
        have: OpenTy,
        /// Refinements crossed by the fit.
        how: Vec<RefineId>,
    },
    /// Whole-value refinements (`ask.path.is_empty()`), as for a record built.
    Whole,
}

#[derive(Clone, Debug)]
struct OwesEntry {
    value: Built,
    want: OpenTy,
    owed: AskHow,
    facts: Vec<Fact<Building>>,
    arose: Arose,
}

#[derive(Clone, Debug)]
struct HoledEntry {
    value: Built,
    holes: Holes<Infer>,
    holes_at: Vec<(NodeRef, Name)>,
}

/// Arena and state of one body's terms, patterns, locals, settles, narrowings
/// and obligations while elaboration builds it.
#[derive(Debug)]
pub struct Build {
    owner: Sym,
    pub(crate) terms: Arena<TermSlot>,
    pub(crate) pats: Arena<PatSlot>,
    pub(crate) locals: Arena<LocalSlot>,
    always_kept_locals: Vec<BuiltLocal>,
    names: BTreeMap<Built, Vec<(NodeRef, Named)>>,
    loose: Vec<(NodeRef, Named)>,
    meets: Vec<OwesEntry>,
    templates: Vec<HoledEntry>,
    unheld: Vec<Reported>,
}

impl Build {
    /// Starts building the body of `owner`.
    #[must_use]
    pub fn start(owner: Sym) -> Build {
        todo!()
    }

    /// Allocates a term of `kind` and `ty` at `at`. A non-error term whose type
    /// rests on an error becomes `Form::Error` over its child terms so no
    /// non-error term has an error type.
    pub fn term(
        &mut self,
        kind: Form<Building>,
        ty: OpenTy,
        at: NodeRef,
        open: &OpenTypes,
    ) -> Built {
        todo!()
    }

    /// Allocates a pattern `kind` written at `at` with the name occurrences it
    /// read or bound and the types it takes and leaves.
    pub fn pat(
        &mut self,
        kind: Pat<Building>,
        at: NodeRef,
        names: Vec<(NodeRef, Named)>,
        takes: OpenTy,
        leaves: Option<OpenTy>,
    ) -> BuiltPat {
        todo!()
    }

    /// Updates the `takes` and `leaves` types recorded on `pat`.
    pub fn retake_pat(&mut self, pat: BuiltPat, takes: OpenTy, leaves: Option<OpenTy>) {
        todo!()
    }

    /// Clones the name occurrences recorded on `pat`.
    #[must_use]
    pub fn pat_names(&self, pat: BuiltPat) -> Vec<(NodeRef, Named)> {
        todo!()
    }

    /// Allocates a local bound by `bound_by` at `at`.
    pub fn local(
        &mut self,
        name: Name,
        ty: OpenTy,
        bound_by: LocalBinding,
        at: NodeRef,
    ) -> BuiltLocal {
        todo!()
    }

    /// Allocates a routine parameter local (always carried into [`Terms`]).
    pub fn param(&mut self, name: Name, of: ParamId, ty: OpenTy, at: NodeRef) -> BuiltLocal {
        todo!()
    }

    /// Marks `local` as always carried into [`Terms`] even if unread.
    pub fn keep_local(&mut self, local: BuiltLocal) {
        todo!()
    }

    /// Open type of `local`.
    #[must_use]
    pub fn local_ty(&self, local: BuiltLocal) -> OpenTy {
        todo!()
    }

    /// Symbol of the declaration or local `local` binds.
    #[must_use]
    pub fn local_symbol(&self, local: BuiltLocal) -> Sym {
        todo!()
    }

    /// The word of its form that `local` binds, as `result` in a rule: none
    /// for a parameter, a machine's member, a binder's name or a pattern's.
    #[must_use]
    pub fn local_word(&self, local: BuiltLocal) -> Option<FormLocal> {
        todo!()
    }

    /// Whether `local` binds `this`, the value that answers an op.
    #[must_use]
    pub fn binds_this(&self, local: BuiltLocal) -> bool {
        todo!()
    }

    /// Whether a place rooted at `root` may change across a step.
    #[must_use]
    pub fn place_stepped(
        &self,
        root: PlaceRoot<Building>,
        symbols: &Symbols,
        writes_this: bool,
    ) -> bool {
        todo!()
    }

    /// Records name settlements owned by `of`, kept only if `of` is carried.
    pub fn settles(&mut self, of: Built, names: Vec<(NodeRef, Named)>) {
        todo!()
    }

    /// Removes and returns any name settlements recorded directly on `of`.
    pub fn take_settles(&mut self, of: Built) -> Vec<(NodeRef, Named)> {
        todo!()
    }

    /// Removes and returns name settlements recorded along the place chain under
    /// `term` (peeling coercions, narrowings, and field receivers).
    pub fn take_place_settles(&mut self, term: Built) -> Vec<(NodeRef, Named)> {
        todo!()
    }

    /// Records form-level name settlements not owned by any term.
    pub fn settle_loose(&mut self, names: impl IntoIterator<Item = (NodeRef, Named)>) {
        todo!()
    }

    /// Records a refinement obligation on `value`.
    pub fn owe(
        &mut self,
        value: Built,
        want: OpenTy,
        owed: AskHow,
        facts: Vec<Fact<Building>>,
        arose: Arose,
    ) {
        todo!()
    }

    /// Records a template term whose `{hole}` names are checked after solving.
    pub fn template(&mut self, value: Built, holes: Holes<Infer>, holes_at: Vec<(NodeRef, Name)>) {
        todo!()
    }

    /// Prepends errors before existing unheld body errors (e.g. broken signature).
    pub fn prepend_errors(&mut self, errors: impl IntoIterator<Item = Reported>) {
        todo!()
    }

    /// Appends a form-level error that no term holds.
    pub fn note_error(&mut self, why: Reported) {
        todo!()
    }

    /// Handle to inspect the built term `of`.
    #[must_use]
    pub const fn term_ref(&self, of: Built) -> BuiltRef<'_> {
        todo!()
    }

    /// Replaces `term` in place with `Form::Error(why, parts)` of type `error_ty`.
    pub fn fail_with(&mut self, term: Built, why: Reported, error_ty: OpenTy) {
        todo!()
    }

    /// Updates the solved type arguments on a `Call` or `Computed` term.
    pub fn set_type_args(&mut self, term: Built, types: Box<[TypeArg<Building>]>) {
        todo!()
    }

    /// Checks pattern coverage of `arms` against `tys`.
    ///
    /// # Errors
    /// A pattern fails to lower.
    pub fn uncovered(
        &self,
        tys: &[OpenTy],
        arms: &[Arm<Building>],
        types: &mut Unifier<'_, '_>,
    ) -> Result<Cover, Reported> {
        todo!()
    }

    /// Finishes the body: carries `roots` into closed [`Terms`], checks
    /// obligations and template holes, maps the form's parts through
    /// `carry_form`, and returns [`BuiltBody`].
    pub fn finish<R>(
        self,
        (roots, root_locals, root_pats): (&[Built], &[BuiltLocal], &[BuiltPat]),
        form_failure: Option<Reported>,
        closing: &mut Closing<'_>,
        carry_form: impl FnOnce(&mut Roots<'_, '_, '_>) -> R,
    ) -> BuiltBody<R> {
        todo!()
    }
}

/// Handle to inspect a draft [`Built`] term inside [`Build`].
#[derive(Clone, Copy, Debug)]
pub struct BuiltRef<'b> {
    id: Built,
    build: &'b Build,
}

impl<'b> BuiltRef<'b> {
    fn raw(self) -> &'b Form<Building> {
        todo!()
    }

    fn bare_ref(self) -> BuiltRef<'b> {
        todo!()
    }

    /// Its open type.
    #[must_use]
    pub fn ty(self) -> OpenTy {
        todo!()
    }

    /// Its written node.
    #[must_use]
    pub fn at(self) -> NodeRef {
        todo!()
    }

    /// Error stored directly on this term, if `Form::Error`.
    #[must_use]
    pub fn error(self) -> Option<&'b Reported> {
        todo!()
    }

    /// When this term is a step-making `Form::Call` and `written` spells the
    /// output member it gives (`result` or `answer`), returns
    /// `Some(Ok((result_ty, named)))` where its signature gives one and
    /// `Some(Err(callee_sym))` otherwise.
    #[must_use]
    pub fn gave_member(
        self,
        written: &Name,
        sigs: Signatures<'_>,
    ) -> Option<Result<(TyId, Sym), Sym>> {
        todo!()
    }

    /// Term peeled through all `Narrowed` and `Coerce` wrappers (`same_value`).
    #[must_use]
    pub fn bare(self) -> Built {
        todo!()
    }

    /// Term peeled through `Narrowed` wrappers alone.
    #[must_use]
    pub fn declared(self) -> Built {
        todo!()
    }

    /// Unprimed place read by this term (peeling coercions, narrowings, and fields).
    #[must_use]
    pub fn place(self) -> Option<Place<Building>> {
        todo!()
    }

    fn place_read(self) -> Option<(Place<Building>, Moment)> {
        todo!()
    }

    /// `Fact::Reads` recording that the place read by this term (before or after
    /// the step) has `ty`.
    #[must_use]
    pub fn reads_fact(self, ty: OpenTy) -> Option<Fact<Building>> {
        todo!()
    }

    /// Narrowed type recorded in `facts` for the place read by this term when it
    /// differs from `self.ty()`.
    #[must_use]
    pub fn narrowed_ty(self, facts: &[Fact<Building>]) -> Option<OpenTy> {
        todo!()
    }

    /// Primed place extended by `field` when `bare()` is a primed place read.
    #[must_use]
    pub fn after_field(self, field: FieldId) -> Option<Place<Building>> {
        todo!()
    }

    /// Whether `bare()` is a primed place read after the step.
    #[must_use]
    pub fn reads_after(self) -> bool {
        todo!()
    }

    /// Symbol directly named by `bare()`: a `const` or `value` atom, a `Call`
    /// callee, or a `Field` read.
    #[must_use]
    pub fn refers(self) -> Option<Sym> {
        todo!()
    }

    pub(crate) fn named_atom(self) -> Option<Sym> {
        todo!()
    }

    fn fieldless_variant(self) -> Option<VariantId> {
        todo!()
    }

    fn is_none(self) -> bool {
        todo!()
    }

    /// Leaf conjuncts of `a ∧ b`, in order.
    #[must_use]
    pub fn conjuncts(self) -> Vec<Built> {
        todo!()
    }

    /// Sides of `a = b`, where this term is `Operation::Equal`.
    #[must_use]
    pub fn equated(self) -> Option<(Built, Built)> {
        todo!()
    }

    /// `(place_term, narrowed_ty)` pairs learned when this condition holds (`true`)
    /// or fails (`false`), walking through coercions, `¬`, and logic operators.
    pub fn narrows(self, holds: bool, types: &mut Unifier<'_, '_>) -> Vec<(Built, OpenTy)> {
        todo!()
    }

    fn collect_narrows(
        self,
        holds: bool,
        types: &mut Unifier<'_, '_>,
        out: &mut Vec<(Built, OpenTy)>,
    ) {
        todo!()
    }

    fn compared(
        self,
        place: Built,
        other: Built,
        same: bool,
        types: &mut Unifier<'_, '_>,
    ) -> Option<OpenTy> {
        todo!()
    }
}

/// Finished body handed back by [`Build::finish`].
#[derive(Debug)]
pub struct BuiltBody<F> {
    /// Carried form parts.
    pub form: F,
    /// Closed terms, locals, patterns, and obligations.
    pub terms: Terms,
    /// Settled name occurrences on kept terms and patterns.
    pub settled: Vec<(NodeRef, Named)>,
    /// Pattern nodes that closed to an error.
    pub failed_pats: Vec<(NodeRef, Reported)>,
}

/// Mapper handed to `carry_form` inside [`Build::finish`] to carry form root
/// positions into [`TermId`], [`LocalId`] and [`PatId`] infallibly.
pub struct Roots<'r, 'f, 't>(&'r mut Finish<'f, 't>);

impl Roots<'_, '_, '_> {
    /// Kept id of `of` when a kept term, pattern, obligation or parameter
    /// carried it.
    #[must_use]
    pub(crate) fn kept_local(&self, of: BuiltLocal) -> Option<LocalId> {
        todo!()
    }
}

impl CarryBuild for Roots<'_, '_, '_> {
    type Err = Infallible;

    fn term(&mut self, id: Built) -> Result<TermId, Infallible> {
        todo!()
    }

    fn local(&mut self, id: BuiltLocal) -> Result<LocalId, Infallible> {
        todo!()
    }

    fn pat(&mut self, id: BuiltPat) -> Result<PatId, Infallible> {
        todo!()
    }
}

struct Finish<'f, 't> {
    from: &'f Arena<TermSlot>,
    from_pats: &'f Arena<PatSlot>,
    from_locals: &'f Arena<LocalSlot>,
    settled_on: BTreeMap<Built, Vec<(NodeRef, Named)>>,
    closing: &'f mut Closing<'t>,
    terms: Arena<KeptTerm>,
    locals: Arena<KeptLocal>,
    pats: Arena<KeptPat>,
    done: BTreeMap<Built, TermId>,
    done_locals: BTreeMap<BuiltLocal, LocalId>,
    done_pats: BTreeMap<BuiltPat, PatId>,
    settled: Vec<(NodeRef, Named)>,
    failed_pats: Vec<(NodeRef, Reported)>,
    under: Vec<Reported>,
}

impl CarryBuild for Finish<'_, '_> {
    type Err = Infer;

    fn term(&mut self, id: Built) -> Result<TermId, Infer> {
        todo!()
    }

    fn local(&mut self, id: BuiltLocal) -> Result<LocalId, Infer> {
        todo!()
    }

    fn pat(&mut self, id: BuiltPat) -> Result<PatId, Infer> {
        todo!()
    }
}

impl fair_core_ids::MapStageId<fair_types::kind::Types<Infer>, TyForm<Infer>> for Finish<'_, '_> {
    type ToC = fair_types::kind::Types;
    type ToK = TyForm;
    type Err = Infer;

    fn id(&mut self, id: OpenTy) -> Result<TyId, Infer> {
        todo!()
    }
}

impl MapVar<Infer, NoVar> for Finish<'_, '_> {
    type Err = Infer;

    fn var(&mut self, var: &Infer) -> Result<NoVar, Infer> {
        todo!()
    }
}

impl Finish<'_, '_> {
    fn carry(&mut self, id: Built) -> TermId {
        todo!()
    }

    fn carry_local(&mut self, id: BuiltLocal) -> LocalId {
        todo!()
    }

    fn carry_pat(&mut self, id: BuiltPat) -> PatId {
        todo!()
    }

    fn meets(&mut self, owes: &OwesEntry) -> Result<Vec<Obligation>, Reported> {
        todo!()
    }

    fn holes(&mut self, template: &HoledEntry) -> Result<(), Reported> {
        todo!()
    }
}
