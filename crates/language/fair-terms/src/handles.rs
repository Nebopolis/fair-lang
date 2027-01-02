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
    Callable, ConstId, FieldId, Group as _, Holder, ParamId, RecordId, Sym, Symbols, ValueId,
    VariantId,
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
    Test, TypeArg, Undecided, Version, Viewed, Written, conjuncts_of, equated_of, refers_of,
};
use crate::ops::{Arith, Binding, Keyed, Logic, Modal, Ordered, SetMade, TemporalOp};
use crate::{Op, ReadDepth};

mod lookup;
pub use lookup::{LookupCall, LookupKey};

impl crate::Arm<Viewed<'_>> {
    /// Whether no value both arms take: at some subject they test different variants, truths or
    /// list lengths.
    #[must_use]
    pub fn disjoint(&self, other: &Self) -> bool {
        self.pats
            .iter()
            .zip(other.pats.iter())
            .any(|(x, y)| match (x.form(), y.form()) {
                (
                    Pat::Test(Test::Arm(Constructed::Variant(v), _), _),
                    Pat::Test(Test::Arm(Constructed::Variant(w), _), _),
                ) => v != w,
                (
                    Pat::Test(Test::Written(Written::Truth(p)), _),
                    Pat::Test(Test::Written(Written::Truth(q)), _),
                ) => p != q,
                (Pat::Test(Test::List(xs, None), _), Pat::Test(Test::List(ys, None), _)) => {
                    xs.len() != ys.len()
                }
                (Pat::Test(Test::List(xs, None), _), Pat::Test(Test::List(ys, Some(_)), _))
                | (Pat::Test(Test::List(ys, Some(_)), _), Pat::Test(Test::List(xs, None), _)) => {
                    xs.len() < ys.len()
                }
                _ => false,
            })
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
        if errors.is_empty() {
            BodyState::Sound
        } else {
            BodyState::Failed(Errors(errors.into()))
        }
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
        Ok(id)
    }
}

impl MapVar<NoVar, NoVar> for ViewingTerms<'_> {
    type Err = Infallible;

    fn var(&mut self, var: &NoVar) -> Result<NoVar, Infallible> {
        Ok(*var)
    }
}

/// Direct dependencies of a pure, total, single-state body.
#[derive(Clone, Debug, Default)]
pub struct PureBodyDeps {
    /// Direct callees named in this body: each a function, an op of a type or a
    /// provider's definition.
    pub calls: Vec<Callable>,
    /// Direct `const` and declared `value` atoms named in this body.
    pub atoms: Vec<Atom>,
    /// Record or variant fields whose default body this body constructs.
    pub defaults: Vec<FieldId>,
    /// Types whose values or refinements this body tests or ranges over.
    pub types: Vec<TyId>,
}

/// What one term reads that another body gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyRead {
    /// What a call gives.
    Call(Callee),
    /// The const or the declared value it names.
    Named(Atom),
    /// The default of a field it leaves out.
    Default(FieldId),
    /// The values of a type it ranges over.
    Each(TyId),
    /// What a type asks of a value, which it tests for the type.
    Tested(TyId),
    /// The type that a call of this gives one of its type parameters.
    Filled(Callee, TyId),
    /// The declared value that a name names, read as this record.
    ByName(RecordId),
}

impl BodyRead {
    /// What a term of the form `kind` reads itself, and not what its parts or its patterns
    /// read.
    fn of(kind: &Form<Kept>) -> Vec<BodyRead> {
        match kind {
            Form::Call(callee, types, _) => {
                let types = types.iter().filter_map(TypeArg::ty);
                let filled = types.map(|ty| BodyRead::Filled(*callee, ty));
                std::iter::once(BodyRead::Call(*callee))
                    .chain(filled)
                    .collect()
            }
            Form::Atom(atom) => vec![BodyRead::Named(*atom)],
            Form::Op(Operation::Make { fields, .. }) => {
                let default = |(field, source): &(_, FieldSource<_>)| {
                    matches!(source, FieldSource::Default | FieldSource::Inherited(_))
                        .then_some(BodyRead::Default(*field))
                };
                fields.iter().filter_map(default).collect()
            }
            Form::Op(Operation::Member {
                of: MemberIn::Type(ty, _),
                ..
            }) => vec![BodyRead::Tested(*ty)],
            Form::Op(Operation::Coerce(how, _)) => {
                how.names_read().into_iter().map(BodyRead::ByName).collect()
            }
            Form::Binder(
                Binder::Value {
                    over: Domain::Type(ty),
                    ..
                }
                | Binder::ByKeys {
                    over: Domain::Type(ty),
                    ..
                },
            ) => vec![BodyRead::Each(*ty)],
            Form::Known(_)
            | Form::Op(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Gave(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => Vec::new(),
        }
    }
}

impl PureBodyDeps {
    /// Adds what a term of the form `kind` names, none where the term is not pure.
    fn add(&mut self, kind: &Form<Kept>) -> Option<()> {
        if matches!(
            kind,
            Form::Held(_)
                | Form::Primed(_)
                | Form::Gave(_)
                | Form::Temporal(_)
                | Form::Undecided(_)
                | Form::Error(..)
        ) {
            return None;
        }
        for read in BodyRead::of(kind) {
            match read {
                BodyRead::Call(callee) if callee.depth().one_state() => {
                    self.calls.push(callee.callable()?);
                }
                BodyRead::Call(_) => return None,
                BodyRead::Named(atom) => self.atoms.push(atom),
                BodyRead::Default(field) => self.defaults.push(field),
                BodyRead::Each(ty) | BodyRead::Tested(ty) => self.types.push(ty),
                BodyRead::Filled(..) | BodyRead::ByName(_) => {}
            }
        }
        Some(())
    }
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
    /// What [`TermRef::rests_on_facts`] says it of.
    pub(crate) resting: BTreeSet<TermId>,
    /// Each term that a rule states an outcome by.
    pub(crate) outcomes: BTreeSet<TermId>,
    pub(crate) state: BodyState,
}

/// What a rule says that a place a call leaves, or what the call gives, becomes.
#[derive(Clone, Copy, Debug)]
pub enum Becomes<'b> {
    /// The value of the term: `x' := e`.
    Value(TermRef<'b>),
    /// Any value of the type: `x' :∈ T`.
    Any(TyId),
}

/// Each term of a body that may be of its type only by what holds where it stands: one that
/// owes something the body shows by that, one read as of a narrower type by that, a name
/// that a pattern or a binder gives a part of such a value, and each term over one.
pub(crate) fn resting(
    terms: &Arena<KeptTerm>,
    pats: &Arena<KeptPat>,
    meets: &[Obligation],
) -> BTreeSet<TermId> {
    let owing = meets.iter().filter(|owed| !owed.facts.is_empty());
    let mut resting: BTreeSet<TermId> = owing.map(|owed| owed.value).collect();
    let mut names: BTreeSet<LocalId> = BTreeSet::new();
    let named_by = |pat: &PatId| {
        let (mut found, mut open) = (Vec::new(), vec![*pat]);
        while let Some(pat) = open.pop() {
            let form = &pats.get(pat.0).kind;
            found.extend(Parts::<LocalId>::all_parts(form));
            open.extend(Parts::<PatId>::all_parts(form));
        }
        found
    };
    loop {
        let found = (resting.len(), names.len());
        for id in terms.ids() {
            let form = &terms.get(id).kind;
            let rests = |of: &TermId| resting.contains(of);
            match form {
                // A pattern test names what the terms beside it read where it holds.
                Form::Takes(tests) => {
                    names.extend(tests.iter().flat_map(|(_, pat)| named_by(pat)));
                }
                Form::Match(of, arms) if of.iter().any(rests) => {
                    names.extend(arms.iter().flat_map(|arm| &arm.pats).flat_map(named_by));
                }
                Form::Binder(
                    Binder::Value { vars, over, .. } | Binder::ByKeys { vars, over, .. },
                ) if Parts::<TermId>::all_parts(over).iter().any(rests) => {
                    names.extend(vars);
                }
                _ => {}
            }
            let is_read = matches!(form, Form::Local(_) | Form::Primed(_));
            let mut read = Parts::<LocalId>::all_parts(form).into_iter();
            if matches!(form, Form::Narrowed(_))
                || (is_read && read.any(|local| names.contains(&local)))
                || Parts::<TermId>::all_parts(form).iter().any(rests)
            {
                resting.insert(TermId(id));
            }
        }
        if found == (resting.len(), names.len()) {
            return resting;
        }
    }
}

impl Terms {
    /// The declaration whose line writes the body.
    #[must_use]
    pub const fn owner(&self) -> Sym {
        self.owner
    }

    /// Each obligation the body's values owe, in order.
    pub fn owed(&self) -> impl Iterator<Item = Owed<'_>> {
        self.meets.iter().map(move |obligation| Owed {
            terms: self,
            value: self.term(obligation.value),
            ask: &obligation.ask,
            arose: &obligation.arose,
            obligation,
        })
    }

    /// The error the body is shown by, none where the body is sound.
    #[must_use]
    pub fn error(&self) -> Option<&Reported> {
        match &self.state {
            BodyState::Sound => None,
            BodyState::Failed(errors) => errors.0.first(),
        }
    }

    /// Holds `why` as an error of the body, after those it holds.
    pub fn fails(&mut self, why: Reported) {
        let mut errors = match &self.state {
            BodyState::Sound => Vec::new(),
            BodyState::Failed(errors) => errors.0.to_vec(),
        };
        errors.push(why);
        self.state = BodyState::of(errors);
    }

    /// Everything a term of this body, or a value a pattern of it tests, reads that
    /// another body gives, each with where.
    pub fn bodies_read(&self) -> impl Iterator<Item = (BodyRead, NodeRef)> + '_ {
        let by_terms = self.arena.ids().flat_map(move |id| {
            let term = self.arena.get(id);
            let read = BodyRead::of(&term.kind).into_iter();
            read.map(|read| (read, term.at))
        });
        let by_pats = self.pats.ids().filter_map(move |id| {
            let pat = self.pats.get(id);
            Some((BodyRead::Tested(pat.kind.tested()?), pat.at))
        });
        by_terms.chain(by_pats)
    }

