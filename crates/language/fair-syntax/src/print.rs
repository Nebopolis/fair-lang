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
        if self.class.word() && next.word() {
            return true;
        }
        let (was, is) = (self.class.role(), next.role());
        let empty = was == Role::OpenBrace && is == Role::CloseBrace;
        let sign = was == Role::Sign && !self.after_operand;
        let applies = was.ends_operand() && is.applies();
        !(is.tight_before() || was.tight_after() || empty || sign || applies)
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
        Last {
            class: self.class,
            after_operand: self.after_operand,
        }
    }

    /// Whether the token is of `class`.
    fn is(&self, class: TokClass) -> bool {
        self.class == class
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
        Lead {
            depth,
            closer: false,
            added: 0,
        }
    }

    /// The room a row on the line has to spare where one more pair of
    /// parentheses is added around it, so that a reader still has room at
    /// its deepest place.
    const fn need(self) -> u32 {
        self.added.saturating_add(1).saturating_mul(GROUP_DEPTH)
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
        let (pieces, rows, lists) = (&*open.pieces, &*open.rows, &*open.lists);
        let mut ends = Vec::with_capacity(pieces.len());
        let (mut brackets, mut closes) = (Vec::new(), vec![None; pieces.len()]);
        let mut notes = Vec::with_capacity(pieces.len().saturating_add(1));
        let (mut column, mut comments) = (0_usize, 0_usize);
        for (at, piece) in pieces.iter().enumerate() {
            notes.push(comments);
            if piece.class.comment() {
                comments = comments.saturating_add(1);
            } else {
                column = column
                    .saturating_add(usize::from(piece.apart))
                    .saturating_add(columns(&piece.spelling));
            }
            ends.push(column);
            let opened = (piece.class.end()).and_then(|end| end.nest(&mut brackets, at));
            if let Some(closed) = opened.and_then(|opened| closes.get_mut(opened)) {
                *closed = Some(at);
            }
        }
        notes.push(comments);
        Layout {
            pieces,
            rows,
            lists,
            ends,
            closes,
            notes,
        }
    }

    /// The columns the tokens from `from` up to `to` take on one physical
    /// line that starts with the first of them.
    fn width(&self, from: usize, to: usize) -> usize {
        let end = |at: usize| at.checked_sub(1).and_then(|last| self.ends.get(last));
        let (before, after) = (end(from).copied().unwrap_or(0), end(to).copied());
        let blank = self.pieces.get(from).is_some_and(|piece| piece.apart);
        after
            .unwrap_or(before)
            .saturating_sub(before)
            .saturating_sub(usize::from(blank))
    }

    /// Whether no comment stands among the tokens from `from` up to `to`.
    fn plain(&self, from: usize, to: usize) -> bool {
        self.notes.get(from) == self.notes.get(to)
    }

    /// Whether a blank stands between the token before `at` and one of
    /// `class` written at `at`.
    fn gap(&self, at: usize, class: TokClass) -> bool {
        let before = at.checked_sub(1).and_then(|last| self.pieces.get(last));
        before.is_some_and(|piece| piece.last().apart(class))
    }

    /// Whether a blank stands between an added `)` and the token `at`.
    fn after_close(&self, at: usize, to: usize) -> bool {
        let next = self.pieces.get(at).filter(|_| at < to);
        next.is_some_and(|piece| ADDED_CLOSE.apart(piece.class))
    }

    /// The columns a physical line takes that starts at `lead` and holds
    /// the tokens from `from` up to `to`.
    fn taken(&self, lead: Lead, from: usize, to: usize) -> usize {
        let closer = if lead.closer {
            1_usize.saturating_add(usize::from(self.after_close(from, to)))
        } else {
            0
        };
        indent(lead.depth)
            .saturating_add(closer)
            .saturating_add(self.width(from, to))
    }

    /// Whether the tokens from `from` up to `to` are one physical line
    /// that starts at `lead`: they fit the width and hold no comment.
    fn fits(&self, lead: Lead, from: usize, to: usize) -> bool {
        self.plain(from, to) && self.taken(lead, from, to) <= WIDTH
    }

    /// The bracket that closes the one the token `at` opens, where it
    /// closes before `to` and holds a token.
    fn group(&self, at: usize, to: usize) -> Option<usize> {
        let close = self.closes.get(at).copied().flatten()?;
        (close < to && close > at.saturating_add(1)).then_some(close)
    }

    /// The rows that start at the token `at` and end by `to`, outermost
    /// first, which may stand between added parentheses. One may where
    /// the parentheses read as a group: no operand ends before it, which
    /// they would be the arguments of, and no postfix form follows it,
    /// which would apply to them.
    fn rows_at(&self, at: usize, to: usize, need: u32) -> impl Iterator<Item = &'p Row> {
        let first = self.rows.partition_point(|row| row.from < at);
        let before = at.checked_sub(1).and_then(|last| self.pieces.get(last));
        let free = !before.is_some_and(|piece| piece.class.role().ends_operand());
        let rows = self.rows.get(first..).unwrap_or_default().iter();
        rows.take_while(move |row| row.from == at)
            .filter(move |row| {
                let after = self.pieces.get(row.to).map(|piece| piece.class.role());
                let applied = after.is_some_and(Role::postfix);
                let room = row.spare >= need;
                free && !applied && room && row.to <= to && !row.turns.is_empty()
            })
    }

    /// The row that is all the tokens from `from` up to `to`, but for a
    /// `,` that ends them.
    fn whole(&self, from: usize, to: usize) -> Option<&'p Row> {
        let comma = TokClass::sym(Punct::Comma);
        let last = to.checked_sub(1).and_then(|last| self.pieces.get(last));
        let end = if last.is_some_and(|piece| piece.is(comma)) {
            to.saturating_sub(1)
        } else {
            to
        };
        // A row that starts with the tokens and goes on past them is one
        // they are the first part of.
        let first = self.rows.partition_point(|row| row.from < from);
        let rows = self.rows.get(first..).unwrap_or_default().iter();
        let mut rows = rows.take_while(|row| row.from == from);
        rows.find(|row| row.to == end && !row.turns.is_empty())
    }

    /// Where each item between the tokens of `cut` ends. A bracket's
    /// items are those of the list that is all the tokens between its
    /// own, and a bracket around no list holds one item, as the
    /// parentheses added around a row do.
    fn item_ends(&self, cut: Cut) -> impl Iterator<Item = usize> + 'p {
        let first = self.lists.partition_point(|list| list.from < cut.head);
        let lists = self.lists.get(first..).unwrap_or_default().iter();
        let mut lists = lists.take_while(|list| list.from == cut.head);
        let list = lists.find(|list| list.to == cut.tail && !cut.added);
        let starts = list.map_or_default(|list| &*list.starts);
        starts.iter().copied().chain([cut.tail])
    }

    /// The next place at or after the token `at`, before `to`, where the
    /// line may break: the opening of a bracket or the `(` added before a
    /// row.
    fn reach(&self, at: usize, to: usize) -> Reach {
        for at in at..to {
            if self.pieces.get(at).is_none() {
                break;
            }
            if self.rows_at(at, to, 0).next().is_some() {
                let more = usize::from(self.gap(at, ADDED_OPEN)).saturating_add(1);
                return Reach { upto: at, more };
            } else if self.group(at, to).is_some() {
                let upto = at.saturating_add(1);
                return Reach { upto, more: 0 };
            }
        }
        Reach { upto: to, more: 0 }
    }

    /// Whether the line of the tokens from `from` up to `to`, which
    /// starts at `lead`, breaks at `cut`. A bracket that holds a comment
    /// does. Any other cut does where breaking is needed and gains a line
    /// that fits: its opening stands within the width, the tokens up to
    /// the next place the line may break pass the width where it is not
    /// broken, and they stay within it on the line its closing starts.
    fn cuts(&self, cut: Cut, lead: Lead, from: usize, to: usize) -> bool {
        if !cut.added && !self.plain(cut.head, cut.tail) {
            return true;
        }
        let (opening, after) = if cut.added {
            let gap = cut.head > from && self.gap(cut.head, ADDED_OPEN);
            (usize::from(gap).saturating_add(1), cut.tail)
        } else {
            (0, cut.tail.saturating_add(1))
        };
        let reach = self.reach(after, to);
        let closing = Lead {
            closer: cut.added,
            ..lead
        };
        let opens = self.taken(lead, from, cut.head).saturating_add(opening) <= WIDTH;
        let unbroken = self
            .taken(lead, from, reach.upto)
            .saturating_add(reach.more);
        let needed = unbroken > WIDTH || !self.plain(from, reach.upto);
        let broken = self.taken(closing, cut.tail, reach.upto);
        opens && needed && broken.saturating_add(reach.more) <= WIDTH
    }

    /// The first outermost bracket or row at which the physical line of
    /// the tokens from `from` up to `to` breaks, where the line starts at
    /// `lead`. A row that is not broken is looked into, and a bracket
    /// that is not broken is passed whole.
    fn broken(&self, lead: Lead, from: usize, to: usize) -> Option<Cut> {
        let mut at = from;
        while at < to {
            let rows = self.rows_at(at, to, lead.need()).map(|row| Cut {
                head: row.from,
                tail: row.to,
                added: true,
            });
            let close = self.group(at, to);
            let bracket = close.map(|close| Cut {
                head: at.saturating_add(1),
                tail: close,
                added: false,
            });
            let cut = rows
                .chain(bracket)
                .find(|cut| self.cuts(*cut, lead, from, to));
            if cut.is_some() {
                return cut;
            }
            at = close.unwrap_or(at).saturating_add(1);
        }
        None
    }

    /// Writes the tokens from `from` up to `to` on one physical line.
    fn flat(&self, from: usize, to: usize, out: &mut String) {
        let pieces = self.pieces.get(from..to).unwrap_or_default();
        for (at, piece) in pieces.iter().enumerate() {
            if at > 0 && piece.apart {
                out.push(' ');
            }
            out.push_str(&piece.spelling);
        }
    }

    /// Writes one item of a broken bracket, the tokens from `from` up to
    /// `to`, at `depth`: each comment before it on a line of its own, the
    /// item, and the comment that ends its line.
    fn item(&self, mut from: usize, mut to: usize, lead: Lead, out: &mut String) {
        let depth = lead.depth;
        while let Some(above) = self
            .pieces
            .get(from)
            .filter(|piece| piece.is(TokClass::open(OpenClass::ABOVE)))
        {
            (0..depth).for_each(|_| out.push_str(INDENT));
            out.push_str(&above.spelling);
            out.push('\n');
            from = from.saturating_add(1);
        }
        let last = to.checked_sub(1).and_then(|last| self.pieces.get(last));
        let beside = last.filter(|piece| to > from && piece.class.opens_beside());
        if beside.is_some() {
            to = to.saturating_sub(1);
        }
        self.lines(from, to, lead, true, out);
        if let Some(beside) = beside {
            out.push(' ');
            out.push_str(&beside.spelling);
        }
    }

    /// Writes the tokens from `from` up to `to` as the physical lines
    /// they take at `depth`, without the last line's end. `inside` says
    /// that a bracket is open around them, so a line may end among them.
    fn lines(&self, mut from: usize, to: usize, start: Lead, inside: bool, out: &mut String) {
        let (mut lead, depth) = (start, start.depth);
        let row = self.whole(from, to).filter(|_| inside);
        if let Some(row) = row.filter(|_| !self.fits(lead, from, to)) {
            // Each part of the row is a line, its operator first.
            let ends = row.turns.iter().copied().chain([to]);
            for end in ends.filter(|end| *end > row.from) {
                if from > row.from {
                    out.push('\n');
                }
                self.lines(from, end, start, true, out);
                from = end;
            }
            return;
        }
        loop {
            (0..depth).for_each(|_| out.push_str(INDENT));
            if lead.closer {
                out.push_str(Punct::RParen.into_str());
                if self.after_close(from, to) {
                    out.push(' ');
                }
            }
            if self.fits(lead, from, to) {
                self.flat(from, to, out);
                return;
            }
            let Some(cut) = self.broken(lead, from, to) else {
                self.flat(from, to, out);
                return;
            };
            self.flat(from, cut.head, out);
            if cut.added {
                if cut.head > from && self.gap(cut.head, ADDED_OPEN) {
                    out.push(' ');
                }
                out.push_str(Punct::LParen.into_str());
            }
            out.push('\n');
            let under = Lead {
                depth: depth.saturating_add(1),
                closer: false,
                added: start.added.saturating_add(u32::from(cut.added)),
            };
            let mut item = cut.head;
            for end in self.item_ends(cut) {
                self.item(item, end, under, out);
                out.push('\n');
                item = end;
            }
            from = cut.tail;
            lead.closer = cut.added;
        }
    }
}

