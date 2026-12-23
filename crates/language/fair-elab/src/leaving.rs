//! What a pattern leaves of its subject's type, sealed.

use fair_types::kind::OpenTy;

/// What a pattern leaves of the values it is matched against: nothing,
/// the values of a type, or values no type says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Leaves {
    /// Nothing: it takes every value.
    Nothing,
    /// The values of this type.
    Is(OpenTy),
    /// Values no type says.
    Unsaid,
}

impl Leaves {
    /// Whether it leaves nothing, decided for each.
    pub(crate) const fn total(self) -> bool {
        match self {
            Leaves::Nothing => true,
            Leaves::Is(_) | Leaves::Unsaid => false,
        }
    }

    /// The type left, none where nothing is left or it is unsaid.
    pub(crate) const fn rest(self) -> Option<OpenTy> {
        match self {
            Leaves::Is(ty) => Some(ty),
            Leaves::Nothing | Leaves::Unsaid => None,
        }
    }
}
