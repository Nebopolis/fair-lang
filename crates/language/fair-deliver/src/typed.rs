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
        FieldType(FieldOf::Checks)
    }

    /// An enumerated choice synthesized into `deliver` with variants `variants` and default `default`.
    #[must_use]
    pub const fn choice(enum_name: Name, variants: &'static [Name], default: Name) -> FieldType {
        FieldType(FieldOf::Choice {
            enum_name,
            variants,
            default,
        })
    }

    /// A set of text strings, empty where a deliverable leaves it out.
    #[must_use]
    pub const fn texts() -> FieldType {
        FieldType(FieldOf::Texts)
    }

    /// A single text string, empty where a deliverable leaves it out.
    #[must_use]
    pub const fn text() -> FieldType {
        FieldType(FieldOf::Text)
    }

    /// A set of design names (`set[NAME]`), empty where a deliverable leaves it out.
    #[must_use]
    pub const fn names() -> FieldType {
        FieldType(FieldOf::Names)
    }

    /// Adds the field `field` of this type, which states `about`, to a kind's record.
    pub(crate) fn declare(&self, record: &mut KindRecord<'_>, field: &Name, about: &str) {
        match &self.0 {
            FieldOf::Bool { default } => {
                record.truth(field, *default, about);
            }
            FieldOf::Checks => {
                record.checks(field, about);
            }
            FieldOf::Choice {
                enum_name,
                variants,
                default,
            } => {
                record.choice(field, enum_name, variants, default, about);
            }
            FieldOf::Texts => {
                record.texts(field, about);
            }
            FieldOf::Text => {
                record.text(field, about);
            }
            FieldOf::Names => {
                record.names(field, about);
            }
        }
    }

    /// The value a design's value `held` gives a field of this type, none where it is not of the type.
    pub(crate) fn read(&self, held: &ModelValue<'_>, parts: &dyn PartsOf) -> Option<FieldValue> {
        match &self.0 {
            FieldOf::Bool { .. } => held.raw().as_bool().map(FieldValue::bool),
            FieldOf::Checks => {
                let codes: Option<BTreeSet<_>> = (held.members()?.iter())
                    .map(|each| each.raw().as_check())
                    .collect();
                codes.map(FieldValue::checks)
            }
            FieldOf::Choice { .. } => held
                .declared()
                .map(|decl| FieldValue::choice(decl.name().clone())),
            FieldOf::Texts => {
                let items: Option<BTreeSet<String>> = (held.members()?.iter())
                    .map(|each| each.raw().optional_text().flatten().map(str::to_owned))
                    .collect();
                items.map(FieldValue::texts)
            }
            FieldOf::Text => held
                .raw()
                .optional_text()
                .flatten()
                .map(|s| FieldValue::text(s.to_owned())),
            FieldOf::Names => {
                let resolved: BTreeSet<PartKey> = (held.members()?.iter())
                    .filter_map(|each| parts.part(each))
                    .collect();
                Some(FieldValue::names(resolved))
            }
        }
    }

    /// The truth a field of this type holds where a deliverable holds `held` in it, else its default: false for a field that holds no truth.
    pub(crate) fn truth(&self, held: Option<&FieldValue>) -> bool {
        match &self.0 {
            FieldOf::Bool { default } => held.and_then(FieldValue::truth).unwrap_or(*default),
            FieldOf::Checks
            | FieldOf::Choice { .. }
            | FieldOf::Texts
            | FieldOf::Text
            | FieldOf::Names => false,
        }
    }

    /// The check codes a field of this type holds where a deliverable holds `held` in it, else none.
    pub(crate) fn codes(&self, held: Option<&FieldValue>) -> BTreeSet<CheckCode> {
        match &self.0 {
            FieldOf::Checks => held.and_then(FieldValue::codes).unwrap_or_default(),
            FieldOf::Bool { .. }
            | FieldOf::Choice { .. }
            | FieldOf::Texts
            | FieldOf::Text
            | FieldOf::Names => BTreeSet::new(),
        }
    }

    /// The enum variant a choice field holds where a deliverable holds `held` in it, else its default; none for non-choice fields.
    pub(crate) fn choice_value(&self, held: Option<&FieldValue>) -> Option<Name> {
        match &self.0 {
            FieldOf::Choice { default, .. } => Some(
                held.and_then(FieldValue::variant)
                    .cloned()
                    .unwrap_or_else(|| default.clone()),
            ),
            FieldOf::Bool { .. }
            | FieldOf::Checks
            | FieldOf::Texts
            | FieldOf::Text
            | FieldOf::Names => None,
        }
    }

    /// The text strings a texts field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn text_values(&self, held: Option<&FieldValue>) -> BTreeSet<String> {
        match &self.0 {
            FieldOf::Texts => held.and_then(FieldValue::strings).unwrap_or_default(),
            FieldOf::Bool { .. }
            | FieldOf::Checks
            | FieldOf::Choice { .. }
            | FieldOf::Text
            | FieldOf::Names => BTreeSet::new(),
        }
    }

    /// The text string a text field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn text_value<'a>(&self, held: Option<&'a FieldValue>) -> &'a str {
        match &self.0 {
            FieldOf::Text => held.and_then(FieldValue::string).unwrap_or(""),
            FieldOf::Bool { .. }
            | FieldOf::Checks
            | FieldOf::Choice { .. }
            | FieldOf::Texts
            | FieldOf::Names => "",
        }
    }

    /// The resolved design parts a names field holds where a deliverable holds `held` in it, else empty.
    pub(crate) fn name_values(&self, held: Option<&FieldValue>) -> BTreeSet<PartKey> {
        match &self.0 {
            FieldOf::Names => held.and_then(FieldValue::parts).unwrap_or_default(),
            FieldOf::Bool { .. }
            | FieldOf::Checks
            | FieldOf::Choice { .. }
            | FieldOf::Texts
            | FieldOf::Text => BTreeSet::new(),
        }
    }
}
