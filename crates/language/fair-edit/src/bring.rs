//! Nodes that go into another file, of their own design or of one that it
//! imports. Each name they write is asked where its declaration stands once
//! they went, and is spelled for the file that takes them, with the `use`
//! lines it then needs. What each name meant before is kept, so the design
//! they went into is held to mean the same.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, DesignPath, FolderPath, Name, NodeKey, NodePath};
use fair_lang_base::Span;
use fair_names::standard::EXTRA;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::{Brings, Lines, NodeRef, PartKind, PutAt, TopRun};

use crate::edit::{Drafts, unread};
use crate::files::DesignFiles;
use crate::keyed::Keyed;
use crate::name::NodeName;
use crate::refused::{Error, Labelled, Refusal};

/// The first step of the path of what std declares, or a library under it.
const STD: &str = "std";

/// Nodes of one design to bring into a file of another.
#[derive(Clone, Copy)]
pub struct Bring<'b> {
    /// The design that holds them, and what its names mean.
    pub from: (&'b Keyed, &'b Modelled),
    /// The nodes, each at the top of a file.
    pub nodes: &'b [NodeName],
    /// The name by which that design imports the one that takes them, if it does.
    pub own: Option<&'b Name>,
    /// The file that takes them, made where there is none.
    pub to: &'b DesignPath,
}

/// A name that would mean something else once the nodes went.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rebound {
    /// The node that writes it.
    pub within: Labelled,
    /// What it meant.
    pub was: NodePath,
    /// What it would mean.
    pub is: NodePath,
}

fair_base::words!(Rebound: Cited { Rebound { within, was, is } => [
    then(within), " (", cite(is), " for ", cite(was), ")",
] });

/// Why nodes of a design do not go into a file of another.
#[derive(Clone, Debug)]
pub enum Unbrought {
    /// The name names no node of the design that should hold it.
    NoNode(NodeName),
    /// The node is a section, or stands under another node.
    NotTopLevel(NodeName),
    /// The nodes that they name and that stay behind.
    Stays(Vec<NodePath>),
    /// The libraries that they name and that the design that takes them does not import.
    NoLibrary(Vec<Name>),
    /// The folder that takes them holds something of this name.
    NameTaken(NodePath),
    /// Names that would mean something else.
    Rebound(Vec<Rebound>),
    /// The edit is refused.
    Edit(Error),
}

fair_base::error!(Unbrought: Cited {
    Unbrought::NoNode(name) => [cite(name), " names no node of the design that should hold it"],
    Unbrought::NotTopLevel(name) => [cite(name), " is no node at the top of a file"],
    Unbrought::Stays(paths) => ["they name nodes that stay behind: ", each(paths, ", ", |path| [cite(path)])],
    Unbrought::NoLibrary(names) => [
        "they name libraries that the design does not import: ", each(names, ", ", |name| [cite(&NodePath::under([], name.clone()))]),
    ],
    Unbrought::NameTaken(path) => ["the folder holds ", cite(path), " already"],
    Unbrought::Rebound(names) => ["names would mean something else: ", each(names, ", ", |one| [then(one)])],
    Unbrought::Edit(why) => [source(why)],
});

impl From<Error> for Unbrought {
    fn from(why: Error) -> Unbrought {
        Unbrought::Edit(why)
    }
}

/// What the names of one path mean, step by step, a folder before another
/// name left out, and none for a name that means nothing known.
type Meant = Vec<Option<NodePath>>;

/// What the design that took the nodes is to hold: what every name of each
/// of its files is to mean, and the nodes that went.
#[derive(Clone, Debug, Default)]
pub struct Went {
    meant: BTreeMap<DesignPath, Vec<Meant>>,
    to: Option<DesignPath>,
    /// Each node that went, and each under it, in the order they are written.
    nodes: Vec<Option<NodeKey>>,
}

/// A design and what each name that its files write means.
struct Read<'r> {
    keyed: &'r Keyed,
    model: &'r Modelled,
    names: BTreeMap<NodeRef, Declared<'r, Any>>,
}

/// One path as a file writes it.
struct Written {
    at: Span,
    steps: Vec<NodeRef>,
}

