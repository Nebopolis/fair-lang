//! The design tool's reads of a design alone: a node and what names it, a
//! folder's exported nodes, a component's grants, the check of a region,
//! the design's shape, what the typer gives no type, what the prover said
//! of a rule, and the views, with what a caller adds through `Notes`. A
//! read is typed where its words arrive, and answers typed; `ReadAnswer`'s
//! `Display` is the one printer of an answer.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use fair_base::{
    DeclaredCode, DesignPath, FolderPath, Has, Located, Name, NodeKey, NodePath, PartKey,
};
use fair_edit::{Described, NodePart};
use fair_lang_base::{Diags, Span};
use fair_names::symbols::{Group as _, RecordId};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::flow::NotTaken;
use fair_syntax::Words;

use super::profile::{self, ProfileOptions};
use super::region::{Region, Regions};
use super::views::{Attribute, Marked};
use super::{
    Deliverable, Design, Error, Finding, LedgerRow, NodeLabel, NodeName, Notes, OpenItem, Part,
    PartKind, ProverLimits, part_kind,
};

/// A read of the design tool, read once from its words. Another design it
/// reads is a design the caller loaded.
#[derive(Clone, Debug)]
pub enum Query {
    /// A node as written, with its attributes in effect.
    Show(NodeName),
    /// Every name written that names a node.
    Refs(NodeName),
    /// The nodes folders export, each folder's in file and line order: each
    /// with its head line, or as the folder interface view renders it.
    Interface {
        /// The folders.
        folders: Vec<FolderPath>,
        /// How each exported node is shown.
        shown: Exports,
    },
    /// The ops a component's flows let it call.
    Grants(NodeName),
    /// How connected the design is and how much of it is prose.
    Shape {
        /// The region to count over, all of the design when none.
        region: Option<Region>,
        /// The count whose nodes to list.
        list: Option<Listed>,
    },
    /// The expressions the typer gives no type, as counts or each.
    Untyped {
        /// Each one, not the counts.
        list: bool,
    },
    /// What changed from this design to `after`.
    Diff(Design),
    /// What the design leaves open, the most rested on first.
    Open,
    /// What the prover said of a rule: each row of the check's ledger of it.
    Explain {
        /// The rule.
        rule: NodeName,
        /// Solver and timeline budget overrides.
        limits: ProverLimits,
    },
    /// Profile prover work, passes, theories, axioms, and timeline points across the design.
    Profile {
        /// Optional substring filter on file location or enclosing node path.
        filter: Option<String>,
        /// Maximum number of ranked goals to display (ignored when `all` is true).
        top: usize,
        /// Print every matched goal instead of only the top N.
        all: bool,
        /// Show only undecided or faulted goals.
        undecided: bool,
        /// Show detailed traces for goals taking at least this many milliseconds.
        min_ms: u64,
        /// Solver and timeline budget overrides.
        limits: ProverLimits,
    },
    /// Nodes as one reader receives them, each with the nodes under it.
    Render {
        /// The nodes.
        nodes: Vec<NodeName>,
        /// The reader.
        view: View,
    },
}

impl Query {
    /// Whether answering this query reads [`Notes`].
    #[must_use]
    pub const fn needs_notes(&self) -> bool {
        match self {
            Query::Render { view, .. } => view.needs_notes(),
            Query::Show(_)
            | Query::Refs(_)
            | Query::Interface { .. }
            | Query::Grants(_)
            | Query::Shape { .. }
            | Query::Untyped { .. }
            | Query::Diff(_)
            | Query::Open
            | Query::Explain { .. }
            | Query::Profile { .. } => false,
        }
    }
}

/// How a read of folders' interfaces shows each node they export.
#[derive(Clone, Copy, PartialEq, Eq, Debug, fair_base::Leaf)]
pub enum Exports {
    /// Its head line.
    Heads,
    /// Its prose and label, as the folder interface view renders it for a
    /// reader.
    View,
}

/// A count of a design's shape.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Counted {
    /// Leaf nodes references reach from a machine, a component, a flow, a public interface, or a public function.
    OnPath,
    /// Leaf nodes off that path that references reach from some rule.
    RuleOnly,
    /// A count whose nodes a read of the shape also lists.
    Listed(Listed),
    /// Machines whose events something brings.
    Brought,
    /// Machines a component owns.
    Owned,
    /// Ops flows carry that their receiver does not serve.
    Unserved,
    /// Effects with no reads, writes, do or rule.
    ProseEffects,
    /// Functions with no body, case or rule.
    ProseFns,
}

impl From<Listed> for Counted {
    fn from(listed: Listed) -> Counted {
        Counted::Listed(listed)
    }
}

impl Counted {
    /// What it counts, as a report labels it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Counted::OnPath => {
                "leaf nodes that references reach from a machine, a component, a flow, a public interface or a public function"
            }
            Counted::RuleOnly => "leaf nodes off that path that references reach from some rule",
            Counted::Listed(listed) => listed.label(),
            Counted::Brought => "machines whose events something brings",
            Counted::Owned => "machines a component owns",
            Counted::Unserved => {
                "ops flows carry that their receiver does not serve, as the flows check has it"
            }
            Counted::ProseEffects => "effects with no reads, writes, do or rule",
            Counted::ProseFns => "functions with no body, case or rule",
        }
    }
}

/// What a shape counts of a node of each kind: the prose count it adds.
struct Shaped {
    prose: Option<ProseCount>,
}

/// The count a node stated in prose adds, unless a rule under it or a
/// refined result states it.
#[derive(Clone, Copy)]
struct ProseCount {
    counted: Counted,
    unless_ruled: bool,
    unless_refined: bool,
}

impl Shaped {
    const OFF: Shaped = Shaped { prose: None };
}

#[fair_base::alike((K, C, R, D) in
    (part_kind::Effect, Counted::ProseEffects, true, false),
    (part_kind::Fn, Counted::ProseFns, true, true),
)]
impl Has<Shaped> for K {
    const FACTS: Shaped = Shaped {
        prose: Some(ProseCount {
            counted: C,
            unless_ruled: R,
            unless_refined: D,
        }),
    };
}

#[fair_base::alike(K in
    part_kind::Section, part_kind::Record, part_kind::Enum, part_kind::Type, part_kind::Unit,
    part_kind::Const, part_kind::Var, part_kind::Machine, part_kind::Transition, part_kind::Case,
    part_kind::Rule, part_kind::Interface, part_kind::Op, part_kind::Provision, part_kind::Provided,
    part_kind::Component, part_kind::Flow, part_kind::Via,
)]
impl Has<Shaped> for K {
    const FACTS: Shaped = Shaped::OFF;
}

/// A count of the shape whose nodes a read of the shape lists.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    fair_base::Leaf,
    strum::VariantArray,
    fair_base::SavedWord,
    fair_base::WordSchema,
)]
pub enum Listed {
    /// The leaves some node names that neither the control path nor a rule reaches.
    OffPath,
    /// The leaves no other node names.
    Unreferenced,
}

impl Listed {
    /// Every count a read lists, in the order a tool offers them.
    pub const ALL: &'static [Listed] = <Listed as strum::VariantArray>::VARIANTS;

    /// Its word, as a command line's fixed list of words takes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Listed::OffPath => "off_path",
            Listed::Unreferenced => "unreferenced",
        }
    }

    /// What it counts, as a report labels it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Listed::OffPath => "leaf nodes some node references, reached neither way",
            Listed::Unreferenced => "leaf nodes no other node references",
        }
    }
}

/// A `store.file` declaration whose resolved path duplicates another `store.file` in the design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateStoreFile {
    /// The `store.file` node inside the checked scope.
    pub file: NodeAt,
    /// Another `store.file` node declaring the same resolved path.
    pub other: NodeAt,
    /// The resolved path both `store.file` nodes share.
    pub path: String,
}

/// One `via` attribute (or `store.file` storage contract) attached to a design node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeVia {
    /// Normalized attribute name with leading `"std.core."`, `"std.observed."`, or `"std."`
    /// stripped (for example `"restrict"`, `"reject"`, `"must_use"`, `"outside"`, `"observed"`,
    /// `"fact"`, `"wire"`, `"wire_name"`, `"clock.limit"`, `"store.file"`, `"cost.table"`,
    /// `"cost.budget"`, `"cost.tolerate"`).
    pub name: String,
    /// Written text of the attribute clause or storage declaration head.
    pub text: String,
}

/// Structural design hygiene findings over a folder scope, used by adopted crates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScopeHygiene {
    /// Referenced leaf nodes reached from neither an on-path root nor a rule.
    pub off_path: Vec<NodeAt>,
    /// Leaf nodes no other node references.
    pub unreferenced: Vec<NodeAt>,
    /// Functions, effects, or non-assumption rules stated only in prose.
    pub prose_logic: Vec<NodeAt>,
    /// Top-level `pub` nodes neither on a public boundary nor referenced outside the scope.
    pub unused_exports: Vec<NodeAt>,
    /// `store.file` nodes sharing a resolved path with another `store.file` in the design.
    pub duplicate_store_files: Vec<DuplicateStoreFile>,
}

/// The count a word names, where it is one a read lists.
impl std::str::FromStr for Listed {
    type Err = Error;

    fn from_str(word: &str) -> Result<Listed, Error> {
        let found = Listed::ALL
            .iter()
            .find(|listed| listed.name() == word.trim());
        found
            .copied()
            .ok_or_else(|| Error(crate::error::Failed::NoListed(word.to_owned())))
    }
}

/// The word its count is asked by, which a command line and a tool's schema offer.
impl fair_base::Word for Listed {
    fn word(&self) -> impl fmt::Display + '_ {
        self.name()
    }
}

/// Which reader a render of nodes is for. A folder's interface view is
/// [`Query::Interface`]'s.
#[derive(Clone, Debug)]
pub enum View {
    /// The design as written.
    Design,
    /// The design as written, with each node's mark and attributes.
    Annotated,
    /// The code tile brief.
    Tile,
    /// The reviewer's brief of the change from the design before, each
    /// design's evidence read from its own notes.
    Review {
        /// The design before the change.
        before: Design,
        /// What its caller knows beside the design before.
        notes: Notes,
    },
}

impl View {
    /// Whether rendering this view reads [`Notes`].
    #[must_use]
    pub const fn needs_notes(&self) -> bool {
        match self {
            View::Annotated | View::Tile | View::Review { .. } => true,
            View::Design => false,
        }
    }
}

/// What a check's scope covers: the nodes in the region and the findings on
/// them.
#[derive(Clone, PartialEq, Eq, Debug, fair_base::SaidPhrase)]
#[non_exhaustive]
pub struct Scoped {
    /// The nodes, in key order.
    nodes: Vec<NodeAt>,
    /// The findings on their lines.
    pub findings: Vec<Finding>,
}

impl fmt::Display for Scoped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let each = (self.nodes.iter().map(|node| format!("scope {node}")))
            .chain(self.findings.iter().map(ToString::to_string));
        for (i, line) in each.enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            f.write_str(&line)?;
        }
        Ok(())
    }
}

/// What a read answers, as values a caller reads. Its `Display` is the text
/// the tool prints. Only the language's reads make one, so its words are
/// the language's.
#[derive(Clone, PartialEq, Eq, Debug, fair_base::SaidPhrase)]
pub struct ReadAnswer(Answer);

