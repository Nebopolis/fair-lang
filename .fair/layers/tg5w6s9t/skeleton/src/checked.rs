//! What a design's check finds and leaves open. Each finding is keyed
//! apart from every other by what it is about, never by its text, and an
//! accept or an expect names the findings it covers by that key.

use std::fmt::{self, Write as _};
use std::num::NonZeroU32;

use fair_base::{
    Cited, CitedText, Codes, DeclaredCode, DesignFile, DesignHome, FolderPath, Located, NodeKey,
    NodePath, RepoDir, RepoPath, RowKey, SavedText, Severity, StatedAt, StatedFinding, Word,
};
use fair_check::{Became, RowOutcome, ShownFinding, Subject};
use fair_edit::NodePart;

use crate::region::Region;
use crate::wherein::Where;

use super::{Design, Error, FindingCites, NodeName, OpenKind, Part, PartKind, Scoped, Whereabouts};

/// What a design's check found: every finding of the language and the
/// findings a host states of the design, with each accept and expect the
/// design declares applied once over them all, and what the design leaves
/// open.
/// It holds the design it checked, so it is read against that design alone.
#[derive(Clone, Debug)]
pub struct Checked {
    design: Design,
    findings: Vec<Finding>,
    open: Vec<OpenItem>,
}

impl Checked {
    /// Every finding, each with a key no other finding has.
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        todo!()
    }

    /// How many `.fair` files the design it checked was read from.
    #[must_use]
    pub fn files_read(&self) -> usize {
        todo!()
    }

    /// What the design does not know, the most reached first.
    #[must_use]
    pub fn open(&self) -> &[OpenItem] {
        todo!()
    }

    /// Its findings on the folder `path` names, or else on the node it
    /// names and what that node reads, with the nodes in that region,
    /// resolved against the design it checked by the one resolver
    /// [`Design::region`] reads through.
    ///
    /// # Errors
    /// [`Error::NoRegion`] where `path` names no folder or node of the design.
    pub fn scope(&self, path: &NodePath) -> Result<Scoped, Error> {
        todo!()
    }

    /// It with only its findings on `region`, and those that keep a file from
    /// being read, which may hold what bears on any region.
    pub(crate) fn on(self, region: &Region) -> Checked {
        todo!()
    }
}

/// What the language's own checks find in a design, with the accepts it
/// declares not yet applied. Only the crate reads it, for views that ask
/// about the language's findings alone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unjoined {
    findings: LanguageFindings,
    open: Vec<OpenItem>,
}

/// Findings of the language's own that the design they were found in
/// shows: a file that does not read shows its parse errors alone, not what
/// its unread lines set off. Only [`LanguageFindings::of`] makes one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct LanguageFindings(Vec<Finding>);

impl LanguageFindings {
    /// Each of `found` that `design`, the design they were found in, shows.
    pub(crate) fn of(design: &Design, found: impl IntoIterator<Item = Finding>) -> Self {
        todo!()
    }

    /// Every shown finding of the language.
    pub(crate) fn as_slice(&self) -> &[Finding] {
        todo!()
    }

    /// Every shown finding of the language, taken.
    pub(crate) fn into_vec(self) -> Vec<Finding> {
        todo!()
    }
}

impl Unjoined {
    /// The language's `findings` and `open` items.
    pub(crate) const fn new(findings: LanguageFindings, open: Vec<OpenItem>) -> Unjoined {
        todo!()
    }

    /// Takes `findings` of the language's in beside its own, such as what
    /// a comparison with another design finds.
    pub(crate) fn add(&mut self, findings: LanguageFindings) {
        todo!()
    }

    /// Every finding of the language its design shows, each with a key no
    /// other has.
    pub(crate) fn findings(&self) -> impl Iterator<Item = &Finding> {
        todo!()
    }

    /// Every finding of the language its design shows, as a slice.
    pub(crate) fn findings_slice(&self) -> &[Finding] {
        todo!()
    }

