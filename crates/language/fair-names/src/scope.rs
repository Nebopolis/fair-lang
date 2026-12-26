//! Scopes, and the one resolver. A scope names what stands under one
//! symbol, or what a file imports, and links to the scope around it.
//! Every lookup of a name goes through [`NameTables`], and what each name
//! written is has one state, stored once per layer over a lower layer's open
//! fact only, in [`Occurrences`].
//!
//! The rules of a name: one namespace, and the nearest declaration of a
//! name is what the name means, whatever its kind. A variant is no name
//! of a scope: it is read of its enum. A type parameter is a name only
//! inside its declaration. The word written against a number is looked
//! up among units only. A member read through the type of a value is
//! the stage's that knows types, so it is left for that stage here.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use crate::codes::{CheckCode, NamesCode};
use fair_base::{Cited, CitedText, Name};
use fair_lang_base::{Arena, Diagnosed, FileId, Reported, Span, error_code};
use fair_lang_derive::Layers;
use fair_syntax::Slot;

use crate::layer::NameTables;
use crate::path_at::PathAt;
use crate::symbols::forms::{FormLocal, TypeForm};
use crate::symbols::found_in::Members;
use crate::symbols::{
    Above, Column, ComponentId, EnumId, Group, MachineId, MayBeRecord, MethodId, ModuleId, ParamId,
    RecordId, Routine, Sym, SymView, SymbolKind, Symbols, UnitId, VariantId,
};
use fair_core_ids::{LayerEntries, Layered, Mints, Owns, Settled, Settles, StageId};

pub(crate) mod brought;
pub mod missing;
pub mod occurs;
use brought::Import;
use missing::{Miss, WordUse};
use occurs::Occurrence;

/// The id of a scope.
pub type ScopeId = StageId<Scopes, Scope>;

/// The names a scope gives. Its cases are private to names.
#[derive(Clone, Debug, Diagnosed)]
pub struct Names(NamesKind);

/// The cases of [`Names`].
#[derive(Clone, Debug, Diagnosed)]
enum NamesKind {
    /// What is declared under a symbol: a folder's nodes, a component's,
    /// a record's fields, a function's parameters. An enum's variants and
    /// a declaration's type parameters are not among them.
    Of(Sym),
    /// Names bound one by one: a file's imports, a node's type parameters.
    Bound(BTreeMap<Name, Import>),
    /// The nodes of the component a machine is `of`, read from where the
    /// scope around stands.
    Component(Link<ComponentId>),
    /// The names of a machine's scope and of those around it, before the
    /// names around this one: a rule written `for` a machine reads in
    /// the machine's scope.
    In(Link<MachineId>),
    /// The fields of the one instance some machines run over.
    Instance(InstanceState),
    /// The names a binder, a pattern or an `is` test binds to locals,
    /// which elaboration gives their values: a name among them names no
    /// declaration.
    Locals(BTreeSet<Name>),
}

impl Names {
    /// What is declared under `owner`.
    pub(crate) const fn of(owner: Sym) -> Names {
        Names(NamesKind::Of(owner))
    }

    /// The names bound one by one: `bound`.
    pub(crate) const fn bound(bound: BTreeMap<Name, Import>) -> Names {
        Names(NamesKind::Bound(bound))
    }

    /// The names an expression binds to locals.
    pub(crate) const fn locals(bound: BTreeSet<Name>) -> Names {
        Names(NamesKind::Locals(bound))
    }

    /// The symbol whose members the scope gives, where it gives one's.
    pub(crate) fn owner(&self) -> Option<Sym> {
        match &self.0 {
            NamesKind::Of(owner) => Some(*owner),
            NamesKind::Component(Link::Linked(component)) => Some(component.symbol()),
            NamesKind::Instance(InstanceState::Linked(Instance::Record(record))) => {
                Some(record.symbol())
            }
            NamesKind::Component(Link::Pending(()) | Link::Failed(_))
            | NamesKind::Bound(_)
            | NamesKind::In(_)
            | NamesKind::Instance(_)
            | NamesKind::Locals(_) => None,
        }
    }

    /// What the scope gives by `name`, where it is a `G`: the member of
    /// that name of the symbol whose members it gives, or what it binds by
    /// the name. A field of an instance whose type is not read, and what a
    /// link not made would give, are not among them.
    ///
    /// # Errors
    /// Its link failed: what it would give is not known, so every name
    /// looked up through it rests on the link's error. A failed instance
    /// gives no field, and [`Finder::head`] rests a name no scope gives on it.
    pub(crate) fn gives<G: Group>(
        &self,
        tables: &NameTables,
        name: &Name,
    ) -> Option<Result<G, &Reported>> {
        let given = match &self.0 {
            NamesKind::Component(Link::Failed(why)) | NamesKind::In(Link::Failed(why)) => {
                return Some(Err(why));
            }
            NamesKind::Bound(bound) => bound.get(name).map(|import| import.symbol()),
            NamesKind::Locals(_) => None,
            NamesKind::Of(_)
            | NamesKind::Component(Link::Pending(()) | Link::Linked(_))
            | NamesKind::In(Link::Pending(()) | Link::Linked(_))
            | NamesKind::Instance(InstanceState::Pending(_) | InstanceState::Linked(_)) => {
                Finder(tables).inside(self.owner()?, name)
            }
        };
        given.and_then(G::of).map(Ok)
    }

    /// Every `V` the scope gives, in the order of their names: the first
    /// of each name declared under the symbol whose members it gives, or
    /// what it binds.
    fn each<'a, V: Column>(&'a self, symbols: &'a Symbols) -> impl Iterator<Item = V> + 'a {
        let under = self.owner().and_then(V::Owner::owning);
        let declared = under
            .into_iter()
            .flat_map(|under| symbols.by_name::<V>(under));
        let bound = match &self.0 {
            NamesKind::Bound(bound) => {
                Some(bound.values().filter_map(|import| V::of(import.symbol())))
            }
            NamesKind::Of(_)
            | NamesKind::Component(_)
            | NamesKind::In(_)
            | NamesKind::Instance(_)
            | NamesKind::Locals(_) => None,
        };
        declared.chain(bound.into_iter().flatten())
    }
}