impl<'r> Read<'r> {
    fn of((keyed, model): (&'r Keyed, &'r Modelled)) -> Read<'r> {
        let named = model.names_written().filter(|(_, is)| !is.declares);
        Read {
            keyed,
            model,
            names: named.map(|(named, is)| (is.node, named)).collect(),
        }
    }

    /// Each path that the nodes of the file `path` write, in order.
    fn paths(&self, path: &DesignPath) -> Vec<Written> {
        let Some(file) = self.keyed.tree(path) else {
            return Vec::new();
        };
        let paths = self.keyed.parsed().language().edit(file).paths();
        let mut written: Vec<Written> = (paths.into_iter())
            .filter_map(|steps| {
                let at = self.keyed.parsed().span(*steps.first()?)?;
                self.keyed.outline().innermost(at)?;
                Some(Written { at, steps })
            })
            .collect();
        written.sort_by_key(|one| one.at.start());
        written
    }

    /// What each step of `written` names.
    fn named(&self, written: &Written) -> Vec<Option<Declared<'r, Any>>> {
        (written.steps.iter())
            .map(|step| self.names.get(step).copied())
            .collect()
    }

    /// The key of the node that `named`, which no folder is, is declared in at the top of its file.
    fn key_of(&self, named: Declared<'_, Any>) -> Option<NodeKey> {
        self.keyed.key_of(top(named)?.at()?)
    }

    /// Whether the folder `folder` declares `name` by something other than one of the nodes `gone`.
    fn declares(&self, folder: &FolderPath, name: &Name, gone: &BTreeSet<NodeKey>) -> bool {
        let names = self.model.signed().names();
        let steps: Vec<Name> = folder.names().iter().chain([name]).cloned().collect();
        names.reach(&steps).is_some_and(|sym| {
            let key = (names.symbols().node(sym)).and_then(|node| self.keyed.key_of(node));
            key.is_none_or(|key| !gone.contains(&key))
        })
    }
}

fn is_folder(named: Declared<'_, Any>) -> bool {
    named.as_kind::<kind::Module>().is_some()
}

/// The declaration that `named` is or stands under, directly in a folder.
fn top(named: Declared<'_, Any>) -> Option<Declared<'_, Any>> {
    let mut at = named;
    while let Some(above) = at.above().filter(|above| !is_folder(*above)) {
        at = above;
    }
    at.above().is_some().then_some(at)
}

/// Where something that a name means stands once the nodes went.
enum Stands {
    /// In a folder of the design that takes them.
    Folder(FolderPath),
    /// In std or in a library.
    Library,
    /// In the design they come from, which stays behind.
    Behind,
}

/// The way of the nodes: the design they come from, and where they go.
struct Way<'r> {
    from: &'r Read<'r>,
    own: Option<&'r Name>,
    /// Whether the design they come from takes them.
    stays_home: bool,
    nodes: BTreeSet<NodeKey>,
    to: &'r DesignPath,
}

impl Way<'_> {
    /// The path of `named` once the nodes went, and whose it is then.
    fn path(&self, named: Declared<'_, Any>) -> (NodePath, Stands) {
        let path = named.path();
        let went = (!is_folder(named))
            .then(|| self.from.key_of(named))
            .flatten();
        if let Some(top) = top(named).filter(|_| went.is_some_and(|key| self.nodes.contains(&key)))
        {
            let above = top.path().steps().len().saturating_sub(1);
            let kept = path.steps().get(above..).unwrap_or_default();
            let to = self.to.folder();
            let steps = to.names().iter().chain(kept).cloned().collect();
            return (
                NodePath::of(steps).unwrap_or(path),
                Stands::Folder(to.clone()),
            );
        }
        let (rest, stands) = match (path.steps(), self.own) {
            ([std, extra, library, rest @ ..], Some(own))
                if std.as_str() == STD && extra.as_str() == EXTRA && library == own =>
            {
                (rest, None)
            }
            ([std, ..], _) if std.as_str() == STD => (path.steps(), Some(Stands::Library)),
            _ if self.stays_home => (path.steps(), None),
            _ => (path.steps(), Some(Stands::Behind)),
        };
        let Some(stands) = stands else {
            let folder = match top(named).filter(|_| !is_folder(named)) {
                // The folder that declares it has the steps before those from its top node down.
                Some(top) => {
                    let above = top.path().steps().len().saturating_sub(1);
                    let under = path.steps().len().saturating_sub(above);
                    rest.get(..rest.len().saturating_sub(under))
                        .unwrap_or_default()
                }
                None => rest,
            };
            let folder = FolderPath::of(folder.iter().cloned());
            let path = NodePath::of(rest.to_vec()).unwrap_or(path);
            return (path, Stands::Folder(folder));
        };
        (path, stands)
    }

    /// What the names of `written` mean once the nodes went.
    fn meant(&self, read: &Read<'_>, written: &Written) -> Meant {
        meant(read, written, |named| self.path(named).0)
    }
}

