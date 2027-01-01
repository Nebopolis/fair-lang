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
#[cfg(feature = "fixture")]
use crate::rules::parts::{GrammarParts, PieceRead};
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
        self.major
    }

    /// The minor version number.
    #[must_use]
    pub const fn minor(self) -> u32 {
        self.minor
    }
}

impl std::fmt::Display for LanguageVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl std::str::FromStr for LanguageVersion {
    type Err = ();

    fn from_str(text: &str) -> Result<LanguageVersion, ()> {
        let (major, minor) = text.split_once('.').ok_or(())?;
        if major.is_empty()
            || minor.is_empty()
            || !major.bytes().all(|b| b.is_ascii_digit())
            || !minor.bytes().all(|b| b.is_ascii_digit())
            || (major.len() > 1 && major.starts_with('0'))
            || (minor.len() > 1 && minor.starts_with('0'))
        {
            return Err(());
        }
        Ok(LanguageVersion {
            major: major.parse().map_err(|_| ())?,
            minor: minor.parse().map_err(|_| ())?,
        })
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
        match self {
            Pragma::Plain => PRAGMA.to_owned(),
            Pragma::Versioned(version) => format!("{PRAGMA} {version}"),
        }
    }
}

/// The language: the grammar of a design file.
pub struct Language(Firsts<TopRule>);

impl std::fmt::Debug for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Language")
    }
}

impl Language {
    /// The language, made once for every file read and written.
    #[must_use]
    pub fn new() -> Language {
        // The grammar is fixed when the crate is built, so a build with
        // assertions walks it and a release does not.
        debug_assert!(
            crate::rules::Grammar::<TopRule>::of().checked().is_ok(),
            "the grammar of a design file has conflicts"
        );
        Language(Firsts::fixed())
    }

    /// The grammar of a design file as text, a rule to a line. It is
    /// rendered from the rules that read, so it is the language's
    /// reference.
    #[must_use]
    pub fn reference(&self) -> String {
        let (top, mark) = (TopRule::NAME, COMMENT);
        let file =
            format!("{mark} lines\nfile = \"{mark} {PRAGMA}\" [\" \" VERSION] NL {{{top} NL}}\n");
        format!("{file}{}{}", self.0.grammar(), lex::reference())
    }

