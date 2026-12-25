//! The one table of marks, each with its one spelling. The lexer reads it
//! to read a file and a printer reads it to write one.

use std::fmt;

use fair_base::{All as _, Cited, CitedText, Decimal, Is, Name, Variants, facts};
use fair_lang_base::{Diagnosed, Id, Message, Reported, Span};
use strum::VariantArray as _;

use crate::lex::Comment;
use crate::print::Role;
use crate::text::TextLit;
use crate::{Kw, Spelled, Walk};

/// The marks, each with its spelling and how it stands against the tokens
/// beside it.
macro_rules! marks {
    ($( $mark:ident = $text:literal $role:ident, )*) => {
        pub use mark::Punct;

        #[expect(
            missing_docs,
            reason = "each mark is named for what it is, and strum gives its spelling as its name"
        )]
        mod mark {
            use fair_lang_base::Diagnosed;

            /// An operator or a mark of punctuation. Its name is its spelling,
            /// and the marks are listed in this order.
            #[derive(
                Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed,
                strum::VariantArray,
            )]
            pub enum Punct {
                $( $mark, )*
            }
        }

        impl Punct {
            /// Its spelling as written in a design file.
            pub(crate) const fn into_str(self) -> &'static str {
                match self {
                    $( Punct::$mark => $text, )*
                }
            }

            /// How the mark stands against the tokens beside it.
            pub(crate) const fn role(self) -> Role {
                match self {
                    $( Punct::$mark => Role::$role, )*
                }
            }
        }
    };
}

marks! {
    Eq = "=" Apart, Ne = "≠" Apart, Lt = "<" Apart, Le = "≤" Apart, Gt = ">" Apart,
    Ge = "≥" Apart, Plus = "+" Apart, Minus = "-" Sign, Times = "×" Apart, Div = "/" Apart,
    Concat = "++" Apart, Not = "¬" Apart, And = "∧" Apart, Or = "∨" Apart,
    Implies = "⇒" Apart, Iff = "⇔" Apart, Forall = "∀" Apart, Exists = "∃" Apart,
    Dot = "·" Apart, In = "∈" Apart, NotIn = "∉" Apart, SubsetOf = "⊆" Apart,
    Union = "∪" Apart, Inter = "∩" Apart, Without = "∖" Apart, Always = "□" Apart,
    Eventually = "◇" Apart, Within = "◇≤" Apart, Prime = "'" Suffix, Colon = ":" After,
    Arrow = "→" Apart, Comma = "," After, Period = "." Join, Range = ".." Apart,
    Spread = "..." Before, Bar = "|" Apart, Question = "?" Either, At = "@" Before,
    Underscore = "_" Operand, LParen = "(" Open, RParen = ")" Close, LBrace = "{" OpenBrace,
    RBrace = "}" CloseBrace, LBracket = "[" Open, RBracket = "]" Close,
}

impl Punct {
    /// The longest mark `text` starts with.
    pub(crate) fn leading(text: &str) -> Option<Punct> {
        todo!()
    }
}

