//! The printer a shape writes through, the only writer of design text. A
//! shape gives it tokens, and it gives each line its indent, its blanks
//! and its comment. Where a blank stands between two tokens is one rule
//! over their classes, and where a line that is too long breaks is one
//! rule over its brackets, so a tree has one text.

use std::fmt;

use fair_base::{Is, facts};
use fair_lang_base::{FileId, Reported, Span, error_code};

use crate::ParseCode;

use crate::bound::{
    GROUP_DEPTH, INDENT, LINE_DEPTH, RULE_DEPTH, Room, TOO_DEEP, TOO_FAR_UNDER, WIDTH, columns,
};
use crate::lex::Comment;
use crate::shape::Write;
use crate::token::{COMMENT, OpenClass, Punct, TokClass};
use crate::tree::{Line, Trivia};

/// How a token of a class stands against the tokens beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
#[is(facts = RoleFacts)]
pub(crate) enum Role {
    /// A name or a literal, `true`, `false` and `none` too: an operand in
    /// itself.
    Operand,
    /// Any other keyword, or a mark with a blank on each side.
    Apart,
    /// `(` and `[`: against what follows, and against an operand before
    /// it, which it applies to.
    Open,
    /// `)` and `]`: against what is before it.
    Close,
    /// `{`: a blank inside, unless it holds nothing.
    OpenBrace,
    /// `}`.
    CloseBrace,
    /// `.`: against both sides.
    Join,
    /// `,` and `:`: against what is before it.
    After,
    /// `'`: against the operand before it.
    Suffix,
    /// `@` and `...`: against what follows.
    Before,
    /// `-`: against what follows where no operand stands before it.
    Sign,
    /// `?`: against an operand before it.
    Either,
}

/// What each role states.
#[facts(of = Role)]
pub(crate) trait RoleFacts: Is<Role> {
    /// Whether a token of the role ends an operand, so that a bracket
    /// after it applies to it and a `-` after it is between two operands.
    const ENDS_OPERAND: bool;
    /// Whether the token stands against any token before it.
    const TIGHT_BEFORE: bool;
    /// Whether the token stands against any token after it.
    const TIGHT_AFTER: bool;
    /// Whether the token stands against an operand before it.
    const APPLIES: bool;
    /// Whether the token starts a postfix form of the operand before it.
    const POSTFIX: bool;
}

/// The facts of each role, one row each: whether it ends an operand,
/// stands against the token before it, against the token after it,
/// against an operand before it, and starts a postfix form.
macro_rules! role_facts {
    ($( $role:ident: $ends:literal, $before:literal, $after:literal, $applies:literal,
        $postfix:literal; )*) => {$(
        impl RoleFacts for role::$role {
            const ENDS_OPERAND: bool = $ends;
            const TIGHT_BEFORE: bool = $before;
            const TIGHT_AFTER: bool = $after;
            const APPLIES: bool = $applies;
            const POSTFIX: bool = $postfix;
        }
    )*};
}

role_facts! {
    Operand: true, false, false, false, false;
    Apart: false, false, false, false, false;
    Open: false, false, true, true, true;
    Close: true, true, false, false, false;
    OpenBrace: false, false, false, false, true;
    CloseBrace: true, false, false, false, false;
    Join: false, true, true, false, true;
    After: false, true, false, false, false;
    Suffix: true, true, false, false, true;
    Before: false, false, true, false, false;
    Sign: false, false, false, false, false;
    Either: true, false, false, true, true;
}

/// The last token written on a line.
#[derive(Clone, Copy)]
struct Last {
    class: TokClass,
    /// Whether an operand ended just before it.
    after_operand: bool,
}

impl Last {
    /// Whether a blank stands between this token and one of `next`.
    fn apart(self, next: TokClass) -> bool {
        todo!()
    }
}

/// A token of the line being written.
struct Piece {
    class: TokClass,
    spelling: String,
    /// Whether a blank stands before it where it does not start a
    /// physical line.
    apart: bool,
    /// Whether an operand ended just before it.
    after_operand: bool,
}

impl Piece {
    /// The token as the last one written before another.
    const fn last(&self) -> Last {
        todo!()
    }

    /// Whether the token is of `class`.
    fn is(&self, class: TokClass) -> bool {
        todo!()
    }
}

/// A row of the line being written: the tokens from `from` up to `to`,
/// whose parts after the first each start at one of `turns`.
struct Row {
    from: usize,
    to: usize,
    turns: Vec<usize>,
    /// How much deeper the line may nest at the deepest place in the row,
    /// which is the room a reader has left there.
    spare: u32,
}

