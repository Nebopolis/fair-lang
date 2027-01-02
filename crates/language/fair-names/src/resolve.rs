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
use crate::language::{Cases, Discharge, NodeKind};
use crate::layer::{DeclaredFiles, Files, NameTables, NamesGround};
use crate::layout::states::StateName;
use crate::layout::{Layouts, TakenType, Written};
use crate::marks::{Given, NameRole};
use crate::path_at::PathAt;
use crate::scope::brought::Import;
use crate::scope::missing::{Miss, WordUse};
use crate::scope::occurs::Occurrence;
use crate::scope::{
    AnyPlace, Asker, FileImports, Finder, Link, Linkable, Named, Names, Occurrences, Only,
    PlaceTakes, Resolution, ScopeId, Scopes, Steps, Unlinked, Wants,
};
use crate::standard::{StdError, StdFiles, StdModules};
use crate::symbols::forms::{FormLocal, TypeForm};
use crate::symbols::reach::Vis;
use crate::symbols::{
    ComponentId, EnumId, Generic, Group, ModuleId, ModuleOwner, Realm, RecordId, SubsetId, Sym,
    SymView, Symbols, TypeParamId,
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
        Tables {
            symbols: Symbols::start(base, |std| &std.ground().names.symbols),
            scopes: Scopes::start(base, |std| &std.ground().names.scopes),
            layouts: Layouts::start(base, |std| &std.ground().names.layouts),
            occurrences: Occurrences::start(base, |std| &std.ground().names.occurrences),
            type_scopes: Settled::start(base, |std| &std.ground().names.type_scopes),
        }
    }

    /// The first layer of each table over what `base` stands on, with the
    /// module of the files' root and of each of their folders declared in
    /// it, so a node that has a folder's name is declared twice whatever
    /// the order of the files.
    fn rooted(files: &Files, base: &TableBase<NamesGround>, realm: Realm) -> (Tables, ModuleId) {
        let mut tables = Tables::start(base);
        let (root, _): (ModuleId, _) = tables.symbols.declare(
            files.parsed().root().clone(),
            ModuleOwner::top(),
            (),
            realm,
            Vis::Exported,
        );
        for (_, source) in files.parsed().sources() {
            module(&mut tables.symbols, root, source.folder(), realm);
        }
        (tables, root)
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
    /// The mark of a rule that is a fact of the outside world.
    pub(crate) fact: Option<RecordId>,
    /// The mark that states an answer of the function it stands on.
    pub(crate) met_by: Option<RecordId>,
    /// The mark that names rules showing what it stands on.
    pub(crate) holds_by: Option<RecordId>,
    /// The mark of a field that no two members of a collection share the value of.
    pub(crate) unique: Option<RecordId>,
    /// The mark of a record that a written text may build.
    pub(crate) from_text: Option<RecordId>,
}

