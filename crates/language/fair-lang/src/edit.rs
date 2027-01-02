//! The design tool's edits, and the lines a tool adds. Each is made as
//! edits of the trees of the files it changes, written, read again and
//! formatted, and an edit is checked: one that adds an error is refused.
//! The ids table follows each, so a renamed or moved node keeps its key.
//! `reach` gives what a change between two designs reaches.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use fair_base::{
    DesignFile, DesignPath, FileWrites, FilesWrite, Name, NodeKey, PartKey, RepoPath, TextFile,
    Unwritten,
};
use fair_edit::{
    Bring, Described, DesignText, DesignTexts as _, Rebound, TextOfDesign, Unbrought, Went,
};
use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_syntax::PartKind;

use super::ask::NodeAt;
use super::untaken::Untaken;
use super::{Design, DesignFiles, EditRequest, Error, Finding, Formatted, MadeLine, NodeName};

/// What one design's check finds against another's, each finding by its
/// key: the errors it adds, the other findings it adds, and the findings it
/// takes away.
#[derive(Clone, PartialEq, Eq, Debug, Default, serde::Serialize)]
pub struct Compared {
    /// The errors it adds.
    pub refused: Vec<Finding>,
    /// The other findings it adds.
    pub notes: Vec<Finding>,
    /// The findings it takes away.
    pub cleared: Vec<Finding>,
}

/// What a change of a design writes: each `.fair` file with its new text,
/// or none for one it removes, and the ids table's new text where it moves.
/// Only the language's edits, fmt, the lines a tool adds and the keys fmt
/// mints make one, so a design file's text changes only through them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DesignChange(BTreeMap<TextFile, Option<DesignText>>);

impl DesignChange {
    /// Each file whose text `after` changes from `before`, the ids table
    /// among them: the one comparison of two designs' files.
    pub(crate) fn between(before: &DesignFiles, after: &DesignFiles) -> DesignChange {
        let (was, now) = (before.texts(), after.texts());
        let files: BTreeSet<&TextFile> = was.keys().chain(now.keys()).collect();
        let out: BTreeMap<TextFile, Option<DesignText>> = (files.into_iter())
            .filter(|file| was.get(*file) != now.get(*file))
            .map(|file| ((*file).clone(), now.get(file).cloned()))
            .collect();
        DesignChange(out)
    }

    /// What fmt writes.
    pub(crate) fn formatted(formatted: Formatted) -> DesignChange {
        let fair =
            (formatted.files.into_iter()).map(|(path, text)| (TextFile::Fair(path), Some(text)));
        let ids = (formatted.ids).map(|ids| (TextFile::Ids, Some(ids)));
        DesignChange(fair.chain(ids).collect())
    }

    /// Its write of the ids table alone.
    pub(crate) fn ids(mut self) -> DesignChange {
        self.0.retain(|file, _| file.is_ids());
        self
    }

    /// `files` with it written over them.
    pub(crate) fn onto(&self, files: &DesignFiles) -> DesignFiles {
        let kept = (files.texts().iter())
            .filter(|(file, _)| !self.0.contains_key(*file))
            .map(|(file, text)| (file.clone(), text.clone()));
        let written =
            (self.0.iter()).filter_map(|(file, text)| Some((file.clone(), text.clone()?)));
        let over: DesignFiles = kept.chain(written).collect();
        over.lying_at(files.home().clone())
    }

    /// Each design text file it writes, with its new text, which a store takes as a printed value, or none for a file it removes.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<TextFile, Option<DesignText>> {
        &self.0
    }

    /// Whether it writes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Its writes and removals as [`FileWrites`] on the [`FilesWrite`] pathway.
    ///
    /// # Errors
    /// [`Unwritten`] when a file's text does not print.
    pub fn file_writes(&self) -> Result<FileWrites, Unwritten> {
        let mut out = FileWrites::new();
        for (file, text) in &self.0 {
            let path = RepoPath::from(file);
            match text {
                Some(text) => text.write_into(path, &mut out)?,
                None => out.remove(path),
            }
        }
        Ok(out)
    }

    /// Writes this change onto `files` through the [`FilesWrite`] pathway,
    /// returning the next revision whose [`fair_base::Files::changes`] holds
    /// what changed.
    ///
    /// # Errors
    /// [`Unwritten`] when a file does not print, write, remove or commit.
    pub fn write_to<W: FilesWrite>(&self, files: &W) -> Result<W::Next, Unwritten> {
        files.write_files(&self.file_writes()?)
    }
}

/// Design text a writer wrote outside the language, which the language
/// takes only through [`Design::taken`]: each `.fair` file's text, or none
/// for one it removes, and the ids table's text where it wrote one, with
/// the table it wrote it over.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WrittenText {
    fair: BTreeMap<DesignPath, Option<DesignText>>,
    ids: Option<WrittenIds>,
}