/// A list of the line being written, as its grammar wrote it: the tokens
/// from `from` up to `to`, whose items after the first each start at one
/// of `starts`, after the mark that ends the item before.
struct Items {
    from: usize,
    to: usize,
    starts: Vec<usize>,
}

/// The logical line being written. Its tokens are kept until it ends,
/// since where it breaks shows only by its whole length.
struct Open {
    last: Option<Last>,
    pieces: Vec<Piece>,
    /// The rows, in the order they start, one before a row inside it.
    rows: Vec<Row>,
    /// The rows being written, outermost first, each by its place in
    /// `rows`.
    going: Vec<usize>,
    /// The lists, in the order they start, one before a list inside it.
    lists: Vec<Items>,
    /// The lists being written, outermost first, each by its place in
    /// `lists`.
    listing: Vec<usize>,
    /// The comment that ends the line.
    comment: Option<Box<str>>,
}

/// The `(` the printer adds before a row it breaks.
const ADDED_OPEN: TokClass = TokClass::sym(Punct::LParen);

/// The `)` the printer adds after a row it breaks.
const ADDED_CLOSE: Last = Last {
    class: TokClass::sym(Punct::RParen),
    after_operand: true,
};

/// Where a physical line starts: its indent, and whether the `)` the
/// printer adds after a row stands first on it.
#[derive(Clone, Copy)]
struct Lead {
    depth: u32,
    closer: bool,
    /// How many of the parentheses the printer adds are open around the
    /// line.
    added: u32,
}

impl Lead {
    /// The start of a line at `depth` that no added parenthesis is open
    /// around.
    const fn at(depth: u32) -> Lead {
        todo!()
    }

    /// The room a row on the line has to spare where one more pair of
    /// parentheses is added around it, so that a reader still has room at
    /// its deepest place.
    const fn need(self) -> u32 {
        todo!()
    }
}

/// A place a line breaks. The tokens up to `head` end the line, the
/// tokens from `head` up to `tail` stand under it one level deeper, and
/// the line goes on from `tail`. A bracket of the line's own is cut after
/// its opening token and before its closing one. A row is cut around
/// itself, with a `(` and a `)` that are `added`.
#[derive(Clone, Copy)]
struct Cut {
    head: usize,
    tail: usize,
    added: bool,
}

/// The next place at or after a token where a line may break: the tokens
/// up to `upto` stand on the line before the break, and `more` columns
/// after them.
struct Reach {
    upto: usize,
    more: usize,
}

/// How the tokens of one logical line stand on physical lines. A line
/// that fits the width is one physical line. A longer one breaks at the
/// first outermost bracket or row [`Layout::broken`] names. A bracket's
/// opening token ends its line, each item of the list its grammar wrote
/// between its tokens stands on a line one level deeper with its comma,
/// and the closing token starts a line at the depth the bracket opened
/// at, with what follows it. A bracket around no list holds one item. A
/// row breaks the
/// same way between a `(` and a `)` the printer adds, which a reader
/// drops, and a row that is a whole item of a broken bracket stands a
/// part to a line with no more brackets. A bracket that holds a comment
/// is always broken. Each of those lines breaks again by the same rules,
/// and a line none of them breaks ends inside its prose literal at a
/// blank. So a tree has one layout.
struct Layout<'p> {
    pieces: &'p [Piece],
    rows: &'p [Row],
    lists: &'p [Items],
    /// The column each token ends at where the whole line is written as
    /// one physical line with no indent. A comment takes no column.
    ends: Vec<usize>,
    /// The token that closes the bracket each token opens.
    closes: Vec<Option<usize>>,
    /// How many comments stand before each token, and before the end.
    notes: Vec<usize>,
}

