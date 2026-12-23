//! What a read of a member asks for.

use fair_base::{Cited, CitedText, Name};

use super::{Fields, LayoutMember};
use crate::symbols::{FieldId, Group, RecordId, Symbols};

/// What a read of a member asks for: the member by the name written, or
/// the field its line resolved. The stage that reads it writes one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemberKey<'n> {
    /// The member by the name written.
    Name(&'n Name),
    /// The field its line resolved.
    Field(FieldId),
}

impl MemberKey<'_> {
    /// Whether `field` is the member it asks for.
    #[must_use]
    pub fn names(self, field: FieldId, symbols: &Symbols) -> bool {
        match self {
            MemberKey::Name(name) => symbols.get(field.symbol()).name() == name,
            MemberKey::Field(asked) => field == asked,
        }
    }

    /// The member it asks for among those `laid` lays out.
    #[must_use]
    pub(crate) fn laid(self, laid: &Fields) -> Option<&LayoutMember<FieldId, RecordId>> {
        match self {
            MemberKey::Name(name) => laid.named(name),
            MemberKey::Field(field) => laid.member(field),
        }
    }

    /// The member as a message cites or spells it: a resolved field by its path,
    /// and a written name in backquotes.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            MemberKey::Name(name) => CitedText::new().text("`").text(name.as_str()).text("`"),
            MemberKey::Field(field) => CitedText::new().cite(symbols.path(field.symbol())),
        }
    }
}
