//! A design's files read and keyed by its ids table, with what is read of
//! them once, when first asked: the parts, the outline and each keyed node
//! as written. It reads no meaning.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};

use fair_base::{
    DesignFile, DesignPath, FolderPath, Located, Name, NodeKey, NodePath, PartKey, ShortHash,
};
use fair_lang_base::{Diags, FileId, Span};
use fair_sema::model::Modelled;
use fair_syntax::{File, FileIds, Language, LanguageVersion, NodeRef, Parsed};

use crate::changes::{Changed, ChangedMember, Described};
use crate::files::{DesignFiles, DesignText, DesignTexts as _, Formatted, Seed, Unformattable};
use crate::follow::Followed;
use crate::ids::{self, Doubted, IdsRow, NodeFollowed, SharedId, StaleRow};
use crate::keys::{self, KeyedRef, Sheet, Starts};
use crate::label::NodeLabel;
use crate::name::{DoubtedPick, DoubtedTarget, NodeName};
use crate::node::{NodePart, Part};
use crate::outline::{NodeSpans, OutlineAt};
use crate::parts::DesignParts;
use crate::refused::{Error, Labelled, Refusal};
use crate::walk::{self, Walked};

/// A design's files read into trees, with the ids table followed to the
/// key of each node, and its parts and outline, each read once when first
/// asked. Everything it gives is of this one design.
pub struct Keyed {
    ids: FileIds<DesignPath>,
    files: DesignFiles,
    parsed: Parsed,
    /// Each `.fair` file's line starts, read once.
    starts: BTreeMap<DesignPath, Starts>,
    /// The files with a line that does not read.
    unread: Vec<DesignPath>,
    /// Whether `meta/ids.tsv` failed its exact-match version header check.
    ids_version_bad: bool,
    /// Whether a line of `meta/ids.tsv` does not read.
    ids_unread: bool,
    /// The ids table's rows as read.
    rows: Vec<IdsRow>,
    /// The key of each node the ids table has a row for, and the node of
    /// each key.
    keys: BTreeMap<KeyedRef, NodeKey>,
    nodes: BTreeMap<NodeKey, KeyedRef>,
    /// Each node whose row is in doubt after following, by its file and line.
    doubted: BTreeMap<(DesignPath, NonZeroU32), Doubted>,
    /// What following the table found, once.
    followed: Vec<Followed>,
    walked: OnceLock<Walked>,
    outline: OnceLock<NodeSpans>,
}

/// A keyed node as written, read once by the one walk of the keyed nodes.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    /// Its own lines as written, its name and the nodes under it left out.
    own: String,
    /// Its own lines as written.
    written: String,
    /// The short hash the ids table and the ties table hold for it.
    pub(crate) fingerprint: ShortHash,
    /// The bytes it is written over.
    span: Option<Span>,
}

impl Seen {
    pub(crate) const fn new(
        own: String,
        written: String,
        fingerprint: ShortHash,
        span: Option<Span>,
    ) -> Seen {
        todo!()
    }

    /// Its own lines with its name as `_`.
    pub(crate) fn own(&self) -> &str {
        todo!()
    }

    /// Its own lines as written.
    pub(crate) fn written(&self) -> &str {
        todo!()
    }
}

impl Keyed {
    /// Reads `files` by `language`, each the text of the file at its path,
    /// and follows the ids table to each node's key. A line that does not
    /// read keeps its place in its file's tree and holds its error. Every
    /// top-level `via` line of a folder is keyed, so a deliverable the
    /// model reads there has its key.
    #[must_use]
    pub fn read(language: &Arc<Language>, files: DesignFiles) -> Keyed {
        todo!()
    }

    /// Reads `files` as the design this one has become: a file at a path
    /// this design knows keeps its id.
    #[must_use]
    pub fn again(&self, files: DesignFiles) -> Keyed {
        todo!()
    }

    fn reading(
        language: &Arc<Language>,
        mut ids: FileIds<DesignPath>,
        files: DesignFiles,
    ) -> Keyed {
        todo!()
    }

    /// The files as they were read: the one door to their trees and
    /// positions.
    #[must_use]
    pub const fn parsed(&self) -> &Parsed {
        todo!()
    }

