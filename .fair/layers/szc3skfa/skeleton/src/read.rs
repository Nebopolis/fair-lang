//! Reading a type where one is written. A type is an expression, and one
//! function reads an expression as a type: it gives the type's id, takes
//! a head the declaring stage resolved as that stage left it, and gives
//! each name that stage left for this one its answer, through the one
//! resolver, in the scope the name was left with. Each declaration's own
//! types are read once here and stored by its symbol.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use fair_base::{Cited, CitedText, Decimal, Name};
use fair_lang_base::{
    Diagnosed, ErrorCode, FileId, Id, Message, Rational, Reported, Span, error_code,
};
use fair_syntax::{
    AliasDecl, AnswerDecl, ComponentDecl, ConstDecl, ConstHead, Each, EffectDecl, EnumDecl, Expr,
    FnDecl, InStore, InlineParts, InterfaceDecl, MachineDecl, MethodDecl, Node, NodeId, NodeRef,
    OpDecl, OpHead, Path, ProvidesDecl, ProvidesHead, RecordDecl, RuleDecl, SectionDecl, Slot,
    Stored, SubsetDecl, TypeFold, TypedName, UnitDecl, ValueDecl, VarDecl,
};

use crate::codes::TypesCode;
use fair_names::codes::NamesCode;
use fair_names::cycle::{Cycles, Graph, said};
use fair_names::declare::{PathLookup, ReachedScopes, ToSign};
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::layout::Unlaid;
use fair_names::marks::NameRole;
use fair_names::path_at::PathAt;
use fair_names::scope::{
    AnyPlace, Asker, Instance, InstanceLink, Link, Named, Resolution, ScopeId, Wants,
};
use fair_names::symbols::declared::DeclAt;
use fair_names::symbols::forms::{FormLocal, TypeForm};
use fair_names::symbols::{
    AliasId, AnswerId, BindId, ComponentId, ConstId, EffectId, EnumId, FieldId, FieldOwner, FnId,
    FormNameId, Generic, Group, InterfaceId, MachineId, MethodId, OpId, OwnedSym, ParamId,
    Provider, ProvisionId, RangedId, RecordId, Routine, RuleId, SectionId, SubsetId, Sym,
    TypeParamId, TypedAt, UnitId, ValueId, VarId, VariantId, VariantOwner,
};
use fair_names::with_kinds;

use crate::asks::{Refine, Scaled};
use crate::fit::Relation;
use crate::kind::{
    Base, Chars, Holes, Infer, NameTarget, OpenTypes, RefTy, TyForm, TyId, TypeOf, Types, kinds,
};
use crate::num::NumBase;
use crate::provide::heads::ProviderHead;
use crate::role::{CoreTypeRole, TypeRole};
use crate::taken::Substitutes as _;
use crate::{
    AnswerSig, Flow, FnSig, MethodSig, OpParam, OpPlace, OpSig, OpValue, ProvisionSig, SignTable,
    Signatures, SignedFiles, Unifier, ValueSig,
};

pub(crate) const OPEN_ROUNDS: usize = 64;

/// What kind of local a node binds.
#[derive(Clone, Copy, Debug)]
pub enum LocalKind {
    /// A binder's name before `∈`.
    Binder,
    /// A pattern's `@x`.
    Pattern,
    /// A local of the form the body stands in.
    Form(FormLocal),
}

/// What declaring a local made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Declared {
    /// A binder's name.
    Binder(RangedId),
    /// A pattern's name.
    Pattern(BindId),
    /// A form's local and its name.
    Form(FormLocal, FormNameId),
}

impl Declared {
    /// The local's symbol, which every use of its name names.
    #[must_use]
    pub fn symbol(self) -> Sym {
        todo!()
    }

    /// The local of the form it is, where it is one.
    #[must_use]
    pub const fn form(self) -> Option<FormLocal> {
        todo!()
    }
}

/// What an expression looks like before its names are stored.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Looks {
    Type,
    /// `none`, which is a type beside a type and a value otherwise.
    Either,
    Value,
}

/// Where a type is written.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    /// The file it is written in.
    pub file: FileId,
    /// The scope its names read in.
    pub scope: ScopeId,
    /// The declaration whose line writes it.
    pub owner: Sym,
}