/// The marks that open a bracket, each with the mark that closes it. A
/// line goes on over the lines after it while one is open, and the printer
/// breaks a line that is too long inside one.
pub(crate) const BRACKETS: [(Punct, Punct); 3] = [
    (Punct::LParen, Punct::RParen),
    (Punct::LBracket, Punct::RBracket),
    (Punct::LBrace, Punct::RBrace),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
#[is(on = End, markers, vis = "pub(crate)")]
pub(crate) enum Bracketing {
    /// It opens a bracket.
    Opens,
    /// It closes a bracket.
    Closes,
}

/// Which end of a bracket a token is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct End(pub(crate) Bracketing);

impl End {
    /// Whether it closes a bracket.
    pub(crate) const fn is_closes(self) -> bool {
        todo!()
    }

    /// Moves the brackets `open`, outermost first, as the token at `at` does: an opening end opens one there, and a closing end closes the innermost and gives it.
    pub(crate) fn nest<T>(self, open: &mut Vec<T>, at: T) -> Option<T> {
        todo!()
    }
}

impl TokClass {
    /// The end of a bracket a token of the class is, where it is one, by
    /// the one table of brackets.
    pub(crate) fn end(self) -> Option<End> {
        todo!()
    }

    /// Whether a token of the class opens the bracket a token of `close`
    /// closes.
    pub(crate) fn pairs_with(self, close: TokClass) -> bool {
        todo!()
    }

    /// Whether it is a comment that ends a line beside a token.
    pub(crate) fn opens_beside(self) -> bool {
        todo!()
    }
}

/// The mark that opens a text literal and closes it.
pub(crate) const TEXT_QUOTE: char = '"';
/// The mark around a name whose word is a keyword's.
pub(crate) const NAME_QUOTE: char = '`';
/// The mark an escape starts with.
pub(crate) const ESCAPE: char = '\\';
/// What follows the escape mark in a text literal, and the character the two stand for.
pub(crate) const ESCAPES: [(char, char); 4] = [
    ('n', '\n'),
    ('t', '\t'),
    (TEXT_QUOTE, TEXT_QUOTE),
    (ESCAPE, ESCAPE),
];
/// The mark a comment runs from, to the end of its line.
pub(crate) const COMMENT: char = '#';
/// The letters an exponent of a number may start with.
pub(crate) const EXPONENT: [char; 2] = ['e', 'E'];
/// What a run of digits starts with.
const DIGIT_START: fn(char) -> bool = |c| c.is_ascii_digit();
/// The mark that may part two digits of a number.
pub(crate) const DIGIT_PART: char = '_';
/// The mark between the whole digits of a number and its fraction.
pub(crate) const POINT: char = '.';

/// A number with its unit, where the unit is of type `U`: a name in a
/// token, a name node or none in a tree, and a name node where a unit
/// must be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct NumOf<U> {
    value: Decimal,
    unit: U,
}

/// A number as one token writes it, with the unit written against it.
pub(crate) type NumLit = NumOf<Option<Name>>;

/// A number where a line holds one. The unit written against it is a
/// name of its own node, so a later stage says which unit it names.
pub type Num = NumOf<Option<Id<Name>>>;

/// A number of a unit: `100minor_usd`.
pub(crate) type Quantity = NumOf<Id<Name>>;

impl<U> NumOf<U> {
    /// The number `value` of `unit`.
    #[must_use]
    pub(crate) const fn new(value: Decimal, unit: U) -> NumOf<U> {
        todo!()
    }

    /// The digits, the point and the exponent, exact.
    #[must_use]
    pub const fn value(&self) -> Decimal {
        todo!()
    }

    /// The unit, as `s` in `30s`.
    #[must_use]
    pub(crate) const fn unit(&self) -> &U {
        todo!()
    }
}

impl NumLit {
    /// The class of the token that spells it.
    pub(crate) const fn class(&self) -> TokClass {
        todo!()
    }
}

/// The whole digits a number has before `_` parts them in threes.
const GROUPED_FROM: usize = 5;

/// The number as a design file writes it, its unit against it. This is the
/// one spelling of the number: `_` parts the whole digits in threes where
/// they are five or more, and the fraction and the exponent are as written.
impl fmt::Display for NumLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What a token is, with the value of a literal.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Variants)]
pub(crate) enum Tok {
    /// A name, written bare or quoted.
    #[variants(project)]
    Name(Name),
    /// A keyword.
    Kw(Kw),
    /// An operator or a mark of punctuation.
    Sym(Punct),
    /// A number, with its unit where one is written against it.
    #[variants(project)]
    Number(NumLit),
    /// A text literal: its text, its escapes and braces read, and its holes.
    #[variants(project)]
    Text(TextLit),
    /// A comment on a line of its own inside a bracket.
    #[variants(project)]
    Above(Comment),
    /// A comment that ends a line inside a bracket. Where a `,` ends the
    /// line's tokens, the comment stands before it among the tokens, so
    /// it follows the item the `,` ends.
    #[variants(project)]
    Beside(Comment),
    /// Characters that are no token.
    Bad(Reported),
}

impl Tok {
    /// The class of the token, or the error of one that did not read.
    ///
    /// # Errors
    /// The token is a bad one.
    pub(crate) const fn class(&self) -> Result<TokClass, &Reported> {
        todo!()
    }
}