    /// Each `const` symbol referenced by any term in this body (including pattern value tests).
    pub fn const_refs(&self) -> impl Iterator<Item = ConstId> + '_ {
        self.bodies_read().filter_map(|(read, _)| match read {
            BodyRead::Named(Atom::Const(of)) => Some(of),
            BodyRead::Named(Atom::Value(_))
            | BodyRead::Call(_)
            | BodyRead::Default(_)
            | BodyRead::Each(_)
            | BodyRead::Tested(_)
            | BodyRead::Filled(..)
            | BodyRead::ByName(_) => None,
        })
    }

    /// Collects direct call, `const`/`value`, and default-field dependencies of a
    /// sound, pure, single-state body. Returns `None` if the body holds an error
    /// or any term that reads state, primed places, step results, temporal runs,
    /// calls that a step makes or that only a contract tells of, or undecided
    /// choices/holes.
    #[must_use]
    pub fn pure_deps(&self) -> Option<PureBodyDeps> {
        if !matches!(self.state, BodyState::Sound) {
            return None;
        }
        let mut deps = PureBodyDeps::default();
        for id in self.arena.ids() {
            deps.add(&self.arena.get(id).kind)?;
        }
        for id in self.pats.ids() {
            match &self.pats.get(id).kind {
                Pat::Error(_) => return None,
                Pat::Test(Test::InType(_, ty), _) => deps.types.push(*ty),
                _ => {}
            }
        }
        Some(deps)
    }

    /// Each root expression of the body, in the order written.
    pub fn roots(&self) -> impl Iterator<Item = TermRef<'_>> + '_ {
        self.roots.iter().map(move |id| self.term(*id))
    }

    /// The written node and error of each term under the body's roots,
    /// stopping at each error term. Lowered `≠` and `∉` place a synthetic
    /// `Not` wrapper at the same node as its operand, which is skipped so each
    /// written comparison counts once.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeRef, Option<&Reported>)> + '_ {
        self.roots()
            .flat_map(TermRef::descendants)
            .filter(|term| !term.is_lowered_negation())
            .map(|term| (term.at(), term.error()))
    }

    /// Every allocated term's node and error, including subterms carried under
    /// an error term, for settling unread names.
    pub fn all_term_nodes(&self) -> impl Iterator<Item = (NodeRef, Option<&Reported>)> + '_ {
        self.arena.ids().map(move |id| {
            let term = self.arena.get(id);
            (term.at, term.kind.error())
        })
    }

    /// The term `id` of the body.
    #[must_use]
    pub const fn term(&self, id: TermId) -> TermRef<'_> {
        TermRef { body: self, id }
    }

    /// The pattern `id` of the body.
    #[must_use]
    pub const fn pat(&self, id: PatId) -> PatRef<'_> {
        PatRef { terms: self, id }
    }

    /// The local `id` of the body.
    #[must_use]
    pub const fn local(&self, id: LocalId) -> LocalRef<'_> {
        LocalRef { id, terms: self }
    }

    /// Each local of the body.
    pub fn locals(&self) -> impl Iterator<Item = LocalRef<'_>> + '_ {
        self.locals.ids().map(move |id| self.local(LocalId(id)))
    }

    /// The local the form binds as `form`, where the body has one.
    #[must_use]
    pub fn form_local(&self, form: FormLocal) -> Option<LocalRef<'_>> {
        let locals = &self.locals;
        locals.ids().find_map(|id| {
            matches!(
                locals.get(id).meta.bound_by,
                LocalBinding::Declared(declared) if declared.form() == Some(form)
            )
            .then(|| self.local(LocalId(id)))
        })
    }

    /// Every direct `Form::Call` in the body, those under an error term too.
    pub fn calls(&self) -> impl Iterator<Item = CallRef<'_>> + '_ {
        (self.arena.ids()).filter_map(move |id| self.term(TermId(id)).as_call())
    }

    /// Every direct `Form::Call` in the body, with the node it was written at.
    pub fn calls_written(&self) -> impl Iterator<Item = (Callee, NodeRef)> + '_ {
        self.calls().map(|call| (call.callee, call.term.at()))
    }

    /// Every type the body writes: one ranged over by a binder (`∀`, `∃`, `each`,
    /// `count`, `min`, `max`), and one given to a call.
    pub fn types_written(&self) -> impl Iterator<Item = TyId> + '_ {
        self.arena.ids().filter_map(move |id| {
            if let Form::Binder(
                Binder::Value {
                    over: Domain::Type(ty),
                    ..
                }
                | Binder::ByKeys {
                    over: Domain::Type(ty),
                    ..
                },
            )
            | Form::Known(Written::Type(ty)) = &self.arena.get(id).kind
            {
                Some(*ty)
            } else {
                None
            }
        })
    }

    /// Every type that a test, `x ∈ T`, or a case, `∈ T`, of the body tests a value against,
    /// together with the type of each value so tested.
    pub fn types_tested(&self) -> impl Iterator<Item = TyId> + '_ {
        let mut types = Vec::new();
        for id in self.arena.ids() {
            match &self.arena.get(id).kind {
                Form::Op(Operation::Member {
                    elem,
                    of: MemberIn::Type(ty, _),
                    ..
                }) => types.extend([*ty, self.arena.get(elem.0).ty]),
                Form::Match(subjects, arms) => {
                    for arm in arms {
                        for (&s, &p) in subjects.iter().zip(arm.pats.iter()) {
                            if self.pat_tests_type(p) {
                                types.push(self.arena.get(s.0).ty);
                            }
                        }
                    }
                }
                Form::Takes(pairs) => {
                    for &(s, p) in pairs {
                        if self.pat_tests_type(p) {
                            types.push(self.arena.get(s.0).ty);
                        }
                    }
                }
                _ => {}
            }
        }
        types.extend(
            (self.pats.ids()).filter_map(|id| match &self.pats.get(id).kind {
                Pat::Test(Test::InType(_, ty), _) => Some(*ty),
                _ => None,
            }),
        );
        types.into_iter()
    }

    fn pat_tests_type(&self, root: PatId) -> bool {
        let mut stack = vec![root];
        while let Some(pat) = stack.pop() {
            let kind = &self.pats.get(pat.0).kind;
            if matches!(kind, Pat::Test(Test::InType(..), _)) {
                return true;
            }
            stack.extend(Parts::<PatId>::all_parts(kind));
        }
        false
    }

    /// The type of each value that the body reads as one of another type, with how.
    pub fn coerced(&self) -> impl Iterator<Item = (TyId, &Coercion)> + '_ {
        (self.arena.ids()).filter_map(|id| match &self.arena.get(id).kind {
            Form::Op(Operation::Coerce(how, of)) => Some((self.arena.get(of.0).ty, how)),
            _ => None,
        })
    }

    /// The type of each term and of each local of the body.
    pub fn types_read(&self) -> impl Iterator<Item = TyId> + '_ {
        let terms = self.arena.ids().map(|id| self.arena.get(id).ty);
        terms.chain(self.locals.ids().map(|id| self.locals.get(id).ty))
    }

    /// Whether a pattern of the body tests a value for `none`.
    #[must_use]
    pub fn tests_none(&self) -> bool {
        let none = |pat: &KeptPat| matches!(pat.kind, Pat::Test(Test::Written(Written::None), _));
        self.pats.ids().any(|id| none(self.pats.get(id)))
    }

    /// Every direct `Form::Computed` operation in the body.
    pub fn computed_ops(&self) -> impl Iterator<Item = crate::Op> + '_ {
        self.arena.ids().filter_map(move |id| {
            if let Form::Computed(op, ..) = &self.arena.get(id).kind {
                Some(*op)
            } else {
                None
            }
        })
    }

    /// Every field a term in the body reads directly.
    pub fn fields_read(&self) -> impl Iterator<Item = FieldId> + '_ {
        self.arena.ids().filter_map(move |id| {
            if let Form::Op(Operation::Field(field, _)) = &self.arena.get(id).kind {
                Some(*field)
            } else {
                None
            }
        })
    }

    /// Whether every term in the body reads one state alone.
    #[must_use]
    pub fn reads_state_only(&self) -> bool {
        self.arena
            .ids()
            .all(|id| self.arena.get(id).kind.depth() == ReadDepth::State)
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
        std::ptr::eq(self.obligation, other.obligation)
    }
}

impl Eq for Owed<'_> {}

impl std::hash::Hash for Owed<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.obligation, state);
    }
}

impl std::fmt::Debug for Owed<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.obligation.fmt(f)
    }
}

impl<'b> Owed<'b> {
    /// What holds where the value stands, outermost first, viewed as handles.
    #[must_use]
    pub fn facts(self) -> Vec<Fact<Viewed<'b>>> {
        let mut view = ViewingTerms(self.terms);
        self.obligation
            .facts
            .iter()
            .map(|fact| fact.map_parts(&mut view))
            .collect()
    }

    /// Each condition `Fact::Holds` states holds directly where the value stands.
    pub fn held_terms(self) -> impl Iterator<Item = TermRef<'b>> + use<'b> {
        let terms = self.terms;
        self.obligation.facts.iter().filter_map(move |fact| {
            if let Fact::Holds(cond) = fact {
                Some(terms.term(*cond))
            } else {
                None
            }
        })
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
        std::ptr::eq(self.body, other.body) && self.id == other.id
    }
}

impl Eq for TermRef<'_> {}

impl Diagnosed for TermRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl LaterPart for TermRef<'_> {}

impl<'b> Parts<TermRef<'b>> for TermRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(TermRef<'b>)) {
        each(*self);
    }
}

impl<'b> Parts<LocalRef<'b>> for TermRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(LocalRef<'b>)) {}
}

impl<'b> Parts<PatRef<'b>> for TermRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(PatRef<'b>)) {}
}

/// A pattern of a body, where it is read.
#[derive(Clone, Copy, Debug)]
pub struct PatRef<'b> {
    pub(crate) terms: &'b Terms,
    pub(crate) id: PatId,
}

impl PartialEq for PatRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.terms, other.terms) && self.id == other.id
    }
}

impl Eq for PatRef<'_> {}

impl Diagnosed for PatRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl LaterPart for PatRef<'_> {}

impl<'b> Parts<PatRef<'b>> for PatRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(PatRef<'b>)) {
        each(*self);
    }
}

impl<'b> Parts<TermRef<'b>> for PatRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(TermRef<'b>)) {}
}

impl<'b> Parts<LocalRef<'b>> for PatRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(LocalRef<'b>)) {}
}

/// A local of a body, where it is read.
#[derive(Clone, Copy, Debug)]
pub struct LocalRef<'b> {
    pub(crate) id: LocalId,
    pub(crate) terms: &'b Terms,
}

impl PartialEq for LocalRef<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.terms, other.terms) && self.id == other.id
    }
}

impl Eq for LocalRef<'_> {}

impl Diagnosed for LocalRef<'_> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl LaterPart for LocalRef<'_> {}

impl<'b> Parts<LocalRef<'b>> for LocalRef<'b> {
    fn parts(&self, each: &mut dyn FnMut(LocalRef<'b>)) {
        each(*self);
    }
}

impl<'b> Parts<TermRef<'b>> for LocalRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(TermRef<'b>)) {}
}