/// The stage that reads each declaration's own types. Only it reads a
/// signature that may not be stated yet.
pub(crate) enum Signing {}

/// The stage that types expressions, once signing has read every line.
/// It reads each signature signing settles, and solves the declared
/// values signing left.
pub enum Solving {}

/// The one reader of types, in the stage `S`. It reads every layer of
/// the names and types of the stages before its own, and writes only
/// into its own stage's layers: the answers to the names declaring left,
/// the types it reads, and the symbol of each local a body binds.
pub struct Reader<'a, S = Solving> {
    pub(super) signed: &'a mut SignedFiles,
    /// The files, as a copy the handles read while the names are written.
    pub(super) files: &'a Files,
    pub(super) stage: PhantomData<S>,
}

/// The units of one layer's own files, by the unit each counts in.
struct Counted<'a> {
    names: &'a DeclaredFiles,
    files: &'a Files,
}

impl Graph for Counted<'_> {
    type Node = UnitId;

    fn next(&self, node: UnitId) -> impl Iterator<Item = (UnitId, Span)> {
        todo!()
    }
}

impl Cycles for Counted<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[UnitId]) -> CitedText<Cited> {
        todo!()
    }
}

/// The reading of the type at `node` by the form it is written in.
struct AsWritten<'r, 'a, S> {
    reader: &'r mut Reader<'a, S>,
    node: NodeRef,
    ctx: Ctx,
}

impl<'a, S> TypeFold<'a> for AsWritten<'_, 'a, S> {
    type Out = TyId;

    fn type_path(&mut self, whole: Node<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_applied(&mut self, head: Node<'a, Expr>, types: Each<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_none(&mut self) -> TyId {
        todo!()
    }

    fn type_optional(&mut self, of: Node<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_tuple(&mut self, items: Each<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_refined(&mut self, of: Node<'a, Expr>, pred: Node<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_union(&mut self, left: Node<'a, Expr>, right: Node<'a, Expr>) -> TyId {
        todo!()
    }

    fn type_meet(&mut self, left: Node<'a, Expr>, right: Node<'a, Expr>) -> TyId {
        todo!()
    }

    fn untyped(&mut self, whole: Node<'a, Expr>) -> TyId {
        todo!()
    }
}

impl<S> Reader<'_, S> {
    /// Links both scopes a reached routine's names are read in: the
    /// instance's to `instance`, and the component's to `component`, which
    /// stays pending where no one component is.
    pub fn link_reached(
        &mut self,
        scopes: ReachedScopes,
        instance: Instance,
        component: Option<ComponentId>,
    ) {
        todo!()
    }

    /// Settles the path `path` of `file`, left for this stage, as `found` where
    /// the stage found what it names, and otherwise leaves it to names to
    /// resolve it as any place takes it.
    pub fn settle_path(&mut self, file: FileId, path: PathAt, found: Option<Sym>) {
        todo!()
    }

    /// Gives the name at `slot` of `file`, left for this stage, its answer.
    pub fn settle_name(&mut self, file: FileId, slot: Slot, is: Named) {
        todo!()
    }

    /// Gives the name at `node`, left for this stage, the state of one
    /// that was not read: what it stands in is the error `why`, which is
    /// the one shown.
    pub fn rests_on(&mut self, node: NodeRef, why: Reported) {
        todo!()
    }

    /// Makes each name of the layer's own files that no stage resolved a
    /// fault of the checker that names it. The last stage calls it once
    /// every expression is read.
    pub fn fault_left(&mut self) {
        todo!()
    }
}

impl<S> Reader<'_, S> {
    pub(crate) fn fail(&mut self, code: ErrorCode, at: NodeRef, what: impl Into<Message>) -> TyId {
        todo!()
    }

    /// The relation over the open arena `open` and this stage's kept tables.
    #[must_use]
    pub fn relation<'r>(&'r self, open: &'r OpenTypes) -> Relation<'r, Infer> {
        todo!()
    }

    /// The layer the reader reads, which every read of a table goes through.
    #[must_use]
    pub fn layer(&self) -> &SignedFiles {
        todo!()
    }
}

impl<'a> Reader<'a> {
    /// Opens a per-body [`Unifier`] over `open` and this reader.
    pub fn unifier<'u>(&'u mut self, open: &'u mut OpenTypes) -> Unifier<'u, 'a> {
        todo!()
    }
}

