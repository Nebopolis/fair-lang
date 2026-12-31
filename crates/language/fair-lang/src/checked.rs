//! What a design's check finds and leaves open. Each finding is keyed
//! apart from every other by what it is about, never by its text, and an
//! accept or an expect names the findings it covers by that key.

use std::fmt::{self, Write as _};
use std::num::NonZeroU32;

use fair_base::{
    Cited, CitedText, Codes, DeclaredCode, DesignFile, DesignHome, FolderPath, Located, NodeKey,
    NodePath, RepoDir, RepoPath, RowKey, SavedText, Severity, StatedAt, StatedFinding, Word,
};
use fair_check::{Became, HeldBy, LeftOpen, RowOutcome, ShownFinding, Subject};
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
    unanswered: Option<usize>,
}

impl Checked {
    /// Every finding, each with a key no other finding has.
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// How many `.fair` files the design it checked was read from.
    #[must_use]
    pub fn files_read(&self) -> usize {
        self.design.files().paths().count()
    }

    /// What the design does not know, the most reached first.
    #[must_use]
    pub fn open(&self) -> &[OpenItem] {
        &self.open
    }

    /// How many of the goals it asked [`Ledger::unanswered`] gives, so those
    /// of the parts of a check add up to that of the whole. None of a check of
    /// one place, or with limits of its own, which does not say it of the design.
    #[must_use]
    pub fn unanswered(&self) -> Option<usize> {
        self.unanswered
    }

    /// Its findings on the folder `path` names, or else on the node it
    /// names and what that node reads, with the nodes in that region,
    /// resolved against the design it checked by the one resolver
    /// [`Design::region`] reads through.
    ///
    /// # Errors
    /// [`Error::NoRegion`] where `path` names no folder or node of the design.
    pub fn scope(&self, path: &NodePath) -> Result<Scoped, Error> {
        let region = self.design.region_of(path)?;
        Ok(self.design.scope(self, &region))
    }

    /// It with only its findings on `region`, and those that keep a file from
    /// being read, which may hold what bears on any region.
    pub(crate) fn on(self, region: &Region) -> Checked {
        let mut findings = self.design.scope(&self, region).findings;
        let unread = (self.findings.into_iter())
            .filter(|one| fair_syntax::ParseCode::DECLARED.contains(&one.key.code));
        for one in unread {
            if !findings.contains(&one) {
                findings.push(one);
            }
        }
        Checked {
            design: self.design,
            findings,
            open: Vec::new(),
            unanswered: None,
        }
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
        let unread = design.unread();
        let shown = |one: &Finding| {
            let file = one.at.as_design().map(|at| &at.file);
            let unread = file
                .and_then(DesignFile::as_fair)
                .is_some_and(|path| unread.contains(path));
            !unread || fair_syntax::ParseCode::DECLARED.contains(&one.key.code)
        };
        LanguageFindings(found.into_iter().filter(shown).collect())
    }

    /// Every shown finding of the language.
    pub(crate) fn as_slice(&self) -> &[Finding] {
        &self.0
    }

    /// Every shown finding of the language, taken.
    pub(crate) fn into_vec(self) -> Vec<Finding> {
        self.0
    }
}

impl Unjoined {
    /// The language's `findings` and `open` items.
    pub(crate) const fn new(findings: LanguageFindings, open: Vec<OpenItem>) -> Unjoined {
        Unjoined { findings, open }
    }

    /// Every finding of the language its design shows, each with a key no
    /// other has.
    pub(crate) fn findings(&self) -> impl Iterator<Item = &Finding> {
        self.findings.0.iter()
    }

    /// Every finding of the language its design shows, as a slice.
    pub(crate) fn findings_slice(&self) -> &[Finding] {
        self.findings.as_slice()
    }

    /// What the design does not know, the most reached first.
    pub(crate) fn open(&self) -> &[OpenItem] {
        &self.open
    }