/// An ids table a writer wrote, or none where it removed it, and the table
/// it wrote it over.
#[derive(Clone, PartialEq, Eq, Debug)]
struct WrittenIds {
    over: Option<DesignText>,
    text: Option<DesignText>,
}

impl WrittenText {
    /// It with the `.fair` file `path` written as `text`, read through the language's form, or removed.
    pub fn fair(&mut self, path: DesignPath, text: Option<DesignText>) {
        self.fair.insert(path, text);
    }

    /// It with the ids table written as `text`, or removed, over the table
    /// `over`, none where there was none.
    pub fn ids(&mut self, over: Option<DesignText>, text: Option<DesignText>) {
        self.ids = Some(WrittenIds { over, text });
    }

    /// Whether it writes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fair.is_empty() && self.ids.is_none()
    }
}

/// An edit made in memory: what it writes, what its check found, and the
/// design it makes, read when first asked. Only the language's edits make
/// one; its check is the check of what it writes, run when first asked.
pub struct Edit {
    change: DesignChange,
    diff: OnceLock<String>,
    before: Design,
    compared: OnceLock<Compared>,
    files: DesignFiles,
    after: OnceLock<Design>,
}

/// What an edit reports when shown or serialized: whether its check lets it be
/// written, its diff, what its check found, and the files it writes and removes.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize)]
pub struct EditSummary {
    /// Whether its check lets it be written.
    pub checked: bool,
    /// The unified diff of the `.fair` files.
    pub diff: String,
    /// What its check found compared with before.
    pub compared: Compared,
    /// The files it writes.
    pub writes: Vec<DesignFile>,
    /// The files it removes.
    pub removes: Vec<DesignFile>,
}

impl Edit {
    /// Summarizes the edit for reporting and serialization.
    #[must_use]
    pub fn summary(&self) -> EditSummary {
        let files = |written: bool| -> Vec<DesignFile> {
            (self.change.files().iter())
                .filter(|(_, text)| text.is_some() == written)
                .map(|(file, _)| DesignFile::from(file.clone()))
                .collect()
        };
        EditSummary {
            checked: self.checked(),
            diff: self.diff().to_owned(),
            compared: self.compared().clone(),
            writes: files(true),
            removes: files(false),
        }
    }

    /// The edit of `before` that makes `after`.
    fn of(before: &Design, after: DesignFiles) -> Edit {
        Edit {
            change: DesignChange::between(before.files(), &after),
            diff: OnceLock::new(),
            before: before.clone(),
            compared: OnceLock::new(),
            files: after,
            after: OnceLock::new(),
        }
    }

    /// Whether its check lets it be written.
    #[must_use]
    pub fn checked(&self) -> bool {
        self.compared().refused.is_empty()
    }

    /// The names of the design it makes that mean something else than `went` says.
    fn rebound(&self, went: &Went) -> Result<Vec<Rebound>, fair_edit::Error> {
        let after = self.after();
        after.keyed().rebound(after.modelled(), went)
    }

    /// What it writes.
    #[must_use]
    pub fn change(&self) -> &DesignChange {
        &self.change
    }

    /// What it writes, the edit dropped.
    #[must_use]
    pub fn into_change(self) -> DesignChange {
        self.change
    }

    /// The unified diff of the `.fair` files.
    #[must_use]
    pub fn diff(&self) -> &str {
        self.diff.get_or_init(|| {
            let was = self.before.files().texts();
            let mut diff = String::new();
            for (file, now) in self.change.files() {
                let Some(path) = file.as_fair() else {
                    continue;
                };
                let was = was.get(file).map_or("", TextOfDesign::text);
                let now = now.as_ref().map_or("", TextOfDesign::text);
                let text = similar::TextDiff::from_lines(was, now);
                let header = (format!("a/{path}"), format!("b/{path}"));
                let _ = write!(diff, "{}", text.unified_diff().header(&header.0, &header.1));
            }
            diff
        })
    }

    /// What its check finds against the design it edits. It is refused
    /// when it adds an error.
    #[must_use]
    pub fn compared(&self) -> &Compared {
        (self.compared).get_or_init(|| self.before.compared(self.after()))
    }

    /// The design it makes, read when first asked.
    #[must_use]
    pub fn after(&self) -> &Design {
        (self.after).get_or_init(|| self.before.load_again(self.files.clone()))
    }

    /// The files of the design it makes, unread.
    #[must_use]
    pub fn files(&self) -> &DesignFiles {
        &self.files
    }
}

