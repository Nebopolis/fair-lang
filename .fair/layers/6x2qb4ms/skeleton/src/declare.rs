//! Declaring: the one walk over a file's lines. It gives each declaration
//! and each member its symbol and each holder its scope, it lists every
//! path a line names, to be resolved once all symbols exist, and it
//! leaves every name of an expression for the stage that types it, with
//! the scope the name reads in. Each form states what it declares in its
//! [`DeclForm`] impl.

use std::collections::BTreeMap;

use crate::codes::NamesCode;
use crate::layer::Files;
use crate::marks::Marks;
use crate::standard::StdModules;
use fair_base::{CitedText, Is, Name, facts};
use fair_core_ids::Settled;
use fair_lang_base::{Diagnosed, ErrorCode, FileId, Id, Reported, Span, error_code};
use fair_syntax::{
    AliasDecl, AliasHead, AliasOf, AnswerDecl, AnswerFrame, Attr, BodyFold, BodyLine, BoundTo,
    Case, ComponentDecl, ComponentFold, ConstDecl, Decl, DeclFold, DefFold, DoCall, Each,
    EffectDecl, EnumChildFold, EnumDecl, EnumHead, Expr, ExprFold, ExtremeBy, FieldDecl,
    FieldPatFold, FieldPats, FlowDecl, FnDecl, Headed, HoleBoundFold, InStore, InfixOp,
    InlineParts, InterfaceDecl, InterfaceFold, InterfaceHead, Invoke, Item, ItemFold, Key,
    MachineDecl, MachineFold, Member, MethodDecl, MethodHead, NamedForm, Node, NodeId, NodeRef,
    OpDecl, Owned, OwnedFold, PartFold, PartLine, Pat, PatFold, Path, ProvidesDecl, ProvidesFold,
    Ranged, ReadLines, RecordDecl, RecordHead, RuleDecl, RuleHead, SectionDecl, Signature,
    SlotFold, Slots, StepFold, Stored, SubsetDecl, Target, TextNode, Top, TopFold, Transition,
    TransitionHead, TypeChild, TypeChildFold, TypeFold, TypeInValue, TypeParamDecl, UnitDecl,
    UseDecl, ValueDecl, ValueExpr, ValueHole, VarDecl, VariantDecl,
};

use crate::path_at::PathAt;
use crate::scope::brought::Import;
use crate::scope::missing::Miss;
use crate::scope::occurs::Occurrence;
use crate::scope::{
    AnyPlace, Awaits, FileImports, InstanceLink, Link, Linkable, Named, Names, Occurrences, Only,
    ScopeId, Scopes, Unlinked, Wants,
};
use crate::symbols::reach::Vis;
use crate::symbols::{
    Above, AliasId, AnswerId, Column, ComponentId, ConstId, DeclOwner, Declares, EachId, EffectId,
    EnumId, FieldId, FieldOwner, FnId, Generic, Group, Holder, InterfaceId, LineAt, MachineId,
    MethodId, ModuleId, OpId, ParamId, Provider, ProvisionId, Realm, RecordId, Routine, RuleId,
    RuleOwner, SectionId, SubsetId, Sym, SymView, SymbolFacts, SymbolKind, Symbols, TypeParamId,
    TypedAt, UnitId, ValueId, VarId, VariantId, VariantOwner,
};

/// How a path is looked up.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Is)]
#[is(facts = HowFacts)]
pub enum PathLookup {
    /// From its scope, seeing what other folders mark `pub`.
    Plain,
    /// From its scope where a scope gives its first name. One no scope
    /// gives is read of what its line asks, which the stage that types
    /// expressions knows: a place an effect writes is of the instance of
    /// the machine that does the effect, and what a flow carries is an
    /// event of the machines of the component it goes to.
    Asked,
}

/// What each way of looking a path up states.
#[facts(of = PathLookup)]
pub trait HowFacts: Is<PathLookup> {
    /// Whether the stage that types expressions reads the path whole.
    const TYPED: bool;
    /// The code a name it names nothing by is shown under, where it is
    /// one of its own and not the miss's.
    const CODE: Option<ErrorCode>;
}

impl HowFacts for path_lookup::Plain {
    const TYPED: bool = false;
    const CODE: Option<ErrorCode> = None;
}

impl HowFacts for path_lookup::Asked {
    const TYPED: bool = true;
    const CODE: Option<ErrorCode> = None;
}

/// One path a line names, with where and how it is looked up, and what
/// the place it stands in takes: plain data a later stage reads and writes.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Refer<T = AnyPlace> {
    /// The file the path is written in.
    pub file: FileId,
    /// The path.
    pub path: PathAt,
    /// The scope it reads in.
    pub scope: ScopeId,
    /// What the place it stands in takes.
    pub wants: T,
    /// How it is looked up.
    pub how: PathLookup,
}

/// A scope linked to the `G` a path names, and the path, read from the
/// scope around the one it links.
#[derive(Debug, Diagnosed)]
pub struct Linking<G> {
    /// The path, read in the scope around the one it links.
    pub refer: Refer<Only<G>>,
    /// The scope to link to what the path names.
    pub scope: Unlinked<Link<G>>,
}

impl<G: SymView> Linking<G>
where
    Link<G>: Linkable,
{
    /// A scope inside `around`, to be linked to what the plain path
    /// `path`, read in `around`, names.
    fn new(scopes: &mut Scopes, file: FileId, path: PathAt, around: ScopeId) -> Linking<G> {
        todo!()
    }
}

