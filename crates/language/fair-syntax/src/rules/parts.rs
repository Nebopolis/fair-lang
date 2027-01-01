//! Which part of the grammar reads each piece of a text, so that a test can
//! change a text one part at a time and say which parts no text has.

use std::collections::BTreeMap;
use std::ptr;

use fair_lang_base::{FileId, Span};

use super::{Entry, Gram, Grammar, GrammarRule, Part};
use crate::lex::{LexLine, Lexed, LogicalLine};
use crate::token::{Class, FixedSpelling, Tok, TokClass, Token};

/// What may stand in the place of a piece of a text, by the grammar alone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Instead {
    /// Nothing: the piece may be left out.
    Nothing,
    /// One of these words and marks.
    One(Vec<&'static str>),
    /// Another name.
    Name,
    /// Another number.
    Number,
    /// Another number of a unit.
    Quantity,
    /// Another text.
    Text,
    /// Its two parts, each at these bytes, in the other order.
    Turned(Span, Span),
}

/// A piece of a text with the part of the grammar that reads it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PieceRead {
    /// The part that reads it and the parts around that one, outermost
    /// first, each by its place in [`GrammarParts::said`].
    pub parts: Vec<usize>,
    /// The bytes of the piece.
    pub at: Span,
    /// What may stand there.
    pub instead: Instead,
}

/// Where a part stands among the parts a text may have.
#[derive(Clone, Copy)]
struct Places {
    /// The part.
    first: usize,
    /// The part again, after another of it, where it may be repeated.
    again: usize,
}

/// The parts of a grammar that a text may have or not: each name and
/// literal, each word or mark that another may stand for, each part that may
/// be left out, each second one of a part that may be repeated, and each
/// place that reads another rule.
pub(crate) struct GrammarParts<'g, E> {
    grammar: &'g Grammar<E>,
    /// The places of each part, by where its description is held.
    places: BTreeMap<usize, Places>,
    said: Vec<String>,
}

/// The place of a top line of a file, and of one after another.
const TOP: Places = Places { first: 0, again: 1 };

impl<'g, E: Entry> GrammarParts<'g, E> {
    pub(crate) fn of(grammar: &'g Grammar<E>) -> GrammarParts<'g, E> {
        let mut parts = GrammarParts {
            grammar,
            places: BTreeMap::new(),
            said: vec![
                format!("file: {}", E::NAME),
                format!("file: {} again", E::NAME),
            ],
        };
        for (rule, part) in &grammar.rules {
            let mut after = None;
            parts.list(rule, part, &mut after, false);
        }
        parts
    }

    /// Each part, as the rule it is in, the grammar's text of it and the last
    /// word or mark of the rule before it.
    pub(crate) fn said(self) -> Vec<String> {
        self.said
    }

    /// Lists `part` of `rule` and those in it. `after` is the last word or
    /// mark of the rule before it, and `is_choice` says whether another word
    /// or mark may stand for it.
    fn list(&mut self, rule: &str, part: &'g Part, after: &mut Option<TokClass>, is_choice: bool) {
        let (stands, repeats) = match &part.gram {
            Gram::Tok(class) => (is_choice || is_open(*class), false),
            // A comment says nothing of the design.
            Gram::Opt(inner) | Gram::Rep(inner) if matches!(inner.gram, Gram::Tok(class) if class.comment()) => {
                (false, false)
            }
            Gram::Rule(_) | Gram::Opt(_) => (true, false),
            Gram::Rep(_) | Gram::List { .. } | Gram::Block { .. } | Gram::Fork { .. } => {
                (true, true)
            }
            Gram::Seq(..) | Gram::Choice(_) => (false, false),
        };
        if stands {
            let mut said = format!("{rule}: {}", self.grammar.show(part));
            if let Some(after) = after {
                said = format!("{said} after {after}");
            }
            let first = self.said.len();
            self.said.push(said.clone());
            let again = self.said.len();
            if repeats {
                self.said.push(format!("{said} again"));
            }
            self.places.insert(held(part), Places { first, again });
        }
        match &part.gram {
            Gram::Tok(class) => {
                if !is_open(*class) {
                    *after = Some(*class);
                }
            }
            Gram::Rule(_) => {}
            Gram::Seq(one, other) => {
                self.list(rule, one, after, false);
                self.list(rule, other, after, false);
            }
            Gram::Choice(arms) => {
                let before = *after;
                let words = arms.iter().filter(|arm| fixed(arm).is_some()).count();
                for arm in arms {
                    *after = before;
                    self.list(rule, arm, after, words > 1 && fixed(arm).is_some());
                }
            }
            Gram::Opt(inner) | Gram::Rep(inner) => self.list(rule, inner, after, false),
            Gram::List { item, sep: _, end } => {
                self.list(rule, item, after, false);
                if let Some(end) = end {
                    self.list(rule, end, after, false);
                }
            }
            Gram::Block { head, under } => {
                self.list(rule, head, after, false);
                *after = None;
                self.list(rule, under, after, false);
            }
            Gram::Fork {
                head,
                tail,
                case,
                rest,
            } => {
                self.list(rule, head, after, false);
                self.list(rule, tail, after, false);
                *after = None;
                self.list(rule, case, after, false);
                *after = None;
                self.list(rule, rest, after, false);
            }
        }
    }

    /// Each piece of `text` that something else may stand for, as the rule of
    /// `E` reads its lines. None where a line does not read.
    pub(crate) fn read(&self, file: FileId, text: &str) -> Option<Vec<PieceRead>> {
        let lexed = Lexed::read(file, text);
        let lines: Vec<&LogicalLine> = (lexed.lines().iter())
            .filter_map(LexLine::written)
            .filter(|line| !line.tokens().is_empty())
            .collect();
        let (_, top) = self.grammar.rules.first()?;
        let mut reading = Reading {
            parts: self,
            around: Vec::new(),
            found: Vec::new(),
        };
        let mut rows = Row::under(&mut lines.into_iter().peekable(), 0);
        reading.lines(TOP, top, &mut rows)?;
        Some(reading.found)
    }
}

/// Where the description of `part` is held, which is one place for as long as
/// its grammar lives.
fn held(part: &Part) -> usize {
    ptr::from_ref(part).addr()
}

/// The bytes from the start of `first` to the end of `last`.
fn joined(first: Span, last: Span) -> Span {
    Span::between(first.file(), first.start(), last.end())
}

/// The word or mark that `part` is, where it is one.
const fn fixed(part: &Part) -> Option<FixedSpelling> {
    match part.gram {
        Gram::Tok(TokClass(Class::Fixed(fixed))) => Some(fixed),
        _ => None,
    }
}

/// Whether `class` is of many spellings that say something: a name or a
/// literal, and no comment.
fn is_open(class: TokClass) -> bool {
    matches!(class.0, Class::Open(_)) && !class.comment()
}

/// A line of a text as it is read, with the lines under it.
struct Row<'t> {
    tokens: &'t [Token],
    /// How many of its tokens are read.
    at: usize,
    under: Vec<Row<'t>>,
    /// The bytes of the line and of those under it.
    whole: Span,
}