/// Nodes of a design to bring into a file of another with [`Design::bring`].
#[derive(Clone, Copy)]
pub struct Bringing<'b> {
    /// The design that holds them, each with a key.
    pub from: &'b Design,
    /// The nodes, each at the top of a file.
    pub nodes: &'b [NodeName],
    /// The name by which that design imports the one that takes them, if it does.
    pub own: Option<&'b Name>,
    /// The file that takes them, made where there is none.
    pub to: &'b DesignPath,
}

/// What [`Design::bring`] makes.
pub struct Brought {
    /// The edit of the design that takes the nodes.
    pub edit: Edit,
    /// Each node that came, with every node under it: its key in the design
    /// that held it, and its key in the one the edit makes.
    pub nodes: Vec<(NodeKey, NodeKey)>,
}

/// The verdict of [`Design::taken`]: either the edit the language takes onto
/// the design, or why it takes none of the design text a writer wrote.
pub enum Taken {
    /// The edit taken onto the design.
    Edit(Edit),
    /// Why none of the design text is taken.
    Refused(Untaken),
}

/// What a change between two designs reaches.
#[derive(Clone, Debug, serde::Serialize)]
pub struct EditReach {
    /// What changed, part by part.
    pub changes: Vec<Described>,
    /// The nodes it reaches: what it changes, and what rests on them.
    pub nodes: Vec<NodeAt>,
    /// The rules among them.
    pub(crate) rules: Vec<NodeAt>,
}

impl Design {
    /// Makes `request` in memory: the files it writes, its check against
    /// this design's, and the design it makes, with a key minted for each
    /// node it adds.
    ///
    /// # Errors
    /// [`Error::Edit`] where the request names nothing it can edit, its
    /// result does not read, or a name means something else after a move.
    pub fn edit(&self, request: &EditRequest) -> Result<Edit, Error> {
        let takes = |files, key| (self.load_again(files)).takes_interim(key);
        let (changed, went) = self
            .keyed()
            .edit(self.modelled(), request, takes)
            .map_err(Error::edit)?;
        let edit = Edit::of(self, changed);
        if let Some(went) = went {
            let rebound = edit.rebound(&went).map_err(Error::edit)?;
            if !rebound.is_empty() {
                return Err(Error::edit(fair_edit::Error::rebound(rebound)));
            }
        }
        Ok(edit)
    }

    /// The edit that brings the nodes `asked` names, of a design that may
    /// import this one, to the end of a file of this design. Each name they
    /// write is spelled for that file, which gets the `use` lines they need,
    /// and every name means after it what it meant before.
    ///
    /// # Errors
    /// The nodes do not go there as they are, or the result does not write.
    pub fn bring(&self, asked: &Bringing<'_>) -> Result<Brought, Unbrought> {
        let from = asked.from;
        let bring = Bring {
            from: (from.keyed(), from.modelled()),
            nodes: asked.nodes,
            own: asked.own,
            to: asked.to,
        };
        let (files, went) = self.keyed().bring(self.modelled(), &bring)?;
        let edit = Edit::of(self, files);
        let rebound = edit.rebound(&went)?;
        if !rebound.is_empty() {
            return Err(Unbrought::Rebound(rebound));
        }
        let nodes = edit.after().keyed().came(&went);
        Ok(Brought { edit, nodes })
    }

    /// Whether no `interim` written on the node `key` is outside what its
    /// hole may take, one that does not compute counted as inside.
    fn takes_interim(&self, key: NodeKey) -> bool {
        let delivered = self.interpreted();
        let model = delivered.model();
        let consts = model.declared_by_design::<kind::Const>();
        let consts = consts.filter_map(|one| Some(one.sound()?.root()));
        let defaults = model.declared_by_design::<kind::Field>();
        let defaults = defaults.filter_map(|one| Some(one.sound()?.root()));
        let bodies = model.declared_by_design::<kind::Fn>();
        let bodies = bodies.filter_map(|one| Some(model.bodies().open(one.id()).ok()??.root()));
        let mut eval = Eval::over(delivered);
        let keyed = self.keyed();
        !(consts.chain(defaults).chain(bodies))
            .flat_map(|root| eval.interims_outside(root))
            .filter_map(|at| keyed.parsed().span(at))
            .any(|at| keyed.keyed_around(at) == Some(key))
    }

    /// The edit that adds each file's lines of `added` after its own, in
    /// order, a file made where it has none, and a provision after the
    /// lines under the node it names: each line's nodes made in the file's
    /// tree and written by the printer, the file's other lines as fmt
    /// writes them, and the ids table keying the new nodes. Its check runs
    /// only when asked.
    ///
    /// # Errors
    /// Where a file with its lines added does not write.
    pub fn add_lines(&self, added: &BTreeMap<DesignPath, Vec<MadeLine>>) -> Result<Edit, Error> {
        let changed = self.keyed().add_lines(added).map_err(Error::edit)?;
        Ok(Edit::of(self, changed))
    }