/// A scope's link to what gives its names, which one step makes once.
/// What a link not made yet waits on is `W`. The stage that makes the
/// link writes one.
#[derive(Clone, Debug, Diagnosed)]
pub enum Link<T, W = ()> {
    /// Not made: what it links rests on what a later stage reads. It
    /// gives no name, unless what it waits on says otherwise.
    Pending(W),
    /// Made, to what it links.
    Linked(T),
    /// What it links names nothing, with the error that says why. A name
    /// read through it rests on that error.
    Failed(Reported),
}

/// What a scope whose names a later step gives is linked to, and the
/// names the link gives.
pub trait Linkable: Sized {
    /// The names of a scope with this link.
    fn names(self) -> Names;
}

impl Linkable for Link<ComponentId> {
    fn names(self) -> Names {
        Names(NamesKind::Component(self))
    }
}

impl Linkable for Link<MachineId> {
    fn names(self) -> Names {
        Names(NamesKind::In(self))
    }
}

/// A machine's instance scope's link: not made yet, or made to what the
/// machine's names read, an error included.
#[derive(Clone, Debug, Diagnosed)]
pub struct InstanceLink(InstanceState);

/// What an instance scope's link is.
#[derive(Clone, Debug, Diagnosed)]
enum InstanceState {
    /// Not made: what it links rests on what a later stage reads. It
    /// gives no name, unless what it waits on says otherwise.
    Pending(Awaits),
    /// Made, to what its names read.
    Linked(Instance),
}

impl InstanceLink {
    /// The link not made yet, which waits on `awaits`.
    pub(crate) const fn pending(awaits: Awaits) -> InstanceLink {
        InstanceLink(InstanceState::Pending(awaits))
    }
}

/// The link made, to `instance`.
impl From<Instance> for InstanceLink {
    fn from(instance: Instance) -> InstanceLink {
        InstanceLink(InstanceState::Linked(instance))
    }
}

impl Linkable for InstanceLink {
    fn names(self) -> Names {
        Names(NamesKind::Instance(self.0))
    }
}

/// A file's imports, which its `use` lines bind once each is read.
#[derive(Debug, Default)]
pub(crate) struct FileImports(pub(crate) BTreeMap<Name, Import>);

impl Linkable for FileImports {
    fn names(self) -> Names {
        Names::bound(self.0)
    }
}

/// A scope whose link is not made, held by the one step that makes it,
/// of its own stage or a later one. Making the link takes it, so a link
/// is made once.
#[derive(Debug, Diagnosed)]
#[must_use]
pub struct Unlinked<T> {
    scope: ScopeId,
    to: PhantomData<T>,
}

/// That a scope's link is made: only [`Unlinked::link`] gives one, so a
/// step that gives one has made its link on every way out.
pub struct Linked(());

impl<T> Unlinked<T> {
    /// The scope.
    pub(crate) const fn scope(&self) -> ScopeId {
        self.scope
    }
}

impl<T: Linkable> Unlinked<T> {
    /// Makes the link `link` of the scope in the own layer of `scopes`:
    /// in the scope where the layer holds it, and else over the layer
    /// under it that does.
    pub(crate) fn link(self, scopes: &mut Scopes, link: T) -> Linked {
        let (own, names) = (scopes.0.own_mut(), link.names());
        let id = self.scope.id(crate::NamesMint::TOKEN);
        if own.list.holds(id) {
            own.list.get_mut(id).names = names;
        } else {
            own.links.insert(self.scope, names);
        }
        Linked(())
    }
}

/// What the instance scope of a machine, an effect or a function waits
/// on before its link is made.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct Awaits(AwaitsKind);

/// The cases of an [`Awaits`].
#[derive(Clone, Copy, Debug, Diagnosed)]
enum AwaitsKind {
    /// The type of the state of this machine, which says what fields its
    /// instance has. A name looked up through the scope is left for the
    /// stage that reads types.
    Machine(MachineId),
    /// The machines that reach this effect or function, which its
    /// expressions read the instance of before the names around it. It
    /// gives no name, so the declaration's own line, read before the
    /// stage that elaborates knows those machines, does not see them.
    Doers(Routine),
}

impl Awaits {
    /// The state of the machine `of`, which says what fields its instance has.
    pub(crate) const fn machine(of: MachineId) -> Awaits {
        Awaits(AwaitsKind::Machine(of))
    }

    /// The machines that reach the effect or function `of`.
    pub(crate) const fn doers(of: Routine) -> Awaits {
        Awaits(AwaitsKind::Doers(of))
    }
}

/// The instance whose fields a scope gives. The stage that links the
/// scope writes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Instance {
    /// A value of a record, whose fields it gives.
    Record(RecordId),
    /// No value of a record: it gives no name.
    Unheld,
    /// One that is not one: the machines that reach an effect or a
    /// function run over instances of different types. A name that is a
    /// field of any of them is an error, and it gives no other name.
    Mixed(Mixed),
    /// The machines that reach it run over an instance that rests on an
    /// error: every name read of it rests on that error.
    Failed(Reported),
}

/// The instances of different types that the machines reaching an
/// effect or a function run over. Only the stage that elaborates makes
/// one, with the error a bare name read of them is.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Mixed {
    /// The record of each instance that is one.
    records: Box<[RecordId]>,
    /// Where the error stands, and what it says.
    at: Span,
    what: CitedText<Cited>,
}