impl<'b> Parts<PatRef<'b>> for LocalRef<'b> {
    fn parts(&self, _: &mut dyn FnMut(PatRef<'b>)) {}
}

impl<'b> LocalRef<'b> {
    /// Its written name.
    #[must_use]
    pub fn name(self) -> &'b Name {
        &self.terms.locals.get(self.id.0).meta.name
    }

    /// Where it was written.
    #[must_use]
    pub fn at(self) -> NodeRef {
        self.terms.locals.get(self.id.0).meta.at
    }

    /// Its kept type.
    #[must_use]
    pub fn ty(self) -> TyId {
        self.terms.locals.get(self.id.0).ty
    }

    /// What binds this local.
    #[must_use]
    pub fn bound_by(self) -> LocalBinding {
        self.terms.locals.get(self.id.0).meta.bound_by
    }

    /// The symbol of the declaration or local it binds.
    #[must_use]
    pub fn symbol(self) -> Sym {
        self.terms.locals.get(self.id.0).meta.bound_by.symbol()
    }

    /// Whether it stands for the instance a machine runs over.
    #[must_use]
    pub fn binds_instance(self) -> bool {
        self.terms
            .locals
            .get(self.id.0)
            .meta
            .bound_by
            .root()
            .is_instance()
    }
}

impl<'b> PatRef<'b> {
    /// Its viewed form.
    #[must_use]
    pub fn form(self) -> Pat<Viewed<'b>> {
        self.terms
            .pats
            .get(self.id.0)
            .kind
            .map_parts(&mut ViewingTerms(self.terms))
    }

    /// The node it was read from.
    #[must_use]
    pub fn at(self) -> NodeRef {
        self.terms.pats.get(self.id.0).at
    }

    /// Each local it binds, in the order it is written.
    #[must_use]
    pub fn binds(self) -> Vec<LocalRef<'b>> {
        let mut out = Vec::new();
        let mut open = vec![self];
        while let Some(pat) = open.pop() {
            let mut parts = Vec::new();
            match pat.form() {
                Pat::Bind(local) | Pat::Test(Test::InType(Some(local), _), _) => out.push(local),
                Pat::Any(alternatives) => parts.extend(alternatives),
                Pat::Test(Test::Arm(_, fields), _) => parts.extend(fields.iter().map(|&(_, p)| p)),
                Pat::Test(Test::List(items, rest), _) => {
                    parts.extend(items);
                    parts.extend(rest);
                }
                Pat::Test(Test::Tuple(items), _) => parts.extend(items),
                Pat::Test(
                    Test::Value(_) | Test::Written(_) | Test::Number(..) | Test::InType(None, _),
                    _,
                )
                | Pat::Wild
                | Pat::Error(_) => {}
            }
            open.extend(parts.into_iter().rev());
        }
        out
    }

    /// Raw kept pattern form.
    fn raw(self) -> &'b Pat<Kept> {
        &self.terms.pats.get(self.id.0).kind
    }

    /// Whether the pattern can fail on a value of its type.
    ///
    /// # Errors
    /// The pattern, or a pattern under it, is an error.
    pub fn refutable(self) -> Result<bool, Reported> {
        match self.raw() {
            Pat::Wild | Pat::Bind(_) => Ok(false),
            Pat::Test(test, _) => match test {
                Test::Arm(Constructed::Record(_), fields) => self.any_refutable(fields),
                Test::Arm(Constructed::Variant(_), _)
                | Test::Value(_)
                | Test::Written(_)
                | Test::Number(..)
                | Test::InType(..)
                | Test::List(..)
                | Test::Tuple(_) => Ok(true),
            },
            Pat::Any(_) => Ok(true),
            Pat::Error(why) => Err(why.clone()),
        }
    }

    fn any_refutable(self, fields: &[(FieldId, PatId)]) -> Result<bool, Reported> {
        let mut tests = false;
        for (_, field) in fields {
            tests |= self.terms.pat(*field).refutable()?;
        }
        Ok(tests)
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
        match self.raw() {
            Pat::Wild | Pat::Bind(_) => Ok((events.to_vec(), false)),
            Pat::Test(test, _) => match test {
                Test::Arm(Constructed::Variant(variant), fields) => {
                    let tests = self.any_refutable(fields)?;
                    Ok((vec![*variant], tests))
                }
                Test::InType(_, ty) => {
                    let ty = types.ty(*ty);
                    let held = events
                        .iter()
                        .copied()
                        .filter(|one| ty.takes_variant(*one, symbols))
                        .collect();
                    // Its form alone does not say which events meet a refinement.
                    Ok((held, ty.refined_within()))
                }
                Test::Value(_) => Ok((events.to_vec(), true)),
                Test::Arm(Constructed::Record(_), _)
                | Test::Written(_)
                | Test::Number(..)
                | Test::List(..)
                | Test::Tuple(_) => Ok((Vec::new(), false)),
            },
            Pat::Any(each) => {
                let (mut on, mut tests) = (Vec::new(), false);
                for one in each {
                    let (taken, test) = self
                        .terms
                        .pat(*one)
                        .takes_events((types, symbols), events)?;
                    on.extend(taken);
                    tests |= test;
                }
                on.sort_unstable();
                on.dedup();
                Ok((on, tests))
            }
            Pat::Error(why) => Err(why.clone()),
        }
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
        self.path.fields.is_empty()
    }

    /// Its viewed [`Place`].
    #[must_use]
    pub fn viewed(&self) -> Place<Viewed<'b>> {
        self.path.map_parts(&mut ViewingTerms(self.terms))
    }

    /// Where the place is rooted beyond the body, with the fields read of it;
    /// none where its local is bound inside the body alone.
    #[must_use]
    pub fn rooted(&self) -> Option<(Rooted, &[FieldId])> {
        let rooted = match self.path.root {
            PlaceRoot::Held(held) => Rooted::Held(held),
            PlaceRoot::Local(local) => match self.terms.locals.get(local.0).meta.bound_by.root() {
                LocalRoot::Instance => Rooted::Instance,
                LocalRoot::Param(param) => Rooted::Param(param),
                LocalRoot::Answering => Rooted::Answering,
                LocalRoot::Input(index) => Rooted::Input(index),
                LocalRoot::Own => return None,
            },
        };
        Some((rooted, &self.path.fields))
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
        let body = self.term.body;
        self.args.iter().map(move |arg| body.term(*arg))
    }

    /// The place among `params` of the one that each argument is the value of.
    ///
    /// # Errors
    /// It is the value of none, but of this term.
    pub fn places(
        self,
        params: &[LocalRef<'b>],
    ) -> impl Iterator<Item = Result<usize, TermRef<'b>>> {
        self.args().map(TermRef::same_value).map(|arg| {
            let place = match arg.raw_kind() {
                Form::Local(local) => params.iter().position(|one| one.id == *local),
                _ => None,
            };
            place.ok_or(arg)
        })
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
    /// Each place read directly before the step.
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
    let mut fields = Vec::new();
    let mut at = kind(term);
    let root = loop {
        if let Some(of) = at.same_value() {
            at = kind(of);
        } else if let Form::Op(Operation::Field(field, of)) = at {
            fields.push(*field);
            at = kind(*of);
        } else if let Form::Local(local) = at {
            break PlaceRoot::Local(*local);
        } else if let Form::Held(held) = at {
            break PlaceRoot::Held(*held);
        } else {
            return None;
        }
    };
    fields.reverse();
    Some(Place { root, fields })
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
        matches!(
            self,
            ExpandDomain::Members | ExpandDomain::Values(_) | ExpandDomain::Ints(..)
        )
    }
}

/// Decides whether a binder's domain expands member by member: the one answer
/// both [`TermRef::reads_calls`] and `fair-interp`'s binder evaluation ask,
/// and the one place [`SignedFiles::lists_values`] and the integer range bound
/// are checked.
#[must_use]
pub fn expand_domain(domain: KnownDomain<'_>, types: &SignedFiles) -> ExpandDomain {
    match domain {
        KnownDomain::SetLiteral | KnownDomain::Collection { known: true } => ExpandDomain::Members,
        KnownDomain::Type(ty) if types.lists_values(ty) => ExpandDomain::Values(ty),
        // A range of ratios with whole ends still holds the ratios between.
        KnownDomain::Range(of, Some(Value::Num(low)), Some(Value::Num(high)))
            if types.holds_ints(of) =>
        {
            let (Some(lo), Some(hi)) = (low.as_int(), high.as_int()) else {
                return ExpandDomain::Open;
            };
            let few = i128::try_from(MOST_RANGE_INSTANCES).unwrap_or(0);
            if hi.saturating_sub(lo) >= few {
                return ExpandDomain::Open;
            }
            ExpandDomain::Ints(lo, hi)
        }
        KnownDomain::Collection { known: false }
        | KnownDomain::Type(_)
        | KnownDomain::Range(..) => ExpandDomain::Open,
    }
}

/// Universal quantification over values of a type (`∀ vars ∈ ty (where filter)? · body`).
#[derive(Clone, Copy, Debug)]
pub struct QuantifiedType<'b> {
    terms: &'b Terms,
    vars: &'b [LocalId],
    /// Type whose values it ranges over.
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
        let term = self.other.peel();
        if !matches!(signed.types().num(term.ty()), fair_types::num::NumType::Is(kind) if kind.whole())
        {
            return None;
        }
        term.written(signed.names(), signed)?
            .whole()?
            .as_num()?
            .as_int()
    }

    /// Whether this exact term supplies the threshold.
    #[must_use]
    pub fn is_operand(self, term: TermRef<'_>) -> bool {
        self.other.peel() == term
    }

    /// Whether reaching a strict guard's claim requires the local on this side.
    #[must_use]
    pub fn requires(self, side: Ordering) -> bool {
        let Form::Op(Operation::Order(order, _, [a, b])) = self.comparison.raw_kind() else {
            return false;
        };
        let (less, _) = order.ordered(*a, *b);
        let required = if less == self.other.id {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        self.guard && order.strict() && required == side
    }
}

impl<'b> QuantifiedType<'b> {
    /// Bound variables, in order.
    pub fn vars(self) -> impl ExactSizeIterator<Item = LocalRef<'b>> + use<'b> {
        self.vars.iter().map(move |var| self.terms.local(*var))
    }

    /// Direct thresholds in the filter and claim, where no further binder or arithmetic
    /// requires reasoning about combinations or derived values.
    #[must_use]
    pub fn direct_thresholds(self, local: LocalRef<'b>) -> Option<Vec<Threshold<'b>>> {
        let mut guards = self
            .filter
            .into_iter()
            .flat_map(TermRef::conjuncts)
            .collect::<Vec<_>>();
        let mut claims = self.body.conjuncts();
        while let Some(claim) = claims.pop() {
            if let Form::Op(Operation::Logic(Logic::Implies, [given, then])) =
                claim.peel().raw_kind()
            {
                guards.extend(self.terms.term(*given).conjuncts());
                claims.extend(self.terms.term(*then).conjuncts());
            }
        }
        let guards: BTreeSet<_> = guards.into_iter().map(|term| term.peel().id).collect();
        let mut thresholds = Vec::new();
        for comparison in self
            .filter
            .into_iter()
            .chain([self.body])
            .flat_map(TermRef::descendants)
        {
            if matches!(
                comparison.raw_kind(),
                Form::Binder(_) | Form::Op(Operation::Arith(..))
            ) {
                return None;
            }
            let Some([a, b]) = comparison.comparison_sides() else {
                continue;
            };
            let other = if a.is_read_of(local) {
                b
            } else if b.is_read_of(local) {
                a
            } else {
                continue;
            };
            thresholds.push(Threshold {
                comparison,
                other,
                guard: guards.contains(&comparison.id),
            });
        }
        Some(thresholds)
    }
}

impl<'b> TermRef<'b> {
    /// The [`Terms`] body that owns this term.
    #[must_use]
    pub const fn body(self) -> &'b Terms {
        self.body
    }