pub(crate) mod item_read;
pub(crate) mod written;
use item_read::Slotted;
use written::TypePaths;

/// A holder as the walk found it: its items and whether it ends in
/// `etc`, or the error of its own line.
pub(crate) type WalkFound<M> = Result<(Vec<Slotted<M>>, bool), Reported>;

/// A machine's own line: the paths that say what it runs over.
#[derive(Debug)]
pub(crate) struct MachineWork {
    pub(crate) file: FileId,
    /// The scope its own line reads in.
    pub(crate) outer: ScopeId,
    /// The scope that gives the nodes of the component it is `of`, once
    /// that is resolved.
    pub(crate) link: Option<Linking<ComponentId>>,
    pub(crate) refines: Option<PathAt>,
    /// The state, and the scope it reads in: the machine's own nodes
    /// without its instance where it runs an instance for each member,
    /// which the state is read of.
    pub(crate) over: (PathAt, ScopeId),
    pub(crate) each: Option<PathAt>,
}

/// What the walk leaves to be resolved once every symbol is declared.
#[derive(Debug)]
pub(crate) struct Work<'p> {
    pub(crate) uses: Vec<Node<'p, UseDecl>>,
    /// The scope the path of a `use` reads in, for each file of an imported project.
    pub(crate) uses_in: BTreeMap<FileId, ScopeId>,
    /// The scope of each file's imports, which its `use` lines bind.
    pub(crate) imports: BTreeMap<FileId, Unlinked<FileImports>>,
    /// The paths of each type no holder takes.
    pub(crate) types: Vec<TypePaths>,
    /// Each alias, with the paths of its type.
    pub(crate) aliases: Vec<AliasWork>,
    pub(crate) records: BTreeMap<RecordId, WalkFound<FieldId>>,
    pub(crate) variants: BTreeMap<VariantId, WalkFound<FieldId>>,
    pub(crate) interfaces: BTreeMap<InterfaceId, WalkFound<OpId>>,
    /// Each subset with its enum, the names it is written with and where
    /// they begin.
    pub(crate) subsets: Vec<(SubsetId, EnumId, Vec<Node<'p, Name>>, Span)>,
    /// Each enum, with the error of its own line where it did not read.
    pub(crate) enums: Vec<(EnumId, Result<(), Reported>)>,
    pub(crate) machines: Vec<MachineWork>,
    /// The machine each rule written `for` one names, and the scope
    /// that gives the machine's names once it is resolved.
    pub(crate) rules: Vec<Linking<MachineId>>,
    pub(crate) paths: Vec<Refer>,
    /// The name after a rule's `by`.
    pub(crate) bys: Vec<Node<'p, Name>>,
    /// The unit written against each number, and the scope it reads in.
    pub(crate) units: Vec<(Node<'p, Name>, ScopeId)>,
    /// The `given <word>` each declaration carries.
    pub(crate) marks: Marks,
    /// What the stage that reads types takes.
    pub(crate) sign: ToSign,
    /// What the stage that types expressions takes.
    pub(crate) unelaborated: Unelaborated<'p>,
}

impl Work<'_> {
    /// Nothing left to resolve yet.
    pub(crate) fn new() -> Self {
        todo!()
    }
}

/// A path of a type, with the paths each type argument given it is
/// written with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct TypePath {
    pub(crate) refer: Refer,
    pub(crate) args: Vec<Vec<TypePath>>,
}

/// An alias, the paths of its type, and where the alias is declared.
#[derive(Debug)]
pub(crate) struct AliasWork {
    pub(crate) alias: AliasId,
    pub(crate) paths: TypePaths,
    pub(crate) at: Span,
}

/// What declaring leaves for the stages after it: what the stage that
/// reads types takes (owned), and what the stage that types expressions takes
/// (which borrows the files).
#[derive(Debug)]
pub struct Left<'p> {
    /// What the stage that reads types takes.
    pub sign: ToSign,
    /// What the stage that types expressions takes.
    pub unelaborated: Unelaborated<'p>,
}

impl ToSign {
    /// Nothing left to sign yet.
    pub(crate) const fn empty() -> ToSign {
        todo!()
    }
}

/// What the stage that reads types takes of what declaring left: the paths
/// and states of declarations' own lines that rest on a type, the scopes
/// to link, and each provider's definition by the node of the op's name it
/// writes, owned.
#[derive(Debug)]
pub struct ToSign {
    /// Each path, to be resolved as far as declared types say.
    pub paths: Vec<Refer>,
    /// Each state a machine's lines name.
    pub states: Vec<StateAt>,
    /// The scope of the instance each machine runs over, which the stage
    /// that reads the machine's line links.
    pub machines: BTreeMap<MachineId, Unlinked<InstanceLink>>,
    /// The link of each machine to its component whose path rests on a
    /// type, which the same stage links.
    pub components: Vec<Linking<ComponentId>>,
    /// The link of each rule to its machine whose path rests on a type.
    pub rules: Vec<Linking<MachineId>>,
    /// Each provider's definition, with the name it writes, which names
    /// an op of its provision's interface.
    pub answers: Vec<(AnswerId, NodeId<Id<Name>>)>,
}

