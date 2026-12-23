//! One way a value of a type is built, sealed.

use super::{Listing, Plain};
use crate::kind::{NoVar, TyId, TyVar};
use fair_names::layout::Layouts;
use fair_names::symbols::{RecordId, Symbols, VariantId};

/// One way a value of a type is built: a variant, `none`, a present
/// value, a truth, a record, the empty list, a list's first member and
/// rest, or an arm of a sum.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Way<V = NoVar> {
    /// A variant.
    Variant(VariantId),
    /// `none`.
    None,
    /// A present value of an optional.
    Present(TyId<V>),
    /// A truth.
    Truth(bool),
    /// A record with its type arguments.
    Record(RecordId, Box<[TyId<V>]>),
    /// A fixed-arity tuple with its element types.
    Tuple(Box<[TyId<V>]>),
    /// The empty list.
    Nil,
    /// A list's first member and rest.
    Cons(TyId<V>),
    /// An arm of a sum.
    Arm(TyId<V>),
}

impl<V> Way<V> {
    /// Whether a value built this way says nothing of itself beyond its parts.
    #[must_use]
    pub const fn says_only_by_parts(&self) -> bool {
        matches!(self, Way::Record(..) | Way::Tuple(_))
    }

    /// The variant it builds, none for any other way.
    pub(crate) const fn as_variant(&self) -> Option<VariantId> {
        match self {
            Way::Variant(of) => Some(*of),
            Way::None
            | Way::Present(_)
            | Way::Truth(_)
            | Way::Record(..)
            | Way::Tuple(_)
            | Way::Nil
            | Way::Cons(_)
            | Way::Arm(_) => None,
        }
    }
}

impl<V: TyVar> Way<V> {
    /// How it lists its values, decided for each way.
    #[must_use]
    pub(crate) fn listing(&self, symbols: &Symbols, layouts: &Layouts) -> Listing<V> {
        match self {
            Way::Truth(truth) => Listing::Whole(Plain::Truth(*truth)),
            Way::None => Listing::Whole(Plain::None),
            Way::Variant(of) if !layouts.carries(*of) => Listing::Whole(Plain::Variant(*of)),
            Way::Present(of) | Way::Arm(of) => Listing::Each(*of),
            Way::Record(of, _) if !symbols.is_design(*of) => Listing::Declared(*of),
            Way::Variant(_) | Way::Record(..) | Way::Tuple(_) | Way::Nil | Way::Cons(_) => {
                Listing::Open
            }
        }
    }
}