    /// Each part of the grammar that a text may have or not, in the
    /// grammar's words.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn grammar_parts(&self) -> Vec<String> {
        GrammarParts::of(self.0.grammar()).said()
    }

    /// Each piece of `text`, a design file, with the part of the grammar
    /// that reads it. None where a line does not read.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn pieces_read(&self, file: FileId, text: &str) -> Option<Vec<PieceRead>> {
        GrammarParts::of(self.0.grammar()).read(file, text)
    }

    /// Reads `text` as the design file `file`. Every line has its place
    /// in the tree, and a line that does not read holds its error.
    #[must_use]
    pub fn read(&self, file: FileId, text: &str) -> File {
        self.read_file(file, text, false)
    }

    /// Reads `text` as `project.fair`, requiring `# fair <current>` on line 1.
    #[must_use]
    pub fn read_project(&self, file: FileId, text: &str) -> File {
        self.read_file(file, text, true)
    }

    fn read_file(&self, file: FileId, text: &str, require_version: bool) -> File {
        let mut lexed = Lexed::read(file, text);
        let mut parsed_pragma: Option<Result<Pragma, Reported>> = None;
        let _ = lexed.take_first(|line| {
            if line.depth().levels() != 0 || !line.tokens().is_empty() {
                return false;
            }
            let Some(says) = line.comment().map(lex::Comment::text) else {
                return false;
            };
            if says == PRAGMA {
                parsed_pragma = Some(Ok(Pragma::Plain));
                return true;
            }
            let Some(rest) = says.strip_prefix("fair ") else {
                return false;
            };
            let at = Span::point(file, 0);
            let result = match rest.trim().parse::<LanguageVersion>() {
                Ok(version) if version == LanguageVersion::CURRENT => {
                    Ok(Pragma::Versioned(version))
                }
                Ok(version) => {
                    let found = version.to_string();
                    let current = LanguageVersion::CURRENT.to_string();
                    let what = fair_base::CitedText::new()
                        .text("file declares ")
                        .text(PRAGMA)
                        .text(" ")
                        .text(&found)
                        .text(", but this fair-lang requires ")
                        .text(PRAGMA)
                        .text(" ")
                        .text(&current);
                    Err(Reported::new(
                        error_code!(ParseCode::Version),
                        at,
                        what.into(),
                    ))
                }
                Err(()) => {
                    let current = LanguageVersion::CURRENT.to_string();
                    let what = fair_base::CitedText::new()
                        .text("invalid language version; expected `# ")
                        .text(PRAGMA)
                        .text(" ")
                        .text(&current)
                        .text("`");
                    Err(Reported::new(
                        error_code!(ParseCode::Version),
                        at,
                        what.into(),
                    ))
                }
            };
            parsed_pragma = Some(result);
            true
        });
        let pragma = match parsed_pragma {
            Some(Ok(Pragma::Plain)) if require_version => {
                let at = Span::point(file, 0);
                let current = LanguageVersion::CURRENT.to_string();
                let what = fair_base::CitedText::new()
                    .text("project.fair must declare the language version on line 1 (`# ")
                    .text(PRAGMA)
                    .text(" ")
                    .text(&current)
                    .text("`)");
                Err(Reported::new(
                    error_code!(ParseCode::Version),
                    at,
                    what.into(),
                ))
            }
            Some(result) => result,
            None => {
                let at = Span::point(file, 0);
                let what = fair_base::CitedText::new()
                    .text("a design file starts with the line `# ")
                    .text(PRAGMA)
                    .text("`");
                Err(Reported::new(
                    error_code!(ParseCode::Syntax),
                    at,
                    what.into(),
                ))
            }
        };
        let comments = comment_spans(&lexed);
        let mut tree = self.0.read(&lexed);
        tree.store.refine_occasions(file);
        File {
            pragma,
            words: Words::of(&lexed),
            comments,
            tree,
        }
    }

    /// The one text of `file`, which reads back as the same file.
    ///
    /// # Errors
    /// The file has no first line that names it, or a line of it did not
    /// read, with that line's diagnostics, as a draft's
    /// write gives it.
    pub fn write(&self, file: &File) -> Result<String, Error> {
        self.write_whole(&file.pragma, &file.tree)
    }

    /// The text of `tree` under the first line `pragma` says it has.
    pub(crate) fn write_whole(
        &self,
        pragma: &Result<Pragma, Reported>,
        tree: &FileTree<Store, Top>,
    ) -> Result<String, Error> {
        let heading = pragma.as_ref().map_err(Error::reported)?.heading();
        (self.0.write_after(&heading, tree)).map_err(|why| Error::reported(&why))
    }

    /// An edit of `file`, which leaves `file` as it is.
    #[must_use]
    pub fn edit(&self, file: &File) -> Draft<'_> {
        Draft::new(self, file.pragma.clone(), file.tree.clone())
    }

    /// An edit of a new file `file`, which has no line yet.
    #[must_use]
    pub fn blank(&self, file: FileId) -> Draft<'_> {
        let tree = FileTree {
            file,
            store: Store::default(),
            lines: Vec::new(),
            tail: Vec::new(),
        };
        Draft::new(self, Ok(Pragma::Plain), tree)
    }

    /// An edit of a new `project.fair` file, starting with `# fair <current>`.
    #[must_use]
    pub fn blank_project(&self, file: FileId) -> Draft<'_> {
        let tree = FileTree {
            file,
            store: Store::default(),
            lines: Vec::new(),
            tail: Vec::new(),
        };
        Draft::new(self, Ok(Pragma::Versioned(LanguageVersion::CURRENT)), tree)
    }

    /// The one text of `tree`, after the first line that names a file.
    #[cfg(test)]
    pub(crate) fn write_tree(&self, tree: &FileTree<Store, Top>) -> Result<String, Error> {
        self.write_whole(&Ok(Pragma::Plain), tree)
    }

    /// Reads `text` as lines of the rule `F` into `store`, the nodes of a
    /// file being edited. A line that does not read holds its error.
    pub(crate) fn fragment<F: Entry<Store = Store>>(
        &self,
        file: FileId,
        text: &str,
        store: &mut Store,
    ) -> Vec<Line<F::Out>> {
        let lexed = Lexed::read(file, text);
        self.0.read_into::<F>(&lexed, store).unwrap_or_default()
    }
}

impl Default for Language {
    fn default() -> Language {
        Language::new()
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
        let mut words = Words::default();
        let tokens = lexed.lines().iter().filter_map(lex::LexLine::written);
        for token in tokens.flat_map(lex::LogicalLine::tokens) {
            match token.kind() {
                Tok::Above(_) | Tok::Beside(_) => {}
                Tok::Name(_)
                | Tok::Kw(_)
                | Tok::Sym(_)
                | Tok::Number(_)
                | Tok::Text(_)
                | Tok::Bad(_) => words.tokens = words.tokens.saturating_add(1),
            }
        }
        words
    }

