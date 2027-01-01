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
        match self {
            OpDecl::Fn(f) => Some(Callable::Fn(f)),
            OpDecl::Method(m) => Some(Callable::Method(m)),
            OpDecl::Answer(a) => Some(Callable::Answer(a)),
            OpDecl::Const(_) | OpDecl::Value(_) => None,
        }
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
        Along {
            path,
            written: false,
            whole: Vec::new(),
            places: Vec::new(),
        }
    }

    /// A walk of the types the terms write along `path`.
    pub(crate) fn written(path: &'p [Step<'t>]) -> Self {
        Along {
            written: true,
            ..Along::path(path)
        }
    }

    /// The arm the path takes of the match `term`, where it is on the path.
    fn taken(&self, term: TermRef<'t>) -> Option<usize> {
        (self.path.iter())
            .find(|step| step.matched == term)
            .map(|step| step.arm)
    }

    fn place(&mut self, state: StatePlace) {
        if self.written {
            self.places.push(state);
        }
    }
}

/// The statements of a set by the node each states, which hold the code to what a term reads.
pub(crate) struct Holders {
    by_node: BTreeMap<String, Vec<(ObligationKind, String)>>,
    ids: BTreeSet<String>,
}

impl Holders {
    pub(crate) fn of<'s>(set: impl IntoIterator<Item = &'s DerivedObligation>) -> Self {
        let mut holders = Holders {
            by_node: BTreeMap::new(),
            ids: BTreeSet::new(),
        };
        for statement in set {
            (holders.by_node.entry(statement.node.clone()).or_default())
                .push((statement.kind, statement.id.clone()));
            holders.ids.insert(statement.id.clone());
        }
        holders
    }

    /// The ids of the statements of `kind` of the node at `path`.
    fn of_node<'h>(&'h self, path: &str, kind: ObligationKind) -> impl Iterator<Item = &'h str> {
        (self.by_node.get(path).into_iter().flatten())
            .filter(move |(at, _)| *at == kind)
            .map(|(_, id)| id.as_str())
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
        let mut code = ScopeCode {
            design,
            model: design.modelled(),
            scope,
            direct: BTreeSet::new(),
        };
        let model = code.model;
        let mut direct = BTreeSet::new();
        for c in model.declared_by_design::<kind::Const>() {
            if code.in_scope(c.at()) {
                direct.insert(OpDecl::Const(c.id()));
            }
        }
        for f in model.declared_by_design::<kind::Fn>() {
            if code.in_scope(f.at()) && !f.is_computed() && !left_out.contains(&f.id()) {
                direct.insert(OpDecl::Fn(f.id()));
            }
        }
        for m in model.declared_by_design::<kind::Method>() {
            if code.in_scope(m.at()) {
                direct.insert(OpDecl::Method(m.id()));
            }
        }
        for ans in model.declared_by_design::<kind::Answer>() {
            if code.in_scope(ans.at()) {
                direct.insert(OpDecl::Answer(ans.id()));
            }
        }
        code.direct = direct;
        code
    }

    pub(crate) fn in_scope(&self, at: Option<NodeRef>) -> bool {
        self.scope.is_empty() || self.key_of(at).is_some_and(|k| self.scope.contains(&k))
    }

    /// The key of the node at `at`, none where it has none.
    pub(crate) fn key_of(&self, at: Option<NodeRef>) -> Option<NodeKey> {
        let node_ref = at?;
        (self.design.uses().keyed(node_ref)).or_else(|| self.design.keyed().key_of(node_ref))
    }

    /// The declaration of an op, none for a declared value.
    pub(crate) fn declared(&self, decl: OpDecl) -> Option<Declared<'a, Any>> {
        Some(match decl {
            OpDecl::Const(c) => self.model.handle::<kind::Const>(c).any(),
            OpDecl::Value(_) => return None,
            OpDecl::Fn(f) => self.model.handle::<kind::Fn>(f).any(),
            OpDecl::Method(m) => self.model.handle::<kind::Method>(m).any(),
            OpDecl::Answer(a) => self.model.handle::<kind::Answer>(a).any(),
        })
    }

    /// The declaration of a record or enum, none for a union.
    pub(crate) fn type_declared(&self, decl: TypeDecl) -> Option<Declared<'a, Any>> {
        match decl {
            TypeDecl::Record(r) => Some(self.model.handle::<kind::Record>(r).any()),
            TypeDecl::Enum(e) => Some(self.model.handle::<kind::Enum>(e).any()),
            TypeDecl::Union(_) => None,
        }
    }

    pub(crate) fn op_path(&self, decl: OpDecl) -> String {
        match decl {
            OpDecl::Const(c) => self.model.handle::<kind::Const>(c).path().to_string(),
            OpDecl::Value(v) => (self.model.signed().names().symbols())
                .path(v.symbol())
                .to_string(),
            OpDecl::Fn(f) => self.model.handle::<kind::Fn>(f).path().to_string(),
            OpDecl::Method(m) => self.model.handle::<kind::Method>(m).path().to_string(),
            OpDecl::Answer(a) => self.model.handle::<kind::Answer>(a).path().to_string(),
        }
    }

    /// Whether code must carry the op, by the design's own answer: a `pub` declaration of a
    /// public owner that no `via observed`, `via law` or `via world.below` puts outside code.
    pub(crate) fn carried_in_code(&self, decl: OpDecl) -> bool {
        (self.declared(decl))
            .is_some_and(|declared| self.design.declaration_carried_in_code(declared))
    }

    /// Whether this scope's code must carry the op: it is declared in scope and code must carry
    /// it. An op another scope's code carries, std's among them, is not.
    pub(crate) fn carried_here(&self, decl: OpDecl) -> bool {
        self.direct.contains(&decl) && self.carried_in_code(decl)
    }

    /// Whether a method states a frame (`reads`/`writes`), so a call is a step on its receiver.
    pub(crate) fn is_framed(&self, decl: OpDecl) -> bool {
        matches!(decl, OpDecl::Method(m) if self.model.signed().sigs().of(m).is_ok_and(|sig| sig.framed))
    }

    /// Whether a fn or method takes type parameters.
    pub(crate) fn is_generic(&self, decl: OpDecl) -> bool {
        let generic = match decl {
            OpDecl::Fn(f) => Generic::Fn(f),
            OpDecl::Method(m) => Generic::Method(m),
            OpDecl::Const(_) | OpDecl::Value(_) | OpDecl::Answer(_) => return false,
        };
        !(self.model.signed().names().symbols())
            .type_params_of(generic)
            .is_empty()
    }

    /// How the design computes an op's answer; none for a const, a declared value, a framed
    /// method, and an op the design states no answer of.
    pub(crate) fn design_answer(&self, decl: OpDecl) -> Option<DesignAnswer> {
        if self.is_framed(decl) {
            return None;
        }
        let callable = decl.callable()?;
        let written = (self.model.handle::<kind::CallableDecl>(callable).sound())
            .is_some_and(|body| !left_open(body.root()));
        if written {
            return Some(DesignAnswer::Body);
        }
        // Code must answer an op it carries, whatever the design states of it, and an op whose
        // guards may leave an input with no answer.
        (!self.carried_in_code(decl)
            && !self.is_generic(decl)
            && (self.model.handle::<kind::CallableDecl>(callable).fixed())
                .is_ok_and(|fixed| fixed.covered().is_ok()))
        .then_some(DesignAnswer::Fixed)
    }

    /// Whether the design gives the op's answer by its body.
    pub(crate) fn has_body(&self, decl: OpDecl) -> bool {
        self.design_answer(decl) == Some(DesignAnswer::Body)
    }

    /// Whether the design leaves the answer of an op with no frame to the code.
    pub(crate) fn left_to_code(&self, decl: OpDecl) -> bool {
        decl.callable().is_some() && !self.is_framed(decl) && self.design_answer(decl).is_none()
    }

    pub(crate) fn variant_enum(&self, vid: VariantId) -> Option<EnumId> {
        self.model
            .handle::<kind::Variant>(vid)
            .above()
            .and_then(Declared::as_kind::<kind::Enum>)
            .map(|e| e.id())
    }

    /// The fields of a record, or of the payloads of an enum's variants, each with its type where
    /// it has one. A union has none: its members are types of their own.
    pub(crate) fn fields(&self, decl: TypeDecl) -> Vec<(FieldId, Option<TyId>)> {
        let signed = self.model.signed();
        match decl {
            TypeDecl::Record(rec_id) => match signed.names().layouts().fields_of(rec_id) {
                Some(Ok(fields)) => (fields.into_iter())
                    .map(|fid| (fid, signed.sigs().of(fid).ok().copied()))
                    .collect(),
                _ => Vec::new(),
            },
            TypeDecl::Enum(enum_id) => (signed.names().symbols().variants(enum_id).iter())
                .filter_map(|&var_id| signed.sigs().payload(var_id).ok())
                .flat_map(|payload| payload.into_iter().map(|(fid, ty)| (fid, Some(ty))))
                .collect(),
            TypeDecl::Union(_) => Vec::new(),
        }
    }

    pub(crate) fn collect_ty_deps(
        &self,
        ty: TyId,
        types: &mut BTreeSet<TypeDecl>,
        refines: &mut BTreeSet<RefineId>,
    ) {
        let ty_arena = self.model.signed().types();
        match ty_arena.kind(ty) {
            TyForm::Record(rec) => {
                types.insert(TypeDecl::Record(rec.of));
                for &arg in &rec.args {
                    self.collect_ty_deps(arg, types, refines);
                }
            }
            TyForm::Enum(en) => {
                types.insert(TypeDecl::Enum(en.of));
                for &arg in &en.args {
                    self.collect_ty_deps(arg, types, refines);
                }
            }
            TyForm::Optional(opt) => self.collect_ty_deps(opt.0, types, refines),
            TyForm::Listed(list) => self.collect_ty_deps(list.of, types, refines),
            TyForm::Map(map) => {
                self.collect_ty_deps(map.key, types, refines);
                self.collect_ty_deps(map.value, types, refines);
            }
            TyForm::Refined(ref_) => {
                refines.insert(ref_.by);
                self.collect_ty_deps(ref_.of, types, refines);
            }
            TyForm::Sum(sum) => {
                types.insert(TypeDecl::Union(ty));
                for &arm in &sum.0 {
                    self.collect_ty_deps(arm, types, refines);
                }
            }
            TyForm::Tuple(tuple) => {
                for &elem in &tuple.0 {
                    self.collect_ty_deps(elem, types, refines);
                }
            }
            TyForm::Arm(arm) => {
                if let Some(en) = self.variant_enum(arm.0) {
                    types.insert(TypeDecl::Enum(en));
                }
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::None(_)
            | TyForm::Param(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => {}
        }
    }

    /// Adds the type `ty` a term has but does not write, on a walk of every type.
    fn inferred_ty(
        &self,
        ty: TyId,
        types: &mut BTreeSet<TypeDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &Along<'_, '_>,
    ) {
        if !walk.written {
            self.collect_ty_deps(ty, types, refines);
        }
    }

    /// Whether the design computes a call of the std function `f` whole where its arguments are
    /// fixed: the generated Rust has no runtime of it, and its arguments alone fix its value.
    pub(crate) fn computed_whole(&self, f: FnId) -> bool {
        let vocab = self.model.vocab();
        vocab.computes(f)
            && vocab.fn_op(f).is_none()
            && vocab.core_native(f) != Some(CoreNative::Reach)
            && !vocab.reads_design(f)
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
        self.inferred_ty(term.ty(), types, refines, walk);
        match term.form() {
            Form::Atom(Atom::Const(c)) => {
                ops.insert(OpDecl::Const(c));
            }
            Form::Atom(Atom::Value(v)) => {
                ops.insert(OpDecl::Value(v));
            }
            Form::Call(Callee::Fn(f), _, _) if self.model.vocab().reads_model(f) => {
                walk.whole.push((term, f));
            }
            Form::Call(callee, targs, args) => {
                for ta in targs {
                    if let Some(ty) = ta.ty() {
                        self.collect_ty_deps(ty, types, refines);
                    }
                }
                match callee {
                    Callee::Fn(f) => {
                        // Its arguments are walked too: the emitter computes it whole only where
                        // they ask the crate nothing, which it reads from what they need.
                        if self.computed_whole(f) {
                            walk.whole.push((term, f));
                        }
                        if !self.model.handle::<kind::Fn>(f).is_computed()
                            && self.model.vocab().core_native(f) != Some(CoreNative::Reach)
                        {
                            ops.insert(OpDecl::Fn(f));
                        }
                    }
                    Callee::Method(m) => {
                        ops.insert(OpDecl::Method(m));
                    }
                    Callee::Provided(Provided::Answer(a)) => {
                        ops.insert(OpDecl::Answer(a));
                    }
                    Callee::Provided(Provided::Contract(_)) | Callee::Made(_) => {}
                }
                for arg in args {
                    self.collect_term_deps(arg, types, ops, refines, walk);
                }
            }
            Form::Computed(_, targs, args) => {
                for ta in targs {
                    if let Some(ty) = ta.ty() {
                        self.collect_ty_deps(ty, types, refines);
                    }
                }
                for arg in args {
                    self.collect_term_deps(arg, types, ops, refines, walk);
                }
            }
            Form::Op(op) => match op {
                Operation::Not { of, .. }
                | Operation::Neg(_, of)
                | Operation::Field(_, of)
                | Operation::TupleIndex(_, of)
                | Operation::ArmField(_, of)
                | Operation::Coerce(_, of) => {
                    self.collect_term_deps(of, types, ops, refines, walk);
                }
                Operation::Logic(_, [l, r])
                | Operation::Equal(_, _, [l, r])
                | Operation::Order(_, _, [l, r])
                | Operation::Arith(_, _, [l, r])
                | Operation::SetOp(_, [l, r])
                | Operation::Subset([l, r])
                | Operation::Concat([l, r])
                | Operation::Range([l, r])
                | Operation::Fill([l, r]) => {
                    self.collect_term_deps(l, types, ops, refines, walk);
                    self.collect_term_deps(r, types, ops, refines, walk);
                }
                Operation::List(xs) | Operation::Set(xs) | Operation::Tuple(xs) => {
                    for x in xs {
                        self.collect_term_deps(x, types, ops, refines, walk);
                    }
                }
                Operation::Map(entries) => {
                    for (k, v) in entries {
                        self.collect_term_deps(k, types, ops, refines, walk);
                        self.collect_term_deps(v, types, ops, refines, walk);
                    }
                }
                Operation::Make {
                    of,
                    spreads,
                    fields,
                } => {
                    match of {
                        Constructed::Record(r) => {
                            types.insert(TypeDecl::Record(r));
                        }
                        Constructed::Variant(v) => {
                            if let Some(en) = self.variant_enum(v) {
                                types.insert(TypeDecl::Enum(en));
                            }
                        }
                    }
                    for s in spreads {
                        self.collect_term_deps(s, types, ops, refines, walk);
                    }
                    for (_, src) in fields {
                        if let FieldSource::Given { term: ft, .. } = src {
                            self.collect_term_deps(ft, types, ops, refines, walk);
                        }
                    }
                }
                Operation::Member { elem, of, .. } => {
                    self.collect_term_deps(elem, types, ops, refines, walk);
                    match of {
                        MemberIn::Collection(c, _) => {
                            self.collect_term_deps(c, types, ops, refines, walk);
                        }
                        MemberIn::Type(ty, _) => self.collect_ty_deps(ty, types, refines),
                        MemberIn::Range(r) => {
                            self.collect_term_deps(r.low, types, ops, refines, walk);
                            self.collect_term_deps(r.high, types, ops, refines, walk);
                        }
                    }
                }
            },
            Form::Binder(binder) => match binder {
                Binder::Value {
                    vars,
                    over,
                    filter,
                    body,
                    ..
                } => {
                    for v in vars {
                        self.inferred_ty(v.ty(), types, refines, walk);
                    }
                    self.collect_domain_deps(over, types, ops, refines, walk);
                    if let Some(f) = filter {
                        self.collect_term_deps(f, types, ops, refines, walk);
                    }
                    self.collect_term_deps(body, types, ops, refines, walk);
                }
                Binder::ByKeys {
                    vars,
                    over,
                    filter,
                    keys,
                    ..
                } => {
                    for v in vars {
                        self.inferred_ty(v.ty(), types, refines, walk);
                    }
                    self.collect_domain_deps(over, types, ops, refines, walk);
                    if let Some(f) = filter {
                        self.collect_term_deps(f, types, ops, refines, walk);
                    }
                    for (k, _) in keys {
                        self.collect_term_deps(k, types, ops, refines, walk);
                    }
                }
            },
            Form::Match(subjects, arms) => {
                for s in subjects {
                    self.collect_term_deps(s, types, ops, refines, walk);
                }
                let taken = walk.taken(term);
                for (at, arm) in arms.into_iter().enumerate() {
                    if taken.is_some_and(|taken| at > taken) {
                        break;
                    }
                    for pat in arm.pats {
                        self.collect_pat_deps(pat, types, ops, refines, walk);
                    }
                    if let Some(w) = arm.when {
                        self.collect_term_deps(w, types, ops, refines, walk);
                    }
                    if taken.is_none_or(|taken| at == taken) {
                        self.collect_term_deps(arm.value, types, ops, refines, walk);
                    }
                }
            }
            Form::Takes(pairs) => {
                for (e, pat) in pairs {
                    self.collect_term_deps(e, types, ops, refines, walk);
                    self.collect_pat_deps(pat, types, ops, refines, walk);
                }
            }
            Form::Narrowed(inner) | Form::Gave(inner) => {
                self.collect_term_deps(inner, types, ops, refines, walk);
            }
            Form::Undecided(u) => match u {
                Undecided::Among { of, holds } => {
                    self.collect_domain_deps(of, types, ops, refines, walk);
                    if let Some(cond) = holds {
                        self.inferred_ty(cond.it.ty(), types, refines, walk);
                        self.collect_term_deps(cond.holds, types, ops, refines, walk);
                    }
                }
                Undecided::Hole { bound, interim } => {
                    if let Some(b) = bound {
                        match b {
                            HoleLimit::In(d) => {
                                self.collect_domain_deps(d, types, ops, refines, walk);
                            }
                            HoleLimit::Where(cond) => {
                                self.inferred_ty(cond.it.ty(), types, refines, walk);
                                self.collect_term_deps(cond.holds, types, ops, refines, walk);
                            }
                        }
                    }
                    if let Some(t) = interim {
                        self.collect_term_deps(t, types, ops, refines, walk);
                    }
                }
                Undecided::Extreme(t) => self.collect_term_deps(t, types, ops, refines, walk),
            },
            Form::Primed(place) => match place.root {
                PlaceRoot::Local(local) => self.inferred_ty(local.ty(), types, refines, walk),
                PlaceRoot::Held(state) => walk.place(state),
            },
            Form::Held(state) => walk.place(state),
            Form::Known(_) | Form::Local(_) | Form::Temporal(_) | Form::Error(..) => {}
        }
    }

    fn collect_domain_deps<'t>(
        &self,
        domain: Domain<fair_terms::Viewed<'t>>,
        types: &mut BTreeSet<TypeDecl>,
        ops: &mut BTreeSet<OpDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &mut Along<'t, '_>,
    ) {
        match domain {
            Domain::Collection(c) => self.collect_term_deps(c, types, ops, refines, walk),
            Domain::Type(ty) => self.collect_ty_deps(ty, types, refines),
            Domain::Range(r) => {
                self.collect_term_deps(r.low, types, ops, refines, walk);
                self.collect_term_deps(r.high, types, ops, refines, walk);
            }
        }
    }

    pub(crate) fn collect_pat_deps<'t>(
        &self,
        pat: PatRef<'t>,
        types: &mut BTreeSet<TypeDecl>,
        ops: &mut BTreeSet<OpDecl>,
        refines: &mut BTreeSet<RefineId>,
        walk: &mut Along<'t, '_>,
    ) {
        match pat.form() {
            Pat::Wild | Pat::Error(_) => {}
            Pat::Bind(local) => self.inferred_ty(local.ty(), types, refines, walk),
            Pat::Any(alts) => {
                for a in alts {
                    self.collect_pat_deps(a, types, ops, refines, walk);
                }
            }
            Pat::Test(test, _) => match test {
                Test::Arm(ctor, fields) => {
                    match ctor {
                        Constructed::Record(r) => {
                            types.insert(TypeDecl::Record(r));
                        }
                        Constructed::Variant(v) => {
                            if let Some(en) = self.variant_enum(v) {
                                types.insert(TypeDecl::Enum(en));
                            }
                        }
                    }
                    for (_, fp) in fields {
                        self.collect_pat_deps(fp, types, ops, refines, walk);
                    }
                }
                Test::Value(t) => self.collect_term_deps(t, types, ops, refines, walk),
                Test::InType(local, ty) => {
                    if let Some(l) = local {
                        self.inferred_ty(l.ty(), types, refines, walk);
                    }
                    self.collect_ty_deps(ty, types, refines);
                }
                Test::List(elems, rest) => {
                    for el in elems {
                        self.collect_pat_deps(el, types, ops, refines, walk);
                    }
                    if let Some(r) = rest {
                        self.collect_pat_deps(r, types, ops, refines, walk);
                    }
                }
                Test::Tuple(elems) => {
                    for el in elems {
                        self.collect_pat_deps(el, types, ops, refines, walk);
                    }
                }
                Test::Written(_) | Test::Number(_, _) => {}
            },
        }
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
        // What it computes: the ops it calls, the bodies they run and the defaults of the fields
        // they build; a record it builds is not checked against its invariant.
        let (mut ops, mut ranged) = (BTreeSet::new(), BTreeSet::new());
        for &ty in bound {
            self.collect_ty_deps(ty, &mut ranged, &mut BTreeSet::new());
        }
        for &term in read {
            self.collect_computed(term, path, &mut ops, &mut ranged);
        }
        let mut open: Vec<OpDecl> = ops.iter().copied().collect();
        while let Some(decl) = open.pop() {
            let (mut called, mut body_ranged) = (BTreeSet::new(), BTreeSet::new());
            self.collect_computed_in_body(decl, &mut called, &mut body_ranged);
            // A carried op's branches hold what its body ranges over.
            if !self.carried_here(decl) {
                ranged.extend(body_ranged);
            }
            open.extend(called.into_iter().filter(|&callee| ops.insert(callee)));
        }
        self.close_held_types(&mut ranged);
        let reached = self.held_by(&ops, &ranged, held);
        Reach {
            reached,
            ops,
            types: ranged,
        }
    }

    /// What reading `ops` and ranging over `ranged` reads of this scope's code.
    fn held_by(
        &self,
        ops: &BTreeSet<OpDecl>,
        ranged: &BTreeSet<TypeDecl>,
        held: &Holders,
    ) -> Reached {
        let mut rests = BTreeSet::new();
        for &decl in ops.iter().filter(|&&d| self.carried_here(d)) {
            let path = self.op_path(decl);
            if matches!(decl, OpDecl::Const(_)) {
                rests.extend(
                    held.of_node(&path, ObligationKind::ConstValue)
                        .map(str::to_owned),
                );
                continue;
            }
            let branches: Vec<&str> = held.of_node(&path, ObligationKind::Branch).collect();
            if !self.has_body(decl) || branches.is_empty() {
                return Reached::Unheld(path);
            }
            rests.extend(branches.into_iter().map(str::to_owned));
        }
        for &decl in ranged {
            let Some(path) = self.type_carried_here(decl) else {
                continue;
            };
            let fields = (self.fields(decl).into_iter()).map(|(field, _)| {
                refinement_id(&self.model.handle::<kind::Field>(field).path().to_string())
            });
            rests.extend(
                [invariant_id(&path)]
                    .into_iter()
                    .chain(fields)
                    .filter(|id| held.ids.contains(id)),
            );
        }
        if rests.is_empty() {
            Reached::Nothing
        } else {
            Reached::Held(rests)
        }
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
        let (names, refines) = (&mut BTreeSet::new(), &mut BTreeSet::new());
        self.collect_term_deps(term, names, ops, refines, &mut Along::path(path));
        let walk = Along::path(path);
        let mut open = vec![term];
        while let Some(term) = open.pop() {
            let form = term.form();
            if let Form::Binder(Binder::Value { over, .. } | Binder::ByKeys { over, .. }) = &form
                && let Domain::Type(ty) = over
            {
                self.collect_ty_deps(*ty, ranged, &mut BTreeSet::new());
            }
            if let Form::Op(Operation::Make { fields, .. }) = &form {
                for (fid, src) in fields {
                    if matches!(src, FieldSource::Default | FieldSource::Inherited(_))
                        && let Some(body) = self.model.handle::<kind::Field>(*fid).sound()
                    {
                        self.collect_computed(body.root(), &[], ops, ranged);
                    }
                }
            }
            if let (Form::Match(subjects, arms), Some(taken)) = (&form, walk.taken(term)) {
                open.extend(subjects.iter().copied());
                open.extend(arms.iter().take(taken + 1).filter_map(|arm| arm.when));
                open.extend(arms.get(taken).map(|arm| arm.value));
            } else {
                let parts: Vec<TermRef<'_>> = form.all_parts();
                open.extend(parts);
            }
        }
    }

    /// What [`Self::collect_computed`] adds of the body of `decl`, where it has one.
    fn collect_computed_in_body(
        &self,
        decl: OpDecl,
        ops: &mut BTreeSet<OpDecl>,
        ranged: &mut BTreeSet<TypeDecl>,
    ) {
        match decl {
            OpDecl::Const(c) => {
                if let Some(body) = self.model.handle::<kind::Const>(c).sound() {
                    self.collect_computed(body.root(), &[], ops, ranged);
                }
            }
            OpDecl::Value(v) => {
                if let Ok(Some(body)) = self.model.bodies().open(Valued::Line(v)) {
                    self.collect_computed(body.root(), &[], ops, ranged);
                }
            }
            OpDecl::Fn(_) | OpDecl::Method(_) | OpDecl::Answer(_) => {
                if let Some(callable) = decl.callable()
                    && let Some(body) = self.model.handle::<kind::CallableDecl>(callable).sound()
                {
                    self.collect_computed(body.root(), &[], ops, ranged);
                }
            }
        }
    }

    /// Adds to `types` each type a value of one of them holds, by its fields.
    fn close_held_types(&self, types: &mut BTreeSet<TypeDecl>) {
        let mut open: Vec<TypeDecl> = types.iter().copied().collect();
        while let Some(decl) = open.pop() {
            let mut held = BTreeSet::new();
            for ty in self.fields(decl).into_iter().filter_map(|(_, ty)| ty) {
                self.collect_ty_deps(ty, &mut held, &mut BTreeSet::new());
            }
            open.extend(held.into_iter().filter(|&held| types.insert(held)));
        }
    }

    /// The path of the record or enum `decl` where it is declared in scope and code must carry it.
    fn type_carried_here(&self, decl: TypeDecl) -> Option<String> {
        let declared = self.type_declared(decl)?;
        (self.in_scope(declared.at()) && self.design.declaration_carried_in_code(declared))
            .then(|| declared.path().to_string())
    }
}