/// What the names of `written` mean, each by the path that `path` gives.
fn meant(
    read: &Read<'_>,
    written: &Written,
    path: impl Fn(Declared<'_, Any>) -> NodePath,
) -> Meant {
    let named = read.named(written);
    let last = named.len().saturating_sub(1);
    (named.into_iter().enumerate())
        .filter(|(at, named)| *at == last || !named.is_some_and(is_folder))
        .map(|(_, named)| named.map(&path))
        .collect()
}

/// A node that lines name and that stands in a folder of the design that
/// takes them, with the step that names it where that is spelled anew.
struct Need {
    step: Option<NodeRef>,
    folder: FolderPath,
    name: Name,
}

/// What lines need of the file that is to hold them.
#[derive(Default)]
struct Needs {
    nodes: Vec<Need>,
    /// Each path that ends at a folder, with the folder.
    folders: Vec<(NodeRef, FolderPath)>,
    /// What `use` lines bring of std and of libraries.
    lines: BTreeSet<(FolderPath, Option<Name>)>,
    /// What they name that stays behind.
    behind: BTreeSet<NodePath>,
    /// Each library they name.
    libraries: BTreeSet<Name>,
}

/// How the names of lines are written for a file, and what it is to import.
struct Spelled {
    names: Vec<(NodeRef, Vec<Name>)>,
    imports: BTreeSet<(FolderPath, Option<Name>)>,
}

/// The `use` line of `uses` that brings `name`, which means what `path` says, and what it brings of it.
fn brought(uses: &[Brings], name: &Name, path: &NodePath) -> Option<(FolderPath, Option<Name>)> {
    fn declared(steps: &[Name]) -> &[Name] {
        match steps.split_first() {
            Some((std, rest)) if std.as_str() == STD => rest,
            _ => steps,
        }
    }
    let path = declared(path.steps());
    uses.iter().find_map(|one| {
        let from = declared(one.from.names());
        let brings = match &one.names {
            Some(names) => {
                let whole = path.split_last().is_some_and(|(_, above)| above == from);
                (whole && names.contains(name)).then(|| Some(name.clone()))
            }
            None => (path == from && from.last() == Some(name)).then_some(None),
        };
        Some((one.from.clone(), brings?))
    })
}

impl Needs {
    /// Adds what the paths `written` of the file `file`, which holds the `use` lines `uses`, need in
    /// a file of the folder `at`. Where `readers`, only the names of the nodes that went are asked.
    fn add<'w>(
        &mut self,
        way: &Way<'_>,
        (file, uses): (&DesignPath, &[Brings]),
        written: impl IntoIterator<Item = &'w Written>,
        at: &FolderPath,
        readers: bool,
    ) {
        let needs = self;
        for one in written {
            let named = way.from.named(one);
            let folders = (named.iter())
                .take_while(|named| named.is_some_and(is_folder))
                .count();
            let (Some(step), Some(Some(means))) = (one.steps.get(folders), named.get(folders))
            else {
                let last = one.steps.last().zip(named.last().copied().flatten());
                if let Some((step, folder)) = last.filter(|_| folders == named.len() && !readers) {
                    needs.folder(way, uses, one, (*step, folder));
                }
                continue;
            };
            let Some(top) = top(*means) else { continue };
            let went = (way.from.key_of(top)).is_some_and(|key| way.nodes.contains(&key));
            if readers && !went {
                continue;
            }
            let (path, stands) = way.path(top);
            let is_top = top == *means;
            // A variant written alone is read of an enum that the file sees.
            let seen = || {
                let here =
                    top.path().steps().split_last().is_some_and(|(_, above)| {
                        above.is_empty() || above == file.folder().names()
                    });
                here || brought(uses, top.name(), &top.path()).is_some()
            };
            let by_variant = || top.as_kind::<kind::Enum>().is_some() && seen();
            match stands {
                Stands::Behind => {
                    needs.behind.insert(path);
                }
                Stands::Folder(folder) if is_top => {
                    let written = one.steps.get(..folders).unwrap_or_default();
                    // A name written with its whole folder reads the same in every file.
                    let whole = way.stays_home && folders > 0 && folder != *at && !went;
                    if whole && way.from.spells(written, &folder) {
                        continue;
                    }
                    needs.nodes.push(Need {
                        step: Some(*step),
                        folder,
                        name: top.name().clone(),
                    });
                }
                Stands::Folder(folder) => {
                    if folder != *at && by_variant() {
                        needs.nodes.push(Need {
                            step: None,
                            folder,
                            name: top.name().clone(),
                        });
                    }
                }
                Stands::Library => {
                    needs.library(top);
                    let head = named.first().copied().flatten().unwrap_or(top);
                    let head = if is_top { head } else { top };
                    needs.lines.extend(brought(uses, head.name(), &head.path()));
                }
            }
        }
    }

    /// Takes the path `written`, whose last step `step` names the folder `folder`.
    fn folder(
        &mut self,
        way: &Way<'_>,
        uses: &[Brings],
        written: &Written,
        (step, folder): (NodeRef, Declared<'_, Any>),
    ) {
        match way.path(folder) {
            (path, Stands::Behind) => {
                self.behind.insert(path);
            }
            (_, Stands::Folder(to)) => {
                if !(way.stays_home && way.from.spells(&written.steps, &to)) {
                    self.folders.push((step, to));
                }
            }
            (_, Stands::Library) => {
                self.library(folder);
                let head = way.from.named(written).first().copied().flatten();
                let head = head.unwrap_or(folder);
                self.lines.extend(brought(uses, head.name(), &head.path()));
            }
        }
    }

    /// Notes the library that declares `named`, where the design imports one that does.
    fn library(&mut self, named: Declared<'_, Any>) {
        if let [_, _, library, ..] = named.path().steps()
            && named.is_imported()
        {
            self.libraries.insert(library.clone());
        }
    }

    /// How each name is written in the file `file` of `into`, which holds `uses` and to which the
    /// nodes named `coming` come, once the nodes `gone` left: bare, with a `use` line where another
    /// folder declares it, and with its folder where the bare name would be from two.
    fn spelled(
        self,
        into: &Read<'_>,
        (file, uses): (&DesignPath, &[Brings]),
        coming: &BTreeSet<Name>,
        gone: &BTreeSet<NodeKey>,
    ) -> Spelled {
        let at = file.folder();
        let mut from: BTreeMap<Name, BTreeSet<FolderPath>> = BTreeMap::new();
        for need in &self.nodes {
            from.entry(need.name.clone())
                .or_default()
                .insert(need.folder.clone());
        }
        for (line, name) in &self.lines {
            let name = name.clone().or_else(|| line.names().last().cloned());
            if let Some(name) = name {
                from.entry(name).or_default().insert(line.clone());
            }
        }
        for (name, folders) in &mut from {
            for folder in [at, &FolderPath::top()] {
                if into.declares(folder, name, gone) {
                    folders.insert(folder.clone());
                }
            }
            if coming.contains(name) {
                folders.insert(at.clone());
            }
            let here = (uses.iter()).filter(|one| match &one.names {
                Some(names) => names.contains(name),
                None => one.from.names().last() == Some(name),
            });
            folders.extend(here.map(|one| one.from.clone()));
        }
        let clashes = |name: &Name| from.get(name).is_some_and(|folders| folders.len() > 1);
        let mut spelled = Spelled {
            names: Vec::new(),
            imports: self.lines,
        };
        for Need { step, folder, name } in self.nodes {
            let elsewhere = folder != *at && folder != FolderPath::top();
            let whole = elsewhere && clashes(&name);
            let by = if whole {
                folder.names().to_vec()
            } else {
                Vec::new()
            };
            spelled.names.extend(step.map(|step| (step, by)));
            if elsewhere && !whole {
                spelled.imports.insert((folder, Some(name)));
            }
        }
        for (step, folder) in self.folders {
            let above = folder.names().split_last().map(|(_, above)| above.to_vec());
            spelled.names.extend(above.map(|above| (step, above)));
        }
        spelled
    }
}

impl Read<'_> {
    /// Whether the names at `steps` are those of the folder `folder`.
    fn spells(&self, steps: &[NodeRef], folder: &FolderPath) -> bool {
        let names = steps.iter().map(|step| self.keyed.parsed().name_at(*step));
        names.eq(folder.names().iter().map(Some))
    }

    /// Whether the design imports the library `name`.
    fn imports(&self, name: &Name) -> bool {
        let names = self.model.signed().names();
        let extra = EXTRA
            .parse()
            .ok()
            .and_then(|extra| names.std_module(&extra));
        extra.is_some_and(|extra| names.symbols().child(extra, name).is_some())
    }

    /// The `use` lines of the file `path`.
    fn uses(&self, path: &DesignPath) -> Vec<Brings> {
        let file = self.keyed.tree(path);
        file.map_or_else(Vec::new, |file| {
            self.keyed.parsed().language().edit(file).uses()
        })
    }

    /// The file of the top-level node `key`, and the bytes it is written over with what is under it.
    fn written_over(&self, key: NodeKey) -> Option<(&DesignPath, Span)> {
        let node = self.keyed.outline_of(key)?;
        Some((node.file(), node.span()?))
    }
}

