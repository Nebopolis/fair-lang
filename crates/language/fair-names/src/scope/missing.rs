//! Why a name written names no symbol.

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, ErrorCode, Reported, Span, error_code};

use super::Wants;
use crate::codes::NamesCode;
use crate::symbols::forms::FormLocal;
use crate::symbols::{Group, InterfaceId, Sym, SymbolKind, Symbols, VariantId};

/// Why a name written names no symbol. A stage that misses a name writes
/// one, and names words it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Miss {
    /// It names nothing in scope.
    Unknown,
    /// It is written against a number, and no unit in scope has the name.
    NoUnit,
    /// It names a node of another folder that is not marked `pub`.
    Private {
        /// The node, which says where it is declared.
        found: Sym,
    },
    /// It is written alone where no enum is asked, and it is a variant
    /// of more than one enum in scope.
    Ambiguous {
        /// The variants it could name, each of another enum.
        among: Vec<VariantId>,
    },
    /// What stands before it has members, and none by this name.
    NoMember {
        /// What it is read of.
        of: Sym,
    },
    /// What stands before it holds no members at all.
    NoMembers {
        /// What it is read of.
        of: Sym,
    },
    /// It names a node of a kind the place does not take.
    NotA {
        /// The node it names.
        found: Sym,
        /// What the place takes.
        wants: Wants,
    },
    /// It declares a name its holder has already.
    Twice {
        /// The first declaration of the name.
        first: Sym,
    },
    /// It declares in a design a name `std.core` or `std.language`
    /// declares, which means one thing in every design.
    Core {
        /// The declaration of `std.core` or `std.language`.
        core: Sym,
    },
    /// It brings into a file a name the file sees as something else.
    Clash {
        /// What the file sees by the name already.
        with: Sym,
    },
    /// It is a word of the language, which alone names nothing declared.
    Word {
        /// The word.
        word: FormLocal,
        /// What the line would have it name.
        by: WordUse,
    },
    /// What it rests on has an error of its own, which is the one shown.
    Broken(Reported),
}

/// What a line that writes a word of the language would have it name.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub enum WordUse {
    /// It reads the word where no form binds it.
    Reads,
    /// It declares a node of the kind by the word.
    Declares(SymbolKind),
    /// It brings the node into a file by the word.
    Brings(Sym),
}

impl Miss {
    /// The code of the error a miss is shown as.
    pub(crate) const fn code(&self) -> ErrorCode {
        match self {
            Miss::Unknown
            | Miss::NoUnit
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Word {
                by: WordUse::Reads, ..
            }
            | Miss::Broken(_) => error_code!(NamesCode::Unresolved),
            Miss::Private { .. } => error_code!(NamesCode::Private),
            // An ambiguous variant is shown as `names.ambiguous` where a name alone names it.
            Miss::Ambiguous { .. }
            | Miss::Clash { .. }
            | Miss::Core { .. }
            | Miss::Word {
                by: WordUse::Declares(_) | WordUse::Brings(_),
                ..
            } => error_code!(NamesCode::Clash),
            Miss::Twice { .. } => error_code!(NamesCode::Twice),
        }
    }

