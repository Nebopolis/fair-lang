//! The lexer. It reads a file line by line and knows nothing of what a
//! parser expects, so the same text gives the same tokens wherever it
//! stands, and no token crosses a line: a line that does not read cannot
//! change how another line reads.

use std::fmt;

use fair_base::{Decimal, Digits, Is, Name, OutOfRange, Sign};
use fair_lang_base::{Diagnosed, FileId, Reported, Span, error_code};

use crate::bound::{INDENT, WIDTH};
use crate::text::TextRead;
use crate::token::{
    BRACKETS, COMMENT, DIGIT_PART, ESCAPE, ESCAPES, EXPONENT, End, NAME_QUOTE, NumLit, POINT,
    Punct, TEXT_QUOTE, Tok, TokClass, Token, hint,
};
use crate::tree::Origin;
use crate::{ParseCode, Word};

/// How many levels of two spaces a line is indented by.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct Depth(u32);

impl Depth {
    /// The count of levels.
    #[must_use]
    pub(crate) const fn levels(self) -> u32 {
        todo!()
    }
}

/// A comment: the text after its `#`, trimmed.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Comment {
    text: Box<str>,
    at: Origin,
}

impl Comment {
    /// The text after the `#`.
    #[must_use]
    pub(crate) const fn text(&self) -> &str {
        todo!()
    }

    /// Where it came from: the bytes from the `#` to the end of the line,
    /// where it was read.
    #[must_use]
    pub(crate) const fn origin(&self) -> Origin {
        todo!()
    }
}

/// The comment as a design file writes it.
impl fmt::Display for Comment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A line with something written on it: tokens, a comment, or both. It is
/// a logical line: where a bracket on it is open at a line end, it goes on
/// over the lines after it until that closes. What is wrong with its layout
/// is a bad token where it is wrong, as a character that is no token is: an
/// indent that is not whole levels of two spaces is the line's first token,
/// and a bracket that does not close is itself one. A comment inside a
/// bracket is a token, which a grammar reads where an item may hold it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct LogicalLine {
    depth: Depth,
    tokens: Vec<Token>,
    comment: Option<Comment>,
    at: Span,
}

impl LogicalLine {
    /// The indent of the line's first physical line. Under a bad indent it
    /// is the whole levels of spaces the line starts with.
    #[must_use]
    pub(crate) const fn depth(&self) -> Depth {
        todo!()
    }

    /// The tokens of every physical line of it, in order.
    #[must_use]
    pub(crate) fn tokens(&self) -> &[Token] {
        todo!()
    }

    /// The comment that ends the line.
    #[must_use]
    pub(crate) const fn comment(&self) -> Option<&Comment> {
        todo!()
    }

    /// The bytes of the line, from its first physical line to its last,
    /// without the last line end.
    #[must_use]
    pub(crate) const fn span(&self) -> Span {
        todo!()
    }
}

/// A line that goes on, with the physical lines joined so far.
struct OpenLine {
    line: LogicalLine,
    /// The spaces its first physical line is indented by.
    spaces: usize,
    /// The brackets that are open, outermost first, each by its place
    /// among the line's tokens.
    brackets: Vec<usize>,
}

impl OpenLine {
    /// The line that starts with the physical line `first`.
    fn of(spaces: usize, first: LogicalLine) -> OpenLine {
        todo!()
    }

    /// Whether the line is whole: nothing on it is open.
    const fn whole(&self) -> bool {
        todo!()
    }

    /// Whether a physical line indented by `spaces` goes on this one: it
    /// is deeper, or it starts with a closing bracket at this one's depth.
    fn takes(&self, spaces: usize, next: &LogicalLine) -> bool {
        todo!()
    }

    /// Joins the physical line `next` to the line. A comment that ends it
    /// inside a bracket is a token.
    fn add(&mut self, mut next: LogicalLine) {
        todo!()
    }

    /// Puts `comment`, which stands inside a bracket, among the tokens as
    /// the token `kind` makes of it. One that ends a line stands before
    /// the `,` that ends the line's tokens, so it follows the item it is
    /// written beside.
    fn note(&mut self, comment: Comment, kind: fn(Comment) -> Tok) {
        todo!()
    }

    /// The line, which meets at `at` what is no part of it while a bracket
    /// is open. Its outermost open bracket is the bad token, so what stands
    /// before the bracket still reads.
    fn unclosed(mut self, at: Span) -> LexLine {
        todo!()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Is, fair_base::Visit)]
#[is(on = LexLine)]
#[visit(reading = LexLineReading, all = LexLineWalk, each = OnLexLine, vis = "pub(crate)")]
pub(crate) enum Physical {
    /// Nothing, or blanks only. It has no indent.
    Blank(Span),
    /// Tokens, a comment, or both.
    Written(LogicalLine),
}

/// One line of a file.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct LexLine(pub(crate) Physical);

/// A file as its lines of tokens. A parser builds the tree of indents from
/// the depths before it reads any line's tokens.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Lexed {
    file: FileId,
    lines: Vec<LexLine>,
}

