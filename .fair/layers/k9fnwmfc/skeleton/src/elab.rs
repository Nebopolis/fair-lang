//! Elaboration: the one pass that reads the syntax of an expression. It
//! takes an expression and the type asked of it, and gives a core term in
//! [`fair_terms::Build`]. Building the term is the type check: a name that
//! names nothing, a value of another type than the one asked and an operator
//! with no rule for its operands are each a term that is an error, with the
//! one diagnostic of the fault.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use fair_base::{Name, Parts};
use fair_lang_base::{ErrorCode, FileId, Id, MapAll as _, MapParts, Reported, error_code};
use fair_names::codes::NamesCode;
use fair_names::declare::{AttrAt, Unelaborated};
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::scope::{Named, ScopeId};
use fair_names::symbols::declared::DeclAt;
use fair_names::symbols::{
    AliasId, AnswerId, Callable, ComponentId, ConstId, Declares, EachId, EffectId, EnumId, FieldId,
    FieldOwner, FnId, Group as _, InterfaceId, MachineId, MethodId, OpId, ParamId, ProvisionId,
    RecordId, Routine, RuleId, SectionId, SubsetId, Sym, UnitId, ValueId, VarId, VariantId,
    VariantOwner,
};
use fair_names::with_kinds;
use fair_sema::elaborated::{
    DesignElaborated, DesignLayer, ElabVocab, Elaborating, StdElaborated, StdLayer,
};
use fair_sema::form::{AttrSite, CondParts, FnParts, ValueParts, Valued};
use fair_syntax::{
    AliasDecl, AnswerDecl, AnswerFrame, Attr, Case, ComponentDecl, ConstDecl, ConstHead, DefFold,
    EffectDecl, EffectHead, EnumDecl, Expr, ExtremeBy, FieldDecl, FnDecl, InStore, InterfaceDecl,
    MachineDecl, Member, MethodDecl, Node, NodeId, NodeRef, OpDecl, OpHead, ProvidesDecl,
    ReadLines, RecordDecl, RuleDecl, RuleHead, SectionDecl, Slot, Stored, SubsetDecl, Transition,
    TransitionHead, UnitDecl, ValueDecl, ValueExpr, ValueHead, ValueHole, VarDecl, VariantDecl,
};
use fair_terms::{
    Arose, AskHow, Build, Building, Built, BuiltLocal, BuiltPat, Callee, Fact, Form as TermForm,
    Kept, LocalBinding, Roots, Terms,
};
use fair_types::asks::RefineId;
use fair_types::kind::{Base, Infer, OpenTy, TyId, Types};
use fair_types::read::LocalKind;
use fair_types::signs::Signs;
use fair_types::{SigFacts, SignedFiles, SignedWhole, Trial, Unifier};

use crate::stood::Events;
use crate::{decl, expr};

struct Driver<'e, K> {
    sink: Elaborating<K>,
    vocab: ElabVocab,
    files: &'e Files,
    open: Types<Infer>,
    defaults: &'e BTreeSet<FieldId>,
    doers: &'e decl::Doers,
}

macro_rules! run_body {
    (
        $self:expr,
        $job:expr,
        |$elab:ident| $build:expr,
        |$s:ident, $t:ident, $p:ident, $sc:ident, $g:ident| $store:expr $(,)?
    ) => {{
        let draft = DraftBody::of($job, $self.sink.signed().names());
        let scope = draft.scope;
        let ($t, $p, failed_pats, $g) = {
            let mut reader = $self.sink.reader($self.files);
            let read = finish_body(
                reader.unifier(&mut $self.open),
                draft,
                &$self.vocab,
                $self.files,
                $self.defaults,
                $self.doers,
                |$elab| $build,
            );
            for (node, is) in read.settled {
                reader.settle_name(node.file, node.slot, is);
            }
            (read.terms, read.parts, read.failed_pats, read.gives)
        };
        $self.sink.note_failed_pats(failed_pats);
        let $s = &mut $self.sink;
        let $sc = scope;
        $store
    }};
}

impl<'a, K> Driver<'a, K> {
    fn lines(&mut self, lines: Vec<Job<ValueLine<'a>>>) {
        todo!()
    }

    fn rest(&mut self, jobs: &[Job<Defined<'a>>]) {
        todo!()
    }

    fn defined(&mut self, job: &Job<Defined<'a>>) {
        todo!()
    }
}

struct Driven<K> {
    sink: Elaborating<K>,
    within: BTreeMap<NodeRef, NodeRef>,
    unread: Vec<(NodeRef, Reported)>,
}

fn drive<'p, K>(files: &'p Files, mut sink: Elaborating<K>, left: Unelaborated<'p>) -> Driven<K> {
    todo!()
}

