//! What a statement's terms reach of the code a scope of the design must carry: the ops they
//! compute, the bodies those run and the types they range over, and the statements of the set
//! that hold the code to each.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{NodeKey, Parts as _};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    AnswerId, Callable, ConstId, EnumId, FieldId, FnId, Generic, Group as _, MethodId, RecordId,
    ValueId, VariantId,
};
use fair_sema::form::Valued;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::std_items::role::CoreNative;
use fair_syntax::NodeRef;
use fair_terms::{
    Atom, Binder, Callee, Constructed, Domain, FieldSource, Form, HoleLimit, MemberIn, Operation,
    Pat, PatRef, PlaceRoot, Provided, TermRef, Test, Undecided,
};
use fair_types::asks::RefineId;
use fair_types::kind::{TyForm, TyId};

use crate::obligations::{Step, invariant_id, refinement_id};
use crate::{DerivedObligation, Design, ObligationKind};

/// A record, enum or unnamed union a term handles.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum TypeDecl {
    Record(RecordId),
    Enum(EnumId),
    /// An unnamed union, by its sum type.
    Union(TyId),
}

/// A const, declared value or callable a term computes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum OpDecl {
    Const(ConstId),
    Value(ValueId),
    Fn(FnId),
    Method(MethodId),
    Answer(AnswerId),
}

impl OpDecl {
    /// Its callable, none for a const and a declared value.
    pub(crate) fn callable(self) -> Option<Callable> {
        todo!()
    }
}

/// How the design computes an op's answer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DesignAnswer {
    /// From its written body.
    Body,
    /// From the relation that fixes it ([`Declared::fixed`]): an op code need not carry, with no
    /// written body, no frame and no type parameter.
    Fixed,
}

/// What a statement reads of a scope's code, through every design function it reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reached {
    /// Nothing the scope's code carries.
    Nothing,
    /// The scope's code only through what these statements hold, by their ids: a const's value
    /// statement, the branches of an op with a body, the invariant and field refinements of a type
    /// it ranges over.
    Held(BTreeSet<String>),
    /// The op at this path, which the scope's code carries and no statement of the set holds: it
    /// has no body, or its body states nothing.
    Unheld(String),
}

/// What a statement reaches: what it reads of the scope's code, and every op and type it reaches.
pub(crate) struct Reach {
    pub(crate) reached: Reached,
    /// Each op its terms compute and each op those run, through every body.
    pub(crate) ops: BTreeSet<OpDecl>,
    /// Each type it ranges over whole, and each type a value of one of them holds.
    pub(crate) types: BTreeSet<TypeDecl>,
}

/// A walk of a statement's terms: the arm its path takes of each match on it, whose other arms'
/// values it leaves out, whether it takes only the types the terms write, and each call it met
/// that the design computes whole.
pub(crate) struct Along<'t, 'p> {
    path: &'p [Step<'t>],
    /// It takes the types the terms build, test and range over, and not the type of each term.
    written: bool,
    pub(crate) whole: Vec<(TermRef<'t>, FnId)>,
    /// State the selected arms read or prime on a walk of written names.
    pub(crate) places: Vec<StatePlace>,
}

impl<'t, 'p> Along<'t, 'p> {
    /// A walk of every type along `path`.
    pub(crate) fn path(path: &'p [Step<'t>]) -> Self {
        todo!()
    }

    /// A walk of the types the terms write along `path`.
    pub(crate) fn written(path: &'p [Step<'t>]) -> Self {
        todo!()
    }

    /// The arm the path takes of the match `term`, where it is on the path.
    fn taken(&self, term: TermRef<'t>) -> Option<usize> {
        todo!()
    }

    fn place(&mut self, state: StatePlace) {
        todo!()
    }
}

/// The statements of a set by the node each states, which hold the code to what a term reads.
pub(crate) struct Holders {
    by_node: BTreeMap<String, Vec<(ObligationKind, String)>>,
    ids: BTreeSet<String>,
}