impl Instance {
    /// What a routine reached by machines whose instances hold no type
    /// reads of its instance, from what each machine's names read: the
    /// first error one rests on, else none.
    #[must_use]
    pub fn untyped(reads: impl IntoIterator<Item = Instance>) -> Instance {
        let failed = |one: Instance| {
            if let Instance::Failed(_) = one {
                Some(one)
            } else {
                None
            }
        };
        reads
            .into_iter()
            .find_map(failed)
            .unwrap_or(Instance::Unheld)
    }
}

impl Mixed {
    /// The instances whose records are `records`, with where the error of a
    /// bare name read of them stands, and what it says.
    #[must_use]
    pub fn new(records: Box<[RecordId]>, at: Span, what: CitedText<Cited>) -> Mixed {
        Mixed { records, at, what }
    }

    /// The error a name that is a field of one of the instances is.
    fn error(&self) -> Reported {
        let what = self.what.clone().into();
        Reported::new(error_code!(NamesCode::Instances), self.at, what)
    }
}

/// One scope. It is never copied: an inner scope links to the one around it.
#[derive(Clone, Debug, Diagnosed)]
pub struct Scope {
    parent: Option<ScopeId>,
    names: Names,
}

/// Every scope of std and of a design. A design's layers go on from std's.
#[derive(Clone, Debug, Diagnosed, Layers)]
#[layers(on)]
pub struct Scopes(Layered<ScopeTable>);

/// A scope settled once for a written type expression.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct TypeScope(pub(crate) ScopeId);

impl Settles for TypeScope {
    fn twice(&self, _later: Self, _at: Span) -> Self {
        // Keep the first scope settled for this written type expression.
        *self
    }
}

/// The scopes one layer makes.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct ScopeTable {
    list: Arena<Scope>,
    inside: BTreeMap<Sym, ScopeId>,
    files: BTreeMap<FileId, ScopeId>,
    /// The folders that import each other, each cycle once.
    cycles: Vec<Reported>,
    /// The names a later stage gives each scope of a layer under it
    /// whose link it makes.
    links: BTreeMap<ScopeId, Names>,
}

impl LayerEntries for ScopeTable {
    fn after(below: &ScopeTable) -> ScopeTable {
        ScopeTable {
            list: Arena::after(below.list.next()),
            ..ScopeTable::default()
        }
    }
}

impl Owns<ScopeId> for ScopeTable {
    fn holds(&self, id: ScopeId) -> bool {
        self.list.holds(id.id(crate::NamesMint::TOKEN))
    }
}

/// Only `fair-names` holds [`crate::NamesMint`] to mint or unwrap scope ids.
impl Mints<Scope> for Scopes {
    type Mint = crate::NamesMint;
}

impl Scopes {
    /// The scope `id` names, of any layer.
    ///
    /// # Panics
    /// `id` came from the scopes of another design that held more.
    fn get(&self, id: ScopeId) -> &Scope {
        self.0.holding(id).list.get(id.id(crate::NamesMint::TOKEN))
    }

    /// The scopes from `scope` out through those around each, with each
    /// one's own names.
    fn around(&self, scope: ScopeId) -> impl Iterator<Item = (ScopeId, &Names)> {
        let ids = std::iter::successors(Some(scope), |id| self.get(*id).parent);
        ids.map(|id| (id, &self.get(id).names))
    }

    /// Whether a scope from `scope` outward binds `name` as a local, which
    /// names no declaration.
    pub(crate) fn binds_local(&self, scope: ScopeId, name: &Name) -> bool {
        let local =
            |names: &Names| matches!(&names.0, NamesKind::Locals(bound) if bound.contains(name));
        self.outward(scope).any(local)
    }

    /// The names a name written in `scope` is looked up in, nearest
    /// first: each scope from `scope` outward, and where one reads in a
    /// scope it is linked to, that scope and those around it before the
    /// ones around it.
    pub(crate) fn outward(&self, scope: ScopeId) -> impl Iterator<Item = &Names> {
        let mut open = vec![scope];
        std::iter::from_fn(move || {
            let id = open.pop()?;
            open.extend(self.get(id).parent);
            let names = self.names_in(id);
            if let NamesKind::In(Link::Linked(machine)) = &names.0 {
                open.extend(self.inside(*machine));
            }
            Some(names)
        })
    }

    /// The nearest declaration of the group `G` whose members a scope
    /// from `scope` outward gives: the folder of a line,
    /// the component a machine is of or stands in, or the machine, the
    /// function or the effect whose expression it is.
    #[must_use]
    pub fn enclosing<G: Group>(&self, scope: ScopeId) -> Option<G> {
        // A rule written `for` a machine stands in the machine.
        let owner = |names: &Names| match &names.0 {
            NamesKind::In(Link::Linked(machine)) => Some(machine.symbol()),
            NamesKind::Of(_)
            | NamesKind::Bound(_)
            | NamesKind::Component(_)
            | NamesKind::In(Link::Pending(()) | Link::Failed(_))
            | NamesKind::Instance(_)
            | NamesKind::Locals(_) => names.owner(),
        };
        self.around(scope)
            .find_map(|(id, _)| G::of(owner(self.names_in(id))?))
    }

    /// What the scope `id` gives by name: what the nearest layer that
    /// links it gives, or what it was made with.
    #[must_use]
    pub(crate) fn names_in(&self, id: ScopeId) -> &Names {
        let linked = self.0.layers().find_map(|layer| layer.links.get(&id));
        linked.unwrap_or_else(|| &self.get(id).names)
    }

    /// The scope the lines of `file` that stand under no other read in.
    #[must_use]
    pub fn of_file(&self, file: FileId) -> Option<ScopeId> {
        self.0
            .layers()
            .find_map(|layer| layer.files.get(&file))
            .copied()
    }

    /// The scope the names of the declaration `of` read in: the lines
    /// under it, and the expressions of its own line. A machine's is
    /// where its states, its guards and its rules read, and an alias's
    /// is where its type parameters are names.
    #[must_use]
    pub fn inside(&self, of: impl Into<Sym>) -> Option<ScopeId> {
        let of = of.into();
        self.0
            .layers()
            .find_map(|layer| layer.inside.get(&of))
            .copied()
    }