#[derive(Clone, PartialEq, Eq, Debug)]
enum Answer {
    /// A node as written, with its attributes in effect.
    Show {
        /// The node.
        node: NodeAt,
        /// Its text as written, its members included.
        written: String,
        /// Each attribute in effect on it.
        attributes: Vec<Attribute>,
    },
    /// Every name written that names a node.
    Refs {
        /// The node.
        node: NodeAt,
        /// Each name of it, in file and line order.
        references: Vec<Reference>,
    },
    /// The nodes folders export, each with its head line.
    Interface(Vec<Exported>),
    /// The ops a component's flows let it call.
    Grants {
        /// The component.
        node: NodeAt,
        /// Each op on its receiver.
        grants: Vec<Grant>,
    },
    /// How connected the design is and how much of it is prose.
    Shape(ShapeCounts),
    /// The nodes one count of the shape counts.
    Nodes(Vec<NodeAt>),
    /// How many expressions written have no type, by the code of why.
    Untyped {
        /// The expressions written.
        written: usize,
        /// The expressions with no type, by the code of the error, none
        /// where the error holds no diagnostic.
        by: BTreeMap<Option<&'static DeclaredCode>, usize>,
    },
    /// Each expression with no type.
    Loose(Vec<Loose>),
    /// What changed, part by part.
    Diff(Vec<Described>),
    /// What the design leaves open, the most rested on first.
    Open(Vec<OpenItem>),
    /// What the prover said of a rule: the check's ledger rows of it.
    Explain(Vec<LedgerRow>),
    /// Rendered prover performance profile.
    Profile(String),
    /// Nodes, or folders' interfaces, as one reader receives them.
    Render {
        /// The view.
        text: String,
        /// Why each node or folder it was given named nothing it renders.
        unfound: Vec<Error>,
    },
}

/// The nodes one folder exports, each with its head line, in file and line
/// order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Exported {
    /// The folder.
    pub(crate) folder: FolderPath,
    /// Each exported node and its head line.
    pub(crate) nodes: Vec<(NodeAt, String)>,
}

impl ReadAnswer {
    /// Why each node or folder a render was given named nothing it renders.
    #[must_use]
    pub fn unfound(&self) -> &[Error] {
        match &self.0 {
            Answer::Render { unfound, .. } => unfound,
            Answer::Show { .. }
            | Answer::Refs { .. }
            | Answer::Interface(_)
            | Answer::Grants { .. }
            | Answer::Shape(_)
            | Answer::Nodes(_)
            | Answer::Untyped { .. }
            | Answer::Loose(_)
            | Answer::Diff(_)
            | Answer::Open(_)
            | Answer::Explain(_)
            | Answer::Profile(_) => &[],
        }
    }
}

/// Where a node is written, as a read heads it: its kind and how it is
/// shown, beside where a reader finds it.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Placed {
    /// Its kind.
    pub(crate) kind: PartKind,
    /// How it is shown.
    pub name: NodeLabel,
    /// Where a reader finds it.
    pub(crate) at: Located,
}

/// A node as a read heads it: `fn jobs.spare 3k9m2x7q jobs/jobs.fair:8`, and is written as it.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct NodeAt {
    /// Its key.
    pub key: NodeKey,
    /// Where it is written, none for a key the design holds no node of.
    pub(crate) placed: Option<Placed>,
}

impl fmt::Display for NodeAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.placed {
            Some(placed) => write!(
                f,
                "{} {} {} {}",
                placed.kind.name(),
                placed.name,
                self.key,
                placed.at
            ),
            None => self.key.fmt(f),
        }
    }
}

/// A name written that names a node.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Reference {
    /// Where it is written.
    pub(crate) at: Located,
    /// The keyed node it is written in, by the name the language's reader
    /// reads back.
    pub(crate) within: Option<NodeName>,
    /// The name as the design writes it.
    pub(crate) written: String,
}

/// An op a component's flow lets it call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Grant {
    /// The op.
    pub(crate) op: NodePath,
    /// The component that serves it.
    pub(crate) to: NodePath,
    /// Where the flow line is written, where the design holds one.
    pub(crate) at: Option<Located>,
}

/// A count among a whole.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Count {
    /// The members counted.
    pub(crate) count: usize,
    /// The whole.
    pub(crate) of: usize,
}

/// The counts of a design's shape, and how many words its files hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ShapeCounts {
    /// Each count, in the order a report shows them.
    pub(crate) counts: Vec<(Counted, Count)>,
    /// The words of every file counted.
    pub(crate) words: Words,
    /// The words of each file counted that holds any.
    pub(crate) files: Vec<(DesignPath, Words)>,
}

/// An expression the typer gives no type.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Loose {
    /// Where it is written.
    pub(crate) at: Located,
    /// The code of the error that leaves it untyped, none where the error
    /// holds no diagnostic.
    pub(crate) code: Option<&'static DeclaredCode>,
    /// The expression as the printer writes it.
    pub(crate) text: String,
}

/// A module std holds, by its name: only [`Std::topic`](super::Std::topic)
/// finds one, so a topic names no module std lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StdModule(pub(crate) Name);

impl StdModule {
    /// Its name.
    #[must_use]
    pub(crate) const fn name(&self) -> &Name {
        &self.0
    }
}

impl Design {
    /// Answers `query`, each view with what `notes` adds, and a view of
    /// another design with what its own caller adds.
    ///
    /// # Errors
    /// A name names no node, or nothing the query reads.
    pub fn ask(&self, query: &Query, notes: &Notes) -> Result<ReadAnswer, Error> {
        Ok(match query {
            Query::Interface { folders, .. } if folders.is_empty() => {
                return Err(Error(crate::error::Failed::NoneNamed));
            }
            // A review shows the whole change, whatever it names.
            Query::Render { nodes, view }
                if nodes.is_empty() && !matches!(view, View::Review { .. }) =>
            {
                return Err(Error(crate::error::Failed::NoneNamed));
            }
            Query::Show(name) => self.show(self.resolve(name)?),
            Query::Refs(name) => self.refs(self.resolve(name)?),
            Query::Interface { folders, shown } => match shown {
                Exports::Heads => {
                    let each = folders.iter().map(|folder| self.interface(folder));
                    ReadAnswer(Answer::Interface(each.collect::<Result<_, _>>()?))
                }
                Exports::View => {
                    let (mut text, mut unfound) = (String::new(), Vec::new());
                    for folder in folders {
                        match self.interface_view(folder) {
                            Ok(view) => text += &view,
                            Err(why) => unfound.push(why),
                        }
                    }
                    if !folders.is_empty() && unfound.len() == folders.len() {
                        return Err(unfound.swap_remove(0));
                    }
                    ReadAnswer(Answer::Render { text, unfound })
                }
            },
            Query::Grants(name) => self.grants(self.resolve(name)?)?,
            Query::Shape { region, list } => {
                let in_region = self.in_region(region.as_ref());
                self.shape(&*in_region, *list)
            }
            Query::Untyped { list } => self.untyped(*list),
            Query::Diff(after) => ReadAnswer(Answer::Diff(after.changes(self))),
            Query::Open => ReadAnswer(Answer::Open(self.open().to_vec())),
            Query::Explain { rule, limits } => {
                ReadAnswer(Answer::Explain(self.explain(self.resolve(rule)?, *limits)?))
            }
            Query::Profile {
                filter,
                top,
                all,
                undecided,
                min_ms,
                limits,
            } => {
                let rows = self.profile(filter.as_deref(), *limits)?;
                if let Some(filter) = filter
                    && rows.is_empty()
                {
                    return Err(Error(crate::error::Failed::NoGoals(filter.clone())));
                }
                let text = profile::render(
                    &rows,
                    filter.as_deref(),
                    &ProfileOptions {
                        top: *top,
                        all: *all,
                        undecided: *undecided,
                        min_ms: *min_ms,
                    },
                    *limits,
                );
                ReadAnswer(Answer::Profile(text))
            }
            Query::Render { nodes, view } => self.render(nodes, view, notes)?,
        })
    }

    /// The region `words` name: the design folder itself, the top folder, for a dot;
    /// a folder, its names parted by dots; else a node. Words that name
    /// both are the folder. A caller keeps a read's words and reads them
    /// here, once the design is loaded.
    ///
    /// # Errors
    /// Where the words are no path, or name no folder or
    /// node of the design.
    pub fn region(&self, words: &str) -> Result<Region, Error> {
        let words = words.trim();
        match NodePath::scope(words) {
            Ok(None) => Ok(Region(Regions::Folder(FolderPath::top()))),
            Ok(Some(path)) => self.region_of(&path),
            // A key may start with a digit, which no name does.
            Err(_) => (words.parse::<NodeName>().ok())
                .and_then(|name| self.resolve(&name).ok())
                .map(|key| Region(Regions::Node(key)))
                .ok_or_else(|| Error(crate::error::Failed::NoRegion(words.to_owned()))),
        }
    }

    /// The region `path` names: a folder of the design where one stands at
    /// `path`, else the node `NodeName::written(path)` names. The one
    /// resolver [`Design::region`] and [`Checked::scope`](crate::Checked::scope)
    /// share.
    ///
    /// # Errors
    /// Where `path` names no folder or node of the design.
    pub(crate) fn region_of(&self, path: &NodePath) -> Result<Region, Error> {
        let folder = FolderPath::of(path.steps().iter().cloned());
        if self.holds_folder(&folder) {
            return Ok(Region(Regions::Folder(folder)));
        }
        self.resolve(&NodeName::written(path))
            .map(|key| Region(Regions::Node(key)))
            .map_err(|_| Error(crate::error::Failed::NoRegion(path.to_string())))
    }

    /// The folder `words` name, as [`Design::region`] reads a folder: the design folder itself for a dot, else its names parted by dots.
    ///
    /// # Errors
    /// Where the words are no path, or name no folder of the design.
    pub fn folder(&self, words: &str) -> Result<FolderPath, Error> {
        let words = words.trim();
        let folder = folder_words(words)
            .ok_or_else(|| Error(crate::error::Failed::NoRegion(words.to_owned())))?;
        if self.holds_folder(&folder) {
            Ok(folder)
        } else {
            Err(Error(crate::error::Failed::NoFolder(folder)))
        }
    }

    /// Whether the design holds `folder`: the design folder itself, or a folder with its own part.
    fn holds_folder(&self, folder: &FolderPath) -> bool {
        folder.names().is_empty() || self.part(&PartKey::Folder(folder.clone())).is_some()
    }

