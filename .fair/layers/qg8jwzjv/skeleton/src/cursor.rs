//! The cursor a shape reads through, and the reading of a file's lines.
//! The lines are put under one another by their depths before any token is
//! read, so a line that does not read cannot change how another reads.
//! Within a line the cursor moves forward only and shows one token ahead.
//! Nothing recovers inside a line: the first token that does not fit ends
//! the reading of the line, which keeps the one error. A line that no form
//! read stands for the lines under it, and the first line under a form
//! that takes none stands for those after it, so one fault is one error.

use std::iter::Peekable;
use std::mem;

use fair_base::Name;
use fair_lang_base::{Id, Reported, Span, error_code};

use crate::ParseCode;

use crate::bound::{LINE_DEPTH, Room, TOO_DEEP, TOO_FAR_UNDER};
use crate::lex::{self, Depth, Lexed, LogicalLine};
use crate::rules::Known;
use crate::shape::{Lexeme as _, NameLex, Shape, ShapeRead};
use crate::token::{Tok, TokClass, Token, TokenSet, hint};
use crate::tree::{FailedHead, FileTree, Line, Origin, Trivia, Unread};

/// What a comment inside a bracket is told where no item holds it.
const STRAY_COMMENT: &str = "a comment has no place here: inside a bracket one stands on a line \
                             of its own before a field or an item of a value, or ends the line \
                             of one";

/// A line that holds tokens, with the comments and blank lines before it
/// and the lines under it.
struct CursorRow<'t> {
    before: Vec<Trivia>,
    line: &'t LogicalLine,
    under: Vec<CursorRow<'t>>,
    /// The error of a line that does not stand where a line is read.
    placed: Result<(), Reported>,
}

impl CursorRow<'_> {
    fn misplaced(&self, why: &str) -> Reported {
        todo!()
    }

    /// The class of the line's first token.
    fn first(&self) -> Option<Result<TokClass, &Reported>> {
        todo!()
    }
}

/// What stands before the next line that holds tokens, as each line met
/// adds to it. It answers whether the line holds tokens, so it is that
/// next line.
struct Before<'b>(&'b mut Vec<Trivia>);

impl lex::LexLineReading for Before<'_> {
    type Out = bool;
}

impl lex::OnLexLine<Span> for Before<'_> {
    fn on_lex_line(&mut self, _: &Span) -> bool {
        todo!()
    }
}

impl lex::OnLexLine<LogicalLine> for Before<'_> {
    fn on_lex_line(&mut self, line: &LogicalLine) -> bool {
        todo!()
    }
}

/// The lines of a file as they are put under one another.
struct Rows<'t, I: Iterator<Item = &'t lex::LexLine>> {
    lines: Peekable<I>,
    /// What stands before the next line that holds tokens.
    before: Vec<Trivia>,
}

impl<'t, I: Iterator<Item = &'t lex::LexLine>> Rows<'t, I> {
    /// The next line that holds tokens. The blank lines and comments
    /// before it are kept for it.
    fn peek(&mut self) -> Option<&'t LogicalLine> {
        todo!()
    }

    /// The lines from here that are deeper than `above`, each with the
    /// lines under it. `room` is how many more levels may stand under these.
    fn block(&mut self, above: Option<Depth>, room: u32) -> Vec<CursorRow<'t>> {
        todo!()
    }
}

/// A line under the one being read, before it is read.
#[derive(Clone, Copy)]
pub(crate) struct Under<'r, 't> {
    row: &'r CursorRow<'t>,
    known: Known<'t>,
}

impl Under<'_, '_> {
    /// Whether the line's first token is one `shape` may start with.
    pub(crate) fn starts<A: Shape>(self, shape: &A) -> bool {
        todo!()
    }
}

/// A place in a line that a span runs from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark(u32);

/// The place reached in the tokens of one line. It moves forward only: no
/// method gives a token back, so a shape cannot try one reading and then
/// another.
pub(crate) struct Cursor<'t, S> {
    toks: &'t [Token],
    at: usize,
    /// The empty span at the end of the line.
    end: Span,
    under: Vec<CursorRow<'t>>,
    room: Room,
    /// The name the line declares, once it is read.
    named: Option<Id<Name>>,
    store: &'t mut S,
    known: Known<'t>,
}

