//! What a deliverable's field holds, sealed.

use std::collections::BTreeSet;

use fair_base::{Is, Name, PartKey};
use fair_names::codes::CheckCode;
use fair_syntax::MadeValue;

#[derive(Clone, Debug, PartialEq, Eq, Is)]
#[is(on = FieldValue)]
enum FieldHeld {
    /// A truth.
    #[is(built)]
    Bool(bool),
    /// A set of check codes.
    #[is(built)]
    Checks(BTreeSet<CheckCode>),
    /// An enumerated choice variant.
    #[is(built)]
    Choice(Name),
    /// A set of text strings.
    #[is(built)]
    Texts(BTreeSet<String>),
    /// A single text string.
    #[is(built)]
    Text(String),
    /// A set of resolved design parts (`set[NAME]`).
    Names(BTreeSet<PartKey>),
}

/// What a deliverable's field holds, by its field's type.
#[derive(Clone, Debug)]
pub struct FieldValue(FieldHeld);

impl FieldValue {
    /// A field value holding resolved design parts (`set[NAME]`).
    pub(crate) const fn names(parts: BTreeSet<PartKey>) -> FieldValue {
        todo!()
    }

    /// The value as a made line writes it.
    pub(crate) fn made(&self) -> MadeValue {
        todo!()
    }

    /// One code as `word` or `word.code`.
    fn made_code(code: &CheckCode) -> MadeValue {
        todo!()
    }

    /// The truth it holds, where it holds one.
    pub(crate) const fn truth(&self) -> Option<bool> {
        todo!()
    }

    /// The check codes it holds, where it holds a set of them.
    pub(crate) fn codes(&self) -> Option<BTreeSet<CheckCode>> {
        todo!()
    }

    /// The choice variant it holds, where it holds one.
    pub(crate) const fn variant(&self) -> Option<&Name> {
        todo!()
    }

    /// The text strings it holds, where it holds a set of them.
    pub(crate) fn strings(&self) -> Option<BTreeSet<String>> {
        todo!()
    }

    /// The text string it holds, where it holds one.
    pub(crate) fn string(&self) -> Option<&str> {
        todo!()
    }

    /// The resolved design parts it holds, where it holds a set of names.
    pub(crate) fn parts(&self) -> Option<BTreeSet<PartKey>> {
        todo!()
    }
}