    fn raw_kind(self) -> &'b Form<Kept> {
        &self.body.arena.get(self.id.0).kind
    }

    fn is_lowered_negation(self) -> bool {
        matches!(
            self.raw_kind(),
            Form::Op(Operation::Not { lowered: true, .. })
        )
    }

    /// Its viewed core form.
    #[must_use]
    pub fn form(self) -> Form<Viewed<'b>> {
        self.raw_kind().map_parts(&mut ViewingTerms(self.body))
    }

    /// Its kept type.
    #[must_use]
    pub fn ty(self) -> TyId {
        self.body.arena.get(self.id.0).ty
    }

    /// The node it was read from.
    #[must_use]
    pub fn at(self) -> NodeRef {
        self.body.arena.get(self.id.0).at
    }

    /// The terms right under it, in the order they are written: none of an error.
    #[must_use]
    pub fn children(self) -> Vec<TermRef<'b>> {
        if matches!(self.raw_kind(), Form::Error(..)) {
            return Vec::new();
        }
        let ids: Vec<TermId> = self.raw_kind().all_parts();
        ids.into_iter().map(|id| self.body.term(id)).collect()
    }

    /// `self` and each term under it, each before the terms under it.
    #[must_use]
    pub fn descendants(self) -> Vec<TermRef<'b>> {
        let mut found = Vec::new();
        let mut open = vec![self];
        while let Some(next) = open.pop() {
            let mut parts = next.children();
            parts.reverse();
            found.push(next);
            open.extend(parts);
        }
        found
    }

    /// Whether a value at or under the term may be of its type only by what holds where the
    /// term stands, so the term need not mean the same anywhere else.
    #[must_use]
    pub fn rests_on_facts(self) -> bool {
        self.body.resting.contains(&self.id)
    }

    /// What the term says is left or given and what that becomes, where a rule states an
    /// outcome by it.
    #[must_use]
    pub fn outcome(self) -> Option<(TermRef<'b>, Becomes<'b>)> {
        let mut term = self;
        while let Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) = term.raw_kind() {
            term = term.body.term(*of);
        }
        if !term.body.outcomes.contains(&term.id) {
            return None;
        }
        match term.raw_kind() {
            Form::Op(Operation::Equal(_, _, [left, right])) => Some((
                term.body.term(*left),
                Becomes::Value(term.body.term(*right)),
            )),
            Form::Op(Operation::Member {
                elem,
                of: MemberIn::Type(ty, _),
                ..
            }) => Some((term.body.term(*elem), Becomes::Any(*ty))),
            _ => None,
        }
    }

    /// The place the term reads after the step, with the type of the place, where it is a
    /// primed place, through any narrowing and coercions.
    #[must_use]
    pub fn place_after(self) -> Option<(PlaceRef<'b>, TyId)> {
        let term = self.peel();
        let Form::Primed(path) = term.raw_kind() else {
            return None;
        };
        let place = PlaceRef {
            at: term.at(),
            terms: self.body,
            path: path.clone(),
        };
        Some((place, term.ty()))
    }

    /// The type the term has before any narrowing and coercions of it.
    #[must_use]
    pub fn own_ty(self) -> TyId {
        self.peel().ty()
    }

    fn peel(mut self) -> TermRef<'b> {
        loop {
            match self.raw_kind() {
                Form::Narrowed(of) | Form::Op(Operation::Coerce(_, of)) => {
                    self = self.body.term(*of);
                }
                _ => return self,
            }
        }
    }

    /// Whether `self` and `other` are structurally identical expressions (after peeling
    /// implicit narrowing and coercions).
    #[must_use]
    pub fn structurally_eq(self, other: TermRef<'b>) -> bool {
        crate::anti_theatre::structurally_eq(self, other)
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
        crate::anti_theatre::structurally_eq_renaming(self, other, theirs.id, ours.id)
    }

    /// Whether `self` or any subexpression under `self` is a pattern-matching expression
    /// where every arm folds to the exact same constant value (2+ arms or an unconditional
    /// wildcard/binding arm).
    #[must_use]
    pub fn has_constant_output_match(self) -> bool {
        crate::anti_theatre::has_constant_output_match(self)
    }

    /// Whether this boolean term is a trivial syntactic contradiction (`false`,
    /// `a ∧ ¬a`, `x ≠ x`, `x < x`, `a ⇔ ¬a`, `¬true`, etc.).
    #[must_use]
    pub fn is_contradiction(self) -> bool {
        crate::anti_theatre::root_truth(self) == Some(false)
    }

    /// Whether this boolean term is a trivial syntactic tautology (`true`, `x = x`,
    /// `a ∨ ¬a`, `a ∨ b ∨ ¬a`, `¬(a ⇔ ¬a)`, or a propositional combination trivially true).
    #[must_use]
    pub fn is_tautology(self) -> bool {
        crate::anti_theatre::root_truth(self) == Some(true)
    }

    /// Whether this boolean guard/condition is trivially constant (syntactic tautology
    /// or contradiction, or constant-folded boolean such as `1 < 2` or `0 ≠ 1`).
    #[must_use]
    pub fn is_constant_guard(self) -> bool {
        crate::anti_theatre::is_constant_guard(self)
    }

    /// Whether any subterm of `self` is a reflexive equality `x = x` (excluding
    /// lowered `≠` negations).
    #[must_use]
    pub fn has_reflexive_eq(self) -> bool {
        let mut open = vec![self];
        while let Some(next) = open.pop() {
            if let Form::Op(Operation::Not { lowered: true, of }) = next.raw_kind()
                && let Form::Op(Operation::Equal(_, _, [a, b])) = next.body.term(*of).raw_kind()
            {
                open.push(next.body.term(*a));
                open.push(next.body.term(*b));
                continue;
            }
            if let Form::Op(Operation::Equal(_, _, [a, b])) = next.raw_kind()
                && next.body.term(*a).structurally_eq(next.body.term(*b))
            {
                return true;
            }
            open.extend(next.children());
        }
        false
    }

    /// Whether any subterm of `self` is a tautological or contradictory boolean
    /// subexpression (`a ∨ ¬a`, `a ∨ b ∨ ¬a`, `x = x`, `x ≠ x`, `a ⇔ ¬a`, `¬true`,
    /// `false ∨ false`, `true ⇒ false`, `x < x`, `x ≤ x`, `s ⊆ s`, `a ∧ ¬a`),
    /// or a trivially constant branch/filter condition.
    #[must_use]
    pub fn has_tautological_subexpr(self) -> bool {
        crate::anti_theatre::has_tautological_subexpr(self)
    }

    /// Whether the term is a value of an enum, read as the name of its variant.
    pub(crate) fn is_variants_name(self) -> bool {
        let mut term = self;
        loop {
            term = match term.form() {
                Form::Op(Operation::Coerce(Coercion::Variant(_), _)) => return true,
                Form::Op(Operation::Coerce(_, of)) | Form::Narrowed(of) => of,
                _ => return false,
            };
        }
    }

    /// Scans `self` iteratively and returns `(has_pure_fn_call, has_domain_or_var)` for
    /// literal-only rule detection.
    #[must_use]
    pub fn literal_rule_parts(self) -> (bool, bool) {
        crate::anti_theatre::literal_rule_parts(self)
    }

    /// Whether this rule body reduces to ground literal calls with zero
    /// domain-collection, record, state, machine, const, or meaningfully used
    /// variable expressions (explicitly ignoring vacuous quantifiers whose bound
    /// variables are unused in the quantifier body).
    #[must_use]
    pub fn is_literal_only_rule_body(self) -> bool {
        let (has_call, has_domain_or_var) = self.literal_rule_parts();
        has_call && !has_domain_or_var
    }

    /// Whether any subterm of `self` is a `?` hole.
    #[must_use]
    pub fn has_hole(self) -> bool {
        self.descendants()
            .into_iter()
            .any(|t| matches!(t.raw_kind(), Form::Undecided(Undecided::Hole { .. })))
    }

    /// What `self` names of callees, consts, defaults and tested types where it reads its
    /// locals and nothing else that may change or is left open, as [`Terms::pure_deps`] says
    /// of a body.
    #[must_use]
    pub fn pure_deps(self) -> Option<PureBodyDeps> {
        let mut deps = PureBodyDeps::default();
        for id in crate::anti_theatre::post_order(self.body, self.id) {
            let kind = &self.body.arena.get(id.0).kind;
            deps.add(kind)?;
            let mut pats: Vec<PatId> = match kind {
                Form::Takes(pairs) => pairs.iter().map(|&(_, p)| p).collect(),
                Form::Match(_, arms) => arms
                    .iter()
                    .flat_map(|arm| arm.pats.iter().copied())
                    .collect(),
                _ => Vec::new(),
            };
            while let Some(pid) = pats.pop() {
                match &self.body.pats.get(pid.0).kind {
                    Pat::Error(_) => return None,
                    Pat::Test(Test::InType(_, ty), _) => deps.types.push(*ty),
                    other => pats.extend(Parts::<PatId>::all_parts(other)),
                }
            }
        }
        Some(deps)
    }

    /// Whether any subterm of `self` is left to choose: a hole, a member of a set, or one of the
    /// first by a key.
    #[must_use]
    pub fn has_choice(self) -> bool {
        self.descendants()
            .into_iter()
            .any(|t| matches!(t.raw_kind(), Form::Undecided(_)))
    }

    /// Whether any subterm of `self` is a `where`-constrained choice (`∈ T where (...)` or
    /// `? where (...)`).
    #[must_use]
    pub fn has_where_choice(self) -> bool {
        self.descendants().into_iter().any(|t| {
            matches!(
                t.raw_kind(),
                Form::Undecided(
                    Undecided::Among { holds: Some(_), .. }
                        | Undecided::Hole {
                            bound: Some(HoleLimit::Where(_)),
                            ..
                        }
                )
            )
        })
    }

    /// Whether any subterm of `self` is a declarative postcondition/choice (`∈ T where (...)`,
    /// `? where (...)`, or `min`/`max ... by ...`) that an implementation must realize
    /// algorithmically.
    #[must_use]
    pub fn has_declarative_choice(self) -> bool {
        self.descendants().into_iter().any(|t| {
            matches!(
                t.raw_kind(),
                Form::Undecided(
                    Undecided::Among { holds: Some(_), .. }
                        | Undecided::Hole {
                            bound: Some(HoleLimit::Where(_)),
                            ..
                        }
                        | Undecided::Extreme(_)
                )
            )
        })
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
        let t = self.peel();
        if matches!(t.raw_kind(), Form::Undecided(Undecided::Among { .. })) {
            return false;
        }
        if matches!(t.raw_kind(), Form::Known(Written::Truth(_))) {
            return true;
        }
        if t.has_constant_output_match() {
            return true;
        }
        if result_is_bool && params.len() == 1 {
            let p = params[0].id;
            match t.raw_kind() {
                Form::Local(id) if *id == p => return true,
                Form::Op(Operation::Not { of, .. }) if matches!(t.body.term(*of).peel().raw_kind(), Form::Local(id) if *id == p) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        if check_unused_params
            && !params.is_empty()
            && let Some(read) = self.reads_locals()
        {
            for param in params {
                if param.name().as_str().starts_with('_') {
                    continue;
                }
                if !read.iter().any(|r| r.id == param.id) {
                    return true;
                }
            }
        }
        false
    }

    /// If this term is an unconstrained type-membership choice `∈ T` (with no
    /// `where` clause, or only a tautological `where`), returns `Some(T)`.
    #[must_use]
    pub fn unconstrained_domain_ty(self) -> Option<TyId> {
        let t = self.peel();
        match t.raw_kind() {
            Form::Undecided(Undecided::Among {
                of: Domain::Type(ty),
                holds,
            }) if holds.is_none_or(|c| t.body.term(c.holds).is_tautology()) => Some(*ty),
            _ => None,
        }
    }

    /// The error the term itself is, where it is `Form::Error`.
    #[must_use]
    pub fn error(self) -> Option<&'b Reported> {
        self.body.arena.get(self.id.0).kind.error()
    }

    /// The first error at or under the term, stopping at each error term.
    #[must_use]
    pub fn first_error(self) -> Option<&'b Reported> {
        self.descendants().into_iter().find_map(Self::error)
    }

    /// The value the term writes, which reads nothing: a literal with its
    /// unit's scale, a template, a name, a type, a record value named, an
    /// empty map, a fieldless variant, and a list or set of these.
    #[must_use]
    pub fn written(self, names: &DeclaredFiles, types: &SignedFiles) -> Option<Interim> {
        let whole = match self.raw_kind() {
            Form::Known(written) => match written {
                Written::Truth(truth) => Value::Truth(*truth),
                Written::Text(text) => Value::text(text.clone()),
                Written::None => Value::None,
                Written::Number(number) => {
                    let n = Rational::try_from(number.value).ok()?;
                    let n = match number.unit {
                        None => n,
                        Some(unit) => match types.shapes().unit_scale(unit) {
                            Some(Ok(scale)) => n.checked_mul(scale).ok()?,
                            Some(Err(_)) | None => return None,
                        },
                    };
                    Value::Num(n)
                }
                Written::EmptyMap => Value::Map(BTreeMap::new()),
                Written::Template(parts) => Value::templated(self.at(), Arc::clone(parts)),
                Written::Name(of) => Value::Node(Holder::Decl(*of)),
                Written::Member(path) => Value::Member(path.clone()),
                Written::Type(of) => Value::Type(*of),
                Written::Check(code) => Value::Check(*code),
            },
            Form::Op(op) => return self.written_op(op, names, types),
            Form::Atom(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Call(..)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => return None,
        };
        Some(Interim::Whole(whole))
    }

    fn written_op(
        self,
        op: &Operation<Kept>,
        names: &DeclaredFiles,
        types: &SignedFiles,
    ) -> Option<Interim> {
        let whole = match op {
            Operation::Make {
                of: Constructed::Variant(variant),
                spreads,
                fields,
            } => {
                if !fields.is_empty() || !spreads.is_empty() {
                    return None;
                }
                Value::fieldless(*variant, names.layouts()).ok()?
            }
            Operation::List(items) => {
                let items = items
                    .iter()
                    .map(|item| self.body.term(*item).written(names, types))
                    .map(|item| item?.into_whole().ok())
                    .collect::<Option<Vec<_>>>()?;
                Value::List(items.into())
            }
            Operation::Set(items) => {
                let items = items
                    .iter()
                    .map(|item| self.body.term(*item).written(names, types))
                    .map(|item| item?.into_whole().ok())
                    .collect::<Option<Vec<_>>>()?;
                Value::Set(items.into_iter().collect())
            }
            Operation::Map(entries) => {
                let pairs = entries
                    .iter()
                    .map(|(k, v)| {
                        let kv = self
                            .body
                            .term(*k)
                            .written(names, types)?
                            .into_whole()
                            .ok()?;
                        let vv = self
                            .body
                            .term(*v)
                            .written(names, types)?
                            .into_whole()
                            .ok()?;
                        Some((kv, vv))
                    })
                    .collect::<Option<Vec<_>>>()?;
                Value::Map(pairs.into_iter().collect())
            }
            Operation::Tuple(items) => {
                let items = items
                    .iter()
                    .map(|item| self.body.term(*item).written(names, types))
                    .map(|item| item?.into_whole().ok())
                    .collect::<Option<Vec<_>>>()?;
                Value::Tuple(items.into())
            }
            Operation::Coerce(how, of) if !how.changes_value() => {
                return self.body.term(*of).written(names, types);
            }
            Operation::Neg(_, of) => {
                let Value::Num(n) = self
                    .body
                    .term(*of)
                    .written(names, types)?
                    .into_whole()
                    .ok()?
                else {
                    return None;
                };
                Value::Num(n.checked_neg().ok()?)
            }
            Operation::Not { .. }
            | Operation::Logic(..)
            | Operation::Equal(..)
            | Operation::Order(..)
            | Operation::Arith(..)
            | Operation::SetOp(..)
            | Operation::Subset(..)
            | Operation::Member { .. }
            | Operation::Concat(..)
            | Operation::Range(..)
            | Operation::Make { .. }
            | Operation::Field(..)
            | Operation::TupleIndex(..)
            | Operation::ArmField(..)
            | Operation::Fill(_)
            | Operation::Coerce(..) => return None,
        };
        Some(Interim::Whole(whole))
    }

    /// Whether a call under the term is one a step reads, and does not make.
    #[must_use]
    pub fn reads_calls(self, types: &SignedFiles) -> bool {
        match self.raw_kind() {
            Form::Op(Operation::Not { lowered, .. }) => !lowered,
            Form::Gave(_) => true,
            Form::Binder(binder) => !self.asks_each(binder, types),
            // A call in a case is made where the case is taken, as one in a
            // join is made where its side is reached.
            Form::Match(..)
            | Form::Op(
                Operation::Logic(..)
                | Operation::Equal(..)
                | Operation::Order(..)
                | Operation::Arith(..)
                | Operation::Neg(..)
                | Operation::SetOp(..)
                | Operation::Subset(..)
                | Operation::Member { .. }
                | Operation::Concat(..)
                | Operation::List(_)
                | Operation::Set(_)
                | Operation::Map(_)
                | Operation::Tuple(_)
                | Operation::Range(..)
                | Operation::Make { .. }
                | Operation::Field(..)
                | Operation::TupleIndex(..)
                | Operation::ArmField(..)
                | Operation::Fill(_)
                | Operation::Coerce(..),
            )
            | Form::Known(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Atom(_)
            | Form::Call(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => false,
        }
    }

    /// The collection term a quantifier ranges over where calls inside its body
    /// are read and not made per member; none for any other form or an expanded quantifier.
    #[must_use]
    pub fn quantified_collection(self, types: &SignedFiles) -> Option<TermRef<'b>> {
        let Form::Binder(binder) = self.raw_kind() else {
            return None;
        };
        if self.asks_each(binder, types) {
            return None;
        }
        let Binder::Value {
            quant: Binding::Every | Binding::Some,
            over: Domain::Collection(of),
            ..
        } = binder
        else {
            return None;
        };
        Some(self.body.term(*of))
    }

    /// Whether this term is a primed place (`x'`).
    #[must_use]
    pub fn is_primed_place(self) -> bool {
        matches!(self.raw_kind(), Form::Primed(_))
    }

    /// The short written name of a local or place term, with whether it is primed.
    #[must_use]
    pub fn written_name(self, symbols: &Symbols) -> Option<(Name, bool)> {
        match self.raw_kind() {
            Form::Local(local) => Some((
                symbols.get(self.body.local(*local).symbol()).name().clone(),
                false,
            )),
            Form::Held(held) => Some((symbols.get(held.symbol()).name().clone(), false)),
            Form::Primed(place) => {
                let sym = if let Some(field) = place.fields.last() {
                    field.symbol()
                } else {
                    match place.root {
                        PlaceRoot::Held(held) => held.symbol(),
                        PlaceRoot::Local(local) => self.body.local(local).symbol(),
                    }
                };
                Some((symbols.get(sym).name().clone(), true))
            }
            Form::Known(_)
            | Form::Op(_)
            | Form::Computed(..)
            | Form::Atom(_)
            | Form::Call(..)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => None,
        }
    }

    fn asks_each(self, binder: &Binder<Kept>, types: &SignedFiles) -> bool {
        let Binder::Value {
            quant: Binding::Every | Binding::Some,
            over,
            ..
        } = binder
        else {
            return false;
        };
        let names = types.names();
        let (low_val, high_val);
        let domain = match *over {
            Domain::Collection(of) => {
                let of = self.body.term(of);
                if matches!(of.raw_kind(), Form::Op(Operation::Set(_))) {
                    KnownDomain::SetLiteral
                } else {
                    let known = of
                        .written(names, types)
                        .and_then(|v| v.into_whole().ok())
                        .is_some_and(|v| matches!(v, Value::List(_) | Value::Set(_)));
                    KnownDomain::Collection { known }
                }
            }
            Domain::Type(ty) => KnownDomain::Type(ty),
            Domain::Range(range) => {
                low_val = self
                    .body
                    .term(range.low)
                    .written(names, types)
                    .and_then(|v| v.into_whole().ok());
                high_val = self
                    .body
                    .term(range.high)
                    .written(names, types)
                    .and_then(|v| v.into_whole().ok());
                let of = self.body.term(range.low).ty();
                KnownDomain::Range(of, low_val.as_ref(), high_val.as_ref())
            }
        };
        expand_domain(domain, types).expands()
    }

    /// Whether the term, and every term under it, reads one state alone.
    #[must_use]
    pub fn reads_one_state(self) -> bool {
        self.descendants()
            .iter()
            .all(|term| term.raw_kind().depth().one_state())
    }

    /// How much of a run the term and the terms under it read.
    #[must_use]
    pub fn extent(self) -> ReadDepth {
        self.descendants()
            .into_iter()
            .map(|term| term.raw_kind().depth())
            .fold(ReadDepth::State, Ord::max)
    }

    /// Whether the term, or a term under it, reads what a step may change: a
    /// var, a store, or the instance a machine runs over.
    #[must_use]
    pub fn reads_state(self) -> bool {
        self.descendants().iter().any(|term| match term.raw_kind() {
            Form::Local(local)
            | Form::Primed(Place {
                root: PlaceRoot::Local(local),
                ..
            }) => self.body.local(*local).binds_instance(),
            kind => matches!(kind, Form::Held(_) | Form::Primed(_)),
        })
    }

    /// Direct [`CallRef`] when this term itself is `Form::Call`.
    #[must_use]
    pub fn as_call(self) -> Option<CallRef<'b>> {
        let Form::Call(callee, _, args) = self.raw_kind() else {
            return None;
        };
        Some(CallRef {
            term: self,
            callee: *callee,
            args,
        })
    }

    /// Each call at or under the term, in the order written, stopping at each
    /// error term.
    pub fn calls(self) -> impl Iterator<Item = CallRef<'b>> + use<'b> {
        self.descendants().into_iter().filter_map(Self::as_call)
    }

    /// Each step-making call outside [`Self::reads_calls`] subtrees and each
    /// primed place at or under the term, collected in one walk in written order,
    /// stopping at error terms.
    #[must_use]
    pub fn step_effects(self, signed: &SignedFiles) -> (Vec<CallRef<'b>>, Vec<PlaceRef<'b>>) {
        let (written, primed) = self.written_effects(signed);
        let made = written
            .into_iter()
            .filter(|(call, made, _)| *made && call.callee.makes_step());
        (made.map(|(call, _, _)| call).collect(), primed)
    }

    /// Each call at or under the term in written order, with whether a step makes it
    /// and the enclosing collection term where a collection quantifier keeps it from
    /// being made per member.
    #[must_use]
    pub fn calls_made(self, signed: &SignedFiles) -> Vec<(CallRef<'b>, bool, Option<TermRef<'b>>)> {
        self.written_effects(signed).0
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
        let named = self.as_call().is_some();
        let calls = self.calls_made(signed).into_iter().enumerate();
        calls
            .map(|(nth, (call, made, _))| (call, made && named && nth == 0, None))
            .collect()
    }

    /// The one walk of what a step makes: each call with whether it is made and any
    /// enclosing collection quantifier, and each primed place outside an error term.
    fn written_effects(self, signed: &SignedFiles) -> (Vec<WrittenCall<'b>>, Vec<PlaceRef<'b>>) {
        let mut calls = Vec::new();
        let mut primed = Vec::new();
        let mut open: Vec<(TermRef<'b>, bool, Option<TermRef<'b>>, bool)> =
            vec![(self, false, None, false)];
        while let Some((next, in_read, quantified, in_error)) = open.pop() {
            let now_error = in_error || next.error().is_some();
            if !now_error && let Form::Primed(path) = next.raw_kind() {
                primed.push(PlaceRef {
                    at: next.at(),
                    terms: self.body,
                    path: path.clone(),
                });
            }
            let (now_read, now_quant) = if in_read {
                (true, None)
            } else if let Some(collection) = next.quantified_collection(signed) {
                (false, Some(collection))
            } else if next.reads_calls(signed) {
                (true, None)
            } else {
                (false, quantified)
            };
            if let Some(call) = next.as_call() {
                let is_made = !now_read && now_quant.is_none() && !now_error;
                calls.push((call, is_made, now_quant.filter(|_| !now_error)));
            }
            let mut parts = next.children();
            parts.reverse();
            open.extend(
                parts
                    .into_iter()
                    .map(|part| (part, now_read, now_quant, now_error)),
            );
        }
        (calls, primed)
    }

    /// Everything under `self` that another body gives (none when `self`'s root is a free
    /// choice) paired with structural subterm and equality flows from `params` into the
    /// arguments of a call and into a value tested for a type.
    #[must_use]
    pub fn recursion_calls(
        self,
        params: &[LocalRef<'b>],
        walks: Walks<'_, 'b>,
    ) -> Vec<RecursionCall> {
        if matches!(
            self.raw_kind(),
            Form::Undecided(Undecided::Among { .. } | Undecided::Extreme(_))
        ) {
            return Vec::new();
        }
        let takes = Takes::under(self, walks);
        let mut calls = Vec::new();
        let mut add = |read, at, passed: &mut dyn Iterator<Item = Stands>| {
            let mut hands_on = HandsOn::new();
            for (at, stands) in passed.enumerate() {
                let held = by_place(params, &stands).into_iter();
                hands_on.extend(held.map(|(param, held)| ((param, at), held)));
            }
            calls.push(RecursionCall { read, at, hands_on });
        };
        for term in self.descendants() {
            for read in BodyRead::of(term.raw_kind()) {
                let passed = match (read, term.raw_kind()) {
                    (BodyRead::Call(_), Form::Call(_, _, args)) => &args[..],
                    (BodyRead::Tested(_), Form::Op(Operation::Member { elem, .. })) => {
                        std::slice::from_ref(elem)
                    }
                    _ => &[],
                };
                let mut passed = (passed.iter()).map(|arg| takes.stands(self.body.term(*arg)));
                add(read, term.at(), &mut passed);
            }
        }
        for (pat, of) in &takes.tests {
            let pat = self.body.pats.get(pat.0);
            if let Some(ty) = pat.kind.tested() {
                let of = takes.followed(of.clone());
                add(BodyRead::Tested(ty), pat.at, &mut std::iter::once(of));
            }
        }
        calls
    }

    /// How each member of the list or set that `self` gives stands to `params`.
    #[must_use]
    pub fn lists(self, params: &[LocalRef<'b>], walks: Walks<'_, 'b>) -> Lists {
        let takes = Takes::under(self, walks);
        let members = takes.members(self, 1).unwrap_or_default();
        by_place(params, &members)
    }

    /// What the term reads directly before following its calls, and every
    /// place primed anywhere under it.
    #[must_use]
    pub fn reads(self) -> Reads<'b> {
        let mut out = Reads {
            places: Vec::new(),
            calls: Vec::new(),
            after: Vec::new(),
            all: None,
        };
        for term in self.descendants() {
            if let Form::Primed(path) = term.raw_kind() {
                out.after.push(PlaceRef {
                    at: term.at(),
                    terms: self.body,
                    path: path.clone(),
                });
            }
        }
        self.collect_reads(&mut out);
        out
    }

    fn collect_reads(self, out: &mut Reads<'b>) {
        if let Some(place) = self.place() {
            out.places.push(place);
            return;
        }
        if self.refers().and_then(ValueId::of).is_some() {
            return;
        }
        match self.raw_kind() {
            Form::Call(callee, _, args) => {
                if callee.makes_step() {
                    out.all.get_or_insert(ReadsAll::Made(*callee));
                } else {
                    out.calls.push(CallRef {
                        term: self,
                        callee: *callee,
                        args,
                    });
                }
            }
            Form::Temporal(_) => {
                if matches!(out.all, None | Some(ReadsAll::Made(_))) {
                    out.all = Some(ReadsAll::Temporal(self.at()));
                }
            }
            Form::Held(held) => {
                out.places.push(PlaceRef {
                    at: self.at(),
                    terms: self.body,
                    path: Place {
                        root: PlaceRoot::Held(*held),
                        fields: Vec::new(),
                    },
                });
            }
            Form::Primed(_) => {}
            Form::Error(..) => {
                if matches!(out.all, None | Some(ReadsAll::Made(_))) {
                    out.all = Some(ReadsAll::Failed);
                }
            }
            Form::Known(_)
            | Form::Op(_)
            | Form::Computed(..)
            | Form::Local(_)
            | Form::Atom(_)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Undecided(_) => {
                for part in self.children() {
                    part.collect_reads(out);
                }
            }
        }
    }

    /// The place the term reads before the step, where it is a local or a var
    /// and the fields read of it.
    #[must_use]
    pub fn place(self) -> Option<PlaceRef<'b>> {
        let terms = &self.body.arena;
        let path = place_of::<Kept>(self.id, |at| &terms.get(at.0).kind)?;
        Some(PlaceRef {
            at: self.at(),
            terms: self.body,
            path,
        })
    }

    /// Symbol directly named by the term (peeling coercions and narrowings): a
    /// `const` or `value` atom, a `Call` callee, or a `Field` read.
    #[must_use]
    pub fn refers(self) -> Option<Sym> {
        refers_of::<Kept>(self.id, |at| &self.body.arena.get(at.0).kind)
    }

    /// What items the term may send in `send(value)`: the variant or record it
    /// constructs itself, or every variant or record its type holds.
    #[must_use]
    pub fn sent_items(self, signed: &SignedFiles) -> Vec<MayBe> {
        if let Form::Op(Operation::Make { of, .. }) = self.raw_kind() {
            return vec![match *of {
                Constructed::Variant(variant) => MayBe::Variant(variant),
                Constructed::Record(record) => MayBe::Record(record),
            }];
        }
        signed.records().may_be(signed.types(), self.ty())
    }

    /// The leaf conjuncts of `a ∧ b`, in order.
    #[must_use]
    pub fn conjuncts(self) -> Vec<TermRef<'b>> {
        let mut ids = Vec::new();
        conjuncts_of::<Kept>(self.id, &|at| &self.body.arena.get(at.0).kind, &mut ids);
        ids.into_iter().map(|id| self.body.term(id)).collect()
    }

    /// The law trigger head of this term itself, where its form is a law head.
    #[must_use]
    pub fn law_head(self) -> Option<LawHead> {
        Some(self.law_head_and_operands()?.0)
    }

    fn law_head_and_operands(self) -> Option<(LawHead, LawOperands<'b>)> {
        match self.raw_kind() {
            Form::Op(op) => match op {
                Operation::Arith(arith, _, [left, right]) => {
                    Some((arith.law_head()?, LawOperands::Two([*left, *right])))
                }
                Operation::SetOp(set_op, [left, right]) => {
                    Some((LawHead::Set(*set_op), LawOperands::Two([*left, *right])))
                }
                Operation::Concat([left, right]) => {
                    Some((LawHead::Concat, LawOperands::Two([*left, *right])))
                }
                Operation::Not { .. }
                | Operation::Logic(..)
                | Operation::Equal(..)
                | Operation::Order(..)
                | Operation::Neg(..)
                | Operation::Subset(..)
                | Operation::Member { .. }
                | Operation::List(_)
                | Operation::Set(_)
                | Operation::Map(_)
                | Operation::Tuple(_)
                | Operation::Range(..)
                | Operation::Make { .. }
                | Operation::Field(..)
                | Operation::TupleIndex(..)
                | Operation::ArmField(..)
                | Operation::Fill(_)
                | Operation::Coerce(..) => None,
            },
            Form::Call(callee, _, args) => {
                Some((LawHead::Call(callee.callable()?), LawOperands::Slice(args)))
            }
            Form::Computed(op, _, args) => Some((LawHead::Computed(*op), LawOperands::Slice(args))),
            Form::Known(_)
            | Form::Local(_)
            | Form::Held(_)
            | Form::Primed(_)
            | Form::Atom(_)
            | Form::Gave(_)
            | Form::Binder(_)
            | Form::Match(..)
            | Form::Takes(_)
            | Form::Narrowed(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => None,
        }
    }

    /// The term it reads the same value as, where it reads one at another
    /// type.
    #[must_use]
    pub fn same_value(mut self) -> TermRef<'b> {
        loop {
            self = match self.raw_kind() {
                Form::Narrowed(of) => self.body.term(*of),
                Form::Op(Operation::Coerce(how, of)) if !how.changes_value() => self.body.term(*of),
                _ => return self,
            };
        }
    }

    /// Every law trigger `(head, parameter_indices)` at or under the term whose
    /// operands are all among `params`. A call takes each at its own type or
    /// at another it is the same value of.
    #[must_use]
    pub fn law_triggers(self, params: &[LocalRef<'b>]) -> Vec<(LawHead, Box<[usize]>)> {
        let mut out = Vec::new();
        for t in self.descendants() {
            let Some((head, operands)) = t.law_head_and_operands() else {
                continue;
            };
            let place = |t: TermRef<'b>| {
                let read = match head {
                    LawHead::Call(_) => t.same_value(),
                    LawHead::Product
                    | LawHead::Quotient
                    | LawHead::Set(_)
                    | LawHead::Concat
                    | LawHead::Computed(_) => t,
                };
                if let Form::Local(local) = read.raw_kind() {
                    params.iter().position(|one| one.id == *local)
                } else {
                    None
                }
            };
            if let Some(places) = operands
                .as_slice()
                .iter()
                .map(|id| place(self.body.term(*id)))
                .collect()
            {
                out.push((head, places));
            }
        }
        out
    }

    /// What the term claims over a run at the top level, where it is a modal
    /// operator before one operand or `◇≤` with its duration and operand.
    #[must_use]
    pub fn run_claim(self) -> Option<RunClaim<'b>> {
        let Form::Temporal(op) = self.raw_kind() else {
            return None;
        };
        match op {
            TemporalOp::Within { bound, target } => Some(RunClaim::Within {
                bound: self.body.term(*bound),
                target: self.body.term(*target),
            }),
            TemporalOp::Modal(modal, target) => {
                let target = self.body.term(*target);
                Some(match modal {
                    Modal::Always => RunClaim::Always(target),
                    Modal::Eventually => RunClaim::Eventually(target),
                    Modal::Once => RunClaim::Once(target),
                })
            }
            TemporalOp::Time(..) => None,
        }
    }

    /// When the term is `∀ vars ∈ ty (where filter)? · body` with a value
    /// body, returns its [`QuantifiedType`].
    #[must_use]
    pub fn quantified_type(self) -> Option<QuantifiedType<'b>> {
        self.quantified_over(|over| match over {
            Domain::Type(ty) => Some(*ty),
            Domain::Collection(_) | Domain::Range(_) => None,
        })
    }

    /// When the term is `∀ vars ∈ members (where filter)? · body` with a value
    /// body, and `ty` gives the type whose values the collection holds,
    /// returns its [`QuantifiedType`].
    #[must_use]
    pub fn quantified_members(
        self,
        ty: impl FnOnce(TermRef<'b>) -> Option<TyId>,
    ) -> Option<QuantifiedType<'b>> {
        self.quantified_over(|over| match over {
            Domain::Collection(members) => ty(self.body.term(*members)),
            Domain::Type(_) | Domain::Range(_) => None,
        })
    }

    fn quantified_over(
        self,
        ty: impl FnOnce(&'b Domain<Kept>) -> Option<TyId>,
    ) -> Option<QuantifiedType<'b>> {
        let Form::Binder(Binder::Value {
            quant: Binding::Every,
            vars,
            over,
            filter,
            body,
        }) = self.raw_kind()
        else {
            return None;
        };
        Some(QuantifiedType {
            terms: self.body,
            vars,
            ty: ty(over)?,
            filter: filter.map(|f| self.body.term(f)),
            body: self.body.term(*body),
        })
    }

    /// Whether this reads the local itself, through any narrowing and coercions.
    #[must_use]
    pub fn is_read_of(self, local: LocalRef<'_>) -> bool {
        let term = self.peel();
        matches!(term.raw_kind(), Form::Local(id) if term.body.local(*id) == local)
    }

    /// The operands of an equality or ordering in their written order.
    #[must_use]
    pub fn comparison_sides(self) -> Option<[Self; 2]> {
        let Form::Op(Operation::Equal(_, _, sides) | Operation::Order(_, _, sides)) =
            self.raw_kind()
        else {
            return None;
        };
        Some(sides.map(|id| self.body.term(id)))
    }

    /// The two sides of `a = b`, where the term is one. `≠` is no equation.
    #[must_use]
    pub fn equated(self) -> Option<(TermRef<'b>, TermRef<'b>)> {
        let (left, right) = equated_of(self.raw_kind())?;
        Some((self.body.term(left), self.body.term(right)))
    }

    /// Each local the term reads that no binder, case or pattern under it
    /// binds, once: none where a pattern test under it binds a local, which
    /// the terms beside it may read.
    #[must_use]
    pub fn reads_locals(self) -> Option<Vec<LocalRef<'b>>> {
        let (mut read, mut bound): (Vec<LocalId>, Vec<LocalId>) = (Vec::new(), Vec::new());
        let mut terms = vec![self.id];
        // Each pattern, with whether a pattern test holds it.
        let mut pats: Vec<(PatId, bool)> = Vec::new();
        loop {
            if let Some(term) = terms.pop() {
                let form = &self.body.arena.get(term.0).kind;
                terms.extend(Parts::<TermId>::all_parts(form));
                let tests = matches!(form, Form::Takes(..));
                pats.extend(
                    Parts::<PatId>::all_parts(form)
                        .into_iter()
                        .map(|pat| (pat, tests)),
                );
                let locals = Parts::<LocalId>::all_parts(form);
                if matches!(form, Form::Local(_) | Form::Primed(_)) {
                    read.extend(locals);
                } else {
                    bound.extend(locals);
                }
            } else if let Some((pat, tests)) = pats.pop() {
                let form = &self.body.pats.get(pat.0).kind;
                terms.extend(Parts::<TermId>::all_parts(form));
                pats.extend(
                    Parts::<PatId>::all_parts(form)
                        .into_iter()
                        .map(|pat| (pat, tests)),
                );
                let binds = Parts::<LocalId>::all_parts(form);
                if tests && !binds.is_empty() {
                    return None;
                }
                bound.extend(binds);
            } else {
                let mut free: Vec<LocalId> = Vec::new();
                for local in read {
                    if !bound.contains(&local) && !free.contains(&local) {
                        free.push(local);
                    }
                }
                return Some(free.into_iter().map(|id| self.body.local(id)).collect());
            }
        }
    }

    /// The element and the collection of `x ∈ S`, where the term is a
    /// membership of a collection's members. `∉` is not one.
    #[must_use]
    pub fn member_of(self) -> Option<(TermRef<'b>, TermRef<'b>)> {
        let Form::Op(Operation::Member {
            elem,
            of: MemberIn::Collection(held, _),
            ..
        }) = self.raw_kind()
        else {
            return None;
        };
        Some((self.body.term(*elem), self.body.term(*held)))
    }

    /// Whether the term is a number written out that is more than 0.
    fn is_written_above_zero(self) -> bool {
        let Form::Known(Written::Number(number)) = self.same_value().raw_kind() else {
            return false;
        };
        number.value.digits() > 0
    }

    /// Whether the term, which holds, keeps the number `of` at or above one
    /// written out.
    #[must_use]
    pub fn keeps_above(self, of: LocalRef<'_>) -> bool {
        let written = |id: TermId| {
            matches!(
                self.body.term(id).same_value().raw_kind(),
                Form::Known(Written::Number(_))
            )
        };
        let is = |id: TermId| self.body.term(id).is_read_of(of);
        match self.raw_kind() {
            Form::Op(Operation::Logic(Logic::And, sides)) => {
                (sides.iter()).any(|side| self.body.term(*side).keeps_above(of))
            }
            Form::Op(Operation::Order(op, _, [left, right])) => match op {
                Ordered::Greater | Ordered::AtLeast => is(*left) && written(*right),
                Ordered::Less | Ordered::AtMost => written(*left) && is(*right),
            },
            Form::Op(Operation::Member {
                elem,
                of: MemberIn::Range(range),
                ..
            }) => is(*elem) && written(range.low),
            _ => false,
        }
    }

    /// The type the term is of, and each type its form names, such as the one a binder
    /// ranges over.
    #[must_use]
    pub fn types(self) -> Vec<TyId> {
        let mut types = Parts::<TyId>::all_parts(self.raw_kind());
        types.push(self.ty());
        types
    }

    /// Each type that a term or a pattern at or under it names: one it tests a
    /// value against, ranges over or gives a call.
    #[must_use]
    pub fn types_named(self) -> Vec<TyId> {
        let mut types = Vec::new();
        for term in self.descendants() {
            let form = term.raw_kind();
            types.extend(Parts::<TyId>::all_parts(form));
            let mut pats = Parts::<PatId>::all_parts(form);
            while let Some(pat) = pats.pop() {
                let pat = self.body.pat(pat).raw();
                types.extend(Parts::<TyId>::all_parts(pat));
                pats.extend(Parts::<PatId>::all_parts(pat));
            }
        }
        types
    }
}