/// The token as a design file spells it. A bad token is spelled as nothing.
impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Is)]
#[is(on = TokClass)]
pub(crate) enum Class {
    /// Any name, literal or comment of one kind.
    #[is(built = "pub(crate)")]
    Open(OpenClass),
    /// One keyword or one mark.
    #[is(built = "pub(crate)")]
    Fixed(FixedSpelling),
}

/// What a grammar asks of one token: a keyword or a mark itself, or any
/// name or literal of one kind.
#[derive(Clone, Copy, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct TokClass(pub(crate) Class);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Is)]
#[is(on = OpenClass, facts = OpenFacts, named)]
pub(crate) enum Opening {
    /// Any name.
    #[is(built)]
    Name,
    /// Any number with no unit.
    #[is(built)]
    Number,
    /// Any number with its unit written against it.
    #[is(built)]
    Quantity,
    /// Any text literal.
    #[is(built)]
    Text,
    /// Any comment on a line of its own inside a bracket.
    #[is(built)]
    Above,
    /// Any comment that ends a line inside a bracket.
    #[is(built)]
    Beside,
}

/// A kind of name, literal or comment, of many spellings.
#[derive(Clone, Copy, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct OpenClass(pub(crate) Opening);

/// What each open class states.
#[facts(of = OpenClass)]
pub(crate) trait OpenFacts: Is<OpenClass> {
    /// Whether a token of it is written in the characters of a word.
    const WORD: bool;
    /// Whether a token of it is a comment, which ends its line.
    const COMMENT: bool;
    /// What an error says a reader would have taken.
    const EXPECTED: &'static str;
    /// Its name in a grammar.
    const NAME: &'static str;
    /// Some spellings of a token of it.
    const SPELLINGS: &'static [&'static str];
    /// How a token of it stands against the tokens beside it.
    const ROLE: Role;
}

/// The facts of each open class, one row each.
macro_rules! open_facts {
    ($( $class:ident: $word:literal, $comment:literal, $expected:literal, $name:literal,
        [$($spelling:literal),*], $role:ident; )*) => {$(
        impl OpenFacts for open_class::$class {
            const WORD: bool = $word;
            const COMMENT: bool = $comment;
            const EXPECTED: &'static str = $expected;
            const NAME: &'static str = $name;
            const SPELLINGS: &'static [&'static str] = &[$($spelling),*];
            const ROLE: Role = Role::$role;
        }
    )*};
}

// A comment starts or ends its line, so nothing stands against it.
open_facts! {
    Name: true, false, "a name", "NAME", ["a", "e1", "`a`"], Operand;
    Number: true, false, "a number", "NUMBER", ["1", "1.5", "1e9"], Operand;
    Quantity: true, false, "a number with its unit", "QUANTITY",
        ["1a", "1.5a", "1e9a", "1`a`"], Operand;
    Text: false, false, "a text", "TEXT", ["\"a\""], Operand;
    Above: false, true, "a comment on a line of its own", "ABOVE", ["# a"], Apart;
    Beside: false, true, "a comment that ends a line", "BESIDE", ["# a"], Apart;
}

/// A token of one spelling: a keyword or a mark.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) enum FixedSpelling {
    /// A keyword.
    Kw(Kw),
    /// A mark.
    Sym(Punct),
}

impl FixedSpelling {
    /// How the token is spelled.
    #[must_use]
    pub(crate) const fn spelling(self) -> &'static str {
        todo!()
    }

    /// How the token stands against the tokens beside it.
    const fn role(self) -> Role {
        todo!()
    }
}

// A set of classes is the bits of two `u128` words (256 slots).
const _: () = assert!(OpenClass::ALL.len() + Kw::VARIANTS.len() + Punct::VARIANTS.len() <= 256);

impl TokClass {
    /// The class of the keyword `word`.
    #[must_use]
    pub(crate) const fn kw(word: Kw) -> TokClass {
        todo!()
    }

    /// The class of the mark `sym`.
    #[must_use]
    pub(crate) const fn sym(sym: Punct) -> TokClass {
        todo!()
    }

    /// Every class: the open ones, then each keyword, then each mark.
    pub(crate) fn all() -> impl Iterator<Item = TokClass> {
        todo!()
    }

