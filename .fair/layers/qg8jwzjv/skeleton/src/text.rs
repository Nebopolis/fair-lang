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
        todo!()
    }

    /// The text it is, where it has no hole.
    #[must_use]
    pub fn whole(&self) -> Option<Box<str>> {
        todo!()
    }

    /// The literal as a design file writes it, where `hole` writes a
    /// hole's name.
    fn spelled(&self, hole: impl Fn(&H) -> String) -> String {
        todo!()
    }

    /// The text with each hole made what `hole` makes of it.
    pub(crate) fn with_holes<K>(&self, mut hole: impl FnMut(&H) -> K) -> TextOf<K> {
        todo!()
    }

    /// Its parts in order with each hole made what `hole` makes of it:
    /// none where it makes none of one.
    pub fn resolved<K>(
        &self,
        mut hole: impl FnMut(&H) -> Option<K>,
    ) -> Option<Vec<LiteralPart<K>>> {
        todo!()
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
        todo!()
    }
}

/// The member a hole's word is, kept in `store` as having come from `at`.
fn member<S: Grows<Member>>(name: &Name, at: Origin, store: &mut S) -> Id<Member> {
    todo!()
}

impl fmt::Display for TextLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The literal as a design file writes it, each hole by its name.
impl fmt::Display for TextOf<Name> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl TextNode {
    /// The literal as a design file writes it, each hole by its name in
    /// the store of any grammar.
    fn written_in<S: Holds<Member>>(&self, store: &S) -> String {
        todo!()
    }

    /// The literal as a template's value holds it: its text and each hole
    /// by its name in `store`.
    #[must_use]
    pub(crate) fn named(&self, store: &Store) -> TextOf<Name> {
        todo!()
    }
}

impl TextOf<Name> {
    /// The text with each hole the text `fill` gives its name, or `None`
    /// where `fill` gives none for one.
    #[must_use]
    pub fn filled(&self, fill: impl Fn(&Name) -> Option<String>) -> Option<String> {
        todo!()
    }
}

impl<H> TextOf<H> {
    /// The text of `value` with no hole.
    #[must_use]
    pub fn plain(value: &str) -> TextOf<H> {
        todo!()
    }
}

impl<H: Clone> TextOf<H> {
    /// The text with `more` after it, the text at the join one piece.
    #[must_use]
    pub fn joined(&self, more: &TextOf<H>) -> TextOf<H> {
        todo!()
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
        todo!()
    }
}

impl<S: Grows<Member>> Keeps<S> for TextLex {
    fn keep(text: &TextLit, _: Origin, store: &mut S) -> TextNode {
        todo!()
    }

    fn put(text: &TextNode, out: &mut Printer<'_, S>) {
        todo!()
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
        todo!()
    }
}

impl<S> Keeps<S> for PlainTextLex {
    fn keep(text: Box<str>, _: Origin, _: &mut S) -> Box<str> {
        todo!()
    }

    fn put(text: &Box<str>, out: &mut Printer<'_, S>) {
        todo!()
    }
}