/// The columns the indent of a line at `depth` takes.
fn indent(depth: u32) -> usize {
    usize::try_from(depth)
        .unwrap_or(usize::MAX)
        .saturating_mul(INDENT.len())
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
        Printer {
            store,
            text: Ok(String::new()),
            depth: 0,
            open: None,
            room: Room::LINE,
            low: Room::LINE,
            at: Span::point(file, 0),
            drop_comments,
        }
    }

    pub(crate) const fn new(store: &'s S, file: FileId) -> Printer<'s, S> {
        Self::with_comments(store, file, false)
    }

    pub(crate) const fn without_comments(store: &'s S, file: FileId) -> Printer<'s, S> {
        Self::with_comments(store, file, true)
    }

    /// Ends the text at a tree that is deeper than a file is read, so
    /// every text written reads back.
    fn too_deep(&mut self, why: &str) {
        self.fail(&Reported::new(
            error_code!(ParseCode::Syntax),
            self.at,
            why.into(),
        ));
    }

    /// Writes one rule deeper with `write`, as the reader reads one. The
    /// room `write` takes with [`Printer::step`] is given back when it ends.
    pub(crate) fn nested(&mut self, write: impl FnOnce(&mut Self)) {
        let before = self.room;
        if self.step() {
            write(self);
        }
        self.room = before;
    }

    /// Whether a row of `len` operators or postfix forms is one a line
    /// holds. Where it is not, the text has ended in an error.
    pub(crate) fn holds(&mut self, len: usize) -> bool {
        if u32::try_from(len).is_ok_and(|len| len <= RULE_DEPTH) {
            return true;
        }
        self.too_deep(TOO_DEEP);
        false
    }

    /// Counts one node deeper in the tree being written, as the reader
    /// counts an operator of a row or a postfix form. It says whether
    /// there was room: where there was none, the text has ended in an error.
    pub(crate) fn step(&mut self) -> bool {
        match self.room.deeper() {
            Some(room) => self.room = room,
            None => self.too_deep(TOO_DEEP),
        }
        self.low = self.low.least(self.room);
        self.text.is_ok()
    }

    /// The nodes the values being written name.
    #[must_use]
    pub(crate) const fn store(&self) -> &'s S {
        self.store
    }

    /// Writes one token of `class`, spelled `spelling`, with a blank
    /// before it where the two classes ask for one.
    pub(crate) fn put(&mut self, class: TokClass, spelling: impl fmt::Display) {
        if self.drop_comments && class.comment() {
            return;
        }
        let (Ok(_), Some(open)) = (&self.text, &mut self.open) else {
            return;
        };
        let ended = TokClass::sym(Punct::Comma);
        let beside = open.pieces.last().filter(|_| class == ended);
        if beside.is_some_and(|piece| piece.class.opens_beside()) {
            // The `,` that ends an item stands before the comment that
            // ends the item's line, as a file shows the two.
            let at = open.pieces.len().saturating_sub(1);
            let before = at.checked_sub(1).and_then(|last| open.pieces.get(last));
            let piece = Piece {
                class,
                spelling: spelling.to_string(),
                apart: before.is_some_and(|piece| piece.last().apart(class)),
                after_operand: before.is_some_and(|piece| piece.class.role().ends_operand()),
            };
            open.pieces.insert(at, piece);
            return;
        }
        let after_operand = open
            .last
            .is_some_and(|last| last.class.role().ends_operand());
        open.pieces.push(Piece {
            class,
            spelling: spelling.to_string(),
            apart: open.last.is_some_and(|last| last.apart(class)),
            after_operand,
        });
        open.last = Some(Last {
            class,
            after_operand,
        });
    }

    /// Writes with `write` a row of the line: a first part, and then a
    /// part from each [`Printer::turn`] `write` says. Where the line is
    /// too long the row stands a part to a line.
    pub(crate) fn row(&mut self, write: impl FnOnce(&mut Self)) {
        if let Some(open) = &mut self.open {
            let from = open.pieces.len();
            open.going.push(open.rows.len());
            open.rows.push(Row {
                from,
                to: from,
                turns: Vec::new(),
                spare: 0,
            });
        }
        let outer = self.low;
        self.low = self.room;
        write(self);
        if let Some(open) = &mut self.open {
            let row = open.going.pop().and_then(|at| open.rows.get_mut(at));
            if let Some(row) = row {
                row.to = open.pieces.len();
                row.spare = self.low.left();
            }
        }
        self.low = outer.least(self.low);
    }

    /// Says that the next token starts a part of the innermost row being
    /// written.
    pub(crate) fn turn(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let at = open.pieces.len();
        let row = open.going.last().and_then(|row| open.rows.get_mut(*row));
        if let Some(row) = row {
            row.turns.push(at);
        }
    }

    /// Writes with `write` a list of the line: a first item, and then an
    /// item from each [`Printer::item`] `write` says. Where the list is
    /// all that stands in a bracket and the bracket is broken, each item
    /// stands on a line.
    pub(crate) fn list(&mut self, write: impl FnOnce(&mut Self)) {
        if let Some(open) = &mut self.open {
            let from = open.pieces.len();
            open.listing.push(open.lists.len());
            open.lists.push(Items {
                from,
                to: from,
                starts: Vec::new(),
            });
        }
        write(self);
        if let Some(open) = &mut self.open {
            let list = open.listing.pop().and_then(|at| open.lists.get_mut(at));
            if let Some(list) = list {
                list.to = open.pieces.len();
            }
        }
    }

    /// Says that the next token starts an item of the innermost list
    /// being written.
    pub(crate) fn item(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let at = open.pieces.len();
        let list = open.listing.last().and_then(|at| open.lists.get_mut(*at));
        if let Some(list) = list {
            list.starts.push(at);
        }
    }

    /// Writes more of the line being written with `write`, which writes
    /// tokens only, and says whether the line still fits its width as one
    /// physical line. Where it does not, what `write` wrote is taken back.
    pub(crate) fn fitting(&mut self, write: impl FnOnce(&mut Self)) -> bool {
        let before = self.open.as_ref().map(|open| {
            (
                open.pieces.len(),
                open.rows.len(),
                open.lists.len(),
                open.last,
            )
        });
        let room = self.room;
        write(self);
        let (Some(open), Some((len, rows, lists, last))) = (&mut self.open, before) else {
            return true;
        };
        let lead = Lead::at(self.depth);
        let fits = Layout::of(open).fits(lead, 0, open.pieces.len());
        if !fits {
            open.pieces.truncate(len);
            open.rows.truncate(rows);
            open.lists.truncate(lists);
            open.last = last;
            self.room = room;
        }
        fits
    }

    /// Ends the text at a line or a head that did not read.
    pub(crate) fn fail(&mut self, why: &Reported) {
        if self.text.is_ok() {
            self.text = Err(why.clone());
        }
    }

    fn raw(&mut self, written: &str) {
        if let Ok(text) = &mut self.text {
            text.push_str(written);
        }
    }

    fn indent(&mut self) {
        for _ in 0..self.depth {
            self.raw(INDENT);
        }
    }

    fn comment(&mut self, comment: &str) {
        self.raw(COMMENT.encode_utf8(&mut [0; 4]));
        if !comment.is_empty() {
            self.raw(" ");
            self.raw(comment);
        }
    }

    /// Writes a line that is the comment `comment` and no more.
    pub(crate) fn heading(&mut self, comment: &str) {
        self.comment(comment);
        self.raw("\n");
    }

    /// Ends the line being written, with its comment.
    fn close(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        if let Ok(text) = &mut self.text {
            let layout = Layout::of(&open);
            layout.lines(0, open.pieces.len(), Lead::at(self.depth), false, text);
        }
        if let Some(comment) = &open.comment {
            self.raw(" ");
            self.comment(comment);
        }
        self.raw("\n");
    }

    fn trivia(&mut self, trivia: &[Trivia]) {
        if self.drop_comments {
            return;
        }
        for part in trivia {
            match part {
                Trivia::Blank => {}
                Trivia::Comment(comment) => {
                    self.indent();
                    self.comment(comment.text());
                }
            }
            self.raw("\n");
        }
    }

    /// Starts a fresh logical line at the current indent depth.
    fn start_line(&mut self, comment: Option<Box<str>>) {
        self.room = Room::LINE;
        self.open = Some(Open {
            last: None,
            pieces: Vec::new(),
            rows: Vec::new(),
            going: Vec::new(),
            lists: Vec::new(),
            listing: Vec::new(),
            comment,
        });
    }

    pub(crate) fn open_line(&mut self) {
        self.close();
        self.start_line(None);
    }

    /// Runs `write` one indent level deeper, closing any open line before and after.
    pub(crate) fn indented(&mut self, write: impl FnOnce(&mut Self)) {
        self.close();
        if self.depth >= LINE_DEPTH {
            self.too_deep(TOO_FAR_UNDER);
            return;
        }
        self.depth = self.depth.saturating_add(1);
        write(self);
        self.close();
        self.depth = self.depth.saturating_sub(1);
    }

    /// Writes one standalone value with `form` as a single logical line.
    pub(crate) fn one<C: Write<S>>(&mut self, form: &C, value: &C::Out) {
        self.open_line();
        form.write(value, self);
        self.close();
    }

    /// Writes each of `lines` with `form`, at the depth reached.
    pub(crate) fn lines<'l, C: Write<S>>(
        &mut self,
        form: &C,
        lines: impl IntoIterator<Item = &'l Line<C::Out>>,
    ) where
        C::Out: 'l,
    {
        let file = self.at.file();
        for line in lines {
            self.close();
            self.trivia(line.before());
            self.at = line.origin().span().unwrap_or(Span::point(file, 0));
            let comment = (!self.drop_comments)
                .then(|| line.comment().map(Comment::text).map(Into::into))
                .flatten();
            self.start_line(comment);
            match line.is() {
                Ok(read) => form.write(read, self),
                Err(unread) => self.fail(unread.why()),
            }
        }
        self.close();
    }

    /// Writes `lines` under the line being written.
    pub(crate) fn under<'l, C: Write<S>>(
        &mut self,
        form: &C,
        lines: impl IntoIterator<Item = &'l Line<C::Out>>,
    ) where
        C::Out: 'l,
    {
        self.close();
        let mut lines = lines.into_iter().peekable();
        if self.depth >= LINE_DEPTH && lines.peek().is_some() {
            self.too_deep(TOO_FAR_UNDER);
            return;
        }
        self.depth = self.depth.saturating_add(1);
        self.lines(form, lines);
        self.depth = self.depth.saturating_sub(1);
    }

    /// The text written, after `tail`.
    pub(crate) fn finish(mut self, tail: &[Trivia]) -> Result<String, Reported> {
        self.close();
        self.trivia(tail);
        self.text
    }
}
