//! Names' container: `Files` (the files of std and of a design), `NameTables`
//! (private to names) and `DeclaredFiles`, and what a design's names stand
//! on through `fair-core-ids`'s `Ground`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fair_base::{DeclaredCode, FolderPath, Name};
use fair_core_ids::{Ground, Settled, Settles as _, TableBase};
use fair_lang_base::{Diagnosed, Diags, FileId, Id, Reported, Span, error_code};
use fair_syntax::{File, Node, NodeId, NodeRef, Parsed, Stored};

use crate::codes::{CheckCode, NamesCode};
use crate::declare::{Left, PathLookup, Refer};
use crate::language::{Cases, Discharge, LibraryEnum, NodeKind, ProcessEvent};
use crate::layout::Layouts;
use crate::marks::{Given, Marks, NameRole, Role, Words};
use crate::path_at::PathAt;
use crate::resolve::Known;
use crate::scope::missing::Miss;
use crate::scope::occurs::{NameWritten, Occurrence};
use crate::scope::{
    AnyPlace, Asker, Finder, Linkable, Linked, Named, Occurrences, PlaceTakes, Resolution, ScopeId,
    Scopes, Steps, Unlinked, Wants,
};
use crate::standard::{StdError, StdFiles, StdModules};
use crate::symbols::declared::DeclAt;
use crate::symbols::reach::Vis;
use crate::symbols::{
    BindId, ComponentId, FormNameId, Group as _, Holder, MachineId, ModuleId, RangedId, RuleId,
    RuleOwner, StandsIn, Sym, Symbols, VariantId,
};

/// What a design's names stand on: std's last names layer, which std's
/// `Modelled` hands back (fair-core-ids' `Ground`).
pub(crate) type NamesGround = dyn Ground<DeclaredFiles>;

/// The files of std and of a design: the own set read by the layer, and
/// std's under a design's. A file's id says which of the two holds it.
#[derive(Clone, Debug)]
pub struct Files(Arc<FileLayers>);

#[derive(Debug)]
struct FileLayers {
    own: Parsed,
    std: Option<Files>,
}

// Std's files, which a design holds, report where std is held.
impl Diagnosed for Files {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        todo!()
    }
}

impl Files {
    /// The files `own` of std, which stands on nothing.
    #[must_use]
    pub fn std(own: Parsed) -> Files {
        todo!()
    }

    /// The files `own` of a design standing on the files of `std`.
    #[must_use]
    pub fn design(own: Parsed, std: &Files) -> Files {
        todo!()
    }

    /// The set the file `id` is in, std's or the own: the one lookup of
    /// which set numbered a file. The set may hold no such file.
    #[must_use]
    fn held(&self, id: FileId) -> &Parsed {
        todo!()
    }

    /// The files of the own set.
    #[must_use]
    pub fn parsed(&self) -> &Parsed {
        todo!()
    }

    /// The file `id` as it was read, where a set of the layers holds it.
    #[must_use]
    pub fn file(&self, id: FileId) -> Option<&File> {
        todo!()
    }

    /// The bytes a diagnostic about `node` points at: the node's own,
    /// or the start of its file where it was made without text.
    #[must_use]
    pub fn span(&self, node: NodeRef) -> Span {
        todo!()
    }

    /// The node at `at`, of any arena, where a file of the layers holds it:
    /// the one door from a position that outlives a stage to a handle to walk.
    #[must_use]
    pub fn node<D: Stored>(&self, at: NodeId<Id<D>>) -> Option<Node<'_, D>> {
        todo!()
    }

    /// The name written at `node`, where it is a name or a member.
    #[must_use]
    pub fn name_at(&self, node: NodeRef) -> Option<&Name> {
        todo!()
    }
}

/// What a name is where no stage is left to read it.
const fn settled(is: &Occurrence) -> Option<&Named> {
    todo!()
}

