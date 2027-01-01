//! The body builder ([`Build`]), its draft term handle ([`BuiltRef`]), and its
//! finishing pass ([`Roots`]).

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use fair_base::{Name, Parts as _};
use fair_lang_base::{Arena, Diagnosed, MapParts, MapVar, Reported};
use fair_names::scope::Named;
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{FieldId, ParamId, RecordId, Sym, Symbols, VariantId};
use fair_syntax::NodeRef;
use fair_types::asks::{Ask, RefineId};
use fair_types::kind::{Holes, Infer, NoVar, OpenTy, OpenTypes, TyForm, TyId};
use fair_types::{Closing, Signatures, Unifier};

use crate::cover::{Cover, CoverCtx};
use crate::forms::{
    Arm, Arose, Building, Built, BuiltLocal, BuiltPat, CarryBuild, Constructed, Fact, FieldSource,
    Form, Kept, LocalBinding, LocalId, LocalRoot, MemberIn, Moment, Operation, Pat, PatId, Place,
    PlaceRoot, TermId, TypeArg, Written, conjuncts_of, equated_of, refers_of,
};
use crate::handles::{
    BodyState, KeptLocal, KeptPat, KeptTerm, Obligation, Terms, place_of, resting,
};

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
    /// Whole-value refinements (`ask.path.is_empty()` or `[PartStep::Variant(_)]`),
    /// as for a record or variant built.
    Whole,
    /// Each of them.
    Every,
    /// Those that this type, which the callee states for a call's result, asks.
    Stated(TyId),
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
    /// The local each of these is carried as.
    same: BTreeMap<BuiltLocal, BuiltLocal>,
    always_kept_locals: Vec<BuiltLocal>,
    names: BTreeMap<Built, Vec<(NodeRef, Named)>>,
    loose: Vec<(NodeRef, Named)>,
    meets: Vec<OwesEntry>,
    templates: Vec<HoledEntry>,
    unheld: Vec<Reported>,
    /// Each term that a rule states an outcome by.
    outcomes: BTreeSet<Built>,
}

impl Build {
    /// Starts building the body of `owner`.
    #[must_use]
    pub fn start(owner: Sym) -> Build {
        Build {
            owner,
            terms: Arena::new(),
            pats: Arena::new(),
            locals: Arena::new(),
            same: BTreeMap::new(),
            always_kept_locals: Vec::new(),
            names: BTreeMap::new(),
            loose: Vec::new(),
            meets: Vec::new(),
            templates: Vec::new(),
            unheld: Vec::new(),
            outcomes: BTreeSet::new(),
        }
    }

    /// Notes that a rule states an outcome by `term`: an equality, whose left is what its
    /// right says, or a membership, whose left is any value of the type.
    pub fn states(&mut self, term: Built) {
        self.outcomes.insert(term);
    }

    /// Whether the body states at least one outcome (`:=`).
    #[must_use]
    pub fn has_outcomes(&self) -> bool {
        !self.outcomes.is_empty()
    }

    /// Whether any built term at an outcome position in `places` is a
    /// step-making call.
    #[must_use]
    pub fn has_made_call_at(&self, places: &[NodeRef]) -> bool {
        self.terms.ids().any(|id| {
            let term = self.terms.get(id);
            places.contains(&term.at)
                && matches!(term.kind, Form::Call(callee, ..) if callee.makes_step())
        })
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
        let why = open
            .ty(ty)
            .rests_on()
            .filter(|_| kind.error().is_none())
            .cloned();
        let kind = match why {
            Some(why) => Form::Error(why, kind.all_parts().into()),
            None => kind,
        };
        Built(self.terms.alloc(TermSlot { kind, ty, at }))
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
        BuiltPat(self.pats.alloc(PatSlot {
            kind,
            at,
            names,
            takes,
            leaves,
        }))
    }

    /// Updates the `takes` and `leaves` types recorded on `pat`.
    pub fn retake_pat(&mut self, pat: BuiltPat, takes: OpenTy, leaves: Option<OpenTy>) {
        let entry = self.pats.get_mut(pat.0);
        entry.takes = takes;
        entry.leaves = leaves;
    }

    /// Clones the name occurrences recorded on `pat`.
    #[must_use]
    pub fn pat_names(&self, pat: BuiltPat) -> Vec<(NodeRef, Named)> {
        self.pats.get(pat.0).names.clone()
    }