impl NameTables {
    /// Declares the files of std, laid out as `layout` says, and gives what
    /// std gives the resolver, found and checked as std is declared.
    pub(crate) fn declare_std<'p>(
        files: &'p Files,
        base: &TableBase<NamesGround>,
        layout: &StdFiles,
    ) -> Result<(NameTables, Arc<Known>, StdModules, Left<'p>), StdError> {
        let realm = Realm::Std;
        let (tables, root) = Tables::rooted(files, base, realm);
        let modules = StdModules::find(&tables.symbols, root, &layout.bare)?;
        let (mut names, mut work) =
            NameTables::walk(files, tables, (root, realm), modules, |folder| {
                layout.project_of(folder)
            });
        names.marks = Arc::new(std::mem::take(&mut work.marks));
        names.shadows(&modules)?;
        let known = Arc::new(Known {
            names: names.marks.given()?,
            discharge: Cases::<Discharge>::find(&names.symbols, &names.marks)?,
            node_kinds: Cases::<NodeKind>::find(&names.symbols, &names.marks)?,
            fact: (names.marks.syms("fact").iter()).find_map(|sym| RecordId::of(*sym)),
            met_by: (names.marks.syms("met_by").iter()).find_map(|sym| RecordId::of(*sym)),
            holds_by: (names.marks.syms("holds_by").iter()).find_map(|sym| RecordId::of(*sym)),
            unique: (names.marks.syms("unique").iter()).find_map(|sym| RecordId::of(*sym)),
            from_text: (names.marks.syms("from_text").iter()).find_map(|sym| RecordId::of(*sym)),
        });
        let left = names.settle(files, work, &known, modules.extra);
        Ok((names, known, modules, left))
    }

    /// Declares the files of a design over `std`, whose last layer its
    /// tables go on from, so a symbol of std and one of the design are ids
    /// of one space, and none is copied.
    pub(crate) fn declare_design<'p>(
        files: &'p Files,
        base: &TableBase<NamesGround>,
        std: &DeclaredFiles,
    ) -> (NameTables, Arc<Known>, StdModules, Left<'p>) {
        let realm = Realm::Design;
        let (tables, root) = Tables::rooted(files, base, realm);
        let modules = std.modules;
        let (mut names, work) = NameTables::walk(files, tables, (root, realm), modules, |_| None);
        names.marks = Arc::clone(&std.names.marks);
        let known = Arc::clone(&std.known);
        let left = names.settle(files, work, &known, modules.extra);
        (names, known, modules, left)
    }

    /// Whether a module of std has the name of a declaration of `core` or
    /// of `language`, which every file sees: a file that imports a module
    /// whole sees the module by its name.
    fn shadows(&self, std: &StdModules) -> Result<(), StdError> {
        let seen = [std.core, std.language];
        let symbols = &self.symbols;
        let modules = symbols.under::<ModuleId>(
            ModuleId::of(self.root).map_or(ModuleOwner::top(), ModuleOwner::from),
        );
        let shadows = modules.iter().find_map(|module| {
            let name = symbols.get(*module).name();
            seen.iter().find_map(|of| {
                let hidden = symbols.taken::<ModuleId>(*of, name)?;
                Some((
                    name.clone(),
                    hidden,
                    symbols.get(of.symbol()).name().clone(),
                ))
            })
        });
        match shadows {
            Some((module, hidden, hidden_in)) => Err(StdError::Shadows {
                module,
                declaration: symbols.get(hidden).name().clone(),
                hidden: hidden_in,
            }),
            None => Ok(()),
        }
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
        let StdModules {
            std,
            core,
            language,
            bare,
            extra,
        } = modules;
        let Tables {
            mut symbols,
            mut scopes,
            layouts,
            mut occurrences,
            mut type_scopes,
        } = tables;
        let own = scopes.alloc(None, Names::of(language.symbol()));
        let prelude = scopes.alloc(Some(own), Names::of(core.symbol()));
        let bare_name = symbols.get(bare.symbol()).name().clone();
        let bound = BTreeMap::from([(bare_name, Import::Module(bare))]);
        let seen = scopes.alloc(Some(prelude), Names::bound(bound));
        let around = if realm == Realm::Design {
            scopes.alloc(Some(seen), Names::of(root.symbol()))
        } else {
            prelude
        };
        let mut root_uses = BTreeMap::from([(
            symbols.get(std.symbol()).name().clone(),
            Import::Module(std),
        )]);
        if let Some(extra) = extra {
            root_uses.insert(
                symbols.get(extra.symbol()).name().clone(),
                Import::Module(extra),
            );
        }
        let outside = (realm == Realm::Design).then_some(around);
        let uses = scopes.alloc(outside, Names::bound(root_uses.clone()));
        let mut work = Work::new();
        let mut projects: BTreeMap<FolderPath, (ScopeId, ScopeId)> = BTreeMap::new();
        for (file, source) in files.parsed().sources() {
            let owner = module(&mut symbols, root, source.folder(), realm);
            let (realm, around) = match project_of(source.folder()) {
                None => (realm, around),
                Some(top) => {
                    let (around, uses) = *projects.entry(top).or_insert_with_key(|top| {
                        let top = module(&mut symbols, root, top, realm);
                        let around = scopes.alloc(Some(seen), Names::of(top.symbol()));
                        let names = Names::bound(root_uses.clone());
                        (around, scopes.alloc(Some(around), names))
                    });
                    work.uses_in.insert(file, uses);
                    (Realm::Import, around)
                }
            };
            let imports = scopes.unlinked(around, FileImports::default());
            let scope = scopes.alloc(Some(imports.scope()), Names::of(owner.symbol()));
            work.imports.insert(file, imports);
            scopes.set_file(file, scope);
            let mut walk = FileWalk {
                files,
                file,
                realm,
                vis: if realm == Realm::Std {
                    Vis::Exported
                } else {
                    Vis::Private
                },
                modules: (realm != Realm::Std).then_some(modules),
                symbols: &mut symbols,
                scopes: &mut scopes,
                occurrences: &mut occurrences,
                type_scopes: &mut type_scopes,
                work: &mut work,
                section: None,
                within: None,
            };
            walk.lines(source.file().lines(), LineEnv { owner, scope });
        }
        let names = NameTables {
            symbols,
            scopes,
            layouts,
            occurrences,
            type_scopes,
            root: root.symbol(),
            uses,
            imports: BTreeMap::new(),
            marks: Arc::default(),
        };
        (names, work)
    }

    /// Resolves what the walk listed, each kind after what it rests on,
    /// and gives what it leaves for the stages after it.
    fn settle<'p>(
        &mut self,
        files: &Files,
        mut work: Work<'p>,
        items: &Known,
        extra: Option<ModuleId>,
    ) -> Left<'p> {
        let imports = std::mem::take(&mut work.imports);
        self.imports(files, (&work.uses, &work.uses_in), imports, extra);
        for paths in std::mem::take(&mut work.types) {
            for path in paths.each() {
                self.type_path(files, path, true, items, &mut Vec::new());
            }
        }
        for alias in std::mem::take(&mut work.aliases) {
            let mut named = Vec::new();
            let exact = self.type_paths(files, &alias.paths, items, &mut named);
            self.layouts.set_alias(alias.alias, exact, named, alias.at);
        }
        self.layouts.alias_cycles(&self.symbols);
        let mut head = |path: TypePath| {
            let mut named = Vec::new();
            let head = self.type_head(files, &path, items, &mut named)?;
            let within = self.layouts.named_through(named);
            Ok(TakenType { head, within })
        };
        let records = written(std::mem::take(&mut work.records), &mut head);
        let variants = written(std::mem::take(&mut work.variants), &mut head);
        let interfaces = written(std::mem::take(&mut work.interfaces), &mut head);
        self.layouts.lay(&records, &interfaces, &self.symbols);
        (self.layouts).lay_variants(&variants, &records, &self.symbols);
        self.layouts
            .set_defaults(std::mem::take(&mut work.default_fields));
        self.enums(files, &work);
        let mut sign = std::mem::replace(&mut work.sign, ToSign::empty());
        let unelaborated = std::mem::replace(&mut work.unelaborated, Unelaborated::empty());
        for machine in std::mem::take(&mut work.machines) {
            sign.components.extend(self.machine(files, machine));
        }
        for linking in std::mem::take(&mut work.rules) {
            sign.rules.extend(self.link(files, linking));
        }
        for refer in &work.paths {
            // One that rests on a type is the stage's that reads types.
            if let Resolution::Later = self.refer(files, refer) {
                sign.paths.push(refer.clone());
            }
        }
        self.units(files, &work);
        self.members(files, &work, items);
        self.rest(files);
        Left { sign, unelaborated }
    }

    /// Gives the name or member at `node` its one state.
    pub(crate) fn put_node(&mut self, files: &Files, node: fair_syntax::NodeRef, is: Occurrence) {
        let at = files.span(node);
        self.occurrences.settle(node, is, at);
    }

    /// Gives the name or member at `slot` of `file` its one state.
    fn put(&mut self, files: &Files, file: FileId, slot: Slot, is: Occurrence) {
        self.put_node(files, NodeId { file, slot }, is);
    }

    /// Resolves each path of a type, adds what they name to `named`, and
    /// gives what the type names where it is one path.
    fn type_paths(
        &mut self,
        files: &Files,
        paths: &TypePaths,
        items: &Known,
        named: &mut Vec<Sym>,
    ) -> Result<Option<Sym>, Reported> {
        if let Some(one) = paths.one() {
            return self.type_head(files, one, items, named).map(Some);
        }
        for path in paths.each() {
            self.type_path(files, path, true, items, named);
        }
        Ok(None)
    }

    /// Resolves the path a type is, with its arguments, and gives what it
    /// names.
    fn type_head(
        &mut self,
        files: &Files,
        path: &TypePath,
        items: &Known,
        named: &mut Vec<Sym>,
    ) -> Result<Sym, Reported> {
        match self.type_path(files, path, true, items, named) {
            Resolution::Is(found) => Ok(found),
            Resolution::Missed(why) => Err(why),
            Resolution::Later => {
                let at = files.span(NodeId {
                    file: path.refer.file,
                    slot: path.refer.path.head().0,
                });
                let what = "a type's path was left for a later stage";
                Err(Reported::new(
                    error_code!(NamesCode::Internal),
                    at,
                    what.into(),
                ))
            }
        }
    }

    /// Resolves `path` as a type where it is `typed`, else leaves each of
    /// its names for the stage that reads types, which reads it as its
    /// head asks. Its arguments are typed where it is and it reads its
    /// arguments as types. Adds to `named` each declaration named, and each
    /// type parameter that takes its default.
    fn type_path(
        &mut self,
        files: &Files,
        path: &TypePath,
        typed: bool,
        items: &Known,
        named: &mut Vec<Sym>,
    ) -> Resolution<Sym, Reported> {
        let refer = &path.refer;
        let found = if typed {
            self.refer(files, refer)
        } else {
            for slot in refer.path.slots() {
                self.put(files, refer.file, slot, Occurrence::Later(refer.scope));
            }
            Resolution::Later
        };
        if let Resolution::Is(found) = found.clone() {
            // A type parameter named is given its type, so its default does not stand.
            named.extend(Some(found).filter(|found| TypeParamId::of(*found).is_none()));
            let params = type_params(found, &self.symbols).iter();
            named.extend(params.skip(path.args.len()).map(|param| param.symbol()));
        }
        let reads = typed && reads_types(&found, path.args.len(), &self.symbols, items);
        for arg in path.args.iter().flatten() {
            self.type_path(files, arg, reads, items, named);
        }
        found
    }

    /// Stores what each name of a path is, and gives what the path names.
    fn refer<T: PlaceTakes>(
        &mut self,
        files: &Files,
        refer: &Refer<T>,
    ) -> Resolution<T::Is, Reported> {
        let (names, got) = self.names_of(files, refer);
        for (slot, is) in names {
            self.put(files, refer.file, slot, is);
        }
        got
    }

    /// Links the scope of `linking` to what its path names, and gives it
    /// back where that rests on a type.
    fn link<G: SymView>(&mut self, files: &Files, linking: Linking<G>) -> Option<Linking<G>>
    where
        Link<G>: Linkable,
    {
        match self.refer(files, &linking.refer).now() {
            Some(found) => {
                let link = found.map_or_else(Link::Failed, Link::Linked);
                linking.scope.link(&mut self.scopes, link);
                None
            }
            None => Some(linking),
        }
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
        let (file, path) = (refer.file, &refer.path);
        if files.file(file).is_none() {
            return (Vec::new(), Resolution::Later);
        }
        let asker = Asker::at(&self.scopes, refer.scope);
        let Steps { last, split } = Finder(self).steps(refer.scope, path, asker, refer.wants);
        let got = last.missed_as(|miss| {
            let code = refer.how.code().unwrap_or(miss.code());
            let at = files.span(NodeId {
                file,
                slot: split.last,
            });
            miss.shown(code, split.written.as_str(), at, &self.symbols)
        });
        let mut names: Vec<(Slot, Occurrence)> = (split.settled.iter())
            .map(|(slot, named)| (*slot, Occurrence::Settled(named.clone())))
            .collect();
        match &got {
            // A name left, and each after it, is read of the value a settled
            // prefix gives, or left in its scope where the head is left.
            Resolution::Later => {
                let left = split.left(refer.scope);
                names.push((split.last, left.clone()));
                names.extend(split.after().map(|slot| (slot, left.clone())));
            }
            // A name after one that names nothing rests on that one's error.
            Resolution::Missed(shown) => {
                let missed = Occurrence::Settled(Named::Missed(shown.clone()));
                names.push((split.last, missed));
                names.extend(
                    (split.resting(shown)).map(|(slot, named)| (slot, Occurrence::Settled(named))),
                );
            }
            // Every name was reached, so none is left after it.
            Resolution::Is(found) => {
                let found = Named::Names((*found).into());
                names.push((split.last, Occurrence::Settled(found)));
            }
        }
        (names, got)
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
        let at = files.span(NodeId { file, slot });
        miss.shown_alone(written.as_str(), at, &self.symbols)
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
        extra: Option<ModuleId>,
    ) {
        let mut edges: BTreeMap<ModuleId, BTreeMap<ModuleId, Span>> = BTreeMap::new();
        let mut import_sites: BTreeMap<ModuleId, BTreeMap<ModuleId, fair_syntax::NodeRef>> =
            BTreeMap::new();
        let mut bound: BTreeMap<FileId, BTreeMap<Name, Import>> = BTreeMap::new();
        for line in uses {
            let file = line.at().file;
            let bound = bound.entry(file).or_default();
            let path = PathAt::of(line.path());
            let listed = line.names();
            let brings = listed.is_some();
            let given: Vec<(Slot, Name)> = (listed.into_iter().flatten())
                .map(|name| (name.at().slot, name.name().clone()))
                .collect();
            let at = files.span(NodeId {
                file,
                slot: path.head().0,
            });
            let scope = uses_in.get(&file).copied().unwrap_or(self.uses);
            let (wants, how) = (Only::<ModuleId>::default(), PathLookup::Plain);
            let refer = Refer {
                file,
                path,
                scope,
                wants,
                how,
            };
            let (mut names, got) = self.names_of(files, &refer);
            let module = self
                .scopes
                .of_file(file)
                .and_then(|scope| self.scopes.enclosing::<ModuleId>(scope));
            let from = module.map(Sym::from);
            let target = match got.now() {
                Some(Ok(target)) => target,
                missed => {
                    let why = missed.and_then(Result::err);
                    for (slot, is) in names {
                        self.put(files, file, slot, is);
                    }
                    // What it would bring in rests on the path's own error.
                    for (slot, _) in given {
                        let is = match &why {
                            Some(why) => Occurrence::Settled(Named::Missed(why.clone())),
                            None => Occurrence::Later(scope),
                        };
                        self.put(files, file, slot, is);
                    }
                    continue;
                }
            };
            let target_sym = target.symbol();
            if self.is_imported_target(target_sym, extra) && Some(target_sym) != from {
                let owner = module.unwrap_or(target);
                edges.entry(owner).or_default().entry(target).or_insert(at);
                (import_sites.entry(owner).or_default())
                    .entry(target)
                    .or_insert_with(|| line.at());
            }
            if !brings {
                // The path's last name is the module, or the clash it makes.
                let written = self.symbols.get(target.symbol()).name().clone();
                let import = Import::Module(target);
                if let Some((slot, is)) = names.last_mut()
                    && let Err(miss) = self.bind(bound, &written, import, from)
                {
                    *is = Occurrence::Settled(Named::Missed(
                        self.missed(files, file, *slot, &written, miss),
                    ));
                }
            }
            for (slot, is) in names {
                self.put(files, file, slot, is);
            }
            for (slot, written) in given {
                let found = Finder(&*self).member(target.symbol(), &written, Asker::from(module));
                let found = match found {
                    Resolution::Is(found) => self
                        .bind(bound, &written, Import::Name(found), from)
                        .map_or_else(Resolution::Missed, |()| Resolution::Is(found)),
                    other @ (Resolution::Missed(_) | Resolution::Later) => other,
                };
                let missed = |miss| self.missed(files, file, slot, &written, miss);
                let is = found.missed_as(missed).occurrence(scope);
                self.put(files, file, slot, is);
            }
        }
        for (file, scope) in imports {
            let bound = bound.remove(&file).unwrap_or_default();
            scope.link(&mut self.scopes, FileImports(bound));
        }
        self.imports = import_sites;
        self.import_cycles(edges);
    }

    /// Whether `target_sym` is a design folder or a module under `extra` that
    /// counts as an import edge between folders.
    fn is_imported_target(&self, target_sym: Sym, extra: Option<ModuleId>) -> bool {
        if self.symbols.get(target_sym).realm() == Realm::Design {
            return true;
        }
        self.symbols.is_design(self.root)
            && extra.is_some_and(|extra| {
                let mut at = target_sym;
                while let Some(up) = at.above(&self.symbols) {
                    if up == extra.symbol() {
                        return true;
                    }
                    at = up;
                }
                false
            })
    }

    /// Reports the folders that import each other, each cycle once.
    fn import_cycles(&mut self, edges: BTreeMap<ModuleId, BTreeMap<ModuleId, Span>>) {
        let imports = Imports {
            edges,
            symbols: &self.symbols,
        };
        let starts = imports.edges.keys().copied();
        for (_, why) in imports.cycles(starts) {
            self.scopes.cycle(why);
        }
    }

    /// Binds what a `use` brings into its file under the name `written`
    /// among the file's imports `bound`. One it binds by that name already
    /// stays.
    ///
    /// # Errors
    /// The file sees the name as something else already, or the name is a
    /// word of the language.
    fn bind(
        &self,
        bound: &mut BTreeMap<Name, Import>,
        written: &Name,
        import: Import,
        from: Option<Sym>,
    ) -> Result<(), Miss> {
        let (target, module) = (import.symbol(), import.name().is_none());
        let symbols = &self.symbols;
        if let Some(word) = FormLocal::reserved(written) {
            let by = WordUse::Brings(target);
            // A declaration by the word has that error already.
            let broken = symbols.sound(target).err().cloned();
            return Err(broken.map_or(Miss::Word { word, by }, Miss::Broken));
        }
        let clash = |with| Miss::Clash { with };
        let other = |found: &Sym| *found != target;
        let folder = |found: &Sym| other(found) && ModuleId::of(*found).is_some();
        let own = from
            .and_then(|from| symbols.child(from, written))
            .filter(other);
        // A std module's name is not also a folder the file sees.
        let seen = || {
            let std = module && symbols.get(target).realm() != Realm::Design;
            let from = from.filter(|_| std)?;
            let itself = Some(from).filter(|from| symbols.get(*from).name() == written);
            let beside = from
                .above(symbols)
                .and_then(|up| symbols.child(up, written));
            let top = symbols.child(self.root, written);
            itself.or(beside).or(top).filter(folder)
        };
        if let Some(with) = own.or_else(seen) {
            return Err(clash(with));
        }
        let first = *bound.entry(written.clone()).or_insert(import);
        let with = Some(first.symbol()).filter(other);
        with.map_or(Ok(()), |with| Err(clash(with)))
    }

    /// Resolves what each subset is written with, and lays out every enum.
    fn enums(&mut self, files: &Files, work: &Work) {
        let mut named: BTreeMap<EnumId, BTreeMap<SubsetId, (Vec<StateName>, Span)>> =
            BTreeMap::new();
        for (subset, of, names, at) in &work.subsets {
            let mut holds = Vec::new();
            for node in names {
                let NodeId { file, slot } = node.at();
                let written = node.name();
                let found = self.symbols.child(of.symbol(), written);
                let held = found.and_then(|found| Some((found, StateName::of(found)?)));
                holds.extend(held.map(|(_, held)| held));
                let is = held.map_or_else(
                    || {
                        let miss = Miss::NoMember { of: of.symbol() };
                        Occurrence::Settled(Named::Missed(
                            self.missed(files, file, slot, written, miss),
                        ))
                    },
                    |(found, _)| Occurrence::Settled(Named::Names(found)),
                );
                self.put(files, file, slot, is);
            }
            let of = named.entry(*of).or_default();
            of.insert(*subset, (holds, *at));
        }
        let none = BTreeMap::new();
        for (of, head) in &work.enums {
            let named = named.get(of).unwrap_or(&none);
            self.layouts
                .lay_enum(*of, head.clone(), named, &self.symbols);
        }
    }

    /// Resolves a machine's own line: its component, the state it runs
    /// over and the collection it runs an instance for each member of.
    /// What the state is read of through a type, and the machine's states,
    /// are the later stage's. Gives the link to its component where that
    /// rests on a type.
    fn machine(&mut self, files: &Files, machine: MachineWork) -> Option<Linking<ComponentId>> {
        let file = machine.file;
        let refer = |path: &PathAt, scope: ScopeId, wants: AnyPlace| {
            let (path, how) = (path.clone(), PathLookup::Plain);
            Refer {
                file,
                path,
                scope,
                wants,
                how,
            }
        };
        let link = machine.link.and_then(|linking| self.link(files, linking));
        // The stage that reads types takes these two up from the machine's line.
        if let Some(each) = &machine.each {
            let any = AnyPlace::of(Wants::Any);
            drop(self.refer(files, &refer(each, machine.outer, any)));
        }
        let (over, scope) = &machine.over;
        let any = AnyPlace::of(Wants::Any);
        drop(self.refer(files, &refer(over, *scope, any)));
        link
    }

    /// Resolves the unit written against each number, among units only.
    fn units(&mut self, files: &Files, work: &Work) {
        for (node, scope) in &work.units {
            let NodeId { file, slot } = node.at();
            let written = node.name();
            let found = self.unit(*scope, written);
            let missed = |miss| self.missed(files, file, slot, written, miss);
            let is = found.missed_as(missed).occurrence(*scope);
            self.put(files, file, slot, is);
        }
    }

    /// Resolves the name after each rule's `by`.
    fn members(&mut self, files: &Files, work: &Work, items: &Known) {
        let of = items.discharge.enumeration();
        for node in &work.bys {
            let NodeId { file, slot } = node.at();
            let written = node.name();
            let is = if let Some(found) = self.symbols.state(of, written) {
                Occurrence::Settled(Named::Names(found))
            } else if written.as_str() == "assumption" {
                let what = "no rule is shown `by assumption`: write a plain rule for what the \
                            design says, which is part of what a function with no body is, or \
                            `via fact { of = …, source = \"…\" }` under the rule for what is so \
                            outside the design";
                let at = files.span(NodeId { file, slot });
                let code = error_code!(NamesCode::Unresolved);
                Occurrence::Settled(Named::Missed(Reported::new(code, at, what.into())))
            } else {
                let miss = Miss::NoMember { of: of.symbol() };
                Occurrence::Settled(Named::Missed(self.missed(files, file, slot, written, miss)))
            };
            self.put(files, file, slot, is);
        }
    }

    /// Gives every name and member the walk did not reach a state. In a
    /// file with an error of its own, it stands on a line that did not
    /// read. In a file that read clean, it is a fault of the walk.
    fn rest(&mut self, files: &Files) {
        let mut left = Vec::new();
        for (file, source) in files.parsed().sources() {
            let clean = Diags::of(source.file()).clean();
            for slot in source.file().name_slots() {
                let node = NodeId { file, slot };
                if self.occurrences.get(node).is_none() {
                    left.push((node, clean));
                }
            }
        }
        for (node, clean) in left {
            let is = if clean {
                let what = "the checker gave this name no state";
                let at = files.span(node);
                let code = error_code!(NamesCode::Internal);
                Occurrence::Settled(Named::Fault(Reported::new(code, at, what.into())))
            } else {
                Occurrence::Settled(Named::Unread)
            };
            self.put(files, node.file, node.slot, is);
        }
    }
}

