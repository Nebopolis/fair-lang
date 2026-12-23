//! A name of a machine's state.

use fair_lang_derive::Group;

use super::{Layouts, Unlaid};
use crate::symbols::{SubsetId, Symbols, VariantId};

/// A name of a machine's state: a variant, or a subset of variants. A
/// subset is written with these.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub enum StateName {
    /// A variant.
    Variant(VariantId),
    /// A subset.
    Subset(SubsetId),
}

impl StateName {
    /// The one state, none where it names a subset.
    #[must_use]
    pub(crate) const fn variant(self) -> Option<VariantId> {
        match self {
            StateName::Variant(variant) => Some(variant),
            StateName::Subset(_) => None,
        }
    }

    /// The subset, none where it names one state.
    #[must_use]
    pub(crate) const fn subset(self) -> Option<SubsetId> {
        match self {
            StateName::Subset(subset) => Some(subset),
            StateName::Variant(_) => None,
        }
    }

    /// Each state it names: the one variant, or each a subset holds as
    /// `layouts` lays it out.
    ///
    /// # Errors
    /// The subset is not laid out, with why.
    pub fn held(self, layouts: &Layouts, symbols: &Symbols) -> Result<Box<[VariantId]>, Unlaid> {
        match self {
            StateName::Variant(variant) => Ok(Box::from([variant])),
            StateName::Subset(subset) => layouts.held(symbols, subset).map(|(_, held)| held.into()),
        }
    }
}
