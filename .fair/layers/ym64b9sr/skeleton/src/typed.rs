//! The type of a field a kind declares, sealed.

use std::collections::BTreeSet;

use fair_base::{Is, Name, PartKey};
use fair_names::codes::CheckCode;
use fair_sema::model::value::ModelValue;
use fair_std::KindRecord;

use crate::{FieldValue, PartsOf};

#[derive(Clone, Debug, PartialEq, Eq, Is)]
#[is(on = FieldType)]
enum FieldOf {
    /// A truth, with its value where the design leaves it out.
    #[is(built)]
    Bool {
        /// Its value where the design leaves it out.
        default: bool,
    },
    /// A set of check codes, empty where the design leaves it out.
    Checks,
    /// An enumerated target choice synthesized into `deliver`, with its default variant.
    Choice {
        /// Name of the synthesized enum in `deliver`.
        enum_name: Name,
        /// Allowed variants in declaration order.
        variants: &'static [Name],
        /// Default variant when omitted.
        default: Name,
    },
    /// A set of text strings, empty where the design leaves it out.
    Texts,
    /// A single text string, empty where the design leaves it out.
    Text,
    /// A set of design names (`set[NAME]`), empty where the design leaves it out.
    Names,
}

/// The type of a field a kind declares, from the few a kind may use: a
/// type joins when a kind declares a field of it.
#[derive(Clone, Debug)]
pub struct FieldType(FieldOf);

impl FieldType {
    /// A set of check codes, as an accept line names them, empty where a deliverable leaves it out.
    #[must_use]
    pub const fn checks() -> FieldType {
        todo!()
    }

    /// An enumerated choice synthesized into `deliver` with variants `variants` and default `default`.
    #[must_use]
    pub const fn choice(enum_name: Name, variants: &'static [Name], default: Name) -> FieldType {
        todo!()
    }

    /// A set of text strings, empty where a deliverable leaves it out.
    #[must_use]
    pub const fn texts() -> FieldType {
        todo!()
    }

    /// A single text string, empty where a deliverable leaves it out.
    #[must_use]
    pub const fn text() -> FieldType {
        todo!()
    }

    /// A set of design names (`set[NAME]`), empty where a deliverable leaves it out.
    #[must_use]
    pub const fn names() -> FieldType {
        todo!()
    }

    /// Adds the field `field` of this type, which states `about`, to a kind's record.
    pub(crate) fn declare(&self, record: &mut KindRecord<'_>, field: &Name, about: &str) {
        todo!()
    }

    /// The value a design's value `held` gives a field of this type, none where it is not of the type.
    pub(crate) fn read(&self, held: &ModelValue<'_>, parts: &dyn PartsOf) -> Option<FieldValue> {
        todo!()
    }

    /// The truth a field of this type holds where a deliverable holds `held` in it, else its default: false for a field that holds no truth.
    pub(crate) fn truth(&self, held: Option<&FieldValue>) -> bool {
        todo!()
    }

    /// The check codes a field of this type holds where a deliverable holds `held` in it, else none.
    pub(crate) fn codes(&self, held: Option<&FieldValue>) -> BTreeSet<CheckCode> {
        todo!()
    }

    /// The enum variant a choice field holds where a deliverable holds `held` in it, else its default; none for non-choice fields.
    pub(crate) fn choice_value(&self, held: Option<&FieldValue>) -> Option<Name> {
        todo!()
    }

    /// The text strings a texts field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn text_values(&self, held: Option<&FieldValue>) -> BTreeSet<String> {
        todo!()
    }

    /// The text string a text field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn text_value<'a>(&self, held: Option<&'a FieldValue>) -> &'a str {
        todo!()
    }

    /// The resolved design parts a names field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn name_values(&self, held: Option<&FieldValue>) -> BTreeSet<PartKey> {
        todo!()
    }
}