enum LawOperands<'b> {
    Two([TermId; 2]),
    Slice(&'b [TermId]),
}

impl LawOperands<'_> {
    fn as_slice(&self) -> &[TermId] {
        match self {
            LawOperands::Two(pair) => pair,
            LawOperands::Slice(slice) => slice,
        }
    }
}

/// How a call argument relates structurally to a caller parameter.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ArgRelation {
    /// Structurally equal to the parameter (the parameter itself or an alias).
    Equal,
    /// A number less than the parameter, or than a part of it, by a number written out.
    Below,
    /// Strictly smaller than the parameter (field, destructured payload, list
    /// element/tail, or binder element over the parameter or its fields).
    Strict,
}

impl ArgRelation {
    /// How a value stands to a third where it stands so to a second, and the
    /// second stands to the third as `next` says. A number has no parts, so
    /// what is below a part is below it still.
    #[must_use]
    pub fn then(self, next: ArgRelation) -> ArgRelation {
        match (self, next) {
            (ArgRelation::Below, _) | (_, ArgRelation::Below) => ArgRelation::Below,
            (ArgRelation::Equal | ArgRelation::Strict, _) => self.max(next),
        }
    }
}

/// What a call hands on: of a parameter of the caller and one of the function
/// called, each by its place, what the second takes of the first. A test for a type hands
/// the value tested on to the first place.
pub type HandsOn = BTreeMap<(usize, usize), ArgRelation>;