/// `term` with each narrowing and coercion around it taken off.
pub(crate) fn peel_narrow_coerce(mut term: TermRef<'_>) -> TermRef<'_> {
    loop {
        match term.form() {
            Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) => term = inner,
            _ => return term,
        }
    }
}

/// Whether `term` reads no input: no local it does not bind itself, no state, no step's answer
/// and no free choice.
pub(crate) fn reads_no_input(term: TermRef<'_>) -> bool {
    if !term.reads_locals().is_some_and(|locals| locals.is_empty()) {
        return false;
    }
    let mut open = vec![term];
    while let Some(term) = open.pop() {
        let form = term.form();
        if matches!(
            form,
            Form::Held(_)
                | Form::Primed(_)
                | Form::Gave(_)
                | Form::Temporal(_)
                | Form::Undecided(_)
        ) {
            return false;
        }
        let parts: Vec<TermRef<'_>> = form.all_parts();
        open.extend(parts);
    }
    true
}

/// Whether `comparison` compares a term with itself, so it holds or fails whatever the term's
/// value.
pub(crate) fn compares_itself(comparison: TermRef<'_>) -> bool {
    matches!(
        comparison.form(),
        Form::Op(Operation::Equal(_, _, [left, right]) | Operation::Order(_, _, [left, right]))
            if peel_narrow_coerce(left).structurally_eq(peel_narrow_coerce(right))
    )
}

/// Whether `term` is a hole or a choice the code makes, a value the design leaves open.
pub(crate) fn left_open(term: TermRef<'_>) -> bool {
    matches!(
        peel_narrow_coerce(term).form(),
        Form::Undecided(Undecided::Hole { .. } | Undecided::Among { .. })
    )
}
