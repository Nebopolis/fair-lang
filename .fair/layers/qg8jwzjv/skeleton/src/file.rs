//! A whole design file: its first line, which says what the file is, and
//! its lines as a tree. The language is its grammar, made once, and it is
//! the one reader and the one writer of a design file.

use fair_lang_base::{Diagnosed, FileId, Id, Reported, Span, error_code};

use crate::ParseCode;

use crate::draft::Draft;
use crate::forms::{Decl, DeclIs, Marked, SectionDecl, Top, TopLine, TopRule};
use crate::handle::{InStore, Tree};
use crate::lex::{self, Lexed};
use crate::refusal::Error;
use crate::rules::Firsts;
use crate::shape::Entry;
use crate::store::{NodeRef, Slot, Store};
use crate::token::{COMMENT, Tok};
use crate::tree::{FileTree, Line, NodeId, ThatRead as _};

/// What the comment that is a design file's first line starts with.
const PRAGMA: &str = "fair";

/// The version of the `.fair` language and `std` that a design declares on line 1 (`# fair 1.0`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct LanguageVersion {
    major: u32,
    minor: u32,
}

impl LanguageVersion {
    /// The exact language and `std` version this build reads and writes.
    pub const CURRENT: LanguageVersion = LanguageVersion { major: 1, minor: 0 };

    /// The major version number.
    #[must_use]
    pub const fn major(self) -> u32 {
        todo!()
    }

    /// The minor version number.
    #[must_use]
    pub const fn minor(self) -> u32 {
        todo!()
    }
}

impl std::fmt::Display for LanguageVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl std::str::FromStr for LanguageVersion {
    type Err = ();

    fn from_str(text: &str) -> Result<LanguageVersion, ()> {
        todo!()
    }
}

/// The first-line pragma of a design file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Pragma {
    /// `# fair` with no version (child files inside a project).
    Plain,
    /// `# fair <version>` (project root or standalone versioned file).
    Versioned(LanguageVersion),
}

impl Pragma {
    fn heading(self) -> String {
        todo!()
    }
}

/// The language: the grammar of a design file.
pub struct Language(Firsts<TopRule>);

impl std::fmt::Debug for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl Language {
    /// The language, made once for every file read and written.
    #[must_use]
    pub fn new() -> Language {
        todo!()
    }

    /// The grammar of a design file as text, a rule to a line. It is
    /// rendered from the rules that read, so it is the language's
    /// reference.
    #[must_use]
    pub fn reference(&self) -> String {
        todo!()
    }

    /// Reads `text` as the design file `file`. Every line has its place
    /// in the tree, and a line that does not read holds its error.
    #[must_use]
    pub fn read(&self, file: FileId, text: &str) -> File {
        todo!()
    }

    /// Reads `text` as `project.fair`, requiring `# fair <current>` on line 1.
    #[must_use]
    pub fn read_project(&self, file: FileId, text: &str) -> File {
        todo!()
    }

    fn read_file(&self, file: FileId, text: &str, require_version: bool) -> File {
        todo!()
    }

    /// The one text of `file`, which reads back as the same file.
    ///
    /// # Errors
    /// The file has no first line that names it, or a line of it did not
    /// read, with that line's diagnostics, as a draft's
    /// write gives it.
    pub fn write(&self, file: &File) -> Result<String, Error> {
        todo!()
    }

    /// The text of `tree` under the first line `pragma` says it has.
    pub(crate) fn write_whole(
        &self,
        pragma: &Result<Pragma, Reported>,
        tree: &FileTree<Store, Top>,
    ) -> Result<String, Error> {
        todo!()
    }

