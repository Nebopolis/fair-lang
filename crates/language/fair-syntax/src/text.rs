//! A text literal: text with holes, `"/v1/jobs/{key}"`. Each hole is a
//! member name, the field whose value is written in its place where the
//! text is a template. `{{` and `}}` are literal braces. A text with no
//! hole is its text alone.

use std::fmt;

use fair_base::Name;
use fair_lang_base::{Diagnosed, Id, Leaf, Span};

use crate::Walk;
use crate::member::Member;
use crate::print::Printer;
use crate::shape::{Keeps, Lexeme};
use crate::store::Store;
use crate::token::{ESCAPE, ESCAPES, OpenClass, TEXT_QUOTE, Tok, TokClass};
use crate::tree::{Grows, Holds, Origin};

/// The mark a hole opens with.
const HOLE_OPEN: char = '{';
/// The mark a hole closes with.
const HOLE_CLOSE: char = '}';

/// One piece of a text literal: text, or a hole of type `H`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, Walk)]
pub enum LiteralPart<H> {
    /// Text, its escapes and braces read. Never empty.
    Text(#[parts(text)] Box<str>),
    /// A hole.
    Hole(H),
}

/// A text literal whose holes are of type `H`: a word with its bytes in
/// a token, and a [`Member`] node in a tree. Two texts never stand side
/// by side, and no text is empty, so one value has one spelling.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, Walk)]
pub struct TextOf<H> {
    parts: Vec<LiteralPart<H>>,
}

/// A text literal as a token holds it.
pub(crate) type TextLit = TextOf<(Name, Span)>;

/// A text literal as a tree holds it: each hole is a member node.
pub type TextNode = TextOf<Id<Member>>;

impl<H> TextOf<H> {
    /// Each hole, in order.
    pub fn holes(&self) -> impl Iterator<Item = &H> {
        self.parts.iter().filter_map(|part| match part {
            LiteralPart::Hole(hole) => Some(hole),
            LiteralPart::Text(_) => None,
        })
    }

    /// The text it is, where it has no hole.
    #[must_use]
    pub fn whole(&self) -> Option<Box<str>> {
        match &self.parts[..] {
            [] => Some("".into()),
            [LiteralPart::Text(text)] => Some(text.clone()),
            [..] => None,
        }
    }

    /// The literal as a design file writes it, where `hole` writes a
    /// hole's name.
    fn spelled(&self, hole: impl Fn(&H) -> String) -> String {
        let mut out = String::from(TEXT_QUOTE);
        for part in &self.parts {
            match part {
                LiteralPart::Text(text) => {
                    for c in text.chars() {
                        let escape = ESCAPES.iter().find(|(_, stands_for)| *stands_for == c);
                        match (escape, c) {
                            (Some((written, _)), _) => {
                                out.push(ESCAPE);
                                out.push(*written);
                            }
                            (None, HOLE_OPEN | HOLE_CLOSE) => {
                                out.push(c);
                                out.push(c);
                            }
                            (None, _) => out.push(c),
                        }
                    }
                }
                LiteralPart::Hole(at) => {
                    out.push(HOLE_OPEN);
                    out.push_str(&hole(at));
                    out.push(HOLE_CLOSE);
                }
            }
        }
        out.push(TEXT_QUOTE);
        out
    }

    /// The text with each hole made what `hole` makes of it.
    pub(crate) fn with_holes<K>(&self, mut hole: impl FnMut(&H) -> K) -> TextOf<K> {
        let part = |part: &LiteralPart<H>| match part {
            LiteralPart::Text(text) => LiteralPart::Text(text.clone()),
            LiteralPart::Hole(at) => LiteralPart::Hole(hole(at)),
        };
        TextOf {
            parts: self.parts.iter().map(part).collect(),
        }
    }