    /// Allocates a local bound by `bound_by` at `at`.
    pub fn local(
        &mut self,
        name: Name,
        ty: OpenTy,
        bound_by: LocalBinding,
        at: NodeRef,
    ) -> BuiltLocal {
        let id = BuiltLocal(self.locals.alloc(LocalSlot {
            meta: LocalMeta { name, bound_by, at },
            ty,
        }));
        if matches!(bound_by, LocalBinding::Param(_)) {
            self.always_kept_locals.push(id);
        }
        id
    }

    /// Allocates a routine parameter local (always carried into [`Terms`]).
    pub fn param(&mut self, name: Name, of: ParamId, ty: OpenTy, at: NodeRef) -> BuiltLocal {
        self.local(name, ty, LocalBinding::Param(of), at)
    }

    /// Marks `local` as always carried into [`Terms`] even if unread.
    pub fn keep_local(&mut self, local: BuiltLocal) {
        if !self.always_kept_locals.contains(&local) {
            self.always_kept_locals.push(local);
        }
    }

    /// Makes `other` one local with `local`, of type `ty`: the name that two
    /// patterns bind, of which one matches.
    pub fn same_local(&mut self, local: BuiltLocal, other: BuiltLocal, ty: OpenTy) {
        self.locals.get_mut(local.0).ty = ty;
        self.same.insert(other, local);
    }

    /// Open type of `local`.
    #[must_use]
    pub fn local_ty(&self, local: BuiltLocal) -> OpenTy {
        self.locals.get(local.0).ty
    }

    /// Symbol of the declaration or local `local` binds.
    #[must_use]
    pub fn local_symbol(&self, local: BuiltLocal) -> Sym {
        self.locals.get(local.0).meta.bound_by.symbol()
    }

    /// Whether `local` binds `this`, the value that answers an op.
    #[must_use]
    pub fn binds_this(&self, local: BuiltLocal) -> bool {
        self.locals.get(local.0).meta.bound_by.root() == LocalRoot::Answering
    }

    /// Whether `local` is `result` or `answer`, what a call gives.
    fn gives(&self, local: BuiltLocal) -> bool {
        let LocalBinding::Declared(declared) = self.locals.get(local.0).meta.bound_by else {
            return false;
        };
        matches!(declared.form(), Some(FormLocal::Result | FormLocal::Answer))
    }

    /// Whether a place rooted at `root` may change across a step.
    #[must_use]
    pub fn place_stepped(
        &self,
        root: PlaceRoot<Building>,
        symbols: &Symbols,
        writes_this: bool,
    ) -> bool {
        match root {
            PlaceRoot::Held(_) => true,
            PlaceRoot::Local(local) => match self.locals.get(local.0).meta.bound_by.root() {
                LocalRoot::Instance => true,
                LocalRoot::Param(param) => symbols.effect_param(param),
                LocalRoot::Answering | LocalRoot::Input(_) => writes_this,
                LocalRoot::Own => false,
            },
        }
    }

    /// Records name settlements owned by `of`, kept only if `of` is carried.
    pub fn settles(&mut self, of: Built, names: Vec<(NodeRef, Named)>) {
        if !names.is_empty() {
            self.names.entry(of).or_default().extend(names);
        }
    }

    /// Removes and returns any name settlements recorded directly on `of`.
    pub fn take_settles(&mut self, of: Built) -> Vec<(NodeRef, Named)> {
        self.names.remove(&of).unwrap_or_default()
    }

    /// Removes and returns name settlements recorded along the place chain under
    /// `term` (peeling coercions, narrowings, and field receivers).
    pub fn take_place_settles(&mut self, term: Built) -> Vec<(NodeRef, Named)> {
        let mut read = Vec::new();
        let mut at = Some(term);
        while let Some(cur) = at {
            read.extend(self.take_settles(cur));
            let kind = &self.terms.get(cur.0).kind;
            let field_of = if let Form::Op(Operation::Field(_, of)) = kind {
                Some(*of)
            } else {
                None
            };
            at = kind.same_value().or(field_of);
        }
        read
    }