/// The names of std or of a design: each table of names declaring makes,
/// each a layer over the same table of the stage before.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct NameTables {
    pub(crate) symbols: Symbols,
    pub(crate) scopes: Scopes,
    pub(crate) layouts: Layouts,
    pub(crate) occurrences: Occurrences,
    /// The scope each type a declaration writes reads in, by its expression.
    pub(crate) type_scopes: Settled<crate::scope::TypeScope>,
    /// The top folder of the layer's own files.
    pub(crate) root: Sym,
    /// The scope the path of a `use` reads in.
    pub(crate) uses: ScopeId,
    /// The folders of the layer's own files that each of its folders
    /// imports by a `use` line.
    pub(crate) imports: BTreeMap<ModuleId, BTreeSet<ModuleId>>,
    /// The `given <word>` of every declaration of the layer's own files and
    /// of std's under them.
    pub(crate) marks: Arc<Marks>,
}

impl NameTables {
    /// A new layer over each table that a stage after declaring adds to.
    pub(crate) fn on(self) -> Self {
        todo!()
    }

    /// The path of `module`: none where it is not one of the layer's own
    /// folders.
    #[must_use]
    pub(crate) fn folder_of(&self, module: ModuleId) -> Option<FolderPath> {
        todo!()
    }
}

/// Files with every declaration named: the layer after `Parsed`. Only
/// declaring a `Parsed` makes one. A later stage takes it by value, adds a
/// layer of its own over each table it adds to with `on`, and asks it its
/// questions, so a later stage never writes into an earlier one's table.
#[derive(Clone, Debug, Diagnosed)]
pub struct DeclaredFiles {
    pub(crate) files: Files,
    pub(crate) names: NameTables,
    /// What std gives the resolver.
    pub(crate) known: Arc<Known>,
    /// The modules of std every file's scopes stand on.
    pub(crate) modules: StdModules,
    /// The codes an accept or a check field may name.
    pub(crate) codes: Vec<&'static DeclaredCode>,
}