    /// What the design does not know, the most reached first.
    pub(crate) fn open(&self) -> &[OpenItem] {
        todo!()
    }

    /// The design's check, with the findings `stated` joined in.
    pub(crate) fn joined(
        self,
        design: &Design,
        stated: impl IntoIterator<Item = Finding>,
    ) -> Checked {
        todo!()
    }
}

/// The codes of the `std` kind, which a fault of std itself or a stated finding
/// under an undeclared code states.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "std")]
pub(crate) enum StdCode {
    /// Std lacks a declaration the checks or the readers of deliverables read.
    #[codes(code = "fault", severity = Error)]
    Fault,
    /// A finding a crate stated under a code none of the declarations std was loaded over holds.
    #[codes(code = "undeclared", severity = Error)]
    Undeclared,
    /// A deliverable declaration whose kind is not registered in this tool.
    #[codes(code = "unregistered_deliverable", severity = Note)]
    UnregisteredDeliverable,
}

/// One finding, which shows itself as a report line, and is written as it.
#[derive(Clone, PartialEq, Eq, Debug, fair_base::SaidPhrase)]
pub struct Finding {
    key: FindingKey,
    severity: Severity,
    at: Whereabouts,
    /// The name of the node it is in, when that node has one.
    name: Option<NodePath>,
    /// What is wrong, for people, with the worlds it holds in, by its author.
    text: crate::FindingWords,
}

impl Finding {
    /// The finding a crate above the language stated, checked against `design`'s
    /// loaded declarations, placed in `design`, keyed, and weighed. A code no
    /// declaration holds becomes a `std.undeclared` finding at the same place.
    pub(crate) fn stated(design: &Design, stated: StatedFinding<FindingCites>) -> Finding {
        todo!()
    }
    /// The finding that std lacks what the checks or the readers of
    /// deliverables read, which the load of std rules out, placed on the
    /// ids table as a whole.
    pub(crate) fn std_fault(why: &fair_names::standard::StdError, home: &DesignHome) -> Finding {
        todo!()
    }

    /// An informational note that a deliverable declaration uses a kind not registered
    /// in this tool, so only standard `deliver` framework fields were checked.
    pub(crate) fn unregistered_deliverable(
        at: (&Located, &DesignHome),
        place: FindingPlace,
        kind: &fair_base::Name,
    ) -> Finding {
        todo!()
    }

    /// A finding of the language's own of `code` on the node at `place`,
    /// written on the line `at` of the design at `home`, at the severity its
    /// declaration states.
    pub(crate) fn on(
        code: &'static DeclaredCode,
        (at, home): (&Located, &DesignHome),
        place: FindingPlace,
        text: &str,
    ) -> Finding {
        todo!()
    }

    /// The finding `key` of the core's `found`, where a reader finds it
    /// `at`, in the node of the name `name`: the weight and the sentence
    /// are the core's, which weighed it once.
    pub(crate) fn core(
        key: FindingKey,
        found: &ShownFinding<'_, '_, Design>,
        at: Whereabouts,
        name: Option<NodePath>,
    ) -> Finding {
        todo!()
    }

    /// The finding `key`, of a code no rule's grade weighs: one a crate
    /// above states, the follow's or the join's. The one place a finding
    /// the checks did not weigh is weighed, by its code's declaration.
    pub(crate) fn ungraded(
        key: FindingKey,
        at: Whereabouts,
        name: Option<NodePath>,
        text: crate::FindingWords,
    ) -> Finding {
        todo!()
    }

    /// What it is, apart from every other finding.
    #[must_use]
    pub fn key(&self) -> &FindingKey {
        todo!()
    }

    /// How much it matters.
    #[must_use]
    pub fn severity(&self) -> Severity {
        todo!()
    }

    /// Where a reader finds it.
    #[must_use]
    pub fn at(&self) -> &Whereabouts {
        todo!()
    }