pub(crate) fn run_std<'p, R: fair_names::marks::Role>(
    files: &'p Files,
    sink: Elaborating<StdLayer<R>>,
    left: Unelaborated<'p>,
) -> StdElaborated<R> {
    todo!()
}

pub(crate) fn run_design<'p>(
    files: &'p Files,
    sink: Elaborating<DesignLayer>,
    left: Unelaborated<'p>,
) -> DesignElaborated {
    todo!()
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Defined<'p> {
    Function(FnId, Node<'p, FnDecl>),
    Method(MethodId, Node<'p, MethodDecl>),
    MethodFrame(MethodId, InStore<'p, AnswerFrame>),
    Definition(AnswerId, Node<'p, AnswerDecl>),
    Frame(AnswerId, InStore<'p, AnswerFrame>),
    Value(ConstId, InStore<'p, ConstHead>),
    Rule(RuleId, InStore<'p, RuleHead>),
    Effect(EffectId, InStore<'p, EffectHead>),
    Transition(MachineId, Node<'p, Transition>, InStore<'p, TransitionHead>),
    Attribute(AttrSite, InStore<'p, Attr>),
    Default(FieldId, InStore<'p, ValueExpr>),
    Refine {
        id: RefineId,
        pred: Node<'p, Expr>,
        of: TyId,
    },
}

#[derive(Clone, Copy, Debug)]
struct ValueLine<'p> {
    value: ValueId,
    head: InStore<'p, ValueHead>,
}

#[derive(Clone, Debug)]
pub(crate) struct Job<D> {
    pub(crate) owner: Sym,
    pub(crate) at: NodeRef,
    scope: Option<ScopeId>,
    is: D,
}

struct Definer<'x, 'e, 'a> {
    elab: &'x mut Elab<'e, 'a>,
    at: NodeRef,
    taken: &'x [BuiltLocal],
    want: Option<OpenTy>,
}

impl Definer<'_, '_, '_> {
    fn standing(&mut self, root: Built) -> Built {
        todo!()
    }

    fn unfit(&mut self) -> Built {
        todo!()
    }
}

impl<'p> DefFold<'p> for Definer<'_, '_, 'p> {
    type Out = Built;

    fn value(&mut self, value: Node<'p, Expr>) -> Built {
        todo!()
    }
    fn hole(&mut self, hole: InStore<'p, ValueHole>) -> Built {
        todo!()
    }
    fn free_among(&mut self, set: Node<'p, Expr>, refine: Option<Node<'p, Expr>>) -> Built {
        todo!()
    }
    fn free_extreme(&mut self, keyed: InStore<'p, ExtremeBy>) -> Built {
        todo!()
    }
    fn cases(&mut self, cases: ReadLines<'p, Case>) -> Built {
        todo!()
    }
    fn unbound(&mut self) -> Built {
        todo!()
    }
    fn frame(&mut self, _: InStore<'p, AnswerFrame>) -> Built {
        todo!()
    }
}

fn refinements<'p>(signed: &SignedFiles, files: &'p Files, jobs: &mut Vec<Job<Defined<'p>>>) {
    todo!()
}

fn jobs<'p>(
    signed: &SignedFiles,
    files: &'p Files,
    attrs: &[AttrAt<'p>],
) -> (Vec<Job<ValueLine<'p>>>, Vec<Job<Defined<'p>>>) {
    todo!()
}

pub(crate) struct ElabJobs<'s, 'p> {
    signed: &'s SignedFiles,
    files: &'p Files,
    lines: Vec<Job<ValueLine<'p>>>,
    jobs: Vec<Job<Defined<'p>>>,
}

impl<'p> ElabJobs<'_, 'p> {
    fn node<D: Stored>(&self, at: NodeId<Id<D>>) -> Option<Node<'p, D>> {
        todo!()
    }

    fn job<V: Declares>(&mut self, of: V, at: NodeId<Id<V::Decl>>, is: Defined<'p>) {
        todo!()
    }

    fn defaults(
        &mut self,
        owners: impl IntoIterator<Item = FieldOwner>,
        fields: impl Iterator<Item = InStore<'p, FieldDecl>>,
    ) {
        todo!()
    }
}

macro_rules! list_declared {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        impl ElabJobs<'_, '_> {
            fn declared(&mut self, decl: DeclAt) {
                match decl {
                    $($(
                        DeclAt::$kind(id, at) => <$decl as DeclJobs<$view>>::list(self, id, at),
                    )?)*
                }
            }
        }
    };
}

with_kinds!(list_declared);

pub(crate) trait DeclJobs<V>: Stored {
    fn list(listing: &mut ElabJobs<'_, '_>, of: V, at: NodeId<Id<Self>>);
}

impl DeclJobs<FnId> for FnDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: FnId, at: NodeId<Id<FnDecl>>) {
        todo!()
    }
}

