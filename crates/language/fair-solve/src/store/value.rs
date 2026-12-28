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
        Opaque(class.map_or(Token::Lone(t), Token::Class))
    }

    /// The value of the term `t` no question met, unlike every other.
    pub(crate) fn lone(t: TermId) -> Opaque {
        Opaque(Token::Lone(t))
    }
}

impl Value {
    /// An opaque value.
    pub(crate) const fn opaque(value: Opaque) -> Value {
        Value::Any(value)
    }

    /// How many values it is written with, itself among them.
    pub(crate) fn nodes(&self) -> u64 {
        let held: u64 = match self {
            Value::Bool(_) | Value::Num(_) | Value::Fin(_) | Value::Any(_) | Value::Char(_) => 0,
            Value::Set(members) => members.iter().map(Value::nodes).sum(),
            Value::Seq(elements) => elements.iter().map(Value::nodes).sum(),
            Value::Map(pairs) => (pairs.iter())
                .map(|(key, value)| key.nodes() + value.nodes())
                .sum(),
            Value::Data(data) => data.fields.iter().map(Value::nodes).sum(),
        };
        held + 1
    }

    /// The int.
    pub(crate) fn int(n: i128) -> Value {
        Value::Num(Rational::from(n))
    }

    /// The number it is, none for any other value.
    pub(crate) const fn as_num(&self) -> Option<Rational> {
        if let Value::Num(n) = *self {
            Some(n)
        } else {
            None
        }
    }

    /// The set it is, none for any other value.
    pub(crate) const fn as_set(&self) -> Option<&BTreeSet<Value>> {
        if let Value::Set(members) = self {
            Some(members)
        } else {
            None
        }
    }

    /// The char it is, none for any other value.
    pub(crate) const fn as_char(&self) -> Option<char> {
        if let Value::Char(c) = *self {
            Some(c)
        } else {
            None
        }
    }

    /// The int it is, none for a fraction or any other value.
    pub(crate) fn as_int(&self) -> Option<i128> {
        self.as_num()?.as_int()
    }

    /// The elements of the sequence it is, none for any other value.
    pub(crate) fn as_seq(&self) -> Option<&[Value]> {
        if let Value::Seq(elements) = self {
            Some(elements)
        } else {
            None
        }
    }

    /// The text a sequence of chars is.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn as_text(&self) -> Option<String> {
        Self::seq_text(self.as_seq()?)
    }

    /// The text formed by a slice of char values, none if any element is not a char.
    #[must_use]
    pub fn seq_text(items: &[Value]) -> Option<String> {
        items.iter().map(Value::as_char).collect()
    }

    /// Whether a model gives the char only where no text written names
    /// one.
    #[must_use]
    pub fn unwritten(c: char) -> bool {
        (FIRST_UNWRITTEN..=LAST_UNWRITTEN).contains(&u32::from(c))
    }

    /// Whether it is a number or holds one, as an element, a member, a
    /// key, a value held or a field.
    pub(crate) fn holds_number(&self) -> bool {
        match self {
            Value::Num(_) => true,
            Value::Bool(_) | Value::Fin(_) | Value::Any(_) | Value::Char(_) => false,
            Value::Set(members) => members.iter().any(Value::holds_number),
            Value::Seq(elements) => elements.iter().any(Value::holds_number),
            Value::Map(pairs) => (pairs.iter()).any(|(k, v)| k.holds_number() || v.holds_number()),
            Value::Data(made) => made.fields.iter().any(Value::holds_number),
        }
    }

    /// What a variable or a function's result is where nothing fixes it.
    pub(crate) fn default(sort: Sort) -> Value {
        match sort.0 {
            SortForm::Bool => Value::Bool(false),
            SortForm::Num(_) | SortForm::Time => Value::Num(Rational::from(0)),
            SortForm::Fin(_) => Value::Fin(0),
            SortForm::Any(_) => Value::Any(Opaque(Token::Default)),
            SortForm::Set(_) => Value::Set(BTreeSet::new()),
            SortForm::Char => Value::Char(unwritten(0)),
            SortForm::Seq(_) => Value::Seq(Vec::new()),
            SortForm::Map(_) => Value::Map(BTreeMap::new()),
        }
    }

    /// Whether it is a value of a data sort, whole, or holds one.
    pub(crate) fn holds_data(&self) -> bool {
        match self {
            Value::Data(_) => true,
            Value::Set(members) => members.iter().any(Value::holds_data),
            Value::Seq(elements) => elements.iter().any(Value::holds_data),
            Value::Map(pairs) => {
                (pairs.iter()).any(|(key, held)| key.holds_data() || held.holds_data())
            }
            Value::Bool(_) | Value::Num(_) | Value::Fin(_) | Value::Any(_) | Value::Char(_) => {
                false
            }
        }
    }

    /// A value of the term's sort no fact names: an opaque value no
    /// question met is unlike every other.
    pub(crate) fn unknown(sort: Sort, t: TermId) -> Value {
        match sort.0 {
            SortForm::Any(_) => Value::opaque(Opaque::lone(t)),
            SortForm::Bool
            | SortForm::Num(_)
            | SortForm::Fin(_)
            | SortForm::Set(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => Value::default(sort),
        }
    }
}

/// A char of a model that no text written names: one of the private use
/// area, by a number that tells it from the others.
pub(crate) fn unwritten(n: usize) -> char {
    const COUNT: u32 = LAST_UNWRITTEN - FIRST_UNWRITTEN;
    let at = u32::try_from(n % (COUNT as usize)).unwrap_or(0);
    char::from_u32(FIRST_UNWRITTEN + at).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The first char a model gives where no text names one.
const FIRST_UNWRITTEN: u32 = 0xF_0000;

/// The last such char.
const LAST_UNWRITTEN: u32 = 0xF_FFFE;