    /// The design file it is in, none for a finding in std.
    #[must_use]
    pub const fn design_file(&self) -> Option<&DesignFile> {
        todo!()
    }

    /// The path from the repository's top of the design file it is in, none for a finding in std.
    #[must_use]
    pub fn repository_path(&self) -> Option<RepoPath> {
        todo!()
    }

    /// The line in its design file, none for a whole-file finding or a finding in std.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        todo!()
    }

    /// The key of the node it sits on or within, if any.
    #[must_use]
    pub fn node(&self) -> Option<NodeKey> {
        todo!()
    }

    /// What is wrong, for people, by its author.
    #[must_use]
    pub fn text(&self) -> &crate::FindingWords {
        todo!()
    }
}

/// Its report line, `severity[kind.code] path:line name: text`, its place as [`Located`] shows it, its node's name as a reference, then its text.
impl fair_base::TypedText for Finding {
    type Ref = crate::FindingCites;

    fn render<T: fair_base::Render<crate::FindingCites> + ?Sized>(
        &self,
        to: &mut T,
    ) -> fmt::Result {
        todo!()
    }
}

impl Finding {
    /// Its report line, with its place where `placed`.
    fn render_line<T: fair_base::Render<crate::FindingCites> + ?Sized>(
        &self,
        to: &mut T,
        placed: bool,
    ) -> fmt::Result {
        todo!()
    }

    /// Its report line without its design file and line, `severity[kind.code] name: text`, with no name where it has none.
    #[must_use]
    pub fn unplaced(&self) -> String {
        todo!()
    }
}

/// Its report line, each reference by its bare phrase, as the case oracle reads it.
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The renderer behind a finding's report line: text as it is, a reference by its phrase.
struct Bare<'f, 'a>(&'f mut fmt::Formatter<'a>);

impl<R: fair_base::Citation> fair_base::Render<R> for Bare<'_, '_> {
    fn text(&mut self, text: &str) -> fmt::Result {
        todo!()
    }

    fn reference(&mut self, to: &R) -> fmt::Result {
        todo!()
    }
}

/// What a finding is, apart from every other finding of its design. It
/// holds no text a finding is worded in. Its word is compared and stored,
/// never read back.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FindingKey {
    /// What it is.
    pub code: &'static DeclaredCode,
    /// Where it sits.
    pub(crate) place: FindingPlace,
    /// What within its place it is about.
    pub(crate) subject: SubjectKey,
}

impl FindingKey {
    /// Whether this finding has code `code` and names the stated row `row`.
    #[must_use]
    pub fn is_stated_row(&self, code: &'static DeclaredCode, row: &RowKey) -> bool {
        todo!()
    }

    /// This key placed on its owning node or file, without any line or span offset inside it.
    #[must_use]
    pub fn without_line(&self) -> FindingKey {
        todo!()
    }
}

/// `kind.code|place|subject`, with no space, tab or line break: free text
/// inside a part is escaped.
impl Word for FindingKey {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// What parts a key's text: no part holds it, since free text is escaped.
const SEPARATOR: char = '|';

/// [`SEPARATOR`] as the text a key's parts are written apart by.
const PARTED: &str = "|";

/// A word with its free text escaped, as a key's part holds it.
struct Escaped<'w, W>(&'w W);

impl<W: Word> Word for Escaped<'_, W> {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// The characters free text in a key's text is escaped of: those that part
/// the key or its parts, `%` itself, and whitespace.
const ESCAPED: [char; 9] = ['%', SEPARATOR, '#', '@', '~', ' ', '\t', '\n', '\r'];

/// `text` with each escaped character as `%` and its two hex digits.
fn escape(text: &str) -> String {
    todo!()
}

