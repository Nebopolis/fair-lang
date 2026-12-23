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
        FieldValue(FieldHeld::Names(parts))
    }

    /// The value as a made line writes it.
    pub(crate) fn made(&self) -> MadeValue {
        match &self.0 {
            FieldHeld::Bool(truth) => MadeValue::truth(*truth),
            FieldHeld::Checks(codes) => MadeValue::set(codes.iter().map(Self::made_code).collect()),
            FieldHeld::Choice(variant) => MadeValue::name(variant.clone()),
            FieldHeld::Texts(items) => {
                MadeValue::set(items.iter().map(|s| MadeValue::text(s)).collect())
            }
            FieldHeld::Text(text) => MadeValue::text(text),
            FieldHeld::Names(_) => MadeValue::empty_set(),
        }
    }

    /// One code as `word` or `word.code`.
    fn made_code(code: &CheckCode) -> MadeValue {
        let spelled = code.to_string();
        let mut names = spelled.split('.').filter_map(|word| word.parse().ok());
        let head = names
            .next()
            .map_or_else(MadeValue::empty_set, MadeValue::name);
        names.fold(head, MadeValue::field)
    }

    /// The truth it holds, where it holds one.
    pub(crate) const fn truth(&self) -> Option<bool> {
        match self.0 {
            FieldHeld::Bool(truth) => Some(truth),
            FieldHeld::Checks(_)
            | FieldHeld::Choice(_)
            | FieldHeld::Texts(_)
            | FieldHeld::Text(_)
            | FieldHeld::Names(_) => None,
        }
    }

    /// The check codes it holds, where it holds a set of them.
    pub(crate) fn codes(&self) -> Option<BTreeSet<CheckCode>> {
        match &self.0 {
            FieldHeld::Checks(codes) => Some(codes.clone()),
            FieldHeld::Bool(_)
            | FieldHeld::Choice(_)
            | FieldHeld::Texts(_)
            | FieldHeld::Text(_)
            | FieldHeld::Names(_) => None,
        }
    }

    /// The choice variant it holds, where it holds one.
    pub(crate) const fn variant(&self) -> Option<&Name> {
        match &self.0 {
            FieldHeld::Choice(variant) => Some(variant),
            FieldHeld::Bool(_)
            | FieldHeld::Checks(_)
            | FieldHeld::Texts(_)
            | FieldHeld::Text(_)
            | FieldHeld::Names(_) => None,
        }
    }

    /// The text strings it holds, where it holds a set of them.
    pub(crate) fn strings(&self) -> Option<BTreeSet<String>> {
        match &self.0 {
            FieldHeld::Texts(items) => Some(items.clone()),
            FieldHeld::Bool(_)
            | FieldHeld::Checks(_)
            | FieldHeld::Choice(_)
            | FieldHeld::Text(_)
            | FieldHeld::Names(_) => None,
        }
    }

    /// The text string it holds, where it holds one.
    pub(crate) fn string(&self) -> Option<&str> {
        match &self.0 {
            FieldHeld::Text(text) => Some(text.as_str()),
            FieldHeld::Bool(_)
            | FieldHeld::Checks(_)
            | FieldHeld::Choice(_)
            | FieldHeld::Texts(_)
            | FieldHeld::Names(_) => None,
        }
    }

    /// The resolved design parts it holds, where it holds a set of names.
    pub(crate) fn parts(&self) -> Option<BTreeSet<PartKey>> {
        match &self.0 {
            FieldHeld::Names(parts) => Some(parts.clone()),
            FieldHeld::Bool(_)
            | FieldHeld::Checks(_)
            | FieldHeld::Choice(_)
            | FieldHeld::Texts(_)
            | FieldHeld::Text(_) => None,
        }
    }
}