    /// A new scope in `parent` that gives `names`.
    pub(crate) fn alloc(&mut self, parent: Option<ScopeId>, names: Names) -> ScopeId {
        StageId::mint(
            crate::NamesMint::TOKEN,
            &mut self.0.own_mut().list,
            Scope { parent, names },
        )
    }

    /// A scope inside `around` with the link `pending`, whose link the
    /// holder makes once.
    pub(crate) fn unlinked<T: Linkable>(&mut self, around: ScopeId, pending: T) -> Unlinked<T> {
        let scope = self.alloc(Some(around), pending.names());
        Unlinked {
            scope,
            to: PhantomData,
        }
    }

    /// The scope of what is declared under `of`, inside `parent`.
    pub(crate) fn under(&mut self, of: Sym, parent: ScopeId) -> ScopeId {
        let id = self.alloc(Some(parent), Names::of(of));
        self.0.own_mut().inside.insert(of, id);
        id
    }

    /// Says that the names of `of` read in `scope`.
    pub(crate) fn set_inside(&mut self, of: Sym, scope: ScopeId) {
        self.0.own_mut().inside.insert(of, scope);
    }

    /// Says that the names written in `file` read in `scope`.
    pub(crate) fn set_file(&mut self, file: FileId, scope: ScopeId) {
        self.0.own_mut().files.insert(file, scope);
    }

    /// Keeps `why`, the error of folders that import each other.
    pub(crate) fn cycle(&mut self, why: Reported) {
        self.0.own_mut().cycles.push(why);
    }
}

/// What a place takes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Wants {
    /// Any node.
    Any,
    /// A node of this one kind.
    Kind(SymbolKind),
    /// A node of a kind that names a type.
    Type,
    /// A node of a kind that may name a record.
    Record,
}

impl Wants {
    /// Whether `found` is a symbol the place takes.
    #[must_use]
    pub(crate) fn admits(self, found: Sym) -> bool {
        match self {
            Wants::Any => true,
            Wants::Kind(one) => one == found.kind(),
            Wants::Type => TypeForm::of(found).is_some(),
            Wants::Record => MayBeRecord::of(found).is_some(),
        }
    }

    /// What it takes, as a message says it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Wants::Any => "a node",
            Wants::Kind(one) => one.one(),
            Wants::Type => "a type",
            Wants::Record => "a record",
        }
    }
}

/// What a place takes, and what a symbol it takes is to it.
pub trait PlaceTakes: Copy {
    /// A symbol the place takes.
    type Is: Copy + Into<Sym>;

    /// `found`, as the place takes it.
    ///
    /// # Errors
    /// The place does not take a symbol of its kind.
    fn take(self, found: Sym) -> Result<Self::Is, Miss>;
}

/// A place that takes the symbols `wants` says, as symbols of any kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct AnyPlace {
    wants: Wants,
    takes: PhantomData<Sym>,
}

impl AnyPlace {
    /// The place that takes what `wants` says.
    #[must_use]
    pub const fn of(wants: Wants) -> AnyPlace {
        AnyPlace {
            wants,
            takes: PhantomData,
        }
    }
}

impl PlaceTakes for AnyPlace {
    type Is = Sym;

    fn take(self, found: Sym) -> Result<Sym, Miss> {
        if self.wants.admits(found) {
            Ok(found)
        } else {
            Err(Miss::NotA {
                found,
                wants: self.wants,
            })
        }
    }
}

/// A place that takes only a `G`: a symbol it takes is a `G`.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub struct Only<G>(PhantomData<fn(Sym) -> G>);

impl<G> Default for Only<G> {
    fn default() -> Only<G> {
        Only(PhantomData)
    }
}

impl<G: SymView> PlaceTakes for Only<G> {
    type Is = G;

    fn take(self, found: Sym) -> Result<G, Miss> {
        let wants = Wants::Kind(G::VALUE);
        G::of(found).ok_or(Miss::NotA { found, wants })
    }
}

/// What each name and member written is, by its node: the one record of
/// it, which every later stage and tool reads. Declaring gives each node
/// its state, and a later stage's layer gives a name left for it its
/// answer. Each node is written once per layer, over a lower layer's open
/// fact only. Any other second write is a fault the table keeps and shows
/// (`Occurrence`'s `Settles::twice`).
pub(crate) type Occurrences = Settled<Occurrence>;

/// A name a layer under left for a later stage is open to its answer.
impl Settles for Occurrence {
    fn open(&self) -> bool {
        matches!(self, Occurrence::Later(_) | Occurrence::OfValue)
    }

    /// Any second settle stores a fault the table keeps and shows ("the
    /// checker gave this name two states").
    fn twice(&self, _later: Self, at: Span) -> Self {
        let what = "the checker gave this name two states";
        let code = error_code!(NamesCode::Internal);
        Occurrence::Settled(Named::Fault(Reported::new(code, at, what.into())))
    }
}

/// Who asks for a name. Its cases are private: a reader builds one by
/// [`Asker::from`] or [`Asker::selector`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asker(AskerKind);

/// The cases of an [`Asker`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AskerKind {
    /// A line of this folder or module, which sees its own nodes and
    /// what other folders mark `pub`.
    From(Option<ModuleId>),
    /// A hold's or an accept's selector, which names any node.
    Selector,
}

impl Asker {
    /// A line of the folder or module `of`, or of the top: it sees its own
    /// nodes and what other folders mark `pub`.
    #[must_use]
    pub(crate) const fn from(of: Option<ModuleId>) -> Asker {
        Asker(AskerKind::From(of))
    }

    /// A hold's or an accept's selector, which names any node.
    #[must_use]
    pub const fn selector() -> Asker {
        Asker(AskerKind::Selector)
    }

