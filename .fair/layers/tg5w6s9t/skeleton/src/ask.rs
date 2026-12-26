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
use super::views::Attribute;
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
        todo!()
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
        todo!()
    }
}

impl Counted {
    /// What it counts, as a report labels it.
    pub(crate) const fn label(self) -> &'static str {
        todo!()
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
        todo!()
    }

    /// What it counts, as a report labels it.
    pub(crate) const fn label(self) -> &'static str {
        todo!()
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
        todo!()
    }
}

/// The word its count is asked by, which a command line and a tool's schema offer.
impl fair_base::Word for Listed {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }
}

impl Design {
    /// Answers `query`, each view with what `notes` adds, and a view of
    /// another design with what its own caller adds.
    ///
    /// # Errors
    /// A name names no node, or nothing the query reads.
    pub fn ask(&self, query: &Query, notes: &Notes) -> Result<ReadAnswer, Error> {
        todo!()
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
        todo!()
    }

    /// The region `path` names: a folder of the design where one stands at
    /// `path`, else the node `NodeName::written(path)` names. The one
    /// resolver [`Design::region`] and [`Checked::scope`](crate::Checked::scope)
    /// share.
    ///
    /// # Errors
    /// Where `path` names no folder or node of the design.
    pub(crate) fn region_of(&self, path: &NodePath) -> Result<Region, Error> {
        todo!()
    }

    /// The folder `words` name, as [`Design::region`] reads a folder: the design folder itself for a dot, else its names parted by dots.
    ///
    /// # Errors
    /// Where the words are no path, or name no folder of the design.
    pub fn folder(&self, words: &str) -> Result<FolderPath, Error> {
        todo!()
    }

    /// Whether the design holds `folder`: the design folder itself, or a folder with its own part.
    fn holds_folder(&self, folder: &FolderPath) -> bool {
        todo!()
    }