impl Holders {
    pub(crate) fn of<'s>(set: impl IntoIterator<Item = &'s DerivedObligation>) -> Self {
        todo!()
    }

    /// The ids of the statements of `kind` of the node at `path`.
    fn of_node<'h>(&'h self, path: &str, kind: ObligationKind) -> impl Iterator<Item = &'h str> {
        todo!()
    }
}

/// The code a scope of the design must carry, which a statement's terms are walked against.
pub(crate) struct ScopeCode<'a> {
    design: &'a Design,
    model: &'a Modelled,
    scope: &'a BTreeSet<NodeKey>,
    /// The consts, fns, methods and answers declared in scope.
    direct: BTreeSet<OpDecl>,
}

impl<'a> ScopeCode<'a> {
    /// The code `scope` of `design` must carry, every node where it is empty; the fns of
    /// `left_out` are no part of it.
    pub(crate) fn new(
        design: &'a Design,
        scope: &'a BTreeSet<NodeKey>,
        left_out: &BTreeSet<FnId>,
    ) -> Self {
        todo!()
    }

    pub(crate) fn in_scope(&self, at: Option<NodeRef>) -> bool {
        todo!()
    }

    /// The key of the node at `at`, none where it has none.
    pub(crate) fn key_of(&self, at: Option<NodeRef>) -> Option<NodeKey> {
        todo!()
    }

