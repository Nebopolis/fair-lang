//! The stage that declares: it walks every file once, then resolves what
//! the walk listed, in the one order in which each answer rests only on
//! answers already stored. Imports, then the heads of types, then
//! aliases and layouts, then machines and rules, then every other path.
//! Every lookup is [`NameTables`]', and each name's state is stored once.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::codes::NamesCode;
use fair_base::{Cited, CitedText, FolderPath, Name};
use fair_lang_base::{Diagnosed, Diags, ErrorCode, FileId, Reported, Span, error_code};
use fair_syntax::{Node, NodeId, Slot, UseDecl};

use crate::cycle::{Cycles, Graph, said};
use crate::declare::item_read::Slotted;
use crate::declare::written::TypePaths;
use crate::declare::{
    FileWalk, Left, LineEnv, Linking, MachineWork, PathLookup, Refer, ToSign, TypePath,
    Unelaborated, WalkFound, Work,
};
use crate::language::{Cases, Discharge, NodeKind, ProcessEvent};
use crate::layer::{DeclaredFiles, Files, NameTables, NamesGround};
use crate::layout::states::StateName;
use crate::layout::{Layouts, Written};
use crate::marks::{Given, NameRole};
use crate::path_at::PathAt;
use crate::scope::brought::Import;
use crate::scope::missing::Miss;
use crate::scope::occurs::Occurrence;
use crate::scope::{
    AnyPlace, Asker, FileImports, Finder, Link, Linkable, Named, Names, Occurrences, Only,
    PlaceTakes, Resolution, ScopeId, Scopes, Steps, Unlinked, Wants,
};
use crate::standard::{StdError, StdFiles, StdModules};
use crate::symbols::forms::TypeForm;
use crate::symbols::reach::Vis;
use crate::symbols::{
    AliasId, ComponentId, EnumId, Group, ModuleId, ModuleOwner, Realm, RecordId, SubsetId, Sym,
    SymView, SymbolKind, Symbols,
};
use fair_core_ids::{Settled, TableBase};

/// The tables declaring fills, each over the same table of std's last
/// stage for a design.
struct Tables {
    symbols: Symbols,
    scopes: Scopes,
    layouts: Layouts,
    occurrences: Occurrences,
    type_scopes: Settled<crate::scope::TypeScope>,
}

impl Tables {
    /// The first layer of each table over what `base` stands on.
    fn start(base: &TableBase<NamesGround>) -> Tables {
        todo!()
    }

    /// The first layer of each table over what `base` stands on, with the
    /// module of the files' root and of each of their folders declared in
    /// it, so a node that has a folder's name is declared twice whatever
    /// the order of the files.
    fn rooted(files: &Files, base: &TableBase<NamesGround>, realm: Realm) -> (Tables, ModuleId) {
        todo!()
    }
}

/// What std gives the resolver, found once as std is declared and shared by
/// every design over it.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Known {
    /// The records a written name, a kind of node and a member are.
    pub(crate) names: Given<NameRole>,
    /// The enum a rule's `by` names a way of showing it holds in.
    pub(crate) discharge: Cases<Discharge>,
    /// The kinds of node an attribute may stand on.
    pub(crate) node_kinds: Cases<NodeKind>,
    /// What happens to a component's process.
    pub(crate) process_events: Cases<ProcessEvent>,
}