    /// A line whose names read in `scope`.
    pub(crate) fn at(scopes: &Scopes, scope: ScopeId) -> Asker {
        Asker::from(scopes.enclosing::<ModuleId>(scope))
    }
}

/// What a lookup of a name gives: the symbol `T` it names, the miss `M`
/// that says why it names nothing, or that a later stage says. Every
/// lookup, of a scope, a path or a layout, gives one. A verdict its
/// readers act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution<T = Sym, M = Miss> {
    /// The symbol it names.
    Is(T),
    /// It names nothing, with why.
    Missed(M),
    /// What it names rests on a type: the stage that knows types says.
    Later,
}

impl<T, M> Resolution<T, M> {
    /// Why it names nothing, where it names nothing.
    pub(crate) fn why_missed(self) -> Option<M> {
        match self {
            Resolution::Missed(why) => Some(why),
            Resolution::Is(_) | Resolution::Later => None,
        }
    }

    /// The same outcome, with the symbol `to` gives.
    pub fn map<U>(self, to: impl FnOnce(T) -> U) -> Resolution<U, M> {
        match self {
            Resolution::Is(found) => Resolution::Is(to(found)),
            Resolution::Missed(miss) => Resolution::Missed(miss),
            Resolution::Later => Resolution::Later,
        }
    }

    /// The same outcome, with the miss `to` gives.
    pub fn missed_as<N>(self, to: impl FnOnce(M) -> N) -> Resolution<T, N> {
        match self {
            Resolution::Is(found) => Resolution::Is(found),
            Resolution::Missed(miss) => Resolution::Missed(to(miss)),
            Resolution::Later => Resolution::Later,
        }
    }

    /// The symbol it names or why it names none, where it says now: none
    /// where a later stage says.
    pub(crate) fn now(self) -> Option<Result<T, M>> {
        match self {
            Resolution::Is(found) => Some(Ok(found)),
            Resolution::Missed(miss) => Some(Err(miss)),
            Resolution::Later => None,
        }
    }
}

impl<T, M: Borrow<Reported>> Resolution<T, M> {
    /// The symbol it names, or the error its miss is shown as, or the error
    /// `later` gives where a later stage says.
    ///
    /// # Errors
    /// It names nothing.
    pub fn symbol_or(self, later: impl FnOnce() -> Reported) -> Result<T, Reported> {
        match self {
            Resolution::Is(found) => Ok(found),
            Resolution::Missed(miss) => Err(miss.borrow().clone()),
            Resolution::Later => Err(later()),
        }
    }
}

impl<T> Resolution<T, Miss> {
    /// The symbol it names, none for a miss of its own or where a later
    /// stage says.
    ///
    /// # Errors
    /// Its miss rests on an earlier error, which is that error.
    pub fn or_rests_on(self) -> Result<Option<T>, Reported> {
        match self {
            Resolution::Is(found) => Ok(Some(found)),
            Resolution::Missed(miss) => miss.rests_on().cloned().map_or(Ok(None), Err),
            Resolution::Later => Ok(None),
        }
    }
}

impl Resolution<Sym, Reported> {
    /// The state of a name written in `scope` that the lookup gives.
    #[must_use]
    pub(crate) fn occurrence(self, scope: ScopeId) -> Occurrence {
        self.settled()
            .map_or(Occurrence::Later(scope), Occurrence::Settled)
    }

    /// What the name is that the lookup gives, where it gives one now:
    /// none where a later stage says.
    #[must_use]
    pub fn settled(self) -> Option<Named> {
        match self {
            Resolution::Is(found) => Some(Named::Names(found)),
            Resolution::Missed(shown) => Some(Named::Missed(shown)),
            Resolution::Later => None,
        }
    }
}

/// A path resolved name by name, where a name that names nothing says
/// why as `M`, and the symbol the path names is a `G`.
#[derive(Clone, Debug)]
pub struct Steps<'p, M = Miss, G = Sym> {
    /// What the name after the settled ones is. Where it is not a symbol,
    /// the names after it are not reached.
    pub last: Resolution<G, M>,
    /// The path's names and slots, as the steps split them.
    pub split: Split<'p>,
}

/// What a lookup of `head.rest` reached: the symbol of each name before the
/// last one reached, in order, and what the name after them is.
struct Walked<M, G> {
    before: Vec<Sym>,
    last: Resolution<G, M>,
}

impl<'p, M, G> Walked<M, G> {
    /// The steps over `path`, the path the lookup was of.
    fn over(self, path: &'p PathAt) -> Steps<'p, M, G> {
        let reached = self.before.len();
        let settled = (self.before.iter().zip(path.each()))
            .map(|(found, (slot, _))| (slot, Named::Names(*found)))
            .collect();
        let tail = path.members();
        let ((last, written), members, after) = match reached.checked_sub(1) {
            None => (path.head(), &[][..], tail),
            Some(at) => {
                let (last, written) = tail
                    .get(at)
                    .map_or_else(|| path.head(), |(slot, name)| (*slot, name));
                let rest = tail.get(at..).unwrap_or_default();
                let after = rest.get(1..).unwrap_or_default();
                ((last, written), rest, after)
            }
        };
        let split = Split {
            settled,
            // The lookup stops at the last name of the path at most.
            last,
            written,
            base: self.before.last().copied(),
            members,
            after,
        };
        Steps {
            last: self.last,
            split,
        }
    }
}

/// A path's names and slots as its steps split them.
#[derive(Clone, Debug)]
pub struct Split<'s> {
    /// Each name before the last one reached, at its slot, settled as
    /// naming its symbol.
    pub settled: Vec<(Slot, Named)>,
    /// The slot of the last name reached.
    pub last: Slot,
    /// The last name reached as written.
    pub written: &'s Name,
    /// The symbol of the name before it; none where it is the head. Where
    /// the steps end left, the rest of the path is read of its value.
    pub base: Option<Sym>,
    /// The last name reached and each name after it, where `base` is some.
    members: &'s [(Slot, Name)],
    /// Each name after the last name reached, in order.
    after: &'s [(Slot, Name)],
}

