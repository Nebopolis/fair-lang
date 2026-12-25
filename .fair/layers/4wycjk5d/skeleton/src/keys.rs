//! The nodes of a design's trees that its ids table keys: the nodes of each
//! file's outline, read through a sheet of the file whose line starts the
//! design reads once.

use std::num::NonZeroU32;

use fair_base::{DesignPath, FolderPath, Located, Name, ShortHash};
use fair_lang_base::{FileId, Span};
use fair_syntax::{Change, File, Node, NodeId, Origin, OwnLine, PartKind, UseDecl, Words, pieces};

pub(crate) use fair_syntax::Spot;

/// A keyed node of a design, by its file and its spot there.
pub(crate) type KeyedRef = NodeId<Spot>;

/// Where each line of a file's text starts, read once by the design.
#[derive(Debug)]
pub(crate) struct Starts(Vec<usize>);

impl Starts {
    pub(crate) fn of(text: &str) -> Starts {
        todo!()
    }
}

/// One design file as the design reads it: its path, its text and its
/// tree.
#[derive(Clone, Copy)]
pub struct Sheet<'d> {
    /// Its path under the design folder.
    pub path: &'d DesignPath,
    id: FileId,
    text: &'d str,
    pub(crate) file: &'d File,
    starts: &'d Starts,
}

impl<'d> Sheet<'d> {
    pub(crate) const fn new(
        path: &'d DesignPath,
        id: FileId,
        text: &'d str,
        file: &'d File,
        starts: &'d Starts,
    ) -> Sheet<'d> {
        todo!()
    }

    /// The id of its file.
    #[must_use]
    pub const fn id(&self) -> FileId {
        todo!()
    }

    /// The words its file holds, in prose and in forms.
    #[must_use]
    pub const fn words(&self) -> Words {
        todo!()
    }

    /// Where byte `at` is written: the file and its line.
    #[must_use]
    pub fn located(&self, at: usize) -> Located {
        todo!()
    }

    /// The line byte `at` is on.
    #[must_use]
    pub fn line(&self, at: usize) -> NonZeroU32 {
        todo!()
    }

    /// Where the line `line` starts.
    fn start(&self, line: NonZeroU32) -> usize {
        todo!()
    }

    /// The characters byte `at` is into its line.
    #[must_use]
    pub fn column(&self, at: usize) -> u32 {
        todo!()
    }

    /// The line `origin` starts on, where it was read.
    pub(crate) fn line_of(&self, origin: Origin) -> Option<NonZeroU32> {
        todo!()
    }

    /// The line byte `at` is on, without its line end, and where it starts.
    #[must_use]
    pub(crate) fn line_around(&self, at: usize) -> (usize, &'d str) {
        todo!()
    }

    /// The text of `origin`, where it was read.
    pub(crate) fn text_of(&self, origin: Origin) -> Option<&'d str> {
        todo!()
    }

    /// The text of `line` without the comment that ends it, where it was
    /// read.
    fn bare(&self, line: OwnLine) -> Option<&'d str> {
        todo!()
    }

    /// The folder it is in.
    pub(crate) fn folder(&self) -> FolderPath {
        todo!()
    }

    /// Its keyed nodes under no other, in order.
    pub(crate) fn tops(&self) -> Vec<OutlinedNode<'d>> {
        todo!()
    }

    /// The text of the lines of its folder's own, the parts under no node.
    #[must_use]
    pub(crate) fn folder_lines(&self) -> Vec<&'d str> {
        todo!()
    }

    /// The text of the bytes `span` covers.
    #[must_use]
    pub fn text_over(&self, span: Span) -> Option<&'d str> {
        todo!()
    }

    /// The line of the file the first byte of `span` is on.
    #[must_use]
    pub fn line_over(&self, span: Span) -> &'d str {
        todo!()
    }

    /// Each small change of the file, as [`File::changes`] lists them.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        todo!()
    }

    /// Each comment of the file, taken out.
    #[must_use]
    pub fn comments(&self) -> Vec<Change> {
        todo!()
    }

    /// Each name the file writes, as [`File::names_spelled`] finds them.
    #[must_use]
    pub fn names_spelled(&self) -> Vec<(Span, Name)> {
        todo!()
    }

    /// The bytes of each run of letters in the file's texts, as
    /// [`File::lettering`] finds them.
    #[must_use]
    pub fn lettering(&self) -> Vec<Span> {
        todo!()
    }

    /// The raw source text of each top-level `use` line in this file, in file order.
    #[must_use]
    pub fn use_texts(&self) -> Vec<&'d str> {
        todo!()
    }
}