    /// Records form-level name settlements not owned by any term.
    pub fn settle_loose(&mut self, names: impl IntoIterator<Item = (NodeRef, Named)>) {
        self.loose.extend(names);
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
        self.meets.push(OwesEntry {
            value,
            want,
            owed,
            facts,
            arose,
        });
    }

    /// Records a template term whose `{hole}` names are checked after solving.
    pub fn template(&mut self, value: Built, holes: Holes<Infer>, holes_at: Vec<(NodeRef, Name)>) {
        self.templates.push(HoledEntry {
            value,
            holes,
            holes_at,
        });
    }

    /// Prepends errors before existing unheld body errors (e.g. broken signature).
    pub fn prepend_errors(&mut self, errors: impl IntoIterator<Item = Reported>) {
        self.unheld.splice(0..0, errors);
    }

    /// Appends a form-level error that no term holds.
    pub fn note_error(&mut self, why: Reported) {
        self.unheld.push(why);
    }

    /// Handle to inspect the built term `of`.
    #[must_use]
    pub const fn term_ref(&self, of: Built) -> BuiltRef<'_> {
        BuiltRef {
            build: self,
            id: of,
        }
    }

    /// Replaces `term` in place with `Form::Error(why, parts)` of type `error_ty`.
    pub fn fail_with(&mut self, term: Built, why: Reported, error_ty: OpenTy) {
        let entry = self.terms.get(term.0);
        let at = entry.at;
        let parts: Vec<Built> = entry.kind.all_parts();
        *self.terms.get_mut(term.0) = TermSlot {
            kind: Form::Error(why, parts.into()),
            ty: error_ty,
            at,
        };
    }

    /// Updates the solved type arguments on a `Call` or `Computed` term.
    pub fn set_type_args(&mut self, term: Built, types: Box<[TypeArg<Building>]>) {
        if let Some(slot) = self.terms.get_mut(term.0).kind.type_args_mut() {
            *slot = types;
        }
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
        CoverCtx { build: self, types }.cover(tys, arms)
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
        let mut finish = Finish {
            from: &self.terms,
            from_pats: &self.pats,
            from_locals: &self.locals,
            same: &self.same,
            settled_on: self.names,
            closing,
            terms: Arena::new(),
            locals: Arena::new(),
            pats: Arena::new(),
            done: BTreeMap::new(),
            done_locals: BTreeMap::new(),
            done_pats: BTreeMap::new(),
            settled: self.loose,
            failed_pats: Vec::new(),
            under: Vec::new(),
        };
        for local in &self.always_kept_locals {
            finish.carry_local(*local);
        }
        for root in roots {
            finish.carry(*root);
        }
        for local in root_locals {
            finish.carry_local(*local);
        }
        for pat in root_pats {
            finish.carry_pat(*pat);
        }
        let kept_roots: Box<[TermId]> = roots
            .iter()
            .filter_map(|root| finish.done.get(root).copied())
            .collect();
        let mut errors: Vec<Reported> = self.unheld;
        errors.extend(form_failure);
        let mut meets = Vec::new();
        for owes in &self.meets {
            match finish.meets(owes) {
                Ok(asked) => meets.extend(asked),
                Err(why) => errors.push(why),
            }
        }
        for template in &self.templates {
            errors.extend(finish.holes(template).err());
        }
        let form = carry_form(&mut Roots(&mut finish));
        let failed_terms: Vec<Reported> = finish
            .terms
            .ids()
            .filter_map(|id| finish.terms.get(id).kind.error().cloned())
            .collect();
        let failed_pat_diags: Vec<Reported> = finish
            .pats
            .ids()
            .filter_map(|id| match &finish.pats.get(id).kind {
                Pat::Error(why) => Some(why.clone()),
                Pat::Wild | Pat::Bind(_) | Pat::Any(_) | Pat::Test(..) => None,
            })
            .collect();
        for why in failed_terms.into_iter().chain(failed_pat_diags) {
            if !errors.contains(&why) {
                errors.push(why);
            }
        }
        let state = BodyState::of(errors);
        let resting = resting(&finish.terms, &finish.pats, &meets);
        let outcomes = self.outcomes.iter();
        let outcomes = outcomes
            .filter_map(|term| finish.done.get(term).copied())
            .collect();
        let terms = Terms {
            owner: self.owner,
            arena: finish.terms,
            pats: finish.pats,
            locals: finish.locals,
            roots: kept_roots,
            meets,
            resting,
            outcomes,
            state,
        };
        BuiltBody {
            form,
            terms,
            settled: finish.settled,
            failed_pats: finish.failed_pats,
        }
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
        &self.build.terms.get(self.id.0).kind
    }

    fn bare_ref(self) -> BuiltRef<'b> {
        let mut at = self;
        while let Some(of) = at.raw().same_value() {
            at = self.build.term_ref(of);
        }
        at
    }

    /// Its open type.
    #[must_use]
    pub fn ty(self) -> OpenTy {
        self.build.terms.get(self.id.0).ty
    }

    /// Its written node.
    #[must_use]
    pub fn at(self) -> NodeRef {
        self.build.terms.get(self.id.0).at
    }

    /// Error stored directly on this term, if `Form::Error`.
    #[must_use]
    pub fn error(self) -> Option<&'b Reported> {
        self.build.terms.get(self.id.0).kind.error()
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
    ) -> Option<Result<(TyId, Sym), crate::GaveMiss>> {
        let Form::Call(callee, ..) = self.raw() else {
            return None;
        };
        callee.gave_member(written, sigs)
    }

    /// Term peeled through all `Narrowed` and `Coerce` wrappers (`same_value`).
    #[must_use]
    pub fn bare(self) -> Built {
        let mut at = self.id;
        while let Some(of) = self.build.terms.get(at.0).kind.same_value() {
            at = of;
        }
        at
    }

    /// Term peeled through `Narrowed` wrappers alone.
    #[must_use]
    pub fn declared(self) -> Built {
        let mut at = self;
        while let Form::Narrowed(of) = at.raw() {
            at = self.build.term_ref(*of);
        }
        at.id
    }

    /// Unprimed place read by this term (peeling coercions, narrowings, and fields).
    #[must_use]
    pub fn place(self) -> Option<Place<Building>> {
        place_of::<Building>(self.id, |at| &self.build.terms.get(at.0).kind)
    }

    fn place_read(self) -> Option<(Place<Building>, Moment)> {
        if let Form::Primed(place) = self.bare_ref().raw() {
            return Some((place.clone(), Moment::Primed));
        }
        self.place().map(|place| (place, Moment::Now))
    }

    /// `Fact::Reads` recording that the place read by this term (before or after
    /// the step) has `ty`.
    #[must_use]
    pub fn reads_fact(self, ty: OpenTy) -> Option<Fact<Building>> {
        let (place, moment) = self.place_read()?;
        Some(Fact::Reads(place, moment, ty))
    }

    /// Narrowed type recorded in `facts` for the place read by this term when it
    /// differs from `self.ty()`.
    #[must_use]
    pub fn narrowed_ty(self, facts: &[Fact<Building>]) -> Option<OpenTy> {
        let (key_place, key_moment) = self.place_read()?;
        let ty = facts
            .iter()
            .rev()
            .find_map(|fact| fact.read_ty(&key_place, key_moment))?;
        (ty != self.ty()).then_some(ty)
    }

    /// Primed place extended by `field` when `bare()` is a primed place read.
    #[must_use]
    pub fn after_field(self, field: FieldId) -> Option<Place<Building>> {
        let Form::Primed(place) = self.bare_ref().raw() else {
            return None;
        };
        let mut place = place.clone();
        place.fields.push(field);
        Some(place)
    }

    /// Whether `bare()` is a primed place read after the step.
    #[must_use]
    pub fn reads_after(self) -> bool {
        matches!(self.bare_ref().raw(), Form::Primed(_))
    }

    /// The left of the equality or the membership the term is, with the type for `:∈`.
    #[must_use]
    pub fn stated_of(self) -> Option<(Built, Option<OpenTy>)> {
        match self.bare_ref().raw() {
            Form::Op(Operation::Equal(_, _, [left, _])) => Some((*left, None)),
            Form::Op(Operation::Member {
                elem: left,
                of: MemberIn::Type(ty, _),
                ..
            }) => Some((*left, Some(*ty))),
            _ => None,
        }
    }

    /// Whether the term is what a call leaves or gives: a primed place, `result` or `answer`,
    /// a field of one, or what a function reads of a primed place.
    #[must_use]
    pub fn is_left_by_call(self) -> bool {
        let term = self.bare_ref();
        match term.raw() {
            Form::Primed(_) => true,
            Form::Local(local) => self.build.gives(*local),
            Form::Op(Operation::Field(_, of)) => self.build.term_ref(*of).is_left_by_call(),
            Form::Call(_, _, args) => args
                .iter()
                .any(|arg| self.build.term_ref(*arg).reads_after()),
            _ => false,
        }
    }

    /// Symbol directly named by `bare()`: a `const` or `value` atom, a `Call`
    /// callee, or a `Field` read.
    #[must_use]
    pub fn refers(self) -> Option<Sym> {
        refers_of::<Building>(self.id, |at| &self.build.terms.get(at.0).kind)
    }

    pub(crate) fn named_atom(self) -> Option<Sym> {
        if let Form::Atom(atom) = self.bare_ref().raw() {
            Some(atom.symbol())
        } else {
            None
        }
    }

    /// The record and written text of a `from_text` record literal built from one text literal
    /// and defaults, none for any other term.
    pub(crate) fn as_from_text_lit(self) -> Option<(RecordId, Box<str>)> {
        let Form::Op(Operation::Make {
            of: Constructed::Record(record),
            spreads,
            fields,
        }) = self.bare_ref().raw()
        else {
            return None;
        };
        if !spreads.is_empty() {
            return None;
        }
        let mut lit = None;
        for (_, source) in fields {
            match source {
                FieldSource::Default => {}
                FieldSource::Given { term, .. } if lit.is_none() => {
                    let Form::Known(Written::Text(text)) =
                        self.build.term_ref(*term).bare_ref().raw()
                    else {
                        return None;
                    };
                    lit = Some(text.clone());
                }
                FieldSource::Given { .. }
                | FieldSource::Spread { .. }
                | FieldSource::Inherited(_) => {
                    return None;
                }
            }
        }
        lit.map(|text| (*record, text))
    }

    fn fieldless_variant(self) -> Option<VariantId> {
        if let Form::Op(Operation::Make {
            of: Constructed::Variant(variant),
            spreads,
            fields,
        }) = self.bare_ref().raw()
            && spreads.is_empty()
            && fields.is_empty()
        {
            Some(*variant)
        } else {
            None
        }
    }

    fn is_none(self) -> bool {
        matches!(self.bare_ref().raw(), Form::Known(Written::None))
    }

    /// Leaf conjuncts of `a ∧ b`, in order.
    #[must_use]
    pub fn conjuncts(self) -> Vec<Built> {
        let mut out = Vec::new();
        conjuncts_of::<Building>(self.id, &|at| &self.build.terms.get(at.0).kind, &mut out);
        out
    }

    /// Sides of `a = b`, where this term is `Operation::Equal`.
    #[must_use]
    pub fn equated(self) -> Option<(Built, Built)> {
        equated_of(self.raw())
    }

    /// Whether this term is a pair written out whose first part is `local`.
    #[must_use]
    pub fn is_entry_at(self, local: BuiltLocal) -> bool {
        let Form::Op(Operation::Tuple(items)) = self.bare_ref().raw() else {
            return false;
        };
        let [key, _] = **items else {
            return false;
        };
        matches!(self.build.term_ref(key).bare_ref().raw(), Form::Local(own) if *own == local)
    }

    /// `(place_term, narrowed_ty)` pairs learned when this condition holds (`true`)
    /// or fails (`false`), walking through coercions, `¬`, and logic operators.
    pub fn narrows(self, holds: bool, types: &mut Unifier<'_, '_>) -> Vec<(Built, OpenTy)> {
        let mut out = Vec::new();
        self.collect_narrows(holds, types, &mut out);
        out
    }

    fn collect_narrows(
        self,
        holds: bool,
        types: &mut Unifier<'_, '_>,
        out: &mut Vec<(Built, OpenTy)>,
    ) {
        if let Some(of) = self.raw().same_value() {
            self.build.term_ref(of).collect_narrows(holds, types, out);
        } else if let Form::Op(Operation::Not { of, .. }) = self.raw() {
            self.build.term_ref(*of).collect_narrows(!holds, types, out);
        } else if let Form::Op(Operation::Logic(op, [left, right])) = self.raw()
            && let Some((first, second)) = op.sides_when(holds)
        {
            self.build
                .term_ref(*left)
                .collect_narrows(first, types, out);
            self.build
                .term_ref(*right)
                .collect_narrows(second, types, out);
        } else if let Form::Op(Operation::Equal(_, _, [left, right])) = self.raw() {
            for (place, other) in [(*left, *right), (*right, *left)] {
                if let Some(narrower) = self.compared(place, other, holds, types) {
                    out.push((place, narrower));
                }
            }
        } else if let Form::Takes(cases) = self.raw()
            && let [(subject, pat)] = &cases[..]
        {
            let draft = self.build.pats.get(pat.0);
            let ty = if holds {
                Some(draft.takes)
            } else {
                draft.leaves
            };
            if let Some(ty) = ty {
                out.push((*subject, ty));
            }
        } else if let Form::Op(Operation::Member {
            elem,
            of: MemberIn::Type(ty, _),
            ..
        }) = self.raw()
        {
            let ty = *ty;
            let bare_elem = self.build.term_ref(*elem).bare_ref();
            let had = types.settle(bare_elem.ty());
            let narrowed = if !holds {
                types.arms_outside(had, ty)
            } else if types.within(ty, had) {
                Some(ty)
            } else {
                types
                    .sum_arms(had, ty)
                    .unwrap_or_else(|why| Some(types.open_mut().error(why)))
            };
            if let Some(narrowed) = narrowed {
                out.push((*elem, narrowed));
            }
        }
    }

    fn compared(
        self,
        place: Built,
        other: Built,
        same: bool,
        types: &mut Unifier<'_, '_>,
    ) -> Option<OpenTy> {
        let bare_place = self.build.term_ref(place).bare_ref();
        let ty = types.settle(bare_place.ty());
        let bare_other = self.build.term_ref(other).bare_ref();
        if let Some(variant) = bare_other.fieldless_variant() {
            types.variant_split(ty, variant, same)
        } else if !same && bare_other.is_none() {
            types.present(ty)
        } else {
            None
        }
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
        self.0.done_locals.get(&self.0.carried_as(of)).copied()
    }
}

