//! A value a term takes in a model.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::Rational;

use super::sort::held::Sort;
use super::sort::{SortForm, TermId};

/// A value a term takes in a model.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Value {
    /// True or false.
    Bool(bool),
    /// A number. An int term's value is an int.
    Num(Rational),
    /// A value of a finite sort, by its place among the sort's values.
    Fin(u32),
    /// A value of an opaque sort.
    Any(Opaque),
    /// A finite set, by its members.
    Set(BTreeSet<Value>),
    /// One char of a text.
    Char(char),
    /// A sequence, by its elements in order: a text's are chars.
    Seq(Vec<Value>),
    /// A finite map, by the value it holds under each key.
    Map(BTreeMap<Value, Value>),
    /// A value of a data sort, whole.
    Data(DataValue),
}

/// A value of a data sort: its variant, by its place among the sort's
/// variants, and the value of each field of that variant, in order.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DataValue {
    /// The variant's place.
    pub variant: usize,
    /// Each field's value.
    pub fields: Vec<Value>,
}

/// A value of an opaque sort. Two terms are one value exactly where their
/// values are equal, and nothing else is known of one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Opaque(Token);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Token {
    /// What a function gives where its table has no row.
    Default,
    /// The class equality holds the term in.
    Class(usize),
    /// The value of a term equality never met.
    Lone(TermId),
}

impl Opaque {
    /// The value of the term `t` that equality holds in `class`, or never
    /// met.
    pub(crate) fn of(class: Option<usize>, t: TermId) -> Opaque {
        todo!()
    }

    /// The value of the term `t` no question met, unlike every other.
    pub(crate) fn lone(t: TermId) -> Opaque {
        todo!()
    }
}

impl Value {
    /// An opaque value.
    pub(crate) const fn opaque(value: Opaque) -> Value {
        todo!()
    }

    /// The int.
    pub(crate) fn int(n: i128) -> Value {
        todo!()
    }

    /// The number it is, none for any other value.
    pub(crate) const fn as_num(&self) -> Option<Rational> {
        todo!()
    }

    /// The set it is, none for any other value.
    pub(crate) const fn as_set(&self) -> Option<&BTreeSet<Value>> {
        todo!()
    }

    /// The char it is, none for any other value.
    pub(crate) const fn as_char(&self) -> Option<char> {
        todo!()
    }

    /// The int it is, none for a fraction or any other value.
    pub(crate) fn as_int(&self) -> Option<i128> {
        todo!()
    }

    /// The elements of the sequence it is, none for any other value.
    pub(crate) fn as_seq(&self) -> Option<&[Value]> {
        todo!()
    }

    /// The text a sequence of chars is.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn as_text(&self) -> Option<String> {
        todo!()
    }

    /// The text formed by a slice of char values, none if any element is not a char.
    #[must_use]
    pub fn seq_text(items: &[Value]) -> Option<String> {
        todo!()
    }

    /// Whether a model gives the char only where no text written names
    /// one.
    #[must_use]
    pub fn unwritten(c: char) -> bool {
        todo!()
    }

    /// Whether it is a number or holds one, as an element, a member, a
    /// key, a value held or a field.
    pub(crate) fn holds_number(&self) -> bool {
        todo!()
    }

    /// What a variable or a function's result is where nothing fixes it.
    pub(crate) fn default(sort: Sort) -> Value {
        todo!()
    }

    /// A value of the term's sort no fact names: an opaque value no
    /// question met is unlike every other.
    pub(crate) fn unknown(sort: Sort, t: TermId) -> Value {
        todo!()
    }
}

/// A char of a model that no text written names: one of the private use
/// area, by a number that tells it from the others.
pub(crate) fn unwritten(n: usize) -> char {
    todo!()
}

/// The first char a model gives where no text names one.
const FIRST_UNWRITTEN: u32 = 0xF_0000;

/// The last such char.
const LAST_UNWRITTEN: u32 = 0xF_FFFE;