impl NameTables {
    /// Declares the files of std, laid out as `layout` says, and gives what
    /// std gives the resolver, found and checked as std is declared.
    pub(crate) fn declare_std<'p>(
        files: &'p Files,
        base: &TableBase<NamesGround>,
        layout: &StdFiles,
    ) -> Result<(NameTables, Arc<Known>, StdModules, Left<'p>), StdError> {
        todo!()
    }

    /// Declares the files of a design over `std`, whose last layer its
    /// tables go on from, so a symbol of std and one of the design are ids
    /// of one space, and none is copied.
    pub(crate) fn declare_design<'p>(
        files: &'p Files,
        base: &TableBase<NamesGround>,
        std: &DeclaredFiles,
    ) -> (NameTables, Arc<Known>, StdModules, Left<'p>) {
        todo!()
    }

    /// Whether a module of std has the name of a declaration of `core` or
    /// of `language`, which every file sees: a file that imports a module
    /// whole sees the module by its name.
    fn shadows(&self, std: &StdModules) -> Result<(), StdError> {
        todo!()
    }

    /// Makes the scopes around every file and walks each file once. What
    /// `std.language` declares is the outermost scope, then what `std.core`
    /// declares, then a design's files see the added module by its bare
    /// name, so a folder of a design is nearer than any. `project_of` gives
    /// the top folder of the imported project a folder lies in, whose files
    /// see that top folder as a design's files see the design's.
    fn walk(
        files: &Files,
        tables: Tables,
        (root, realm): (ModuleId, Realm),
        modules: StdModules,
        project_of: impl Fn(&FolderPath) -> Option<FolderPath>,
    ) -> (NameTables, Work<'_>) {
        todo!()
    }

    /// Resolves what the walk listed, each kind after what it rests on,
    /// and gives what it leaves for the stages after it.
    fn settle<'p>(&mut self, files: &Files, mut work: Work<'p>, items: &Known) -> Left<'p> {
        todo!()
    }

    /// Gives the name or member at `node` its one state.
    pub(crate) fn put_node(&mut self, files: &Files, node: fair_syntax::NodeRef, is: Occurrence) {
        todo!()
    }

    /// Gives the name or member at `slot` of `file` its one state.
    fn put(&mut self, files: &Files, file: FileId, slot: Slot, is: Occurrence) {
        todo!()
    }

    /// Resolves each path of a type, adds each alias they name to
    /// `aliases`, and gives what the type names where it is one path.
    fn type_paths(
        &mut self,
        files: &Files,
        paths: &TypePaths,
        items: &Known,
        aliases: &mut Vec<AliasId>,
    ) -> Result<Option<Sym>, Reported> {
        todo!()
    }

    /// Resolves the path a type is, with its arguments, and gives what it
    /// names.
    fn type_head(
        &mut self,
        files: &Files,
        path: &TypePath,
        items: &Known,
        aliases: &mut Vec<AliasId>,
    ) -> Result<Sym, Reported> {
        todo!()
    }

    /// Resolves `path` as a type where it is `typed`, else leaves each of
    /// its names for the stage that reads types, which reads it as its
    /// head asks. Its arguments are typed where it is and it reads its
    /// arguments as types. Adds each alias named to `aliases`.
    fn type_path(
        &mut self,
        files: &Files,
        path: &TypePath,
        typed: bool,
        items: &Known,
        aliases: &mut Vec<AliasId>,
    ) -> Resolution<Sym, Reported> {
        todo!()
    }

    /// Stores what each name of a path is, and gives what the path names.
    fn refer<T: PlaceTakes>(
        &mut self,
        files: &Files,
        refer: &Refer<T>,
    ) -> Resolution<T::Is, Reported> {
        todo!()
    }

    /// Links the scope of `linking` to what its path names, and gives it
    /// back where that rests on a type.
    fn link<G: SymView>(&mut self, files: &Files, linking: Linking<G>) -> Option<Linking<G>>
    where
        Link<G>: Linkable,
    {
        todo!()
    }
}

/// What each name of a path is, and the `G` the path names.
type NamesOf<G> = (Vec<(Slot, Occurrence)>, Resolution<G, Reported>);

impl NameTables {
    /// What each name of a path is, and what the path names.
    pub(crate) fn names_of<T: PlaceTakes>(
        &self,
        files: &Files,
        refer: &Refer<T>,
    ) -> NamesOf<T::Is> {
        todo!()
    }