    /// Which parts `region` holds: every part where it is none, a folder's
    /// own parts, or a node and the nodes under it.
    fn in_region(&self, region: Option<&Region>) -> InRegion<'_> {
        todo!()
    }

    /// The nodes `names` name as `view`'s reader receives them, each view
    /// with what `notes` adds, and why each name that names nothing does.
    fn render(&self, names: &[NodeName], view: &View, notes: &Notes) -> Result<ReadAnswer, Error> {
        todo!()
    }

    /// The interface header of `key`: for a `pub opaque record`, redacts private
    /// fields and `where` clauses; for every other declaration, returns its head line.
    fn interface_head(&self, key: NodeKey) -> String {
        todo!()
    }

    /// The interface view of `folder`: each exported node with its mark
    /// and its prose.
    fn interface_view(&self, folder: &FolderPath) -> Result<String, Error> {
        todo!()
    }

    /// The node `key` as a read heads it.
    #[must_use]
    pub fn node_at(&self, key: NodeKey) -> NodeAt {
        todo!()
    }

    /// The findings of `checked`, this design's own check, on the node
    /// `region` names and what it reads, or on the files of the folder it
    /// names, with the nodes in that region. Each node takes its key from the ids table, so a row
    /// of it that does not read is in every region.
    pub(crate) fn scope(&self, checked: &super::Checked, region: &Region) -> Scoped {
        todo!()
    }

    /// The findings of `checked` on the files of `folder` and of the folders inside it, with the
    /// nodes at its top.
    fn folder_scope(&self, checked: &super::Checked, folder: &FolderPath) -> Scoped {
        todo!()
    }

    /// The findings of `checked` on the node `key` and what it reads, with
    /// those nodes.
    fn node_scope(&self, checked: &super::Checked, key: NodeKey) -> Scoped {
        todo!()
    }

    /// The bytes of each line a finding on `region` is on, as [`Design::scope`]
    /// finds them.
    pub(crate) fn lines_of(&self, region: &Region) -> BTreeSet<Span> {
        todo!()
    }

    /// Each of `findings` on a line of one of the nodes `keys`.
    pub(crate) fn on_nodes(&self, findings: &[Finding], keys: &BTreeSet<NodeKey>) -> Vec<Finding> {
        todo!()
    }

    fn show(&self, key: NodeKey) -> ReadAnswer {
        todo!()
    }

    fn refs(&self, key: NodeKey) -> ReadAnswer {
        todo!()
    }

    /// The top-level nodes of the folder `folder`, in file and line order.
    fn top_parts(&self, folder: &FolderPath) -> Vec<&Part> {
        todo!()
    }

    /// The nodes the folder `folder` exports, in file and line order, or
    /// why it is no folder.
    fn exports(&self, folder: &FolderPath) -> Result<Vec<NodeKey>, Error> {
        todo!()
    }

    fn interface(&self, folder: &FolderPath) -> Result<Exported, Error> {
        todo!()
    }

    fn grants(&self, key: NodeKey) -> Result<ReadAnswer, Error> {
        todo!()
    }

    /// Whether the function or inherent op `key` names gives a type with a refinement.
    fn refines_result(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// The check's ledger rows of the rule `key` under `limits`.
    fn explain(&self, key: NodeKey, limits: ProverLimits) -> Result<Vec<LedgerRow>, Error> {
        todo!()
    }

    fn on_path_keys(&self, uses: &super::uses::Uses) -> BTreeSet<NodeKey> {
        todo!()
    }

    fn shape(&self, in_scope: &dyn Fn(&Part) -> bool, list: Option<Listed>) -> ReadAnswer {
        todo!()
    }

    fn is_prose_only(&self, node: &NodePart, skip_assumptions: bool) -> bool {
        todo!()
    }

    /// Whether `part` is a node owned or covered by `deliverable` (via its folder
    /// scope or an explicit covered section/node in `covers`).
    #[must_use]
    pub fn holds_part(&self, deliverable: &Deliverable, part: &Part) -> bool {
        todo!()
    }

    /// The node `node` and each node that declares it, innermost first.
    fn enclosing(&self, node: NodeKey) -> impl Iterator<Item = &fair_edit::NodePart> {
        todo!()
    }

    /// Whether `node` is `container` or is declared inside it.
    #[must_use]
    pub fn declared_in(&self, node: NodeKey, container: NodeKey) -> bool {
        todo!()
    }

    /// Sorted design node paths for world assumptions (`fn` or `rule` marked
    /// `via observed` or `via observed.fact`).
    #[must_use]
    pub fn observed_nodes(&self) -> Vec<NodePath> {
        todo!()
    }

    /// Whether `key` is an exported public API declaration (`pub record`, `pub enum`,
    /// `pub interface`, `op` of a `pub interface`, `pub fn`, or `pub const`) that a
    /// code deliverable owning it must place rather than tie `none`.
    ///
    /// Returns `false` for `via observed`, `via observed.fact`, `via law`, and
    /// `via world.below` declarations.
    #[must_use]
    pub fn must_be_carried_in_code(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Whether code must carry `decl`, the answer of [`Self::must_be_carried_in_code`] for a
    /// declaration a design without node keys reaches too.
    pub(crate) fn declaration_carried_in_code(&self, decl: Declared<'_, Any>) -> bool {
        todo!()
    }

    /// Whether a verification suite asks the code one thing for the node `key` whole: a rule,
    /// an op or inherent op the code must carry, or a `provides` answer of a type it must carry.
    #[must_use]
    pub(crate) fn asked_of_code(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Normalized `via` attributes on `key` (including folder-, section-, and interface-inherited
    /// attributes other than `deliver.*`, direct attributes on `record` fields, `enum` variants
    /// and their fields, `op` result variants and their fields, and `store.file` storage
    /// declarations), with leading `"std.core."`, `"std.observed."`, or `"std."` stripped, in
    /// deterministic sorted order.
    #[must_use]
    pub fn node_via_attributes(&self, key: NodeKey) -> Vec<NodeVia> {
        todo!()
    }

    /// Whether `key` declares a `where` refinement, record invariant, refined parameter/result/field
    /// type, or declarative `where` postcondition.
    #[must_use]
    pub fn node_has_where(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Whether `key` has a declarative postcondition/body (`∈ T where (...)`, `? where (...)`, or
    /// `min/max ... by ...`) that Rust must implement algorithmically, either directly or by
    /// delegating directly to a private `.fair` helper `fn` or inherent `op` with one.
    #[must_use]
    pub fn node_has_declarative_postcondition(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Keyed `rule` nodes in this design that reference `key` or stand directly under `key`, in
    /// deterministic sorted order.
    #[must_use]
    pub fn rules_citing(&self, key: NodeKey) -> Vec<NodeKey> {
        todo!()
    }

    /// Whether `key` declares a `pub` (exported) symbol in `.fair`.
    #[must_use]
    pub fn node_is_pub(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Whether `key` declares a `pub opaque record` whose internal fields are
    /// hidden across deliverable boundaries.
    #[must_use]
    pub fn node_is_opaque(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// Whether the record `record` is declared `opaque`.
    pub(crate) fn record_is_opaque(&self, record: RecordId) -> bool {
        todo!()
    }

    /// Whether `key` carries a `via cost.table` attribute in `.fair`, signaling that
    /// the carried container must use a keyed indexed lookup structure rather than a flat scan.
    #[must_use]
    pub fn node_has_cost_table(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// The `via cost.budget` attribute clause on `key`, when `key` declares a cost budget
    /// in `.fair`, signaling that the carried operation must stay sub-quadratic in its inputs.
    #[must_use]
    pub fn node_cost_budget(&self, key: NodeKey) -> Option<String> {
        todo!()
    }

    /// For a `.fair` `record` `key`, the names of its fields whose declared type is a `map[...]`
    /// (unwrapping optional/refined wrappers). Used so structural indexing checks distinguish
    /// pre-existing metadata map fields from keyed index maps added for `via cost.table`.
    #[must_use]
    pub fn node_record_map_fields(&self, key: NodeKey) -> BTreeSet<String> {
        todo!()
    }

    /// Public surface of `key` for skeleton views, or [`fair_syntax::DeclSurface::Hidden`] for private helpers.
    #[must_use]
    pub fn surface(&self, key: NodeKey) -> Option<fair_syntax::DeclSurface> {
        todo!()
    }

    /// Keyed type and interface nodes referenced in the public surface of `key`.
    #[must_use]
    pub fn surface_type_uses(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// For a `pub opaque record` `key`, the field names explicitly marked `pub`.
    #[must_use]
    pub fn node_opaque_pub_fields(&self, key: NodeKey) -> BTreeSet<String> {
        todo!()
    }

    /// Whether `key` is a 0-parameter function whose body is a constant boolean literal
    /// (`fn foo → bool = true` / `false`), i.e., a disguised test-anchor stub rather than real logic.
    #[must_use]
    pub fn node_is_trivial_const_fn(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// External keyed design nodes referenced (via `use` or qualified paths) by parts held by
    /// `deliverable`, excluding nodes held by `deliverable` itself.
    #[must_use]
    pub fn external_uses(&self, deliverable: &Deliverable) -> BTreeSet<NodeKey> {
        todo!()
    }

    fn unused_exports_in(
        &self,
        deliverable: &Deliverable,
        uses: &super::uses::Uses,
        read_outside: &BTreeSet<NodeKey>,
    ) -> Vec<NodeAt> {
        todo!()
    }

    fn duplicate_store_files_in(&self, deliverable: &Deliverable) -> Vec<DuplicateStoreFile> {
        todo!()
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
        todo!()
    }

    fn shape_words(&self, in_scope: &dyn Fn(&Part) -> bool) -> (Words, Vec<(DesignPath, Words)>) {
        todo!()
    }

    fn untyped(&self, list: bool) -> ReadAnswer {
        todo!()
    }
}

impl Count {
    fn add(&mut self, counted: bool) {
        todo!()
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for Loose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

fn join_store_steps(
    own: String,
    mut under: Option<fair_syntax::NodeRef>,
    dirs: &BTreeMap<fair_syntax::NodeRef, (String, Option<fair_syntax::NodeRef>)>,
) -> Option<String> {
    todo!()
}

fn read_store_step(
    fields: &fair_sema::model::value::ModelPartial<'_>,
    pf: Declared<'_, kind::Field>,
    uf: Declared<'_, kind::Field>,
) -> Option<(String, Option<fair_syntax::NodeRef>)> {
    todo!()
}

/// The folder `words` name as a path of folders: the design folder itself for a dot, else its names parted by dots; none where they are no path.
fn folder_words(words: &str) -> Option<FolderPath> {
    todo!()
}

/// Whether a part lies in the region a read is asked over.
type InRegion<'d> = Box<dyn Fn(&Part) -> bool + 'd>;

impl fmt::Display for ReadAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }

    #[test]
    fn shape_and_hygiene_treat_pub_fn_as_library_boundary() {
        todo!()
    }

    #[test]
    fn an_export_code_outside_reads_is_used_with_the_exports_its_signature_names() {
        todo!()
    }

    fn load_opaque_pair(lib_src: &str, caller_src: &str) -> Design {
        todo!()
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
        todo!()
    }

    #[test]
    fn opaque_record_rejects_cross_folder_private_access() {
        todo!()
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
        todo!()
    }

    fn load_dossier_fixture() -> Design {
        todo!()
    }

    #[test]
    fn dossier_helpers_report_via_attributes_where_postconditions_and_citing_rules() {
        todo!()
    }

    #[test]
    fn dossier_helpers_cover_variant_fields_interfaces_plain_record_methods_and_private_methods() {
        todo!()
    }
}