/// The scopes of an effect or a function that what reaches it gives: the
/// instance of the machines that reach it, and around that the component
/// they are of.
#[derive(Debug, Diagnosed)]
pub struct ReachedScopes {
    /// The scope of the instance, to link.
    pub instance: Unlinked<InstanceLink>,
    /// The scope of the component around it, to link.
    pub component: Unlinked<Link<ComponentId>>,
}

/// What declaring leaves for the stage that types expressions.
#[derive(Debug)]
pub struct Unelaborated<'p> {
    /// The scopes of each effect and function that the stage that knows
    /// what reaches it links.
    pub routines: BTreeMap<Routine, ReachedScopes>,
    /// Each attribute, which the stage that types expressions reads as
    /// a value of its record.
    pub attrs: Vec<AttrAt<'p>>,
    /// The expression, pattern or declaration each name left, each
    /// expression and each pattern stands directly in. A declaration
    /// stands in none.
    pub within: BTreeMap<NodeRef, NodeRef>,
    /// The path each call names what it calls by, with the scope it is
    /// read in.
    pub calls: Vec<CallHead>,
    /// Each argument of a hold's or an accept's selector in no form a
    /// selector has, with that error, which the names within it rest on.
    pub unread: Vec<(NodeRef, Reported)>,
}

impl<'p> Unelaborated<'p> {
    /// Nothing left yet.
    pub(crate) const fn empty() -> Unelaborated<'p> {
        todo!()
    }
}

/// What a call or bare expression name may call, where it is written.
#[derive(Clone, Debug, Diagnosed)]
pub struct CallHead {
    /// The path (or bare name).
    pub path: PathAt,
    /// The scope it reads in.
    pub scope: ScopeId,
    /// Whether written as a bare expression name rather than a call or `do` entry;
    /// a bare name calls only a zero-parameter function.
    pub bare: bool,
}

/// An attribute where it is written, by the handle the walk held.
#[derive(Clone, Copy, Debug)]
pub struct AttrAt<'p> {
    /// The attribute; the last name of its record's path is where it is.
    pub attr: InStore<'p, Attr>,
    /// The node that carries it.
    pub holder: Holder,
    /// The scope its items read in.
    pub scope: ScopeId,
    /// The declaration whose job it is: its holder where that is one, else
    /// the module of the folder it is written in.
    pub owner: Option<Sym>,
}

/// A state the lines of a machine name.
#[derive(Clone, Debug, Diagnosed)]
pub struct StateAt {
    /// The machine whose lines name it.
    pub machine: MachineId,
    /// The file it is written in.
    pub file: FileId,
    /// The path that names it.
    pub path: PathAt,
}

/// Where a line stands: the symbol it is declared under, and the scope
/// its names are read in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineEnv<O = DeclOwner> {
    pub(crate) owner: O,
    pub(crate) scope: ScopeId,
}

/// The walk over one file, whose handles live as long as `'p`.
pub(crate) struct FileWalk<'a, 'p> {
    pub(crate) files: &'a Files,
    pub(crate) file: FileId,
    pub(crate) realm: Realm,
    /// Whether another folder may name what the line being walked
    /// declares: its `pub` mark, which its members share.
    pub(crate) vis: Vis,
    /// `std.core` and `std.language`, whose names no design declares again.
    pub(crate) modules: Option<StdModules>,
    pub(crate) symbols: &'a mut Symbols,
    pub(crate) scopes: &'a mut Scopes,
    pub(crate) occurrences: &'a mut Occurrences,
    /// The scope each type the lines write reads in, settled once.
    pub(crate) type_scopes: &'a mut Settled<crate::scope::TypeScope>,
    pub(crate) work: &'a mut Work<'p>,
    pub(crate) section: Option<SectionId>,
    /// The node what is being walked stands directly in.
    pub(crate) within: Option<NodeRef>,
}

/// A form that declares a name: its kind, and what its own line and the
/// lines under it declare and name.
pub(crate) trait DeclForm: NamedForm + Stored + Sized {
    /// The kind of the symbol it declares, which is declared at its node.
    type Is: Declares<Decl = Self> + Column + SymbolFacts<At = NodeId<Id<Self>>>;

    /// Declares what stands in and under the form, whose symbol is `symbol`.
    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        symbol: Self::Is,
        env: LineEnv<OwnerOf<Self>>,
    );
}

/// What the symbol a form declares is declared under.
type OwnerOf<D> = <<D as DeclForm>::Is as Column>::Owner;

/// The walk declaring a node of any form a file, a section or a component
/// holds, in `env`.
struct Declaring<'w, 'a, 'p> {
    walk: &'w mut FileWalk<'a, 'p>,
    env: LineEnv<DeclOwner>,
}

impl<'p> Declaring<'_, '_, 'p> {
    /// Declares a rule, which a folder or a component holds as a rule owner.
    fn go_rule(&mut self, node: Node<'p, RuleDecl>) {
        todo!()
    }
}