impl<'a, S> Reader<'a, S> {
    fn no_unit(&self, symbol: Sym, at: Span) -> Reported {
        todo!()
    }

    /// Where the type written at `ty` of the declaration `owner` is written.
    pub(crate) fn ctx(&self, ty: NodeRef, owner: Sym) -> Ctx {
        todo!()
    }

    /// The type the expression `expr` writes. Each expression is read once.
    pub(crate) fn read(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> TyId {
        todo!()
    }

    /// The type the expression kept at `id` of the file of `ctx` writes.
    pub(crate) fn read_at(&mut self, id: Id<Expr>, ctx: Ctx) -> TyId {
        todo!()
    }

    /// The meet of `arms`, each an interface or a meet of them, less each
    /// interface another arm includes.
    fn met(&mut self, arms: [TyId; 2], node: NodeRef) -> TyId {
        todo!()
    }

    /// The interface of `to` at the arguments the interface `of` includes
    /// it at, through each include on the way: none where `of` does not
    /// include it, or an include on the way is not yet read.
    fn included_at(&mut self, of: TyId, to: InterfaceId) -> Option<TyId> {
        todo!()
    }

    /// What the path names. A path the declaring stage resolved is taken
    /// as stored. One it left for this stage is resolved in the scope it
    /// was left with, and each of its names is given its answer.
    fn named(&mut self, path: &PathAt, ctx: Ctx, wants: Wants) -> Result<Sym, Reported> {
        todo!()
    }

    /// The error of a path written where `wants` says whose names from
    /// some member on are read of a value. Each of those names is that miss.
    pub(crate) fn of_value(&mut self, path: &PathAt, file: FileId, wants: Wants) -> Reported {
        todo!()
    }

    /// The error of a declaration marked `pub` whose own line names
    /// `found`, a type of the design that is not marked `pub`.
    fn public(&self, found: Sym, at: NodeRef, owner: Sym) -> Result<(), Reported> {
        todo!()
    }

    /// A type that is a path, with the type arguments given it.
    fn applied(
        &mut self,
        path: Option<PathAt>,
        args: &[Node<'a, Expr>],
        node: NodeRef,
        ctx: Ctx,
    ) -> TyId {
        todo!()
    }

    /// Reads type arguments nothing asks for, so each name of them has its answer.
    fn unasked(&mut self, args: &[Node<'a, Expr>], ctx: Ctx) {
        todo!()
    }

    /// The error of the type arguments `args` where `symbol` takes
    /// `takes` of them. Arguments nothing asks for are read all the same.
    fn count(
        &mut self,
        symbol: Sym,
        args: &[Node<'a, Expr>],
        takes: &[usize],
        (at, ctx): (NodeRef, Ctx),
    ) -> Option<TyId> {
        todo!()
    }

    /// The types given to `of`, one for each of its type parameters: those
    /// written, then the default of each parameter after them.
    fn args(
        &mut self,
        of: impl Into<Generic>,
        args: &[Node<'a, Expr>],
        at: NodeRef,
        ctx: Ctx,
    ) -> Result<Vec<TyId>, TyId> {
        todo!()
    }

    /// How many type arguments `of` may be written with: each count from
    /// the last parameter with no default to every parameter.
    pub(crate) fn takes(&self, of: impl Into<Generic>) -> Vec<usize> {
        todo!()
    }

    /// `given`, the types of the first type parameters of `of`, with the
    /// default of each parameter after them, which reads those before it.
    /// A parameter with no default left over takes nothing.
    pub(crate) fn defaulted(&mut self, of: impl Into<Generic>, mut given: Vec<TyId>) -> Vec<TyId> {
        todo!()
    }

    /// The type the type parameter `param` stands for where nothing gives
    /// it one, over the parameters before it, where its line writes one.
    pub(crate) fn default_of(&mut self, param: TypeParamId) -> Option<TyId> {
        todo!()
    }

    /// What the line of the type parameter `param` writes for its
    /// default, with where it is read.
    fn default_written(&self, param: TypeParamId) -> Option<(Node<'a, Expr>, Ctx)> {
        todo!()
    }

    fn of_symbol(&mut self, found: Sym, args: &[Node<'a, Expr>], node: NodeRef, ctx: Ctx) -> TyId {
        todo!()
    }

    /// A record as a type: one std's core gives a meaning of its own, or
    /// the record with its type arguments.
    fn record(&mut self, of: RecordId, args: &[Node<'a, Expr>], node: NodeRef, ctx: Ctx) -> TyId {
        todo!()
    }

    /// The records `NAME[…]` names, each a path joined by `∪`.
    fn named_records(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<Vec<RecordId>, TyId> {
        todo!()
    }

    /// The error of an argument at `at` that does not name a member of `of`.
    fn member_by_name(&self, of: Sym, at: NodeRef) -> Reported {
        todo!()
    }

    /// The member `name` written at `arg` of `of`, stored as what the name names.
    fn member_of(&mut self, of: Sym, arg: Node<'a, Expr>, ctx: Ctx) -> Result<Sym, TyId> {
        todo!()
    }

    /// The kinds `KIND[…]` names, each a variant of std's kinds of node.
    fn kinds(
        &mut self,
        arg: Node<'a, Expr>,
        ctx: Ctx,
    ) -> Result<Box<[fair_names::language::NodeKind]>, TyId> {
        todo!()
    }

    /// The field `member[…]` names: one of the record that writes the type.
    fn member(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<FieldId, TyId> {
        todo!()
    }

    /// The type whose fields are the holes of `template[…]`: a record, a
    /// list or a set of one, or a type parameter that stands for one.
    fn holes(&mut self, arg: Node<'a, Expr>, ctx: Ctx) -> Result<TyId, TyId> {
        todo!()
    }

    /// The fault of the declaration `of`, declared at `at`, read before
    /// signing stated it.
    pub(super) fn unsigned(&self, of: Sym, at: NodeRef) -> Reported {
        todo!()
    }

    /// The type the alias `alias` stands for, over its own type
    /// parameters, as signing stated it.
    fn alias(&mut self, alias: AliasId) -> TyId {
        todo!()
    }

    /// States the type each alias of the layer's own files stands for,
    /// each after the aliases its type names. One on a cycle is the
    /// cycle's error, and its type is not read.
    fn sign_aliases(&mut self) {
        todo!()
    }

    /// The unit `unit` by the unit it counts in, as signing stated it.
    fn unit(&self, unit: UnitId) -> Result<Scaled, Reported> {
        todo!()
    }

    /// States each unit of the layer's own files by the unit it counts
    /// in, each after the unit it counts in. One on a cycle is the
    /// cycle's error.
    fn sign_units(&mut self) {
        todo!()
    }

    /// A unit written at `node` as the quantity `of` of another unit,
    /// which the declaring stage looked up among units.
    fn scaled(
        &mut self,
        node: NodeRef,
        (value, base): (Decimal, NodeRef),
    ) -> Result<Scaled, Reported> {
        todo!()
    }

    /// The type of a number of the unit `unit`: a span of time, where
    /// the unit counts in the one a span of time counts in, and else a
    /// quantity of the unit it counts in.
    ///
    /// # Errors
    /// `unit` is defined by itself or by what is none.
    pub(crate) fn measured(&mut self, unit: UnitId) -> Result<TyId, Reported> {
        todo!()
    }

    /// The type that stands at `id`, read in `ctx`, where what stands
    /// there is a type and no value. A name a scope of the expression
    /// binds is the caller's to rule out first.
    pub(crate) fn as_type(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> Option<TyId> {
        todo!()
    }

    /// The record a bare path written as a set of values names, where it
    /// takes type arguments the path does not give, so the set holds its
    /// values of every argument; the path's names are settled as a type's.
    pub(crate) fn bare_generic(&mut self, expr: Node<'a, Expr>, ctx: Ctx) -> Option<RecordId> {
        todo!()
    }

    fn looks_of(&self, expr: Node<'_, Expr>, ctx: Ctx) -> Looks {
        todo!()
    }

    /// What two arms of a type look like together.
    fn looks_both(&self, left: Node<'_, Expr>, right: Node<'_, Expr>, ctx: Ctx) -> Looks {
        todo!()
    }
}

/// What the type `whole` looks like before its names are stored, by the
/// form it is written in.
struct Looking<'r, 'a, S> {
    reader: &'r Reader<'a, S>,
    ctx: Ctx,
}

impl<'p, S> TypeFold<'p> for Looking<'_, '_, S> {
    type Out = Looks;

    fn type_path(&mut self, whole: Node<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_applied(&mut self, head: Node<'p, Expr>, _: Each<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_none(&mut self) -> Looks {
        todo!()
    }

    fn type_optional(&mut self, _: Node<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_tuple(&mut self, items: Each<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_refined(&mut self, of: Node<'p, Expr>, _: Node<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Looks {
        todo!()
    }

    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Looks {
        todo!()
    }

    fn untyped(&mut self, _: Node<'p, Expr>) -> Looks {
        todo!()
    }
}

// Each declaration's own types, read once and stored by its symbol.
impl<'a> Reader<'a, Signing> {
    /// Reads the types of every declaration of the layer's own files,
    /// then resolves the paths and states declaring `left`, and links
    /// each scope it left.
    pub(crate) fn sign_all(&mut self, left: ToSign) {
        todo!()
    }

    /// Reads the type of each field a variant of `own` takes through a
    /// spread, with the type arguments the spreads on the way give.
    fn sign_spread_fields(&mut self, own: &[DeclAt]) {
        todo!()
    }

    /// Gives every op of `own` that writes a variant in place the arm of
    /// the first such variant of its shape, its name and its fields' names
    /// and types: a variant an op's result writes is a type by its shape.
    fn share_arms(&mut self, own: &[DeclAt]) {
        todo!()
    }

    /// Reads the type written for each member of the kind `V` that
    /// declaring put under `owner`, and states it.
    fn members<V, N>(&mut self, owner: V::Owner)
    where
        V: OwnedSym + SignTable<Sig = TyId, At = TypedAt<N>>,
        V::Owner: Into<Sym>,
        N: Stored,
    {
        todo!()
    }

    fn typed<V: SignTable<Sig = TyId>>(&mut self, of: V, ty: Node<'a, Expr>) {
        todo!()
    }
}

/// What a declaration of the kind `V` states of its types, read from the
/// form that declares it and stored by its symbol.
pub(crate) trait DeclSigns<V>: Stored {
    /// Reads the types the declaration `of` at `at` states.
    fn sign(reader: &mut Reader<'_, Signing>, of: V, at: NodeId<Id<Self>>);
}

/// Signs a declaration by its kind, through the form that declares the
/// kind: a kind whose form signs nothing fails to compile.
macro_rules! sign_declared {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        impl Reader<'_, Signing> {
            /// Reads the types the declaration `decl` states, by its kind.
            pub(crate) fn sign_declared(&mut self, decl: DeclAt) {
                match decl {
                    $($(
                        DeclAt::$kind(id, at) => <$decl as DeclSigns<$view>>::sign(self, id, at),
                    )?)*
                }
            }
        }
    };
}

with_kinds!(sign_declared);

impl DeclSigns<RecordId> for RecordDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: RecordId, at: NodeId<Id<RecordDecl>>) {
        todo!()
    }
}

impl DeclSigns<EnumId> for EnumDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: EnumId, at: NodeId<Id<EnumDecl>>) {
        todo!()
    }
}

// Every alias is signed before any other line, after those it names.
impl DeclSigns<AliasId> for AliasDecl {
    fn sign(_: &mut Reader<'_, Signing>, _: AliasId, _: NodeId<Id<AliasDecl>>) {
        todo!()
    }
}

impl DeclSigns<UnitId> for UnitDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: UnitId, _: NodeId<Id<UnitDecl>>) {
        todo!()
    }
}

impl DeclSigns<ConstId> for ConstDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ConstId, at: NodeId<Id<ConstDecl>>) {
        todo!()
    }
}

impl DeclSigns<VarId> for VarDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: VarId, at: NodeId<Id<VarDecl>>) {
        todo!()
    }
}

impl DeclSigns<FnId> for FnDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: FnId, at: NodeId<Id<FnDecl>>) {
        todo!()
    }
}