impl<'s> Split<'s> {
    /// The last name reached and each name after it, each with its slot:
    /// where the steps end left on a value, the members read of that value.
    #[must_use]
    pub fn members(&self) -> &'s [(Slot, Name)] {
        self.members
    }

    /// Each slot after the last name reached, which the steps did not reach.
    pub(crate) fn after(&self) -> impl Iterator<Item = Slot> + '_ {
        self.after.iter().map(|(slot, _)| *slot)
    }

    /// What the last name reached, and each one after it, is while the steps
    /// leave it: read of the value `base` gives, or left in `scope`.
    pub(crate) fn left(&self, scope: ScopeId) -> Occurrence {
        if self.base.is_some() {
            Occurrence::OfValue
        } else {
            Occurrence::Later(scope)
        }
    }

    /// Each slot after the last name reached, resting on the error `why`
    /// that name is shown as.
    pub fn resting<'w>(&'w self, why: &'w Reported) -> impl Iterator<Item = (Slot, Named)> + 'w {
        self.after().map(|slot| (slot, Named::Missed(why.clone())))
    }
}

/// The resolver: what a name, and each member read of it, names from a
/// scope. No other code looks a name up.
impl NameTables {
    /// What the path `head.rest` names from `scope`, where the place it
    /// stands in takes a node of the kinds `wants` says.
    pub(crate) fn resolve(
        &self,
        scope: ScopeId,
        head: &Name,
        rest: &[&Name],
        wants: Wants,
    ) -> Resolution {
        let asker = Asker::at(&self.scopes, scope);
        Finder(self)
            .walk(scope, head, rest, asker, AnyPlace::of(wants))
            .last
    }

    /// The path `path` from `scope`, name by name.
    pub(crate) fn steps<'p>(&self, scope: ScopeId, path: &'p PathAt, wants: Wants) -> Steps<'p> {
        let asker = Asker::at(&self.scopes, scope);
        Finder(self).steps(scope, path, asker, AnyPlace::of(wants))
    }

    /// The path `path` from `scope` as a value that names a node reads it:
    /// it sees what is not marked `pub`, as a selector does.
    pub(crate) fn selected<'p>(&self, scope: ScopeId, path: &'p PathAt, wants: Wants) -> Steps<'p> {
        Finder(self).steps(scope, path, Asker::selector(), AnyPlace::of(wants))
    }

    /// The unit `name` names where it is written against a number in
    /// `scope`: the nearest unit of that name. Only a unit is looked up
    /// there, so a declaration of another kind is not in the way.
    pub(crate) fn unit(&self, scope: ScopeId, name: &Name) -> Resolution {
        let asker = Asker::at(&self.scopes, scope);
        Finder(self).unit(scope, name, asker)
    }
}

/// The steps of a lookup, which only [`NameTables`] and the stage that
/// declares take one by one.
pub(crate) struct Finder<'a>(pub(crate) &'a NameTables);