    /// The design's check, with the findings `stated` joined in, and `unanswered`
    /// as [`Checked::unanswered`] gives it.
    pub(crate) fn joined(
        self,
        design: &Design,
        stated: impl IntoIterator<Item = Finding>,
        unanswered: Option<usize>,
    ) -> Checked {
        let LanguageFindings(mut findings) = self.findings;
        findings.extend(stated);
        Checked {
            design: design.clone(),
            findings,
            open: self.open,
            unanswered,
        }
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
        let (code, at, subject, text) = stated.into_parts();
        let subject = match subject.into_row() {
            Some(row) => SubjectKey::stated(row),
            None => SubjectKey::WHOLE,
        };
        let (place, located, name) = match at {
            StatedAt::At(at) => {
                // A finding keyed by a row subject already identifies its row, so its place stays on the file rather than shifting with line numbers.
                let place = if subject == SubjectKey::WHOLE {
                    FindingPlace::line(&at)
                } else {
                    FindingPlace::File(at.file.clone())
                };
                (place, at, None)
            }
            StatedAt::Node(key) => {
                let (located, name) = design
                    .located(key)
                    .unwrap_or_else(|| (Located::whole(DesignFile::IDS), None));
                (FindingPlace::Node(key), located, name)
            }
        };
        if !design.std().declares(code) {
            let text = fair_base::said!(&format!(
                "the stated code {code} is none the language was loaded over"
            ));
            let key = FindingKey {
                code: StdCode::Undeclared.declared(),
                place,
                subject,
            };
            return Finding::ungraded(
                key,
                Whereabouts::design(located, design.files().home().clone()),
                name,
                text,
            );
        }
        let key = FindingKey {
            code,
            place,
            subject,
        };
        Finding::ungraded(
            key,
            Whereabouts::design(located, design.files().home().clone()),
            name,
            text,
        )
    }
    /// The finding that std lacks what the checks or the readers of
    /// deliverables read, which the load of std rules out, placed on the
    /// ids table as a whole.
    pub(crate) fn std_fault(why: &fair_names::standard::StdError, home: &DesignHome) -> Finding {
        let at = Located::whole(DesignFile::IDS);
        let place = FindingPlace::File(DesignFile::IDS);
        let code = StdCode::Fault.declared();
        Finding::on(code, (&at, home), place, &why.to_string())
    }

    /// An informational note that a deliverable declaration uses a kind not registered
    /// in this tool, so only standard `deliver` framework fields were checked.
    pub(crate) fn unregistered_deliverable(
        at: (&Located, &DesignHome),
        place: FindingPlace,
        kind: &fair_base::Name,
    ) -> Finding {
        let code = StdCode::UnregisteredDeliverable.declared();
        let text = format!(
            "deliverable kind `deliver.{kind}` is not registered in this tool; kind-specific fields were not checked"
        );
        Finding::on(code, at, place, &text)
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
        let key = FindingKey {
            code,
            place,
            subject: SubjectKey::WHOLE,
        };
        let text = fair_base::said!(text);
        Finding::ungraded(
            key,
            Whereabouts::design(at.clone(), home.clone()),
            None,
            text,
        )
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
        Finding {
            key,
            severity: found.severity(),
            at,
            name,
            text: found.message(),
        }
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
        Finding {
            severity: key.code.weigh(None),
            key,
            at,
            name,
            text,
        }
    }

    /// What it is, apart from every other finding.
    #[must_use]
    pub fn key(&self) -> &FindingKey {
        &self.key
    }

    /// How much it matters.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// Where a reader finds it.
    #[must_use]
    pub fn at(&self) -> &Whereabouts {
        &self.at
    }

    /// The design file it is in, none for a finding in std.
    #[must_use]
    pub const fn design_file(&self) -> Option<&DesignFile> {
        match &self.at.0 {
            Where::Design(at, _) => Some(&at.file),
            Where::Std(_) => None,
        }
    }

    /// The path from the repository's top of the design file it is in, none for a finding in std.
    #[must_use]
    pub fn repository_path(&self) -> Option<RepoPath> {
        match &self.at.0 {
            Where::Design(at, home) => {
                let under_top = RepoPath::from(&at.file);
                let under_folder = RepoDir::from(&FolderPath::top()).holds(&under_top)?;
                Some(home.dir().join(&under_folder))
            }
            Where::Std(_) => None,
        }
    }