impl DeclSigns<EffectId> for EffectDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: EffectId, at: NodeId<Id<EffectDecl>>) {
        todo!()
    }
}

impl DeclSigns<OpId> for OpDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: OpId, at: NodeId<Id<OpDecl>>) {
        todo!()
    }
}

impl DeclSigns<MethodId> for MethodDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: MethodId, at: NodeId<Id<MethodDecl>>) {
        todo!()
    }
}

impl DeclSigns<ProvisionId> for ProvidesDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ProvisionId, at: NodeId<Id<ProvidesDecl>>) {
        todo!()
    }
}

// A definition states the op its name names, which its provision's
// interface gives once every provision is signed.
impl DeclSigns<AnswerId> for AnswerDecl {
    fn sign(_: &mut Reader<'_, Signing>, _: AnswerId, _: NodeId<Id<AnswerDecl>>) {
        todo!()
    }
}

impl DeclSigns<ValueId> for ValueDecl {
    fn sign(reader: &mut Reader<'_, Signing>, of: ValueId, at: NodeId<Id<ValueDecl>>) {
        todo!()
    }
}

/// Forms whose declaration states no type of its own. A machine's line is
/// read once every other type is.
macro_rules! unsigned {
    ($( $decl:ident: $id:ident, )*) => {$(
        impl DeclSigns<$id> for $decl {
            fn sign(_: &mut Reader<'_, Signing>, _: $id, _: NodeId<Id<$decl>>) {}
        }
    )*};
}

unsigned! {
    SectionDecl: SectionId,
    SubsetDecl: SubsetId,
    MachineDecl: MachineId,
    RuleDecl: RuleId,
    InterfaceDecl: InterfaceId,
    ComponentDecl: ComponentId,
}

impl<'a> Reader<'a, Signing> {
    /// Reads the type each include of the layer's own interfaces names, at
    /// its arguments, before any type that meets interfaces reads them.
    fn sign_includes(&mut self) {
        todo!()
    }

    fn sign_record(&mut self, of: RecordId, decl: Node<'a, RecordDecl>) {
        todo!()
    }

    /// Reads the type of each field a variant carries.
    fn variant(&mut self, variant: VariantId, spreads: Vec<Node<'a, Expr>>) {
        todo!()
    }

    /// Reads the parameters of a function or an effect, then what it gives.
    fn signature<V>(&mut self, of: V, result: Option<Node<'a, Expr>>)
    where
        V: SignTable<Sig = FnSig> + Into<Routine>,
    {
        todo!()
    }

    /// Reads the parameters and result of an inherent op, validates receiver
    /// semantics and spread-field collisions, and states its [`MethodSig`].
    fn sign_method(
        &mut self,
        of: MethodId,
        decl: Node<'a, MethodDecl>,
        result: Option<Node<'a, Expr>>,
    ) {
        todo!()
    }

    fn sign_op(&mut self, of: OpId, file: FileId, head: InStore<'a, OpHead>) {
        todo!()
    }

    /// Whether `reads PATH` on an op's line names `this`, the value that
    /// answers, which is the one place an op's line reads: its input it
    /// reads always.
    fn op_reads(&mut self, file: FileId, path: &PathAt) -> bool {
        todo!()
    }

    /// Reads the interface a provision names and the type that provides
    /// it, at its own type parameters.
    fn sign_provision(&mut self, of: ProvisionId, ty: Node<'a, Expr>) {
        todo!()
    }

    /// Gives each definition the op its name names among the ops of its
    /// provision's interface, and states it. One it names no op for rests
    /// on why: its provision's interface did not read, or has no such op.
    fn sign_answers(&mut self, answers: &[(AnswerId, NodeId<Id<Name>>)]) {
        todo!()
    }

    /// Puts each provision of `own` in the provision table, but one in a
    /// folder of neither its type nor its interface, one whose interface
    /// has a stream op or a field's name for an op, one whose interface
    /// includes one its type does not provide, and one whose instances
    /// overlap an earlier provision's of the same interface, which it
    /// refuses.
    fn check_provisions(&mut self, own: &[DeclAt]) {
        todo!()
    }

    /// What the provision `provision` of `interface` may not state, where
    /// it states something it may not.
    fn provision_fault(
        &mut self,
        provision: ProvisionId,
        sig: &ProvisionSig,
        interface: InterfaceId,
        at: NodeRef,
    ) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// The first of `spreads`, the interfaces the provided one includes,
    /// that the type does not provide at the type arguments the include
    /// gives it, said as `interface`'s fault.
    fn include_fault(
        &mut self,
        provision: ProvisionId,
        sig: &ProvisionSig,
        interface: InterfaceId,
        spreads: Vec<InterfaceId>,
    ) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// The places an op's line says it changes: `this`, or a path of
    /// fields under one of its inputs, read of that parameter's record.
    fn op_writes(
        &mut self,
        file: FileId,
        inputs: &[OpParam],
        writes: InlineParts<'_, Path>,
    ) -> Box<[OpPlace]> {
        todo!()
    }

    /// A declared value is of its record, where its record takes no type
    /// arguments. One whose record takes some, or whose record does not
    /// resolve, the stage that types expressions solves, with the type its
    /// items give.
    fn sign_value(&mut self, value: ValueId, record: NodeRef) {
        todo!()
    }

    /// The parameters `generic` declares, each as its own type.
    fn own_params(&mut self, generic: impl Into<Generic>) -> Vec<TyId> {
        todo!()
    }
}

/// The type std's record `of` is by its role, given `args` whose count
/// fits it, read at `at`.
struct OfRole<'r, 'a, 'x, S> {
    reader: &'r mut Reader<'a, S>,
    of: RecordId,
    args: &'x [Node<'a, Expr>],
    at: (NodeRef, Ctx),
}