impl<'p> DeclFold<'p> for Declaring<'_, '_, 'p> {
    type Out = ();

    fn section(&mut self, decl: Node<'p, SectionDecl>) {
        todo!()
    }

    fn record(&mut self, decl: Node<'p, RecordDecl>) {
        todo!()
    }

    fn enum_(&mut self, decl: Node<'p, EnumDecl>) {
        todo!()
    }

    fn alias(&mut self, decl: Node<'p, AliasDecl>) {
        todo!()
    }

    fn unit(&mut self, decl: Node<'p, UnitDecl>) {
        todo!()
    }

    fn const_(&mut self, decl: Node<'p, ConstDecl>) {
        todo!()
    }

    fn var(&mut self, decl: Node<'p, VarDecl>) {
        todo!()
    }

    fn fn_(&mut self, decl: Node<'p, FnDecl>) {
        todo!()
    }

    fn effect(&mut self, decl: Node<'p, EffectDecl>) {
        todo!()
    }

    fn machine(&mut self, decl: Node<'p, MachineDecl>) {
        todo!()
    }

    fn rule(&mut self, decl: Node<'p, RuleDecl>) {
        todo!()
    }

    fn interface(&mut self, decl: Node<'p, InterfaceDecl>) {
        todo!()
    }

    fn component(&mut self, decl: Node<'p, ComponentDecl>) {
        todo!()
    }

    fn value(&mut self, decl: Node<'p, ValueDecl>) {
        todo!()
    }
}

impl<'p> OwnedFold<'p> for Declaring<'_, '_, 'p> {
    type Out = ();

    fn var(&mut self, decl: Node<'p, VarDecl>) {
        todo!()
    }

    fn machine(&mut self, decl: Node<'p, MachineDecl>) {
        todo!()
    }

    fn rule(&mut self, decl: Node<'p, RuleDecl>) {
        todo!()
    }

    fn fn_(&mut self, decl: Node<'p, FnDecl>) {
        todo!()
    }

    fn effect(&mut self, decl: Node<'p, EffectDecl>) {
        todo!()
    }
}