impl<'t, S> Cursor<'t, S> {
    fn next(&self) -> Option<&'t Token> {
        todo!()
    }

    /// The class of the next token. A bad token and the end of the line
    /// have none.
    #[must_use]
    pub(crate) fn peek(&self) -> Option<TokClass> {
        todo!()
    }

    /// Whether the next token is of a class in `set`.
    #[must_use]
    pub(crate) fn at(&self, set: TokenSet) -> bool {
        todo!()
    }

    /// The tokens `shape` may start with.
    #[must_use]
    pub(crate) fn first<A: Shape>(&self, shape: &A) -> TokenSet {
        todo!()
    }

    /// Whether the next token is one `shape` may start with.
    #[must_use]
    pub(crate) fn starts<A: Shape>(&self, shape: &A) -> bool {
        todo!()
    }

    /// Takes the next token where it is of `class`.
    ///
    /// # Errors
    /// The next token is of another class, or the line has ended.
    pub(crate) fn take(&mut self, class: TokClass) -> Result<&'t Token, Reported> {
        todo!()
    }

    /// Takes the next token where it is of `class`, as the value `of`
    /// reads from a token of that class.
    ///
    /// # Errors
    /// The next token is of another class, or the line has ended.
    pub(crate) fn take_as<V>(
        &mut self,
        class: TokClass,
        of: impl Fn(&'t Tok) -> Option<V>,
    ) -> Result<V, Reported> {
        todo!()
    }

    /// The error of the next token, which is none of `expected`. A bad
    /// token is its own error.
    pub(crate) fn miss(&self, expected: TokenSet) -> Reported {
        todo!()
    }

    /// The error that says `text` of the next token, which is `keyword`
    /// where a name reads. A bad token is its own error.
    fn refuse(
        &self,
        text: &str,
        expected: &[crate::token::Expected],
        keyword: Option<&Name>,
    ) -> Reported {
        todo!()
    }

    /// The error of the next token, which stands where the grammar takes
    /// none for the reason `why` gives.
    pub(crate) fn stop(&self, why: &str) -> Reported {
        todo!()
    }

    /// The place of the next token, for the span of what is read from it.
    #[must_use]
    pub(crate) fn mark(&self) -> Mark {
        todo!()
    }

    /// Where a node read from `mark` to the last token taken came from.
    #[must_use]
    pub(crate) fn since(&self, mark: Mark) -> Origin {
        todo!()
    }

    /// The nodes being read into.
    pub(crate) fn store(&mut self) -> &mut S {
        todo!()
    }

    /// Reads one rule deeper with `read`. The room `read` takes with
    /// [`Cursor::step`] is given back when it ends.
    ///
    /// # Errors
    /// The line is nested more deeply than a line is read, or `read` fails.
    pub(crate) fn nested<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, Reported>,
    ) -> Result<T, Reported> {
        todo!()
    }

    /// Counts one node deeper in the tree being read: an operator of a row
    /// or a postfix form, which a loop reads and a later stage descends.
    ///
    /// # Errors
    /// The line is nested more deeply than a line is read.
    pub(crate) fn step(&mut self) -> Result<(), Reported> {
        todo!()
    }

    /// Says that `name` is the name the line declares. The first one said
    /// stands.
    pub(crate) fn declare(&mut self, name: Id<Name>) {
        todo!()
    }

    /// What is left of a head that did not read for the reason `why`.
    pub(crate) const fn failed(&self, why: Reported) -> FailedHead {
        todo!()
    }

    /// Whether the line's tokens are all taken.
    ///
    /// # Errors
    /// A token is left.
    pub(crate) fn end(&self) -> Result<(), Reported> {
        todo!()
    }

    /// Passes the tokens that are left. A line whose reading stopped has
    /// its one error, and a bad token past it is not a second one.
    pub(crate) const fn skip_rest(&mut self) {
        todo!()
    }

    /// Reads the lines under this one with `form`. They are read once: a
    /// second call gives none.
    pub(crate) fn under<C: ShapeRead<S>>(&mut self, form: &C) -> Vec<Line<C::Out>> {
        todo!()
    }

    /// Whether `shape` may read no token.
    #[must_use]
    pub(crate) fn nullable<A: Shape>(&self, shape: &A) -> bool {
        todo!()
    }

    /// Reads with `form` the lines under this one, from the first, up to
    /// the first that `ends` holds of, and the first `least` of them
    /// whatever they are. The lines after those stay for the part of the
    /// form that reads the rest.
    pub(crate) fn under_until<C: ShapeRead<S>>(
        &mut self,
        form: &C,
        least: usize,
        ends: impl Fn(Under<'_, 't>) -> bool,
    ) -> Vec<Line<C::Out>> {
        todo!()
    }
}

/// Reads each of `rows` with `form`. A row is read whole, its tokens to
/// the end, or it is unread and holds why. Where a row's form took no line
/// under it and one stands there, the first such line follows the row as
/// an unread line.
fn lines<S, C: ShapeRead<S>>(
    form: &C,
    rows: Vec<CursorRow<'_>>,
    store: &mut S,
    known: Known<'_>,
) -> Vec<Line<C::Out>> {
    todo!()
}

/// Reads the lines of `lexed` with `form` into `store`, and gives them
/// with the comments and blank lines after the last.
pub(crate) fn read<S, C: ShapeRead<S>>(
    form: &C,
    lexed: &Lexed,
    store: &mut S,
    known: Known<'_>,
) -> (Vec<Line<C::Out>>, Vec<Trivia>) {
    todo!()
}

/// Reads the lines of `lexed` with `form` into a tree over a new store.
pub(crate) fn tree<S: Default, C: ShapeRead<S>>(
    form: &C,
    lexed: &Lexed,
    known: Known<'_>,
) -> FileTree<S, C::Out> {
    todo!()
}