impl CarryBuild for Roots<'_, '_, '_> {
    type Err = Infallible;

    fn term(&mut self, id: Built) -> Result<TermId, Infallible> {
        Ok(self.0.carry(id))
    }

    fn local(&mut self, id: BuiltLocal) -> Result<LocalId, Infallible> {
        Ok(self.0.carry_local(id))
    }

    fn pat(&mut self, id: BuiltPat) -> Result<PatId, Infallible> {
        Ok(self.0.carry_pat(id))
    }
}

struct Finish<'f, 't> {
    from: &'f Arena<TermSlot>,
    from_pats: &'f Arena<PatSlot>,
    from_locals: &'f Arena<LocalSlot>,
    same: &'f BTreeMap<BuiltLocal, BuiltLocal>,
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
        Ok(self.carry(id))
    }

    fn local(&mut self, id: BuiltLocal) -> Result<LocalId, Infer> {
        Ok(self.carry_local(id))
    }

    fn pat(&mut self, id: BuiltPat) -> Result<PatId, Infer> {
        Ok(self.carry_pat(id))
    }
}

impl fair_core_ids::MapStageId<fair_types::kind::Types<Infer>, TyForm<Infer>> for Finish<'_, '_> {
    type ToC = fair_types::kind::Types;
    type ToK = TyForm;
    type Err = Infer;