impl<'t> Row<'t> {
    /// The next lines of `lines` that stand `depth` deep, each with those
    /// under it.
    fn under(
        lines: &mut std::iter::Peekable<impl Iterator<Item = &'t LogicalLine>>,
        depth: u32,
    ) -> Vec<Row<'t>> {
        let mut rows = Vec::new();
        while let Some(line) = lines.next_if(|line| line.depth().levels() >= depth) {
            let under = Row::under(lines, depth.saturating_add(1));
            let end = under.last().map_or(line.span(), |last| last.whole);
            rows.push(Row {
                tokens: line.tokens(),
                at: 0,
                under,
                whole: joined(line.span(), end),
            });
        }
        rows
    }

    fn next(&self) -> Option<&'t Token> {
        self.tokens.get(self.at)
    }

    /// Whether `part` reads the next token.
    fn starts(&self, part: &Part) -> bool {
        self.class()
            .is_some_and(|class| part.start.first.has(class))
    }

    fn class(&self) -> Option<TokClass> {
        self.next()?.kind().class().ok()
    }

    /// The bytes from the token `from` up to the next one to read.
    fn since(&self, from: usize) -> Option<Span> {
        let first = self.tokens.get(from)?.span();
        let last = self.tokens.get(self.at.checked_sub(1)?)?.span();
        Some(joined(first, last))
    }
}

/// One reading of a text.
struct Reading<'p, 'g, E> {
    parts: &'p GrammarParts<'g, E>,
    around: Vec<usize>,
    found: Vec<PieceRead>,
}