/// Whether `span` starts within `over`.
fn is_in(span: Span, over: Span) -> bool {
    span.file() == over.file() && over.start() <= span.start() && span.start() < over.end()
}

/// Lines of nodes that went, with what the file that takes them is to import.
struct Gone {
    lines: Vec<Lines>,
    imports: BTreeSet<(FolderPath, Option<Name>)>,
}

impl Gone {
    /// Puts the lines at the end of the file `to` of `drafts`.
    fn put(&self, to: &DesignPath, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let draft = drafts.of(to);
        for (folder, name) in &self.imports {
            draft.import(folder, name.as_ref());
        }
        let mut lines = self.lines.iter();
        lines.try_for_each(|lines| (draft.put(PutAt::End, lines)).map_err(|why| unread(&why)))
    }
}

/// Writes each name of `names` as it is spelled.
fn spell(names: Vec<(NodeRef, Vec<Name>)>, drafts: &mut Drafts<'_>) -> Result<(), Error> {
    for (step, by) in names {
        let Some(path) = drafts.path(step) else {
            continue;
        };
        (drafts.of(&path).qualify(step, &by)).map_err(|why| unread(&why))?;
    }
    Ok(())
}

impl Way<'_> {
    /// The file of each node that goes, and the bytes it is written over, in the order they go.
    fn spans<'k>(&'k self, keys: &'k [NodeKey]) -> impl Iterator<Item = (&'k DesignPath, Span)> {
        keys.iter().filter_map(|key| self.from.written_over(*key))
    }

    /// What the nodes `keys` need where they go.
    fn needs(&self, keys: &[NodeKey]) -> Needs {
        let mut needs = Needs::default();
        for (file, over) in self.spans(keys) {
            let (uses, paths) = (self.from.uses(file), self.from.paths(file));
            let written = paths.iter().filter(|one| is_in(one.at, over));
            needs.add(self, (file, &uses), written, self.to.folder(), false);
        }
        needs
    }

    /// Takes the nodes `keys` out of their files in `drafts`, or copies them where they stay there,
    /// each name written as the file of `into` that takes them is to hold it.
    fn lines(
        &self,
        keys: &[NodeKey],
        needs: Needs,
        into: &Read<'_>,
        drafts: &mut Drafts<'_>,
    ) -> Result<Gone, Error> {
        let uses = self.without_gone(keys, into.uses(self.to));
        let coming = (keys.iter())
            .filter_map(|key| self.from.keyed.own_name(*key))
            .collect();
        let Spelled { names, imports } =
            needs.spelled(into, (self.to, &uses), &coming, &self.nodes);
        spell(names, drafts)?;
        let mut lines = Vec::new();
        for key in keys {
            let (file, node) = self.from.keyed.slot(*key)?;
            let draft = drafts.of(&file);
            let run = TopRun::Node(node);
            let taken = if self.stays_home {
                draft.take(run)
            } else {
                draft.lines(run)
            };
            lines.push(taken.map_err(|why| unread(&why))?);
        }
        Ok(Gone { lines, imports })
    }

    /// `uses` without what they bring of the nodes `keys` from where they were.
    fn without_gone(&self, keys: &[NodeKey], mut uses: Vec<Brings>) -> Vec<Brings> {
        if self.stays_home {
            for (key, (file, _)) in keys.iter().zip(self.spans(keys)) {
                let name = self.from.keyed.own_name(*key);
                for one in uses.iter_mut().filter(|one| one.from == *file.folder()) {
                    let names = one.names.iter_mut();
                    names.for_each(|names| names.retain(|held| Some(held) != name.as_ref()));
                }
            }
        }
        uses
    }

    /// Writes each name of the nodes `keys` in the rest of their design for where they went.
    fn follow(&self, keys: &[NodeKey], drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let moved: Vec<(FolderPath, Option<Name>, Span)> = (keys.iter().zip(self.spans(keys)))
            .map(|(key, (file, over))| {
                let name = self.from.keyed.own_name(*key);
                (file.folder().clone(), name, over)
            })
            .filter(|(folder, _, _)| folder != self.to.folder())
            .collect();
        if moved.is_empty() {
            return Ok(());
        }
        for sheet in self.from.keyed.sheets() {
            let path = sheet.path;
            let (uses, paths) = (self.from.uses(path), self.from.paths(path));
            let rest =
                (paths.iter()).filter(|one| !moved.iter().any(|(.., over)| is_in(one.at, *over)));
            let mut needs = Needs::default();
            needs.add(self, (path, &uses), rest, path.folder(), true);
            for (folder, name, _) in &moved {
                let brings = |one: &Brings| {
                    let names = one.names.as_ref().zip(name.as_ref());
                    one.from == *folder && names.is_some_and(|(names, name)| names.contains(name))
                };
                if let Some(name) = name.as_ref().filter(|_| uses.iter().any(brings)) {
                    drafts.of(path).unuse(folder, name);
                }
            }
            let uses = self.without_gone(keys, uses);
            let spelled = needs.spelled(self.from, (path, &uses), &BTreeSet::new(), &self.nodes);
            spell(spelled.names, drafts)?;
            for (folder, name) in spelled.imports {
                drafts.of(path).import(&folder, name.as_ref());
            }
        }
        Ok(())
    }

    /// What `into` is to hold once the nodes `keys` went.
    fn went(&self, keys: &[NodeKey], into: &Read<'_>) -> Went {
        let over: Vec<(&DesignPath, Span)> = self.spans(keys).collect();
        let leaves =
            |one: &Written| self.stays_home && over.iter().any(|(_, over)| is_in(one.at, *over));
        let mut all: BTreeMap<DesignPath, Vec<Meant>> = BTreeMap::new();
        for sheet in into.keyed.sheets() {
            let kept = into
                .paths(sheet.path)
                .into_iter()
                .filter(|one| !leaves(one));
            let kept = kept.map(|one| {
                if self.stays_home {
                    self.meant(into, &one)
                } else {
                    meant(into, &one, |named| named.path())
                }
            });
            all.insert(sheet.path.clone(), kept.collect());
        }
        let mut nodes = Vec::new();
        for (file, over) in over {
            let paths = self.from.paths(file);
            let coming = paths.iter().filter(|one| is_in(one.at, over));
            let coming = coming.map(|one| self.meant(self.from, one));
            all.entry(self.to.clone()).or_default().extend(coming);
            let under = self.from.keyed.outline_in(file);
            let under = under.filter(|node| node.span().is_some_and(|at| is_in(at, over)));
            nodes.extend(under.map(|node| self.from.keyed.key_at(node.at())));
        }
        Went {
            meant: all,
            to: Some(self.to.clone()),
            nodes,
        }
    }
}

