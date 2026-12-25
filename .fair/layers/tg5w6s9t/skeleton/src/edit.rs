//! The design tool's edits, and the lines a tool adds. Each is made as
//! edits of the trees of the files it changes, written, read again and
//! formatted, and an edit is checked: one that adds an error is refused.
//! The ids table follows each, so a renamed or moved node keeps its key.
//! `reach` gives what a change between two designs reaches.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use fair_base::{
    DesignFile, DesignPath, FileWrites, FilesWrite, NodeKey, PartKey, RepoPath, TextFile, Unwritten,
};
use fair_edit::{Described, DesignText, DesignTexts as _, TextOfDesign};
use fair_syntax::PartKind;

use super::ask::NodeAt;
use super::untaken::Untaken;
use super::{Design, DesignFiles, EditRequest, Error, Finding, Formatted, MadeLine};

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
        todo!()
    }

    /// What fmt writes.
    pub(crate) fn formatted(formatted: Formatted) -> DesignChange {
        todo!()
    }

    /// Its write of the ids table alone.
    pub(crate) fn ids(mut self) -> DesignChange {
        todo!()
    }

    /// `files` with it written over them.
    pub(crate) fn onto(&self, files: &DesignFiles) -> DesignFiles {
        todo!()
    }

    /// Each design text file it writes, with its new text, which a store takes as a printed value, or none for a file it removes.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<TextFile, Option<DesignText>> {
        todo!()
    }

    /// Whether it writes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Its writes and removals as [`FileWrites`] on the [`FilesWrite`] pathway.
    ///
    /// # Errors
    /// [`Unwritten`] when a file's text does not print.
    pub fn file_writes(&self) -> Result<FileWrites, Unwritten> {
        todo!()
    }

    /// Writes this change onto `files` through the [`FilesWrite`] pathway,
    /// returning the next revision whose [`fair_base::Files::changes`] holds
    /// what changed.
    ///
    /// # Errors
    /// [`Unwritten`] when a file does not print, write, remove or commit.
    pub fn write_to<W: FilesWrite>(&self, files: &W) -> Result<W::Next, Unwritten> {
        todo!()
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
        todo!()
    }

    /// It with the ids table written as `text`, or removed, over the table
    /// `over`, none where there was none.
    pub fn ids(&mut self, over: Option<DesignText>, text: Option<DesignText>) {
        todo!()
    }

    /// Whether it writes no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        todo!()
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
        todo!()
    }

    /// The edit of `before` that makes `after`.
    fn of(before: &Design, after: DesignFiles) -> Edit {
        todo!()
    }

    /// Whether its check lets it be written.
    #[must_use]
    pub fn checked(&self) -> bool {
        todo!()
    }

    /// What it writes.
    #[must_use]
    pub fn change(&self) -> &DesignChange {
        todo!()
    }

    /// What it writes, the edit dropped.
    #[must_use]
    pub fn into_change(self) -> DesignChange {
        todo!()
    }

    /// The unified diff of the `.fair` files.
    #[must_use]
    pub fn diff(&self) -> &str {
        todo!()
    }

    /// What its check finds against the design it edits. It is refused
    /// when it adds an error.
    #[must_use]
    pub fn compared(&self) -> &Compared {
        todo!()
    }

    /// The design it makes, read when first asked.
    #[must_use]
    pub fn after(&self) -> &Design {
        todo!()
    }

    /// The files of the design it makes, unread.
    #[must_use]
    pub fn files(&self) -> &DesignFiles {
        todo!()
    }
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
    /// [`Error::Edit`] where the request names nothing it can edit, or its
    /// result does not read.
    pub fn edit(&self, request: &EditRequest) -> Result<Edit, Error> {
        todo!()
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
        todo!()
    }

    /// The edit that takes `written`, design text a writer wrote outside
    /// the language, onto this design, as the language reads it: each file
    /// it writes in its one spelling, and the ids table as the rows the
    /// writer added and removed over the table it wrote it over reach this
    /// design's table, followed to the files, a key minted for each node no
    /// row keys. A key the written table gives must be this design's, or be
    /// on a node the text adds. The one way such text reaches a design file.
    ///
    /// Returns [`Taken::Refused`] when a written file does not read or the
    /// table keys a node by another rule, taking none of it.
    ///
    /// # Errors
    /// Where formatting the taken files fails unexpectedly.
    pub fn taken(&self, written: &WrittenText) -> Result<Taken, Error> {
        todo!()
    }

    /// What `after`'s check finds against this design's, each finding by
    /// its key: a finding is added where its key is new, or where it fails
    /// the check and did not, as one an expect no longer covers.
    #[must_use]
    pub fn compared(&self, after: &Design) -> Compared {
        todo!()
    }

    /// Like [`Design::compared`], also reporting which comparison path ran.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn compared_with_path(&self, after: &Design) -> (Compared, crate::ComparePath) {
        todo!()
    }

    /// `changed` and every node that rests on one, through any number of
    /// steps: what reads it, and the node it is part of, as a function is
    /// of its cases. A rule that only reads one leaves the node it is under
    /// as it is, and a changed rule changes what that node promises.
    fn resting_on(&self, changed: &BTreeSet<NodeKey>) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// What the change from `before` to this design reaches: what it
    /// changes and what rests on it, and the rules among them.
    #[must_use]
    pub fn reach(&self, before: &Design) -> EditReach {
        todo!()
    }
}