    /// Which parts `region` holds: every part where it is none, a folder's
    /// own parts, or a node and the nodes under it.
    fn in_region(&self, region: Option<&Region>) -> InRegion<'_> {
        match region {
            None => Box::new(|_| true),
            Some(Region(Regions::Folder(folder))) => {
                let folder = folder.clone();
                Box::new(move |part: &Part| *part.file.folder() == folder)
            }
            Some(Region(Regions::Node(key))) => {
                let under = self.under(*key);
                Box::new(move |part: &Part| {
                    part.as_node().is_some_and(|node| under.contains(&node.key))
                })
            }
        }
    }

    /// The nodes `names` name as `view`'s reader receives them, each view
    /// with what `notes` adds, and why each name that names nothing does.
    fn render(&self, names: &[NodeName], view: &View, notes: &Notes) -> Result<ReadAnswer, Error> {
        let mut unfound = Vec::new();
        let mut keys = Vec::new();
        for name in names {
            match self.resolve(name) {
                Ok(key) => keys.push(key),
                Err(why) => unfound.push(why),
            }
        }
        let text = match view {
            View::Review {
                before,
                notes: before_notes,
            } => self.review(before, notes, before_notes).0,
            View::Tile if !keys.is_empty() => self.tile(&keys, notes)?,
            View::Annotated => {
                let mut out = String::new();
                for key in &keys {
                    if let Some(mark) = self.mark(*key, Marked::All) {
                        let _ = writeln!(out, "# {mark}");
                    }
                    for line in self.attributes(*key) {
                        let _ = writeln!(out, "# {line}");
                    }
                    let _ = writeln!(out, "{}", self.whole(*key).unwrap_or_default());
                }
                out
            }
            View::Design | View::Tile => {
                let whole: Vec<&str> = keys.iter().filter_map(|key| self.whole(*key)).collect();
                whole.join("\n")
            }
        };
        if !names.is_empty() && unfound.len() == names.len() {
            return Err(unfound.swap_remove(0));
        }
        Ok(ReadAnswer(Answer::Render { text, unfound }))
    }

    /// The interface header of `key`: for a `pub opaque record`, redacts private
    /// fields and `where` clauses; for every other declaration, returns its head line.
    fn interface_head(&self, key: NodeKey) -> String {
        let fallback = || self.head(key).unwrap_or_default().to_owned();
        let Some(decl) = self.declared(key) else {
            return fallback();
        };
        let Some(record) = decl.as_kind::<kind::Record>() else {
            return fallback();
        };
        let model = self.modelled();
        let names = model.signed().names();
        let symbols = names.symbols();
        let at = symbols.at(record.id());
        let Some(node) = names.files().node(at) else {
            return fallback();
        };
        let Ok(head) = node.head() else {
            return fallback();
        };
        if !head.is_opaque() {
            return fallback();
        }
        let name = symbols.get(record.id().symbol()).name().as_str();
        let tparams = symbols.under::<fair_names::symbols::TypeParamId>(record.id());
        let params_text = if tparams.is_empty() {
            String::new()
        } else {
            let joined: Vec<&str> = tparams
                .iter()
                .map(|p| symbols.get(p.symbol()).name().as_str())
                .collect();
            format!("[{}]", joined.join(", "))
        };
        let fields = symbols.under::<fair_names::symbols::FieldId>(
            fair_names::symbols::FieldOwner::Record(record.id()),
        );
        let mut pub_fields = Vec::new();
        let mut has_private = false;
        for &field in fields {
            if symbols.get(field.symbol()).exported() {
                let fname = symbols.get(field.symbol()).name().as_str();
                let ty = model.signed().sigs().of(field).ok().map_or_else(
                    || "?".to_string(),
                    |ty| fair_base::Plainly(&model.signed().types().said(*ty, symbols)).to_string(),
                );
                pub_fields.push(format!("pub {fname}: {ty}"));
            } else {
                has_private = true;
            }
        }
        if pub_fields.is_empty() {
            format!("pub opaque record {name}{params_text}")
        } else {
            if has_private {
                pub_fields.push("...".to_string());
            }
            format!(
                "pub opaque record {name}{params_text} {{ {} }}",
                pub_fields.join(", ")
            )
        }
    }

    /// The interface view of `folder`: each exported node with its mark
    /// and its prose.
    fn interface_view(&self, folder: &FolderPath) -> Result<String, Error> {
        let exports = self.exports(folder)?;
        let mut out = format!("folder {}\n", folder.shown());
        for key in exports {
            if let Some(mark) = self.mark(key, Marked::All) {
                let _ = writeln!(out, "# {mark}");
            }
            let _ = writeln!(out, "{}", self.interface_head(key));
            for line in self.written(key).unwrap_or_default().lines().skip(1) {
                let _ = writeln!(out, "  {line}");
            }
        }
        Ok(out)
    }

    /// The node `key` as a read heads it.
    #[must_use]
    pub fn node_at(&self, key: NodeKey) -> NodeAt {
        let placed = self.part(&PartKey::Section(key)).and_then(|part| {
            let node = part.as_node()?;
            Some(Placed {
                kind: node.kind,
                name: node.label.clone(),
                at: part.at(),
            })
        });
        NodeAt { key, placed }
    }

    /// The findings of `checked`, this design's own check, on the node
    /// `region` names and what it reads, or on the files of the folder it
    /// names, with the nodes in that region. Each node takes its key from the ids table, so a row
    /// of it that does not read is in every region.
    pub(crate) fn scope(&self, checked: &super::Checked, region: &Region) -> Scoped {
        let mut scoped = match &region.0 {
            Regions::Folder(folder) => self.folder_scope(checked, folder),
            Regions::Node(key) => self.node_scope(checked, *key),
        };
        let unread = fair_syntax::ParseCode::Table.declared();
        let rows = (checked.findings().iter()).filter(|one| one.key().code == unread);
        scoped.findings.extend(rows.cloned());
        scoped
    }

    /// The findings of `checked` on the files of `folder` and of the folders inside it, with the
    /// nodes at its top.
    fn folder_scope(&self, checked: &super::Checked, folder: &FolderPath) -> Scoped {
        let (mut nodes, mut findings) = (Vec::new(), Vec::new());
        for part in self.top_parts(folder) {
            nodes.extend(part.as_node().map(|node| self.node_at(node.key)));
        }
        for finding in checked.findings() {
            if let Some(path) = finding.at().as_design().and_then(|at| at.file.as_fair())
                && path.folder().lies_in(folder)
            {
                findings.push(finding.clone());
            }
        }
        Scoped { nodes, findings }
    }

    /// The findings of `checked` on the node `key` and what it reads, with
    /// those nodes.
    fn node_scope(&self, checked: &super::Checked, key: NodeKey) -> Scoped {
        let reached = self.uses().reached(self.under(key));
        Scoped {
            nodes: reached.iter().map(|at| self.node_at(*at)).collect(),
            findings: self.on_nodes(checked.findings(), &reached),
        }
    }

    /// The bytes of each line a finding on `region` is on, as [`Design::scope`]
    /// finds them.
    pub(crate) fn lines_of(&self, region: &Region) -> BTreeSet<Span> {
        let sheets = self.sheets();
        match &region.0 {
            Regions::Folder(folder) => sheets
                .filter(|sheet| sheet.path.folder().lies_in(folder))
                .map(|sheet| sheet.whole())
                .collect(),
            Regions::Node(key) => {
                let reached = self.uses().reached(self.under(*key));
                let parts: Vec<&Part> = (reached.iter())
                    .filter_map(|at| self.part(&PartKey::Section(*at)))
                    .collect();
                sheets
                    .flat_map(|sheet| parts.iter().filter_map(move |part| sheet.lines_of(part)))
                    .collect()
            }
        }
    }

    /// Each of `findings` on a line of one of the nodes `keys`.
    pub(crate) fn on_nodes(&self, findings: &[Finding], keys: &BTreeSet<NodeKey>) -> Vec<Finding> {
        let parts: Vec<&Part> = (keys.iter())
            .filter_map(|at| self.part(&PartKey::Section(*at)))
            .collect();
        let on = |finding: &&Finding| {
            // A finding at std's item is in no region of the design.
            let at = finding.at().as_design();
            at.and_then(|at| Some((at.file.as_fair()?, at.line?)))
                .is_some_and(|(path, line)| parts.iter().any(|part| part.covers_line(path, line)))
        };
        findings.iter().filter(on).cloned().collect()
    }

    fn show(&self, key: NodeKey) -> ReadAnswer {
        ReadAnswer(Answer::Show {
            node: self.node_at(key),
            written: self.whole(key).unwrap_or_default().to_owned(),
            attributes: self.attributes(key),
        })
    }

    fn refs(&self, key: NodeKey) -> ReadAnswer {
        let uses = self.uses();
        let named = self.declared(key).and_then(|named| named.at());
        let references: Vec<Reference> = match named {
            Some(named) => (uses.of(named).filter(|one| !one.declares))
                .map(|one| Reference {
                    at: one.at.clone(),
                    within: one.within.map(|at| self.shown(at)),
                    written: one.written.to_string(),
                })
                .collect(),
            None => Vec::new(),
        };
        ReadAnswer(Answer::Refs {
            node: self.node_at(key),
            references,
        })
    }

    /// The top-level nodes of the folder `folder`, in file and line order.
    fn top_parts(&self, folder: &FolderPath) -> Vec<&Part> {
        let top = |part: &&Part| part.as_node().is_some_and(|node| node.parent.is_none());
        let mut out: Vec<&Part> = (self.parts().iter())
            .filter(top)
            .filter(|part| part.file.folder() == folder)
            .collect();
        out.sort_by_cached_key(|part| part.at());
        out
    }

    /// The nodes the folder `folder` exports, in file and line order, or
    /// why it is no folder.
    fn exports(&self, folder: &FolderPath) -> Result<Vec<NodeKey>, Error> {
        if self.part(&PartKey::Folder(folder.clone())).is_none() {
            return Err(Error(crate::error::Failed::NoFolder(folder.clone())));
        }
        Ok((self.top_parts(folder).into_iter())
            .filter_map(|part| part.as_node().map(|node| node.key))
            .filter(|key| self.keyed().is_top_exported(*key))
            .collect())
    }

    fn interface(&self, folder: &FolderPath) -> Result<Exported, Error> {
        let nodes = (self.exports(folder)?.into_iter())
            .map(|key| {
                let head = self.interface_head(key);
                (self.node_at(key), head)
            })
            .collect();
        Ok(Exported {
            folder: folder.clone(),
            nodes,
        })
    }

    fn grants(&self, key: NodeKey) -> Result<ReadAnswer, Error> {
        let model = self.modelled();
        let Some(component) = self
            .declared(key)
            .and_then(Declared::as_kind::<kind::Component>)
        else {
            return Err(Error(crate::error::Failed::NotComponent(self.node_at(key))));
        };
        let mut grants = Vec::new();
        for line in model.lines() {
            if line.from() != component {
                continue;
            }
            let at = self.uses().keyed(line.at());
            let at = at.and_then(|at| self.located(at)).map(|(at, _)| at);
            for op in line.ops() {
                grants.push(Grant {
                    op: op.path(),
                    to: line.to().path(),
                    at: at.clone(),
                });
            }
        }
        Ok(ReadAnswer(Answer::Grants {
            node: self.node_at(key),
            grants,
        }))
    }

    /// Whether the function or inherent op `key` names gives a type with a refinement.
    fn refines_result(&self, key: NodeKey) -> bool {
        let Some(decl) = self.declared(key) else {
            return false;
        };
        if let Some(function) = decl.as_kind::<kind::Fn>() {
            return function.result_refined();
        }
        if let Some(method) = decl.as_kind::<kind::Method>() {
            return method.result_refined();
        }
        false
    }

    /// The check's ledger rows of the rule `key` under `limits`.
    fn explain(&self, key: NodeKey, limits: ProverLimits) -> Result<Vec<LedgerRow>, Error> {
        let ledger = self.ledger_with_limits(limits);
        let rows: Vec<LedgerRow> = ledger
            .rows
            .into_iter()
            .filter(|row| row.node == Some(key))
            .collect();
        if rows.is_empty() {
            return Err(Error(crate::error::Failed::NoRows(self.labelled(key))));
        }
        Ok(rows)
    }

    fn on_path_keys(&self, uses: &super::uses::Uses) -> BTreeSet<NodeKey> {
        let mut on_path_roots: BTreeSet<NodeKey> = (self.parts().iter())
            .filter_map(Part::as_node)
            .filter(|node| {
                node.kind.on_path()
                    || (!node.kind.is_section() && self.keyed().is_top_exported(node.key))
            })
            .flat_map(|node| self.under(node.key))
            .collect();
        let mut on_path = uses.reached(on_path_roots.clone());
        // Expand reached nodes into their child nodes (such as a function's `case` arms) and into
        // any `provides <I>` block implementing an on-path interface, until fixed point.
        let mut expanded: BTreeSet<NodeKey> = on_path_roots.clone();
        loop {
            let mut added = false;
            for key in on_path.iter().copied().collect::<Vec<_>>() {
                if expanded.insert(key) {
                    for child in self.under(key) {
                        expanded.insert(child);
                        if on_path_roots.insert(child) {
                            added = true;
                        }
                    }
                }
            }
            for node in (self.parts().iter()).filter_map(Part::as_node) {
                if node.kind == fair_syntax::PartKind::Provision
                    && !on_path.contains(&node.key)
                    && uses.reads(node.key).any(|target| on_path.contains(&target))
                {
                    if let Some(parent) = node.parent
                        && on_path_roots.insert(parent)
                    {
                        added = true;
                    }
                    for child in self.under(node.key) {
                        if on_path_roots.insert(child) {
                            added = true;
                        }
                    }
                }
            }
            if !added {
                break;
            }
            on_path = uses.reached(on_path_roots.clone());
        }
        on_path
    }

    fn shape(&self, in_scope: &dyn Fn(&Part) -> bool, list: Option<Listed>) -> ReadAnswer {
        let uses = self.uses();
        let nodes: Vec<&NodePart> = (self.parts().iter())
            .filter(|part| in_scope(part))
            .filter_map(Part::as_node)
            .collect();
        let on_path = self.on_path_keys(uses);
        let ruled = uses.reached(
            (self.parts().iter())
                .filter_map(Part::as_node)
                .filter(|node| node.kind.is_rule())
                .flat_map(|node| self.under(node.key)),
        );
        let mut counts: BTreeMap<Counted, Count> = BTreeMap::new();
        let mut add = |counted: Counted, yes: bool| counts.entry(counted).or_default().add(yes);
        let (mut off, mut unreferenced) = (Vec::new(), Vec::new());
        for node in nodes.iter().filter(|node| node.kind.is_leaf()) {
            let key = node.key;
            let on = on_path.contains(&key);
            let rule = !on && ruled.contains(&key);
            let referenced = uses.readers(key).any(|at| !self.under(key).contains(&at));
            add(Counted::OnPath, on);
            add(Counted::RuleOnly, rule);
            add(Counted::from(Listed::OffPath), !on && !rule && referenced);
            add(
                Counted::from(Listed::Unreferenced),
                !on && !rule && !referenced,
            );
            if !on && !rule {
                (if referenced {
                    &mut off
                } else {
                    &mut unreferenced
                })
                .push(key);
            }
        }
        if let Some(list) = list {
            let keys = match list {
                Listed::OffPath => off,
                Listed::Unreferenced => unreferenced,
            };
            return ReadAnswer(Answer::Nodes(
                keys.into_iter().map(|key| self.node_at(key)).collect(),
            ));
        }
        let model = self.modelled();
        let waits = self.bare_interpreted().waits();
        for node in (nodes.iter()).filter(|node| node.kind.is_machine()) {
            let machine = (self.declared(node.key)).and_then(Declared::as_kind::<kind::Machine>);
            add(
                Counted::Brought,
                machine.is_none_or(|machine| machine.unbrought(waits).is_empty()),
            );
            // A machine a component holds, or one written `of` it, is the component's.
            add(
                Counted::Owned,
                machine.and_then(|machine| machine.home()).is_some(),
            );
        }
        let unserved = (model.lines())
            .flat_map(|line| line.refused())
            .filter(|(.., why)| *why == NotTaken::Unserved)
            .count();
        let served = model.lines().map(|line| {
            line.items()
                .filter_map(Declared::as_kind::<kind::Op>)
                .count()
        });
        let served = served.sum::<usize>().max(unserved);
        for node in &nodes {
            let key = node.key;
            let Some(count) = node.kind.facts::<Shaped>().prose else {
                continue;
            };
            let ruled = (self.children(key).iter())
                .any(|child| child.as_node().is_some_and(|child| child.kind.is_rule()));
            // A refined result states what a function gives.
            let stated =
                (count.unless_ruled && ruled) || (count.unless_refined && self.refines_result(key));
            add(count.counted, node.in_prose() && !stated);
        }
        counts.insert(
            Counted::Unserved,
            Count {
                count: unserved,
                of: served,
            },
        );
        let (words, files) = self.shape_words(in_scope);
        ReadAnswer(Answer::Shape(ShapeCounts {
            counts: counts.into_iter().collect(),
            words,
            files,
        }))
    }

    fn is_prose_only(&self, node: &NodePart, skip_assumptions: bool) -> bool {
        let Some(count) = node.kind.facts::<Shaped>().prose else {
            return false;
        };
        if skip_assumptions
            && node.kind.is_rule()
            && self
                .declared(node.key)
                .and_then(Declared::as_kind::<kind::Rule>)
                .is_some_and(|rule| rule.warrant() == Some(fair_names::language::Warrant::Fact))
        {
            return false;
        }
        let ruled = (self.children(node.key).iter())
            .any(|child| child.as_node().is_some_and(|child| child.kind.is_rule()));
        let stated = (count.unless_ruled && ruled)
            || (count.unless_refined && self.refines_result(node.key));
        node.in_prose() && !stated
    }

    /// Whether `part` is a node owned or covered by `deliverable` (via its folder
    /// scope or an explicit covered section/node in `covers`).
    #[must_use]
    pub fn holds_part(&self, deliverable: &Deliverable, part: &Part) -> bool {
        let Some(node) = part.as_node() else {
            return false;
        };
        if deliverable.holds(part.file.folder()) {
            return true;
        }
        let Some(covered) = deliverable.covered() else {
            return false;
        };
        let parts = covered.parts();
        self.enclosing(node.key).any(|n| {
            parts.contains(&PartKey::Section(n.key)) || parts.iter().any(|p| n.in_group(p))
        })
    }

    /// The node `node` and each node that declares it, innermost first.
    fn enclosing(&self, node: NodeKey) -> impl Iterator<Item = &fair_edit::NodePart> {
        std::iter::successors(self.node(node), |n| n.parent.and_then(|p| self.node(p)))
    }

    /// Whether `node` is `container` or is declared inside it.
    #[must_use]
    pub fn declared_in(&self, node: NodeKey, container: NodeKey) -> bool {
        self.enclosing(node).any(|n| n.key == container)
    }

    /// Sorted design node paths for world assumptions (`fn` or `rule` marked
    /// `via observed` or `via observed.fact`).
    #[must_use]
    pub fn observed_nodes(&self) -> Vec<NodePath> {
        let model = self.modelled();
        let observed = model.observed_mark();
        let fact = model.fact_mark();
        let mut paths = BTreeSet::new();
        for decl in model.declared_by_design::<fair_sema::model::declared::Any>() {
            if matches!(
                decl.kind(),
                fair_names::symbols::SymbolKind::Fn
                    | fair_names::symbols::SymbolKind::Method
                    | fair_names::symbols::SymbolKind::Rule
            ) && (observed.is_some_and(|mark| decl.carries(mark))
                || fact.is_some_and(|mark| decl.carries(mark)))
            {
                paths.insert(decl.path());
            }
        }
        paths.into_iter().collect()
    }

    /// Whether `key` is an exported public API declaration (`pub record`, `pub enum`,
    /// `pub interface`, `op` of a `pub interface`, `pub fn`, or `pub const`) that a
    /// code deliverable owning it must place rather than tie `none`.
    ///
    /// Returns `false` for `via observed`, `via observed.fact`, `via law`, and
    /// `via world.below` declarations.
    #[must_use]
    pub fn must_be_carried_in_code(&self, key: NodeKey) -> bool {
        if self.deliverables().declares(&key) {
            return false;
        }
        self.declared(key)
            .is_some_and(|decl| self.declaration_carried_in_code(decl))
    }

    /// Whether code must carry `decl`, the answer of [`Self::must_be_carried_in_code`] for a
    /// declaration a design without node keys reaches too.
    pub(crate) fn declaration_carried_in_code(&self, decl: Declared<'_, Any>) -> bool {
        let model = self.modelled();
        if crate::obligations::decl_is_outside_code(model, decl) {
            return false;
        }
        match decl.kind() {
            fair_names::symbols::SymbolKind::Record
            | fair_names::symbols::SymbolKind::Enum
            | fair_names::symbols::SymbolKind::Interface
            | fair_names::symbols::SymbolKind::Fn
            | fair_names::symbols::SymbolKind::Const => decl.exported(),
            fair_names::symbols::SymbolKind::Op => {
                decl.above().is_some_and(|parent| parent.exported())
            }
            fair_names::symbols::SymbolKind::Method => {
                decl.exported() && decl.above().is_some_and(|parent| parent.exported())
            }
            fair_names::symbols::SymbolKind::Answer => decl
                .above()
                .and_then(|provision| provision.above())
                .is_some_and(|owner| self.declaration_carried_in_code(owner)),
            _ => false,
        }
    }

    /// Whether a verification suite asks the code one thing for the node `key` whole: a rule,
    /// an op or inherent op the code must carry, or a `provides` answer of a type it must carry.
    #[must_use]
    pub(crate) fn asked_of_code(&self, key: NodeKey) -> bool {
        let Some(decl) = self.declared(key) else {
            return false;
        };
        if decl.as_kind::<kind::Rule>().is_some() {
            return true;
        }
        (decl.as_kind::<kind::Op>().is_some()
            || decl.as_kind::<kind::Method>().is_some()
            || decl.as_kind::<kind::Answer>().is_some())
            && self.must_be_carried_in_code(key)
    }

    /// Normalized `via` attributes on `key` (including folder-, section-, and interface-inherited
    /// attributes other than `deliver.*`, direct attributes on `record` fields, `enum` variants
    /// and their fields, `op` result variants and their fields, and `store.file` storage
    /// declarations), with leading `"std.core."`, `"std.observed."`, or `"std."` stripped, in
    /// deterministic sorted order.
    #[must_use]
    pub fn node_via_attributes(&self, key: NodeKey) -> Vec<NodeVia> {
        fn normalize_via_name(raw: &str) -> &str {
            raw.strip_prefix("std.core.")
                .or_else(|| raw.strip_prefix("std.observed."))
                .or_else(|| raw.strip_prefix("std."))
                .unwrap_or(raw)
        }

        let model = self.modelled();
        let keyed = self.keyed();
        let mut out: BTreeSet<NodeVia> = BTreeSet::new();
        let mut push_attr = |attr: fair_sema::model::lines::AttrRef<'_>| {
            if attr.at().file.is_std() {
                return;
            }
            let raw = attr.record().path().to_string();
            let name = normalize_via_name(&raw).to_owned();
            let text = keyed
                .attribute(attr.at())
                .unwrap_or_else(|| format!("via {name}"));
            out.insert(NodeVia { name, text });
        };

        if let Some(node) = self.uses().node(key) {
            for (record, chain) in model.effects_at(node) {
                let raw = record.path().to_string();
                let norm = normalize_via_name(&raw);
                if norm.starts_with("deliver.") {
                    continue;
                }
                for attr in chain {
                    let from_scope = attr.on_declared().is_some_and(|holder| {
                        matches!(
                            holder.kind(),
                            fair_names::symbols::SymbolKind::Module
                                | fair_names::symbols::SymbolKind::Section
                                | fair_names::symbols::SymbolKind::Interface
                        )
                    });
                    if attr.on() == node || from_scope {
                        push_attr(attr);
                    }
                }
            }
        }

        if let Some(decl) = self.declared(key) {
            let symbols = model.signed().names().symbols();
            let mut push_variant_and_fields = |variant: fair_names::symbols::VariantId| {
                for attr in model.handle::<kind::Variant>(variant).attrs() {
                    push_attr(attr);
                }
                for &field in symbols.under::<fair_names::symbols::FieldId>(
                    fair_names::symbols::FieldOwner::Variant(variant),
                ) {
                    for attr in model.handle::<kind::Field>(field).attrs() {
                        push_attr(attr);
                    }
                }
            };
            if let Some(record) = decl.as_kind::<kind::Record>() {
                for &field in symbols.under::<fair_names::symbols::FieldId>(
                    fair_names::symbols::FieldOwner::Record(record.id()),
                ) {
                    for attr in model.handle::<kind::Field>(field).attrs() {
                        push_attr(attr);
                    }
                }
            } else if let Some(en) = decl.as_kind::<kind::Enum>() {
                for &variant in symbols.under::<fair_names::symbols::VariantId>(
                    fair_names::symbols::VariantOwner::Enum(en.id()),
                ) {
                    push_variant_and_fields(variant);
                }
            } else if let Some(op) = decl.as_kind::<kind::Op>() {
                for &variant in symbols.under::<fair_names::symbols::VariantId>(
                    fair_names::symbols::VariantOwner::Op(op.id()),
                ) {
                    push_variant_and_fields(variant);
                }
            } else if let Some(val) = decl.as_kind::<kind::Value>()
                && let Some(ty) = model.signed().sigs().value(val.id())
            {
                let base = model.signed().types().unrefined(ty);
                if let fair_types::kind::TyForm::Record(rec) = model.signed().types().kind(base) {
                    let raw = model.handle::<kind::Record>(rec.of).path().to_string();
                    let norm = raw.strip_prefix("std.").unwrap_or(&raw);
                    if norm == "store.file" {
                        let text = self.head(key).unwrap_or("store.file").trim().to_owned();
                        out.insert(NodeVia {
                            name: "store.file".to_owned(),
                            text,
                        });
                    }
                }
            }
        }

        out.into_iter().collect()
    }

    /// Whether `key` declares a `where` refinement, record invariant, refined parameter/result/field
    /// type, or declarative `where` postcondition.
    #[must_use]
    pub fn node_has_where(&self, key: NodeKey) -> bool {
        let Some(decl) = self.declared(key) else {
            return false;
        };
        let model = self.modelled();
        let shapes = model.signed().shapes();
        if let Some(record) = decl.as_kind::<kind::Record>()
            && shapes.has_invariant(record.id())
        {
            return true;
        }
        let target_sym = decl.sym();
        for owner in shapes.refine_owners() {
            let mut cur = owner;
            loop {
                if cur == target_sym {
                    return true;
                }
                if !matches!(
                    cur.kind(),
                    fair_names::symbols::SymbolKind::Param
                        | fair_names::symbols::SymbolKind::Field
                        | fair_names::symbols::SymbolKind::Variant
                ) {
                    break;
                }
                let Some(parent) = model.declaration(cur).above() else {
                    break;
                };
                cur = parent.sym();
            }
        }
        decl.as_kind::<kind::CallableDecl>()
            .and_then(|callable| callable.sound())
            .is_some_and(|body| body.root().has_where_choice())
    }

    /// Whether `key` has a declarative postcondition/body (`∈ T where (...)`, `? where (...)`, or
    /// `min/max ... by ...`) that Rust must implement algorithmically, either directly or by
    /// delegating directly to a private `.fair` helper `fn` or inherent `op` with one.
    #[must_use]
    pub fn node_has_declarative_postcondition(&self, key: NodeKey) -> bool {
        fn body_is_declarative(callable: Declared<'_, kind::CallableDecl>) -> bool {
            callable
                .sound()
                .is_some_and(|body| body.root().has_declarative_choice())
        }

        fn is_private_declarative_helper(
            decl: Declared<'_, fair_sema::model::declared::Any>,
        ) -> bool {
            if let Some(target) = decl.as_kind::<kind::Fn>() {
                return !target.exported()
                    && body_is_declarative(Declared::<kind::CallableDecl>::from(target));
            }
            if let Some(target) = decl.as_kind::<kind::Method>() {
                return !target.exported()
                    && body_is_declarative(Declared::<kind::CallableDecl>::from(target));
            }
            false
        }

        let Some(decl) = self.declared(key) else {
            return false;
        };
        if let Some(callable) = decl.as_kind::<kind::CallableDecl>() {
            if body_is_declarative(callable) {
                return true;
            }
            for (callee, _) in callable.written_calls() {
                if is_private_declarative_helper(callee.declared()) {
                    return true;
                }
            }
        }
        let uses = self.uses();
        for child in self.children(key) {
            let Some(child_node) = child.as_node() else {
                continue;
            };
            if !child_node.kind.is_rule() {
                continue;
            }
            for read_key in uses.reads(child_node.key) {
                if self
                    .declared(read_key)
                    .is_some_and(is_private_declarative_helper)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Keyed `rule` nodes in this design that reference `key` or stand directly under `key`, in
    /// deterministic sorted order.
    #[must_use]
    pub fn rules_citing(&self, key: NodeKey) -> Vec<NodeKey> {
        let mut rules: BTreeSet<NodeKey> = BTreeSet::new();
        for reader in self.uses().readers(key) {
            if reader != key && self.node(reader).is_some_and(|node| node.kind.is_rule()) {
                rules.insert(reader);
            }
        }
        for child in self.children(key) {
            if let Some(node) = child.as_node()
                && node.key != key
                && node.kind.is_rule()
            {
                rules.insert(node.key);
            }
        }
        rules.into_iter().collect()
    }

    /// Whether `key` declares a `pub` (exported) symbol in `.fair`.
    #[must_use]
    pub fn node_is_pub(&self, key: NodeKey) -> bool {
        self.declared(key).is_some_and(|decl| decl.exported())
    }

    /// Whether `key` declares a `pub opaque record` whose internal fields are
    /// hidden across deliverable boundaries.
    #[must_use]
    pub fn node_is_opaque(&self, key: NodeKey) -> bool {
        let Some(decl) = self.declared(key) else {
            return false;
        };
        (decl.as_kind::<kind::Record>()).is_some_and(|record| self.record_is_opaque(record.id()))
    }

    /// Whether the record `record` is declared `opaque`.
    pub(crate) fn record_is_opaque(&self, record: RecordId) -> bool {
        let names = self.modelled().signed().names();
        let at = names.symbols().at(record);
        (names.files().node(at))
            .is_some_and(|node| node.head().is_ok_and(fair_syntax::InStore::is_opaque))
    }

    /// Whether `key` carries a `via cost.table` attribute in `.fair`, signaling that
    /// the carried container must use a keyed indexed lookup structure rather than a flat scan.
    #[must_use]
    pub fn node_has_cost_table(&self, key: NodeKey) -> bool {
        self.modelled().written().any(|attr| {
            if attr.at().file.is_std() {
                return false;
            }
            if self.uses().keyed(attr.on()) != Some(key) {
                return false;
            }
            let raw = attr.record().path().to_string();
            let norm = raw.strip_prefix("std.").unwrap_or(&raw);
            norm == "cost.table"
        })
    }

    /// The `via cost.budget` attribute clause on `key`, when `key` declares a cost budget
    /// in `.fair`, signaling that the carried operation must stay sub-quadratic in its inputs.
    #[must_use]
    pub fn node_cost_budget(&self, key: NodeKey) -> Option<String> {
        self.modelled().written().find_map(|attr| {
            if attr.at().file.is_std() {
                return None;
            }
            if self.uses().keyed(attr.on()) != Some(key) {
                return None;
            }
            let raw = attr.record().path().to_string();
            let norm = raw.strip_prefix("std.").unwrap_or(&raw);
            if norm != "cost.budget" {
                return None;
            }
            Some(
                self.keyed()
                    .attribute(attr.at())
                    .unwrap_or_else(|| "via cost.budget".to_owned()),
            )
        })
    }

    /// For a `.fair` `record` `key`, the names of its fields whose declared type is a `map[...]`
    /// (unwrapping optional/refined wrappers). Used so structural indexing checks distinguish
    /// pre-existing metadata map fields from keyed index maps added for `via cost.table`.
    #[must_use]
    pub fn node_record_map_fields(&self, key: NodeKey) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Some(decl) = self.declared(key) else {
            return out;
        };
        let Some(record) = decl.as_kind::<kind::Record>() else {
            return out;
        };
        let model = self.modelled();
        let signed = model.signed();
        let symbols = signed.names().symbols();
        let types = signed.types();
        let sigs = signed.sigs();
        for &field in symbols.under::<fair_names::symbols::FieldId>(
            fair_names::symbols::FieldOwner::Record(record.id()),
        ) {
            let Ok(&ty) = sigs.of(field) else {
                continue;
            };
            let mut cur = ty;
            let is_map = loop {
                match types.kind(cur) {
                    fair_types::kind::TyForm::Map(_) => break true,
                    fair_types::kind::TyForm::Optional(opt) => cur = opt.0,
                    fair_types::kind::TyForm::Refined(refd) => cur = refd.of,
                    _ => break false,
                }
            };
            if is_map {
                out.insert(symbols.get(field.symbol()).name().as_str().to_owned());
            }
        }
        out
    }

    /// Public surface of `key` for skeleton views, or [`fair_syntax::DeclSurface::Hidden`] for private helpers.
    #[must_use]
    pub fn surface(&self, key: NodeKey) -> Option<fair_syntax::DeclSurface> {
        let node_ref = self.uses().node(key)?;
        let file = self
            .modelled()
            .signed()
            .names()
            .files()
            .file(node_ref.file)?;
        file.surface(node_ref.slot, self.node_is_pub(key))
    }

    /// Keyed type and interface nodes referenced in the public surface of `key`.
    #[must_use]
    pub fn surface_type_uses(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        let Some(node_ref) = self.uses().node(key) else {
            return BTreeSet::new();
        };
        let Some(file) = self.modelled().signed().names().files().file(node_ref.file) else {
            return BTreeSet::new();
        };
        let spans = file.surface_type_spans(node_ref.slot, self.node_is_pub(key));
        if spans.is_empty() {
            return BTreeSet::new();
        }
        let uses = self.uses();
        let mut out = BTreeSet::new();
        for child in self.under(key) {
            out.extend(uses.reads_in_spans(child, &spans, |n| self.modelled().span(n)));
        }
        out
    }

    /// For a `pub opaque record` `key`, the field names explicitly marked `pub`.
    #[must_use]
    pub fn node_opaque_pub_fields(&self, key: NodeKey) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Some(decl) = self.declared(key) else {
            return out;
        };
        let Some(record) = decl.as_kind::<kind::Record>() else {
            return out;
        };
        let model = self.modelled();
        let symbols = model.signed().names().symbols();
        for &field in symbols.under::<fair_names::symbols::FieldId>(
            fair_names::symbols::FieldOwner::Record(record.id()),
        ) {
            let sym = symbols.get(field.symbol());
            if sym.exported() {
                out.insert(sym.name().as_str().to_owned());
            }
        }
        out
    }

    /// Whether `key` is a 0-parameter function whose body is a constant boolean literal
    /// (`fn foo → bool = true` / `false`), i.e., a disguised test-anchor stub rather than real logic.
    #[must_use]
    pub fn node_is_trivial_const_fn(&self, key: NodeKey) -> bool {
        let Some(decl) = self.declared(key) else {
            return false;
        };
        if decl.as_kind::<kind::Fn>().is_none() {
            return false;
        }
        let Some(raw) = self.whole(key) else {
            return false;
        };
        let Some((head, body)) = raw.split_once('=') else {
            return false;
        };
        if head.contains('(') {
            return false;
        }
        matches!(body.trim(), "true" | "false")
    }

    /// External keyed design nodes referenced (via `use` or qualified paths) by parts held by
    /// `deliverable`, excluding nodes held by `deliverable` itself.
    #[must_use]
    pub fn external_uses(&self, deliverable: &Deliverable) -> BTreeSet<NodeKey> {
        let uses = self.uses();
        let mut owned: BTreeSet<NodeKey> = BTreeSet::new();
        for part in self.parts() {
            if let Some(node) = part.as_node()
                && self.holds_part(deliverable, part)
            {
                owned.insert(node.key);
            }
        }
        let mut external = BTreeSet::new();
        for &key in &owned {
            for target in uses.reads(key) {
                if !owned.contains(&target) {
                    external.insert(target);
                }
            }
        }
        external
    }

    fn unused_exports_in(
        &self,
        deliverable: &Deliverable,
        uses: &super::uses::Uses,
        read_outside: &BTreeSet<NodeKey>,
    ) -> Vec<NodeAt> {
        let mut owned: BTreeSet<NodeKey> = BTreeSet::new();
        let mut exported_order: Vec<NodeKey> = Vec::new();
        let mut exported: BTreeSet<NodeKey> = BTreeSet::new();
        let mut boundary: BTreeSet<NodeKey> = BTreeSet::new();
        for part in self.parts() {
            let Some(node) = part.as_node() else {
                continue;
            };
            if self.holds_part(deliverable, part) {
                owned.insert(node.key);
                if node.parent.is_none()
                    && node.kind != PartKind::Section
                    && self.keyed().is_top_exported(node.key)
                {
                    exported_order.push(node.key);
                    exported.insert(node.key);
                    if node.kind.is_interface()
                        || matches!(
                            node.kind,
                            PartKind::Component | PartKind::Fn | PartKind::Effect | PartKind::Rule
                        )
                    {
                        boundary.insert(node.key);
                    }
                }
            }
        }
        let mut needed: BTreeSet<NodeKey> = boundary;
        for &key in &exported {
            let used_outside = self.under(key).into_iter().any(|child| {
                read_outside.contains(&child)
                    || uses.readers(child).any(|reader| !owned.contains(&reader))
            });
            if used_outside {
                needed.insert(key);
            }
        }
        let opaque_pub_spans = |key: NodeKey| -> Option<Vec<fair_lang_base::Span>> {
            let record = self.declared(key)?.as_kind::<kind::Record>()?;
            let model = self.modelled();
            let names = model.signed().names();
            let symbols = names.symbols();
            let node = names.files().node(symbols.at(record.id()))?;
            let head = node.head().ok()?;
            if !head.is_opaque() {
                return None;
            }
            let fields = symbols.under::<fair_names::symbols::FieldId>(
                fair_names::symbols::FieldOwner::Record(record.id()),
            );
            let spans = fields
                .iter()
                .filter(|f| symbols.get(f.symbol()).exported())
                .map(|f| {
                    let at = symbols.at(*f);
                    names.files().span(fair_syntax::NodeRef {
                        file: at.name.file,
                        slot: fair_syntax::Slot::from(at.ty),
                    })
                })
                .collect();
            Some(spans)
        };
        loop {
            let mut added = false;
            for key in needed.iter().copied().collect::<Vec<_>>() {
                for child in self.under(key) {
                    if child != key && self.declared(child).is_some_and(|decl| !decl.exported()) {
                        continue;
                    }
                    let targets: Vec<NodeKey> = match opaque_pub_spans(child) {
                        Some(spans) => uses
                            .reads_in_spans(child, &spans, |n| self.modelled().span(n))
                            .into_iter()
                            .collect(),
                        None => uses.reads(child).collect(),
                    };
                    for target in targets {
                        for anc in std::iter::once(target).chain(self.keyed().ancestors(target)) {
                            if exported.contains(&anc) && needed.insert(anc) {
                                added = true;
                            }
                        }
                    }
                }
            }
            if !added {
                break;
            }
        }
        exported_order
            .into_iter()
            .filter(|key| !needed.contains(key))
            .map(|key| self.node_at(key))
            .collect()
    }

    fn duplicate_store_files_in(&self, deliverable: &Deliverable) -> Vec<DuplicateStoreFile> {
        fn field_of<'m>(
            rec: Declared<'m, kind::Record>,
            name: &str,
        ) -> Option<Declared<'m, kind::Field>> {
            rec.fields().find(|f| f.name().as_str() == name)
        }
        let within = self.bare_interpreted();
        let model = within.model();
        let rec_of = |name: &str| {
            let dotted = format!("std.store.{name}");
            let short = format!("store.{name}");
            model.every::<kind::Record>().find(|r| {
                let p = r.path().to_string();
                p == dotted || p == short
            })
        };
        let (Some(file_rec), Some(dir_rec)) = (rec_of("file"), rec_of("dir")) else {
            return Vec::new();
        };
        let (Some(file_path), Some(file_under), Some(dir_path), Some(dir_under)) = (
            field_of(file_rec, "path"),
            field_of(file_rec, "under"),
            field_of(dir_rec, "path"),
            field_of(dir_rec, "under"),
        ) else {
            return Vec::new();
        };
        let mut dirs = BTreeMap::new();
        for (sym, val) in within.declared_values(dir_rec) {
            if let (Some(at), Ok(fields)) = (sym.at(), val)
                && let Some(step) = read_store_step(&fields, dir_path, dir_under)
            {
                dirs.insert(at, step);
            }
        }
        let mut key_by_ref = BTreeMap::new();
        for part in self.parts() {
            if let Some(node) = part.as_node()
                && let Some(at) = self.uses().node(node.key)
            {
                key_by_ref.insert(at, (node.key, part.file.folder().clone()));
            }
        }
        let mut by_path: BTreeMap<String, Vec<(NodeKey, FolderPath)>> = BTreeMap::new();
        for (sym, val) in within.declared_values(file_rec) {
            let (Some(at), Ok(fields)) = (sym.at(), val) else {
                continue;
            };
            let Some((key, folder)) = key_by_ref.get(&at).cloned() else {
                continue;
            };
            let Some((own, under)) = read_store_step(&fields, file_path, file_under) else {
                continue;
            };
            if let Some(full) = join_store_steps(own, under, &dirs) {
                by_path.entry(full).or_default().push((key, folder));
            }
        }
        let mut duplicates = Vec::new();
        for (path, entries) in by_path {
            if entries.len() < 2 {
                continue;
            }
            for &(key, _) in &entries {
                if !self
                    .part(&PartKey::Section(key))
                    .is_some_and(|part| self.holds_part(deliverable, part))
                {
                    continue;
                }
                if let Some(&(other, _)) = entries.iter().find(|(k, _)| *k != key) {
                    duplicates.push(DuplicateStoreFile {
                        file: self.node_at(key),
                        other: self.node_at(other),
                        path: path.clone(),
                    });
                }
            }
        }
        duplicates
    }

    /// Structural hygiene checks over the nodes held by `deliverable`: disconnected leaves,
    /// prose-only logic, unused `pub` exports, and duplicate `store.file` paths. An export that
    /// holds or is one of `read_outside`, the nodes code outside the deliverable reads through
    /// their `pub` paths, such as its crate's own `tests/`, is used.
    #[must_use]
    pub fn scope_hygiene(
        &self,
        deliverable: &Deliverable,
        read_outside: &BTreeSet<NodeKey>,
    ) -> ScopeHygiene {
        let uses = self.uses();
        let on_path = self.on_path_keys(uses);
        let ruled = uses.reached(
            (self.parts().iter())
                .filter_map(Part::as_node)
                .filter(|node| node.kind.is_rule())
                .flat_map(|node| self.under(node.key)),
        );
        let deliverables = self.deliverables();
        let mut off_path = Vec::new();
        let mut unreferenced = Vec::new();
        let mut prose_logic = Vec::new();
        for part in self.parts() {
            if !self.holds_part(deliverable, part) {
                continue;
            }
            let Some(node) = part.as_node() else {
                continue;
            };
            if node.kind.is_leaf() && !deliverables.declares(&node.key) {
                let key = node.key;
                if !on_path.contains(&key) && !ruled.contains(&key) {
                    let referenced = uses.readers(key).any(|at| !self.under(key).contains(&at));
                    if referenced {
                        off_path.push(self.node_at(key));
                    } else {
                        unreferenced.push(self.node_at(key));
                    }
                }
            }
            let effect_on_transition = node.kind == PartKind::Effect
                && uses.readers(node.key).any(|reader| {
                    self.part(&PartKey::Section(reader))
                        .and_then(Part::as_node)
                        .is_some_and(|r| {
                            matches!(
                                r.kind,
                                PartKind::Transition | PartKind::Case | PartKind::Machine
                            )
                        })
                });
            if !effect_on_transition && self.is_prose_only(node, true) {
                prose_logic.push(self.node_at(node.key));
            }
        }
        ScopeHygiene {
            off_path,
            unreferenced,
            prose_logic,
            unused_exports: self.unused_exports_in(deliverable, uses, read_outside),
            duplicate_store_files: self.duplicate_store_files_in(deliverable),
        }
    }

    fn shape_words(&self, in_scope: &dyn Fn(&Part) -> bool) -> (Words, Vec<(DesignPath, Words)>) {
        let mut all = Words::default();
        let mut files = Vec::new();
        for sheet in self.sheets() {
            if !self.parts_in(sheet.path).iter().any(in_scope) {
                continue;
            }
            let words = sheet.words();
            all = all.add(words);
            if !words.is_empty() {
                files.push((sheet.path.clone(), words));
            }
        }
        (all, files)
    }

    fn untyped(&self, list: bool) -> ReadAnswer {
        let model = self.modelled();
        let mut written = 0usize;
        let mut loose: Vec<Loose> = Vec::new();
        for body in model.written_bodies() {
            for (at_node, failed) in body.nodes() {
                let span = model.span(at_node);
                let Some(at) = self.keyed().located(span) else {
                    continue;
                };
                written = written.saturating_add(1);
                let Some(failed) = failed else {
                    continue;
                };
                let code = Diags::of(failed).into_iter().next();
                loose.push(Loose {
                    at,
                    code: code.map(fair_lang_base::Diag::code),
                    text: self.keyed().expression(at_node).unwrap_or_default(),
                });
            }
        }
        loose.sort();
        if list {
            return ReadAnswer(Answer::Loose(loose));
        }
        let mut by: BTreeMap<Option<&'static DeclaredCode>, usize> = BTreeMap::new();
        for one in loose {
            *by.entry(one.code).or_default() += 1;
        }
        ReadAnswer(Answer::Untyped { written, by })
    }
}