/// A node of a file's outline, as the follow and a part read it.
#[derive(Clone, Copy)]
pub(crate) struct OutlinedNode<'s> {
    sheet: Sheet<'s>,
    spot: Spot,
    /// Its own line.
    head: OwnLine,
}

impl<'s> OutlinedNode<'s> {
    /// The node, as the design names it across files.
    pub(crate) fn at(self) -> KeyedRef {
        todo!()
    }

    /// The sheet it is in.
    pub(crate) const fn sheet(self) -> Sheet<'s> {
        todo!()
    }

    /// Its kind, as the ids table spells it.
    pub(crate) const fn kind(self) -> PartKind {
        todo!()
    }

    /// The bytes it is written over, its lines and the nodes under it
    /// included, where it was read.
    pub(crate) fn extent(self) -> Option<Span> {
        todo!()
    }

    /// Contiguous spans covering this node's own lines without spanning across
    /// child outline nodes.
    pub(crate) fn own_spans(self) -> Box<[Span]> {
        todo!()
    }

    /// It holds a hole as a value.
    pub(crate) fn holds_hole(self) -> bool {
        todo!()
    }

    /// It is a rule of the grade `must`.
    pub(crate) fn is_must(self) -> bool {
        todo!()
    }

    /// Its head states it in prose alone.
    pub(crate) fn in_prose(self) -> bool {
        todo!()
    }

    /// Whether its line is marked `pub`.
    pub(crate) const fn exported(self) -> bool {
        todo!()
    }

    /// Its first line as written, without its indent and its comment.
    pub(crate) fn head_text(self) -> &'s str {
        todo!()
    }

    /// Its own lines as written, each without its indent and its comment,
    /// with its name as `_` where `blank`. The lines of a row written on
    /// the line before them are that line's.
    pub(crate) fn written(self, blank: bool) -> String {
        todo!()
    }

    /// Its own name, none for an unnamed node.
    pub(crate) fn name(self) -> Option<&'s Name> {
        todo!()
    }

    /// The path step it takes under its parent: its declared name, a provision's
    /// interface name, or a provided op's name.
    pub(crate) fn path_step(self) -> Option<&'s Name> {
        todo!()
    }

    /// Its own lines with its name as `_`, which the follow compares.
    pub(crate) fn own(self) -> String {
        todo!()
    }

    /// A short hash of its own lines with no blank but those of a quoted text,
    /// so a line a person spaces another way keeps it.
    pub(crate) fn fingerprint(self) -> ShortHash {
        todo!()
    }

    /// The short hash its row of the ids table finds it by: of its own lines
    /// with no blank at all, as each table written holds it.
    pub(crate) fn row_fingerprint(self) -> ShortHash {
        todo!()
    }

    /// The nodes under it, in order.
    pub(crate) fn children(self) -> Vec<OutlinedNode<'s>> {
        todo!()
    }

    /// Its first line, where it was read.
    pub(crate) fn line(self) -> Option<NonZeroU32> {
        todo!()
    }
}

/// Each folder of `sheets` with its nodes under no other, in order, as the
/// ids table follows them.
pub(crate) fn folders<'s>(
    sheets: impl IntoIterator<Item = Sheet<'s>>,
) -> Vec<(FolderPath, Vec<OutlinedNode<'s>>)> {
    todo!()
}