    /// Its parts in order with each hole made what `hole` makes of it:
    /// none where it makes none of one.
    pub fn resolved<K>(
        &self,
        mut hole: impl FnMut(&H) -> Option<K>,
    ) -> Option<Vec<LiteralPart<K>>> {
        (self.parts.iter())
            .map(|part| match part {
                LiteralPart::Text(text) => Some(LiteralPart::Text(text.clone())),
                LiteralPart::Hole(at) => hole(at).map(LiteralPart::Hole),
            })
            .collect()
    }
}

/// A text as its content reads, each hole's word with the offsets of its
/// first byte and the byte after it.
pub(crate) type TextRead = TextOf<(Name, usize, usize)>;

impl TextRead {
    /// Reads `content`, the text between a literal's quotes.
    ///
    /// # Errors
    /// An escape that is none of the four, a lone brace, or a hole that
    /// is no word. The error says which.
    pub(crate) fn read(content: &str) -> Result<TextRead, &'static str> {
        let mut parts = Vec::new();
        let mut run = String::new();
        let mut chars = content.char_indices().peekable();
        while let Some((from, c)) = chars.next() {
            let next = chars.peek().map(|(_, next)| *next);
            match (c, next) {
                (ESCAPE, _) => {
                    let stands_for = ESCAPES.iter().find(|(written, _)| Some(*written) == next);
                    let (_, stands_for) =
                        stands_for.ok_or(r#"the escapes of a text are \n, \t, \" and \\"#)?;
                    chars.next();
                    run.push(*stands_for);
                }
                (HOLE_OPEN, Some(HOLE_OPEN)) | (HOLE_CLOSE, Some(HOLE_CLOSE)) => {
                    chars.next();
                    run.push(c);
                }
                (HOLE_OPEN, _) => {
                    let start = from.saturating_add(HOLE_OPEN.len_utf8());
                    let inner = content.get(start..).unwrap_or_default();
                    let (word, _) = inner
                        .split_once(HOLE_CLOSE)
                        .ok_or("a hole in a text is closed by `}`")?;
                    let name = word
                        .parse::<Name>()
                        .ok()
                        .ok_or("a hole in a text is the name of one field")?;
                    let end = start.saturating_add(word.len());
                    while chars.next_if(|(at, _)| *at < end).is_some() {}
                    chars.next();
                    if !run.is_empty() {
                        parts.push(LiteralPart::Text(std::mem::take(&mut run).into()));
                    }
                    parts.push(LiteralPart::Hole((name, start, end)));
                }
                (HOLE_CLOSE, _) => return Err("a text writes a lone `}` as `}}`"),
                (_, _) => run.push(c),
            }
        }
        if !run.is_empty() {
            parts.push(LiteralPart::Text(run.into()));
        }
        Ok(TextOf { parts })
    }
}

/// The member a hole's word is, kept in `store` as having come from `at`.
fn member<S: Grows<Member>>(name: &Name, at: Origin, store: &mut S) -> Id<Member> {
    Grows::<Member>::nodes_mut(store).alloc(Member::new(name.clone()), at)
}

impl fmt::Display for TextLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spelled(|(name, _)| name.as_str().to_owned()))
    }
}

/// The literal as a design file writes it, each hole by its name.
impl fmt::Display for TextOf<Name> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spelled(|name| name.as_str().to_owned()))
    }
}

impl TextNode {
    /// The literal as a design file writes it, each hole by its name in
    /// the store of any grammar.
    fn written_in<S: Holds<Member>>(&self, store: &S) -> String {
        let members = Holds::<Member>::nodes(store);
        self.spelled(|id| members.get(*id).name().as_str().to_owned())
    }

    /// The literal as a template's value holds it: its text and each hole
    /// by its name in `store`.
    #[must_use]
    pub(crate) fn named(&self, store: &Store) -> TextOf<Name> {
        self.with_holes(|id| store.get(*id).name().clone())
    }
}

impl TextOf<Name> {
    /// The text with each hole the text `fill` gives its name, or `None`
    /// where `fill` gives none for one.
    #[must_use]
    pub fn filled(&self, fill: impl Fn(&Name) -> Option<String>) -> Option<String> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                LiteralPart::Text(text) => out.push_str(text),
                LiteralPart::Hole(name) => out.push_str(&fill(name)?),
            }
        }
        Some(out)
    }
}

impl<H> TextOf<H> {
    /// The text of `value` with no hole.
    #[must_use]
    pub fn plain(value: &str) -> TextOf<H> {
        let parts = (!value.is_empty()).then(|| LiteralPart::Text(value.into()));
        TextOf {
            parts: parts.into_iter().collect(),
        }
    }
}

impl<H: Clone> TextOf<H> {
    /// The text with `more` after it, the text at the join one piece.
    #[must_use]
    pub fn joined(&self, more: &TextOf<H>) -> TextOf<H> {
        let mut parts = self.parts.clone();
        for part in &more.parts {
            match (parts.last_mut(), part) {
                (Some(LiteralPart::Text(before)), LiteralPart::Text(after)) => {
                    *before = format!("{before}{after}").into();
                }
                (_, part) => parts.push(part.clone()),
            }
        }
        TextOf { parts }
    }
}

/// Any text literal, read as its text with each hole a member.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextLex;

impl Lexeme for TextLex {
    const CLASS: TokClass = TokClass::open(OpenClass::TEXT);
    type Node = TextNode;
    type Token<'t> = &'t TextLit;

    fn token(tok: &Tok) -> Option<&TextLit> {
        tok.as_text()
    }
}

impl<S: Grows<Member>> Keeps<S> for TextLex {
    fn keep(text: &TextLit, _: Origin, store: &mut S) -> TextNode {
        text.with_holes(|(name, at)| member(name, Origin::Read(*at), store))
    }

    fn put(text: &TextNode, out: &mut Printer<'_, S>) {
        let spelled = text.written_in(out.store());
        out.put(TokClass::open(OpenClass::TEXT), spelled);
    }
}

/// A text literal with no hole, read as its text: a text a pattern
/// matches. A text with a hole does not read here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlainTextLex;

impl Lexeme for PlainTextLex {
    const CLASS: TokClass = TokClass::open(OpenClass::TEXT);
    type Node = Box<str>;
    type Token<'t> = Box<str>;

    fn token(tok: &Tok) -> Option<Box<str>> {
        tok.as_text()?.whole()
    }
}

impl<S> Keeps<S> for PlainTextLex {
    fn keep(text: Box<str>, _: Origin, _: &mut S) -> Box<str> {
        text
    }

    fn put(text: &Box<str>, out: &mut Printer<'_, S>) {
        out.put(
            TokClass::open(OpenClass::TEXT),
            TextOf::<Name>::plain(text).spelled(|_| String::new()),
        );
    }
}