/// The type parameters that the arguments given `head` stand for: a
/// subset's are its enum's.
fn type_params(head: Sym, symbols: &Symbols) -> &[TypeParamId] {
    let subset = SubsetId::of(head).map(|of| Generic::Enum(symbols.owner(of)));
    let of = subset.or_else(|| Generic::of(head));
    of.map_or(&[], |of| symbols.under::<TypeParamId>(of))
}

/// Each holder as written, with the type of each spread and include
/// resolved by `head`.
fn written<H: Ord, M>(
    found: BTreeMap<H, WalkFound<M>>,
    head: &mut impl FnMut(TypePath) -> Result<TakenType, Reported>,
) -> BTreeMap<H, Written<M>> {
    let mut slot = |slot: Slotted<M>| slot.into_slot(&mut *head);
    let mut holder = |(holder, found): (H, WalkFound<M>)| {
        let found = found.map(|(slots, open)| (slots.into_iter().map(&mut slot).collect(), open));
        (holder, found)
    };
    found.into_iter().map(&mut holder).collect()
}

/// The module at `steps` under `root`, declared with each folder on the
/// way where it is not yet.
fn module(symbols: &mut Symbols, root: ModuleId, folder: &FolderPath, realm: Realm) -> ModuleId {
    folder.names().iter().fold(root, |at, step| {
        let known = symbols.named::<ModuleId>(ModuleOwner::from(at), step);
        known.unwrap_or_else(|| {
            let owner = ModuleOwner::from(at);
            let (folder, _) = symbols.declare(step.clone(), owner, (), realm, Vis::Exported);
            folder
        })
    })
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
    let Resolution::Is(head) = &head else {
        return matches!(head, Resolution::Missed(_));
    };
    if symbols.broken(*head).is_some() {
        return true;
    }
    let Some(form) = TypeForm::of(*head) else {
        return false;
    };
    let own = |of: RecordId| items.names.role(of.symbol()).is_some();
    !(count == 1 && form.as_record().is_some_and(own))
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
        let to = self.edges.get(&node).into_iter().flatten();
        to.map(|(to, at)| (*to, *at))
    }
}

impl Cycles for Imports<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[ModuleId]) -> CitedText<Cited> {
        CitedText::new()
            .text("the folders import each other: ")
            .then(&said(cycle, self.symbols))
    }
}