/// One read within a body of what another gives, with what of the body's parameters it
/// hands on.
#[derive(Clone, Debug)]
pub struct RecursionCall {
    /// What it reads.
    pub read: BodyRead,
    /// Source node of the expression that reads it.
    pub at: NodeRef,
    /// What it hands on of the parameters.
    pub hands_on: HandsOn,
}

/// How each member of what a function gives stands to its parameters, each by its place. One
/// that it does not name may be none that a member is a part of.
pub type Lists = BTreeMap<usize, ArgRelation>;

/// What a body itself does not say of the parts that its calls hand on.
#[derive(Clone, Copy)]
pub struct Walks<'t, 'b> {
    /// What each function called lists.
    pub lists: &'t dyn Fn(CallRef<'b>) -> Lists,
    /// Whether every way from a name to the value it names, and on to a name in that value,
    /// ends. The value then counts as one with its name, and what it holds as a part.
    pub names_end: &'t dyn Fn() -> bool,
}

/// How a value stands to each local that it takes of.
type Stands = BTreeMap<LocalId, ArgRelation>;

/// The term whose value `term` is, read as other types: none where that reads a value by a
/// name, and the names may not end.
fn value_of(body: &Terms, mut term: TermId, names_end: &dyn Fn() -> bool) -> Option<TermId> {
    loop {
        let kind = &body.arena.get(term.0).kind;
        let Some(of) = kind.same_value() else {
            return Some(term);
        };
        if let Form::Op(Operation::Coerce(how, _)) = kind
            && !how.names_read().is_empty()
            && !names_end()
        {
            return None;
        }
        term = of;
    }
}

