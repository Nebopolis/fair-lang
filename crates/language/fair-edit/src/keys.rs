//! The nodes of a design's trees that its ids table keys: the nodes of each
//! file's outline, read through a sheet of the file whose line starts the
//! design reads once.

use std::num::NonZeroU32;

use crate::Part;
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
        let ends = text.match_indices('\n').map(|(at, _)| at.saturating_add(1));
        Starts(std::iter::once(0).chain(ends).collect())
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
        Sheet {
            path,
            id,
            text,
            file,
            starts,
        }
    }

    /// The id of its file.
    #[must_use]
    pub const fn id(&self) -> FileId {
        self.id
    }

    /// The text of its file.
    #[must_use]
    pub const fn text(&self) -> &'d str {
        self.text
    }

    /// The words its file holds, in prose and in forms.
    #[must_use]
    pub const fn words(&self) -> Words {
        self.file.words()
    }

    /// Where byte `at` is written: the file and its line.
    #[must_use]
    pub fn located(&self, at: usize) -> Located {
        Located::at(self.path.clone(), self.line(at))
    }

    /// The line byte `at` is on.
    #[must_use]
    pub fn line(&self, at: usize) -> NonZeroU32 {
        let line = self.starts.0.partition_point(|start| *start <= at);
        u32::try_from(line)
            .ok()
            .and_then(NonZeroU32::new)
            .unwrap_or(NonZeroU32::MAX)
    }

    /// Where the line `line` starts.
    fn start(&self, line: NonZeroU32) -> usize {
        let at = (line.get() as usize).saturating_sub(1);
        self.starts.0.get(at).copied().unwrap_or(0)
    }

    /// The bytes of the file.
    #[must_use]
    pub fn whole(&self) -> Span {
        Span::between(
            self.id,
            0,
            u32::try_from(self.text.len()).unwrap_or(u32::MAX),
        )
    }

    /// The bytes of the lines [`Part::covers_line`] says `part` covers, none
    /// where it covers none of this file.
    #[must_use]
    pub fn lines_of(&self, part: &Part) -> Option<Span> {
        let from = part.is.line().filter(|_| part.file == *self.path)?;
        let nth = (from.get() as usize).checked_sub(1)?;
        let start = *self.starts.0.get(nth)?;
        let after = self.starts.0.get(nth + part.lines.get() as usize);
        let end = after.copied().unwrap_or(self.text.len());
        let byte = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        Some(Span::between(self.id, byte(start), byte(end)))
    }

    /// The characters byte `at` is into its line.
    #[must_use]
    pub fn column(&self, at: usize) -> u32 {
        let start = self.start(self.line(at));
        let before = self.text.get(start..at).unwrap_or_default();
        u32::try_from(before.chars().count()).unwrap_or(u32::MAX)
    }

    /// The line `origin` starts on, where it was read.
    pub(crate) fn line_of(&self, origin: Origin) -> Option<NonZeroU32> {
        Some(self.line(origin.span()?.start() as usize))
    }

    /// The line byte `at` is on, without its line end, and where it starts.
    #[must_use]
    pub(crate) fn line_around(&self, at: usize) -> (usize, &'d str) {
        let start = self.start(self.line(at));
        let rest = self.text.get(start..).unwrap_or_default();
        (start, rest.lines().next().unwrap_or_default())
    }

    /// The text of `origin`, where it was read.
    pub(crate) fn text_of(&self, origin: Origin) -> Option<&'d str> {
        self.text_over(origin.span()?)
    }

    /// The text of `line` without the comment that ends it, where it was
    /// read.
    fn bare(&self, line: OwnLine) -> Option<&'d str> {
        self.text_over(line.bare()?)
    }

    /// The folder it is in.
    pub(crate) fn folder(&self) -> FolderPath {
        self.path.folder().clone()
    }

    /// Its keyed nodes under no other, in order.
    pub(crate) fn tops(&self) -> Vec<OutlinedNode<'d>> {
        (self.file.tops().into_iter())
            .map(|(spot, head)| OutlinedNode {
                sheet: *self,
                spot,
                head,
            })
            .collect()
    }

    /// The text of the lines of its folder's own, the parts under no node.
    #[must_use]
    pub(crate) fn folder_lines(&self) -> Vec<&'d str> {
        (self.file.folder_lines().into_iter())
            .filter_map(|line| self.text_of(line.origin()))
            .collect()
    }

    /// The text of the bytes `span` covers.
    #[must_use]
    pub fn text_over(&self, span: Span) -> Option<&'d str> {
        self.text.get(span.start() as usize..span.end() as usize)
    }

    /// The line of the file the first byte of `span` is on.
    #[must_use]
    pub fn line_over(&self, span: Span) -> &'d str {
        self.line_around(span.start() as usize).1
    }

    /// Each small change of the file, as [`File::changes`] lists them.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        self.file.changes(self.text)
    }

    /// Each comment of the file, taken out.
    #[must_use]
    pub fn comments(&self) -> Vec<Change> {
        let comments = self.file.comments().iter().map(|at| Change {
            at: *at,
            becomes: String::new(),
        });
        comments.collect()
    }

    /// Each name the file writes, as [`File::names_spelled`] finds them.
    #[must_use]
    pub fn names_spelled(&self) -> Vec<(Span, Name)> {
        self.file.names_spelled(self.text)
    }

    /// The bytes of each run of letters in the file's texts, as
    /// [`File::lettering`] finds them.
    #[must_use]
    pub fn lettering(&self) -> Vec<Span> {
        self.file.lettering(self.text)
    }

    /// The raw source text of each top-level `use` line in this file, in file order.
    #[must_use]
    pub fn use_texts(&self) -> Vec<&'d str> {
        self.file
            .each::<UseDecl>()
            .filter_map(|decl| self.text_over(decl.span()?))
            .collect()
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
        NodeId {
            file: self.sheet.id(),
            slot: self.spot,
        }
    }

    /// The sheet it is in.
    pub(crate) const fn sheet(self) -> Sheet<'s> {
        self.sheet
    }

    /// Its kind, as the ids table spells it.
    pub(crate) const fn kind(self) -> PartKind {
        self.spot.kind()
    }

    /// The bytes it is written over, its lines and the nodes under it
    /// included, where it was read.
    pub(crate) fn extent(self) -> Option<Span> {
        self.sheet.file.extent(self.spot, self.head)
    }

    /// Contiguous spans covering this node's own lines without spanning across
    /// child outline nodes.
    pub(crate) fn own_spans(self) -> Box<[Span]> {
        let Some(head) = self.head.origin().span() else {
            return Box::default();
        };
        let outline = self.sheet.file.outline(self.spot);
        let mut own: Vec<Span> = std::iter::once(head)
            .chain(outline.own().iter().filter_map(|line| line.origin().span()))
            .collect();
        own.sort_by_key(|span| (span.start(), span.end()));
        let mut child_starts: Vec<u32> = outline
            .under()
            .iter()
            .filter_map(|&(_, line)| line.origin().span().map(Span::start))
            .collect();
        child_starts.sort_unstable();
        let mut runs: Vec<Span> = Vec::new();
        let mut child_idx = 0;
        for span in own {
            if let Some(last) = runs.last_mut() {
                while child_idx < child_starts.len() && child_starts[child_idx] < last.end() {
                    child_idx += 1;
                }
                let cut = child_idx < child_starts.len() && child_starts[child_idx] <= span.start();
                if !cut {
                    *last = Span::between(last.file(), last.start(), last.end().max(span.end()));
                    continue;
                }
            }
            runs.push(span);
        }
        runs.into_boxed_slice()
    }

    /// It holds a hole as a value.
    pub(crate) fn holds_hole(self) -> bool {
        self.sheet.file.hole(self.spot).is_some()
    }

    /// It is a rule of the grade `must`.
    pub(crate) fn is_must(self) -> bool {
        self.sheet.file.is_must(self.spot)
    }

    /// Its head states it in prose alone.
    pub(crate) fn in_prose(self) -> bool {
        self.sheet.file.in_prose(self.spot)
    }

    /// Whether its line is marked `pub`.
    pub(crate) const fn exported(self) -> bool {
        self.head.exported()
    }

    /// Its first line as written, without its indent and its comment.
    pub(crate) fn head_text(self) -> &'s str {
        self.sheet.bare(self.head).map_or("", str::trim)
    }

    /// Its own lines as written, each without its indent and its comment,
    /// with its name as `_` where `blank`. The lines of a row written on
    /// the line before them are that line's.
    pub(crate) fn written(self, blank: bool) -> String {
        let name = self.sheet.file.declares(self.spot).and_then(Node::span);
        let outline = self.sheet.file.outline(self.spot);
        let lines = std::iter::once(self.head).chain(outline.own().iter().copied());
        let mut spans: Vec<(usize, usize)> = lines
            .filter_map(OwnLine::bare)
            .map(|span| (span.start() as usize, span.end() as usize))
            .collect();
        spans.sort_by_key(|(start, _)| *start);
        let mut out: Vec<String> = Vec::new();
        let mut reached = 0;
        for (start, end) in spans {
            if start < reached {
                continue;
            }
            reached = end;
            let text = |from: usize, to: usize| self.sheet.text.get(from..to).unwrap_or_default();
            let line = match name.filter(|_| blank) {
                Some(name) if (name.start() as usize) >= start && (name.end() as usize) <= end => {
                    let (from, to) = (name.start() as usize, name.end() as usize);
                    format!("{}_{}", text(start, from), text(to, end))
                }
                _ => text(start, end).to_owned(),
            };
            out.push(line.trim().to_owned());
        }
        out.join("\n")
    }

    /// Its own name, none for an unnamed node.
    pub(crate) fn name(self) -> Option<&'s Name> {
        Some(self.sheet.file.declares(self.spot)?.name())
    }

    /// The path step it takes under its parent: its declared name, a provision's
    /// interface name, or a provided op's name.
    pub(crate) fn path_step(self) -> Option<&'s Name> {
        self.sheet.file.path_step(self.spot)
    }

    /// Its own lines with its name as `_`, which the follow compares.
    pub(crate) fn own(self) -> String {
        self.written(true)
    }

    /// A short hash of its own lines with no blank but those of a quoted text,
    /// so a line a person spaces another way keeps it.
    pub(crate) fn fingerprint(self) -> ShortHash {
        ShortHash::of(pieces(&self.own()).collect::<String>())
    }

    /// The short hash its row of the ids table finds it by: of its own lines
    /// with no blank at all, as each table written holds it.
    pub(crate) fn row_fingerprint(self) -> ShortHash {
        ShortHash::of(self.own().split_whitespace().collect::<String>())
    }

    /// The nodes under it, in order.
    pub(crate) fn children(self) -> Vec<OutlinedNode<'s>> {
        let outline = self.sheet.file.outline(self.spot);
        (outline.under().iter())
            .map(|(spot, head)| OutlinedNode {
                sheet: self.sheet,
                spot: *spot,
                head: *head,
            })
            .collect()
    }

    /// Its first line, where it was read.
    pub(crate) fn line(self) -> Option<NonZeroU32> {
        self.sheet.line_of(self.head.origin())
    }
}

/// Each folder of `sheets` with its nodes under no other, in order, as the
/// ids table follows them.
pub(crate) fn folders<'s>(
    sheets: impl IntoIterator<Item = Sheet<'s>>,
) -> Vec<(FolderPath, Vec<OutlinedNode<'s>>)> {
    let mut by_folder: std::collections::BTreeMap<FolderPath, Vec<OutlinedNode<'s>>> =
        std::collections::BTreeMap::new();
    for sheet in sheets {
        by_folder
            .entry(sheet.folder())
            .or_default()
            .extend(sheet.tops());
    }
    by_folder.into_iter().collect()
}