impl<'p> Layout<'p> {
    fn of(open: &'p Open) -> Layout<'p> {
        todo!()
    }

    /// The columns the tokens from `from` up to `to` take on one physical
    /// line that starts with the first of them.
    fn width(&self, from: usize, to: usize) -> usize {
        todo!()
    }

    /// Whether no comment stands among the tokens from `from` up to `to`.
    fn plain(&self, from: usize, to: usize) -> bool {
        todo!()
    }

    /// Whether a blank stands between the token before `at` and one of
    /// `class` written at `at`.
    fn gap(&self, at: usize, class: TokClass) -> bool {
        todo!()
    }

    /// Whether a blank stands between an added `)` and the token `at`.
    fn after_close(&self, at: usize, to: usize) -> bool {
        todo!()
    }

    /// The columns a physical line takes that starts at `lead` and holds
    /// the tokens from `from` up to `to`.
    fn taken(&self, lead: Lead, from: usize, to: usize) -> usize {
        todo!()
    }

    /// Whether the tokens from `from` up to `to` are one physical line
    /// that starts at `lead`: they fit the width and hold no comment.
    fn fits(&self, lead: Lead, from: usize, to: usize) -> bool {
        todo!()
    }

    /// The bracket that closes the one the token `at` opens, where it
    /// closes before `to` and holds a token.
    fn group(&self, at: usize, to: usize) -> Option<usize> {
        todo!()
    }

    /// The rows that start at the token `at` and end by `to`, outermost
    /// first, which may stand between added parentheses. One may where
    /// the parentheses read as a group: no operand ends before it, which
    /// they would be the arguments of, and no postfix form follows it,
    /// which would apply to them.
    fn rows_at(&self, at: usize, to: usize, need: u32) -> impl Iterator<Item = &'p Row> {
        todo!()
    }

    /// The row that is all the tokens from `from` up to `to`, but for a
    /// `,` that ends them.
    fn whole(&self, from: usize, to: usize) -> Option<&'p Row> {
        todo!()
    }

    /// Where each item between the tokens of `cut` ends. A bracket's
    /// items are those of the list that is all the tokens between its
    /// own, and a bracket around no list holds one item, as the
    /// parentheses added around a row do.
    fn item_ends(&self, cut: Cut) -> impl Iterator<Item = usize> + 'p {
        todo!()
    }

    /// The next place at or after the token `at`, before `to`, where the
    /// line may break: the opening of a bracket or the `(` added before a
    /// row.
    fn reach(&self, at: usize, to: usize) -> Reach {
        todo!()
    }

    /// Whether the line of the tokens from `from` up to `to`, which
    /// starts at `lead`, breaks at `cut`. A bracket that holds a comment
    /// does. Any other cut does where breaking is needed and gains a line
    /// that fits: its opening stands within the width, the tokens up to
    /// the next place the line may break pass the width where it is not
    /// broken, and they stay within it on the line its closing starts.
    fn cuts(&self, cut: Cut, lead: Lead, from: usize, to: usize) -> bool {
        todo!()
    }

    /// The first outermost bracket or row at which the physical line of
    /// the tokens from `from` up to `to` breaks, where the line starts at
    /// `lead`. A row that is not broken is looked into, and a bracket
    /// that is not broken is passed whole.
    fn broken(&self, lead: Lead, from: usize, to: usize) -> Option<Cut> {
        todo!()
    }

    /// Writes the tokens from `from` up to `to` on one physical line.
    fn flat(&self, from: usize, to: usize, out: &mut String) {
        todo!()
    }

    /// Writes one item of a broken bracket, the tokens from `from` up to
    /// `to`, at `depth`: each comment before it on a line of its own, the
    /// item, and the comment that ends its line.
    fn item(&self, mut from: usize, mut to: usize, lead: Lead, out: &mut String) {
        todo!()
    }

    /// Writes the tokens from `from` up to `to` as the physical lines
    /// they take at `depth`, without the last line's end. `inside` says
    /// that a bracket is open around them, so a line may end among them.
    fn lines(&self, mut from: usize, to: usize, start: Lead, inside: bool, out: &mut String) {
        todo!()
    }
}

/// The columns the indent of a line at `depth` takes.
fn indent(depth: u32) -> usize {
    todo!()
}

/// The text of a file as it is written, a token at a time. A tree with a
/// line that did not read has no text: the first such line's error stands
/// in the text's place.
pub(crate) struct Printer<'s, S> {
    store: &'s S,
    text: Result<String, Reported>,
    depth: u32,
    open: Option<Open>,
    room: Room,
    /// The least room there was since the innermost row being written
    /// began.
    low: Room,
    /// Where the line being written came from, or the start of the file
    /// for a line made without text.
    at: Span,
    /// When true, omits `#` comments (trivia, line comments, and inline bracket comments).
    drop_comments: bool,
}