impl DeclaredFiles {
    /// Declares the files of std, laid out as `layout` says: std's modules
    /// see `std.core` and each other by `use`. What it leaves is the later
    /// stages', holding handles into `files`.
    ///
    /// # Errors
    /// Std lacks a module the checker reads, has a module that takes the
    /// name of a declaration every file sees, or lacks a role or an enum
    /// the resolver reads.
    pub fn std<'p>(
        files: &'p Files,
        layout: &StdFiles,
    ) -> Result<(DeclaredFiles, Left<'p>), StdError> {
        todo!()
    }

    /// Declares the files of a design over `std`, whose last layer its
    /// tables go on from and whose declarations it knows by role. An
    /// accept's code is read against `codes`. What it leaves
    /// is the later stages', holding handles into `files`.
    #[must_use]
    pub fn design<'p, G: Ground<DeclaredFiles> + 'static>(
        files: &'p Files,
        std: &Arc<G>,
        codes: &[&'static DeclaredCode],
    ) -> (DeclaredFiles, Left<'p>) {
        todo!()
    }

    /// The check kind or code the names of `path` spell, or the error that
    /// they spell none, which cites the path.
    ///
    /// # Errors
    /// The path names no check kind or code.
    pub fn check_code(&self, path: &PathAt) -> Result<CheckCode, Reported> {
        todo!()
    }

    /// A new layer over each table that a stage after declaring adds to.
    #[must_use]
    pub fn on(self) -> DeclaredFiles {
        todo!()
    }

    /// The files of the layer and of std under it.
    #[must_use]
    pub fn files(&self) -> &Files {
        todo!()
    }

    /// The module of std a design's files see by its bare name.
    #[must_use]
    pub fn bare(&self) -> ModuleId {
        todo!()
    }

    /// Std's own folder, which a module of std is under.
    #[must_use]
    pub fn std_root(&self) -> ModuleId {
        todo!()
    }

    /// The module of std named `name`, where std has one.
    #[must_use]
    pub fn std_module(&self, name: &Name) -> Option<ModuleId> {
        todo!()
    }

    /// The folder/module that owns `file`, if declared in this layer.
    #[must_use]
    pub fn module_of_file(&self, file: FileId) -> Option<ModuleId> {
        todo!()
    }

    /// Whether this layer is a design's, which stands on std's; std's own
    /// stands on nothing.
    #[must_use]
    pub fn is_design(&self) -> bool {
        todo!()
    }

    /// Makes the link `to` of the scope `scope`, in this layer's own scopes.
    pub fn link<T: Linkable>(&mut self, scope: Unlinked<T>, to: T) -> Linked {
        todo!()
    }

    /// Records that the declaration `of` is broken, with why, in the layer's
    /// own symbols.
    pub fn break_symbol(&mut self, of: Sym, why: Reported) {
        todo!()
    }

    /// Settles the name at `node` once, in the layer's table of what each
    /// name is; any other second settle is a fault the table keeps and shows.
    pub fn settle(&mut self, node: NodeRef, is: Named) {
        todo!()
    }

    fn store(&mut self, node: NodeRef, is: Occurrence) {
        todo!()
    }

    /// What the name or member at `node` is, as the latest stage says.
    #[must_use]
    pub fn occurrence(&self, node: NodeRef) -> Option<&Occurrence> {
        todo!()
    }

    /// What the name or member at `node` names, as a lookup gives it: a
    /// node with no state is left.
    #[must_use]
    pub fn found_at(&self, node: NodeRef) -> Resolution<Sym, &Reported> {
        todo!()
    }

    /// Where the rule `rule` stands: a rule of a routine stands under it,
    /// and any other for the machine its `for` settles to, else the one it
    /// is declared on where it writes no `for`, else for none: a `for` that
    /// settles to no machine puts it in the design.
    #[must_use]
    pub fn stands_in(&self, rule: RuleId) -> StandsIn {
        todo!()
    }

    /// Whether `rule` writes a `for` that names no machine.
    #[must_use]
    pub fn names_no_machine(&self, rule: RuleId) -> bool {
        todo!()
    }

    /// The component the machine `machine` stands in: the component it is
    /// declared `of` or under, or none where it stands in a folder.
    #[must_use]
    pub fn machine_component(&self, machine: MachineId) -> Option<ComponentId> {
        todo!()
    }

    /// The symbol the name at `node` settles to: none where it misses, is
    /// left, or is no name.
    #[must_use]
    pub fn symbol_at(&self, node: NodeRef) -> Option<Sym> {
        todo!()
    }

    /// The scope the name at `node` is left to be read in: none where it is
    /// settled, is read of a value, or is no name.
    #[must_use]
    pub(crate) fn left_in(&self, node: NodeRef) -> Option<ScopeId> {
        todo!()
    }

    /// Whether the name at `node` is left in a scope for a later stage.
    #[must_use]
    pub fn is_left(&self, node: NodeRef) -> bool {
        todo!()
    }

    /// The error the first name of `path` in `file` that names nothing is
    /// shown as, where one does.
    #[must_use]
    pub fn path_error(&self, file: FileId, path: &PathAt) -> Option<&Reported> {
        todo!()
    }

    /// The scope the type written at `ty` reads in (`Settled<ScopeId>`).
    #[must_use]
    pub fn type_scope(&self, ty: NodeRef) -> Option<ScopeId> {
        todo!()
    }

    /// The left path `path`, name by name, in the scope its head is left in,
    /// with how its slots split there, where the place it stands in takes a
    /// node of the kinds `wants` says. None where its head is not left in a
    /// scope.
    #[must_use]
    pub fn steps<'p>(&self, path: &'p PathAt, wants: Wants) -> Option<Steps<'p>> {
        todo!()
    }

    /// What the path `head.after` names from `from`, where the place it
    /// stands in takes a node of the kinds `wants` says.
    #[must_use]
    pub fn resolve(&self, from: ScopeId, head: &Name, after: &[&Name], wants: Wants) -> Resolution {
        todo!()
    }

    /// What the path `path` names from `from`, split by this crate's path
    /// walker, where the place it stands in takes a node of the kinds `wants` says.
    #[must_use]
    pub fn resolve_path(&self, from: ScopeId, path: &PathAt, wants: Wants) -> Resolution {
        todo!()
    }

    /// The symbol the name `name` written alone names in `scope`: none where
    /// it rests on a variant beside what stands next to it, misses, or is
    /// left to the stage that knows types.
    #[must_use]
    pub(crate) fn alone_names(&self, scope: ScopeId, name: &Name) -> Option<Sym> {
        todo!()
    }

    /// The symbol the name left at `node` names written alone in the scope
    /// it was left in: none where `node` is not left in a scope, writes no
    /// name, rests on a variant beside what stands next to it, misses, or
    /// is left to the stage that knows types.
    #[must_use]
    pub fn alone_at(&self, node: NodeRef) -> Option<Sym> {
        todo!()
    }

    /// Whether the name `name` written alone in `scope` rests on a variant,
    /// or misses: a later stage reads it beside what stands next to it.
    #[must_use]
    pub fn beside(&self, scope: ScopeId, name: &Name) -> bool {
        todo!()
    }

    /// Whether the name at `node` is still left for a later stage: left in
    /// a scope, or read of a value.
    #[must_use]
    pub fn is_open(&self, node: NodeRef) -> bool {
        todo!()
    }

    /// Settles the path `path` of `file`, where the place it stands in takes
    /// `wants` and it is looked up as `how`, in the scope its head is left
    /// in: nothing where the head is not left.
    pub fn settle_left<T: PlaceTakes>(
        &mut self,
        file: FileId,
        path: PathAt,
        wants: T,
        how: PathLookup,
    ) {
        todo!()
    }

    /// The left path `path`, in the scope its head is left in, as a value
    /// that names a node reads it, with how its slots split there: it sees
    /// what is not marked `pub`, as a selector does. None where its head is
    /// not left in a scope.
    #[must_use]
    pub fn selected<'p>(&self, path: &'p PathAt, wants: Wants) -> Option<Steps<'p>> {
        todo!()
    }

    /// The member `name` of what `of` names, for `asker`. A member of a
    /// value, which is read through the value's type, is left for the
    /// stage that knows types.
    #[must_use]
    pub fn member(&self, of: Sym, name: &Name, asker: Asker) -> Resolution {
        todo!()
    }

    /// What the path written in `file` names, where the place it stands in
    /// takes `asks`, as the stage that knows types reads it: a path left to
    /// that stage is settled in the scope it was left in, and a settled one
    /// is taken as stored. Later where its names are read of a value; a
    /// fault where its last name has no state.
    pub fn read_path(
        &mut self,
        file: FileId,
        path: &PathAt,
        asks: AnyPlace,
    ) -> Resolution<Sym, Reported> {
        todo!()
    }

    /// Settles each open name of a path that is settled, and gives what the
    /// path names. Names read of a value stay open for the caller or a later
    /// stage to settle once.
    pub fn settle_path<T: PlaceTakes>(&mut self, refer: &Refer<T>) -> Resolution<T::Is, Reported> {
        todo!()
    }

    /// The error the name `written` at `at` that names nothing is shown as.
    pub fn missed(&self, at: NodeRef, written: &Name, why: Miss) -> Reported {
        todo!()
    }

    /// The node `holder` stands on: its line's, or its declaration's own
    /// form's. None for a declaration no form of its own declares, as a
    /// field or a variant is.
    #[must_use]
    pub fn holder_node(&self, holder: Holder) -> Option<NodeRef> {
        todo!()
    }

    /// The name `name` a binder of the declaration `owner` binds to each
    /// member it ranges over, at `at`, in the layer's own symbols.
    pub fn declare_ranged(&mut self, name: Name, owner: Sym, at: NodeRef) -> RangedId {
        todo!()
    }

    /// The name `name` a pattern of the declaration `owner` binds to what it
    /// matches, at `at`, in the layer's own symbols.
    pub fn declare_bind(&mut self, name: Name, owner: Sym, at: NodeRef) -> BindId {
        todo!()
    }

    /// The name `name` the form an expression of the declaration `owner`
    /// stands in binds, at `at`, in the layer's own symbols.
    pub fn declare_form_name(&mut self, name: Name, owner: Sym, at: NodeRef) -> FormNameId {
        todo!()
    }

    /// Every name and member of the layer's own files that a later stage is
    /// still left to settle: one left in its scope, or one read of a value.
    pub fn unsettled(&self) -> impl Iterator<Item = NodeRef> + '_ {
        todo!()
    }

    /// Every name and member of the layer's own files that no stage is
    /// left to read, each with what it is.
    pub fn settled_names(&self) -> impl Iterator<Item = (NodeRef, &Named)> {
        todo!()
    }

    /// The declarations the names and members written within `node` name,
    /// in the order written.
    #[must_use]
    pub fn named_within(&self, node: NodeRef) -> Vec<Sym> {
        todo!()
    }

    /// Every settled name of the layer's own files that names a
    /// declaration, with where it is written and whether it declares it.
    pub fn names_written(&self) -> impl Iterator<Item = (Sym, NameWritten)> + '_ {
        todo!()
    }

    /// Every symbol: the layer's own, and std's under them.
    #[must_use]
    pub fn symbols(&self) -> &Symbols {
        todo!()
    }

    /// Every scope.
    #[must_use]
    pub fn scopes(&self) -> &Scopes {
        todo!()
    }

    /// Every layout.
    #[must_use]
    pub fn layouts(&self) -> &Layouts {
        todo!()
    }

    /// The scope a line of `file` reads in: `within`, the scope it stands
    /// in, where it stands in one, else its file's own, else the scope the
    /// path of a `use` reads in.
    #[must_use]
    pub fn reads_in(&self, file: FileId, within: Option<ScopeId>) -> ScopeId {
        todo!()
    }

    /// Each declaration of the own files by a form of its kind's own, with
    /// its node, in the order declared.
    pub fn decls(&self) -> impl Iterator<Item = DeclAt> + '_ {
        todo!()
    }

    /// The path of `module`: none where it is not one of the layer's own
    /// folders.
    #[must_use]
    pub fn folder_of(&self, module: ModuleId) -> Option<FolderPath> {
        todo!()
    }

    /// The folder of the layer's own at `folder`, its path from the top one.
    #[must_use]
    pub fn module_at(&self, folder: &FolderPath) -> Option<ModuleId> {
        todo!()
    }

    /// The symbol the names `names` reach from the layer's top folder, each
    /// under the one before.
    #[must_use]
    pub fn reach(&self, names: &[Name]) -> Option<Sym> {
        todo!()
    }

    /// The folders of the layer's own files whose names a file of `folder`
    /// imports by a `use` line.
    #[must_use]
    pub fn imported(&self, folder: &FolderPath) -> Vec<FolderPath> {
        todo!()
    }

    /// The declarations that fill each role of `R`.
    ///
    /// # Errors
    /// A required role of `R` is filled by no declaration of std.
    pub fn given<R: Role>(&self) -> Result<Given<R>, StdError> {
        todo!()
    }

    /// Std's `NameRole` declarations, found once as std was declared.
    #[must_use]
    pub fn name_roles(&self) -> &Given<NameRole> {
        todo!()
    }

    /// The role of `NameRole` the declaration `of` fills, which the resolver
    /// found once as std was declared.
    #[must_use]
    pub fn name_role(&self, of: Sym) -> Option<NameRole> {
        todo!()
    }

    /// The way a rule is shown to hold that `of` names: none where it is
    /// no variant of std's `discharge`, which was found once as std was
    /// declared.
    #[must_use]
    pub fn discharge(&self, of: Sym) -> Option<Discharge> {
        todo!()
    }

    /// Std's `node_kind` enum, found once as std was declared.
    #[must_use]
    pub fn node_kinds(&self) -> &Cases<NodeKind> {
        todo!()
    }

    /// Std's `process_event` enum, found once as std was declared.
    #[must_use]
    pub fn process_events(&self) -> &Cases<ProcessEvent> {
        todo!()
    }

    /// A library module's [`LibraryEnum`] `E`, found by its mark, with the
    /// variant of each of its cases. The language's own enums do not implement
    /// [`LibraryEnum`] and are read through [`discharge`](Self::discharge),
    /// [`node_kinds`](Self::node_kinds), and
    /// [`process_events`](Self::process_events).
    ///
    /// ```compile_fail
    /// use fair_names::language::Discharge;
    /// use fair_names::layer::DeclaredFiles;
    ///
    /// fn second_discharge(files: &DeclaredFiles) {
    ///     let _ = files.library_cases::<Discharge>();
    /// }
    /// ```
    ///
    /// # Errors
    /// The enum is not std's, or std's has a variant with no case.
    pub fn library_cases<E: LibraryEnum>(&self) -> Result<Cases<E>, StdError> {
        todo!()
    }

    /// This layer's mark faults against every vocabulary: a word none claims
    /// or two claim, a role filled twice, a declaration of the wrong kind.
    pub fn mark_faults(&self, all: &[Words]) -> impl Iterator<Item = Reported> + '_ {
        todo!()
    }
}