    /// The edit that takes `written`, design text a writer wrote outside
    /// the language, onto this design, as the language reads it: each file
    /// it writes in its one spelling, and the ids table as the rows the
    /// writer added and removed over the table it wrote it over reach this
    /// design's table, followed to the files, a key minted for each node no
    /// row keys. Where the written table keys a node of this design anew and
    /// leaves its key out, that key goes back on it. The one way such text
    /// reaches a design file.
    ///
    /// Returns [`Taken::Refused`] when a written file does not read, taking
    /// none of it.
    ///
    /// # Errors
    /// Where formatting the taken files fails unexpectedly.
    pub fn taken(&self, written: &WrittenText) -> Result<Taken, Error> {
        let mut files: BTreeMap<TextFile, Option<DesignText>> = (written.fair.iter())
            .map(|(path, text)| (TextFile::Fair(path.clone()), text.clone()))
            .collect();
        if let Some(ids) = &written.ids {
            let (over, text) = (ids.over.as_ref(), ids.text.as_ref());
            let Some(table) = self.files().ids_onto(over, text) else {
                return Ok(Taken::Refused(Untaken::of_unread_ids()));
            };
            files.insert(TextFile::Ids, table);
        }
        let mut read = self.load_again(DesignChange(files).onto(self.files()));
        let unread: Vec<DesignPath> = (read.unread().iter())
            .filter(|path| written.fair.contains_key(*path))
            .cloned()
            .collect();
        if !unread.is_empty() {
            return Ok(Taken::Refused(Untaken::of_unread(unread)));
        }
        if let Some(ids) = read.keyed().put_back(self.keyed()) {
            let table = BTreeMap::from([(TextFile::Ids, Some(ids))]);
            read = self.load_again(DesignChange(table).onto(read.files()));
        }
        let formatted = read
            .keyed()
            .fmt_written(Some(self.keyed()), |path| written.fair.contains_key(path))
            .map_err(Error::edit)?;
        let mut formatted = DesignChange::formatted(formatted);
        // A file the writer did not write stays as this design holds it, as fmt's ids alone leave it.
        (formatted.0).retain(|file, _| {
            file.is_ids()
                || file
                    .as_fair()
                    .is_some_and(|path| written.fair.contains_key(path))
        });
        Ok(Taken::Edit(Edit::of(self, formatted.onto(read.files()))))
    }

    /// What `after`'s check finds against this design's, each finding by
    /// its key: a finding is added where its key is new, or where it fails
    /// the check and did not, as one an expect no longer covers.
    #[must_use]
    pub fn compared(&self, after: &Design) -> Compared {
        super::compare::compare(self, after)
    }

    /// Like [`Design::compared`], also reporting which comparison path ran.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn compared_with_path(&self, after: &Design) -> (Compared, crate::ComparePath) {
        super::compare::compare_with_path(self, after)
    }

    /// `changed` and every node that rests on one, through any number of
    /// steps: what reads it, and the node it is part of, as a function is
    /// of its cases. A rule that only reads one leaves the node it is under
    /// as it is, and a changed rule changes what that node promises.
    fn resting_on(&self, changed: &BTreeSet<NodeKey>) -> BTreeSet<NodeKey> {
        let whole = |key: NodeKey| {
            let parent = self.node(key)?.parent?;
            (self.node(parent)?.kind != PartKind::Section).then_some(parent)
        };
        let is_rule = |key: NodeKey| self.node(key).is_some_and(|node| node.kind.is_rule());
        let mut out = changed.clone();
        let mut todo: Vec<NodeKey> = changed.iter().copied().collect();
        while let Some(key) = todo.pop() {
            let part_of = whole(key).filter(|_| changed.contains(&key) || !is_rule(key));
            for next in self.uses().readers(key).chain(part_of) {
                if out.insert(next) {
                    todo.push(next);
                }
            }
        }
        out
    }

    /// What the change from `before` to this design reaches: what it
    /// changes and what rests on it, and the rules among them.
    #[must_use]
    pub fn reach(&self, before: &Design) -> EditReach {
        let changes = self.changes(before);
        let moved = self.changed_nodes(before);
        let mut reached = self.resting_on(&moved);
        reached.extend(before.resting_on(&moved));
        let shown = |key: NodeKey| {
            if self.part(&PartKey::Section(key)).is_some() {
                self.node_at(key)
            } else {
                before.node_at(key)
            }
        };
        let rule = |key: &NodeKey| {
            let node = self.node(*key).or_else(|| before.node(*key));
            node.is_some_and(|node| node.kind.is_rule())
        };
        let nodes = reached.iter().map(|key| shown(*key)).collect();
        EditReach {
            changes,
            nodes,
            rules: reached
                .iter()
                .filter(|key| rule(key))
                .map(|key| shown(*key))
                .collect(),
        }
    }
}