    fn id(&mut self, id: OpenTy) -> Result<TyId, Infer> {
        self.closing.close(id)
    }
}

impl MapVar<Infer, NoVar> for Finish<'_, '_> {
    type Err = Infer;

    fn var(&mut self, var: &Infer) -> Result<NoVar, Infer> {
        Err(*var)
    }
}

impl Finish<'_, '_> {
    fn carry(&mut self, id: Built) -> TermId {
        if let Some(done) = self.done.get(&id) {
            return *done;
        }
        let term = self.from.get(id.0).clone();
        let read = self.settled_on.remove(&id).unwrap_or_default();
        self.settled.extend(read);
        let failed = term.kind.error().cloned();
        let depth = self.under.len();
        self.under.extend(failed.clone());
        let mapped: Result<Form<Kept>, Infer> = MapParts::try_map_parts(&term.kind, self);
        self.under.truncate(depth);
        let kept = self
            .closing
            .kept(term.ty, mapped.ok(), term.at, failed.is_none(), &self.under);
        let carried = match kept {
            Ok((kind, ty)) => KeptTerm {
                kind,
                ty,
                at: term.at,
            },
            Err((ty, why)) => {
                let parts: Vec<Built> = term.kind.all_parts();
                let parts = parts.into_iter().map(|part| self.carry(part)).collect();
                KeptTerm {
                    kind: Form::Error(why, parts),
                    ty,
                    at: term.at,
                }
            }
        };
        let made = TermId(self.terms.alloc(carried));
        self.done.insert(id, made);
        made
    }