impl<'g, E: Entry> Reading<'_, 'g, E> {
    fn places(&self, part: &Part) -> Option<Places> {
        self.parts.places.get(&held(part)).copied()
    }

    /// Notes the piece `at`, which the part around reads.
    fn note(&mut self, at: Span, instead: Instead) {
        self.found.push(PieceRead {
            parts: self.around.clone(),
            at,
            instead,
        });
    }

    /// Reads with `read` inside the part at `place`.
    fn within<T>(&mut self, place: usize, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        self.around.push(place);
        let read = read(self);
        self.around.pop();
        read
    }

    /// Reads each of `rows` as a line of `part`, the lines that may stand at
    /// `places`.
    fn lines(&mut self, places: Places, part: &'g Part, rows: &mut [Row<'_>]) -> Option<()> {
        let mut before = None;
        for row in rows {
            let place = before.map_or(places.first, |_| places.again);
            self.within(place, |reading| {
                reading.note(row.whole, Instead::Nothing);
                reading.turned(before, row.whole);
                reading.line(part, row)
            })?;
            before = Some(row.whole);
        }
        Some(())
    }

    /// Notes that the piece `at` and the one right `before` it may stand in the
    /// other order.
    fn turned(&mut self, before: Option<Span>, at: Span) {
        if let Some(before) = before {
            self.note(joined(before, at), Instead::Turned(before, at));
        }
    }

    /// Reads all of `row` by `part`.
    fn line(&mut self, part: &'g Part, row: &mut Row<'_>) -> Option<()> {
        self.part(part, row)?;
        (row.next().is_none() && row.under.is_empty()).then_some(())
    }

    /// Reads one token of `class`.
    fn token(&mut self, class: TokClass, row: &mut Row<'_>) -> Option<()> {
        let token = row.next()?;
        if token.kind().class().ok()? != class {
            return None;
        }
        row.at = row.at.saturating_add(1);
        let instead = match token.kind() {
            Tok::Name(_) => Instead::Name,
            Tok::Number(number) if number.unit().is_some() => Instead::Quantity,
            Tok::Number(_) => Instead::Number,
            Tok::Text(_) => Instead::Text,
            Tok::Kw(_) | Tok::Sym(_) => Instead::Nothing,
            Tok::Above(_) | Tok::Beside(_) | Tok::Bad(_) => return Some(()),
        };
        self.note(token.span(), instead);
        Some(())
    }

    fn part(&mut self, part: &'g Part, row: &mut Row<'_>) -> Option<()> {
        let places = self.places(part);
        match &part.gram {
            Gram::Tok(class) => match places {
                Some(places) => self.within(places.first, |reading| reading.token(*class, row)),
                None => self.token(*class, row),
            },
            Gram::Seq(one, other) => {
                self.part(one, row)?;
                self.part(other, row)
            }
            Gram::Choice(arms) => {
                let arm = arms.iter().find(|arm| row.starts(arm))?;
                let from = row.at;
                self.part(arm, row)?;
                let others: Vec<&'static str> = (arms.iter())
                    .filter(|other| held(other) != held(arm))
                    .filter_map(|other| Some(fixed(other)?.spelling()))
                    .collect();
                if fixed(arm).is_some() && !others.is_empty() {
                    let at = row.since(from)?;
                    self.within(self.places(arm)?.first, |reading| {
                        reading.note(at, Instead::One(others));
                        Some(())
                    })?;
                }
                Some(())
            }
            Gram::Opt(inner) => {
                if row.starts(inner) {
                    self.optional(places.map(|places| places.first), inner, row)?;
                }
                Some(())
            }
            Gram::Rep(inner) => {
                let mut place = places.map(|places| places.first);
                while row.starts(inner) {
                    self.optional(place, inner, row)?;
                    place = places.map(|places| places.again);
                }
                Some(())
            }
            Gram::List { item, sep, end } => self.listed(places?, item, *sep, end.as_deref(), row),
            Gram::Rule(GrammarRule(named)) => {
                let (_, body) = self.parts.grammar.rules.get(*named)?;
                self.within(places?.first, |reading| reading.part(body, row))
            }
            Gram::Block { head, under } => {
                self.part(head, row)?;
                self.lines(places?, under, &mut std::mem::take(&mut row.under))
            }
            Gram::Fork {
                head,
                tail,
                case,
                rest,
            } => {
                self.part(head, row)?;
                let mut under = std::mem::take(&mut row.under);
                let cases = if row.next().is_some() {
                    self.part(tail, row)?;
                    0
                } else {
                    under.iter().take_while(|row| row.starts(case)).count()
                };
                let (cases, others) = under.split_at_mut(cases);
                self.lines(places?, case, cases)?;
                self.lines(places?, rest, others)
            }
        }
    }

    /// Reads `inner`, which may be left out, at `place`, where it has one.
    fn optional(&mut self, place: Option<usize>, inner: &'g Part, row: &mut Row<'_>) -> Option<()> {
        let Some(place) = place else {
            return self.part(inner, row);
        };
        self.within(place, |reading| {
            let from = row.at;
            reading.part(inner, row)?;
            reading.note(row.since(from)?, Instead::Nothing);
            Some(())
        })
    }

    /// Reads items with `sep` between each two. Each may be left out where
    /// another stands.
    fn listed(
        &mut self,
        places: Places,
        item: &'g Part,
        sep: TokClass,
        end: Option<&'g Part>,
        row: &mut Row<'_>,
    ) -> Option<()> {
        let mut place = places.first;
        let mut before = None;
        loop {
            let from = row.at;
            let is_end = end.is_some_and(|end| row.starts(end));
            let part = end.filter(|_| is_end).unwrap_or(item);
            let at = self.within(place, |reading| {
                reading.part(part, row)?;
                let at = row.since(from)?;
                if before.is_some() {
                    // It goes with the mark before it.
                    reading.note(row.since(from.checked_sub(1)?)?, Instead::Nothing);
                    if !is_end {
                        reading.turned(before, at);
                    }
                }
                Some(at)
            })?;
            if is_end || row.class() != Some(sep) {
                return Some(());
            }
            let mark = row.next()?.span();
            if before.is_none() {
                // The first goes with the mark after it.
                self.within(places.again, |reading| {
                    reading.note(joined(at, mark), Instead::Nothing);
                    Some(())
                })?;
            }
            row.at = row.at.saturating_add(1);
            (place, before) = (places.again, Some(at));
        }
    }
}