impl<'p> FileWalk<'_, 'p> {
    /// The bytes `node` was read from, or the start of this file where it
    /// was made without text.
    fn span<T: Stored>(&self, node: Node<'_, T>) -> Span {
        todo!()
    }

    /// Gives the name or member at `at` its one state.
    fn put_at(&mut self, at: NodeRef, is: Occurrence) {
        todo!()
    }

    /// Gives the name or member `node` its one state.
    fn put<T: Stored>(&mut self, node: Node<'_, T>, is: Occurrence) {
        todo!()
    }

    /// Takes the word `word` as the mark of the declaration `of`: a name the
    /// checker's own vocabularies give a meaning. A design may not carry
    /// `given` marks, because the checker reads roles from std alone.
    fn mark(&mut self, of: Sym, word: Node<'p, Name>) {
        todo!()
    }

    /// Reports a `names.mark` fault on `word` as a staged diagnostic.
    fn mark_fault(&mut self, word: Node<'p, Name>, what: CitedText<fair_base::Cited>) {
        todo!()
    }

    /// Leaves the name or member `node` for the stage that knows types.
    fn later<T: Stored>(&mut self, node: Node<'_, T>, scope: ScopeId) {
        todo!()
    }

    /// Leaves the name at `at` for the stage that knows types.
    fn later_at(&mut self, at: NodeRef, scope: ScopeId) {
        todo!()
    }

    /// Says the node `at` stands in the node being walked.
    fn stands(&mut self, at: NodeRef) {
        todo!()
    }

    /// Walks with `with` what stands in the expression or pattern at `at`.
    fn inside(&mut self, at: NodeRef, with: impl FnOnce(&mut Self)) {
        todo!()
    }

    fn missed(&self, why: Miss, name: &Name, at: Span) -> Occurrence {
        todo!()
    }

    /// Declares the symbol `name` under `owner`, where `named` is the
    /// name written and `at` where it is declared.
    fn declare<V: Column, N: Stored>(
        &mut self,
        name: &Name,
        named: Node<'_, N>,
        at: V::At,
        owner: V::Owner,
    ) -> V {
        todo!()
    }

    /// Declares the form `node` and what it holds. A line whose name did
    /// not read declares nothing.
    pub(crate) fn node<D: DeclForm>(
        &mut self,
        node: Node<'p, D>,
        env: LineEnv<OwnerOf<D>>,
    ) -> Option<D::Is> {
        todo!()
    }

    /// The head of a line, where it read. One that did not read marks
    /// the symbol: what it holds is not known.
    fn head<T: Headed + Stored + 'p>(
        &mut self,
        node: Node<'p, T>,
        symbol: Sym,
    ) -> Option<InStore<'p, T::Head>> {
        todo!()
    }

    fn refer(&mut self, path: InStore<'p, Path>, scope: ScopeId, wants: Wants, how: PathLookup) {
        todo!()
    }

    /// The type parameters of `symbol`, and the scope its types read in:
    /// the one place a type parameter is a name.
    fn type_params(
        &mut self,
        params: Option<InlineParts<'p, TypeParamDecl>>,
        of: Generic,
        scope: ScopeId,
    ) -> ScopeId {
        todo!()
    }

    /// Lists the paths of the type `ty`, which no holder takes.
    fn ty(&mut self, ty: Node<'p, Expr>, scope: ScopeId) {
        todo!()
    }

    /// The paths of the type `ty` that name a declaration: each under
    /// `?`, `∪` and a `where`, and in each type argument of a head that
    /// is a path, which the resolving stage reads as a type where its
    /// head reads its arguments so. The condition of a `where` is left
    /// for the stage that knows types.
    fn type_of(&mut self, ty: Node<'p, Expr>, scope: ScopeId) -> TypePaths {
        todo!()
    }

    /// Lists in `paths` each path of the type `ty` but the one `ty` is,
    /// where it is one path, which it gives.
    fn type_heads(
        &mut self,
        ty: Node<'p, Expr>,
        scope: ScopeId,
        paths: &mut Vec<TypePath>,
    ) -> Option<TypePath> {
        todo!()
    }

    /// Lists every path of the type `ty`, the one it is among them.
    fn type_within(&mut self, ty: Node<'p, Expr>, scope: ScopeId, paths: &mut Vec<TypePath>) {
        todo!()
    }

    /// Lists the unit written against a number, which is looked up among
    /// units once every symbol is declared.
    fn unit(&mut self, unit: Option<Node<'p, Name>>, scope: ScopeId) {
        todo!()
    }

    /// Leaves every name of the expression `node` for the stage that types it.
    fn expr(&mut self, node: Node<'p, Expr>, scope: ScopeId) {
        todo!()
    }

    /// What a binder ranges over, and the scope of its locals, which its
    /// filter and body read in.
    fn ranged(&mut self, over: InStore<'p, Ranged>, scope: ScopeId) -> ScopeId {
        todo!()
    }

    fn keyed(&mut self, over: InStore<'p, Ranged>, keys: InlineParts<'p, Key>, scope: ScopeId) {
        todo!()
    }

    fn case(&mut self, case: InStore<'p, Case>, scope: ScopeId) {
        todo!()
    }

    /// A scope inside `scope` whose names `bound` are locals, or `scope`
    /// where it binds none.
    fn locals(&mut self, scope: ScopeId, bound: Vec<Node<'p, Name>>) -> ScopeId {
        todo!()
    }

    /// Leaves every name of the pattern `node` for the stage that types it.
    fn pat(&mut self, node: Node<'p, Pat>, scope: ScopeId) {
        todo!()
    }

    /// Leaves every name of `path` for the stage that knows types.
    fn path_later(&mut self, path: InStore<'p, Path>, scope: ScopeId) {
        todo!()
    }

    /// Leaves `path`, which a declaration's own line names and which
    /// rests on a type, for the stage that reads types to resolve.
    fn left(&mut self, path: InStore<'p, Path>, scope: ScopeId) {
        todo!()
    }

    /// Leaves a state the lines of `machine` name: a value of the enum
    /// the machine runs over, which the stage that reads types knows.
    fn state(&mut self, path: InStore<'p, Path>, machine: MachineId, scope: ScopeId) {
        todo!()
    }

    fn value(&mut self, value: InStore<'p, ValueExpr>, scope: ScopeId) {
        todo!()
    }

    fn bound(&mut self, bound: InStore<'p, BoundTo>, scope: ScopeId) {
        todo!()
    }

    /// What a definition's frame reads, writes, undoes and calls.
    fn frame(&mut self, frame: InStore<'p, AnswerFrame>, scope: ScopeId) {
        todo!()
    }

    /// An attribute the node `of` carries.
    fn attr(&mut self, attr: InStore<'p, Attr>, of: Holder, scope: ScopeId) {
        todo!()
    }

    /// Leaves the fields `items` give, and what they give them, for the
    /// stage that types the value they build.
    fn items(&mut self, items: InlineParts<'p, Item>, scope: ScopeId) {
        todo!()
    }

    fn parts(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, PartLine>>,
        of: Holder,
        scope: ScopeId,
    ) {
        todo!()
    }

    /// The lines under a record or a type: each interface it provides (its
    /// type read in `types`, outside the provider's members, and its
    /// definitions in `inner`), and its parts.
    fn type_lines(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, TypeChild>>,
        of: Provider,
        types: ScopeId,
        inner: ScopeId,
    ) {
        todo!()
    }

    /// A symbol no name finds, which only its own line gives: its name is
    /// what a message shows, and the name written is no declaration of it.
    fn unnamed<V: Column>(&mut self, name: &Name, at: V::At, owner: V::Owner) -> V {
        todo!()
    }

    /// The interface `of` provides on the line `node`: its interface and type
    /// arguments read in `types` (outside the provider's members), and its
    /// definitions read in `scope` (which holds the provider's members).
    fn provision(
        &mut self,
        node: Node<'p, ProvidesDecl>,
        of: Provider,
        types: ScopeId,
        scope: ScopeId,
    ) {
        todo!()
    }

    /// A provider's definition of an op, read in `scope`. Its name names
    /// the op, which the stage that signs its provision finds.
    fn answer(&mut self, node: Node<'p, AnswerDecl>, of: ProvisionId, scope: ScopeId) {
        todo!()
    }

    /// Declares each field under `owner`, and gives each that is the
    /// first of its name with where it is written.
    fn fields(
        &mut self,
        fields: impl Iterator<Item = InStore<'p, FieldDecl>>,
        of: FieldOwner,
        scope: ScopeId,
        opaque: bool,
    ) -> Vec<Slotted<FieldId>> {
        todo!()
    }

    fn variant(
        &mut self,
        variant: InStore<'p, VariantDecl>,
        owner: VariantOwner,
        scope: ScopeId,
    ) -> VariantId {
        todo!()
    }

    /// A signature: its type parameters, its parameters and its result.
    /// Gives the scope the lines under it read in, which reads the
    /// instance after the parameters and before the names around the
    /// declaration.
    fn signature(
        &mut self,
        sig: Option<InStore<'p, Signature>>,
        of: Routine,
        env: LineEnv<DeclOwner>,
    ) -> ScopeId {
        todo!()
    }

    fn stated(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, BodyLine>>,
        of: Routine,
        inner: ScopeId,
    ) {
        todo!()
    }

    fn args(&mut self, invoke: InStore<'p, Invoke>, scope: ScopeId) {
        todo!()
    }

    fn calls(&mut self, calls: InlineParts<'p, DoCall>, scope: ScopeId, defer: bool) {
        todo!()
    }

    /// Where a transition goes: a state, which is a value of the enum
    /// the machine runs over and so the later stage's, and its calls.
    fn target(&mut self, target: InStore<'p, Target>, machine: MachineId, scope: ScopeId) {
        todo!()
    }

    fn transition(&mut self, node: Node<'p, Transition>, machine: MachineId, scope: ScopeId) {
        todo!()
    }

    /// A line at the top of a file that declares no symbol: it stands in
    /// its section, or else in its folder.
    fn top_line(&mut self, line: LineAt, env: LineEnv<ModuleId>) -> Holder {
        todo!()
    }

    /// A flow's two ends. What it carries is an op or an event of the
    /// receiver's machines, which the stage that knows their types resolves.
    fn flow(&mut self, node: Node<'p, FlowDecl>, env: LineEnv<ModuleId>) {
        todo!()
    }

    /// Declares a node of a file or a section. A section is the one the
    /// lines after it stand in.
    fn decl(&mut self, decl: InStore<'p, Decl>, env: LineEnv) {
        todo!()
    }

    /// Walks a line that may be marked `pub`: what it declares, and each
    /// member of that, is named from another folder as the mark says.
    fn marked(&mut self, exported: bool, walk: impl FnOnce(&mut Self)) {
        todo!()
    }

    /// Declares every line of the file that stands under no other.
    pub(crate) fn lines(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, Top>>,
        env: LineEnv<ModuleId>,
    ) {
        todo!()
    }
}