    /// The `.fair` files and ids table it was read from.
    #[must_use]
    pub const fn files(&self) -> &DesignFiles {
        todo!()
    }

    /// The files with a line that does not read.
    #[must_use]
    pub fn unread(&self) -> &[DesignPath] {
        todo!()
    }

    /// The language version declared by `project.fair`, or by the first versioned file if no `project.fair` is present.
    #[must_use]
    pub fn version(&self) -> Option<LanguageVersion> {
        todo!()
    }

    /// Whether `project.fair` failed its exact language version pragma or `meta/ids.tsv` failed its exact version header.
    #[must_use]
    pub fn has_version_mismatch(&self) -> bool {
        todo!()
    }

    /// The tree of the file at `path`, where the design holds one.
    pub(crate) fn tree(&self, path: &DesignPath) -> Option<&File> {
        todo!()
    }

    /// The sheet of the file at `path` with its text.
    fn sheet_at<'d>(&'d self, path: &'d DesignPath, text: &'d str) -> Option<Sheet<'d>> {
        todo!()
    }

    /// The file `file` as its tree was read, with its line starts, which
    /// the design reads once.
    #[must_use]
    pub fn sheet(&self, file: FileId) -> Option<Sheet<'_>> {
        todo!()
    }

    /// Each file as its tree was read, in path order.
    pub fn sheets(&self) -> impl Iterator<Item = Sheet<'_>> + Clone {
        todo!()
    }

    /// Where the first byte of `span` is written, where it is in a file
    /// of the design: the one reading of a place from a span.
    #[must_use]
    pub fn located(&self, span: Span) -> Option<Located> {
        todo!()
    }

    /// The attribute whose record's name ends at the node `record`, as the
    /// language writes it, where a file of the design holds it.
    #[must_use]
    pub fn attribute(&self, record: NodeRef) -> Option<String> {
        todo!()
    }

    /// The expression at the node `expr` as the language writes it, where
    /// a file of the design holds it.
    #[must_use]
    pub fn expression(&self, expr: NodeRef) -> Option<String> {
        todo!()
    }

    /// The pattern at the node `pat` as the language writes it, where a
    /// file of the design holds it.
    #[must_use]
    pub fn pattern(&self, pat: NodeRef) -> Option<String> {
        todo!()
    }

    /// Where what following found is written: its node's first line, or
    /// the ids table, at the line that does not read.
    #[must_use]
    pub fn followed_at(&self, followed: &Followed) -> Located {
        todo!()
    }

    /// The outline node what following found is about, none for a finding
    /// about the ids table or a node absent from the outline.
    #[must_use]
    pub fn followed_outline(&self, followed: &Followed) -> Option<OutlineAt<'_>> {
        todo!()
    }

    /// Where the folder's `via` line whose record's name ends at `at` is
    /// written, with the key of its row.
    #[must_use]
    pub fn via_located(&self, at: NodeRef) -> Option<(Located, NodeKey)> {
        todo!()
    }

    /// Every node of the outline, keyed or not, with its span: the one
    /// index of where each node is written.
    #[must_use]
    pub fn outline(&self) -> &NodeSpans {
        todo!()
    }

    /// The path of the file `file`.
    #[must_use]
    pub fn path(&self, file: FileId) -> Option<&DesignPath> {
        todo!()
    }

    /// Every node held by the outline in `path`, in file and syntax order.
    pub fn outline_in(&self, path: &DesignPath) -> impl Iterator<Item = OutlineAt<'_>> {
        todo!()
    }

    /// The sheet of the file at `path`, where the design holds one.
    #[must_use]
    pub fn sheet_of(&self, path: &DesignPath) -> Option<Sheet<'_>> {
        todo!()
    }

    /// The outline node for `key`, where the ids table keys one in the design.
    #[must_use]
    pub fn outline_of(&self, key: NodeKey) -> Option<OutlineAt<'_>> {
        todo!()
    }

    /// The id a new file at `path` gets.
    pub(crate) fn new_id(&self, path: &DesignPath) -> FileId {
        todo!()
    }

    /// The key of the node written at `node`, of any spot of the outline:
    /// a declaration, a case, or a folder's `via` line, where the ids table
    /// keys it.
    #[must_use]
    pub fn key_at(&self, node: KeyedRef) -> Option<NodeKey> {
        todo!()
    }

    /// The key of the model's node `node`, where it is a node the outline
    /// holds and the ids table keys.
    #[must_use]
    pub fn key_of(&self, node: NodeRef) -> Option<NodeKey> {
        todo!()
    }

    /// The innermost keyed node written over the first byte of `span`.
    #[must_use]
    pub fn keyed_around(&self, span: Span) -> Option<NodeKey> {
        todo!()
    }

    /// The node the key `key` is written at.
    pub(crate) fn node_of(&self, key: NodeKey) -> Option<KeyedRef> {
        todo!()
    }

    /// The ids table's rows as read.
    pub(crate) fn rows(&self) -> &[IdsRow] {
        todo!()
    }

    /// Whether a node's row is in doubt after following, so the node has no key.
    #[must_use]
    pub fn has_doubt(&self) -> bool {
        todo!()
    }

    /// Each node whose row is in doubt after following, by its file and line.
    pub(crate) const fn doubted(&self) -> &BTreeMap<(DesignPath, NonZeroU32), Doubted> {
        todo!()
    }

    /// Resolves `target` (as `FILE:LINE` under the design folder, or the path or name of
    /// a doubted named node) to the file and line of a doubted node.
    ///
    /// # Errors
    /// Where `FILE:LINE` has no doubted node, or a path or name names no doubted node.
    pub fn doubted_at(&self, target: &DoubtedTarget) -> Result<(DesignPath, NonZeroU32), Error> {
        todo!()
    }

    /// The node with an arena of its own that the key `key` is written
    /// at, where it is one.
    pub(crate) fn slot_of(&self, key: NodeKey) -> Option<NodeRef> {
        todo!()
    }

    /// What following the ids table found: of each node, of each key on
    /// more than one row, of each row that names no node, and of each line
    /// that does not read, in that order, found once.
    #[must_use]
    pub fn followed(&self) -> &[Followed] {
        todo!()
    }

    /// The one walk of the keyed nodes.
    fn walked(&self) -> &Walked {
        todo!()
    }

    /// Its parts: each keyed node and each folder, read once. Every query
    /// of a part goes through them.
    #[must_use]
    pub fn parts(&self) -> &DesignParts {
        todo!()
    }

    /// The keyed node `key` as a part.
    pub(crate) fn node(&self, key: NodeKey) -> Option<&NodePart> {
        todo!()
    }

    /// The key of the node `name` names, or the refusal that says why
    /// none: no node, or more than one.
    ///
    /// # Errors
    /// Where `name` names no node or several.
    pub fn named(&self, name: &NodeName) -> Result<NodeKey, Error> {
        todo!()
    }

    /// How a node written with the name `written` is shown: as the design
    /// shows its key `key`, else by that name alone.
    #[must_use]
    pub fn label(&self, key: Option<NodeKey>, written: Name) -> NodeLabel {
        todo!()
    }

    /// The text of the folder `folder`'s own lines, as its part's digest
    /// reads them.
    #[must_use]
    pub fn folder_text(&self, folder: &FolderPath) -> Option<&str> {
        todo!()
    }

    /// Each keyed node as written, by its key, read once.
    #[must_use]
    pub(crate) fn seen(&self) -> &BTreeMap<NodeKey, Seen> {
        todo!()
    }

    /// Each keyed node's key and fingerprint, in key order.
    pub fn fingerprints(&self) -> impl Iterator<Item = (NodeKey, ShortHash)> + '_ {
        todo!()
    }

    /// Every keyed node that leaves a hole, paired with its part.
    pub fn holes(&self) -> impl Iterator<Item = (&Part, &NodePart)> + '_ {
        todo!()
    }

    /// Whether `key` or its outermost enclosing ancestor is marked `pub`.
    #[must_use]
    pub fn is_top_exported(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// The parent nodes strictly above `key`, innermost first.
    pub fn ancestors(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        todo!()
    }

    /// The section node key holding `key` (via its top-level ancestor's group), if any.
    #[must_use]
    pub fn section_of(&self, key: NodeKey) -> Option<NodeKey> {
        todo!()
    }

    /// Every part belonging to the node or section `key` (itself, its descendants,
    /// and nodes grouped into it as a section), in file and line order.
    #[must_use]
    pub fn section_members(&self, key: NodeKey) -> Vec<&Part> {
        todo!()
    }

    /// The node `key`'s own lines as written, the nodes under it left out.
    #[must_use]
    pub fn written(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    /// The node `key` as written, with the nodes under it.
    #[must_use]
    pub fn whole(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    /// A node of the design as a refusal names it.
    #[must_use]
    pub fn labelled(&self, key: NodeKey) -> Labelled {
        todo!()
    }

    /// The keyed nodes under `key`, in file and line order.
    #[must_use]
    pub fn children(&self, key: NodeKey) -> Vec<&Part> {
        todo!()
    }

    /// `key` and every keyed node it sits under.
    #[must_use]
    pub fn above(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// `key` and every keyed node under it.
    #[must_use]
    pub fn under(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// The fields of the record or the variants of the enum `key`, in the
    /// order written, each as the syntax printer writes it. The fields of an
    /// enum's variants are the variants', not the enum's. The members are the
    /// ones `meaning` declares: a node that declares nothing has none, and a
    /// name it does not declare is left out. `meaning` is called only when
    /// the node syntactically has members.
    fn members<'a>(
        &self,
        meaning: impl FnOnce() -> &'a Modelled,
        key: NodeKey,
    ) -> Vec<ChangedMember> {
        todo!()
    }

    /// Every part whose content or meaning changed from `before` to this
    /// design, each with how, in key order. `meaning` and `before_meaning`
    /// supply the modelled meaning of this design and of `before`, and are
    /// called only when a changed keyed node syntactically has members.
    #[must_use]
    pub fn changes<'a>(
        &self,
        meaning: impl Fn() -> &'a Modelled,
        before: &Keyed,
        before_meaning: impl Fn() -> &'a Modelled,
    ) -> Vec<Described> {
        todo!()
    }

    /// Each file whose stored spelling differs from its one text, and the
    /// ids table with a key minted for every node that has none, from the
    /// seed of its files. The table follows the nodes as fmt writes them.
    /// Edited unnamed nodes keep their keys by their places in `since`, the
    /// design as it last stood. Where `named` gives the keys that something
    /// outside the design names, rows in doubt that it names none of go, and
    /// their nodes get keys of their own.
    ///
    /// # Errors
    /// Where a file does not read, so fmt writes nothing.
    pub fn fmt(
        &self,
        since: Option<&Keyed>,
        named: Option<&BTreeSet<NodeKey>>,
    ) -> Result<Formatted, Error> {
        todo!()
    }

    /// Formats only the `.fair` files `only` selects, keeping untouched files
    /// verbatim (including any unreadable base file), and follows the ids table.
    ///
    /// # Errors
    /// Where a selected file does not read.
    pub fn fmt_written(
        &self,
        since: Option<&Keyed>,
        only: impl Fn(&DesignPath) -> bool,
    ) -> Result<Formatted, Error> {
        todo!()
    }

    /// The keys its ids table gives that `base`'s lacks, each on a node
    /// that `base`'s table, followed to these files, already keys: a key
    /// that was not minted for a node the files add, written by hand.
    #[must_use]
    pub fn unminted(&self, base: &Keyed) -> Vec<NodeKey> {
        todo!()
    }

    /// Whether its ids table is `base`'s, read over the same files, as fmt
    /// writes it with rows added for nodes alone: each row of `base` kept,
    /// each line a row, and each added row keying a node `base`'s table
    /// keys none of. The rows a formatter mints for nodes the files add.
    #[must_use]
    pub fn adds_rows_of_unkeyed(&self, base: &Keyed) -> bool {
        todo!()
    }

    /// What [`Keyed::fmt`] writes, or the files that do not read.
    pub(crate) fn formatted(
        &self,
        since: Option<&Keyed>,
        named: Option<&BTreeSet<NodeKey>>,
    ) -> Result<Formatted, Unformattable> {
        todo!()
    }

    /// What [`Keyed::fmt`] writes for the files `only` selects, keeping every
    /// other file verbatim.
    fn formatted_only(
        &self,
        since: Option<&Keyed>,
        named: Option<&BTreeSet<NodeKey>>,
        only: impl Fn(&DesignPath) -> bool,
    ) -> Result<Formatted, Unformattable> {
        todo!()
    }
}