    /// Whether there are no structured tokens.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.tokens == 0
    }

    /// These and `other`.
    #[must_use]
    pub const fn add(self, other: Words) -> Words {
        Words {
            tokens: self.tokens.saturating_add(other.tokens),
        }
    }
}

impl std::fmt::Display for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} structured tokens", self.tokens)
    }
}

/// Spans of every `#` comment remaining in `lexed` after the line-1 `# fair` pragma has been removed.
fn comment_spans(lexed: &Lexed) -> Vec<Span> {
    let mut out = Vec::new();
    for line in lexed.lines().iter().filter_map(lex::LexLine::written) {
        for token in line.tokens() {
            if matches!(token.kind(), Tok::Above(_) | Tok::Beside(_)) {
                out.push(token.span());
            }
        }
        if let Some(comment) = line.comment()
            && let Some(span) = comment.origin().span()
        {
            out.push(span);
        }
    }
    out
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
        &self.tree
    }

    /// The file's lines and the nodes they name, as handles read them.
    pub(crate) const fn handles(&self) -> Tree<'_> {
        Tree::new(&self.tree.store, self.tree.file)
    }

    /// The lines of the file that stand under no other and read, in order.
    pub fn lines(&self) -> impl Iterator<Item = InStore<'_, Top>> + '_ {
        let tree = self.handles();
        self.tree
            .lines
            .iter()
            .that_read()
            .map(move |line| tree.part(line))
    }

    /// How many lines stand under no other, read or not.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.tree.lines.len()
    }

    /// The node `slot` of this file, as a design names it across files.
    #[must_use]
    pub fn node(&self, slot: impl Into<Slot>) -> NodeRef {
        NodeId {
            file: self.tree.file(),
            slot: slot.into(),
        }
    }

    /// The first top-level node of this file that read, none for an empty file.
    #[must_use]
    pub fn first_node(&self) -> Option<NodeRef> {
        self.tree
            .lines
            .iter()
            .that_read()
            .find_map(super::forms::Top::slot)
            .map(|slot| self.node(slot))
    }

    /// The outline spot `spot` of this file, as a design names it across files.
    #[must_use]
    pub fn at(&self, spot: crate::Spot) -> NodeId<crate::Spot> {
        NodeId {
            file: self.tree.file(),
            slot: spot,
        }
    }

    /// The node that `spot` stands for in this file, where it has an arena of its own.
    #[must_use]
    pub fn node_of(&self, spot: crate::Spot) -> Option<NodeRef> {
        Some(self.node(spot.node()?))
    }

    /// The words of the file as it was read.
    #[must_use]
    pub const fn words(&self) -> Words {
        self.words
    }

    /// Spans of non-header `#` comments in the file (every comment outside the line-1 `# fair` pragma).
    #[must_use]
    pub fn comments(&self) -> &[Span] {
        &self.comments
    }

    /// The language version declared on line 1, if this file declared one.
    #[must_use]
    pub const fn version(&self) -> Option<LanguageVersion> {
        match self.pragma {
            Ok(Pragma::Versioned(version)) => Some(version),
            Ok(Pragma::Plain) | Err(_) => None,
        }
    }

    /// The file's lines by section: first the lines before any section,
    /// then each section with the lines after its own up to the next.
    #[cfg(test)]
    pub(crate) fn sections(&self) -> Vec<Section<'_>> {
        sections(&self.tree.lines)
    }
}

/// `lines` by section: first the lines before any section, then each
/// section with the lines after its own up to the next.
pub(crate) fn sections(lines: &[Line<Top>]) -> Vec<Section<'_>> {
    let head = |line: &Line<Top>| {
        let Ok(Top(TopLine::Decl(marked))) = line.is() else {
            return None;
        };
        let Decl(DeclIs::Section(decl)) = marked.decl else {
            return None;
        };
        Some(Marked {
            vis: marked.vis,
            decl,
        })
    };
    let mut sections = vec![Section {
        head: None,
        members: &[],
    }];
    let mut rest = lines;
    let mut from = 0;
    for (at, line) in lines.iter().enumerate() {
        let Some(next) = head(line) else { continue };
        let (members, after) = rest.split_at(at.saturating_sub(from));
        if let Some(last) = sections.last_mut() {
            last.members = members;
        }
        sections.push(Section {
            head: Some(next),
            members: &[],
        });
        (rest, from) = (after, at);
    }
    if let Some(last) = sections.last_mut() {
        last.members = rest;
    }
    sections
}