/// The walk of the lines under one node, read in `scope`: what a line
/// declares stands under `parent`, and what a part says is of `holder`.
struct LinesUnder<'w, 'a, 'p, P> {
    walk: &'w mut FileWalk<'a, 'p>,
    parent: P,
    scope: ScopeId,
    holder: Holder,
}

impl<'w, 'a, 'p, P> LinesUnder<'w, 'a, 'p, P> {
    fn new(walk: &'w mut FileWalk<'a, 'p>, parent: P, scope: ScopeId, holder: Holder) -> Self {
        todo!()
    }

    /// Where a declaration under the node stands.
    fn env<O>(&self, owner: O) -> LineEnv<O> {
        todo!()
    }
}

impl<'p, P> PartFold<'p> for LinesUnder<'_, '_, 'p, P> {
    type Out = ();

    fn via(&mut self, attr: InStore<'p, Attr>) {
        todo!()
    }

    fn given(&mut self, word: Node<'p, Name>) {
        todo!()
    }
}

impl<'p> TypeChildFold<'p> for LinesUnder<'_, '_, 'p, (Provider, ScopeId)> {
    type Out = ();

    fn provides(&mut self, line: Node<'p, ProvidesDecl>) {
        todo!()
    }

    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> EnumChildFold<'p> for LinesUnder<'_, '_, 'p, (EnumId, ScopeId)> {
    type Out = ();

    fn subset(&mut self, line: Node<'p, SubsetDecl>) {
        todo!()
    }

    fn provides(&mut self, line: Node<'p, ProvidesDecl>) {
        todo!()
    }

    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> ProvidesFold<'p> for LinesUnder<'_, '_, 'p, ProvisionId> {
    type Out = ();

    fn answer(&mut self, line: Node<'p, AnswerDecl>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> BodyFold<'p> for LinesUnder<'_, '_, 'p, RuleOwner> {
    type Out = ();

    fn rule(&mut self, line: Node<'p, RuleDecl>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> MachineFold<'p> for LinesUnder<'_, '_, 'p, MachineId> {
    type Out = ();

    fn transition(&mut self, line: Node<'p, Transition>) {
        todo!()
    }

    fn rule(&mut self, line: Node<'p, RuleDecl>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> ComponentFold<'p> for LinesUnder<'_, '_, 'p, ComponentId> {
    type Out = ();

    fn owned(&mut self, exported: bool, owned: InStore<'p, Owned>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

impl<'p> TopFold<'p> for LinesUnder<'_, '_, 'p, ModuleId> {
    type Out = ();

    fn use_(&mut self, decl: Node<'p, UseDecl>) {
        todo!()
    }

    fn part(&mut self, part: InStore<'p, PartLine>) {
        todo!()
    }

    fn flow(&mut self, decl: Node<'p, FlowDecl>) {
        todo!()
    }

    fn decl(&mut self, exported: bool, decl: InStore<'p, Decl>) {
        todo!()
    }
}

/// An interface whose lines are walked, with the scope of its type
/// parameters, which an include is read in, and the items its lines give.
struct Interfacing<'s> {
    of: InterfaceId,
    outer: ScopeId,
    slots: &'s mut Vec<Slotted<OpId>>,
}

impl<'p> InterfaceFold<'p> for LinesUnder<'_, '_, 'p, Interfacing<'_>> {
    type Out = ();

    fn op(&mut self, line: Node<'p, OpDecl>) {
        todo!()
    }

    fn include(&mut self, ty: Node<'p, Expr>) {
        todo!()
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        todo!()
    }
}

/// A record whose items are walked, with the items they give.
struct Recording<'s> {
    owner: FieldOwner,
    opaque: bool,
    slots: &'s mut Vec<Slotted<FieldId>>,
}

impl<'p> SlotFold<'p> for LinesUnder<'_, '_, 'p, Recording<'_>> {
    type Out = ();

    fn field(&mut self, field: InStore<'p, FieldDecl>) {
        todo!()
    }

    fn spread(&mut self, ty: Node<'p, Expr>) {
        todo!()
    }
}

/// The paths of one type's form, listed by the walk of a file.
struct TypeHeads<'w, 'a, 'p, 't> {
    walk: &'w mut FileWalk<'a, 'p>,
    ty: Node<'p, Expr>,
    scope: ScopeId,
    paths: &'t mut Vec<TypePath>,
}

impl<'p> TypeFold<'p> for TypeHeads<'_, '_, 'p, '_> {
    type Out = Option<TypePath>;

    fn type_path(&mut self, whole: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_applied(&mut self, head: Node<'p, Expr>, types: Each<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_none(&mut self) -> Option<TypePath> {
        todo!()
    }

    fn type_optional(&mut self, of: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_tuple(&mut self, items: Each<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_refined(&mut self, of: Node<'p, Expr>, pred: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }

    fn untyped(&mut self, whole: Node<'p, Expr>) -> Option<TypePath> {
        todo!()
    }
}

/// What a step of a `do` list calls, read in `scope`.
struct StepCalls<'w, 'a, 'p> {
    walk: &'w mut FileWalk<'a, 'p>,
    scope: ScopeId,
    /// Whether op-parameter locals may be bound later by elaboration.
    defer: bool,
}

impl<'p> StepFold<'p> for StepCalls<'_, '_, 'p> {
    type Out = ();

    fn unwind(&mut self) {
        todo!()
    }

    fn call(&mut self, invoke: InStore<'p, Invoke>) {
        todo!()
    }
}

/// The names of one expression's form, which the walk of a file leaves
/// for the stage that types it, in `scope`.
struct ExprParts<'w, 'a, 'p> {
    walk: &'w mut FileWalk<'a, 'p>,
    scope: ScopeId,
}

impl<'p> ExprFold<'p> for ExprParts<'_, '_, 'p> {
    type Out = ();

    fn name(&mut self, name: Node<'p, Name>) {
        todo!()
    }

    fn none(&mut self) {
        todo!()
    }

    fn truth(&mut self, _: bool) {
        todo!()
    }

    fn number(&mut self, _: fair_syntax::Num, unit: Option<Node<'p, Name>>) {
        todo!()
    }

    fn text(&mut self, text: InStore<'p, TextNode>) {
        todo!()
    }

    fn collection(&mut self, _: fair_syntax::CollectionKind, items: Each<'p, Expr>) {
        todo!()
    }

    fn map(&mut self, entries: InlineParts<'p, fair_syntax::MapEntry>) {
        todo!()
    }

    fn tuple(&mut self, items: Each<'p, Expr>) {
        todo!()
    }

    fn field(&mut self, _: Node<'p, Expr>, of: Node<'p, Expr>, member: Node<'p, Member>) {
        todo!()
    }

    fn tuple_index(&mut self, of: Node<'p, Expr>, _: usize) {
        todo!()
    }

    fn prime(&mut self, of: Node<'p, Expr>) {
        todo!()
    }

    fn type_written(&mut self, written: TypeInValue<'p>) {
        todo!()
    }

    fn call(&mut self, callee: Node<'p, Expr>, args: Each<'p, Expr>) {
        todo!()
    }

    fn build_asked(&mut self, items: InlineParts<'p, Item>) {
        todo!()
    }

    fn build_of(&mut self, head: Node<'p, Expr>, items: InlineParts<'p, Item>) {
        todo!()
    }

    fn prefix(&mut self, _: fair_syntax::PrefixOp, of: Node<'p, Expr>) {
        todo!()
    }

    fn infix(&mut self, left: Node<'p, Expr>, op: InfixOp, right: Node<'p, Expr>) {
        todo!()
    }

    fn within(&mut self, bound: Node<'p, Expr>, of: Node<'p, Expr>) {
        todo!()
    }

    fn is(&mut self, subject: Node<'p, Expr>, pat: Node<'p, Pat>) {
        todo!()
    }

    fn binder(&mut self, _: fair_syntax::Quant, over: InStore<'p, Ranged>, body: Node<'p, Expr>) {
        todo!()
    }

    fn keyed(
        &mut self,
        _: fair_syntax::Extremum,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
    ) {
        todo!()
    }

    fn choice(&mut self, subject: Node<'p, Expr>, arms: InlineParts<'p, Case>) {
        todo!()
    }
}

impl<'p> ItemFold<'p> for ExprParts<'_, '_, 'p> {
    type Out = ();

    fn given(&mut self, member: Node<'p, Member>, value: Node<'p, Expr>) {
        todo!()
    }

    fn punned(&mut self, name: Node<'p, Name>) {
        todo!()
    }

    fn spread(&mut self, of: Node<'p, Expr>) {
        todo!()
    }

    // An `@f` here is in no pattern, which fair-syntax or an occasion's
    // refusal reports, so its name is left to rest on that error.
    fn bound(&mut self, name: Node<'p, Name>) {
        todo!()
    }
}

/// The names of one pattern's form, which the walk of a file leaves for
/// the stage that types it, in `scope`.
struct PatParts<'w, 'a, 'p> {
    walk: &'w mut FileWalk<'a, 'p>,
    scope: ScopeId,
}

impl<'p> PatFold<'p> for PatParts<'_, '_, 'p> {
    type Out = ();

    fn wild(&mut self) {
        todo!()
    }

    fn binds(&mut self, name: Node<'p, Name>) {
        todo!()
    }

    fn in_type(&mut self, bind: Option<Node<'p, Name>>, ty: Node<'p, Expr>) {
        todo!()
    }

    fn named(&mut self, path: InStore<'p, Path>, fields: Option<InStore<'p, FieldPats>>) {
        todo!()
    }

    fn in_range(&mut self, range: InStore<'p, fair_syntax::NumPat>) {
        todo!()
    }

    fn text_is(&mut self, _: &'p str) {
        todo!()
    }

    fn truth_is(&mut self, _: bool) {
        todo!()
    }

    fn none_is(&mut self) {
        todo!()
    }

    fn any_of(&mut self, pats: Each<'p, Pat>) {
        todo!()
    }

    fn list(&mut self, items: Each<'p, Pat>, rest: Option<InStore<'p, fair_syntax::Rest>>) {
        todo!()
    }

    fn tuple(&mut self, items: Each<'p, Pat>) {
        todo!()
    }
}

