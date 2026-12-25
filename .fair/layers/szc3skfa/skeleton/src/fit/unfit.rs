//! Why a type does not fit, sealed.

use fair_lang_base::Diagnosed;

use fair_names::symbols::ProvisionId;

/// Why a type does not fit.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum Why {
    /// The two are different types.
    Other,
    /// A list where a set is asked.
    ListForSet,
    /// A set where a list is asked.
    SetForList,
    /// A text that is not written out where a path is asked.
    TextForPath,
    /// An optional where a value is asked.
    MayBeNone,
    /// No arm of the sum asked takes it.
    NoArm,
    /// A record that takes no fields from the record asked.
    NotTaken,
    /// Variants the type asked does not hold.
    Variants,
    /// A value of an enum with field-carrying variants where `NAME` is asked.
    CarriesFields,
    /// A reference to nodes the reference asked does not name.
    Reference,
    /// A type that does not provide the interface asked.
    NotProvided,
    /// A type two of whose provisions would both answer for the interface asked.
    Provisions(ProvisionId, ProvisionId),
}