    /// An edit of `file`, which leaves `file` as it is.
    #[must_use]
    pub fn edit(&self, file: &File) -> Draft<'_> {
        todo!()
    }

    /// An edit of a new file `file`, which has no line yet.
    #[must_use]
    pub fn blank(&self, file: FileId) -> Draft<'_> {
        todo!()
    }

    /// An edit of a new `project.fair` file, starting with `# fair <current>`.
    #[must_use]
    pub fn blank_project(&self, file: FileId) -> Draft<'_> {
        todo!()
    }

    /// The one text of `tree`, after the first line that names a file.
    #[cfg(test)]
    pub(crate) fn write_tree(&self, tree: &FileTree<Store, Top>) -> Result<String, Error> {
        todo!()
    }

    /// Reads `text` as lines of the rule `F` into `store`, the nodes of a
    /// file being edited. A line that does not read holds its error.
    pub(crate) fn fragment<F: Entry<Store = Store>>(
        &self,
        file: FileId,
        text: &str,
        store: &mut Store,
    ) -> Vec<Line<F::Out>> {
        todo!()
    }
}

impl Default for Language {
    fn default() -> Language {
        todo!()
    }
}

/// The tokens of a design file. A comment is not counted.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Diagnosed)]
pub struct Words {
    /// The structured tokens.
    tokens: usize,
}

impl Words {
    fn of(lexed: &Lexed) -> Words {
        todo!()
    }

    /// Whether there are no structured tokens.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        todo!()
    }

    /// These and `other`.
    #[must_use]
    pub const fn add(self, other: Words) -> Words {
        todo!()
    }
}

impl std::fmt::Display for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// Spans of every `#` comment remaining in `lexed` after the line-1 `# fair` pragma has been removed.
fn comment_spans(lexed: &Lexed) -> Vec<Span> {
    todo!()
}

/// One design file as it was read.
#[derive(Clone, Debug, Diagnosed)]
pub struct File {
    pragma: Result<Pragma, Reported>,
    tree: FileTree<Store, Top>,
    words: Words,
    comments: Vec<Span>,
}

/// A section of a file: its own line and the lines it owns.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section<'f> {
    /// The section's line. The lines before a file's first section have none.
    pub(crate) head: Option<Marked<Id<SectionDecl>>>,
    /// The lines from the section's line to the next section.
    pub(crate) members: &'f [Line<Top>],
}

impl File {
    /// The file's lines and the nodes they name.
    #[must_use]
    pub(crate) const fn tree(&self) -> &FileTree<Store, Top> {
        todo!()
    }

    /// The file's lines and the nodes they name, as handles read them.
    pub(crate) const fn handles(&self) -> Tree<'_> {
        todo!()
    }

    /// The lines of the file that stand under no other and read, in order.
    pub fn lines(&self) -> impl Iterator<Item = InStore<'_, Top>> + '_ {
        todo!()
    }

    /// How many lines stand under no other, read or not.
    #[must_use]
    pub fn line_count(&self) -> usize {
        todo!()
    }

    /// The node `slot` of this file, as a design names it across files.
    #[must_use]
    pub fn node(&self, slot: impl Into<Slot>) -> NodeRef {
        todo!()
    }

    /// The outline spot `spot` of this file, as a design names it across files.
    #[must_use]
    pub fn at(&self, spot: crate::Spot) -> NodeId<crate::Spot> {
        todo!()
    }

    /// The node that `spot` stands for in this file, where it has an arena of its own.
    #[must_use]
    pub fn node_of(&self, spot: crate::Spot) -> Option<NodeRef> {
        todo!()
    }

    /// The words of the file as it was read.
    #[must_use]
    pub const fn words(&self) -> Words {
        todo!()
    }

    /// Spans of non-header `#` comments in the file (every comment outside the line-1 `# fair` pragma).
    #[must_use]
    pub fn comments(&self) -> &[Span] {
        todo!()
    }

    /// The language version declared on line 1, if this file declared one.
    #[must_use]
    pub const fn version(&self) -> Option<LanguageVersion> {
        todo!()
    }

    /// The file's lines by section: first the lines before any section,
    /// then each section with the lines after its own up to the next.
    #[cfg(test)]
    pub(crate) fn sections(&self) -> Vec<Section<'_>> {
        todo!()
    }
}

/// `lines` by section: first the lines before any section, then each
/// section with the lines after its own up to the next.
pub(crate) fn sections(lines: &[Line<Top>]) -> Vec<Section<'_>> {
    todo!()
}