    fn carried_as(&self, id: BuiltLocal) -> BuiltLocal {
        self.same.get(&id).copied().unwrap_or(id)
    }

    fn carry_local(&mut self, id: BuiltLocal) -> LocalId {
        let id = self.carried_as(id);
        if let Some(done) = self.done_locals.get(&id) {
            return *done;
        }
        let local = self.from_locals.get(id.0);
        let kept = self
            .closing
            .kept(local.ty, Some(()), local.meta.at, false, &self.under);
        let (Ok(((), ty)) | Err((ty, _))) = kept;
        let made = LocalId(self.locals.alloc(KeptLocal {
            meta: local.meta.clone(),
            ty,
        }));
        self.done_locals.insert(id, made);
        made
    }

    fn carry_pat(&mut self, id: BuiltPat) -> PatId {
        if let Some(done) = self.done_pats.get(&id) {
            return *done;
        }
        let draft = self.from_pats.get(id.0).clone();
        self.settled.extend(draft.names);
        let at = draft.at;
        let mapped: Result<Pat<Kept>, Infer> = MapParts::try_map_parts(&draft.kind, self);
        let kind = if let Ok(pat) = mapped {
            if let Pat::Error(why) = &pat {
                self.failed_pats.push((at, why.clone()));
            }
            pat
        } else {
            let why = self.closing.unsolved(&self.under, at);
            self.failed_pats.push((at, why.clone()));
            Pat::Error(why)
        };
        let made = PatId(self.pats.alloc(KeptPat { kind, at }));
        self.done_pats.insert(id, made);
        made
    }

