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
        Reported::new(error_code!(ParseCode::Place), self.line.span(), why.into())
    }

    /// The class of the line's first token.
    fn first(&self) -> Option<Result<TokClass, &Reported>> {
        self.line.tokens().first().map(|tok| tok.kind().class())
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
        if self.0.last() != Some(&Trivia::Blank) {
            self.0.push(Trivia::Blank);
        }
        false
    }
}

impl lex::OnLexLine<LogicalLine> for Before<'_> {
    fn on_lex_line(&mut self, line: &LogicalLine) -> bool {
        let held = !line.tokens().is_empty();
        if !held {
            self.0.extend(line.comment().cloned().map(Trivia::Comment));
        }
        held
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
        loop {
            let line = self.lines.peek().copied()?;
            if line.visit(&mut Before(&mut self.before)) {
                return line.written();
            }
            self.lines.next();
        }
    }

    /// The lines from here that are deeper than `above`, each with the
    /// lines under it. `room` is how many more levels may stand under these.
    fn block(&mut self, above: Option<Depth>, room: u32) -> Vec<CursorRow<'t>> {
        let level = above.map_or(0, |above| above.levels().saturating_add(1));
        let mut rows = Vec::new();
        while let Some(line) = self.peek() {
            if above.is_some_and(|above| line.depth() <= above) {
                break;
            }
            self.lines.next();
            let mut row = CursorRow {
                before: mem::take(&mut self.before),
                line,
                under: Vec::new(),
                placed: Ok(()),
            };
            if let Some(Err(bad)) = row.first() {
                // A bad indent is the first token, and the line's one error.
                row.placed = Err(bad.clone());
            } else if line.depth().levels() != level {
                row.placed = Err(row.misplaced(if above.is_some() {
                    "a line is indented one level under the line it is under"
                } else {
                    "a line under no other has no indent"
                }));
            }
            if let Some(room) = room.checked_sub(1) {
                row.under = self.block(Some(line.depth()), room);
            } else {
                let mut deeper = false;
                while self.peek().is_some_and(|next| next.depth() > line.depth()) {
                    self.lines.next();
                    self.before.clear();
                    deeper = true;
                }
                if deeper && row.placed.is_ok() {
                    row.placed = Err(row.misplaced(TOO_FAR_UNDER));
                }
            }
            rows.push(row);
        }
        rows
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
        let first = shape.start(&mut { self.known }).first;
        matches!(self.row.first(), Some(Ok(class)) if first.has(class))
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
        self.toks.get(self.at)
    }

    /// The class of the next token. A bad token and the end of the line
    /// have none.
    #[must_use]
    pub(crate) fn peek(&self) -> Option<TokClass> {
        self.next().and_then(|tok| tok.kind().class().ok())
    }

    /// Whether the next token is of a class in `set`.
    #[must_use]
    pub(crate) fn at(&self, set: TokenSet) -> bool {
        self.peek().is_some_and(|class| set.has(class))
    }

    /// The tokens `shape` may start with.
    #[must_use]
    pub(crate) fn first<A: Shape>(&self, shape: &A) -> TokenSet {
        shape.start(&mut { self.known }).first
    }

    /// Whether the next token is one `shape` may start with.
    #[must_use]
    pub(crate) fn starts<A: Shape>(&self, shape: &A) -> bool {
        self.at(self.first(shape))
    }

    /// Takes the next token where it is of `class`.
    ///
    /// # Errors
    /// The next token is of another class, or the line has ended.
    pub(crate) fn take(&mut self, class: TokClass) -> Result<&'t Token, Reported> {
        match self.next() {
            Some(tok) if self.peek() == Some(class) => {
                self.at = self.at.saturating_add(1);
                Ok(tok)
            }
            Some(_) | None => Err(self.miss(TokenSet::of(class))),
        }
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
        match self.next().and_then(|tok| of(tok.kind())) {
            Some(value) => {
                self.at = self.at.saturating_add(1);
                Ok(value)
            }
            None => Err(self.miss(TokenSet::of(class))),
        }
    }

    /// The error of the next token, which is none of `expected`. A bad
    /// token is its own error.
    pub(crate) fn miss(&self, expected: TokenSet) -> Reported {
        let mut keyword = None;
        if let Some(tok) = self.next()
            && let Tok::Kw(word) = tok.kind()
            && expected.has(NameLex::CLASS)
        {
            keyword = word.into_str().parse::<Name>().ok();
        }
        self.refuse(
            "this does not read here",
            &expected.expected(),
            keyword.as_ref(),
        )
    }

    /// The error that says `text` of the next token, which is `keyword`
    /// where a name reads. A bad token is its own error.
    fn refuse(
        &self,
        text: &str,
        expected: &[crate::token::Expected],
        keyword: Option<&Name>,
    ) -> Reported {
        let Some(tok) = self.next() else {
            let what = "the line ends before it reads whole".into();
            return Reported::new(error_code!(ParseCode::Syntax), self.end, what);
        };
        if let Tok::Bad(why) = tok.kind() {
            return why.clone();
        }
        let comment = tok.kind().class().is_ok_and(TokClass::comment);
        let text = if comment { STRAY_COMMENT } else { text };
        let found = tok.kind().to_string();
        let what =
            crate::token::syntax_message(text, expected, Some(&found), hint(&found), keyword);
        Reported::new(error_code!(ParseCode::Syntax), tok.span(), what)
    }

    /// The error of the next token, which stands where the grammar takes
    /// none for the reason `why` gives.
    pub(crate) fn stop(&self, why: &str) -> Reported {
        self.refuse(why, &[], None)
    }

    /// The place of the next token, for the span of what is read from it.
    #[must_use]
    pub(crate) fn mark(&self) -> Mark {
        Mark(self.next().map_or(self.end, Token::span).start())
    }

    /// Where a node read from `mark` to the last token taken came from.
    #[must_use]
    pub(crate) fn since(&self, mark: Mark) -> Origin {
        let last = self.at.checked_sub(1).and_then(|at| self.toks.get(at));
        let end = last.map_or(mark.0, |tok| tok.span().end().max(mark.0));
        Origin::Read(Span::between(self.end.file(), mark.0, end))
    }

    /// The nodes being read into.
    pub(crate) fn store(&mut self) -> &mut S {
        self.store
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
        let before = self.room;
        self.step()?;
        let read = read(self);
        self.room = before;
        read
    }

    /// Counts one node deeper in the tree being read: an operator of a row
    /// or a postfix form, which a loop reads and a later stage descends.
    ///
    /// # Errors
    /// The line is nested more deeply than a line is read.
    pub(crate) fn step(&mut self) -> Result<(), Reported> {
        match self.room.deeper() {
            Some(room) => {
                self.room = room;
                Ok(())
            }
            None => Err(self.stop(TOO_DEEP)),
        }
    }

    /// Says that `name` is the name the line declares. The first one said
    /// stands.
    pub(crate) fn declare(&mut self, name: Id<Name>) {
        self.named.get_or_insert(name);
    }

    /// What is left of a head that did not read for the reason `why`.
    pub(crate) const fn failed(&self, why: Reported) -> FailedHead {
        FailedHead {
            why,
            name: self.named,
        }
    }

    /// Whether the line's tokens are all taken.
    ///
    /// # Errors
    /// A token is left.
    pub(crate) fn end(&self) -> Result<(), Reported> {
        match self.next() {
            Some(_) => Err(self.miss(TokenSet::EMPTY)),
            None => Ok(()),
        }
    }

    /// Passes the tokens that are left. A line whose reading stopped has
    /// its one error, and a bad token past it is not a second one.
    pub(crate) const fn skip_rest(&mut self) {
        self.at = self.toks.len();
    }

    /// Reads the lines under this one with `form`. They are read once: a
    /// second call gives none.
    pub(crate) fn under<C: ShapeRead<S>>(&mut self, form: &C) -> Vec<Line<C::Out>> {
        lines(form, mem::take(&mut self.under), self.store, self.known)
    }

    /// Whether `shape` may read no token.
    #[must_use]
    pub(crate) fn nullable<A: Shape>(&self, shape: &A) -> bool {
        shape.start(&mut { self.known }).nullable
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
        let known = self.known;
        let ends = |row: &CursorRow<'t>| ends(Under { row, known });
        let run = self.under.iter().take_while(|row| !ends(row)).count();
        let run = run.max(least.min(self.under.len()));
        let rest = self.under.split_off(run);
        let run = mem::replace(&mut self.under, rest);
        lines(form, run, self.store, self.known)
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
    let mut read = Vec::new();
    for row in rows {
        let at = row.line.span();
        let mut cur = Cursor {
            toks: row.line.tokens(),
            at: 0,
            end: Span::point(at.file(), at.end()),
            under: row.under,
            room: Room::LINE,
            named: None,
            store: &mut *store,
            known,
        };
        let is = row
            .placed
            .and_then(|()| form.read(&mut cur))
            .and_then(|is| cur.end().map(|()| is));
        cur.skip_rest();
        let stray = match &is {
            Ok(_) => cur.under.into_iter().next(),
            Err(_) => None,
        };
        read.push(Line {
            before: row.before,
            is: is.map_err(Unread::new),
            comment: row.line.comment().cloned(),
            at: Origin::Read(at),
        });
        if let Some(stray) = stray {
            let why = match stray.placed {
                Ok(()) => stray.misplaced("the line above takes no line under it"),
                Err(why) => why,
            };
            read.push(Line {
                before: stray.before,
                is: Err(Unread::new(why)),
                comment: stray.line.comment().cloned(),
                at: Origin::Read(stray.line.span()),
            });
        }
    }
    read
}

/// Reads the lines of `lexed` with `form` into `store`, and gives them
/// with the comments and blank lines after the last.
pub(crate) fn read<S, C: ShapeRead<S>>(
    form: &C,
    lexed: &Lexed,
    store: &mut S,
    known: Known<'_>,
) -> (Vec<Line<C::Out>>, Vec<Trivia>) {
    let mut rows = Rows {
        lines: lexed.lines().iter().peekable(),
        before: Vec::new(),
    };
    let top = rows.block(None, LINE_DEPTH);
    let lines = lines(form, top, store, known);
    let mut tail = rows.before;
    if tail.last() == Some(&Trivia::Blank) {
        tail.pop();
    }
    (lines, tail)
}

/// Reads the lines of `lexed` with `form` into a tree over a new store.
pub(crate) fn tree<S: Default, C: ShapeRead<S>>(
    form: &C,
    lexed: &Lexed,
    known: Known<'_>,
) -> FileTree<S, C::Out> {
    let mut store = S::default();
    let (lines, tail) = read(form, lexed, &mut store, known);
    FileTree {
        file: lexed.file(),
        store,
        lines,
        tail,
    }
}
