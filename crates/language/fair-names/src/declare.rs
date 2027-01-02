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
    SlotFold, Slots, StepFold, Stored, SubsetDecl, Target, TextNode, TheOne, Top, TopFold,
    Transition, TransitionHead, TypeChild, TypeChildFold, TypeFold, TypeInValue, TypeParamDecl,
    UnitDecl, UseDecl, ValueDecl, ValueExpr, ValueHole, VarDecl, VariantDecl,
};

use crate::path_at::PathAt;
use crate::scope::brought::Import;
use crate::scope::missing::{Miss, WordUse};
use crate::scope::occurs::Occurrence;
use crate::scope::{
    AnyPlace, Awaits, FileImports, InstanceLink, Link, Linkable, Named, Names, Occurrences, Only,
    ScopeId, Scopes, Unlinked, Wants,
};
use crate::symbols::forms::FormLocal;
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
        let (wants, how) = (Only::default(), PathLookup::Plain);
        Linking {
            refer: Refer {
                file,
                path,
                scope: around,
                wants,
                how,
            },
            scope: scopes.unlinked(around, Link::Pending(())),
        }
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
    /// Each alias, and each type parameter with a default, which it is an alias of.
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
    /// Fields that declare a default value.
    pub(crate) default_fields: std::collections::BTreeSet<FieldId>,
    /// What the stage that reads types takes.
    pub(crate) sign: ToSign,
    /// What the stage that types expressions takes.
    pub(crate) unelaborated: Unelaborated<'p>,
}

impl Work<'_> {
    /// Nothing left to resolve yet.
    pub(crate) fn new() -> Self {
        Work {
            uses: Vec::new(),
            uses_in: BTreeMap::new(),
            imports: BTreeMap::new(),
            types: Vec::new(),
            aliases: Vec::new(),
            records: BTreeMap::new(),
            variants: BTreeMap::new(),
            interfaces: BTreeMap::new(),
            subsets: Vec::new(),
            enums: Vec::new(),
            machines: Vec::new(),
            rules: Vec::new(),
            paths: Vec::new(),
            bys: Vec::new(),
            units: Vec::new(),
            marks: Marks::default(),
            default_fields: std::collections::BTreeSet::new(),
            sign: ToSign::empty(),
            unelaborated: Unelaborated::empty(),
        }
    }
}

/// A path of a type, with the paths each type argument given it is
/// written with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct TypePath {
    pub(crate) refer: Refer,
    pub(crate) args: Vec<Vec<TypePath>>,
}

/// An alias or a type parameter with a default, the paths of the type it stands for, and
/// where it is declared.
#[derive(Debug)]
pub(crate) struct AliasWork {
    pub(crate) alias: Sym,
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
        ToSign {
            paths: Vec::new(),
            states: Vec::new(),
            machines: BTreeMap::new(),
            components: Vec::new(),
            rules: Vec::new(),
            answers: Vec::new(),
            on_fields: Vec::new(),
            on_records: Vec::new(),
        }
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
    /// Each attribute of a field, by the last name of its record's path.
    pub on_fields: Vec<(FieldId, NodeRef)>,
    /// Each attribute of a record, by the last name of its record's path.
    pub on_records: Vec<(RecordId, NodeRef)>,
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
        Unelaborated {
            routines: BTreeMap::new(),
            attrs: Vec::new(),
            within: BTreeMap::new(),
            calls: Vec::new(),
            unread: Vec::new(),
        }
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
        let env = LineEnv {
            owner: RuleOwner::Decl(self.env.owner),
            scope: self.env.scope,
        };
        self.walk.node(node, env);
    }
}

impl<'p> DeclFold<'p> for Declaring<'_, '_, 'p> {
    type Out = ();

    fn section(&mut self, decl: Node<'p, SectionDecl>) {
        self.walk.section = self.walk.node(decl, self.env);
    }

    fn record(&mut self, decl: Node<'p, RecordDecl>) {
        self.walk.node(decl, self.env);
    }

    fn enum_(&mut self, decl: Node<'p, EnumDecl>) {
        self.walk.node(decl, self.env);
    }

    fn alias(&mut self, decl: Node<'p, AliasDecl>) {
        self.walk.node(decl, self.env);
    }

    fn unit(&mut self, decl: Node<'p, UnitDecl>) {
        self.walk.node(decl, self.env);
    }

    fn const_(&mut self, decl: Node<'p, ConstDecl>) {
        self.walk.node(decl, self.env);
    }

    fn var(&mut self, decl: Node<'p, VarDecl>) {
        self.walk.node(decl, self.env);
    }

    fn fn_(&mut self, decl: Node<'p, FnDecl>) {
        self.walk.node(decl, self.env);
    }

    fn effect(&mut self, decl: Node<'p, EffectDecl>) {
        self.walk.node(decl, self.env);
    }

    fn machine(&mut self, decl: Node<'p, MachineDecl>) {
        self.walk.node(decl, self.env);
    }

    fn rule(&mut self, decl: Node<'p, RuleDecl>) {
        self.go_rule(decl);
    }

    fn interface(&mut self, decl: Node<'p, InterfaceDecl>) {
        self.walk.node(decl, self.env);
    }

    fn component(&mut self, decl: Node<'p, ComponentDecl>) {
        self.walk.node(decl, self.env);
    }

    fn value(&mut self, decl: Node<'p, ValueDecl>) {
        self.walk.node(decl, self.env);
    }
}

impl<'p> OwnedFold<'p> for Declaring<'_, '_, 'p> {
    type Out = ();

    fn var(&mut self, decl: Node<'p, VarDecl>) {
        self.walk.node(decl, self.env);
    }

    fn machine(&mut self, decl: Node<'p, MachineDecl>) {
        self.walk.node(decl, self.env);
    }

    fn rule(&mut self, decl: Node<'p, RuleDecl>) {
        self.go_rule(decl);
    }

    fn fn_(&mut self, decl: Node<'p, FnDecl>) {
        self.walk.node(decl, self.env);
    }

    fn effect(&mut self, decl: Node<'p, EffectDecl>) {
        self.walk.node(decl, self.env);
    }
}