impl Finder<'_> {
    /// The path `path`, name by name, from `scope`, where the place it
    /// stands in takes what `takes` says.
    pub(crate) fn steps<'p, T: PlaceTakes>(
        &self,
        scope: ScopeId,
        path: &'p PathAt,
        asker: Asker,
        takes: T,
    ) -> Steps<'p, Miss, T::Is> {
        let rest: Vec<&Name> = path.names().skip(1).collect();
        self.walk(scope, path.head().1, &rest, asker, takes)
            .over(path)
    }

    /// The path `head.rest`, name by name, from `scope`.
    fn walk<T: PlaceTakes>(
        &self,
        scope: ScopeId,
        head: &Name,
        rest: &[&Name],
        asker: Asker,
        takes: T,
    ) -> Walked<Miss, T::Is> {
        let mut before = Vec::new();
        let mut last = self.head(scope, head, asker);
        for name in rest {
            let Resolution::Is(at) = last else {
                break;
            };
            before.push(at);
            last = self.member(at, name, asker);
        }
        let last = match last {
            Resolution::Is(found) => match self.0.symbols.sound(found) {
                Err(why) => Resolution::Missed(Miss::Broken(why.clone())),
                Ok(found) => takes
                    .take(found)
                    .map_or_else(Resolution::Missed, Resolution::Is),
            },
            Resolution::Missed(miss) => Resolution::Missed(miss),
            Resolution::Later => Resolution::Later,
        };
        Walked { before, last }
    }

    /// The error of the nearest failed instance on the walk from `scope`
    /// outward: a name no scope gives might have been one of its fields.
    fn failed_instance(&self, scope: ScopeId) -> Option<&Reported> {
        (self.0.scopes.outward(scope)).find_map(|names| {
            if let NamesKind::Instance(InstanceState::Linked(Instance::Failed(why))) = &names.0 {
                Some(why)
            } else {
                None
            }
        })
    }

    /// The first name of a path: the nearest scope around that gives it.
    /// One that no scope gives is the variant of that name of the one
    /// enum in scope that has it.
    fn head(&self, scope: ScopeId, name: &Name, asker: Asker) -> Resolution {
        let scoped = self.scoped(scope, name);
        if let Some(word) = FormLocal::reserved(name) {
            let by = WordUse::Reads;
            // An op's receiver is a parameter, and a declaration by the word is broken.
            let gives = |found: &Sym| {
                ParamId::of(*found).is_some() || self.0.symbols.broken(*found).is_some()
            };
            return match scoped {
                Some(Resolution::Is(found)) if gives(&found) => Resolution::Is(found),
                _ => Resolution::Missed(Miss::Word { word, by }),
            };
        }
        match scoped {
            Some(Resolution::Is(found)) => match self.visible(found, asker) {
                Ok(found) => Resolution::Is(found),
                Err(miss) => Resolution::Missed(miss),
            },
            Some(other @ (Resolution::Missed(_) | Resolution::Later)) => other,
            None => {
                let among = self.variants(scope, name, asker);
                match among[..] {
                    [] => Resolution::Missed(
                        self.failed_instance(scope)
                            .map_or(Miss::Unknown, |why| Miss::Broken(why.clone())),
                    ),
                    [one] => Resolution::Is(one.symbol()),
                    [..] => Resolution::Missed(Miss::Ambiguous { among }),
                }
            }
        }
    }

    /// What the nearest scope from `scope` outward that has `name` gives.
    fn scoped(&self, scope: ScopeId, name: &Name) -> Option<Resolution> {
        let scoped = |names: &Names| match &names.0 {
            NamesKind::Instance(InstanceState::Pending(Awaits(AwaitsKind::Machine(_)))) => {
                Some(Resolution::Later)
            }
            // A local names no declaration: elaboration gives it its value.
            NamesKind::Locals(bound) => bound
                .contains(name)
                .then_some(Resolution::Missed(Miss::Unknown)),
            NamesKind::Instance(InstanceState::Linked(Instance::Mixed(mixed))) => {
                let field = |record: &RecordId| self.inside(record.symbol(), name).is_some();
                let read = mixed.records.iter().any(field);
                read.then(|| Resolution::Missed(Miss::Broken(mixed.error())))
            }
            NamesKind::Of(_)
            | NamesKind::Bound(_)
            | NamesKind::Component(_)
            | NamesKind::In(_)
            | NamesKind::Instance(
                InstanceState::Pending(Awaits(AwaitsKind::Doers(_)))
                | InstanceState::Linked(Instance::Record(_) | Instance::Unheld | Instance::Failed(_)),
            ) => names.gives(self.0, name).map(|given| {
                given.map_or_else(
                    |why| Resolution::Missed(Miss::Broken(why.clone())),
                    Resolution::Is,
                )
            }),
        };
        self.0.scopes.outward(scope).find_map(scoped)
    }

    /// The nearest unit named `name` from `scope` outward, where the
    /// asker may name it.
    pub(crate) fn unit(&self, scope: ScopeId, name: &Name, asker: Asker) -> Resolution {
        let mut outward = self.0.scopes.outward(scope);
        match outward.find_map(|names| names.gives::<UnitId>(self.0, name)) {
            Some(Ok(unit)) => match self.visible(unit.symbol(), asker) {
                Ok(unit) => Resolution::Is(unit),
                Err(miss) => Resolution::Missed(miss),
            },
            Some(Err(why)) => Resolution::Missed(Miss::Broken(why.clone())),
            None => Resolution::Missed(Miss::NoUnit),
        }
    }

    /// What the lines under the declaration `owner` see by `name` with no
    /// path: what is declared under it, and a record's fields and an
    /// interface's ops through what they take. An enum gives none: a
    /// variant and a subset are read of it.
    fn inside(&self, owner: Sym, name: &Name) -> Option<Sym> {
        Seek {
            finder: self,
            of: owner,
            name,
            mode: Inside,
        }
        .read(owner.members())
    }

    /// The variants named `name` of the enums the scopes from `scope`
    /// outward give and the asker may name.
    fn variants(&self, scope: ScopeId, name: &Name, asker: Asker) -> Vec<VariantId> {
        let symbols = &self.0.symbols;
        let mut found: Vec<VariantId> = Vec::new();
        for names in self.0.scopes.outward(scope) {
            for holder in names.each::<EnumId>(symbols) {
                let seen = self.visible(holder.symbol(), asker).is_ok();
                let variant = symbols
                    .child(holder, name)
                    .filter(|_| seen)
                    .and_then(VariantId::of);
                if let Some(variant) = variant.filter(|variant| !found.contains(variant)) {
                    found.push(variant);
                }
            }
        }
        found
    }

    /// The member `name` of what `of` names. A member of a value, which
    /// is read through the value's type, is left for the later stage.
    pub(crate) fn member(&self, of: Sym, name: &Name, asker: Asker) -> Resolution {
        Seek {
            finder: self,
            of,
            name,
            mode: AskedMember(asker),
        }
        .read(of.members())
    }

    /// The member of `of` found, `checked` where the asker must see it,
    /// or why there is none: a holder's own error, where it has one, says
    /// why it has no member.
    fn found(&self, of: Sym, found: Result<(Option<Sym>, bool), Miss>, asker: Asker) -> Resolution {
        let symbols = &self.0.symbols;
        let found = match (found, symbols.broken(of)) {
            (Ok((Some(found), true)), _) => self.visible(found, asker),
            (Ok((Some(found), false)), _) => Ok(found),
            (Ok((None, _)), Some(why)) => Err(Miss::Broken(why.clone())),
            (Ok((None, _)), None) => Err(Miss::NoMember { of }),
            (Err(miss), _) => Err(miss),
        };
        match found {
            Ok(found) => Resolution::Is(found),
            Err(miss) => Resolution::Missed(miss),
        }
    }

    /// `found`, where the asker may name it: a folder, a node of the
    /// asker's own folder, or one marked `pub`.
    pub(crate) fn visible(&self, found: Sym, asker: Asker) -> Result<Sym, Miss> {
        let symbols = &self.0.symbols;
        let symbol = symbols.get(found);
        let open = match asker.0 {
            AskerKind::Selector => true,
            AskerKind::From(Some(module)) => symbols.named_from(found, module.into()),
            // A name may be written through any folder.
            AskerKind::From(None) => ModuleId::of(found).is_some() || symbol.exported(),
        };
        if open {
            Ok(found)
        } else {
            Err(Miss::Private { found })
        }
    }
}

/// What the lines under a declaration see by a name with no path.
struct Inside;

/// What a member read of a declaration names, for an asker.
struct AskedMember(Asker);