impl Count {
    fn add(&mut self, counted: bool) {
        self.of = self.of.saturating_add(1);
        self.count = self.count.saturating_add(usize::from(counted));
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let within =
            (self.within.as_ref()).map_or_else(|| "-".to_owned(), |name| name.cited().to_string());
        write!(f, "{} {within} {}", self.at, self.written)
    }
}

impl fmt::Display for Loose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.at)?;
        if let Some(code) = self.code {
            write!(f, "{code}")?;
        }
        write!(f, " `{}`", self.text)
    }
}

fn join_store_steps(
    own: String,
    mut under: Option<fair_syntax::NodeRef>,
    dirs: &BTreeMap<fair_syntax::NodeRef, (String, Option<fair_syntax::NodeRef>)>,
) -> Option<String> {
    let mut steps = vec![own];
    for _ in 0..32 {
        let Some(parent_at) = under else { break };
        let (step, next) = dirs.get(&parent_at)?;
        steps.push(step.clone());
        under = *next;
    }
    let mut full = String::new();
    for step in steps.iter().rev() {
        if step.starts_with('/') || full.is_empty() {
            full.clone_from(step);
        } else {
            full = format!("{}/{step}", full.trim_end_matches('/'));
        }
    }
    Some(full)
}

fn read_store_step(
    fields: &fair_sema::model::value::ModelPartial<'_>,
    pf: Declared<'_, kind::Field>,
    uf: Declared<'_, kind::Field>,
) -> Option<(String, Option<fair_syntax::NodeRef>)> {
    let step = fields.field(pf)?.raw().optional_text()??.to_owned();
    let under_val = fields.field(uf)?;
    let under = if let Some(parent) = under_val.declared() {
        Some(parent.at()?)
    } else if under_val.raw().optional_text() == Some(None) {
        None
    } else {
        return None;
    };
    Some((step, under))
}