impl<'p> FieldPatFold<'p> for PatParts<'_, '_, 'p> {
    type Out = ();

    fn field_is(&mut self, pat: Node<'p, Pat>) {
        todo!()
    }

    // The name it binds is the member `named` left for the stage that
    // knows types.
    fn field_bound(&mut self, _: Node<'p, Name>) {
        todo!()
    }
}

/// The names of what a declaration is defined by, which the walk of a
/// file leaves for the stage that types it, in `scope`.
struct DefParts<'w, 'a, 'p> {
    walk: &'w mut FileWalk<'a, 'p>,
    scope: ScopeId,
}

impl<'p> DefFold<'p> for DefParts<'_, '_, 'p> {
    type Out = ();

    fn value(&mut self, value: Node<'p, Expr>) {
        todo!()
    }

    fn hole(&mut self, hole: InStore<'p, ValueHole>) {
        todo!()
    }

    fn free_among(&mut self, set: Node<'p, Expr>, refine: Option<Node<'p, Expr>>) {
        todo!()
    }

    fn free_extreme(&mut self, keyed: InStore<'p, ExtremeBy>) {
        todo!()
    }

    fn cases(&mut self, cases: ReadLines<'p, Case>) {
        todo!()
    }

    fn unbound(&mut self) {
        todo!()
    }

    fn frame(&mut self, frame: InStore<'p, AnswerFrame>) {
        todo!()
    }
}