    fn meets(&mut self, owes: &OwesEntry) -> Result<Vec<Obligation>, Reported> {
        let Some(value) = self.done.get(&owes.value).copied() else {
            return Ok(Vec::new());
        };
        let term = self.terms.get(value.0);
        let at = term.at;
        if term.kind.error().is_some() {
            return Ok(Vec::new());
        }
        let asks = self.closing.asks(owes.want, at, &self.under)?;
        let asked: Vec<Ask> = match &owes.owed {
            AskHow::Read { have, how } => {
                let had = self.closing.asks(*have, at, &self.under)?;
                let new = |ask: &Ask| how.contains(&ask.refine) && !had.contains(ask);
                asks.into_iter().filter(new).collect()
            }
            AskHow::Whole => asks
                .into_iter()
                .filter(|ask| {
                    ask.path.is_empty()
                        || matches!(
                            ask.path.as_slice(),
                            [fair_types::asks::PartStep::Variant(_)]
                        )
                })
                .collect(),
            AskHow::Every => asks,
            AskHow::Stated(stated) => {
                let stated = self.closing.stated(*stated);
                let is_stated = |ask: &Ask| stated.iter().any(|one| one.refine == ask.refine);
                asks.into_iter().filter(is_stated).collect()
            }
        };
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let facts: Result<Box<[Fact<Kept>]>, Infer> = owes
            .facts
            .iter()
            .map(|f| MapParts::try_map_parts(f, self))
            .collect();
        let facts = facts.map_err(|_| self.closing.unsolved(&self.under, at))?;
        let each = asked.into_iter().map(|ask| Obligation {
            value,
            ask,
            facts: facts.clone(),
            arose: owes.arose,
        });
        Ok(each.collect())
    }

    fn holes(&mut self, template: &HoledEntry) -> Result<(), Reported> {
        let Some(value) = self.done.get(&template.value).copied() else {
            return Ok(());
        };
        let at = self.terms.get(value.0).at;
        self.closing.resolve_holes(
            at,
            &template.holes,
            &template.holes_at,
            &self.under,
            &mut self.settled,
        )
    }
}
