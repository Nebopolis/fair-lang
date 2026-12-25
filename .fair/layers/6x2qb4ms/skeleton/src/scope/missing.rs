//! Why a name written names no symbol.

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, ErrorCode, Reported, Span, error_code};

use super::Wants;
use crate::codes::NamesCode;
use crate::symbols::{Group, InterfaceId, Sym, Symbols, VariantId};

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
    /// What it rests on has an error of its own, which is the one shown.
    Broken(Reported),
}

impl Miss {
    /// The code of the error a miss is shown as.
    pub(crate) const fn code(&self) -> ErrorCode {
        todo!()
    }

    /// The code of the error a miss of a name written alone is shown as:
    /// a bare variant of several enums is a value whose type does not say
    /// which.
    pub(crate) const fn alone_code(&self) -> ErrorCode {
        todo!()
    }

    /// The error a miss of the name `name` written alone at `at` is shown as.
    pub(crate) fn shown_alone(self, name: &str, at: Span, symbols: &Symbols) -> Reported {
        todo!()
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
        todo!()
    }

    /// The error it rests on, none for a miss of its own.
    #[must_use]
    pub(crate) const fn rests_on(&self) -> Option<&Reported> {
        todo!()
    }

    /// Whether the holder lays out members and none by this name, decided
    /// for each: a member it declares may still have it.
    pub(crate) const fn is_no_member(&self) -> bool {
        todo!()
    }

    /// Whether the name reads two ways as a variant of several enums in scope.
    #[must_use]
    pub const fn is_ambiguous(&self) -> bool {
        todo!()
    }

    /// Whether the enum a place asks for may still give the name, decided
    /// for each: no scope gives it, or it is a variant of several enums.
    #[must_use]
    pub const fn asked_enum_may_name(&self) -> bool {
        todo!()
    }

    /// What it says of the name `name`.
    pub(crate) fn says(&self, name: &str, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}