impl<'p> HoleBoundFold<'p> for DefParts<'_, '_, 'p> {
    type Out = ();

    fn among(&mut self, set: Node<'p, Expr>) {
        todo!()
    }

    fn where_(&mut self, pred: Node<'p, Expr>) {
        todo!()
    }
}

impl DeclForm for SectionDecl {
    type Is = SectionId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        symbol: SectionId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for RecordDecl {
    type Is = RecordId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        record: RecordId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for EnumDecl {
    type Is = EnumId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, of: EnumId, env: LineEnv) {
        todo!()
    }
}

impl DeclForm for SubsetDecl {
    type Is = SubsetId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        symbol: SubsetId,
        env: LineEnv<EnumId>,
    ) {
        todo!()
    }
}

impl DeclForm for AliasDecl {
    type Is = AliasId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, alias: AliasId, env: LineEnv) {
        todo!()
    }
}

impl DeclForm for UnitDecl {
    type Is = UnitId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, symbol: UnitId, env: LineEnv) {
        todo!()
    }
}

impl DeclForm for ConstDecl {
    type Is = ConstId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        symbol: ConstId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for VarDecl {
    type Is = VarId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, symbol: VarId, env: LineEnv) {
        todo!()
    }
}

impl DeclForm for FnDecl {
    type Is = FnId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, function: FnId, env: LineEnv) {
        todo!()
    }
}

impl DeclForm for EffectDecl {
    type Is = EffectId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        effect: EffectId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for MachineDecl {
    type Is = MachineId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        machine: MachineId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for RuleDecl {
    type Is = RuleId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        rule: RuleId,
        env: LineEnv<RuleOwner>,
    ) {
        todo!()
    }
}

impl DeclForm for InterfaceDecl {
    type Is = InterfaceId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        interface: InterfaceId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for OpDecl {
    type Is = OpId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        op: OpId,
        env: LineEnv<InterfaceId>,
    ) {
        todo!()
    }
}

impl DeclForm for MethodDecl {
    type Is = MethodId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        method: MethodId,
        env: LineEnv<Provider>,
    ) {
        todo!()
    }
}

impl DeclForm for ComponentDecl {
    type Is = ComponentId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        component: ComponentId,
        env: LineEnv,
    ) {
        todo!()
    }
}

impl DeclForm for ValueDecl {
    type Is = ValueId;

    fn inside<'p>(
        node: Node<'p, Self>,
        walk: &mut FileWalk<'_, 'p>,
        symbol: ValueId,
        env: LineEnv,
    ) {
        todo!()
    }
}