/// The folder `words` name as a path of folders: the design folder itself for a dot, else its names parted by dots; none where they are no path.
fn folder_words(words: &str) -> Option<FolderPath> {
    match NodePath::scope(words).ok()? {
        None => Some(FolderPath::top()),
        Some(path) => Some(FolderPath::of(path.steps().iter().cloned())),
    }
}

/// Whether a part lies in the region a read is asked over.
type InRegion<'d> = Box<dyn Fn(&Part) -> bool + 'd>;

impl fmt::Display for ReadAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = |f: &mut fmt::Formatter<'_>, each: &mut dyn Iterator<Item = String>| {
            for (i, line) in each.enumerate() {
                if i > 0 {
                    f.write_str("\n")?;
                }
                f.write_str(&line)?;
            }
            Ok(())
        };
        match &self.0 {
            Answer::Show {
                node,
                written,
                attributes,
            } => {
                writeln!(f, "{node}\n{written}")?;
                if !attributes.is_empty() {
                    f.write_str("attributes:\n")?;
                    for attribute in attributes {
                        writeln!(f, "  {attribute}")?;
                    }
                }
                Ok(())
            }
            Answer::Refs { node, references } => {
                writeln!(f, "{node}: {} references", references.len())?;
                lines(f, &mut references.iter().map(ToString::to_string))
            }
            Answer::Interface(folders) => {
                for one in folders {
                    writeln!(f, "folder {}", one.folder.shown())?;
                    for (node, head) in &one.nodes {
                        writeln!(f, "{head}  # {node}")?;
                    }
                }
                Ok(())
            }
            Answer::Grants { grants, .. } => lines(
                f,
                &mut grants.iter().map(|grant| {
                    let place =
                        (grant.at.as_ref()).map_or_else(String::new, |at| format!("  # {at}"));
                    format!("{} on {}{place}", grant.op, grant.to)
                }),
            ),
            Answer::Shape(shape) => {
                for (counted, count) in &shape.counts {
                    writeln!(f, "{}: {} of {}", counted.label(), count.count, count.of)?;
                }
                write!(f, "all files: {}", shape.words)?;
                for (file, words) in &shape.files {
                    write!(f, "\n  {file}: {words}")?;
                }
                Ok(())
            }
            Answer::Nodes(nodes) => lines(f, &mut nodes.iter().map(ToString::to_string)),
            Answer::Untyped { written, by } => {
                let untyped: usize = by.values().sum();
                write!(
                    f,
                    "expressions with no type: {untyped} of {written} written"
                )?;
                for (code, n) in by {
                    write!(f, "\n  ")?;
                    if let Some(code) = code {
                        write!(f, "{code}")?;
                    }
                    write!(f, ": {n}")?;
                }
                Ok(())
            }
            Answer::Loose(loose) => lines(f, &mut loose.iter().map(ToString::to_string)),
            Answer::Diff(changed) => lines(
                f,
                &mut changed
                    .iter()
                    .flat_map(Described::lines)
                    .map(|line| line.to_string()),
            ),
            Answer::Explain(rows) => lines(f, &mut rows.iter().map(ToString::to_string)),
            Answer::Open(items) => lines(f, &mut items.iter().map(ToString::to_string)),
            Answer::Profile(text) | Answer::Render { text, .. } => f.write_str(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Declarations, DesignText, Std, fixture};
    use fair_base::DesignFile;
    use fair_form::Format as _;

    #[test]
    fn shape_reaches_pub_interface_provisions_and_case_arms() {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "lib/lib.fair".parse().expect("design path");
        let source = r"# fair
pub enum Step = first | second
pub interface LibApi
  op compute(Step) → int
fn helper_a(x: int) → int = x
fn helper_b(x: int) → int = x
fn dead_helper(x: int) → int = x
fn compute_impl(s: Step) → int
  | Step.first → helper_a(1)
  | Step.second → helper_b(2)
record LibEnv { tag: int }
  provides LibApi
    op compute = compute_impl(input)
";
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        let design = Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        );
        let notes = Notes::default();
        let ask_shape = |list| {
            design
                .ask(&Query::Shape { region: None, list }, &notes)
                .expect("shape query")
        };

        let summary = ask_shape(None);
        let Answer::Shape(shape) = &summary.0 else {
            panic!("expected Shape answer");
        };
        let on_path = shape
            .counts
            .iter()
            .find(|(k, _)| *k == Counted::OnPath)
            .map(|(_, c)| *c)
            .expect("on_path count");
        assert!(
            on_path.count >= 4,
            "expected interface + impl + case callees on path, got {summary}"
        );

        let Answer::Nodes(off_path) = ask_shape(Some(Listed::OffPath)).0 else {
            panic!("expected Nodes answer for off_path");
        };
        assert!(
            off_path.is_empty(),
            "pub interface + provides + case arms should leave 0 off-path nodes, got: {off_path:?}"
        );

        let Answer::Nodes(unreferenced) = ask_shape(Some(Listed::Unreferenced)).0 else {
            panic!("expected Nodes answer for unreferenced");
        };
        assert_eq!(
            unreferenced.len(),
            1,
            "only dead_helper should be unreferenced, got: {unreferenced:?}"
        );
        assert!(
            unreferenced[0].to_string().contains("lib.dead_helper"),
            "expected lib.dead_helper, got: {}",
            unreferenced[0]
        );
    }

    #[test]
    fn shape_and_hygiene_treat_pub_fn_as_library_boundary() {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "lib/lib.fair".parse().expect("design path");
        let source = r#"# fair
via deliver.crate { path = "../lib" }
deliver.check lint { program = "cargo", args = ["clippy"] }
pub enum Mode = fast | safe
pub record Outcome { value: int }
pub const unused_const: int = 99
fn helper(x: int) → int = x
fn dead_helper(x: int) → int = x
pub fn run(m: Mode) → Outcome
  | Mode.fast → Outcome { value = helper(1) }
  | Mode.safe → Outcome { value = helper(2) }
"#;
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        let design = Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        );
        let deliverable = design.deliverables().iter().next().expect("deliverable");
        let hygiene = design.scope_hygiene(deliverable, &BTreeSet::new());
        assert!(
            hygiene.off_path.is_empty(),
            "expected no off-path nodes, got: {:?}",
            hygiene.off_path
        );
        assert_eq!(hygiene.unreferenced.len(), 1);
        assert!(
            hygiene
                .unreferenced
                .iter()
                .any(|n| n.to_string().contains("lib.dead_helper"))
        );
        assert_eq!(
            hygiene.unused_exports.len(),
            1,
            "only unused_const should be flagged unused_export; got: {:?}",
            hygiene.unused_exports
        );
        assert!(
            hygiene.unused_exports[0]
                .to_string()
                .contains("lib.unused_const")
        );
    }

    #[test]
    fn an_export_code_outside_reads_is_used_with_the_exports_its_signature_names() {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "lib/lib.fair".parse().expect("design path");
        let source = r#"# fair
via deliver.crate { path = "../lib" }
pub record Limits { max: int }
pub const defaults: Limits = Limits { max = 1 }
pub const unread: int = 2
pub fn run(x: int) → int = x
"#;
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        let design = Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        );
        let deliverable = design.deliverables().iter().next().expect("deliverable");
        let unused = |read_outside: &BTreeSet<NodeKey>| -> Vec<String> {
            (design
                .scope_hygiene(deliverable, read_outside)
                .unused_exports)
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        let named = |found: &[String], name: &str| found.iter().any(|n| n.contains(name));
        let unread = unused(&BTreeSet::new());
        assert!(
            ["lib.Limits", "lib.defaults", "lib.unread"]
                .iter()
                .all(|name| named(&unread, name)),
            "no design reads the three exports: {unread:?}"
        );
        let defaults = (design.parts().iter())
            .filter_map(Part::as_node)
            .find(|node| node.name().to_string().ends_with("defaults"))
            .expect("defaults node")
            .key;
        let read = unused(&BTreeSet::from([defaults]));
        assert_eq!(
            read,
            unread
                .iter()
                .filter(|n| n.contains("lib.unread"))
                .cloned()
                .collect::<Vec<_>>(),
            "code outside reads defaults, whose type is Limits"
        );
    }

    fn load_opaque_pair(lib_src: &str, caller_src: &str) -> Design {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let lib_path: DesignPath = "lib/lib.fair".parse().expect("lib path");
        let caller_path: DesignPath = "caller/caller.fair".parse().expect("caller path");
        let lib_text = DesignText::read_bytes(lib_src.as_bytes()).expect("lib text");
        let caller_text = DesignText::read_bytes(caller_src.as_bytes()).expect("caller text");
        let unkeyed = Design::load(
            &std,
            [
                (DesignFile::fair(lib_path.clone()), lib_text.clone()),
                (DesignFile::fair(caller_path.clone()), caller_text.clone()),
            ]
            .into_iter()
            .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        Design::load(
            &std,
            [
                (DesignFile::fair(lib_path), lib_text),
                (DesignFile::fair(caller_path), caller_text),
                (DesignFile::IDS, ids),
            ]
            .into_iter()
            .collect(),
        )
    }

    const OPAQUE_LIB_SRC: &str = r#"# fair
via deliver.crate { path = "../lib" }
enum Below = leaf | branch { count: int }
pub record UnusedHelper { tag: int }
pub opaque record Part { key: text, below: Below, helper: UnusedHelper } where key ≠ ""
pub opaque record PlanTile { pub key: text, stage: int }
fn make_part → Part = Part { key = "root", below = Below.leaf, helper = UnusedHelper { tag = 0 } }
pub fn part_key(p: Part) → text = p.key
pub fn make_tile(k: text, s: int) → PlanTile = PlanTile { key = k, stage = s }
"#;

    #[test]
    fn opaque_record_interface_redaction_and_unused_exports() {
        let caller_ok_src = r"# fair
use lib
pub fn read_pub_field(t: lib.PlanTile) → text = t.key
pub fn match_pub_field(t: lib.PlanTile) → text
  | lib.PlanTile { key = @k } → k
pub fn use_part(p: lib.Part) → text = lib.part_key(p)
";
        let ok_design = load_opaque_pair(OPAQUE_LIB_SRC, caller_ok_src);
        let ok_checked = ok_design.check(Vec::new());
        let ok_findings: Vec<String> = ok_checked
            .findings()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            ok_findings.is_empty(),
            "expected valid opaque record design to have 0 findings, got: {ok_findings:?}"
        );
        let lib_folder: FolderPath = "lib".parse().expect("lib folder");
        let iface_view = ok_design
            .interface_view(&lib_folder)
            .expect("interface view");
        assert!(
            iface_view.contains("pub opaque record Part\n"),
            "expected Part to redact all private fields and where clause, got:\n{iface_view}"
        );
        assert!(
            iface_view.contains("pub opaque record PlanTile { pub key: text, ... }\n"),
            "expected PlanTile to show only pub key + ellipsis, got:\n{iface_view}"
        );
        let deliverable = ok_design.deliverables().iter().next().expect("deliverable");
        let hygiene = ok_design.scope_hygiene(deliverable, &BTreeSet::new());
        assert!(
            hygiene
                .unused_exports
                .iter()
                .any(|n| n.to_string().contains("lib.UnusedHelper")),
            "expected UnusedHelper (referenced only by a private field of Part) to be unused_export, got: {:?}",
            hygiene.unused_exports
        );
    }

    #[test]
    fn opaque_record_rejects_cross_folder_private_access() {
        let caller_bad_src = r#"# fair
use lib
pub record BadSpread { ...lib.Part, extra: int }
pub fn bad_read(t: lib.PlanTile) → int = t.stage
pub fn bad_match(t: lib.PlanTile) → int
  | lib.PlanTile { stage = @s } → s
pub fn bad_construct → lib.PlanTile = lib.PlanTile { key = "a", stage = 1 }
"#;
        let bad_design = load_opaque_pair(OPAQUE_LIB_SRC, caller_bad_src);
        let bad_checked = bad_design.check(Vec::new());
        let bad_findings: Vec<String> = bad_checked
            .findings()
            .iter()
            .map(ToString::to_string)
            .collect();
        let private_msgs: Vec<&str> = bad_findings
            .iter()
            .filter(|line| line.contains("[names.private]"))
            .map(String::as_str)
            .collect();
        assert!(
            private_msgs
                .iter()
                .any(|m| m.contains("cannot be spread outside its folder")),
            "expected spread private error, got: {bad_findings:?}"
        );
        assert!(
            private_msgs
                .iter()
                .any(|m| m.contains("stage") && m.contains("private to its folder")),
            "expected private field read/match error, got: {bad_findings:?}"
        );
        assert!(
            private_msgs
                .iter()
                .any(|m| m.contains("cannot construct") && m.contains("private fields")),
            "expected private construction error, got: {bad_findings:?}"
        );
        assert!(
            private_msgs.len() >= 4,
            "expected at least 4 names.private findings (spread, read, match, construct), got: {bad_findings:?}"
        );
    }

    const OUTCOME_LIB_SRC: &str = r#"# fair