    /// Whether a token of the class is written in the characters of a
    /// word, so that it stands apart from a word beside it by a blank.
    pub(crate) fn word(self) -> bool {
        todo!()
    }

    /// Whether a token of the class is a comment, which ends its line.
    pub(crate) fn comment(self) -> bool {
        todo!()
    }

    /// How a token of the class stands against the tokens beside it.
    pub(crate) fn role(self) -> Role {
        todo!()
    }

    /// The class as an error says what a reader would have taken.
    pub(crate) fn expected(self) -> Expected {
        todo!()
    }

    /// Some spellings of a token of the class.
    pub(crate) fn spellings(self) -> Vec<&'static str> {
        todo!()
    }

    const fn bit(self) -> [u128; 2] {
        todo!()
    }
}

/// The class as a grammar writes it: a keyword or a mark between quote
/// marks, an open class by its name.
impl fmt::Display for TokClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A set of token classes: the tokens a piece of grammar may start with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct TokenSet([u128; 2]);

impl TokenSet {
    /// The set of no class.
    pub(crate) const EMPTY: TokenSet = TokenSet([0, 0]);

    /// The set of one class.
    #[must_use]
    pub(crate) const fn of(class: TokClass) -> TokenSet {
        todo!()
    }

    /// The classes of either set.
    #[must_use]
    pub(crate) const fn union(self, o: TokenSet) -> TokenSet {
        todo!()
    }

    /// The classes of both sets.
    #[must_use]
    pub(crate) const fn meet(self, o: TokenSet) -> TokenSet {
        todo!()
    }

    /// Whether `class` is in the set.
    #[must_use]
    pub(crate) const fn has(self, class: TokClass) -> bool {
        todo!()
    }

    /// Whether no class is in the set.
    #[must_use]
    pub(crate) const fn is_empty(self) -> bool {
        todo!()
    }

    /// The classes of the set, in the order of [`TokClass::all`].
    pub(crate) fn classes(self) -> impl Iterator<Item = TokClass> {
        todo!()
    }

    /// The set as an error says what a reader would have taken. Where a
    /// member may stand, which is any keyword but one, the keywords are
    /// said once and not each by its word.
    pub(crate) fn expected(self) -> Vec<Expected> {
        todo!()
    }
}

/// Something a reader would have taken at a place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Expected {
    /// A token's spelling, shown as written: `match`.
    Spelled(&'static str),
    /// A class of token, shown as its phrase: a name.
    Class(&'static str),
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The most expected forms a syntax diagnostic lists.
const MOST_EXPECTED: usize = 8;

/// Formats a syntax error with optional found token, hint, or expected tokens
/// into a [`Message`]. Where no hint applies and the found token is the
/// keyword whose word is `keyword`, written where a name reads, the words
/// end with how a name spelled so is written.
pub(crate) fn syntax_message(
    text: &str,
    expected: &[Expected],
    found: Option<&str>,
    hint: Option<&'static str>,
    keyword: Option<&Name>,
) -> Message {
    todo!()
}

/// The word an ASCII-minded writer reaches for first, and the form the
/// language writes for it.
const WORDS: [(&str, &str); 6] = [
    ("and", "the language writes `∧`"),
    ("or", "the language writes `∨`"),
    ("not", "the language writes `¬`"),
    (
        "if",
        "the language writes a choice as `match` with `| _ when` cases",
    ),
    (
        "then",
        "the language writes a choice as `match` with `| _ when` cases",
    ),
    (
        "else",
        "the language writes a choice as `match` with `| _ when` cases",
    ),
];

/// What an error tells a writer who wrote `found`, where the language has
/// no such word and writes another form for it.
pub(crate) fn hint(found: &str) -> Option<&'static str> {
    todo!()
}

/// One token and the bytes it was read from.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Token {
    pub(crate) kind: Tok,
    pub(crate) at: Span,
}

impl Token {
    /// What the token is.
    #[must_use]
    pub(crate) const fn kind(&self) -> &Tok {
        todo!()
    }

    /// The bytes it was read from.
    #[must_use]
    pub(crate) const fn span(&self) -> Span {
        todo!()
    }
}