    /// The code of the error a miss of a name written alone is shown as:
    /// a bare variant of several enums is a value whose type does not say
    /// which.
    pub(crate) const fn alone_code(&self) -> ErrorCode {
        match self {
            Miss::Ambiguous { .. } => error_code!(NamesCode::Ambiguous),
            Miss::Unknown
            | Miss::NoUnit
            | Miss::Private { .. }
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. }
            | Miss::Broken(_) => self.code(),
        }
    }

    /// The error a miss of the name `name` written alone at `at` is shown as.
    pub(crate) fn shown_alone(self, name: &str, at: Span, symbols: &Symbols) -> Reported {
        let code = self.alone_code();
        self.shown(code, name, at, symbols)
    }

    /// The error a miss of the name `name` written at `at` is shown as
    /// under `code`: what it rests on shows its own error, so one fault
    /// is one diagnostic.
    pub(crate) fn shown(
        self,
        code: ErrorCode,
        name: &str,
        at: Span,
        symbols: &Symbols,
    ) -> Reported {
        match self {
            Miss::Broken(cause) => cause,
            Miss::Unknown
            | Miss::NoUnit
            | Miss::Private { .. }
            | Miss::Ambiguous { .. }
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. } => Reported::new(code, at, self.says(name, symbols).into()),
        }
    }

    /// The error it rests on, none for a miss of its own.
    #[must_use]
    pub(crate) const fn rests_on(&self) -> Option<&Reported> {
        match self {
            Miss::Broken(why) => Some(why),
            Miss::Unknown
            | Miss::NoUnit
            | Miss::Private { .. }
            | Miss::Ambiguous { .. }
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. } => None,
        }
    }

    /// Whether the holder lays out members and none by this name, decided
    /// for each: a member it declares may still have it.
    pub(crate) const fn is_no_member(&self) -> bool {
        match self {
            Miss::NoMember { .. } => true,
            Miss::Unknown
            | Miss::NoUnit
            | Miss::Private { .. }
            | Miss::Ambiguous { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. }
            | Miss::Broken(_) => false,
        }
    }

    /// Whether the name reads two ways as a variant of several enums in scope.
    #[must_use]
    pub const fn is_ambiguous(&self) -> bool {
        match self {
            Miss::Ambiguous { .. } => true,
            Miss::Unknown
            | Miss::NoUnit
            | Miss::Private { .. }
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. }
            | Miss::Broken(_) => false,
        }
    }

    /// Whether the enum a place asks for may still give the name, decided
    /// for each: no scope gives it, or it is a variant of several enums.
    #[must_use]
    pub const fn asked_enum_may_name(&self) -> bool {
        match self {
            Miss::Unknown | Miss::Ambiguous { .. } => true,
            Miss::NoUnit
            | Miss::Private { .. }
            | Miss::NoMember { .. }
            | Miss::NoMembers { .. }
            | Miss::NotA { .. }
            | Miss::Twice { .. }
            | Miss::Core { .. }
            | Miss::Clash { .. }
            | Miss::Word { .. }
            | Miss::Broken(_) => false,
        }
    }

    /// What it says of the name `name`.
    pub(crate) fn says(&self, name: &str, symbols: &Symbols) -> CitedText<Cited> {
        let kind = |id: &Sym| id.kind().text();
        let path = |id: &Sym| symbols.path(*id);
        let head = || CitedText::new().text("`").text(name).text("`");
        match self {
            Miss::Unknown | Miss::Broken(_) => head().text(" names nothing in scope"),
            Miss::NoUnit => head().text(" names no unit in scope"),
            Miss::Private { found } => head()
                .text(" is not exported: it is the ")
                .text(kind(found))
                .text(" ")
                .cite(path(found))
                .text(", which is not marked `pub`"),
            Miss::Ambiguous { among } => {
                let mut out = head().text(" is a variant of each of ");
                for (at, variant) in among.iter().enumerate() {
                    if at > 0 {
                        out = out.text(", ");
                    }
                    out = out.cite(symbols.path(symbols.owner(*variant)));
                }
                out.text("; write it after its enum")
            }
            Miss::NoMember { of } => head()
                .text(" names nothing: the ")
                .text(kind(of))
                .text(" ")
                .cite(path(of))
                .text(" has no member of that name"),
            Miss::NoMembers { of } => head()
                .text(" names nothing: the ")
                .text(kind(of))
                .text(" ")
                .cite(path(of))
                .text(" has no members"),
            Miss::NotA { found, wants } if InterfaceId::of(*found).is_some() => head()
                .text(" names the interface ")
                .cite(path(found))
                .text(", where ")
                .text(wants.as_str())
                .text(
                    " is meant: an interface has no fields, and a type provides it on a \
                     `provides` line",
                ),
            Miss::NotA { found, wants } => head()
                .text(" names the ")
                .text(kind(found))
                .text(" ")
                .cite(path(found))
                .text(", where ")
                .text(wants.as_str())
                .text(" is meant"),
            Miss::Twice { first } => head()
                .text(" is declared twice: the ")
                .text(kind(first))
                .text(" ")
                .cite(path(first))
                .text(" has the name already"),
            Miss::Core { core } => head()
                .text(" is the name of the ")
                .text(kind(core))
                .text(" ")
                .cite(path(core))
                .text(", which no design declares again"),
            Miss::Clash { with } => head()
                .text(" names both what this line brings in and the ")
                .text(kind(with))
                .text(" ")
                .cite(path(with)),
            Miss::Word { word, by } => {
                let head = head().text(" is the word for ").text(word.stands_for());
                match by {
                    WordUse::Reads => head.text(
                        ", and nothing here gives one: a variant, a field or an op of that name \
                         is written after what holds it",
                    ),
                    WordUse::Declares(of) => head
                        .text(", so no ")
                        .text(of.text())
                        .text(" takes the name: rename it"),
                    WordUse::Brings(found) => head
                        .text(", so no `use` brings in the ")
                        .text(kind(found))
                        .text(" ")
                        .cite(path(found))
                        .text(": write it after what holds it"),
                }
            }
        }
    }
}