/// Where a finding sits.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum FindingPlace {
    /// A node, by its key.
    Node(NodeKey),
    /// A node with no key yet, by where it stands.
    Unkeyed(Box<Unkeyed>),
    /// A part written within a node or a file that is no node the ids
    /// table keys: an expression, a member, a name, a line of a file.
    Within(Box<Within>),
    /// The bytes a stage's diagnostic points at, within a node or a file.
    Spanned(Box<Spanned>),
    /// A file as a whole.
    File(DesignFile),
    /// An item of std, by its path, which starts at std's own folder.
    Std(NodePath),
}

/// The bytes of a stage's diagnostic, by the node or file they are written
/// in and where in it they start and end.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Spanned {
    /// The node or file.
    pub(crate) of: FindingPlace,
    /// Where in it the bytes start.
    pub(crate) from: Offset,
    /// Where in it the bytes end.
    pub(crate) to: Offset,
}

/// A part below the nodes the ids table keys, by the node or file it is
/// written in and where in it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Within {
    /// The node or file.
    pub(crate) of: FindingPlace,
    /// Where in it.
    pub(crate) at: Offset,
}

/// Where a part is written within a node or a file: how many lines after
/// its first line, and how many characters into that line.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Offset {
    /// The lines after the first.
    pub(crate) line: u32,
    /// The characters into the line.
    pub(crate) column: u32,
}

/// Where a node with no key stands: under its parent, as the ids table's
/// follow places an unnamed node.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Unkeyed {
    /// Its parent's place, or its file's for a top-level node.
    pub(crate) under: FindingPlace,
    /// Its kind.
    pub(crate) kind: PartKind,
    /// Its place among the nodes of its kind under its parent, from 1.
    pub(crate) position: NonZeroU32,
}

impl FindingPlace {
    /// The place of the line `at` of a design file, or of the file as a
    /// whole: the one placing of a file's line, so no two lines of one file
    /// share a place.
    pub(crate) fn line(at: &Located) -> FindingPlace {
        todo!()
    }

    /// The key of the node it is, or is written within.
    #[must_use]
    pub(crate) fn node(&self) -> Option<NodeKey> {
        todo!()
    }

    /// Which rule of its parent an unkeyed rule is, from 1.
    pub(crate) fn as_unkeyed_rule(&self) -> Option<u32> {
        todo!()
    }

    /// The owning node or file place after unwrapping `Within` and `Spanned` wrappers.
    #[must_use]
    pub(crate) fn owner(&self) -> &FindingPlace {
        todo!()
    }
}

/// A key, a file's path from the design folder escaped, an unkeyed node as
/// `under/kind#position`, a part within one as `of@line.column`, a
/// diagnostic's bytes as `of@line.column-line.column`, or std's item as its path from `std`.
impl Word for FindingPlace {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// What within its place a finding is about, by names and keys only.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SubjectKey(Subjects);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Subjects {
    /// What the check found it about, with each node placed.
    Found(Subject<FindingPlace>),
    /// The node's row in the ids table.
    Row,
    /// A row of a table a caller states findings of, such as the ties
    /// table, by the row's key.
    Stated(RowKey),
}

impl SubjectKey {
    /// The place as a whole.
    pub(crate) const WHOLE: SubjectKey = SubjectKey(Subjects::Found(Subject::WHOLE));

    /// The node's row in the ids table.
    pub(crate) const ROW: SubjectKey = SubjectKey(Subjects::Row);

    /// What a check found a finding about.
    pub(crate) const fn found(subject: Subject<FindingPlace>) -> SubjectKey {
        todo!()
    }

    /// The row `row` of a table a caller states findings of.
    pub(crate) const fn stated(row: RowKey) -> SubjectKey {
        todo!()
    }
}

