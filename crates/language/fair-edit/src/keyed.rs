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
        Seen {
            own,
            written,
            fingerprint,
            span,
        }
    }

    /// Its own lines with its name as `_`.
    pub(crate) fn own(&self) -> &str {
        &self.own
    }

    /// Its own lines as written.
    pub(crate) fn written(&self) -> &str {
        &self.written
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
        Keyed::reading(language, FileIds::design(), files)
    }

    /// Reads `files` as the design this one has become: a file at a path
    /// this design knows keeps its id.
    #[must_use]
    pub fn again(&self, files: DesignFiles) -> Keyed {
        Keyed::reading(self.parsed.language(), self.ids.clone(), files)
    }

    fn reading(
        language: &Arc<Language>,
        mut ids: FileIds<DesignPath>,
        files: DesignFiles,
    ) -> Keyed {
        let each = (files.fair_files())
            .map(|(path, text)| (path.clone(), path.folder().clone(), path.is_project(), text));
        let parsed = Parsed::read_marked(language, FolderPath::top().name(), &mut ids, each);
        let starts = (files.fair_files())
            .map(|(path, text)| (path.clone(), Starts::of(text)))
            .collect();
        let (rows, unread_rows, ids_version_bad) = files
            .ids()
            .map_or_else(Default::default, |ids| ids::read(&ids.0));
        let mut keyed = Keyed {
            ids,
            files,
            parsed,
            starts,
            unread: Vec::new(),
            ids_version_bad,
            ids_unread: !unread_rows.is_empty(),
            rows,
            keys: BTreeMap::new(),
            nodes: BTreeMap::new(),
            doubted: BTreeMap::new(),
            followed: Vec::new(),
            walked: OnceLock::new(),
            outline: OnceLock::new(),
        };
        let (keys, found, doubted) = if ids_version_bad {
            (BTreeMap::new(), unread_rows, BTreeMap::new())
        } else {
            let followed = ids::follow(&keyed.rows, &keys::folders(keyed.sheets()), None, None);
            let keys: BTreeMap<KeyedRef, NodeKey> = (followed.nodes.iter())
                .map(|(node, key)| (node.at(), *key))
                .collect();
            let mut found: Vec<Followed> = (followed.noted.iter())
                .map(|(node, event)| {
                    Followed::of_node(NodeFollowed {
                        at: node.at(),
                        event: event.clone(),
                    })
                })
                .collect();
            let shared = followed.shared.iter().copied();
            found.extend(shared.map(|key| Followed::shared_id(SharedId(key))));
            let stale = followed.stale.iter().cloned();
            found.extend(stale.map(|row| Followed::stale(StaleRow(row))));
            found.extend(unread_rows);
            let doubted = followed
                .doubted
                .into_iter()
                .map(|node| ((node.file.clone(), node.line), node))
                .collect();
            (keys, found, doubted)
        };
        let unread = (keyed.sheets())
            .filter(|sheet| !Diags::of(sheet.file).clean())
            .map(|sheet| sheet.path.clone())
            .collect();
        keyed.nodes = keys.iter().map(|(at, key)| (*key, *at)).collect();
        keyed.keys = keys;
        keyed.doubted = doubted;
        keyed.followed = found;
        keyed.unread = unread;
        keyed
    }

    /// The files as they were read: the one door to their trees and
    /// positions.
    #[must_use]
    pub const fn parsed(&self) -> &Parsed {
        &self.parsed
    }

    /// The `.fair` files and ids table it was read from.
    #[must_use]
    pub const fn files(&self) -> &DesignFiles {
        &self.files
    }

    /// The files with a line that does not read.
    #[must_use]
    pub fn unread(&self) -> &[DesignPath] {
        &self.unread
    }

    /// The language version declared by `project.fair`, or by the first versioned file if no `project.fair` is present.
    #[must_use]
    pub fn version(&self) -> Option<LanguageVersion> {
        self.sheets()
            .find(|sheet| sheet.path.is_project())
            .and_then(|sheet| sheet.file.version())
            .or_else(|| self.sheets().find_map(|sheet| sheet.file.version()))
    }

    /// Whether `project.fair` failed its exact language version pragma or `meta/ids.tsv` failed its exact version header.
    #[must_use]
    pub fn has_version_mismatch(&self) -> bool {
        let project_bad = self
            .sheets()
            .any(|sheet| sheet.path.is_project() && sheet.file.version().is_none());
        project_bad || self.ids_version_bad
    }

    /// The tree of the file at `path`, where the design holds one.
    pub(crate) fn tree(&self, path: &DesignPath) -> Option<&File> {
        self.parsed.file(self.ids.id(path)?)
    }

    /// The sheet of the file at `path` with its text.
    fn sheet_at<'d>(&'d self, path: &'d DesignPath, text: &'d str) -> Option<Sheet<'d>> {
        let id = self.ids.id(path)?;
        let file = self.parsed.file(id)?;
        Some(Sheet::new(path, id, text, file, self.starts.get(path)?))
    }

    /// The file `file` as its tree was read, with its line starts, which
    /// the design reads once.
    #[must_use]
    pub fn sheet(&self, file: FileId) -> Option<Sheet<'_>> {
        let path = self.ids.key(file)?;
        self.sheet_at(path, self.files.fair_text(path)?)
    }

    /// Each file as its tree was read, in path order.
    pub fn sheets(&self) -> impl Iterator<Item = Sheet<'_>> + Clone {
        (self.files.fair_files()).filter_map(|(path, text)| self.sheet_at(path, text))
    }

    /// Where the first byte of `span` is written, where it is in a file
    /// of the design: the one reading of a place from a span.
    #[must_use]
    pub fn located(&self, span: Span) -> Option<Located> {
        Some(self.sheet(span.file())?.located(span.start() as usize))
    }

    /// The attribute whose record's name ends at the node `record`, as the
    /// language writes it, where a file of the design holds it.
    #[must_use]
    pub fn attribute(&self, record: NodeRef) -> Option<String> {
        self.parsed.file(record.file)?.attribute(record.slot)
    }

    /// The expression at the node `expr` as the language writes it, where
    /// a file of the design holds it.
    #[must_use]
    pub fn expression(&self, expr: NodeRef) -> Option<String> {
        self.parsed.file(expr.file)?.expression(expr)
    }

    /// The pattern at the node `pat` as the language writes it, where a
    /// file of the design holds it.
    #[must_use]
    pub fn pattern(&self, pat: NodeRef) -> Option<String> {
        self.parsed.file(pat.file)?.pattern(pat)
    }

    /// Where what following found is written: its node's first line, or
    /// the ids table, at the line that does not read.
    #[must_use]
    pub fn followed_at(&self, followed: &Followed) -> Located {
        followed.written_in(self)
    }

    /// The outline node what following found is about, none for a finding
    /// about the ids table or a node absent from the outline.
    #[must_use]
    pub fn followed_outline(&self, followed: &Followed) -> Option<OutlineAt<'_>> {
        self.outline().get(followed.node()?.at)
    }

    /// Where the folder's `via` line whose record's name ends at `at` is
    /// written, with the key of its row.
    #[must_use]
    pub fn via_located(&self, at: NodeRef) -> Option<(Located, NodeKey)> {
        let keyed = self.parsed.via_of(at)?;
        let key = self.key_at(keyed)?;
        let located = self.located(self.outline().node(keyed)?.span?)?;
        Some((located, key))
    }

    /// Every node of the outline, keyed or not, with its span: the one
    /// index of where each node is written.
    #[must_use]
    pub fn outline(&self) -> &NodeSpans {
        self.outline.get_or_init(|| NodeSpans::new(self.sheets()))
    }

    /// The path of the file `file`.
    #[must_use]
    pub fn path(&self, file: FileId) -> Option<&DesignPath> {
        self.ids.key(file)
    }

    /// Every node held by the outline in `path`, in file and syntax order.
    pub fn outline_in(&self, path: &DesignPath) -> impl Iterator<Item = OutlineAt<'_>> {
        self.ids
            .id(path)
            .into_iter()
            .flat_map(|file| self.outline().in_file(file))
    }

    /// The sheet of the file at `path`, where the design holds one.
    #[must_use]
    pub fn sheet_of(&self, path: &DesignPath) -> Option<Sheet<'_>> {
        let file = self.ids.id(path)?;
        self.sheet(file)
    }

    /// The outline node for `key`, where the ids table keys one in the design.
    #[must_use]
    pub fn outline_of(&self, key: NodeKey) -> Option<OutlineAt<'_>> {
        self.outline().get(self.node_of(key)?)
    }

    /// The id a new file at `path` gets.
    pub(crate) fn new_id(&self, path: &DesignPath) -> FileId {
        self.ids.id(path).unwrap_or_else(|| self.ids.next())
    }

    /// The key of the node written at `node`, of any spot of the outline:
    /// a declaration, a case, or a folder's `via` line, where the ids table
    /// keys it.
    #[must_use]
    pub fn key_at(&self, node: KeyedRef) -> Option<NodeKey> {
        self.keys.get(&node).copied()
    }

    /// The key of the model's node `node`, where it is a node the outline
    /// holds and the ids table keys.
    #[must_use]
    pub fn key_of(&self, node: NodeRef) -> Option<NodeKey> {
        self.key_at(node.outline()?)
    }

    /// The innermost keyed node written over the first byte of `span`.
    #[must_use]
    pub fn keyed_around(&self, span: Span) -> Option<NodeKey> {
        let outline = self.outline();
        let (innermost, _) = outline.innermost(span)?;
        outline
            .up(innermost.at())
            .find_map(|node| self.key_at(node))
    }

    /// The node the key `key` is written at.
    pub(crate) fn node_of(&self, key: NodeKey) -> Option<KeyedRef> {
        self.nodes.get(&key).copied()
    }

    /// The ids table's rows as read.
    pub(crate) fn rows(&self) -> &[IdsRow] {
        &self.rows
    }

    /// Whether a node's row is in doubt after following, so the node has no key.
    #[must_use]
    pub fn has_doubt(&self) -> bool {
        !self.doubted.is_empty()
    }

    /// Each node whose row is in doubt after following, by its file and line.
    pub(crate) const fn doubted(&self) -> &BTreeMap<(DesignPath, NonZeroU32), Doubted> {
        &self.doubted
    }

    /// Resolves `target` (as `FILE:LINE` under the design folder, or the path or name of
    /// a doubted named node) to the file and line of a doubted node.
    ///
    /// # Errors
    /// Where `FILE:LINE` has no doubted node, or a path or name names no doubted node.
    pub fn doubted_at(&self, target: &DoubtedTarget) -> Result<(DesignPath, NonZeroU32), Error> {
        match &target.0 {
            DoubtedPick::At(file, line) => {
                if self.doubted.contains_key(&(file.clone(), *line)) {
                    Ok((file.clone(), *line))
                } else {
                    Err(Error(Refusal::NotInDoubt {
                        file: file.clone(),
                        line: *line,
                    }))
                }
            }
            DoubtedPick::Named(name) => {
                let candidates: Vec<(NodePath, (DesignPath, NonZeroU32))> = (self.doubted.iter())
                    .filter_map(|((file, line), node)| {
                        let own = node.meta.name.as_ref()?;
                        let mut steps: Vec<Name> = match node.meta.parent {
                            Some(parent) => self.node(parent)?.label.path()?.steps().to_vec(),
                            None => node.meta.folder.names().to_vec(),
                        };
                        steps.push(own.clone());
                        let full = NodePath::of(steps)?;
                        Some((full, (file.clone(), *line)))
                    })
                    .collect();
                let refs = candidates.iter().map(|(path, at)| (path, at.clone()));
                name.pick(|_| None, &refs)
                    .ok_or_else(|| Error(Refusal::NoDoubtedNode(name.clone())))
            }
        }
    }

    /// The node with an arena of its own that the key `key` is written
    /// at, where it is one.
    pub(crate) fn slot_of(&self, key: NodeKey) -> Option<NodeRef> {
        self.node_of(key)?.node()
    }

    /// What following the ids table found: of each node, of each key on
    /// more than one row, of each row that names no node, and of each line
    /// that does not read, in that order, found once.
    #[must_use]
    pub fn followed(&self) -> &[Followed] {
        &self.followed
    }

    /// The one walk of the keyed nodes.
    fn walked(&self) -> &Walked {
        (self.walked).get_or_init(|| Walked::of(self.sheets(), &self.keys))
    }

    /// Its parts: each keyed node and each folder, read once. Every query
    /// of a part goes through them.
    #[must_use]
    pub fn parts(&self) -> &DesignParts {
        &self.walked().parts
    }

    /// The keyed node `key` as a part.
    pub(crate) fn node(&self, key: NodeKey) -> Option<&NodePart> {
        self.parts().get(&PartKey::Section(key))?.as_node()
    }

    /// The key of the node `name` names, or the refusal that says why
    /// none: no node, or more than one.
    ///
    /// # Errors
    /// Where `name` names no node or several.
    pub fn named(&self, name: &NodeName) -> Result<NodeKey, Error> {
        (self.parts().key(name)).ok_or_else(|| Error(Refusal::NoNode(name.clone())))
    }

    /// How a node written with the name `written` is shown: as the design
    /// shows its key `key`, else by that name alone.
    #[must_use]
    pub fn label(&self, key: Option<NodeKey>, written: Name) -> NodeLabel {
        let shown = key
            .and_then(|key| self.node(key))
            .map(|node| node.label.clone());
        shown.unwrap_or_else(|| NodeLabel::of_path(NodePath::under([], written)))
    }

    /// The text of the folder `folder`'s own lines, as its part's digest
    /// reads them.
    #[must_use]
    pub fn folder_text(&self, folder: &FolderPath) -> Option<&str> {
        self.walked().folders.get(folder).map(String::as_str)
    }

    /// Each keyed node as written, by its key, read once.
    #[must_use]
    pub(crate) fn seen(&self) -> &BTreeMap<NodeKey, Seen> {
        &self.walked().seen
    }

    /// Each keyed node's key and fingerprint, in key order.
    pub fn fingerprints(&self) -> impl Iterator<Item = (NodeKey, ShortHash)> + '_ {
        self.seen()
            .iter()
            .map(|(key, seen)| (*key, seen.fingerprint))
    }

    /// Every keyed node that leaves a hole, paired with its part.
    pub fn holes(&self) -> impl Iterator<Item = (&Part, &NodePart)> + '_ {
        self.parts().all().iter().filter_map(|part| {
            let node = part.as_node().filter(|node| node.hole)?;
            Some((part, node))
        })
    }

    /// Whether `key` or its outermost enclosing ancestor is marked `pub`.
    #[must_use]
    pub fn is_top_exported(&self, key: NodeKey) -> bool {
        let Some(mut top) = self.node(key) else {
            return false;
        };
        while let Some(up) = top.parent.and_then(|up| self.node(up)) {
            top = up;
        }
        top.exported == crate::node::ExportMark::Exported
    }

    /// The parent nodes strictly above `key`, innermost first.
    pub fn ancestors(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        std::iter::successors(self.node(key).and_then(|node| node.parent), |&cur| {
            self.node(cur).and_then(|node| node.parent)
        })
    }

    /// The section node key holding `key` (via its top-level ancestor's group), if any.
    #[must_use]
    pub fn section_of(&self, key: NodeKey) -> Option<NodeKey> {
        let top = (self.above(key).into_iter())
            .find(|up| self.node(*up).is_some_and(|node| node.parent.is_none()))?;
        self.node(top)?.group.node()
    }

    /// Every part belonging to the node or section `key` (itself, its descendants,
    /// and nodes grouped into it as a section), in file and line order.
    #[must_use]
    pub fn section_members(&self, key: NodeKey) -> Vec<&Part> {
        let nodes: Vec<(&Part, &NodePart)> = (self.parts().all().iter())
            .filter_map(|part| Some((part, part.as_node()?)))
            .collect();
        let mut out: Vec<(&Part, &NodePart)> = Vec::new();
        let mut open = vec![key];
        while let Some(at) = open.pop() {
            for &(part, own) in &nodes {
                let in_it = own.key == at || own.parent == Some(at) || own.group.in_section(at);
                if in_it && !out.iter().any(|(_, one)| one.key == own.key) {
                    out.push((part, own));
                    if own.key != at {
                        open.push(own.key);
                    }
                }
            }
        }
        out.sort_by_cached_key(|(part, _)| part.at());
        out.into_iter().map(|(part, _)| part).collect()
    }

    /// The node `key`'s own lines as written, the nodes under it left out.
    #[must_use]
    pub fn written(&self, key: NodeKey) -> Option<&str> {
        self.seen().get(&key).map(Seen::written)
    }

    /// The node `key` as written, with the nodes under it.
    #[must_use]
    pub fn whole(&self, key: NodeKey) -> Option<&str> {
        let span = self.whole_span(key)?;
        self.sheet(span.file())?.text_over(span)
    }

    /// The bytes of [`Keyed::whole`] in its file.
    #[must_use]
    pub fn whole_span(&self, key: NodeKey) -> Option<Span> {
        let span = self.seen().get(&key)?.span?;
        let sheet = self.sheet(span.file())?;
        let (line, _) = sheet.line_around(span.start() as usize);
        let start = u32::try_from(line).ok()?;
        let text = sheet.text_over(Span::between(span.file(), start, span.end()))?;
        let len = u32::try_from(text.trim_end().len()).ok()?;
        Some(Span::between(span.file(), start, start + len))
    }

    /// A node of the design as a refusal names it.
    #[must_use]
    pub fn labelled(&self, key: NodeKey) -> Labelled {
        Labelled {
            key,
            label: self.node(key).map(|node| node.label.clone()),
        }
    }

    /// The keyed nodes under `key`, in file and line order.
    #[must_use]
    pub fn children(&self, key: NodeKey) -> Vec<&Part> {
        self.parts().children(key)
    }

    /// `key` and every keyed node it sits under.
    #[must_use]
    pub fn above(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        let mut out = BTreeSet::from([key]);
        let mut at = self.node(key).and_then(|node| node.parent);
        while let Some(up) = at.filter(|up| out.insert(*up)) {
            at = self.node(up).and_then(|node| node.parent);
        }
        out
    }

    /// `key` and every keyed node under it.
    #[must_use]
    pub fn under(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        let mut out = BTreeSet::from([key]);
        let mut todo = vec![key];
        while let Some(at) = todo.pop() {
            for child in self.children(at) {
                if let Some(child) = child.as_node().map(|node| node.key)
                    && out.insert(child)
                {
                    todo.push(child);
                }
            }
        }
        out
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
        let Some(node) = self.slot_of(key) else {
            return Vec::new();
        };
        let Some(file) = self.parsed.file(node.file) else {
            return Vec::new();
        };
        let parsed = file.members(node.slot);
        if parsed.is_empty() {
            return Vec::new();
        }
        let Some(own) = meaning().declared_at(node) else {
            return Vec::new();
        };
        let declared: BTreeSet<fair_syntax::Slot> = (own.members())
            .filter_map(|member| {
                let at = member.declared_name()?;
                (at.file == node.file).then_some(at.slot)
            })
            .collect();
        (parsed.into_iter())
            .filter(|(slot, _, _)| declared.contains(slot))
            .map(|(_, name, text)| ChangedMember::new(name, text))
            .collect()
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
        let (now, was) = (self.parts(), before.parts());
        let describe = |key: &PartKey| {
            let change = now.change(was, key)?;
            let mut hows = Vec::new();
            if let (Some(was_part), Some(now_part)) = (was.get(key), now.get(key)) {
                let last = was_part
                    .as_node()
                    .and_then(|node| before.seen().get(&node.key));
                let seen = now_part
                    .as_node()
                    .and_then(|node| self.seen().get(&node.key));
                hows = walk::hows((was_part, last), (now_part, seen));
            }
            if change.content_changed
                && let Some(node) = change.part.as_node().map(|node| node.key)
            {
                let (was, now) = (
                    before.members(&before_meaning, node),
                    self.members(&meaning, node),
                );
                hows.extend(Changed::members(&was, &now));
            }
            (change.content_changed || !hows.is_empty()).then_some(Described { change, hows })
        };
        now.keys(was).into_iter().filter_map(describe).collect()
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
        self.formatted(since, named)
            .map_err(|why| Error(Refusal::Unformattable(why)))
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
        self.formatted_only(since, None, only)
            .map_err(|why| Error(Refusal::Unformattable(why)))
    }

    /// Its ids table with each key of `base` back on the node that `base`'s
    /// table, followed to these files, gives it, where this table has that key
    /// on no node and keys that node by one `base` lacks. None where no key
    /// goes back. An unnamed node that a writer's table followed in several
    /// passes can have another key than one pass gives it, so a key that is on
    /// another node here stays there.
    #[must_use]
    pub fn put_back(&self, base: &Keyed) -> Option<DesignText> {
        let ids =
            |rows: &[IdsRow]| -> BTreeSet<NodeKey> { rows.iter().map(|row| row.id).collect() };
        let (had, has) = (ids(&base.rows), ids(&self.rows));
        let (now, was) = (keys::folders(self.sheets()), keys::folders(base.sheets()));
        let followed = ids::follow_since(&base.rows, &now, &was, None, None);
        let back: BTreeMap<NodeKey, NodeKey> = (followed.nodes.iter())
            .filter(|(_, was)| !has.contains(was))
            .filter_map(|(node, was)| Some((*self.keys.get(&node.at())?, *was)))
            .filter(|(key, _)| !had.contains(key))
            .collect();
        let own = |key: NodeKey| back.get(&key).copied().unwrap_or(key);
        (!back.is_empty()).then(|| {
            let mut rows = self.rows.clone();
            for row in &mut rows {
                row.id = own(row.id);
                row.meta.parent = row.meta.parent.map(own);
            }
            DesignText::from_written(ids::write(&rows))
        })
    }

    /// Whether its ids table is `base`'s, read over the same files, as fmt
    /// writes it with rows added for nodes alone: each row of `base` kept,
    /// each line a row, and each added row keying a node `base`'s table
    /// keys none of. The rows a formatter mints for nodes the files add.
    #[must_use]
    pub fn adds_rows_of_unkeyed(&self, base: &Keyed) -> bool {
        let Some(text) = self.files.ids() else {
            return false;
        };
        let same_files = self.files.fair_files().eq(base.files.fair_files());
        let read = !self.ids_version_bad && ids::write(&self.rows) == text.0;
        let kept = (base.rows.iter()).all(|row| self.rows.contains(row))
            && (base.nodes.iter()).all(|(key, at)| self.nodes.get(key) == Some(at));
        let added: Vec<&IdsRow> = (self.rows.iter())
            .filter(|row| !base.rows.contains(row))
            .collect();
        // Each added row keys its own node, which `base`'s table leaves unkeyed.
        let unkeyed: BTreeSet<&KeyedRef> = (added.iter())
            .filter_map(|row| self.nodes.get(&row.id))
            .filter(|at| !base.keys.contains_key(*at))
            .collect();
        same_files && read && kept && !added.is_empty() && unkeyed.len() == added.len()
    }

    /// What [`Keyed::fmt`] writes, or the files that do not read.
    pub(crate) fn formatted(
        &self,
        since: Option<&Keyed>,
        named: Option<&BTreeSet<NodeKey>>,
    ) -> Result<Formatted, Unformattable> {
        self.formatted_only(since, named, |_| true)
    }

    /// What [`Keyed::fmt`] writes for the files `only` selects, keeping every
    /// other file verbatim.
    fn formatted_only(
        &self,
        since: Option<&Keyed>,
        named: Option<&BTreeSet<NodeKey>>,
        only: impl Fn(&DesignPath) -> bool,
    ) -> Result<Formatted, Unformattable> {
        let seed = Seed::of(&self.files);
        let mut fair = BTreeMap::new();
        let mut unread = BTreeSet::new();
        for (id, source) in self.parsed.sources() {
            let Some(path) = self.ids.key(id) else {
                continue;
            };
            if !only(path) {
                if let Some(held) = self.files.fair_text(path) {
                    fair.insert(path.clone(), held.to_owned());
                }
                continue;
            }
            match self.parsed.language().write(source.file()) {
                Ok(text) => {
                    fair.insert(path.clone(), text);
                }
                Err(_) => {
                    unread.insert(DesignFile::fair(path.clone()));
                }
            }
        }
        if self.ids_unread {
            unread.insert(DesignFile::IDS);
        }
        if !unread.is_empty() {
            return Err(Unformattable { files: unread });
        }
        let files = (fair.iter())
            .filter(|(path, text)| self.files.fair_text(path) != Some(text.as_str()))
            .map(|(path, text)| (path.clone(), DesignText::from_written(text.clone())))
            .collect();
        let fair_texts = (fair.into_iter())
            .map(|(path, text)| (path, DesignText::from_written(text)))
            .collect();
        let written = self.again(DesignFiles::new(
            self.files.home().clone(),
            fair_texts,
            self.files.ids().cloned(),
        ));
        let folders = keys::folders(written.sheets());
        let followed = match since {
            Some(last) => {
                let last = keys::folders(last.sheets());
                ids::follow_since(&self.rows, &folders, &last, Some(seed), named)
            }
            None => ids::follow(&self.rows, &folders, Some(seed), named),
        };
        let table = ids::write(&followed.rows);
        let stored = self.files.ids().map(|ids| ids.0.as_str());
        let ids = (stored != Some(table.as_str()) && !(stored.is_none() && table.is_empty()))
            .then(|| DesignText::from_written(table));
        Ok(Formatted { files, ids })
    }
}