    /// The line in its design file, none for a whole-file finding or a finding in std.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        match &self.at.0 {
            Where::Design(at, _) => at.line,
            Where::Std(_) => None,
        }
    }

    /// The key of the node it sits on or within, if any.
    #[must_use]
    pub fn node(&self) -> Option<NodeKey> {
        let mut place = &self.key.place;
        loop {
            match place {
                FindingPlace::Node(key) => return Some(*key),
                FindingPlace::Within(within) => place = &within.of,
                FindingPlace::Spanned(spanned) => place = &spanned.of,
                FindingPlace::Unkeyed(_) | FindingPlace::File(_) | FindingPlace::Std(_) => {
                    return None;
                }
            }
        }
    }

    /// What is wrong, for people, by its author.
    #[must_use]
    pub fn text(&self) -> &crate::FindingWords {
        &self.text
    }
}

/// Its report line, `severity[kind.code] path:line name: text`, its place as [`Located`] shows it, its node's name as a reference, then its text.
impl fair_base::TypedText for Finding {
    type Ref = crate::FindingCites;

    fn render<T: fair_base::Render<crate::FindingCites> + ?Sized>(
        &self,
        to: &mut T,
    ) -> fmt::Result {
        self.render_line(to, true)
    }
}

impl Finding {
    /// Its report line, with its place where `placed`.
    fn render_line<T: fair_base::Render<crate::FindingCites> + ?Sized>(
        &self,
        to: &mut T,
        placed: bool,
    ) -> fmt::Result {
        let (severity, code) = (self.severity, self.key.code);
        to.text(&format!("{severity}[{code}]"))?;
        if placed {
            to.text(&format!(" {}", self.at))?;
        }
        if let Some(name) = &self.name {
            to.text(" ")?;
            to.reference(&fair_base::Cited::from(name.clone()).into())?;
        }
        to.text(": ")?;
        fair_base::TypedText::render(&self.text, to)
    }

    /// Its report line without its design file and line, `severity[kind.code] name: text`, with no name where it has none.
    #[must_use]
    pub fn unplaced(&self) -> String {
        struct Unplaced<'a>(&'a Finding);
        impl fmt::Display for Unplaced<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.render_line(&mut Bare(f), false)
            }
        }
        Unplaced(self).to_string()
    }
}

/// Its report line, each reference by its bare phrase, as the case oracle reads it.
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fair_base::TypedText::render(self, &mut Bare(f))
    }
}

/// The renderer behind a finding's report line: text as it is, a reference by its phrase.
struct Bare<'f, 'a>(&'f mut fmt::Formatter<'a>);

impl<R: fair_base::Citation> fair_base::Render<R> for Bare<'_, '_> {
    fn text(&mut self, text: &str) -> fmt::Result {
        self.0.write_str(text)
    }

    fn reference(&mut self, to: &R) -> fmt::Result {
        write!(self.0, "{to}")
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
        self.code == code && matches!(&self.subject.0, Subjects::Stated(held) if held == row)
    }

    /// This key placed on its owning node or file, without any line or span offset inside it.
    #[must_use]
    pub fn without_line(&self) -> FindingKey {
        FindingKey {
            code: self.code,
            place: self.place.owner().clone(),
            subject: self.subject.clone(),
        }
    }
}

/// `kind.code|place|subject`, with no space, tab or line break: free text
/// inside a part is escaped.
impl Word for FindingKey {
    fn word(&self) -> impl fmt::Display + '_ {
        let mut key = SavedText::new();
        (key.add(self.code).fixed(PARTED))
            .add(&self.place)
            .fixed(PARTED)
            .add(&self.subject);
        fmt::from_fn(move |f| fmt::Display::fmt(&key.word(), f))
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
        escape(&self.0.word().to_string())
    }
}

/// The characters free text in a key's text is escaped of: those that part
/// the key or its parts, `%` itself, and whitespace.
const ESCAPED: [char; 9] = ['%', SEPARATOR, '#', '@', '~', ' ', '\t', '\n', '\r'];