impl<'p> FileWalk<'_, 'p> {
    /// The bytes `node` was read from, or the start of this file where it
    /// was made without text.
    fn span<T: Stored>(&self, node: Node<'_, T>) -> Span {
        self.files.span(node.at())
    }

    /// Gives the name or member at `at` its one state.
    fn put_at(&mut self, at: NodeRef, is: Occurrence) {
        let span = self.files.span(at);
        self.occurrences.settle(at, is, span);
    }

    /// Gives the name or member `node` its one state.
    fn put<T: Stored>(&mut self, node: Node<'_, T>, is: Occurrence) {
        self.put_at(node.at(), is);
    }

    /// Takes the word `word` as the mark of the declaration `of`: a name the
    /// checker's own vocabularies give a meaning. A design may not carry
    /// `given` marks, because the checker reads roles from std alone.
    fn mark(&mut self, of: Sym, word: Node<'p, Name>) {
        if self.realm != Realm::Std {
            let what = fair_base::CitedText::new()
                .text("`given ")
                .text(word.name().as_str())
                .text("` is for std alone, not a design");
            self.mark_fault(word, what);
            return;
        }
        self.work.marks.insert(of, word.name(), word.at());
        self.put(word, Occurrence::Settled(Named::Code));
    }

    /// Reports a `names.mark` fault on `word` as a staged diagnostic.
    fn mark_fault(&mut self, word: Node<'p, Name>, what: CitedText<fair_base::Cited>) {
        let why = Reported::new(error_code!(NamesCode::Mark), self.span(word), what.into());
        self.put(word, Occurrence::Settled(Named::Fault(why)));
    }

    /// Leaves the name or member `node` for the stage that knows types.
    fn later<T: Stored>(&mut self, node: Node<'_, T>, scope: ScopeId) {
        self.later_at(node.at(), scope);
    }

    /// Leaves the name at `at` for the stage that knows types.
    fn later_at(&mut self, at: NodeRef, scope: ScopeId) {
        self.stands(at);
        self.put_at(at, Occurrence::Later(scope));
    }

    /// Says the node `at` stands in the node being walked.
    fn stands(&mut self, at: NodeRef) {
        let around = self.within.map(|around| (at, around));
        self.work.unelaborated.within.extend(around);
    }

    /// Walks with `with` what stands in the expression or pattern at `at`.
    fn inside(&mut self, at: NodeRef, with: impl FnOnce(&mut Self)) {
        self.stands(at);
        let around = self.within.replace(at);
        with(self);
        self.within = around;
    }

    fn missed(&self, why: Miss, name: &Name, at: Span) -> Occurrence {
        let shown = why.shown_alone(name.as_str(), at, self.symbols);
        Occurrence::Settled(Named::Missed(shown))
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
        let word = FormLocal::keeps(name, V::VALUE);
        self.declare_beside(name, named, at, owner, word)
    }

    /// Declares the symbol `name` as [`FileWalk::declare`] does, where the
    /// word `word` of the language keeps the name from it.
    fn declare_beside<V: Column, N: Stored>(
        &mut self,
        name: &Name,
        named: Node<'_, N>,
        at: V::At,
        owner: V::Owner,
        word: Option<FormLocal>,
    ) -> V {
        let (id, first): (V, _) =
            self.symbols
                .declare(name.clone(), owner, at, self.realm, self.vis);
        let core = self.modules.filter(|_| V::SCOPED).and_then(|std| {
            [std.core, std.language]
                .into_iter()
                .find_map(|module| self.symbols.taken::<V>(module, name))
        });
        let by = WordUse::Declares(V::VALUE);
        let word = word.map(|word| Miss::Word { word, by });
        let twice = first.map(|first| Miss::Twice { first });
        let is = match word.or(twice).or(core.map(|core| Miss::Core { core })) {
            None => Occurrence::Settled(Named::Declares(id.symbol())),
            Some(why) => {
                let at = self.span(named);
                self.missed(why, name, at)
            }
        };
        // A use of a name declared twice, or of core declared again, rests on that one error.
        if let Occurrence::Settled(Named::Missed(missed)) = &is {
            self.symbols.set_broken(id.symbol(), missed.clone());
            // The first holder keeps an earlier error of its own.
            if let Some(first) = first.filter(|first| self.symbols.broken(*first).is_none()) {
                self.symbols.set_broken(first, missed.clone());
            }
        }
        self.put(named, is);
        // A section ends where the next begins, so no section stands in another.
        let in_folder = owner.above().and_then(ModuleId::of).is_some();
        let sectioned = in_folder && SectionId::of(id.symbol()).is_none();
        if let Some(section) = self.section.filter(|_| sectioned) {
            self.symbols.set_section(id.symbol(), section);
        }
        id
    }

    /// Declares the form `node` and what it holds. A line whose name did
    /// not read declares nothing.
    pub(crate) fn node<D: DeclForm>(
        &mut self,
        node: Node<'p, D>,
        env: LineEnv<OwnerOf<D>>,
    ) -> Option<D::Is> {
        let named = node.name()?;
        let symbol = self.declare::<D::Is, Name>(named.name(), named, node.place(), env.owner);
        let around = self.within.replace(node.at());
        D::inside(node, self, symbol, env);
        self.within = around;
        Some(symbol)
    }

    /// The head of a line, where it read. One that did not read marks
    /// the symbol: what it holds is not known.
    fn head<T: Headed + Stored + 'p>(
        &mut self,
        node: Node<'p, T>,
        symbol: Sym,
    ) -> Option<InStore<'p, T::Head>> {
        match node.head() {
            Ok(head) => Some(head),
            Err(failed) => {
                self.symbols.set_broken(symbol, failed.clone());
                None
            }
        }
    }

    fn refer(&mut self, path: InStore<'p, Path>, scope: ScopeId, wants: Wants, how: PathLookup) {
        let (file, path) = (self.file, PathAt::of(path));
        self.work.paths.push(Refer {
            file,
            path,
            scope,
            wants: AnyPlace::of(wants),
            how,
        });
    }

    /// The type parameters of `symbol`, and the scope its types read in:
    /// the one place a type parameter is a name.
    fn type_params(
        &mut self,
        params: Option<InlineParts<'p, TypeParamDecl>>,
        of: Generic,
        scope: ScopeId,
    ) -> ScopeId {
        let Some(params) = params.filter(|params| params.len() > 0) else {
            return scope;
        };
        let mut bound = BTreeMap::new();
        for param in params {
            // A default reads the parameters before it alone.
            let default = param.default().map(|default| {
                let before = self.scopes.alloc(Some(scope), Names::bound(bound.clone()));
                self.type_of(default, before)
            });
            let named = param.name();
            let name = named.name();
            if let Some(first) = bound.get(name).and_then(|bound: &Import| bound.name()) {
                let at = self.span(named);
                let is = self.missed(Miss::Twice { first }, name, at);
                self.put(named, is);
                self.work.types.extend(default);
                continue;
            }
            let at = TypedAt {
                name: named.place(),
                ty: param.default().map(|default| default.place().slot),
            };
            let declared: TypeParamId = self.declare(name, named, at, of);
            let default = default.map(|paths| AliasWork {
                alias: declared.symbol(),
                paths,
                at: self.span(named),
            });
            self.work.aliases.extend(default);
            bound.insert(name.clone(), Import::Name(declared.symbol()));
        }
        self.scopes.alloc(Some(scope), Names::bound(bound))
    }

    /// Lists the paths of the type `ty`, which no holder takes.
    fn ty(&mut self, ty: Node<'p, Expr>, scope: ScopeId) {
        let paths = self.type_of(ty, scope);
        self.work.types.push(paths);
    }

    /// The paths of the type `ty` that name a declaration: each under
    /// `?`, `∪` and a `where`, and in each type argument of a head that
    /// is a path, which the resolving stage reads as a type where its
    /// head reads its arguments so. The condition of a `where` is left
    /// for the stage that knows types.
    fn type_of(&mut self, ty: Node<'p, Expr>, scope: ScopeId) -> TypePaths {
        let at = self.span(ty);
        self.type_scopes
            .settle(ty.at(), crate::scope::TypeScope(scope), at);
        let mut paths = Vec::new();
        let one = self.type_heads(ty, scope, &mut paths);
        TypePaths::of(one, paths)
    }

    /// Lists in `paths` each path of the type `ty` but the one `ty` is,
    /// where it is one path, which it gives.
    fn type_heads(
        &mut self,
        ty: Node<'p, Expr>,
        scope: ScopeId,
        paths: &mut Vec<TypePath>,
    ) -> Option<TypePath> {
        ty.as_type(&mut TypeHeads {
            walk: self,
            ty,
            scope,
            paths,
        })
    }

    /// Lists every path of the type `ty`, the one it is among them.
    fn type_within(&mut self, ty: Node<'p, Expr>, scope: ScopeId, paths: &mut Vec<TypePath>) {
        let one = self.type_heads(ty, scope, paths);
        paths.extend(one);
    }

    /// Lists the unit written against a number, which is looked up among
    /// units once every symbol is declared.
    fn unit(&mut self, unit: Option<Node<'p, Name>>, scope: ScopeId) {
        let listed = unit.map(|unit| (unit, scope));
        self.work.units.extend(listed);
    }

    /// Leaves every name of the expression `node` for the stage that types it.
    fn expr(&mut self, node: Node<'p, Expr>, scope: ScopeId) {
        // A construction written as an event pattern is walked as the
        // pattern, by the walk of its rule.
        if node.event_pattern().is_some() {
            self.stands(node.at());
            return;
        }
        self.inside(node.at(), |walk| node.fold(&mut ExprParts { walk, scope }));
    }

    /// What a binder ranges over, and the scope of its locals, which its
    /// filter and body read in.
    fn ranged(&mut self, over: InStore<'p, Ranged>, scope: ScopeId) -> ScopeId {
        self.members(over.vars().collect(), (over.set(), over.filter()), scope)
    }

    /// The scope inside `scope` where `vars` are each bound to a member of `set` that
    /// `filter` holds of.
    fn members(
        &mut self,
        vars: Vec<Node<'p, Name>>,
        (set, filter): (Node<'p, Expr>, Option<Node<'p, Expr>>),
        scope: ScopeId,
    ) -> ScopeId {
        let inner = self.locals(scope, vars.clone());
        for var in vars {
            self.later(var, inner);
        }
        self.expr(set, scope);
        if let Some(filter) = filter {
            self.expr(filter, inner);
        }
        inner
    }

    /// What a binder with keys ranges over, and the scope its keys read in, as
    /// [`Self::ranged`] gives it.
    fn keyed(
        &mut self,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
        scope: ScopeId,
    ) -> ScopeId {
        let inner = self.ranged(over, scope);
        for key in keys {
            self.expr(key.of(), inner);
        }
        inner
    }

    fn case(&mut self, case: InStore<'p, Case>, scope: ScopeId) {
        let mut bound = Vec::new();
        for pat in case.pats() {
            self.pat(pat, scope);
            bound.extend(pat.binds());
        }
        let inner = self.locals(scope, bound);
        if let Some(when) = case.when() {
            self.expr(when, inner);
        }
        self.expr(case.then(), inner);
    }

    /// A scope inside `scope` whose names `bound` are locals, or `scope`
    /// where it binds none.
    fn locals(&mut self, scope: ScopeId, bound: Vec<Node<'p, Name>>) -> ScopeId {
        if bound.is_empty() {
            return scope;
        }
        let bound = bound.into_iter().map(|name| name.name().clone()).collect();
        self.scopes.alloc(Some(scope), Names::locals(bound))
    }

    /// Leaves every name of the pattern `node` for the stage that types it.
    fn pat(&mut self, node: Node<'p, Pat>, scope: ScopeId) {
        self.inside(node.at(), |walk| node.fold(&mut PatParts { walk, scope }));
    }

    /// Leaves every name of `path` for the stage that knows types.
    fn path_later(&mut self, path: InStore<'p, Path>, scope: ScopeId) {
        self.later(path.head(), scope);
        for member in path.members() {
            self.later(member, scope);
        }
    }

    /// Leaves `path`, which a declaration's own line names and which
    /// rests on a type, for the stage that reads types to resolve.
    fn left(&mut self, path: InStore<'p, Path>, scope: ScopeId) {
        self.path_later(path, scope);
        let (file, path) = (self.file, PathAt::of(path));
        let (wants, how) = (AnyPlace::of(Wants::Any), PathLookup::Asked);
        self.work.sign.paths.push(Refer {
            file,
            path,
            scope,
            wants,
            how,
        });
    }

    /// Leaves a state the lines of `machine` name: a value of the enum
    /// the machine runs over, which the stage that reads types knows.
    fn state(&mut self, path: InStore<'p, Path>, machine: MachineId, scope: ScopeId) {
        self.path_later(path, scope);
        let (file, path) = (self.file, PathAt::of(path));
        self.work.sign.states.push(StateAt {
            machine,
            file,
            path,
        });
    }

    fn value(&mut self, value: InStore<'p, ValueExpr>, scope: ScopeId) {
        value.fold(&mut DefParts { walk: self, scope });
    }

    fn bound(&mut self, bound: InStore<'p, BoundTo>, scope: ScopeId) {
        bound.fold(&mut DefParts { walk: self, scope });
    }

    /// What a definition's frame reads, writes, undoes and calls.
    fn frame(&mut self, frame: InStore<'p, AnswerFrame>, scope: ScopeId) {
        for place in frame.reads().chain(frame.writes()) {
            self.path_later(place, scope);
        }
        if let Some(undo) = frame.undo() {
            let wants = Wants::Kind(SymbolKind::Effect);
            self.refer(undo, scope, wants, PathLookup::Plain);
        }
        self.calls(frame.calls(), scope, true);
    }

    /// An attribute the node `of` carries.
    fn attr(&mut self, attr: InStore<'p, Attr>, of: Holder, scope: ScopeId) {
        let record = attr.record();
        let last = record.last();
        self.refer(record, scope, Wants::Record, PathLookup::Plain);
        // Its items stand in the name of its record, where its error is.
        let around = self.within.replace(last);
        self.items(attr.items(), scope);
        self.within = around;
        if let Holder::Decl(symbol) = of {
            if let Some(field) = FieldId::of(symbol) {
                self.work.sign.on_fields.push((field, last));
            } else if let Some(record) = RecordId::of(symbol) {
                self.work.sign.on_records.push((record, last));
            }
        }
        // An attribute on a line with no symbol reads as its folder's.
        let owner = match of {
            Holder::Decl(symbol) => Some(symbol),
            Holder::Line(_) => self.scopes.enclosing::<ModuleId>(scope).map(Sym::from),
        };
        self.work.unelaborated.attrs.push(AttrAt {
            attr,
            holder: of,
            scope,
            owner,
        });
    }

    /// Leaves the fields `items` give, and what they give them, for the
    /// stage that types the value they build.
    fn items(&mut self, items: InlineParts<'p, Item>, scope: ScopeId) {
        for item in items {
            item.fold(&mut ExprParts { walk: self, scope });
        }
    }

    fn parts(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, PartLine>>,
        of: Holder,
        scope: ScopeId,
    ) {
        let mut under = LinesUnder::new(self, (), scope, of);
        for part in lines {
            part.fold(&mut under);
        }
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
        let mut under = LinesUnder::new(self, (of, types), inner, Holder::Decl(of.symbol()));
        for line in lines {
            line.fold(&mut under);
        }
    }

    /// A symbol no name finds, which only its own line gives: its name is
    /// what a message shows, and the name written is no declaration of it.
    fn unnamed<V: Column>(&mut self, name: &Name, at: V::At, owner: V::Owner) -> V {
        let (id, _): (V, _) = self
            .symbols
            .declare(name.clone(), owner, at, self.realm, self.vis);
        id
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
        let Ok(head) = node.head() else { return };
        let ty = head.of();
        let Some(name) = ty
            .type_head()
            .0
            .path()
            .and_then(Iterator::last)
            .map(|(_, name)| name.clone())
        else {
            self.ty(ty, types);
            return;
        };
        let at = node.place();
        let provision: ProvisionId = self.unnamed(&name, at, of);
        self.ty(ty, types);
        let inner = self.scopes.under(provision.symbol(), scope);
        let holder = Holder::Decl(provision.symbol());
        let mut under = LinesUnder::new(self, provision, inner, holder);
        for line in node.under() {
            line.fold(&mut under);
        }
    }

    /// A provider's definition of an op, read in `scope`. Its name names
    /// the op, which the stage that signs its provision finds.
    fn answer(&mut self, node: Node<'p, AnswerDecl>, of: ProvisionId, scope: ScopeId) {
        let Ok(head) = node.head() else { return };
        let op = head.op();
        let name = op.name().clone();
        let at = node.place();
        let answer: AnswerId = self.unnamed(&name, at, of);
        self.work.sign.answers.push((answer, op.place()));
        self.later(op, scope);
        let inner = self.scopes.under(answer.symbol(), scope);
        // `this` and `input` are the definition's locals, which its `do` calls ops on.
        let bound = [
            fair_base::fixed!(Name, "this"),
            fair_base::fixed!(Name, "input"),
        ];
        let inner = self.scopes.alloc(Some(inner), Names::locals(bound.into()));
        let around = self.within.replace(node.at());
        node.define(&mut DefParts {
            walk: self,
            scope: inner,
        });
        self.stated(node.under(), Routine::Answer(answer), inner);
        self.within = around;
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
        let mut own = Vec::new();
        let saved_vis = self.vis;
        for field in fields {
            let named = field.name();
            let name = named.name();
            let at = TypedAt {
                name: named.place(),
                ty: field.ty().place().slot,
            };
            if opaque {
                self.vis = if field.is_pub() && saved_vis.is_exported() {
                    Vis::Exported
                } else {
                    Vis::Private
                };
            }
            let symbol: FieldId = self.declare(name, named, at, of);
            self.vis = saved_vis;
            if self.symbols.child(of, name) == Some(symbol.symbol()) {
                own.push(Slotted::Own(symbol, self.span(named)));
            }
            self.ty(field.ty(), scope);
            if let Some(default) = field.default() {
                self.work.default_fields.insert(symbol);
                // A default stands in its field's name, where its error is.
                let around = self.within.replace(named.at());
                self.value(default, scope);
                self.within = around;
            }
            for attr in field.attrs() {
                self.attr(attr, Holder::Decl(symbol.symbol()), scope);
            }
            if let Some(word) = field.given() {
                self.mark(symbol.symbol(), word);
            }
        }
        own
    }

    fn variant(
        &mut self,
        variant: InStore<'p, VariantDecl>,
        owner: VariantOwner,
        scope: ScopeId,
    ) -> VariantId {
        let named = variant.name();
        let at = named.place();
        let symbol: VariantId = self.declare(named.name(), named, at, owner);
        let mut slots = Vec::new();
        let braces = variant.slots();
        let recording = Recording {
            owner: FieldOwner::Variant(symbol),
            opaque: false,
            slots: &mut slots,
        };
        let mut under = LinesUnder::new(self, recording, scope, Holder::Decl(symbol.symbol()));
        for slot in braces.into_iter().flat_map(InStore::<Slots>::slots) {
            slot.fold(&mut under);
        }
        let open = braces.is_some_and(InStore::<Slots>::has_etc);
        self.work.variants.insert(symbol, Ok((slots, open)));
        for attr in variant.attrs() {
            self.attr(attr, Holder::Decl(symbol.symbol()), scope);
        }
        symbol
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
        let symbol = Sym::from(of);
        let types = self.type_params(sig.map(InStore::<Signature>::types), of.into(), env.scope);
        // Its expressions read the fields of the instance of the machines
        // that reach it bare, then the names of their component.
        let component = self.scopes.unlinked(types, Link::Pending(()));
        let doers = InstanceLink::pending(Awaits::doers(of));
        let instance = (self.scopes).unlinked(component.scope(), doers);
        let inner = self.scopes.under(symbol, instance.scope());
        let reached = ReachedScopes {
            instance,
            component,
        };
        self.work.unelaborated.routines.insert(of, reached);
        let Some(sig) = sig else { return inner };
        for param in sig.params() {
            let named = param.name();
            let at = TypedAt {
                name: named.place(),
                ty: Some(param.ty().place().slot),
            };
            let _: ParamId = self.declare(named.name(), named, at, of);
            self.ty(param.ty(), types);
        }
        if let Some(result) = sig.result() {
            self.ty(result, types);
        }
        inner
    }

    fn stated(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, BodyLine>>,
        of: Routine,
        inner: ScopeId,
    ) {
        let parent = RuleOwner::Routine(of);
        let mut under = LinesUnder::new(self, parent, inner, Holder::Decl(of.symbol()));
        for line in lines {
            line.fold(&mut under);
        }
    }

    fn args(&mut self, invoke: InStore<'p, Invoke>, scope: ScopeId) {
        for arg in invoke.args().into_iter().flatten() {
            self.expr(arg, scope);
        }
    }

    fn calls(&mut self, calls: InlineParts<'p, DoCall>, scope: ScopeId, defer: bool) {
        for call in calls {
            call.fold(&mut StepCalls {
                walk: self,
                scope,
                defer,
            });
        }
    }

    /// Where a transition goes: a state, which is a value of the enum
    /// the machine runs over and so the later stage's, and its calls.
    fn target(&mut self, target: InStore<'p, Target>, machine: MachineId, scope: ScopeId) {
        if let Some(path) = target.to().state() {
            self.state(path, machine, scope);
        }
        self.calls(target.calls(), scope, true);
        if let Some(gives) = target.gives() {
            self.expr(gives, scope);
        }
    }

    fn transition(&mut self, node: Node<'p, Transition>, machine: MachineId, scope: ScopeId) {
        let transition_holder = if node.is_branched() {
            Holder::Line(LineAt::Transition(node.place()))
        } else {
            self.symbols
                .line(LineAt::Transition(node.place()), machine.symbol())
        };
        let step = node.head().ok();
        // What the event's pattern binds, its guard, cases and calls read.
        let bound = (step.into_iter().flat_map(InStore::<TransitionHead>::on))
            .flat_map(Node::binds)
            .collect();
        let inner = self.locals(scope, bound);
        for (guard, _nondet, target) in node.cases() {
            if let Some(when) = guard {
                self.expr(when, inner);
            }
            self.target(target, machine, inner);
        }
        if node.is_branched() {
            for (nth, parts) in node.case_parts_each() {
                let case_holder = self
                    .symbols
                    .line(LineAt::Case(node.place(), nth), machine.symbol());
                self.parts(parts.into_iter(), case_holder, scope);
            }
        } else {
            self.parts(node.case_parts(), transition_holder, scope);
        }
        if let Some(step) = step {
            for from in step.from() {
                self.state(from, machine, scope);
            }
            for on in step.on() {
                self.pat(on, scope);
            }
            if let Some(when) = step.when() {
                self.expr(when, inner);
            }
        }
        self.parts(node.under(), transition_holder, scope);
    }

    /// A line at the top of a file that declares no symbol: it stands in
    /// its section, or else in its folder.
    fn top_line(&mut self, line: LineAt, env: LineEnv<ModuleId>) -> Holder {
        let within = self.section.map_or(env.owner.symbol(), Group::symbol);
        self.symbols.line(line, within)
    }

    /// A flow's two ends. What it carries is an op or an event of the
    /// receiver's machines, which the stage that knows their types resolves.
    fn flow(&mut self, node: Node<'p, FlowDecl>, env: LineEnv<ModuleId>) {
        if let Ok(head) = node.head() {
            let component = Wants::Kind(SymbolKind::Component);
            self.refer(head.from(), env.scope, component, PathLookup::Plain);
            self.refer(head.to(), env.scope, component, PathLookup::Plain);
            for carried in head.carries() {
                self.left(carried, env.scope);
            }
        }
        let holder = self.top_line(LineAt::Flow(node.place()), env);
        self.parts(node.under(), holder, env.scope);
    }

    /// Declares a node of a file or a section. A section is the one the
    /// lines after it stand in.
    fn decl(&mut self, decl: InStore<'p, Decl>, env: LineEnv) {
        decl.fold(&mut Declaring { walk: self, env });
    }

    /// Walks a line that may be marked `pub`: what it declares, and each
    /// member of that, is named from another folder as the mark says.
    fn marked(&mut self, exported: bool, walk: impl FnOnce(&mut Self)) {
        let around = self.vis;
        self.vis = if exported || self.realm == Realm::Std {
            Vis::Exported
        } else {
            Vis::Private
        };
        walk(self);
        self.vis = around;
    }

    /// Declares every line of the file that stands under no other.
    pub(crate) fn lines(
        &mut self,
        lines: impl Iterator<Item = InStore<'p, Top>>,
        env: LineEnv<ModuleId>,
    ) {
        let holder = Holder::Decl(env.owner.symbol());
        let mut under = LinesUnder::new(self, env.owner, env.scope, holder);
        for line in lines {
            line.fold(&mut under);
        }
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
        LinesUnder {
            walk,
            parent,
            scope,
            holder,
        }
    }

    /// Where a declaration under the node stands.
    fn env<O>(&self, owner: O) -> LineEnv<O> {
        LineEnv {
            owner,
            scope: self.scope,
        }
    }
}