pub opaque record Handle { id: text }
pub record Err { msg: text }
pub fn handle_id(h: Handle) → text = h.id
pub fn open_one(ok: bool) → Handle ∪ Err = (
  match ok
  | true → Handle { id = "h1" }
  | false → Err { msg = "boom" }
)
pub fn find_one(code: int) → Handle? ∪ Err = (
  match code
  | 0 → none
  | 1 → Handle { id = "h1" }
  | else → Err { msg = "boom" }
)
pub fn same_arms(ok: bool) → Result[int, int] = (
  match ok
  | true → Result.ok { value = 7 }
  | false → Result.err { error = 9 }
)
"#;

    #[test]
    fn bound_in_type_pattern_matches_opaque_records_subsums_and_result() {
        let caller_src = r#"# fair
use lib
pub fn describe_open(ok: bool) → text = (
  match lib.open_one(ok)
  | @h ∈ lib.Handle → lib.handle_id(h)
  | @e ∈ lib.Err → e.msg
)
  rule r_open_ok must then describe_open(true) = "h1" ∧ describe_open(false) = "boom"

pub fn describe_find_subsum(code: int) → text = (
  match lib.find_one(code)
  | @e ∈ lib.Err → e.msg
  | @maybe_h → (
    match maybe_h
    | none → "none"
    | @h → lib.handle_id(h)
  )
)
  rule r_find_cases must then (
    describe_find_subsum(0) = "none"
    ∧ describe_find_subsum(1) = "h1"
    ∧ describe_find_subsum(2) = "boom"
  )

pub fn describe_find_opt(r: lib.Handle? ∪ lib.Err) → text = (
  match r
  | @maybe_h ∈ lib.Handle? → (
    match maybe_h
    | none → "none"
    | @h → lib.handle_id(h)
  )
  | @e ∈ lib.Err → e.msg
)
  rule r_find_opt_err must when r = lib.Err { msg = "x" } then describe_find_opt(r) = "x"
  rule r_find_opt_none must then describe_find_opt(none) = "none"

pub fn describe_any(r: lib.Handle ∪ lib.Err) → text = (
  match r
  | @h ∈ lib.Handle → lib.handle_id(h)
  | @e ∈ lib.Err → e.msg
)
  rule r_sym_err must when r = lib.Err { msg = "bad" } then describe_any(r) = "bad"

pub fn chain_open(a: bool, b: bool) → lib.Handle ∪ lib.Err = (
  match lib.open_one(a)
  | @e ∈ lib.Err → e
  | _ → (
    match lib.open_one(b)
    | @e ∈ lib.Err → e
    | @h → h
  )
)
  rule r_chain_open must then (
    chain_open(true, false) = lib.Err { msg = "boom" }
    ∧ chain_open(false, true) = lib.Err { msg = "boom" }
  )

pub fn unwrap_same(ok: bool) → int = (
  match lib.same_arms(ok)
  | Result.ok { value = @v } → v
  | Result.err { error = @e } → e
)
  rule r_same must then unwrap_same(true) = 7 ∧ unwrap_same(false) = 9
"#;
        let design = load_opaque_pair(OUTCOME_LIB_SRC, caller_src);
        let checked = design.check(Vec::new());
        let findings: Vec<String> = checked.findings().iter().map(ToString::to_string).collect();
        assert!(
            findings.is_empty(),
            "expected zero findings for @x ∈ T, sub-sum narrowing, and result[T, E], got: {findings:?}"
        );

        let incomplete_caller = r"# fair
use lib
pub fn missing_err(ok: bool) → text = (
  match lib.open_one(ok)
  | @h ∈ lib.Handle → lib.handle_id(h)
)
";
        let bad = load_opaque_pair(OUTCOME_LIB_SRC, incomplete_caller);
        let bad_checked = bad.check(Vec::new());
        let bad_findings: Vec<String> = bad_checked
            .findings()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            bad_findings
                .iter()
                .any(|f| f.contains("[matches.uncovered]")),
            "expected matches.uncovered when Err arm omitted, got: {bad_findings:?}"
        );
    }

    fn load_dossier_fixture() -> Design {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "demo/demo.fair".parse().expect("design path");
        let source = r#"# fair
use std.clock
use std.cost
use std.observed
use std.store

pub type Pos = int where self ≥ 1

pub record Plain { id: int }

store.file data_file { path = "data.json", holds = Plain }

pub opaque record Bounded { id: int, pub tag: text } where id > 0
  via reject { kind = compile_fail }
  via cost.table
  pub op pick(self, n: int) → int = helper_pick(n)
    via restrict { callers = { "demo" } }
    via cost.budget { all = true }

pub enum Status = ready | waiting via clock.timer { after = 5s }
  via must_use
  via wire { case = snake }

fn helper_pick(n: int) → int ∈ int where self ≥ n

pub fn plain_double(n: int) → int = n + n

pub fn filter_only(xs: list[int]) → list[int] = each x ∈ xs where x > 0 · x

pub rule r_plain_double must then ∀ n ∈ int · plain_double(n) = n × 2

pub fn assumed_fn(n: int) → int
  rule r_assumed must then result > 0
    via observed.fact { of = meter, source = "its manual" }

pub component meter
  via observed.outside

pub fn uses_assumed(n: int) → Pos = assumed_fn(n)
"#;
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        )
    }

    #[test]
    fn dossier_helpers_report_via_attributes_where_postconditions_and_citing_rules() {
        let design = load_dossier_fixture();

        let key_of = |name: &str| {
            design
                .resolve(&name.parse::<NodeName>().expect("node name"))
                .unwrap_or_else(|e| panic!("resolve {name}: {e}"))
        };

        let pos = key_of("demo.Pos");
        let plain = key_of("demo.Plain");
        let data_file = key_of("demo.data_file");
        let bounded = key_of("demo.Bounded");
        let pick = key_of("demo.Bounded.pick");
        let status = key_of("demo.Status");
        let helper_pick = key_of("demo.helper_pick");
        let plain_double = key_of("demo.plain_double");
        let filter_only = key_of("demo.filter_only");
        let r_plain_double = key_of("demo.r_plain_double");
        let assumed_fn = key_of("demo.assumed_fn");
        let r_assumed = key_of("demo.assumed_fn.r_assumed");
        let uses_assumed = key_of("demo.uses_assumed");

        let via_names = |key: NodeKey| -> Vec<String> {
            design
                .node_via_attributes(key)
                .into_iter()
                .map(|v| v.name)
                .collect()
        };

        assert!(
            via_names(plain).is_empty(),
            "Plain should have no via attrs"
        );
        assert_eq!(via_names(data_file), vec!["store.file"]);
        assert_eq!(via_names(bounded), vec!["cost.table", "reject"]);
        assert_eq!(via_names(pick), vec!["cost.budget", "restrict"]);
        assert_eq!(via_names(status), vec!["clock.timer", "must_use", "wire"]);

        assert!(design.node_has_where(pos));
        assert!(design.node_has_where(bounded));
        assert!(design.node_has_where(helper_pick));
        assert!(!design.node_has_where(plain));
        assert!(!design.node_has_where(plain_double));
        assert!(
            !design.node_has_where(filter_only),
            "collection comprehension `each ... where` is not a type/record/postcondition where"
        );

        assert!(design.node_has_declarative_postcondition(helper_pick));
        assert!(
            design.node_has_declarative_postcondition(pick),
            "op delegating directly to a declarative private helper fn counts as declarative"
        );
        assert!(!design.node_has_declarative_postcondition(plain_double));
        assert!(!design.node_has_declarative_postcondition(pos));
        assert!(!design.node_has_declarative_postcondition(bounded));

        assert_eq!(design.rules_citing(plain_double), vec![r_plain_double]);
        assert_eq!(design.rules_citing(assumed_fn), vec![r_assumed]);
        assert_eq!(design.rules_citing(plain), Vec::<NodeKey>::new());

        let ledger = design.ledger();
        let assumed_rule_row = ledger
            .rows()
            .iter()
            .find(|r| r.node() == Some(r_assumed))
            .expect("ledger row for r_assumed");
        assert!(assumed_rule_row.is_assumption());
        assert_eq!(assumed_rule_row.outcome(), crate::RowOutcome::Assumed);

        let uses_assumed_row = ledger
            .rows()
            .iter()
            .find(|r| r.node() == Some(uses_assumed))
            .unwrap_or_else(|| {
                panic!(
                    "ledger row for uses_assumed; rows={:?}; findings={:?}",
                    ledger
                        .rows()
                        .iter()
                        .map(|r| format!("{:?} => {}", r.node(), r))
                        .collect::<Vec<_>>(),
                    design
                        .check(Vec::new())
                        .findings()
                        .iter()
                        .map(|f| fair_base::Plainly(f).to_string())
                        .collect::<Vec<_>>()
                )
            });
        assert_ne!(uses_assumed_row.assumed(), []);
    }

    #[test]
    fn dossier_helpers_cover_variant_fields_interfaces_plain_record_methods_and_private_methods() {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "edge/edge.fair".parse().expect("design path");
        let source = r#"# fair
use std.cost

pub enum Packet = data { count: (int where self > 0) via wire_name { name = "cnt" } } | empty

pub record PlainHost { id: int }
  pub op refined_out(self) → (int where self > 0) = 1
  pub op via_private_method(self, floor: int) → int = self.choose_inner(floor)
  op choose_inner(self, floor: int) → int ∈ int where self ≥ floor

pub interface Service
  via cost.budget { all = true }
  op fetch(int) → int | failed { n: (int where self ≥ 0) via wire_name { name = "num" } }
"#;
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        let design = Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        );
        let key_of = |name: &str| {
            design
                .resolve(&name.parse::<NodeName>().expect("node name"))
                .unwrap_or_else(|e| panic!("resolve {name}: {e}"))
        };
        let packet = key_of("edge.Packet");
        let plain_host = key_of("edge.PlainHost");
        let refined_out = key_of("edge.PlainHost.refined_out");
        let via_private_method = key_of("edge.PlainHost.via_private_method");
        let fetch = key_of("edge.Service.fetch");

        let via_names = |key: NodeKey| -> Vec<String> {
            design
                .node_via_attributes(key)
                .into_iter()
                .map(|v| v.name)
                .collect()
        };

        assert!(
            design.node_has_where(packet),
            "enum variant field where must be detected"
        );
        assert_eq!(via_names(packet), vec!["wire_name"]);

        assert!(
            !design.node_has_where(plain_host),
            "refined return on child method must not mark plain parent record as having where"
        );
        assert!(design.node_has_where(refined_out));

        assert!(
            design.node_has_declarative_postcondition(via_private_method),
            "delegation to private inherent method with declarative postcondition must be detected"
        );

        assert!(
            design.node_has_where(fetch),
            "op result variant field where must be detected"
        );
        assert_eq!(via_names(fetch), vec!["cost.budget", "wire_name"]);
    }
}