/// The local that `term` is, is a part of or is below, and which of these.
fn local_of(
    body: &Terms,
    mut term: TermId,
    names_end: &dyn Fn() -> bool,
) -> Option<(LocalId, ArgRelation)> {
    let mut held = ArgRelation::Equal;
    loop {
        term = value_of(body, term, names_end)?;
        let (of, how) = match &body.arena.get(term.0).kind {
            Form::Local(local) => return Some((*local, held)),
            Form::Op(
                Operation::Field(_, of) | Operation::ArmField(_, of) | Operation::TupleIndex(_, of),
            ) => (*of, ArgRelation::Strict),
            Form::Computed(Op::First | Op::Nth, _, args) => (*args.first()?, ArgRelation::Strict),
            Form::Op(Operation::Arith(Arith::Sub, _, [from, less]))
                if body.term(*less).is_written_above_zero() =>
            {
                (*from, ArgRelation::Below)
            }
            _ => return None,
        };
        held = held.then(how);
        term = of;
    }
}

/// What each local of a body takes of others.
struct Takes<'t, 'b> {
    body: &'b Terms,
    /// Of what is matched, by the patterns that bind it.
    by_pattern: BTreeMap<LocalId, BTreeSet<(LocalId, ArgRelation)>>,
    /// Of what is matched, by each pattern that tests it for a type.
    tests: BTreeMap<PatId, Vec<(LocalId, ArgRelation)>>,
    /// The list or set of which it is any member, by the binder that binds it.
    over: BTreeMap<LocalId, TermId>,
    walks: Walks<'t, 'b>,
}