/// What the check found it about as it words it, `row`, or `tie:` and the
/// row's link cells escaped.
impl Word for SubjectKey {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// One thing the design does not know: a hole it leaves, or an item the
/// checks leave open, built once with what rests on it.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct OpenItem {
    /// What kind of not-knowing it is.
    pub kind: OpenKind,
    /// Where a reader finds it.
    pub at: Whereabouts,
    /// The node it sits on, where it sits on a keyed node, by the name the
    /// language's reader reads back.
    pub name: Option<NodeName>,
    /// Where it sits.
    pub(crate) place: FindingPlace,
    /// What is open, in the checker's words.
    pub(crate) text: crate::FindingWords,
    /// The nodes that rest on it.
    pub(crate) nodes: usize,
    /// The must rules among them.
    pub(crate) must_rules: usize,
}

impl OpenItem {
    /// What is open, in the checker's words.
    #[must_use]
    pub fn text(&self) -> &crate::FindingWords {
        todo!()
    }

    /// The hole the node `node` of the part `part` leaves, with the nodes
    /// and the must rules among them that rest on it, `(nodes, must_rules)`.
    pub(crate) fn hole(
        (part, home): (&Part, &DesignHome),
        node: &NodePart,
        (nodes, must_rules): (usize, usize),
    ) -> Self {
        todo!()
    }
}

/// `kind name path:line what; N nodes rest on it, M of them must rules`.
impl fmt::Display for OpenItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What the check's ledger says of each goal a check asked or did not ask
/// of the design, rendered with the findings and open items.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ledger {
    pub(crate) rows: Vec<LedgerRow>,
}

impl Ledger {
    /// One row for each goal, in the order the checks wrote them: of the
    /// design's own nodes, and of std's rules over the design, each at its
    /// rule.
    #[must_use]
    pub fn rows(&self) -> &[LedgerRow] {
        todo!()
    }
}

/// What became of one goal. It shows as where its node is written and what
/// became of it, in a few words, with the laws a proof of it used.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct LedgerRow {
    /// Where the node the goal is about is written: a line of a design
    /// file, or std's item.
    pub at: Whereabouts,
    /// The place of the node the goal is about.
    pub(crate) place: FindingPlace,
    /// The step the goal is about, where it is asked across a step.
    pub(crate) step: Option<CitedText<Cited>>,
    /// The innermost keyed node the goal's node is written in.
    pub(crate) node: Option<NodeKey>,
    /// What became of it.
    pub(crate) became: Became,
    /// Why it is not shown, broke, stayed undecided, or faulted; none when it is shown or was not asked.
    pub(crate) reason: Option<CitedText<Cited>>,
    /// The laws and assumed rules a proof of it used.
    pub laws: Vec<NodePath>,
    /// The rules by assumption a proof of it used.
    pub(crate) assumed: Vec<NodePath>,
}

impl LedgerRow {
    /// The step the goal is about, where it is asked across a step.
    #[must_use]
    pub const fn step(&self) -> Option<&CitedText<Cited>> {
        todo!()
    }

    /// What became of the goal.
    #[must_use]
    pub const fn became(&self) -> &Became {
        todo!()
    }

    /// Why the goal is not shown, broke, stayed undecided, or faulted; none when it is shown or was not asked.
    #[must_use]
    pub const fn reason(&self) -> Option<&CitedText<Cited>> {
        todo!()
    }

    /// The closed outcome of this ledger row.
    #[must_use]
    pub const fn outcome(&self) -> RowOutcome {
        todo!()
    }

    /// The rules by assumption a proof of the goal used.
    #[must_use]
    pub fn assumed(&self) -> &[NodePath] {
        todo!()
    }

    /// Whether this row's goal is itself a `by assumption` rule not asked of the prover.
    #[must_use]
    pub const fn is_assumption(&self) -> bool {
        todo!()
    }

    /// The innermost keyed node the goal is written in, if any.
    #[must_use]
    pub const fn node(&self) -> Option<NodeKey> {
        todo!()
    }

    /// The design file the goal is in, none for a goal in std.
    #[must_use]
    pub const fn design_file(&self) -> Option<&DesignFile> {
        todo!()
    }
}

impl fmt::Display for LedgerRow {
    /// `path:line [step ...] what became of it[: reason]`, and `; by` and the laws a proof used.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