    /// The error the name `written` at `slot` of `file` that names nothing is shown as.
    pub(crate) fn missed(
        &self,
        files: &Files,
        file: FileId,
        slot: Slot,
        written: &Name,
        miss: Miss,
    ) -> Reported {
        todo!()
    }
}

impl NameTables {
    /// Resolves every `use` line, binds what it brings into its file and
    /// links each file's imports, and reports the folders that import
    /// each other.
    fn imports(
        &mut self,
        files: &Files,
        (uses, uses_in): (&[Node<'_, UseDecl>], &BTreeMap<FileId, ScopeId>),
        imports: BTreeMap<FileId, Unlinked<FileImports>>,
    ) {
        todo!()
    }

    /// Keeps which folders each folder imports, and reports the folders
    /// that import each other, each cycle once.
    fn import_cycles(&mut self, edges: BTreeMap<ModuleId, BTreeMap<ModuleId, Span>>) {
        todo!()
    }

    /// Binds what a `use` brings into its file under the name `written`
    /// among the file's imports `bound`. One it binds by that name already
    /// stays.
    ///
    /// # Errors
    /// The file sees the name as something else already, which is given.
    fn bind(
        &self,
        bound: &mut BTreeMap<Name, Import>,
        written: &Name,
        import: Import,
        from: Option<Sym>,
    ) -> Result<(), Sym> {
        todo!()
    }

    /// Resolves what each subset is written with, and lays out every enum.
    fn enums(&mut self, files: &Files, work: &Work) {
        todo!()
    }

    /// Resolves a machine's own line: its component, what it refines,
    /// the state it runs over and the collection it runs an instance for
    /// each member of. What the state is read of through a type, and the
    /// machine's states, are the later stage's. Gives the link to its
    /// component where that rests on a type.
    fn machine(&mut self, files: &Files, machine: MachineWork) -> Option<Linking<ComponentId>> {
        todo!()
    }

    /// Resolves the unit written against each number, among units only.
    fn units(&mut self, files: &Files, work: &Work) {
        todo!()
    }

    /// Resolves the name after each rule's `by`.
    fn members(&mut self, files: &Files, work: &Work, items: &Known) {
        todo!()
    }

    /// Gives every name and member the walk did not reach a state. In a
    /// file with an error of its own, it stands on a line that did not
    /// read. In a file that read clean, it is a fault of the walk.
    fn rest(&mut self, files: &Files) {
        todo!()
    }
}

/// Each holder as written, with the path of each spread and include
/// resolved by `head`.
fn written<H: Ord, M>(
    found: BTreeMap<H, WalkFound<M>>,
    head: &mut impl FnMut(TypePath) -> Result<Sym, Reported>,
) -> BTreeMap<H, Written<M>> {
    todo!()
}

/// The module at `steps` under `root`, declared with each folder on the
/// way where it is not yet.
fn module(symbols: &mut Symbols, root: ModuleId, folder: &FolderPath, realm: Realm) -> ModuleId {
    todo!()
}

/// Whether the stage that reads types reads the `count` type arguments
/// given the head that `head` names each as a type. It does for every
/// head, one that names nothing or a broken line included, but one that
/// is no type, and a role of std's given the one argument it reads as
/// its own.
fn reads_types(
    head: &Resolution<Sym, Reported>,
    count: usize,
    symbols: &Symbols,
    items: &Known,
) -> bool {
    todo!()
}

/// The folders of a design that import from each other: each folder's
/// imports, with where it first imports each.
struct Imports<'a> {
    edges: BTreeMap<ModuleId, BTreeMap<ModuleId, Span>>,
    symbols: &'a Symbols,
}

impl Graph for Imports<'_> {
    type Node = ModuleId;

    fn next(&self, node: ModuleId) -> impl Iterator<Item = (ModuleId, Span)> {
        todo!()
    }
}

impl Cycles for Imports<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[ModuleId]) -> CitedText<Cited> {
        todo!()
    }
}
