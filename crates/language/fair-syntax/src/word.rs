//! Words: the keywords, from one table, a word read once as a keyword or a
//! name, and how a design file spells a name whose word is a keyword's.

use std::fmt;

use fair_base::{Is, Name};
use fair_lang_base::Diagnosed;

use crate::token::{NAME_QUOTE, Tok};

pub use keyword::Kw;

macro_rules! keywords {
    ($( $kw:ident = $text:literal, )*) => {
        #[expect(
            missing_docs,
            reason = "each keyword is the word it is named for"
        )]
        mod keyword {
            use fair_lang_base::Diagnosed;

            /// A keyword: a word the language reserves, which a design writes bare
            /// only as the keyword. Its word is its name in snake case, and the
            /// keywords are listed in this order.
            #[derive(
                Clone,
                Copy,
                PartialEq,
                Eq,
                PartialOrd,
                Ord,
                Hash,
                Debug,
                Diagnosed,
                strum::EnumString,
                strum::VariantArray,
            )]
            #[strum(serialize_all = "snake_case")]
            pub enum Kw {
                $( $kw, )*
            }
        }

        impl Kw {
            /// Its spelling as written in a design file.
            pub(crate) const fn into_str(self) -> &'static str {
                match self {
                    $( Kw::$kw => $text, )*
                }
            }
        }
    };
}

keywords! {
    Pub = "pub",
    Opaque = "opaque",
    Use = "use",
    Section = "section",
    Record = "record",
    Enum = "enum",
    Subset = "subset",
    Type = "type",
    Unit = "unit",
    Const = "const",
    Var = "var",
    Fn = "fn",
    Effect = "effect",
    Machine = "machine",
    Rule = "rule",
    Interface = "interface",
    Op = "op",
    Provides = "provides",
    Component = "component",
    Flow = "flow",
    Given = "given",
    Via = "via",
    Of = "of",
    Refines = "refines",
    Over = "over",
    On = "on",
    Initial = "initial",
    Terminal = "terminal",
    Otherwise = "otherwise",
    For = "for",
    Each = "each",
    Count = "count",
    Sum = "sum",
    Min = "min",
    Max = "max",
    The = "the",
    By = "by",
    Desc = "desc",
    Where = "where",
    When = "when",
    Then = "then",
    Do = "do",
    Gives = "gives",
    Or = "or",
    Undo = "undo",
    Unwind = "unwind",
    Reads = "reads",
    Writes = "writes",
    Must = "must",
    Should = "should",
    May = "may",
    Exit = "exit",
    Stay = "stay",
    Refuse = "refuse",
    Stream = "stream",
    Match = "match",
    Is = "is",
    Else = "else",
    Interim = "interim",
    Etc = "etc",
    True = "true",
    False = "false",
    None = "none",
    Once = "once",
    Until = "until",
    Before = "before",
}

impl Kw {
    /// Whether the word is a value in itself, as `true` is, so it stands
    /// where an operand does.
    #[must_use]
    pub(crate) const fn is_operand(self) -> bool {
        matches!(self, Kw::True | Kw::False | Kw::None)
    }

    /// The keyword whose word `name` is, where it is one.
    #[must_use]
    pub(crate) fn of(name: &Name) -> Option<Kw> {
        name.as_str().parse().ok()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Is)]
#[is(on = Word)]
pub(crate) enum Bare {
    /// A keyword.
    Kw(Kw),
    /// Any other word.
    Name(Name),
}

/// A word written bare in a design file, read once as what it is.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Word(pub(crate) Bare);

impl Word {
    /// The word `text` spells whole, or `None` where it is not a letter
    /// followed by letters, digits and `_`.
    #[must_use]
    pub(crate) fn read(text: &str) -> Option<Word> {
        let name = text.parse::<Name>().ok()?;
        Some(Word(Kw::of(&name).map_or(Bare::Name(name), Bare::Kw)))
    }

    /// The name it is, none for a keyword.
    pub(crate) const fn as_name(&self) -> Option<&Name> {
        match &self.0 {
            Bare::Name(name) => Some(name),
            Bare::Kw(_) => None,
        }
    }
}

/// The token a word is.
impl From<Word> for Tok {
    fn from(word: Word) -> Tok {
        match word.0 {
            Bare::Kw(word) => Tok::Kw(word),
            Bare::Name(name) => Tok::Name(name),
        }
    }
}

/// A name as a design file spells it: quoted where its word is a keyword's.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spelled<'n>(pub(crate) &'n Name);

impl fmt::Display for Spelled<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let quote = NAME_QUOTE;
        match Kw::of(self.0) {
            Some(_) => write!(f, "{quote}{}{quote}", self.0.as_str()),
            None => f.write_str(self.0.as_str()),
        }
    }
}