impl<'t, 'b> Takes<'t, 'b> {
    /// What each local bound under `root` takes.
    fn under(root: TermRef<'b>, walks: Walks<'t, 'b>) -> Takes<'t, 'b> {
        let mut takes = Takes {
            body: root.body,
            by_pattern: BTreeMap::new(),
            tests: BTreeMap::new(),
            over: BTreeMap::new(),
            walks,
        };
        for t in root.descendants() {
            let mut pats: Vec<PatId> = t.raw_kind().all_parts();
            while let Some(pat) = pats.pop() {
                let kind = &root.body.pats.get(pat.0).kind;
                if kind.tested().is_some() {
                    takes.tests.entry(pat).or_default();
                }
                pats.extend(Parts::<PatId>::all_parts(kind));
            }
            match t.raw_kind() {
                Form::Match(subjects, arms) => {
                    for (subject, pat) in arms.iter().flat_map(|arm| subjects.iter().zip(&arm.pats))
                    {
                        takes.matched(*subject, *pat);
                    }
                }
                Form::Takes(pairs) => {
                    for (subject, pat) in pairs {
                        takes.matched(*subject, *pat);
                    }
                }
                Form::Binder(
                    Binder::Value { vars, over, .. } | Binder::ByKeys { vars, over, .. },
                ) => {
                    if let Domain::Collection(of) = over {
                        takes.over.extend(vars.iter().map(|&var| (var, *of)));
                    }
                }
                _ => {}
            }
        }
        takes
    }

    fn note(&mut self, local: LocalId, root: LocalId, held: ArgRelation) {
        self.by_pattern
            .entry(local)
            .or_default()
            .insert((root, held));
    }

    /// Notes what each local of `pat` takes of `subject`, each part of a pair
    /// that the match itself puts together by itself.
    fn matched(&mut self, subject: TermId, pat: PatId) {
        let body = self.body;
        let Some(made) = value_of(body, subject, self.walks.names_end) else {
            return;
        };
        if let Form::Op(Operation::Tuple(made)) = body.term(made).raw_kind() {
            match &body.pats.get(pat.0).kind {
                Pat::Test(Test::Tuple(parts), _) => {
                    for (made, part) in made.iter().zip(parts) {
                        self.matched(*made, *part);
                    }
                }
                Pat::Any(pats) => {
                    for &pat in pats {
                        self.matched(subject, pat);
                    }
                }
                Pat::Wild | Pat::Bind(_) | Pat::Error(_) | Pat::Test(..) => {}
            }
        } else if let Some((root, held)) = local_of(body, subject, self.walks.names_end) {
            self.taken(pat, root, held);
        }
    }

    /// Notes what each local of `pat` takes of `root`, to which what `pat`
    /// matches stands as `held`.
    fn taken(&mut self, pat: PatId, root: LocalId, held: ArgRelation) {
        let smaller = held.then(ArgRelation::Strict);
        if let Some(of) = self.tests.get_mut(&pat) {
            of.push((root, held));
        }
        let within: Vec<(PatId, ArgRelation)> = match &self.body.pats.get(pat.0).kind {
            Pat::Bind(local) | Pat::Test(Test::InType(Some(local), _), _) => {
                self.note(*local, root, held);
                return;
            }
            Pat::Any(pats) => pats.iter().map(|&pat| (pat, held)).collect(),
            Pat::Test(Test::Tuple(parts), _) => parts.iter().map(|&pat| (pat, smaller)).collect(),
            Pat::Test(Test::Arm(_, fields), _) => {
                fields.iter().map(|&(_, pat)| (pat, smaller)).collect()
            }
            Pat::Test(Test::List(heads, rest), _) => {
                let after = if heads.is_empty() { held } else { smaller };
                let heads = heads.iter().map(|&pat| (pat, smaller));
                heads.chain(rest.map(|pat| (pat, after))).collect()
            }
            Pat::Wild
            | Pat::Error(_)
            | Pat::Test(
                Test::Value(_) | Test::Written(_) | Test::Number(..) | Test::InType(None, _),
                _,
            ) => Vec::new(),
        };
        for (pat, held) in within {
            self.taken(pat, root, held);
        }
    }

    /// How `term` stands to each local that it takes of.
    fn stands(&self, term: TermRef<'b>) -> Stands {
        let start = local_of(self.body, term.id, self.walks.names_end);
        self.followed(start.into_iter().collect())
    }

    /// How a value that stands to some locals as `open` says stands to each local that it
    /// takes of. Where it takes one in more than one way, which is not known, so it is the
    /// least of them.
    fn followed(&self, mut open: Vec<(LocalId, ArgRelation)>) -> Stands {
        let mut stands = Stands::new();
        let mut met = BTreeSet::new();
        while let Some((local, held)) = open.pop() {
            if !met.insert((local, held)) {
                continue;
            }
            let least = stands.entry(local).or_insert(held);
            *least = held.min(*least);
            let of = self.over.get(&local).map(|of| self.body.term(*of));
            let members = of.and_then(|of| self.members(of, 1)).unwrap_or_default();
            let taken = self.by_pattern.get(&local).into_iter().flatten().copied();
            open.extend(
                taken
                    .chain(members)
                    .map(|(root, how)| (root, held.then(how))),
            );
        }
        stands
    }

    /// How every value that is `depth` lists or sets down in `term` stands to each local.
    /// None where there is no such value.
    fn members(&self, term: TermRef<'b>, depth: usize) -> Option<Stands> {
        let Some(term) = value_of(self.body, term.id, self.walks.names_end) else {
            return Some(Stands::new());
        };
        let term = self.body.term(term);
        let Some(within) = depth.checked_sub(1) else {
            return Some(self.stands(term));
        };
        let each = |of: TermId| self.members(self.body.term(of), depth);
        let each_within = |of: TermId| self.members(self.body.term(of), within);
        match term.raw_kind() {
            Form::Op(Operation::List(all) | Operation::Set(all)) => {
                in_common(all.iter().copied().filter_map(each_within))
            }
            Form::Op(Operation::Concat(both) | Operation::SetOp(SetMade::Union, both)) => {
                in_common(both.iter().copied().filter_map(each))
            }
            Form::Op(Operation::SetOp(SetMade::Inter | SetMade::Without, [of, _])) => each(*of),
            Form::Match(_, arms) => in_common(arms.iter().filter_map(|arm| each(arm.value))),
            Form::Binder(Binder::Value {
                quant: Binding::Each,
                body,
                ..
            }) => each_within(*body),
            Form::Binder(Binder::ByKeys {
                gives: Keyed::Each,
                vars,
                over: Domain::Collection(of),
                ..
            }) if vars.len() == 1 => each(*of),
            Form::Computed(Op::Flatten | Op::UnionAll, _, args) => {
                self.members(self.body.term(*args.first()?), depth + 1)
            }
            Form::Computed(Op::SetOf | Op::Dedupe | Op::Take | Op::Drop, _, args) => {
                each(*args.first()?)
            }
            Form::Computed(Op::OrderedUnion, _, both) => {
                in_common(both.iter().copied().filter_map(each))
            }
            Form::Call(..) if within == 0 => Some(self.listed(term.as_call()?)),
            _ => {
                let part = |(root, held): (_, ArgRelation)| (root, ArgRelation::Strict.then(held));
                Some(self.stands(term).into_iter().map(part).collect())
            }
        }
    }

    /// How each member of what `call` gives stands to each local.
    fn listed(&self, call: CallRef<'b>) -> Stands {
        let lists = (self.walks.lists)(call);
        let mut listed = Stands::new();
        for (at, arg) in call.args().enumerate() {
            let Some(how) = lists.get(&at) else {
                continue;
            };
            for (root, held) in self.stands(arg) {
                let one = how.then(held);
                let most = listed.entry(root).or_insert(one);
                *most = one.max(*most);
            }
        }
        listed
    }
}

/// What `stands` says of each of `params`, by its place.
fn by_place(params: &[LocalRef<'_>], stands: &Stands) -> BTreeMap<usize, ArgRelation> {
    let held = params.iter().map(|param| stands.get(&param.id));
    (held.enumerate())
        .filter_map(|(at, held)| Some((at, *held?)))
        .collect()
}

/// What holds of the values of each of `all`: none where there are none.
fn in_common(all: impl Iterator<Item = Stands>) -> Option<Stands> {
    all.reduce(|mut held, other| {
        held.retain(|root, how| {
            let least = other.get(root).map(|other| (*how).min(*other));
            *how = least.unwrap_or(*how);
            least.is_some()
        });
        held
    })
}