/// The one walk of a symbol's members (set 122), named `name` under `of`,
/// as `mode` reads them.
struct Seek<'f, 'a, 'n, M> {
    finder: &'f Finder<'a>,
    of: Sym,
    name: &'n Name,
    mode: M,
}

impl<M> Seek<'_, '_, '_, M> {
    /// The symbol declared under `of` by the name.
    fn child(&self) -> Option<Sym> {
        self.finder.0.symbols.child(self.of, self.name)
    }
}

impl Seek<'_, '_, '_, Inside> {
    fn read(&self, members: Members) -> Option<Sym> {
        match members {
            // An enum gives none: a variant and a subset are read of it.
            Members::Variants => None,
            Members::Fields(record) => match self.finder.0.layouts.field(record, self.name) {
                Resolution::Is(field) => Some(Sym::from(field)),
                Resolution::Missed(_) | Resolution::Later => self.child(),
            },
            Members::Payload(variant) => {
                match self.finder.0.layouts.payload_member(variant, self.name) {
                    Resolution::Is(field) => Some(Sym::from(field)),
                    Resolution::Missed(_) | Resolution::Later => self.child(),
                }
            }
            Members::Ops(interface) => match self.finder.0.layouts.op(interface, self.name) {
                Resolution::Is(op) => Some(Sym::from(op)),
                Resolution::Missed(_) | Resolution::Later => self.child(),
            },
            Members::Exported
            | Members::Owned
            | Members::Machine
            | Members::Alias(_)
            | Members::Value
            | Members::None => self.child(),
        }
    }
}

impl Seek<'_, '_, '_, AskedMember> {
    /// A member a layout lays out, `checked` where the asker must see it.
    fn laid(&self, laid: Resolution<Sym>, checked: bool) -> Resolution {
        let found = match laid {
            Resolution::Is(found) => Ok(Some(found)),
            Resolution::Missed(miss) if miss.is_no_member() => Ok(None),
            Resolution::Later => Ok(None),
            Resolution::Missed(miss) => Err(miss),
        };
        let AskedMember(asker) = self.mode;
        (self.finder).found(self.of, found.map(|found| (found, checked)), asker)
    }

    /// The symbol declared under `of`, `checked` where the asker must see it.
    fn declared(&self, checked: bool) -> Resolution {
        let AskedMember(asker) = self.mode;
        (self.finder).found(self.of, Ok((self.child(), checked)), asker)
    }
}

impl Seek<'_, '_, '_, AskedMember> {
    fn read(&self, members: Members) -> Resolution {
        match members {
            Members::Exported => self.declared(true),
            Members::Fields(record) => {
                let laid = self.finder.0.layouts.field(record, self.name);
                if matches!(laid, Resolution::Missed(ref miss) if miss.is_no_member())
                    && self.child().is_some_and(|c| MethodId::of(c).is_some())
                {
                    return self.declared(true);
                }
                self.laid(laid.map(Sym::from), true)
            }
            Members::Payload(variant) => {
                let laid = self.finder.0.layouts.payload_member(variant, self.name);
                self.laid(laid.map(Sym::from), false)
            }
            Members::Ops(interface) => {
                let laid = self.finder.0.layouts.op(interface, self.name);
                self.laid(laid.map(Sym::from), false)
            }
            Members::Owned => self.declared(false),
            Members::Variants => {
                let check_vis = self.child().is_some_and(|c| MethodId::of(c).is_some());
                self.declared(check_vis)
            }
            // Any member of a machine but what is declared under it is a field of its instance.
            Members::Machine => match self.child() {
                Some(_) => self.declared(false),
                None => Resolution::Later,
            },
            Members::Alias(_) => {
                if self.child().is_some_and(|c| MethodId::of(c).is_some()) {
                    return self.declared(true);
                }
                let AskedMember(asker) = self.mode;
                match self.finder.0.layouts.named(self.of) {
                    Ok(named) if named != self.of => self.finder.member(named, self.name, asker),
                    // An alias of a type that is no path.
                    Ok(_) => Resolution::Later,
                    Err(why) => Resolution::Missed(Miss::Broken(why)),
                }
            }
            Members::Value => Resolution::Later,
            Members::None => Resolution::Missed(Miss::NoMembers { of: self.of }),
        }
    }
}

/// What one name or member written in a file is, once every stage has
/// read it: its settled state. The stage that settles the name writes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Named {
    /// The name of a declaration, where it is declared.
    Declares(Sym),
    /// A use of the name of a declaration.
    Names(Sym),
    /// A name that names nothing, with the error it is shown as. The error
    /// of a miss that rests on another is the one of what it rests on, so
    /// one fault is one diagnostic.
    Missed(Reported),
    /// A name on a line that did not read, in a file that holds the
    /// line's error.
    Unread,
    /// A name whose meaning the code or the host's output targets give
    /// and the design does not: a hole of a template whose holder states
    /// its holes, or one over a type parameter, a word of a selector of
    /// code, and the layer a hold names.
    Code,
    /// `this` or `input` heading a path an op's `writes` names: a name the
    /// op's form binds, which no line declares.
    Form,
    /// A name of the check kind or code an accept names.
    Check(CheckCode),
    /// A fault of the checker: a name it gave two answers, or a name of
    /// a file that read clean which it gave none.
    Fault(Reported),
}

impl Named {
    /// What it names, as a lookup gives it: its symbol, the error it is
    /// shown as (its miss's, or its fault), or else left, with no symbol
    /// to read.
    #[must_use]
    pub const fn found(&self) -> Resolution<Sym, &Reported> {
        match self {
            Named::Declares(id) | Named::Names(id) => Resolution::Is(*id),
            Named::Missed(shown) | Named::Fault(shown) => Resolution::Missed(shown),
            Named::Unread | Named::Code | Named::Form | Named::Check(_) => Resolution::Later,
        }
    }
}