impl<'s, S> Printer<'s, S> {
    const fn with_comments(store: &'s S, file: FileId, drop_comments: bool) -> Printer<'s, S> {
        todo!()
    }

    pub(crate) const fn new(store: &'s S, file: FileId) -> Printer<'s, S> {
        todo!()
    }

    pub(crate) const fn without_comments(store: &'s S, file: FileId) -> Printer<'s, S> {
        todo!()
    }

    /// Ends the text at a tree that is deeper than a file is read, so
    /// every text written reads back.
    fn too_deep(&mut self, why: &str) {
        todo!()
    }

    /// Writes one rule deeper with `write`, as the reader reads one. The
    /// room `write` takes with [`Printer::step`] is given back when it ends.
    pub(crate) fn nested(&mut self, write: impl FnOnce(&mut Self)) {
        todo!()
    }

    /// Whether a row of `len` operators or postfix forms is one a line
    /// holds. Where it is not, the text has ended in an error.
    pub(crate) fn holds(&mut self, len: usize) -> bool {
        todo!()
    }

    /// Counts one node deeper in the tree being written, as the reader
    /// counts an operator of a row or a postfix form. It says whether
    /// there was room: where there was none, the text has ended in an error.
    pub(crate) fn step(&mut self) -> bool {
        todo!()
    }

    /// The nodes the values being written name.
    #[must_use]
    pub(crate) const fn store(&self) -> &'s S {
        todo!()
    }

    /// Writes one token of `class`, spelled `spelling`, with a blank
    /// before it where the two classes ask for one.
    pub(crate) fn put(&mut self, class: TokClass, spelling: impl fmt::Display) {
        todo!()
    }

    /// Writes with `write` a row of the line: a first part, and then a
    /// part from each [`Printer::turn`] `write` says. Where the line is
    /// too long the row stands a part to a line.
    pub(crate) fn row(&mut self, write: impl FnOnce(&mut Self)) {
        todo!()
    }

    /// Says that the next token starts a part of the innermost row being
    /// written.
    pub(crate) fn turn(&mut self) {
        todo!()
    }

    /// Writes with `write` a list of the line: a first item, and then an
    /// item from each [`Printer::item`] `write` says. Where the list is
    /// all that stands in a bracket and the bracket is broken, each item
    /// stands on a line.
    pub(crate) fn list(&mut self, write: impl FnOnce(&mut Self)) {
        todo!()
    }

    /// Says that the next token starts an item of the innermost list
    /// being written.
    pub(crate) fn item(&mut self) {
        todo!()
    }

    /// Writes more of the line being written with `write`, which writes
    /// tokens only, and says whether the line still fits its width as one
    /// physical line. Where it does not, what `write` wrote is taken back.
    pub(crate) fn fitting(&mut self, write: impl FnOnce(&mut Self)) -> bool {
        todo!()
    }

    /// Ends the text at a line or a head that did not read.
    pub(crate) fn fail(&mut self, why: &Reported) {
        todo!()
    }

    fn raw(&mut self, written: &str) {
        todo!()
    }

    fn indent(&mut self) {
        todo!()
    }

    fn comment(&mut self, comment: &str) {
        todo!()
    }

    /// Writes a line that is the comment `comment` and no more.
    pub(crate) fn heading(&mut self, comment: &str) {
        todo!()
    }

    /// Ends the line being written, with its comment.
    fn close(&mut self) {
        todo!()
    }

    fn trivia(&mut self, trivia: &[Trivia]) {
        todo!()
    }

    /// Starts a fresh logical line at the current indent depth.
    fn start_line(&mut self, comment: Option<Box<str>>) {
        todo!()
    }

    pub(crate) fn open_line(&mut self) {
        todo!()
    }

    /// Runs `write` one indent level deeper, closing any open line before and after.
    pub(crate) fn indented(&mut self, write: impl FnOnce(&mut Self)) {
        todo!()
    }

    /// Writes one standalone value with `form` as a single logical line.
    pub(crate) fn one<C: Write<S>>(&mut self, form: &C, value: &C::Out) {
        todo!()
    }

    /// Writes each of `lines` with `form`, at the depth reached.
    pub(crate) fn lines<'l, C: Write<S>>(
        &mut self,
        form: &C,
        lines: impl IntoIterator<Item = &'l Line<C::Out>>,
    ) where
        C::Out: 'l,
    {
        todo!()
    }

    /// Writes `lines` under the line being written.
    pub(crate) fn under<'l, C: Write<S>>(
        &mut self,
        form: &C,
        lines: impl IntoIterator<Item = &'l Line<C::Out>>,
    ) where
        C::Out: 'l,
    {
        todo!()
    }

    /// The text written, after `tail`.
    pub(crate) fn finish(mut self, tail: &[Trivia]) -> Result<String, Reported> {
        todo!()
    }
}