    /// The declaration of an op, none for a declared value.
    pub(crate) fn declared(&self, decl: OpDecl) -> Option<Declared<'a, Any>> {
        todo!()
    }

    /// The declaration of a record or enum, none for a union.
    pub(crate) fn type_declared(&self, decl: TypeDecl) -> Option<Declared<'a, Any>> {
        todo!()
    }

    pub(crate) fn op_path(&self, decl: OpDecl) -> String {
        todo!()
    }

    /// Whether code must carry the op, by the design's own answer: a `pub` declaration of a
    /// public owner that no `via observed`, `via law` or `via world.below` puts outside code.
    pub(crate) fn carried_in_code(&self, decl: OpDecl) -> bool {
        todo!()
    }

    /// Whether this scope's code must carry the op: it is declared in scope and code must carry
    /// it. An op another scope's code carries, std's among them, is not.
    pub(crate) fn carried_here(&self, decl: OpDecl) -> bool {
        todo!()
    }

    /// Whether a method states a frame (`reads`/`writes`), so a call is a step on its receiver.
    pub(crate) fn is_framed(&self, decl: OpDecl) -> bool {
        todo!()
    }

    /// Whether a fn or method takes type parameters.
    pub(crate) fn is_generic(&self, decl: OpDecl) -> bool {
        todo!()
    }

    /// How the design computes an op's answer; none for a const, a declared value, a framed
    /// method, and an op the design states no answer of.
    pub(crate) fn design_answer(&self, decl: OpDecl) -> Option<DesignAnswer> {
        todo!()
    }

    /// Whether the design gives the op's answer by its body.
    pub(crate) fn has_body(&self, decl: OpDecl) -> bool {
        todo!()
    }

    /// Whether the design leaves the answer of an op with no frame to the code.
    pub(crate) fn left_to_code(&self, decl: OpDecl) -> bool {
        todo!()
    }

    pub(crate) fn variant_enum(&self, vid: VariantId) -> Option<EnumId> {
        todo!()
    }

    /// The fields of a record, or of the payloads of an enum's variants, each with its type where
    /// it has one. A union has none: its members are types of their own.
    pub(crate) fn fields(&self, decl: TypeDecl) -> Vec<(FieldId, Option<TyId>)> {
        todo!()
    }

    pub(crate) fn collect_ty_deps(
        &self,
        ty: TyId,
        types: &mut BTreeSet<TypeDecl>,
        refines: &mut BTreeSet<RefineId>,
    ) {
        todo!()
    }

    /// Adds the type `ty` a term has but does not write, on a walk of every type.
    fn inferred_ty(
        &self,
        ty: TyId,
        types: &mut BTreeSet<TypeDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &Along<'_, '_>,
    ) {
        todo!()
    }

    /// Whether the design computes a call of the std function `f` whole where its arguments are
    /// fixed: the generated Rust has no runtime of it, and its arguments alone fix its value.
    pub(crate) fn computed_whole(&self, f: FnId) -> bool {
        todo!()
    }

    /// Adds to `types`, `ops` and `refines` each type, op and refinement `term` names along
    /// `walk`'s path, and to its `whole` each call in it the design computes whole: a read of the
    /// model, whose arguments are no part of it, and a call [`Self::computed_whole`] holds.
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive dependency walk across every fair_terms::Form variant"
    )]
    pub(crate) fn collect_term_deps<'t>(
        &self,
        term: TermRef<'t>,
        types: &mut BTreeSet<TypeDecl>,
        ops: &mut BTreeSet<OpDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &mut Along<'t, '_>,
    ) {
        todo!()
    }

    fn collect_domain_deps<'t>(
        &self,
        domain: Domain<fair_terms::Viewed<'t>>,
        types: &mut BTreeSet<TypeDecl>,
        ops: &mut BTreeSet<OpDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &mut Along<'t, '_>,
    ) {
        todo!()
    }

    pub(crate) fn collect_pat_deps<'t>(
        &self,
        pat: PatRef<'t>,
        types: &mut BTreeSet<TypeDecl>,
        ops: &mut BTreeSet<OpDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &mut Along<'t, '_>,
    ) {
        todo!()
    }

    /// What a statement that states `read`, along the arms of `path`, over parameters of the
    /// types `bound` reads of this scope's code, through every design function it reaches. It is
    /// held by the statements that hold the code to each such thing: a const's value statement,
    /// the branches of an op with a body, and the invariant and field refinements of each type it
    /// ranges over or that such a type holds. It reads an op the code carries that none holds
    /// where the op has no body or its body states nothing.
    pub(crate) fn reach<'t>(
        &self,
        read: &[TermRef<'t>],
        path: &[Step<'t>],
        bound: &[TyId],
        held: &Holders,
    ) -> Reach {
        todo!()
    }

    /// What reading `ops` and ranging over `ranged` reads of this scope's code.
    fn held_by(
        &self,
        ops: &BTreeSet<OpDecl>,
        ranged: &BTreeSet<TypeDecl>,
        held: &Holders,
    ) -> Reached {
        todo!()
    }

    /// Adds to `ops` each op `term` computes along the arms of `path` and to `ranged` each type it
    /// ranges over whole, not a collection's members, which the design computes; through the
    /// default of each field it builds.
    fn collect_computed<'t>(
        &self,
        term: TermRef<'t>,
        path: &[Step<'t>],
        ops: &mut BTreeSet<OpDecl>,
        ranged: &mut BTreeSet<TypeDecl>,
    ) {
        todo!()
    }

    /// What [`Self::collect_computed`] adds of the body of `decl`, where it has one.
    fn collect_computed_in_body(
        &self,
        decl: OpDecl,
        ops: &mut BTreeSet<OpDecl>,
        ranged: &mut BTreeSet<TypeDecl>,
    ) {
        todo!()
    }

    /// Adds to `types` each type a value of one of them holds, by its fields.
    fn close_held_types(&self, types: &mut BTreeSet<TypeDecl>) {
        todo!()
    }

    /// The path of the record or enum `decl` where it is declared in scope and code must carry it.
    fn type_carried_here(&self, decl: TypeDecl) -> Option<String> {
        todo!()
    }
}

/// `term` with each narrowing and coercion around it taken off.
pub(crate) fn peel_narrow_coerce(mut term: TermRef<'_>) -> TermRef<'_> {
    todo!()
}

/// Whether `term` reads no input: no local it does not bind itself, no state, no step's answer
/// and no free choice.
pub(crate) fn reads_no_input(term: TermRef<'_>) -> bool {
    todo!()
}

/// Whether `comparison` compares a term with itself, so it holds or fails whatever the term's
/// value.
pub(crate) fn compares_itself(comparison: TermRef<'_>) -> bool {
    todo!()
}

/// Whether `term` is a hole or a choice the code makes, a value the design leaves open.
pub(crate) fn left_open(term: TermRef<'_>) -> bool {
    todo!()
}
