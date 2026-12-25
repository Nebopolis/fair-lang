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
        todo!()
    }

    /// The variant it builds, none for any other way.
    pub(crate) const fn as_variant(&self) -> Option<VariantId> {
        todo!()
    }
}

impl<V: TyVar> Way<V> {
    /// How it lists its values, decided for each way.
    #[must_use]
    pub(crate) fn listing(&self, symbols: &Symbols, layouts: &Layouts) -> Listing<V> {
        todo!()
    }
}