impl DeclJobs<MethodId> for MethodDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: MethodId, at: NodeId<Id<MethodDecl>>) {
        todo!()
    }
}

impl DeclJobs<AnswerId> for AnswerDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: AnswerId, at: NodeId<Id<AnswerDecl>>) {
        todo!()
    }
}

impl DeclJobs<ConstId> for ConstDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: ConstId, at: NodeId<Id<ConstDecl>>) {
        todo!()
    }
}

impl DeclJobs<RecordId> for RecordDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: RecordId, at: NodeId<Id<RecordDecl>>) {
        todo!()
    }
}

impl DeclJobs<EnumId> for EnumDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: EnumId, at: NodeId<Id<EnumDecl>>) {
        todo!()
    }
}

impl DeclJobs<OpId> for OpDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: OpId, at: NodeId<Id<OpDecl>>) {
        todo!()
    }
}

impl DeclJobs<RuleId> for RuleDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: RuleId, at: NodeId<Id<RuleDecl>>) {
        todo!()
    }
}

impl DeclJobs<EffectId> for EffectDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: EffectId, at: NodeId<Id<EffectDecl>>) {
        todo!()
    }
}

impl DeclJobs<MachineId> for MachineDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: MachineId, at: NodeId<Id<MachineDecl>>) {
        todo!()
    }
}

impl DeclJobs<ValueId> for ValueDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: ValueId, at: NodeId<Id<ValueDecl>>) {
        todo!()
    }
}

macro_rules! unelaborated {
    ($( $decl:ident: $id:ident, )*) => {$(
        impl DeclJobs<$id> for $decl {
            fn list(_: &mut ElabJobs<'_, '_>, _: $id, _: NodeId<Id<$decl>>) {}
        }
    )*};
}

unelaborated! {
    SectionDecl: SectionId,
    SubsetDecl: SubsetId,
    AliasDecl: AliasId,
    UnitDecl: UnitId,
    VarDecl: VarId,
    InterfaceDecl: InterfaceId,
    ComponentDecl: ComponentId,
    ProvidesDecl: ProvisionId,
}

pub(crate) type InferFact = Fact<Building>;

fn finish_body<'e, 'a, P, Q>(
    mut types: Unifier<'e, 'a>,
    mut draft: DraftBody,
    vocab: &'e ElabVocab,
    files: &'e Files,
    defaults: &'e BTreeSet<FieldId>,
    doers: &'e decl::Doers,
    make: impl FnOnce(&mut Elab<'_, 'a>) -> (P, Option<Reported>),
) -> BodyRead<Q>
where
    P: Parts<Built>
        + Parts<BuiltLocal>
        + Parts<BuiltPat>
        + for<'x, 'y, 'z> MapParts<Kept, Roots<'x, 'y, 'z>, Infallible, Out = Q>,
{
    todo!()
}

/// Elaborator state for one body around its [`Build`].
#[derive(Debug)]
pub(crate) struct DraftBody {
    pub(crate) file: FileId,
    pub(crate) scope: ScopeId,
    pub(crate) owner: Sym,
    pub(crate) build: Build,
    pub(crate) params: Vec<(ParamId, BuiltLocal)>,
    pub(crate) env: Vec<(Name, BuiltLocal)>,
    pub(crate) pending: Vec<(Name, BuiltLocal)>,
    pub(crate) facts: Vec<InferFact>,
    pub(crate) itself: Option<BuiltLocal>,
    pub(crate) writes_this: bool,
    /// Each local binding already declared at a node for a name, so repeated
    /// passes over the same node reuse the same symbol without colliding across
    /// distinct form locals (such as `instance` and `answer`) at one rule node.
    bound_at: BTreeMap<(NodeRef, Name), LocalBinding>,
    pub(crate) instance: Option<Built>,
    pub(crate) each: BTreeMap<EachId, BuiltLocal>,
    pub(crate) events: Events,
    pub(crate) arose: Arose,
    pub(crate) gives: Option<OpenTy>,
    pub(crate) value: Option<decl::BuiltValue>,
    pub(crate) calls: Vec<expr::OpenCall>,
    pub(crate) members: Vec<(FieldId, Sym)>,
    pub(crate) type_terms: BTreeMap<Built, OpenTy>,
    pub(crate) name_terms: BTreeMap<Built, Sym>,
}