impl Lexed {
    /// Reads `text`, the content of `file`. Every character lands in a
    /// token, a comment or a blank, and what is no token is a bad token.
    #[must_use]
    pub(crate) fn read(file: FileId, text: &str) -> Lexed {
        todo!()
    }

    /// The file that was read.
    #[must_use]
    pub(crate) const fn file(&self) -> FileId {
        todo!()
    }

    /// The lines, in order.
    #[must_use]
    pub(crate) fn lines(&self) -> &[LexLine] {
        todo!()
    }

    /// Takes the first line off where it is written and `is` holds of it,
    /// and says whether it did.
    pub(crate) fn take_first(&mut self, is: impl FnOnce(&LogicalLine) -> bool) -> bool {
        todo!()
    }
}

impl LexLine {
    /// The line, where something is written on it.
    pub(crate) const fn written(&self) -> Option<&LogicalLine> {
        todo!()
    }
}

/// The rules of tokens and of layout as the reference states them, each
/// written from the marks and bounds the lexer, the reader and the printer
/// run by. A line that starts with the comment mark is said in words.
pub(crate) fn reference() -> String {
    todo!()
}

#[derive(Clone, PartialEq, Eq, Debug, Is)]
#[is(on = Adjacent)]
pub(crate) enum Meeting {
    /// They read back as the two, in every spelling.
    Apart,
    /// Two words, which a blank between them keeps apart as it does any
    /// two words.
    Words,
    /// A spelling of the two that reads as something else, where one of
    /// them is no word: a blank alone would tell the two readings apart.
    Joined(Box<str>),
}

/// Whether two tokens written with nothing between them still read as the two.
#[derive(Clone, Debug)]
pub(crate) struct Adjacent(pub(crate) Meeting);

impl Adjacent {
    /// The spelling of the two that reads as something else, where they
    /// fuse and a blank alone would tell the two readings apart.
    pub(crate) fn joined(&self) -> Option<&str> {
        todo!()
    }
}

impl TokClass {
    /// Whether a token of this class with one of `next` written against it
    /// reads back as the two. A name or a literal is tried in the
    /// spellings whose ends differ in kind.
    #[must_use]
    pub(crate) fn then(self, next: TokClass) -> Adjacent {
        todo!()
    }

    /// A spelling of the two classes, written with nothing between them,
    /// that does not read back as the two.
    fn fused(self, next: TokClass) -> Option<Box<str>> {
        todo!()
    }
}

/// A name or a literal as it read, or why its characters are no token.
type LexRead<T> = Result<T, &'static str>;

/// The ASCII spelling of an operator `text` starts with, and the error
/// that names the form the language writes for it.
fn ascii_spelling(text: &str) -> Option<(&'static str, &'static str)> {
    todo!()
}

/// The quoted name `text` starts with and the bytes it takes: to its
/// closing mark, or all of `text` where it has none.
fn quoted_name(text: &str) -> Option<(LexRead<Name>, usize)> {
    todo!()
}

/// The unit written against a number, where `text` is what follows the
/// number, and the bytes it takes. Word characters there are a unit or
/// make the number a bad token.
fn unit(text: &str) -> Option<(LexRead<Name>, usize)> {
    todo!()
}

/// A run of digits at the start of some text, and the bytes it takes.
type Run = (Result<Digits, OutOfRange>, usize);

/// The digits `text` starts with, where `_` may part two of them.
fn digits(text: &str) -> Option<Run> {
    todo!()
}

/// The exponent `text` starts with: `e`, a sign or none, and digits.
fn exponent(text: &str) -> Option<(Sign, Run)> {
    todo!()
}

pub(crate) fn offset(at: usize) -> u32 {
    todo!()
}

/// The place reached in one physical line of a file.
#[derive(Clone)]
struct Scan<'a> {
    file: FileId,
    text: &'a str,
    at: usize,
    end: usize,
}

impl<'a> Scan<'a> {
    /// What is left of the line.
    fn rest(&self) -> &'a str {
        todo!()
    }

    fn bump(&mut self, bytes: usize) {
        todo!()
    }

    fn span(&self, from: usize) -> Span {
        todo!()
    }

    /// The token from `from` to here: `kind`, or a bad one that says `why`.
    fn token(&self, from: usize, kind: LexRead<Tok>) -> Token {
        todo!()
    }

    /// The spaces the physical line is indented by, or `None` where it
    /// holds blanks only.
    fn spaces(&self) -> Option<usize> {
        todo!()
    }

    /// The physical line. One `inside` a bracket is indented by any number of
    /// spaces, since its indent carries no structure.
    fn line(mut self, inside: bool) -> LogicalLine {
        todo!()
    }

    /// Reads the token that starts with `first` and moves past it.
    fn read(&mut self, first: char) -> LexRead<Tok> {
        todo!()
    }

    fn quoted(&mut self) -> LexRead<Tok> {
        todo!()
    }

    fn number(&mut self, (whole, mut taken): Run) -> LexRead<Tok> {
        todo!()
    }
}