impl<'a, S> OfRole<'_, 'a, '_, S> {
    /// The one argument given, or else its parameter's default, with
    /// where it is read.
    fn arg(&self) -> Option<(Node<'a, Expr>, Ctx)> {
        todo!()
    }

    /// The collection `made` makes of the arguments read as types, each
    /// not written its parameter's default, or the record itself where
    /// they are not the ones `made` takes, unless its key does not tell
    /// values apart.
    fn collection(&mut self, made: impl FnOnce(&mut Types, &[TyId]) -> Option<TyId>) -> TyId {
        todo!()
    }

    /// The reference `made` is, or its error.
    fn refer(&mut self, made: Result<RefTy, TyId>) -> TyId {
        todo!()
    }

    /// The error of a role whose type parameters std states otherwise than
    /// the checker reads them.
    fn unread(&mut self) -> TyId {
        todo!()
    }

    /// The type `role` makes of the arguments.
    fn read(&mut self, role: TypeRole) -> TyId {
        todo!()
    }

    /// The type `role` makes of the arguments, where it names a node, a
    /// kind of node or a member.
    fn read_name(&mut self, role: NameRole) -> TyId {
        todo!()
    }
}

/// The type a name that names `found` is, given `args`, read at `at`.
struct OfSymbol<'r, 'a, 'x, S> {
    reader: &'r mut Reader<'a, S>,
    found: Sym,
    args: &'x [Node<'a, Expr>],
    at: (NodeRef, Ctx),
}

impl<S> OfSymbol<'_, '_, '_, S> {
    /// `made` of the arguments given to `of`, or the error of their count.
    fn given(
        &mut self,
        of: impl Into<Generic>,
        made: impl FnOnce(&mut Types, Vec<TyId>) -> TyId,
    ) -> TyId {
        todo!()
    }

    /// The type `form` makes of the arguments.
    fn read(&mut self, form: TypeForm) -> TyId {
        todo!()
    }
}

/// The type that provides an interface, at its own type parameters.
impl Reader<'_, Signing> {
    fn providing(&mut self, provider: Provider) -> TyId {
        todo!()
    }
}

// What the stage that types expressions reads and states of signatures.
impl Reader<'_, Solving> {
    /// Says the declared value `of`, which signing left, is of the type
    /// `ty` its items solve.
    pub fn solve(&mut self, of: ValueId, ty: TyId) {
        todo!()
    }
}

/// What a set's member or a map's key of the type `said`, which has no
/// equality, is refused with, wherever such a type is made.
pub(crate) fn unequal_key(said: &CitedText<Cited>) -> CitedText<Cited> {
    todo!()
}