/// The elaborator of one body.
pub(crate) struct Elab<'e, 'a> {
    pub(crate) types: Unifier<'e, 'a>,
    pub(crate) vocab: &'e ElabVocab,
    pub(crate) files: &'e Files,
    pub(crate) defaults: &'e BTreeSet<FieldId>,
    pub(crate) doers: &'e decl::Doers,
    pub(crate) draft: &'e mut DraftBody,
}

impl DraftBody {
    fn of<D>(job: &Job<D>, names: &DeclaredFiles) -> DraftBody {
        todo!()
    }
}

impl<'a> Elab<'_, 'a> {
    fn function_parts(
        &mut self,
        at: NodeRef,
        of: FnId,
        decl: Node<'a, FnDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        todo!()
    }

    fn method_parts(
        &mut self,
        at: NodeRef,
        of: MethodId,
        decl: Node<'a, MethodDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        todo!()
    }

    fn definition_parts(
        &mut self,
        at: NodeRef,
        of: AnswerId,
        decl: Node<'a, AnswerDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        todo!()
    }

    fn defined_value<V>(
        &mut self,
        at: NodeRef,
        owner: V,
        arose: Arose,
        define: impl FnOnce(&mut Definer<'_, '_, 'a>) -> Built,
    ) -> Built
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        todo!()
    }

    pub(crate) fn signed<V>(&mut self, owner: V) -> (Vec<BuiltLocal>, Option<OpenTy>)
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        todo!()
    }
}

impl<'a> Elab<'_, 'a> {
    pub(crate) fn local(
        &mut self,
        name: &Name,
        ty: TyId<Infer>,
        binds: LocalKind,
        at: NodeRef,
    ) -> (BuiltLocal, Named) {
        todo!()
    }

    pub(crate) fn asked_by<T>(&mut self, arose: Arose, with: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    pub(crate) fn owes(&mut self, value: Built, want: TyId<Infer>, owed: AskHow) {
        todo!()
    }

    pub(crate) fn scoped<T>(
        &mut self,
        names: Vec<(Name, BuiltLocal)>,
        facts: Vec<InferFact>,
        with: impl FnOnce(&mut Self) -> T,
    ) -> T {
        todo!()
    }

    pub(crate) fn tested(
        &mut self,
        with: impl FnOnce(&mut Self) -> Built,
    ) -> (Built, Vec<(Name, BuiltLocal)>) {
        todo!()
    }

    pub(crate) fn param(&mut self, param: ParamId) -> (BuiltLocal, Option<Reported>) {
        todo!()
    }

    pub(crate) fn at(&self, slot: impl Into<Slot>) -> NodeRef {
        todo!()
    }

    pub(crate) fn ty_of(&mut self, term: Built) -> TyId<Infer> {
        todo!()
    }

    pub(crate) fn node_of(&self, term: Built) -> NodeRef {
        todo!()
    }

    pub(crate) fn trial<T>(&mut self, with: impl FnOnce(&mut Elab<'_, 'a>) -> (T, Trial)) -> T {
        todo!()
    }

    pub(crate) fn term(&mut self, kind: TermForm<Building>, ty: TyId<Infer>, at: NodeRef) -> Built {
        todo!()
    }

    pub(crate) fn named(&mut self, term: Built, names: Vec<(NodeRef, Named)>) {
        todo!()
    }

    pub(crate) fn broken(&mut self, why: Reported, at: NodeRef, parts: Vec<Built>) -> Built {
        todo!()
    }

    pub(crate) fn failed_at(&mut self, term: Built, at: NodeRef) -> Built {
        todo!()
    }

    pub(crate) fn fail(
        &mut self,
        code: ErrorCode,
        at: NodeRef,
        what: impl Into<fair_lang_base::Message>,
        parts: Vec<Built>,
    ) -> Built {
        todo!()
    }

    pub(crate) fn fail_in_place(
        &mut self,
        term: Built,
        code: ErrorCode,
        what: impl Into<fair_lang_base::Message>,
    ) {
        todo!()
    }

    pub(crate) fn fail_with(&mut self, term: Built, why: Reported) {
        todo!()
    }

    pub(crate) fn cause(&mut self, terms: &[Built]) -> Option<Reported> {
        todo!()
    }

    pub(crate) fn built(
        &mut self,
        parts: &[Built],
        at: NodeRef,
        kind: TermForm<Building>,
        ty: TyId<Infer>,
    ) -> Built {
        todo!()
    }
}

struct BodyRead<P> {
    terms: Terms,
    parts: P,
    settled: Vec<(NodeRef, Named)>,
    failed_pats: Vec<(NodeRef, Reported)>,
    gives: Option<TyId>,
}