impl<'p, P> PartFold<'p> for LinesUnder<'_, '_, 'p, P> {
    type Out = ();

    fn via(&mut self, attr: InStore<'p, Attr>) {
        self.walk.attr(attr, self.holder, self.scope);
    }

    fn given(&mut self, word: Node<'p, Name>) {
        match self.holder {
            Holder::Decl(of) => self.walk.mark(of, word),
            Holder::Line(_) => {
                let what = fair_base::CitedText::new()
                    .text("`given ")
                    .text(word.name().as_str())
                    .text("` stands under a line that declares nothing");
                self.walk.mark_fault(word, what);
            }
        }
    }
}

impl<'p> TypeChildFold<'p> for LinesUnder<'_, '_, 'p, (Provider, ScopeId)> {
    type Out = ();

    fn provides(&mut self, line: Node<'p, ProvidesDecl>) {
        let (of, types) = self.parent;
        self.walk.provision(line, of, types, self.scope);
    }

    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) {
        let (of, types) = self.parent;
        let env = LineEnv {
            owner: of,
            scope: types,
        };
        self.walk.marked(exported, |walk| {
            walk.node(line, env);
        });
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> EnumChildFold<'p> for LinesUnder<'_, '_, 'p, (EnumId, ScopeId)> {
    type Out = ();

    fn subset(&mut self, line: Node<'p, SubsetDecl>) {
        let env = self.env(self.parent.0);
        self.walk.node(line, env);
    }

    fn provides(&mut self, line: Node<'p, ProvidesDecl>) {
        let (of, types) = self.parent;
        (self.walk).provision(line, Provider::Enum(of), types, self.scope);
    }

    fn method(&mut self, exported: bool, line: Node<'p, MethodDecl>) {
        let (of, types) = self.parent;
        let env = LineEnv {
            owner: Provider::Enum(of),
            scope: types,
        };
        self.walk.marked(exported, |walk| {
            walk.node(line, env);
        });
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> ProvidesFold<'p> for LinesUnder<'_, '_, 'p, ProvisionId> {
    type Out = ();

    fn answer(&mut self, line: Node<'p, AnswerDecl>) {
        self.walk.answer(line, self.parent, self.scope);
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> BodyFold<'p> for LinesUnder<'_, '_, 'p, RuleOwner> {
    type Out = ();

    fn rule(&mut self, line: Node<'p, RuleDecl>) {
        let env = self.env(self.parent);
        self.walk.node(line, env);
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> MachineFold<'p> for LinesUnder<'_, '_, 'p, MachineId> {
    type Out = ();

    fn transition(&mut self, line: Node<'p, Transition>) {
        self.walk.transition(line, self.parent, self.scope);
    }

    fn rule(&mut self, line: Node<'p, RuleDecl>) {
        let env = self.env(RuleOwner::Machine(self.parent));
        self.walk.node(line, env);
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> ComponentFold<'p> for LinesUnder<'_, '_, 'p, ComponentId> {
    type Out = ();

    fn owned(&mut self, exported: bool, owned: InStore<'p, Owned>) {
        let env = self.env(DeclOwner::Component(self.parent));
        self.walk.marked(exported, |walk| {
            owned.fold(&mut Declaring { walk, env });
        });
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
    }
}

impl<'p> TopFold<'p> for LinesUnder<'_, '_, 'p, ModuleId> {
    type Out = ();

    fn use_(&mut self, decl: Node<'p, UseDecl>) {
        self.walk.work.uses.push(decl);
    }

    fn part(&mut self, part: InStore<'p, PartLine>) {
        part.fold(self);
    }

    fn flow(&mut self, decl: Node<'p, FlowDecl>) {
        let env = self.env(self.parent);
        self.walk.flow(decl, env);
    }

    fn decl(&mut self, exported: bool, decl: InStore<'p, Decl>) {
        let decls = LineEnv {
            owner: DeclOwner::Module(self.parent),
            scope: self.scope,
        };
        (self.walk).marked(exported, |walk| walk.decl(decl, decls));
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
        let (walk, interface) = (&mut *self.walk, self.parent.of);
        let env = LineEnv {
            owner: interface,
            scope: self.scope,
        };
        let op = walk.node(line, env);
        let own = op.filter(|op| {
            let name = walk.symbols.get(op.symbol()).name();
            walk.symbols.child(interface.symbol(), name) == Some(op.symbol())
        });
        let at = walk.span(line);
        (self.parent.slots).extend(own.map(|op| Slotted::Own(op, at)));
    }

    fn include(&mut self, ty: Node<'p, Expr>) {
        let walk = &mut *self.walk;
        let at = walk.span(ty);
        let what = "what an interface includes is an interface named by a path";
        let unnamed = || Reported::new(error_code!(NamesCode::Unresolved), at, what.into());
        let paths = walk.type_of(ty, self.parent.outer);
        let named = if let Some(path) = paths.one() {
            Ok(path.clone())
        } else {
            walk.work.types.push(paths);
            Err(unnamed())
        };
        let takes = Slotted::Takes(named, ty.at(), at);
        self.parent.slots.push(takes);
    }

    fn part(&mut self, line: InStore<'p, PartLine>) {
        line.fold(self);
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
        let fields = std::iter::once(field);
        let owner = self.parent.owner;
        (self.parent.slots).extend(
            self.walk
                .fields(fields, owner, self.scope, self.parent.opaque),
        );
    }

    fn spread(&mut self, ty: Node<'p, Expr>) {
        let walk = &mut *self.walk;
        let at = walk.span(ty);
        let what = "what a record takes its fields from is a record named by a path";
        let unnamed = || Reported::new(error_code!(NamesCode::Unresolved), at, what.into());
        let paths = walk.type_of(ty, self.scope);
        let named = if let Some(path) = paths.one() {
            Ok(path.clone())
        } else {
            walk.work.types.push(paths);
            Err(unnamed())
        };
        self.parent.slots.push(Slotted::Takes(named, ty.at(), at));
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
        let walk = &mut *self.walk;
        let Some(steps) = whole.path() else {
            walk.expr(whole, self.scope);
            return None;
        };
        let wants = AnyPlace::of(Wants::Type);
        let (file, how) = (walk.file, PathLookup::Plain);
        let refer = Refer {
            file,
            path: PathAt::steps(steps),
            scope: self.scope,
            wants,
            how,
        };
        let args = Vec::new();
        Some(TypePath { refer, args })
    }

    fn type_applied(&mut self, head: Node<'p, Expr>, types: Each<'p, Expr>) -> Option<TypePath> {
        let (walk, scope) = (&mut *self.walk, self.scope);
        let one = walk.type_heads(head, scope, self.paths);
        // The stage that reads types reads no argument of a head that is no path.
        let mut one = match one {
            Some(one) if head.path().is_some() => one,
            other => {
                self.paths.extend(other);
                for given in types {
                    walk.expr(given, scope);
                }
                return None;
            }
        };
        for given in types {
            let mut arg = Vec::new();
            walk.type_within(given, scope, &mut arg);
            one.args.push(arg);
        }
        Some(one)
    }

    fn type_none(&mut self) -> Option<TypePath> {
        self.walk.expr(self.ty, self.scope);
        None
    }

    fn type_optional(&mut self, of: Node<'p, Expr>) -> Option<TypePath> {
        (self.walk).type_within(of, self.scope, self.paths);
        None
    }

    fn type_tuple(&mut self, items: Each<'p, Expr>) -> Option<TypePath> {
        for item in items {
            (self.walk).type_within(item, self.scope, self.paths);
        }
        None
    }

    fn type_refined(&mut self, of: Node<'p, Expr>, pred: Node<'p, Expr>) -> Option<TypePath> {
        (self.walk).type_within(of, self.scope, self.paths);
        self.walk.expr(pred, self.scope);
        None
    }

    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Option<TypePath> {
        (self.walk).type_within(left, self.scope, self.paths);
        (self.walk).type_within(right, self.scope, self.paths);
        None
    }

    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> Option<TypePath> {
        (self.walk).type_within(left, self.scope, self.paths);
        (self.walk).type_within(right, self.scope, self.paths);
        None
    }

    fn untyped(&mut self, whole: Node<'p, Expr>) -> Option<TypePath> {
        self.walk.expr(whole, self.scope);
        None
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

    fn unwind(&mut self) {}

    fn call(&mut self, invoke: InStore<'p, Invoke>) {
        let (walk, scope) = (&mut *self.walk, self.scope);
        let of = invoke.of();
        // An op called on a local, as on a definition's `this`, is elaboration's to read.
        let head = of.steps().next().map(|(_, name)| name);
        if head.is_some_and(|name| walk.scopes.binds_local(scope, name)) {
            walk.path_later(of, scope);
            walk.args(invoke, scope);
            return;
        }
        if self.defer {
            walk.path_later(of, scope);
        } else {
            walk.refer(of, scope, Wants::Any, PathLookup::Plain);
        }
        let path = PathAt::of(of);
        let calls = &mut walk.work.unelaborated.calls;
        calls.push(CallHead {
            path,
            scope,
            bare: false,
        });
        walk.args(invoke, scope);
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
        self.walk.later(name, self.scope);
        let calls = &mut self.walk.work.unelaborated.calls;
        calls.push(CallHead {
            path: PathAt::named(name),
            scope: self.scope,
            bare: true,
        });
    }

    fn none(&mut self) {}

    fn truth(&mut self, _: bool) {}

    fn number(&mut self, _: fair_syntax::Num, unit: Option<Node<'p, Name>>) {
        self.walk.unit(unit, self.scope);
    }

    fn text(&mut self, text: InStore<'p, TextNode>) {
        for hole in text.holes() {
            self.walk.later(hole, self.scope);
        }
    }

    fn collection(&mut self, _: fair_syntax::CollectionKind, items: Each<'p, Expr>) {
        for item in items {
            self.walk.expr(item, self.scope);
        }
    }

    fn map(&mut self, entries: InlineParts<'p, fair_syntax::MapEntry>) {
        for entry in entries {
            self.walk.expr(entry.key(), self.scope);
            self.walk.expr(entry.mapped(), self.scope);
        }
    }

    fn tuple(&mut self, items: Each<'p, Expr>) {
        for item in items {
            self.walk.expr(item, self.scope);
        }
    }

    fn field(&mut self, _: Node<'p, Expr>, of: Node<'p, Expr>, member: Node<'p, Member>) {
        self.walk.expr(of, self.scope);
        self.walk.later(member, self.scope);
    }

    fn tuple_index(&mut self, of: Node<'p, Expr>, _: usize) {
        self.walk.expr(of, self.scope);
    }

    fn prime(&mut self, of: Node<'p, Expr>) {
        self.walk.expr(of, self.scope);
    }

    fn type_written(&mut self, written: TypeInValue<'p>) {
        for part in written.parts() {
            self.walk.expr(part, self.scope);
        }
    }

    fn call(&mut self, callee: Node<'p, Expr>, args: Each<'p, Expr>) {
        let (walk, scope) = (&mut *self.walk, self.scope);
        if let Some(steps) = callee.path() {
            let path = PathAt::steps(steps);
            let calls = &mut walk.work.unelaborated.calls;
            calls.push(CallHead {
                path,
                scope,
                bare: false,
            });
        }
        walk.expr(callee, scope);
        for arg in args {
            walk.expr(arg, scope);
        }
    }

    fn build_asked(&mut self, items: InlineParts<'p, Item>) {
        self.walk.items(items, self.scope);
    }

    fn build_of(&mut self, head: Node<'p, Expr>, items: InlineParts<'p, Item>) {
        self.walk.expr(head, self.scope);
        self.walk.items(items, self.scope);
    }

    fn prefix(&mut self, _: fair_syntax::PrefixOp, of: Node<'p, Expr>) {
        self.walk.expr(of, self.scope);
    }

    fn infix(&mut self, left: Node<'p, Expr>, op: InfixOp, right: Node<'p, Expr>) {
        let (walk, scope) = (&mut *self.walk, self.scope);
        walk.expr(left, scope);
        // The right of `∧` and `⇒` reads what an `is` on the left binds.
        let inner = if op.scopes_right() {
            let bound = (left.binds_past().into_iter())
                .flat_map(Node::binds)
                .collect();
            walk.locals(scope, bound)
        } else {
            scope
        };
        walk.expr(right, inner);
    }

    fn within(&mut self, bound: Node<'p, Expr>, of: Node<'p, Expr>) {
        self.walk.expr(bound, self.scope);
        self.walk.expr(of, self.scope);
    }

    fn is(&mut self, subject: Node<'p, Expr>, pat: Node<'p, Pat>) {
        self.walk.expr(subject, self.scope);
        self.walk.pat(pat, self.scope);
    }

    fn binder(&mut self, _: fair_syntax::Quant, over: InStore<'p, Ranged>, body: Node<'p, Expr>) {
        let inner = self.walk.ranged(over, self.scope);
        self.walk.expr(body, inner);
    }

    fn keyed(
        &mut self,
        _: fair_syntax::Extremum,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
    ) {
        self.walk.keyed(over, keys, self.scope);
    }

    fn ordered(
        &mut self,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
        body: Node<'p, Expr>,
    ) {
        let inner = self.walk.keyed(over, keys, self.scope);
        self.walk.expr(body, inner);
    }

    fn the(&mut self, one: InStore<'p, TheOne>) {
        let of = (one.set(), Some(one.filter()));
        self.walk.members(vec![one.var()], of, self.scope);
    }

    fn choice(&mut self, subject: Node<'p, Expr>, arms: InlineParts<'p, Case>) {
        self.walk.expr(subject, self.scope);
        for case in arms {
            self.walk.case(case, self.scope);
        }
    }
}

impl<'p> ItemFold<'p> for ExprParts<'_, '_, 'p> {
    type Out = ();

    fn given(&mut self, member: Node<'p, Member>, value: Node<'p, Expr>) {
        self.walk.later(member, self.scope);
        self.walk.expr(value, self.scope);
    }

    fn punned(&mut self, name: Node<'p, Name>) {
        self.walk.later(name, self.scope);
    }

    fn spread(&mut self, of: Node<'p, Expr>) {
        self.walk.expr(of, self.scope);
    }

    // An `@f` here is in no pattern, which fair-syntax or an occasion's
    // refusal reports, so its name is left to rest on that error.
    fn bound(&mut self, name: Node<'p, Name>) {
        self.walk.later(name, self.scope);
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

    fn wild(&mut self) {}

    fn binds(&mut self, name: Node<'p, Name>) {
        self.walk.later(name, self.scope);
    }

    fn in_type(&mut self, bind: Option<Node<'p, Name>>, ty: Node<'p, Expr>) {
        if let Some(name) = bind {
            self.walk.later(name, self.scope);
        }
        self.walk.expr(ty, self.scope);
    }

    fn named(&mut self, path: InStore<'p, Path>, fields: Option<InStore<'p, FieldPats>>) {
        self.walk.path_later(path, self.scope);
        for field in fields.into_iter().flat_map(InStore::<FieldPats>::fields) {
            let (at, _) = field.member();
            self.walk.later_at(at, self.scope);
            field.fold(self);
        }
    }

    fn in_range(&mut self, range: InStore<'p, fair_syntax::NumPat>) {
        for end in std::iter::once(range.low()).chain(range.high()) {
            self.walk.unit(end.unit(), self.scope);
        }
    }

    fn text_is(&mut self, _: &'p str) {}

    fn truth_is(&mut self, _: bool) {}

    fn none_is(&mut self) {}

    fn any_of(&mut self, pats: Each<'p, Pat>) {
        for pat in pats {
            self.walk.pat(pat, self.scope);
        }
    }

    fn list(&mut self, items: Each<'p, Pat>, rest: Option<InStore<'p, fair_syntax::Rest>>) {
        for pat in items {
            self.walk.pat(pat, self.scope);
        }
        if let Some(rest) = rest {
            rest.fold(self);
        }
    }

    fn tuple(&mut self, items: Each<'p, Pat>) {
        for pat in items {
            self.walk.pat(pat, self.scope);
        }
    }
}

impl<'p> FieldPatFold<'p> for PatParts<'_, '_, 'p> {
    type Out = ();

    fn field_is(&mut self, pat: Node<'p, Pat>) {
        self.walk.pat(pat, self.scope);
    }

    // The name it binds is the member `named` left for the stage that
    // knows types.
    fn field_bound(&mut self, _: Node<'p, Name>) {}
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
        self.walk.expr(value, self.scope);
    }

    fn hole(&mut self, hole: InStore<'p, ValueHole>) {
        if let Some(bound) = hole.bound() {
            bound.fold(self);
        }
        if let Some(interim) = hole.interim() {
            self.walk.expr(interim, self.scope);
        }
    }

    fn free_among(&mut self, set: Node<'p, Expr>, refine: Option<Node<'p, Expr>>) {
        self.walk.expr(set, self.scope);
        if let Some(refine) = refine {
            self.walk.expr(refine, self.scope);
        }
    }

    fn free_extreme(&mut self, keyed: InStore<'p, ExtremeBy>) {
        (self.walk).keyed(keyed.over(), keyed.keys(), self.scope);
    }

    fn cases(&mut self, cases: ReadLines<'p, Case>) {
        for case in cases.filter_map(Result::ok) {
            self.walk.case(case, self.scope);
        }
    }

    fn unbound(&mut self) {}

    fn frame(&mut self, frame: InStore<'p, AnswerFrame>) {
        self.walk.frame(frame, self.scope);
    }
}

impl<'p> HoleBoundFold<'p> for DefParts<'_, '_, 'p> {
    type Out = ();

    fn among(&mut self, set: Node<'p, Expr>) {
        self.walk.expr(set, self.scope);
    }

    fn where_(&mut self, pred: Node<'p, Expr>) {
        self.walk.expr(pred, self.scope);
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
        walk.head(node, symbol.symbol());
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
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
        let symbol = record.symbol();
        let head = walk.head(node, symbol);
        let types = walk.type_params(
            head.map(InStore::<RecordHead>::params),
            Generic::Record(record),
            env.scope,
        );
        let inner = walk.scopes.under(symbol, types);
        let mut slots = Vec::new();
        let recording = Recording {
            owner: FieldOwner::Record(record),
            opaque: head.is_some_and(InStore::<RecordHead>::is_opaque),
            slots: &mut slots,
        };
        let mut under = LinesUnder::new(walk, recording, types, Holder::Decl(symbol));
        for slot in head.into_iter().flat_map(|head| head.slots().slots()) {
            slot.fold(&mut under);
        }
        let found = match node.head() {
            Ok(head) => Ok((slots, head.slots().has_etc())),
            Err(failed) => Err(failed.clone()),
        };
        walk.work.records.insert(record, found);
        if let Some(invariant) = head.and_then(InStore::invariant) {
            walk.expr(invariant, inner);
        }
        walk.type_lines(node.under(), Provider::Record(record), types, inner);
    }
}

impl DeclForm for EnumDecl {
    type Is = EnumId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, of: EnumId, env: LineEnv) {
        let symbol = of.symbol();
        let head = node.head();
        if let Err(failed) = head {
            walk.symbols.set_broken(symbol, failed.clone());
        }
        let types = walk.type_params(
            head.ok().map(InStore::<EnumHead>::params),
            Generic::Enum(of),
            env.scope,
        );
        let inner = walk.scopes.under(symbol, types);
        for variant in node.variants() {
            walk.variant(variant, VariantOwner::Enum(of), types);
        }
        walk.work
            .enums
            .push((of, head.map(|_| ()).map_err(Clone::clone)));
        let mut under = LinesUnder::new(walk, (of, types), inner, Holder::Decl(symbol));
        for line in node.under() {
            line.fold(&mut under);
        }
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
        let of = env.owner;
        if let Some(head) = walk.head(node, symbol.symbol()) {
            let names: Vec<_> = head.of().collect();
            let at = names
                .first()
                .map_or_else(|| Span::point(walk.file, 0), |first| walk.span(*first));
            walk.work.subsets.push((symbol, of, names, at));
        }
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
    }
}

impl DeclForm for AliasDecl {
    type Is = AliasId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, alias: AliasId, env: LineEnv) {
        let symbol = alias.symbol();
        let head = walk.head(node, symbol);
        let of = head.and_then(InStore::<AliasHead>::of);
        let types = walk.type_params(
            of.map(InStore::<AliasOf>::params),
            Generic::Alias(alias),
            env.scope,
        );
        walk.scopes.set_inside(symbol, types);
        if let (Some(name), Some(of)) = (node.name(), of) {
            let at = walk.span(name);
            let paths = walk.type_of(of.ty(), types);
            walk.work.aliases.push(AliasWork {
                alias: symbol,
                paths,
                at,
            });
        }
        walk.type_lines(node.under(), Provider::Alias(alias), types, types);
    }
}

impl DeclForm for UnitDecl {
    type Is = UnitId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, symbol: UnitId, env: LineEnv) {
        let head = walk.head(node, symbol.symbol());
        let of = head.and_then(InStore::quantity);
        walk.unit(of.map(|(_, unit)| unit), env.scope);
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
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
        if let Some(head) = walk.head(node, symbol.symbol()) {
            walk.ty(head.ty(), env.scope);
            walk.bound(head.is(), env.scope);
        }
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
    }
}

impl DeclForm for VarDecl {
    type Is = VarId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, symbol: VarId, env: LineEnv) {
        if let Some(head) = walk.head(node, symbol.symbol()) {
            walk.ty(head.ty(), env.scope);
        }
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
    }
}

impl DeclForm for FnDecl {
    type Is = FnId;

    fn inside<'p>(node: Node<'p, Self>, walk: &mut FileWalk<'_, 'p>, function: FnId, env: LineEnv) {
        let symbol = function.symbol();
        let sig = walk.head(node, symbol);
        let inner = walk.signature(sig, Routine::Fn(function), env);
        node.define(&mut DefParts {
            walk: &mut *walk,
            scope: inner,
        });
        walk.stated(node.under(), Routine::Fn(function), inner);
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
        let symbol = effect.symbol();
        let head = walk.head(node, symbol);
        let inner = walk.signature(head.map(InStore::sig), Routine::Effect(effect), env);
        if let Some(head) = head {
            // What it reads and writes are places, which the stage that types them resolves.
            for place in head.reads().chain(head.writes()) {
                walk.left(place, inner);
            }
            if let Some(undo) = head.undo() {
                walk.refer(
                    undo,
                    inner,
                    Wants::Kind(SymbolKind::Effect),
                    PathLookup::Plain,
                );
            }
            walk.calls(head.calls(), inner, false);
        }
        walk.stated(node.under(), Routine::Effect(effect), inner);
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
        let symbol = machine.symbol();
        let head = walk.head(node, symbol);
        // A machine `of` a component reads the component's nodes from where it stands.
        let link = head
            .and_then(InStore::owner)
            .map(|owner| Linking::new(walk.scopes, walk.file, PathAt::of(owner), env.scope));
        let outer = link.as_ref().map_or(env.scope, |link| link.scope.scope());
        // Its lines read the fields of the instance it runs over bare.
        let pending = InstanceLink::pending(Awaits::machine(machine));
        let around = walk.scopes.unlinked(outer, pending);
        let inner = walk.scopes.under(symbol, around.scope());
        walk.work.sign.machines.insert(machine, around);
        let mut under = LinesUnder::new(&mut *walk, machine, inner, Holder::Decl(symbol));
        for line in node.under() {
            line.fold(&mut under);
        }
        let Some(head) = head else { return };
        if let Some(on) = head.on() {
            let last = on.last();
            let at = walk.files.span(last);
            walk.type_scopes
                .settle(last, crate::scope::TypeScope(env.scope), at);
            let refer = Refer {
                file: walk.file,
                path: PathAt::of(on),
                scope: env.scope,
                wants: AnyPlace::of(Wants::Type),
                how: PathLookup::Plain,
            };
            walk.work.types.push(TypePaths::of(
                Some(TypePath {
                    refer,
                    args: Vec::new(),
                }),
                Vec::new(),
            ));
        }
        if let Some(each) = head.each() {
            let named = each.name();
            let at = named.place();
            let _: EachId = walk.declare(named.name(), named, at, machine);
        }
        // Its states are values of the enum it runs over, which the stage
        // that reads its line knows.
        for state in std::iter::once(head.initial()).chain(head.terminal()) {
            walk.later(state, inner);
        }
        // The state reads the member, and not the instance it names.
        let over = if head.each().is_some() {
            walk.scopes.alloc(Some(outer), Names::of(symbol))
        } else {
            outer
        };
        walk.work.machines.push(MachineWork {
            file: walk.file,
            outer,
            link,
            over: (PathAt::of(head.over()), over),
            each: head.each().map(|each| PathAt::of(each.of())),
        });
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
        let symbol = rule.symbol();
        let head = walk.head(node, symbol);
        // A rule `for` a machine reads in the machine's scope.
        let scope = match head.and_then(InStore::<RuleHead>::of) {
            Some(of) => {
                walk.symbols.set_rule_for(rule, of.last());
                let linking = Linking::new(walk.scopes, walk.file, PathAt::of(of), env.scope);
                let inner = linking.scope.scope();
                walk.work.rules.push(linking);
                inner
            }
            None => env.scope,
        };
        walk.scopes.set_inside(symbol, scope);
        if let Some(head) = head {
            walk.work.bys.extend(head.by());
            // Each event pattern of the occasion reads in the rule's scope,
            // as a transition's `on` does, and stands in the construction
            // it is written as; what it binds, the rule's conditions and its
            // claim read.
            let pats: Vec<(Node<'_, Expr>, Node<'_, Pat>)> = (head.when().into_iter())
                .flat_map(Node::conjuncts)
                .flat_map(Node::disjuncts)
                .filter_map(|written| Some((written, written.event_pattern()?)))
                .collect();
            for (written, pat) in &pats {
                let around = walk.within.replace(written.at());
                walk.pat(*pat, scope);
                walk.within = around;
            }
            let bound = pats.into_iter().flat_map(|(_, pat)| pat.binds()).collect();
            let inner = walk.locals(scope, bound);
            if let Some(when) = head.when() {
                walk.expr(when, inner);
            }
            walk.expr(head.then(), inner);
        }
        walk.parts(node.under(), Holder::Decl(symbol), scope);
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
        let symbol = interface.symbol();
        let head = walk.head(node, symbol);
        let types = walk.type_params(
            head.map(InStore::<InterfaceHead>::params),
            Generic::Interface(interface),
            env.scope,
        );
        let inner = walk.scopes.under(symbol, types);
        let mut slots = Vec::new();
        let interfacing = Interfacing {
            of: interface,
            outer: types,
            slots: &mut slots,
        };
        let mut under = LinesUnder::new(&mut *walk, interfacing, inner, Holder::Decl(symbol));
        for line in node.under() {
            line.fold(&mut under);
        }
        let found = match node.head() {
            Ok(_) => Ok((slots, false)),
            Err(failed) => Err(failed.clone()),
        };
        walk.work.interfaces.insert(interface, found);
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
        let symbol = op.symbol();
        if let Some(head) = walk.head(node, symbol) {
            for input in head.inputs() {
                walk.ty(input.ty(), env.scope);
                if let Some(name) = input.name() {
                    walk.put(name, Occurrence::Settled(Named::Form));
                }
            }
            if let Some(result) = head.result() {
                let gives = result.gives();
                if let Some(ty) = gives.ty() {
                    walk.ty(ty, env.scope);
                }
                for variant in gives.variants() {
                    walk.variant(variant, VariantOwner::Op(op), env.scope);
                }
            }
            // What it reads and writes names its own form's locals, which signing reads.
            for path in head.reads().into_iter().chain(head.writes()) {
                walk.path_later(path, env.scope);
            }
        }
        walk.parts(node.under(), Holder::Decl(symbol), env.scope);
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
        let symbol = method.symbol();
        let head = walk.head(node, symbol);
        let types = walk.type_params(
            head.map(InStore::<MethodHead>::types),
            Generic::Method(method),
            env.scope,
        );
        let inner = walk.scopes.under(symbol, types);
        if let Some(head) = head {
            for param in head.params() {
                let named = param.name();
                let ty = param.ty().map(|ty| ty.place().slot);
                let at = TypedAt {
                    name: named.place(),
                    ty,
                };
                // The receiver is the one parameter a word names: `self`, with no type.
                let receives = |word: &FormLocal| ty.is_none() && *word == FormLocal::SelfValue;
                let word = FormLocal::keeps(named.name(), SymbolKind::Param);
                let _: ParamId = walk.declare_beside(
                    named.name(),
                    named,
                    at,
                    Routine::Method(method),
                    word.filter(|word| !receives(word)),
                );
                if let Some(ty) = param.ty() {
                    walk.ty(ty, types);
                }
            }
            if let Some(result) = head.result() {
                walk.ty(result, types);
            }
        }
        node.define(&mut DefParts {
            walk: &mut *walk,
            scope: inner,
        });
        walk.stated(node.under(), Routine::Method(method), inner);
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
        let symbol = component.symbol();
        walk.head(node, symbol);
        let inner = walk.scopes.under(symbol, env.scope);
        let mut under = LinesUnder::new(walk, component, inner, Holder::Decl(symbol));
        for line in node.under() {
            line.fold(&mut under);
        }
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
        if let Some(head) = walk.head(node, symbol.symbol()) {
            walk.refer(head.record(), env.scope, Wants::Record, PathLookup::Plain);
            walk.items(head.items(), env.scope);
        }
        walk.parts(node.under(), Holder::Decl(symbol.symbol()), env.scope);
    }
}
