//! What the names of a written path reached, sealed.

use fair_base::Name;
use fair_lang_base::Reported;
use fair_names::symbols::{FieldId, Sym};
use fair_syntax::Slot;
use fair_terms::BuiltLocal;

/// The names before `members` name the declaration `base`, a value, and each
/// entry of `members` is a member read of the value before it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ValueReach {
    /// The declaration the settled prefix names.
    pub(crate) base: Sym,
    /// Each member read of `base`, in order, with its slot.
    pub(crate) members: Box<[(Slot, Name)]>,
}

/// What the names of a path that name declarations reach: a declaration,
/// a value read through members, the instance, or an error.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Reached {
    /// The whole path names this declaration.
    Symbol(Sym),
    /// A value, and member reads of it.
    Value(ValueReach),
    /// The first name is this local's, and each name after it is a
    /// member read of the value before it.
    Local(BuiltLocal),
    /// The first name is this field of the value a refinement is asked
    /// of, and each name after it is a member read of the value before it.
    Own(FieldId),
    /// The first name is one of the instance a machine runs over.
    Instance,
    /// The name reads two ways in this place: the error says which.
    TwoWays(Reported),
    /// A name of it names nothing: the error says which and why.
    Missed(Reported),
}

impl Reached {
    pub(crate) const fn of_symbol(found: Sym) -> Reached {
        Reached::Symbol(found)
    }

    pub(crate) fn of_value(base: Sym, members: &[(Slot, Name)]) -> Reached {
        Reached::Value(ValueReach {
            base,
            members: members.into(),
        })
    }

    pub(crate) const fn of_local(local: BuiltLocal) -> Reached {
        Reached::Local(local)
    }

    pub(crate) const fn of_own(field: FieldId) -> Reached {
        Reached::Own(field)
    }

    pub(crate) const fn of_two_ways(why: Reported) -> Reached {
        Reached::TwoWays(why)
    }

    pub(crate) const fn missed(why: Reported) -> Reached {
        Reached::Missed(why)
    }

    pub(crate) const fn symbol(&self) -> Option<Sym> {
        match self {
            Reached::Symbol(found) => Some(*found),
            Reached::Value(_)
            | Reached::Local(_)
            | Reached::Own(_)
            | Reached::Instance
            | Reached::TwoWays(_)
            | Reached::Missed(_) => None,
        }
    }

    pub(crate) const fn reads_value(&self) -> bool {
        match self {
            Reached::Value(_) | Reached::Local(_) | Reached::Own(_) | Reached::Instance => true,
            Reached::Symbol(_) | Reached::TwoWays(_) | Reached::Missed(_) => false,
        }
    }

    pub(crate) fn two_ways(self) -> Option<Reported> {
        match self {
            Reached::TwoWays(why) => Some(why),
            Reached::Missed(_)
            | Reached::Symbol(_)
            | Reached::Value(_)
            | Reached::Local(_)
            | Reached::Own(_)
            | Reached::Instance => None,
        }
    }
}