impl Keyed {
    /// The name of its own that the node `key` has.
    fn own_name(&self, key: NodeKey) -> Option<Name> {
        Some(self.node(key)?.label.path()?.last().clone())
    }

    /// This design's files with the nodes that `asked` names at the end of
    /// its file, each name they write spelled for it and the `use` lines
    /// they need added, and the ids table followed to them. `model` is what
    /// this design's names mean. The design read from the files is to be held
    /// to the [`Went`] with [`Keyed::rebound`].
    ///
    /// # Errors
    /// The nodes do not go there, or the result does not write.
    pub fn bring(
        &self,
        model: &Modelled,
        asked: &Bring<'_>,
    ) -> Result<(DesignFiles, Went), Unbrought> {
        let (from, _) = asked.from;
        let mut keys = Vec::new();
        for name in asked.nodes {
            let Ok(key) = from.named(name) else {
                return Err(Unbrought::NoNode(name.clone()));
            };
            let (_, part) = from.part_of(key)?;
            if !part.top_level() || part.kind == PartKind::Via {
                return Err(Unbrought::NotTopLevel(name.clone()));
            }
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        let (read, into) = (Read::of(asked.from), Read::of((self, model)));
        let way = Way {
            from: &read,
            own: asked.own,
            stays_home: false,
            nodes: keys.iter().copied().collect(),
            to: asked.to,
        };
        let needs = way.needs(&keys);
        if !needs.behind.is_empty() {
            return Err(Unbrought::Stays(needs.behind.into_iter().collect()));
        }
        let lacks = (needs.libraries.iter()).filter(|name| !into.imports(name));
        let lacks: Vec<Name> = lacks.cloned().collect();
        if !lacks.is_empty() {
            return Err(Unbrought::NoLibrary(lacks));
        }
        let folder = asked.to.folder();
        let mut coming = BTreeSet::new();
        for name in keys.iter().filter_map(|key| from.own_name(*key)) {
            if into.declares(folder, &name, &BTreeSet::new()) || !coming.insert(name.clone()) {
                let path = NodePath::under(folder.names().iter().cloned(), name);
                return Err(Unbrought::NameTaken(path));
            }
        }
        let went = way.went(&keys, &into);
        let gone = way.lines(&keys, needs, &into, &mut Drafts::new(from))?;
        let mut drafts = Drafts::new(self);
        gone.put(asked.to, &mut drafts)?;
        Ok((self.drafted(drafts)?, went))
    }

    /// Moves the top-level node `key` to the end of the file `to` in
    /// `drafts`, each name that it writes and each name of it written for
    /// where it then stands, with the `use` lines they need.
    pub(crate) fn move_to(
        &self,
        model: &Modelled,
        key: NodeKey,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<Went, Error> {
        let (in_file, part) = self.part_of(key)?;
        if !part.top_level() {
            return Err(Error(Refusal::NotTopLevel(self.labelled(key))));
        }
        if in_file == to {
            return Err(Error(Refusal::InFileAlready {
                node: self.labelled(key),
                file: to.clone(),
            }));
        }
        let read = Read::of((self, model));
        let way = Way {
            from: &read,
            own: None,
            stays_home: true,
            nodes: BTreeSet::from([key]),
            to,
        };
        let gone = way.lines(&[key], way.needs(&[key]), &read, drafts)?;
        way.follow(&[key], drafts)?;
        gone.put(to, drafts)?;
        Ok(way.went(&[key], &read))
    }

    /// The names of this design, read from the files that nodes went into,
    /// that mean something else than `went` says, one of each node that
    /// writes one. `model` is what its names mean. A name that means nothing
    /// now is an error of the design's check.
    ///
    /// # Errors
    /// A file writes other names than it is to hold, or a node without a key writes one of them.
    pub fn rebound(&self, model: &Modelled, went: &Went) -> Result<Vec<Rebound>, Error> {
        let read = Read::of((self, model));
        let mut found: BTreeMap<(DesignPath, NodeKey), Rebound> = BTreeMap::new();
        for (path, meant_all) in &went.meant {
            let written = read.paths(path);
            if written.len() != meant_all.len() {
                return Err(Error(Refusal::OtherNames(path.clone())));
            }
            for (one, was) in written.iter().zip(meant_all) {
                let is = meant(&read, one, |named| named.path());
                // What is before a name can be written anew, and what is read of it stays.
                let mut steps = was.iter().rev().zip(is.iter().rev());
                let differs = steps.find_map(|(was, is)| {
                    let (was, is) = was.as_ref().zip(is.as_ref())?;
                    (was != is).then(|| (was.clone(), is.clone()))
                });
                let Some((was, is)) = differs else { continue };
                // A node whose row is in doubt has no key to say it by.
                let Some(within) = self.keyed_around(one.at) else {
                    return Err(Error(Refusal::OtherNames(path.clone())));
                };
                let key = self.ancestors(within).last().unwrap_or(within);
                let within = self.labelled(key);
                (found.entry((path.clone(), key))).or_insert(Rebound { within, was, is });
            }
        }
        Ok(found.into_values().collect())
    }

    /// Each node that came into this design as `went` says, with every node
    /// under it: its key where it was, and its key here.
    #[must_use]
    pub fn came(&self, went: &Went) -> Vec<(NodeKey, NodeKey)> {
        let here: Vec<_> = (went.to.iter())
            .flat_map(|to| self.outline_in(to))
            .map(|node| self.key_at(node.at()))
            .collect();
        let new = here.len().saturating_sub(went.nodes.len());
        (went.nodes.iter().zip(here.into_iter().skip(new)))
            .filter_map(|(was, is)| was.zip(is))
            .collect()
    }
}