/// `text` with each escaped character as `%` and its two hex digits.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if ESCAPED.contains(&c) {
            let _ = write!(out, "%{:02X}", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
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
        let file = FindingPlace::File(at.file.clone());
        match at.line {
            None => file,
            Some(line) => FindingPlace::Within(Box::new(Within {
                of: file,
                at: Offset {
                    line: line.get() - 1,
                    column: 0,
                },
            })),
        }
    }

    /// The key of the node it is, or is written within.
    #[must_use]
    pub(crate) fn node(&self) -> Option<NodeKey> {
        match self {
            FindingPlace::Node(key) => Some(*key),
            FindingPlace::Within(within) => within.of.node(),
            FindingPlace::Spanned(spanned) => spanned.of.node(),
            FindingPlace::Unkeyed(_) | FindingPlace::File(_) | FindingPlace::Std(_) => None,
        }
    }

    /// Which rule of its parent an unkeyed rule is, from 1.
    pub(crate) fn as_unkeyed_rule(&self) -> Option<u32> {
        match self.owner() {
            FindingPlace::Unkeyed(at) if at.kind.is_rule() => Some(at.position.get()),
            _ => None,
        }
    }

    /// The owning node or file place after unwrapping `Within` and `Spanned` wrappers.
    #[must_use]
    pub(crate) fn owner(&self) -> &FindingPlace {
        match self {
            FindingPlace::Within(within) => within.of.owner(),
            FindingPlace::Spanned(spanned) => spanned.of.owner(),
            FindingPlace::Node(_)
            | FindingPlace::Unkeyed(_)
            | FindingPlace::File(_)
            | FindingPlace::Std(_) => self,
        }
    }
}

/// A key, a file's path from the design folder escaped, an unkeyed node as
/// `under/kind#position`, a part within one as `of@line.column`, a
/// diagnostic's bytes as `of@line.column-line.column`, or std's item as its path from `std`.
impl Word for FindingPlace {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match self {
            FindingPlace::Node(key) => fmt::Display::fmt(&key.word(), f),
            FindingPlace::Unkeyed(at) => write!(
                f,
                "{}/{}#{}",
                at.under.word(),
                at.kind.word(),
                at.position.get().word()
            ),
            FindingPlace::Within(within) => {
                let Offset { line, column } = within.at;
                write!(f, "{}@{}.{}", within.of.word(), line.word(), column.word())
            }
            FindingPlace::Spanned(spanned) => {
                let (from, to) = (spanned.from, spanned.to);
                write!(
                    f,
                    "{}@{}.{}-{}.{}",
                    spanned.of.word(),
                    from.line.word(),
                    from.column.word(),
                    to.line.word(),
                    to.column.word()
                )
            }
            FindingPlace::File(file) => fmt::Display::fmt(&Escaped(file).word(), f),
            FindingPlace::Std(path) => fmt::Display::fmt(&Escaped(path).word(), f),
        })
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
        SubjectKey(Subjects::Found(subject))
    }

    /// The row `row` of a table a caller states findings of.
    pub(crate) const fn stated(row: RowKey) -> SubjectKey {
        SubjectKey(Subjects::Stated(row))
    }
}

/// What the check found it about as it words it, `row`, or `tie:` and the
/// row's link cells escaped.
impl Word for SubjectKey {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match &self.0 {
            Subjects::Found(subject) => fmt::Display::fmt(&subject.word(), f),
            Subjects::Row => f.write_str("row"),
            Subjects::Stated(key) => write!(f, "tie:{}", Escaped(key).word()),
        })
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
        &self.text
    }

    /// The hole the node `node` of the part `part` leaves, with the nodes
    /// and the must rules among them that rest on it, `(nodes, must_rules)`.
    pub(crate) fn hole(
        (part, home): (&Part, &DesignHome),
        node: &NodePart,
        (nodes, must_rules): (usize, usize),
    ) -> Self {
        OpenItem {
            kind: OpenKind::HOLE,
            at: Whereabouts::design(part.at(), home.clone()),
            name: Some(node.name()),
            place: FindingPlace::Node(node.key),
            text: fair_base::said!("?"),
            nodes,
            must_rules,
        }
    }
}

