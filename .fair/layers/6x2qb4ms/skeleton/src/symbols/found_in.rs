//! Where a member of a symbol is found, sealed: name resolution walks it.

use super::{AliasId, InterfaceId, RecordId, VariantId};

/// Where a member of a symbol is found, with the id of a symbol whose
/// members are laid out of it as its kind's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Members {
    /// The symbols declared under it, each as another folder may see it.
    Exported,
    /// The symbols declared under it.
    Owned,
    /// The variants and subsets declared under it, which are read of it
    /// and are no names inside it.
    Variants,
    /// The fields laid out of the record.
    Fields(RecordId),
    /// The fields laid out of the variant, written or taken through a spread.
    Payload(VariantId),
    /// The ops laid out of the interface.
    Ops(InterfaceId),
    /// The symbols declared under it, and else a field of its instance.
    Machine,
    /// The members of what the alias names.
    Alias(AliasId),
    /// The value's: a member of its type, read later.
    Value,
    /// It has none.
    None,
}