/// `kind name path:line what; N nodes rest on it, M of them must rules`.
impl fmt::Display for OpenItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name =
            (self.name.as_ref()).map_or_else(|| "-".to_owned(), |name| name.cited().to_string());
        write!(
            f,
            "{} {name} {} {}; {} nodes rest on it, {} of them must rules",
            self.kind,
            self.at,
            fair_base::Plainly(&self.text),
            self.nodes,
            self.must_rules
        )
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
        &self.rows
    }

    /// Each row of a function or an op with no body for which it is not known whether some answer
    /// meets all that is stated of it. No finding tells of one.
    pub fn unanswered(&self) -> impl Iterator<Item = &LedgerRow> {
        self.rows.iter().filter(|row| row.is_left_open)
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
    /// The facts of the outside world a proof of it used.
    pub(crate) assumed: Vec<NodePath>,
    /// The laws the design states of ops with no body that a proof of it used.
    pub(crate) stated: Vec<NodePath>,
    /// The law of the design it asks, where it holds without being shown.
    pub(crate) unproved: Option<NodePath>,
    /// Whether it asks if some value meets a contract, and that is not known.
    pub(crate) is_left_open: bool,
}

impl LedgerRow {
    /// Why it is not known whether some value meets the contract it asks of, none where that is
    /// known or it asks anything else.
    pub(crate) fn left_open(&self) -> Option<LeftOpen> {
        let by = match self.outcome() {
            RowOutcome::Undecided(by) => Some(by),
            _ => None,
        };
        self.is_left_open.then(|| LeftOpen {
            by,
            said: self.reason.clone(),
        })
    }

    /// What it holds by, none where it does not hold.
    pub(crate) fn holds_by(&self) -> Option<HeldBy> {
        let RowOutcome::Holds(evidence) = self.outcome() else {
            return None;
        };
        Some(HeldBy {
            evidence,
            laws: self.laws.clone(),
            assumed: self.assumed.clone(),
            stated: self.stated.clone(),
            said: self.reason.clone(),
            unproved: self.unproved.clone(),
        })
    }

    /// The step the goal is about, where it is asked across a step.
    #[must_use]
    pub const fn step(&self) -> Option<&CitedText<Cited>> {
        self.step.as_ref()
    }

    /// What became of the goal.
    #[must_use]
    pub const fn became(&self) -> &Became {
        &self.became
    }

    /// Why the goal is not shown, broke, stayed undecided, or faulted; none when it is shown or was not asked.
    #[must_use]
    pub const fn reason(&self) -> Option<&CitedText<Cited>> {
        self.reason.as_ref()
    }

    /// The closed outcome of this ledger row.
    #[must_use]
    pub const fn outcome(&self) -> RowOutcome {
        self.became.outcome()
    }

    /// The facts of the outside world a proof of the goal used.
    #[must_use]
    pub fn assumed(&self) -> &[NodePath] {
        &self.assumed
    }

    /// Whether this row's goal is itself a fact of the outside world, not asked of the prover.
    #[must_use]
    pub const fn is_assumption(&self) -> bool {
        self.became.is_assumption()
    }

    /// The innermost keyed node the goal is written in, if any.
    #[must_use]
    pub const fn node(&self) -> Option<NodeKey> {
        self.node
    }

    /// The design file the goal is in, none for a goal in std.
    #[must_use]
    pub const fn design_file(&self) -> Option<&DesignFile> {
        match &self.at.0 {
            Where::Design(at, _) => Some(&at.file),
            Where::Std(_) => None,
        }
    }

    /// `[step ...] what became of it[: reason]`.
    pub(crate) fn said(&self) -> String {
        let step = (self.step.as_ref()).map(|step| format!("{} ", fair_base::Plainly(step)));
        let reason =
            (self.reason.as_ref()).map(|reason| format!(": {}", fair_base::Plainly(reason)));
        let became = &self.became;
        format!(
            "{}{became}{}",
            step.unwrap_or_default(),
            reason.unwrap_or_default()
        )
    }
}

impl fmt::Display for LedgerRow {
    /// `path:line`, [`LedgerRow::said`], and `; by` and the laws a proof used.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.at, self.said())?;
        let mut laws = self.laws.iter();
        if let Some(first) = laws.next() {
            write!(f, "; by {first}")?;
            laws.try_for_each(|law| write!(f, ", {law}"))?;
        }
        Ok(())
    }
}
