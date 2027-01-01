//! Values: what a term means where it computes, and every reason it may
//! not. A value is one of a few forms, which are public data: a writer
//! names the form it makes. A record or a variant is made by a checked
//! constructor, so it holds each field of its layout once and in order, a
//! set holds each member once, and two values are equal exactly when they
//! are the same value. The forms are written once, over the texts they
//! hold: a value outside the evaluator holds texts, and one
//! inside it may hold a template with a hole wherever a text may stand.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fair_base::{Cited, CitedText, Decimal, Digits, Name, Parts, Sign};
use fair_lang_base::{Diagnosed, Leaf, MapParts, NumError, Rational, Reported};
use fair_syntax::{LiteralPart, NodeRef, TextOf};

use fair_names::codes::CheckCode;
use fair_names::layout::{Fields, LaidOut, Layouts};
use fair_names::symbols::{
    AliasId, FieldId, FieldOwner, Group as _, Holder, OfHolder as _, RecordId, Sym, Symbols,
    VariantId,
};

use fair_types::SignedFiles;
use fair_types::kind::{Base, NoVar, RefValue, TyForm, TyId, Types, kinds};
use fair_types::num::NumBase;
use fair_types::provide::Provisions;
use fair_types::ways::Plain;

/// The type two values are compared at. Elaboration writes one into each
/// comparison and membership it builds, so its cases are public.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum Common<V = NoVar> {
    /// Both sides are read as this type.
    At(TyId<V>),
    /// Both sides are read as this record, and the two are equal where
    /// each of these fields is: every field of the record, and no other
    /// field either value has.
    Fields {
        /// The record's type.
        at: TyId<V>,
        /// The fields compared.
        fields: Box<[FieldId]>,
    },
}

impl<V> Common<V> {
    /// The type both sides are read as.
    #[must_use]
    pub const fn ty(&self) -> TyId<V> {
        match self {
            Common::At(ty) | Common::Fields { at: ty, .. } => *ty,
        }
    }
}

/// What a value that only equals or differs is a value of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OpaqueKind {
    /// This opaque type.
    Type(AliasId),
    /// An interface, whichever it is, where no term says the provider: what
    /// an op answers of it, the run gives.
    Interface,
    /// A reference whose value is none of the nodes written in the goal.
    Reference,
}

/// A value of an opaque type, an interface or a reference, which only equals or
/// differs, by its place among those values one run holds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Opaque {
    of: OpaqueKind,
    /// Its place among the values of `of` that one run holds.
    nth: u32,
}

impl Opaque {
    /// The `nth` value of `of` in one run.
    #[must_use]
    pub const fn new(of: OpaqueKind, nth: u32) -> Opaque {
        Opaque { of, nth }
    }

    /// What it is a value of.
    #[must_use]
    pub const fn of(&self) -> OpaqueKind {
        self.of
    }
}

/// A value of a type that provides an interface, read as a value of
/// the interface through the provisions it was made from: equal to
/// another where the provisions, the types they are read at and the values
/// are each one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ProvidedValue<T> {
    /// The provisions the value was made from.
    pub through: Provisions,
    /// The provider's type, where a definition of the provisions rests on
    /// what its type parameters stand for.
    pub at: Option<TyId>,
    /// The provider's value.
    pub value: Box<ValueOf<T>>,
}

/// A member of a record or an enum by the path that reaches it from there:
/// one field, the fields of a path in order, or one function. Two members
/// are one where their paths are one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct MemberPath(Box<[Sym]>);

impl MemberPath {
    /// The member `steps` reach, none where there is no step.
    #[must_use]
    pub fn new(steps: impl IntoIterator<Item = Sym>) -> Option<MemberPath> {
        let steps: Box<[Sym]> = steps.into_iter().collect();
        (!steps.is_empty()).then_some(MemberPath(steps))
    }

    /// Each step, from the record or enum the path starts at.
    #[must_use]
    pub fn steps(&self) -> &[Sym] {
        &self.0
    }

    /// The last step, whose name the member is written under.
    #[must_use]
    pub fn last(&self) -> Sym {
        // `new` keeps no path of no step.
        self.0[self.0.len() - 1]
    }

    /// The path as it is written, `keeper.name`.
    #[must_use]
    pub fn written(&self, symbols: &Symbols) -> String {
        let names: Vec<&str> = (self.0.iter())
            .map(|step| symbols.get(*step).name().as_str())
            .collect();
        names.join(".")
    }

    /// The path as a message says it, as it is written.
    #[must_use]
    pub fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        CitedText::new().text(&self.written(symbols))
    }
}

/// A value whose texts are `T`, in the one form it is. A number is one
/// exact [`Rational`] whatever its type: a span of time and a quantity are
/// counts of their root unit, and the unit and whether it is an int are the
/// term's type. An optional is `none` or the value it holds, which is no
/// optional. The forms are public data: a writer names the form it makes,
/// and a reader matches the one form its term's type fixes, or asks
/// fair-value the question. A record is made by [`PartialOf::record`], which
/// lays its fields out, and a variant by [`ValueOf::variant`] or, with no
/// field, [`ValueOf::fieldless`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ValueOf<T> {
    /// `true` or `false`.
    Truth(bool),
    /// A number.
    Num(Rational),
    /// A text, or a path.
    Text(T),
    /// `none`.
    None,
    /// A record with each field of its layout, in order.
    Record(FieldValues<RecordId, ValueOf<T>>),
    /// A variant with each field it carries, in order.
    Variant(FieldValues<VariantId, ValueOf<T>>),
    /// A list.
    List(Box<[ValueOf<T>]>),
    /// A set, in the order of its members.
    Set(BTreeSet<ValueOf<T>>),
    /// A map, in the order of its keys.
    Map(BTreeMap<ValueOf<T>, ValueOf<T>>),
    /// A fixed-arity tuple of two or more values.
    Tuple(Box<[ValueOf<T>]>),
    /// A node of the design: a declaration, or a line that declares no
    /// symbol, such as a flow.
    Node(Holder),
    /// A member of a record or an enum, a `member[…]`'s value.
    Member(MemberPath),
    /// A type as a value.
    Type(TyId),
    /// A check kind or code as a value.
    Check(CheckCode),
    /// A value of an opaque type, or of an interface whose provider no term
    /// says.
    Opaque(Opaque),
    /// A provider's value read as a value of an interface.
    Provided(ProvidedValue<T>),
}

/// A value as a reader outside the evaluator meets it: its texts are texts.
pub type EvalValue = ValueOf<Box<str>>;

/// A literal text or numeric value extracted from a value or collection of values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Literal<'a> {
    /// A text literal.
    Text(&'a str),
    /// A numeric literal.
    Num(Rational),
}

impl std::fmt::Display for Literal<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Literal::Text(text) => f.write_str(text),
            Literal::Num(n) => match n.as_int() {
                Some(int) => write!(f, "{int}"),
                None => write!(f, "{}/{}", n.numer(), n.denom()),
            },
        }
    }
}

impl EvalValue {
    /// An optional text value: `Some(None)` for `none`, `Some(Some(text))` for a text,
    /// and `None` for any other form.
    #[must_use]
    pub fn optional_text(&self) -> Option<Option<&str>> {
        match self {
            ValueOf::None => Some(None),
            ValueOf::Text(text) => Some(Some(text)),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// The literal text or numeric values this value states (directly, or every
    /// member of a list or set of them). `None` if the value holds any other form.
    #[must_use]
    pub fn literals(&self) -> Option<Vec<Literal<'_>>> {
        fn collect<'a>(value: &'a EvalValue, out: &mut Vec<Literal<'a>>) -> Option<()> {
            match value {
                ValueOf::Text(text) => out.push(Literal::Text(text)),
                ValueOf::Num(n) => out.push(Literal::Num(*n)),
                ValueOf::List(items) => {
                    for item in items {
                        collect(item, out)?;
                    }
                }
                ValueOf::Set(items) => {
                    for item in items {
                        collect(item, out)?;
                    }
                }
                ValueOf::Truth(_)
                | ValueOf::None
                | ValueOf::Record(_)
                | ValueOf::Variant(_)
                | ValueOf::Map(_)
                | ValueOf::Tuple(_)
                | ValueOf::Node(_)
                | ValueOf::Member(_)
                | ValueOf::Type(_)
                | ValueOf::Check(_)
                | ValueOf::Opaque(_)
                | ValueOf::Provided(_) => return None,
            }
            Some(())
        }
        let mut out = Vec::new();
        collect(self, &mut out)?;
        Some(out)
    }

    /// Gives `each` every field of a record or a variant the value is or holds,
    /// with what it holds.
    pub fn each_field<'v>(&'v self, each: &mut impl FnMut(FieldId, &'v EvalValue)) {
        match self {
            ValueOf::Record(FieldValues { fields, .. })
            | ValueOf::Variant(FieldValues { fields, .. }) => {
                for (field, value) in fields {
                    each(*field, value);
                    value.each_field(each);
                }
            }
            ValueOf::List(items) | ValueOf::Tuple(items) => {
                for item in items {
                    item.each_field(each);
                }
            }
            ValueOf::Set(items) => {
                for item in items {
                    item.each_field(each);
                }
            }
            ValueOf::Map(pairs) => {
                for (key, value) in pairs {
                    key.each_field(each);
                    value.each_field(each);
                }
            }
            ValueOf::Provided(provided) => provided.value.each_field(each),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_) => {}
        }
    }
}

/// The fields of the record or the variant `K`, each once and in the order
/// of its layout, with the record or variant they are laid out for, each
/// holding a `V`. Only this module lays them out, so no value pairs one
/// record's fields with another's id.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FieldValues<K, V = EvalValue> {
    of: K,
    fields: Box<[(FieldId, V)]>,
}

impl<K: Copy, V> FieldValues<K, V> {
    /// The record or variant the fields are laid out for.
    #[must_use]
    pub fn of(&self) -> K {
        self.of
    }
}

impl<K, V> FieldValues<K, V> {
    /// The value of the field `field`, where it has one.
    #[must_use]
    pub fn get(&self, field: FieldId) -> Option<&V> {
        self.fields
            .iter()
            .find(|(one, _)| *one == field)
            .map(|(_, v)| v)
    }

    /// Every `(field, value)` pair in layout order.
    pub fn iter(&self) -> impl Iterator<Item = (FieldId, &V)> {
        self.fields.iter().map(|(field, value)| (*field, value))
    }

    /// The same fields, each holding what `each` makes of its value, or
    /// the first error it gives.
    fn try_map<W, E>(
        self,
        mut each: impl FnMut(V) -> Result<W, E>,
    ) -> Result<FieldValues<K, W>, E> {
        let fields = self.fields.into_vec().into_iter();
        Ok(FieldValues {
            of: self.of,
            fields: fields
                .map(|(field, value)| Ok((field, each(value)?)))
                .collect::<Result<_, E>>()?,
        })
    }
}

/// `given` in the order `order`, where it has each of them once and no other.
fn laid_out<V: Clone>(
    order: &[FieldId],
    given: impl IntoIterator<Item = (FieldId, V)>,
) -> Option<Box<[(FieldId, V)]>> {
    let mut slots: Vec<Option<V>> = vec![None; order.len()];
    for (field, value) in given {
        let slot = order.iter().position(|one| *one == field)?;
        if slots[slot].replace(value).is_some() {
            return None;
        }
    }
    let each = order.iter().zip(slots);
    each.map(|(field, value)| Some((*field, value?))).collect()
}

/// The order of a record's fields in its layout.
fn field_order(of: RecordId, layouts: &Layouts) -> Result<Vec<FieldId>, NoValue> {
    match layouts.fields_of(of) {
        Some(Ok(fields)) => Ok(fields.collect()),
        Some(Err(why)) => Err(NoValue::Error(why.clone())),
        None => Err(NoValue::Fault(CheckerFault::Mislaid(of.symbol()))),
    }
}

impl<T> ValueOf<T> {
    /// The check kind or code, none for any other form.
    #[must_use]
    pub const fn as_check(&self) -> Option<CheckCode> {
        match self {
            ValueOf::Check(code) => Some(*code),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// The truth value, none for any other form.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            ValueOf::Truth(holds) => Some(*holds),
            ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// The numeric value, none for any other form.
    #[must_use]
    pub const fn as_num(&self) -> Option<Rational> {
        match self {
            ValueOf::Num(n) => Some(*n),
            ValueOf::Truth(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// Whether it is a value of an interface: a provider's read through its
    /// provisions, or one whose provider no term says.
    #[must_use]
    pub(crate) const fn of_interface(&self) -> bool {
        match self {
            ValueOf::Provided(_) => true,
            ValueOf::Opaque(opaque) => matches!(opaque.of, OpaqueKind::Interface),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_) => false,
        }
    }

    /// The declaration it names: the variant it is a case of, or the
    /// declaration a reflected node is.
    #[must_use]
    pub fn named(&self) -> Option<Sym> {
        match self {
            ValueOf::Variant(fields) => Some(fields.of.symbol()),
            ValueOf::Node(holder) => Sym::of_holder(*holder),
            ValueOf::Member(_)
            | ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// Whether two values of this form only compare equal or different:
    /// reflected nodes, members and types, `none`, opaque values, and interface
    /// values (provided or not).
    #[must_use]
    pub const fn compares_by_identity(&self) -> bool {
        match self {
            ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::None
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => true,
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_) => false,
        }
    }

    /// The field `field` of a record or a variant, where it has one.
    #[must_use]
    pub fn field(&self, field: FieldId) -> Option<&ValueOf<T>> {
        match self {
            ValueOf::Record(fields) => fields.get(field),
            ValueOf::Variant(fields) => fields.get(field),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// The `index`-th element of this tuple, or `None` when not a tuple or out of bounds.
    #[must_use]
    pub fn tuple_index(&self, index: usize) -> Option<&ValueOf<T>> {
        match self {
            ValueOf::Tuple(items) => items.get(index),
            _ => None,
        }
    }

    /// The same value with each text what `each` makes of it, or the first
    /// error it gives: the one walk from one form of text to another.
    ///
    /// Written as an exhaustive by-value match rather than through `MapParts`
    /// so it moves texts and sub-values without cloning (under `MapParts`,
    /// `Box<str>` is a `Leaf` and every field is borrowed and cloned), and the
    /// compiler rejects any new variant until this match handles it.
    ///
    /// # Errors
    /// The first text, in the order of the value's parts, `each` refuses.
    pub(crate) fn texts<U: Ord, E>(
        self,
        each: &mut impl FnMut(T) -> Result<U, E>,
    ) -> Result<ValueOf<U>, E> {
        Ok(match self {
            ValueOf::Truth(truth) => ValueOf::Truth(truth),
            ValueOf::Num(n) => ValueOf::Num(n),
            ValueOf::Text(text) => ValueOf::Text(each(text)?),
            ValueOf::None => ValueOf::None,
            ValueOf::Record(fields) => ValueOf::Record(fields.try_map(|one| one.texts(each))?),
            ValueOf::Variant(fields) => ValueOf::Variant(fields.try_map(|one| one.texts(each))?),
            ValueOf::List(items) => ValueOf::List(
                (items.into_vec().into_iter())
                    .map(|one| one.texts(each))
                    .collect::<Result<_, E>>()?,
            ),
            ValueOf::Set(items) => ValueOf::Set(
                (items.into_iter())
                    .map(|one| one.texts(each))
                    .collect::<Result<_, E>>()?,
            ),
            ValueOf::Map(pairs) => ValueOf::Map(
                (pairs.into_iter())
                    .map(|(key, value)| Ok((key.texts(each)?, value.texts(each)?)))
                    .collect::<Result<_, E>>()?,
            ),
            ValueOf::Tuple(items) => ValueOf::Tuple(
                (items.into_vec().into_iter())
                    .map(|one| one.texts(each))
                    .collect::<Result<_, E>>()?,
            ),
            ValueOf::Node(node) => ValueOf::Node(node),
            ValueOf::Member(path) => ValueOf::Member(path),
            ValueOf::Type(ty) => ValueOf::Type(ty),
            ValueOf::Check(code) => ValueOf::Check(code),
            ValueOf::Opaque(opaque) => ValueOf::Opaque(opaque),
            ValueOf::Provided(provided) => ValueOf::Provided(ProvidedValue {
                through: provided.through,
                at: provided.at,
                value: Box::new(provided.value.texts(each)?),
            }),
        })
    }
}

impl<T: Clone> ValueOf<T> {
    /// The record `of` laid out from `layouts`, with the value of each field
    /// from `given`.
    ///
    /// # Errors
    /// `of` has no sound layout, or `given` lacks a field of the layout, or has
    /// one twice or one the layout does not.
    pub fn record(
        of: RecordId,
        layouts: &Layouts,
        given: impl IntoIterator<Item = (FieldId, ValueOf<T>)>,
    ) -> Result<ValueOf<T>, NoValue> {
        let order = field_order(of, layouts)?;
        let fields =
            laid_out(&order, given).ok_or(NoValue::Fault(CheckerFault::Mislaid(of.symbol())))?;
        Ok(ValueOf::Record(FieldValues { of, fields }))
    }

    /// The variant `of` that carries no field, checked against `layouts`.
    ///
    /// # Errors
    /// `of` carries fields in `layouts`.
    pub fn fieldless(of: VariantId, layouts: &Layouts) -> Result<ValueOf<T>, NoValue> {
        if layouts.carries(of) {
            return Err(NoValue::Fault(CheckerFault::Mislaid(of.symbol())));
        }
        Ok(ValueOf::Variant(FieldValues {
            of,
            fields: Box::default(),
        }))
    }

    /// The variant `of`, with its fields laid out from `layouts` and each
    /// field's value from `given`.
    ///
    /// # Errors
    /// `given` lacks a field of `of`, or has one twice or one more, or the
    /// variant's layout is an error.
    pub fn variant(
        of: VariantId,
        layouts: &Layouts,
        given: impl IntoIterator<Item = (FieldId, ValueOf<T>)>,
    ) -> Result<ValueOf<T>, NoValue> {
        let order = match layouts.payload_fields(of) {
            Some(Ok(fields)) => fields.collect::<Vec<_>>(),
            Some(Err(why)) => return Err(NoValue::Error(why.clone())),
            None => return Err(NoValue::Fault(CheckerFault::Mislaid(of.symbol()))),
        };
        let fields =
            laid_out(&order, given).ok_or(NoValue::Fault(CheckerFault::Mislaid(of.symbol())))?;
        Ok(ValueOf::Variant(FieldValues { of, fields }))
    }
}

impl EvalValue {
    /// Whether it is made of at most `most` parts, each value in it being one and each
    /// byte of a text.
    #[must_use]
    pub fn has_at_most(&self, most: usize) -> bool {
        let mut left = most;
        let mut todo = vec![self];
        while let Some(one) = todo.pop() {
            let bytes = match one {
                ValueOf::Text(text) => text.len(),
                _ => 0,
            };
            let Some(rest) = left.checked_sub(bytes + 1) else {
                return false;
            };
            left = rest;
            match one {
                ValueOf::Record(fields) => todo.extend(fields.iter().map(|(_, value)| value)),
                ValueOf::Variant(fields) => todo.extend(fields.iter().map(|(_, value)| value)),
                ValueOf::List(items) | ValueOf::Tuple(items) => todo.extend(items),
                ValueOf::Set(items) => todo.extend(items),
                ValueOf::Map(pairs) => {
                    todo.extend(pairs.iter().flat_map(|(key, value)| [key, value]));
                }
                ValueOf::Provided(provided) => todo.push(&provided.value),
                ValueOf::Truth(_)
                | ValueOf::Num(_)
                | ValueOf::Text(_)
                | ValueOf::None
                | ValueOf::Node(_)
                | ValueOf::Member(_)
                | ValueOf::Type(_)
                | ValueOf::Check(_)
                | ValueOf::Opaque(_) => {}
            }
        }
        true
    }
}

impl<T> ValueOf<T> {
    /// The members of a list or a set, in order, where it is one.
    #[must_use]
    pub fn members(&self) -> Option<Vec<&ValueOf<T>>> {
        match self {
            ValueOf::List(items) => Some(items.iter().collect()),
            ValueOf::Set(items) => Some(items.iter().collect()),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }

    /// Whether the value is the record or the variant `of`: its fields are
    /// laid out for that declaration.
    #[must_use]
    pub fn is_laid_for(&self, of: FieldOwner) -> bool {
        match self {
            ValueOf::Record(fields) => fields.of.symbol() == of.symbol(),
            ValueOf::Variant(fields) => fields.of.symbol() == of.symbol(),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => false,
        }
    }
}

impl<T: Ord> ValueOf<T> {
    /// Whether the value lies within `of`: a subset where both are sets,
    /// else equal.
    #[must_use]
    pub fn within(&self, of: &ValueOf<T>) -> bool {
        match (self, of) {
            (ValueOf::Set(child), ValueOf::Set(parent)) => child.is_subset(parent),
            _ => self == of,
        }
    }

    /// A collection of this one's form, a list or a set, holding
    /// `members`; none for a value that is no collection.
    #[must_use]
    pub fn with_members(&self, members: Vec<ValueOf<T>>) -> Option<ValueOf<T>> {
        match self {
            ValueOf::List(_) => Some(ValueOf::List(members.into())),
            ValueOf::Set(_) => Some(ValueOf::Set(members.into_iter().collect())),
            ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => None,
        }
    }
}

impl EvalValue {
    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self, signed: &SignedFiles) -> CitedText<Cited> {
        self.said_of(signed, None)
    }

    /// The value as a message says it, one of the type `ty` where that is known, which
    /// says that a number is a duration.
    #[must_use]
    pub fn said_of(&self, signed: &SignedFiles, ty: Option<TyId>) -> CitedText<Cited> {
        self.said_in(signed, ty, &BTreeSet::new())
    }

    /// The value as a message says it, with `...` in place of the fields `left`
    /// of each record and variant.
    #[must_use]
    pub fn said_but(&self, signed: &SignedFiles, left: &BTreeSet<FieldId>) -> CitedText<Cited> {
        self.said_in(signed, None, left)
    }

    fn said_in(
        &self,
        signed: &SignedFiles,
        ty: Option<TyId>,
        left: &BTreeSet<FieldId>,
    ) -> CitedText<Cited> {
        let (symbols, types) = (signed.names().symbols(), signed.types());
        let form = ty.map(|ty| types.kind(types.ty(ty).peel().id()));
        let of = |value: &EvalValue, ty: Option<TyId>| value.said_in(signed, ty, left);
        let member = match form {
            Some(TyForm::Listed(listed)) => Some(listed.of),
            _ => None,
        };
        let one = |value: &EvalValue| of(value, member);
        let field = |(field, value): &(FieldId, EvalValue)| {
            let said = || of(value, signed.sigs().of(*field).ok().copied());
            (*field, (!left.contains(field)).then(said))
        };
        match self {
            ValueOf::Truth(truth) => CitedText::new().text(if *truth { "true" } else { "false" }),
            ValueOf::Num(n) => CitedText::new().text(&match (form, n.as_int()) {
                (Some(TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Duration)))), Some(ms)) => {
                    duration(ms)
                }
                _ => n.to_string(),
            }),
            ValueOf::Text(text) => CitedText::new().text(&format!("{text:?}")),
            ValueOf::None => CitedText::new().text("none"),
            ValueOf::Record(given) => {
                said_fields(given.of.symbol(), given.fields.iter().map(field), symbols)
            }
            ValueOf::Variant(given) => {
                said_fields(given.of.symbol(), given.fields.iter().map(field), symbols)
            }
            ValueOf::List(items) => said_each("[", items.iter().map(one), "]"),
            ValueOf::Set(items) => said_each("{", items.iter().map(one), "}"),
            ValueOf::Map(pairs) => {
                let (key, held) = match form {
                    Some(TyForm::Map(map)) => (Some(map.key), Some(map.value)),
                    _ => (None, None),
                };
                let pair =
                    |(k, v): (&EvalValue, &EvalValue)| of(k, key).text(": ").then(&of(v, held));
                said_each("{", pairs.iter().map(pair), "}")
            }
            ValueOf::Tuple(items) => {
                let tys = match form {
                    Some(TyForm::Tuple(kinds::Tuple(tys))) => &tys[..],
                    _ => &[],
                };
                let nth = |(at, item)| of(item, tys.get(at).copied());
                said_each("(", items.iter().enumerate().map(nth), ")")
            }
            ValueOf::Node(node) => node.as_value(symbols),
            ValueOf::Member(path) => path.said(symbols),
            ValueOf::Type(ty) => types.said(*ty, symbols),
            ValueOf::Check(code) => CitedText::new().text(&code.to_string()),
            ValueOf::Opaque(opaque) => {
                let of = match opaque.of {
                    OpaqueKind::Type(of) => CitedText::new().cite(symbols.path(of.symbol())),
                    OpaqueKind::Interface => CitedText::new().text("provider"),
                    OpaqueKind::Reference => CitedText::new().text("reference"),
                };
                of.text("#").text(&opaque.nth.to_string())
            }
            ValueOf::Provided(provided) => one(&provided.value),
        }
    }
}

/// A duration of `ms` milliseconds, in the largest unit it is a whole number of.
#[must_use]
pub fn duration(ms: i128) -> String {
    let units = [
        (86_400_000, "d"),
        (3_600_000, "h"),
        (60_000, "m"),
        (1000, "s"),
    ];
    let (size, unit) = (units.into_iter())
        .find(|(size, _)| ms != 0 && ms % size == 0)
        .unwrap_or((1, "ms"));
    format!("{}{unit}", ms / size)
}

/// `of`, cited, with each of `fields` and the words of its value, or `of`
/// alone where it has none. Those with no words are left out, as `...` says.
fn said_fields(
    of: Sym,
    fields: impl ExactSizeIterator<Item = (FieldId, Option<CitedText<Cited>>)>,
    symbols: &Symbols,
) -> CitedText<Cited> {
    let out = CitedText::new().cite(symbols.path(of));
    if fields.len() == 0 {
        return out;
    }
    let mut is_whole = true;
    let shown = fields.filter_map(|(field, value)| {
        is_whole &= value.is_some();
        Some(
            (CitedText::new().cite(symbols.path(field)))
                .text(" = ")
                .then(&value?),
        )
    });
    let mut each: Vec<_> = shown.collect();
    if !is_whole {
        each.push(CitedText::new().text("..."));
    }
    out.then(&said_each(" { ", each.into_iter(), " }"))
}

/// Each of `items`, between commas, inside `open` and `close`.
fn said_each(
    open: &str,
    items: impl Iterator<Item = CitedText<Cited>>,
    close: &str,
) -> CitedText<Cited> {
    let mut out = CitedText::new().text(open);
    for (at, item) in items.enumerate() {
        if at > 0 {
            out = out.text(", ");
        }
        out = out.then(&item);
    }
    out.text(close)
}

impl<T> ValueOf<T> {
    /// Whether it is below `other`: none where either is no number and
    /// neither is `none`, and false where either is `none`.
    pub fn less(&self, other: &ValueOf<T>) -> Option<bool> {
        self.ordered(other, |low, high| low < high)
    }

    /// Whether it is no more than `other`: none where either is no number
    /// and neither is `none`, and false where either is `none`.
    pub fn at_most(&self, other: &ValueOf<T>) -> Option<bool> {
        self.ordered(other, |low, high| low <= high)
    }

    fn ordered(
        &self,
        other: &ValueOf<T>,
        by: impl FnOnce(Rational, Rational) -> bool,
    ) -> Option<bool> {
        if let (ValueOf::Num(l), ValueOf::Num(r)) = (self, other) {
            return Some(by(*l, *r));
        }
        // `none` is below and above nothing.
        (matches!(self, ValueOf::None) || matches!(other, ValueOf::None)).then_some(false)
    }

    /// The sum with `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no number, so it is unread at its type, or the sum leaves the range of exact numbers at `at`.
    pub fn add(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
    ) -> Result<ValueOf<T>, NoValue> {
        self.arithmetic(other, tys, at, |l, r| l.checked_add(r).map_err(Into::into))
    }

    /// The difference from `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no number, so it is unread at its type, or the difference leaves the range of exact numbers at `at`.
    pub fn sub(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
    ) -> Result<ValueOf<T>, NoValue> {
        self.arithmetic(other, tys, at, |l, r| l.checked_sub(r).map_err(Into::into))
    }

    /// The product with `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no number, so it is unread at its type, or the product leaves the range of exact numbers at `at`.
    pub fn mul(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
    ) -> Result<ValueOf<T>, NoValue> {
        self.arithmetic(other, tys, at, |l, r| l.checked_mul(r).map_err(Into::into))
    }

    /// The exact quotient by `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no number, so it is unread at its type, or `other` is zero or the quotient leaves the range of exact numbers at `at`.
    pub fn div(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
    ) -> Result<ValueOf<T>, NoValue> {
        self.arithmetic(other, tys, at, Rational::checked_div)
    }

    /// The negation of the number it is, whose term is of the type `ty`.
    ///
    /// # Errors
    /// It is no number, so it is unread at `ty`, or the negation leaves the range of exact numbers at `at`.
    pub fn neg(&self, ty: TyId, at: NodeRef) -> Result<ValueOf<T>, NoValue> {
        let n = self.number_at(ty)?;
        let negated = n.checked_neg().map_err(NumError::from);
        negated
            .map(ValueOf::Num)
            .map_err(|why| NoValue::Arith(why, at))
    }

    fn number_at(&self, ty: TyId) -> Result<Rational, NoValue> {
        match self {
            ValueOf::Num(n) => Ok(*n),
            ValueOf::Truth(_)
            | ValueOf::Text(_)
            | ValueOf::None
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_)
            | ValueOf::Node(_)
            | ValueOf::Member(_)
            | ValueOf::Type(_)
            | ValueOf::Check(_)
            | ValueOf::Opaque(_)
            | ValueOf::Provided(_) => Err(NoValue::Unread(ty)),
        }
    }

    fn arithmetic(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
        by: impl FnOnce(Rational, Rational) -> Result<Rational, NumError>,
    ) -> Result<ValueOf<T>, NoValue> {
        let (l, r) = (self.number_at(tys.0)?, other.number_at(tys.1)?);
        by(l, r)
            .map(ValueOf::Num)
            .map_err(|why| NoValue::Arith(why, at))
    }
}

impl<T: Ord + Clone> ValueOf<T> {
    /// The members it is, as a set: the members of a list or a set, unread at `ty` where it is neither.
    fn members_at(&self, ty: TyId) -> Result<BTreeSet<ValueOf<T>>, NoValue> {
        let members = self.members().ok_or(NoValue::Unread(ty))?;
        Ok(members.into_iter().cloned().collect())
    }

    /// The set of the members of either that `keeps` keeps, given whether
    /// the left holds the member and whether the right does.
    fn set_made(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        keeps: fn(bool, bool) -> bool,
    ) -> Result<ValueOf<T>, NoValue> {
        let (l, r) = (self.members_at(tys.0)?, other.members_at(tys.1)?);
        let kept = (l.union(&r)).filter(|value| keeps(l.contains(*value), r.contains(*value)));
        Ok(ValueOf::Set(kept.cloned().collect()))
    }

    /// The set of the members of both, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn union(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        self.set_made(other, tys, |left, right| left || right)
    }

    /// The set of the members of both, whose terms are of the types `tys`, that are in each.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn inter(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        self.set_made(other, tys, |left, right| left && right)
    }

    /// The set of its members that are not in `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn without(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        self.set_made(other, tys, |left, right| left && !right)
    }

    /// Whether each member of it is a member of `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn subset(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<bool, NoValue> {
        let (l, r) = (self.members_at(tys.0)?, other.members_at(tys.1)?);
        Ok(l.is_subset(&r))
    }

    /// The list of its members then those of `other`, where both are lists.
    ///
    /// # Errors
    /// Either is no list, so the concatenation is unread at `ty`, the type of its term.
    pub(crate) fn concat(&self, other: &ValueOf<T>, ty: TyId) -> Result<ValueOf<T>, NoValue> {
        let (ValueOf::List(l), ValueOf::List(r)) = (self, other) else {
            return Err(NoValue::Unread(ty));
        };
        Ok(ValueOf::List(l.iter().chain(r.iter()).cloned().collect()))
    }
}

impl<T: PartialEq + Ord + Clone> ValueOf<T> {
    /// Whether it is one of the type `ty`, without what its refinements
    /// ask: one match over the type's forms.
    ///
    /// # Errors
    /// The type's values are not ones a value is told apart by.
    pub fn is_of(&self, signed: &SignedFiles, ty: TyId) -> Result<bool, NoValue> {
        let value = self;
        Ok(match signed.types().kind(ty) {
            TyForm::Base(kinds::BaseOf(base)) => match base {
                Base::Bool => matches!(value, ValueOf::Truth(_)),
                Base::Num(num) => matches!(value, ValueOf::Num(n) if num.admits(n)),
                Base::Chars(_) => matches!(value, ValueOf::Text(_)),
            },
            TyForm::Quantity(_) => matches!(value, ValueOf::Num(_)),
            TyForm::Opaque(kinds::OpaqueTy(alias)) => {
                matches!(value, ValueOf::Opaque(o) if o.of == OpaqueKind::Type(*alias))
            }
            TyForm::None(_) => matches!(value, ValueOf::None),
            TyForm::Record(form) => record_of(value, form, (ty, signed))?,
            // A variant is of an enum subset that holds it, or of the arm it is.
            TyForm::Enum(form) => variant_of(value, &form.args, (ty, signed))?,
            TyForm::Arm(_) => variant_of(value, &[], (ty, signed))?,
            TyForm::Optional(form) => {
                matches!(value, ValueOf::None) || value.is_of(signed, form.0)?
            }
            TyForm::Listed(form) => match (form.kind.is_set(), value) {
                (true, ValueOf::Set(items)) => all_of(items, form.of, signed)?,
                (false, ValueOf::List(items)) => all_of(items, form.of, signed)?,
                (true | false, _) => false,
            },
            TyForm::Map(form) => {
                if let ValueOf::Map(pairs) = value {
                    all_of(pairs.keys(), form.key, signed)?
                        && all_of(pairs.values(), form.value, signed)?
                } else {
                    false
                }
            }
            TyForm::Tuple(kinds::Tuple(elems)) => tuple_of(value, elems, signed)?,
            TyForm::Sum(kinds::Sum(arms)) => {
                let mut any = false;
                for arm in arms {
                    any |= value.is_of(signed, *arm)?;
                }
                any
            }
            TyForm::Refined(form) => value.is_of(signed, form.of)?,
            TyForm::Param(_) => return Err(NoValue::Unread(ty)),
            // It is none of the nodes that the goal writes, so its kind is not known.
            TyForm::Ref(form)
                if matches!(form.value(), RefValue::Node | RefValue::Member)
                    && matches!(value, ValueOf::Opaque(o) if o.of == OpaqueKind::Reference) =>
            {
                true
            }
            TyForm::Ref(form) => match form {
                fair_types::kind::RefTy::Kind(kinds) => matches!(
                    value,
                    ValueOf::Node(holder) if holder.kind().is_some_and(|k| kinds.contains(&k))
                ),
                fair_types::kind::RefTy::Name(fair_types::kind::NameTarget::Values(records)) => {
                    let ValueOf::Node(holder) = value else {
                        return Ok(false);
                    };
                    let Some(declared) = holder
                        .declaration()
                        .and_then(|sym| signed.declared_ty(sym))
                        .and_then(|ty| signed.types().ty(ty).laid_out_by())
                    else {
                        return Ok(false);
                    };
                    let layouts = signed.names().layouts();
                    records.iter().any(|&record| {
                        declared == record
                            || matches!(
                                LaidOut::found(layouts, declared),
                                Some(Ok(laid)) if laid.taken(record).next().is_some()
                            )
                    })
                }
                _ => match form.value() {
                    RefValue::Node => matches!(value, ValueOf::Node(_)),
                    RefValue::Member => matches!(value, ValueOf::Member(_)),
                    RefValue::Type => matches!(value, ValueOf::Type(_)),
                    RefValue::Text => matches!(value, ValueOf::Text(_)),
                    RefValue::Check => matches!(value, ValueOf::Check(_)),
                    RefValue::Truth => matches!(value, ValueOf::Truth(_)),
                },
            },
            // A value of an interface is one a provider's coercion made, or a run's.
            TyForm::Met(_) => value.of_interface(),
            TyForm::Var(form) => match form.0 {},
            TyForm::Error(kinds::Error(why)) => return Err(NoValue::Error(why.clone())),
        })
    }
}

/// Whether `value` is of the record `form` of the type `ty`: it, or one
/// that takes its fields, each of the type `ty` gives it.
fn record_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    form: &kinds::RecordOf,
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    let ValueOf::Record(fields) = value else {
        return Ok(false);
    };
    let (is, layouts) = (fields.of, signed.names().layouts());
    let taken = form.of == is
        || match LaidOut::found(layouts, is) {
            Some(Ok(laid)) => laid.taken(form.of).next().is_some(),
            Some(Err(why)) => return Err(NoValue::Error(why.clone())),
            None => return Err(NoValue::Fault(CheckerFault::Mislaid(is.symbol()))),
        };
    // A record that takes no type gives a field one type in every value of it.
    if !taken || form.args.is_empty() {
        return Ok(taken);
    }
    let held = field_order(form.of, layouts)?.into_iter();
    fields_of(held.map(|field| (field, fields.get(field))), (ty, signed))
}

/// Whether `value` is a variant the type `ty` holds, at the type arguments
/// `args`, with each field it carries of the type `ty` gives it.
fn variant_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    args: &[TyId],
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    let ValueOf::Variant(fields) = value else {
        return Ok(false);
    };
    let symbols = signed.names().symbols();
    let held = signed.types().ty(ty).holds_variant(fields.of, symbols);
    if !held || args.is_empty() {
        return Ok(held);
    }
    let held = fields.iter().map(|(field, part)| (field, Some(part)));
    fields_of(held, (ty, signed))
}

/// Whether each of `held`, a field of a value of `ty` with what the value
/// holds there, is of the type `ty` gives the field.
fn fields_of<'v, T: PartialEq + Ord + Clone + 'v>(
    held: impl Iterator<Item = (FieldId, Option<&'v ValueOf<T>>)>,
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    let mut all = true;
    for (field, part) in held {
        let part = part.ok_or(NoValue::Fault(CheckerFault::Mislaid(field.symbol())))?;
        let of = signed.field_ty(ty, field).ok_or(NoValue::Unread(ty))?;
        all &= part.is_of(signed, of)?;
    }
    Ok(all)
}

fn tuple_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    elems: &[TyId],
    signed: &SignedFiles,
) -> Result<bool, NoValue> {
    let ValueOf::Tuple(vals) = value else {
        return Ok(false);
    };
    if vals.len() != elems.len() {
        return Ok(false);
    }
    let mut all = true;
    for (v, &el_ty) in vals.iter().zip(elems.iter()) {
        all &= v.is_of(signed, el_ty)?;
    }
    Ok(all)
}

impl<T: Clone> ValueOf<T> {
    /// The value a plain way of building one gives.
    ///
    /// # Errors
    /// The variant carries fields, which no plain variant does.
    pub fn of_plain(plain: Plain, layouts: &Layouts) -> Result<ValueOf<T>, NoValue> {
        match plain {
            Plain::Truth(truth) => Ok(ValueOf::Truth(truth)),
            Plain::None => Ok(ValueOf::None),
            Plain::Variant(of) => ValueOf::fieldless(of, layouts),
        }
    }
}

/// Whether each of `values` is one of the type `ty`.
fn all_of<'v, T: PartialEq + Ord + Clone + 'v>(
    values: impl IntoIterator<Item = &'v ValueOf<T>>,
    ty: TyId,
    signed: &SignedFiles,
) -> Result<bool, NoValue> {
    for value in values {
        if !value.is_of(signed, ty)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The count `n` as a number.
fn count(n: usize) -> EvalValue {
    EvalValue::Num(Rational::from(i128::try_from(n).unwrap_or(i128::MAX)))
}

/// The texts `all` as a list.
fn texts<'t>(all: impl Iterator<Item = &'t str>) -> EvalValue {
    EvalValue::List(all.map(|text| EvalValue::Text(text.into())).collect())
}

/// The members of `all`, each once, in the place it first has.
fn once_each(seen: &[EvalValue], all: &[EvalValue]) -> Vec<EvalValue> {
    let mut held: BTreeSet<&EvalValue> = seen.iter().collect();
    all.iter()
        .filter(|one| held.insert(*one))
        .cloned()
        .collect()
}

/// The last step of a path, as Rust's `Path::file_name` reads it: empty for `..`.
fn last_step(path: &str) -> &str {
    let last = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    if last == ".." { "" } else { last }
}

/// The stem and extension of a path's last step, as Rust's `file_stem`
/// and `extension` read them: a dot that starts the step parts nothing.
fn split_name(path: &str) -> (&str, &str) {
    let last = last_step(path);
    match last.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, extension),
        Some(_) | None => (last, ""),
    }
}

/// `q` read from `p`: `q` itself where it is absolute or `p` is empty.
fn join_path(p: &str, q: &str) -> String {
    if q.starts_with('/') || p.is_empty() {
        q.to_owned()
    } else {
        format!("{}/{q}", p.trim_end_matches('/'))
    }
}

/// The number a text writes in base ten, with an optional sign,
/// fraction and exponent. `None` where it writes none.
fn parse_decimal(text: &str) -> Option<Result<Rational, NumError>> {
    let (sign, rest) = Sign::split(text);
    let (mantissa, exponent) = match rest.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (rest, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    if whole.is_empty() && fraction.is_none_or(str::is_empty) {
        return None;
    }
    // `.5` writes no whole part, which is zero, and `5.` no fraction.
    let whole = match Digits::read(if whole.is_empty() { "0" } else { whole })? {
        Ok(whole) => whole,
        Err(why) => return Some(Err(why.into())),
    };
    let fraction = match fraction.filter(|run| !run.is_empty()).map(Digits::read) {
        None => None,
        Some(fraction) => match fraction? {
            Ok(fraction) => Some(fraction),
            Err(why) => return Some(Err(why.into())),
        },
    };
    let exponent = match exponent.map(Sign::split) {
        None => None,
        Some((sign, run)) => match Digits::read(run)? {
            Ok(run) => Some((sign, run)),
            Err(why) => return Some(Err(why.into())),
        },
    };
    let written = Decimal::written(whole, fraction, exponent).map_err(NumError::from);
    let n = written.and_then(|written| Rational::try_from(written).map_err(NumError::from));
    Some(n.and_then(|n| {
        if sign.negates() {
            n.checked_neg().map_err(NumError::from)
        } else {
            Ok(n)
        }
    }))
}

/// The functions of std the checker computes, each on its first argument,
/// the others following in std's order, and `at` the node of the call.
/// A text is counted and cut by its characters.
impl EvalValue {
    /// The text a std function's argument is at the call `at`.
    ///
    /// # Errors
    /// The argument is no text, so the function has no value at the call.
    pub(crate) fn text_arg(&self, at: NodeRef) -> Result<&str, NoValue> {
        let ValueOf::Text(text) = self else {
            return Err(NoValue::Outside(at));
        };
        Ok(text)
    }

    fn num_arg(&self, at: NodeRef) -> Result<Rational, NoValue> {
        let ValueOf::Num(n) = self else {
            return Err(NoValue::Outside(at));
        };
        Ok(*n)
    }

    /// The int it is as a count of places: below zero is zero, past any list is its end.
    fn count_arg(&self, at: NodeRef) -> Result<usize, NoValue> {
        let n = self.num_arg(at)?.as_int().ok_or(NoValue::Outside(at))?;
        Ok(usize::try_from(n.max(0)).unwrap_or(usize::MAX))
    }

    /// The int it is as a place in a list, where it is one.
    fn place_arg(&self, at: NodeRef) -> Result<Option<usize>, NoValue> {
        let n = self.num_arg(at)?.as_int().ok_or(NoValue::Outside(at))?;
        Ok(usize::try_from(n).ok())
    }

    fn list_arg(&self, at: NodeRef) -> Result<&[EvalValue], NoValue> {
        let ValueOf::List(items) = self else {
            return Err(NoValue::Outside(at));
        };
        Ok(items)
    }

    fn map_arg(&self, at: NodeRef) -> Result<&BTreeMap<EvalValue, EvalValue>, NoValue> {
        let ValueOf::Map(pairs) = self else {
            return Err(NoValue::Outside(at));
        };
        Ok(pairs)
    }

    /// The count of characters of a text, or of members of a list or set.
    ///
    /// # Errors
    /// It is no text, list or set.
    pub fn length(&self, at: NodeRef) -> Evaluated {
        if let ValueOf::Text(t) = self {
            return Ok(count(t.chars().count()));
        }
        Ok(count(self.members().ok_or(NoValue::Outside(at))?.len()))
    }

    /// Whether the declaration `node` is seen from the module of the declaration it is.
    ///
    /// # Errors
    /// Either is no declaration.
    pub fn sees(&self, node: &EvalValue, symbols: &Symbols, at: NodeRef) -> Evaluated {
        let (ValueOf::Node(by), ValueOf::Node(node)) = (self, node) else {
            return Err(NoValue::Outside(at));
        };
        let by = Sym::of_holder(*by).ok_or(NoValue::Outside(at))?;
        let node = Sym::of_holder(*node).ok_or(NoValue::Outside(at))?;
        Ok(EvalValue::Truth(
            symbols.seen_from(node, symbols.module_of(by)),
        ))
    }

    /// The first member of a list, `none` for an empty one.
    ///
    /// # Errors
    /// It is no list.
    pub fn first(&self, at: NodeRef) -> Evaluated {
        let first = self.list_arg(at)?.first().cloned();
        Ok(first.unwrap_or(EvalValue::None))
    }

    /// The place of `x` in a list, `none` where it is not there.
    ///
    /// # Errors
    /// It is no list.
    pub fn index(&self, x: &EvalValue, at: NodeRef) -> Evaluated {
        let list = self.list_arg(at)?;
        Ok(list
            .iter()
            .position(|y| y == x)
            .map_or(EvalValue::None, count))
    }

    /// The first `n` members of a list.
    ///
    /// # Errors
    /// It is no list or `n` no int.
    pub fn take(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        let n = n.count_arg(at)?;
        Ok(EvalValue::List(
            self.list_arg(at)?.iter().take(n).cloned().collect(),
        ))
    }

    /// A list without its first `n` members.
    ///
    /// # Errors
    /// It is no list or `n` no int.
    pub fn drop(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        let n = n.count_arg(at)?;
        Ok(EvalValue::List(
            self.list_arg(at)?.iter().skip(n).cloned().collect(),
        ))
    }

    /// The member of a list at place `i`, `none` where there is none or it is no list.
    ///
    /// # Errors
    /// `i` is no int.
    pub fn nth(&self, i: &EvalValue, at: NodeRef) -> Evaluated {
        let found = i
            .place_arg(at)?
            .and_then(|i| self.list_arg(at).ok()?.get(i));
        Ok(found.cloned().unwrap_or(EvalValue::None))
    }

    /// A list with `x` put in at place `i`, at its end where `i` is past it.
    ///
    /// # Errors
    /// It is no list or `i` no int.
    pub fn insert_at(&self, i: &EvalValue, x: &EvalValue, at: NodeRef) -> Evaluated {
        let mut list = self.list_arg(at)?.to_vec();
        let place = i.count_arg(at)?.min(list.len());
        list.insert(place, x.clone());
        Ok(EvalValue::List(list.into()))
    }

    /// A list with `x` in place of its member at place `i`, as it is where there is none.
    ///
    /// # Errors
    /// It is no list or `i` no int.
    pub fn replace_at(&self, i: &EvalValue, x: &EvalValue, at: NodeRef) -> Evaluated {
        let mut list = self.list_arg(at)?.to_vec();
        if let Some(slot) = i.place_arg(at)?.and_then(|i| list.get_mut(i)) {
            *slot = x.clone();
        }
        Ok(EvalValue::List(list.into()))
    }

    /// The texts before and after the first `sep` in a text as a `(text, text)` pair, or `none` where `sep` is absent.
    ///
    /// # Errors
    /// Either is no text.
    pub fn split_once(&self, sep: &EvalValue, at: NodeRef) -> Evaluated {
        let (t, s) = (self.text_arg(at)?, sep.text_arg(at)?);
        Ok(match t.split_once(s) {
            Some((before, after)) => EvalValue::Tuple(
                [
                    EvalValue::Text(before.into()),
                    EvalValue::Text(after.into()),
                ]
                .into(),
            ),
            None => EvalValue::None,
        })
    }

    /// The parts of a text between each place of `sep`, as a list: the text alone where `sep` is absent or empty.
    ///
    /// # Errors
    /// Either is no text.
    pub fn split(&self, sep: &EvalValue, at: NodeRef) -> Evaluated {
        let (t, s) = (self.text_arg(at)?, sep.text_arg(at)?);
        if s.is_empty() {
            return Ok(texts(std::iter::once(t)));
        }
        Ok(texts(t.split(s)))
    }

    /// Pairs elements of two lists position-by-position up to the shorter list's length.
    ///
    /// # Errors
    /// Either is no list.
    pub fn zip(&self, other: &EvalValue, at: NodeRef) -> Evaluated {
        let (a, b) = (self.list_arg(at)?, other.list_arg(at)?);
        let pairs: Vec<EvalValue> = a
            .iter()
            .zip(b.iter())
            .map(|(x, y)| EvalValue::Tuple([x.clone(), y.clone()].into()))
            .collect();
        Ok(EvalValue::List(pairs.into()))
    }

    /// Whether a text starts with `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn starts_with(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        let (a, b) = (self.text_arg(at)?, of.text_arg(at)?);
        Ok(EvalValue::Truth(a.starts_with(b)))
    }

    /// Whether a text ends with `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn ends_with(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        let (a, b) = (self.text_arg(at)?, of.text_arg(at)?);
        Ok(EvalValue::Truth(a.ends_with(b)))
    }

    /// Whether a text holds `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn contains(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        let (a, b) = (self.text_arg(at)?, of.text_arg(at)?);
        Ok(EvalValue::Truth(a.contains(b)))
    }

    /// Whether a path is `q` or lies below it.
    ///
    /// # Errors
    /// Either is no text.
    pub fn under(&self, q: &EvalValue, at: NodeRef) -> Evaluated {
        let (p, q) = (self.text_arg(at)?, q.text_arg(at)?);
        // The empty path holds itself alone, as std's law `under_itself` states.
        if q.is_empty() {
            return Ok(EvalValue::Truth(p.is_empty()));
        }
        let p_norm = p.trim_end_matches('/');
        let q_norm = q.trim_end_matches('/');
        let below = if q_norm.is_empty() {
            p.starts_with('/')
        } else {
            p_norm
                .strip_prefix(q_norm)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        Ok(EvalValue::Truth(below))
    }

    /// A path as text.
    ///
    /// # Errors
    /// It is no text.
    pub fn path_text(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(self.text_arg(at)?)))
    }

    /// A text without the whitespace at both ends.
    ///
    /// # Errors
    /// It is no text.
    pub fn trim(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(self.text_arg(at)?.trim())))
    }

    /// A text without the whitespace at its end.
    ///
    /// # Errors
    /// It is no text.
    pub fn trim_end(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(self.text_arg(at)?.trim_end())))
    }

    /// The last step of a path, empty for `..`.
    ///
    /// # Errors
    /// It is no text.
    pub fn base_name(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(last_step(self.text_arg(at)?))))
    }

    /// The count of lines of a text.
    ///
    /// # Errors
    /// It is no text.
    pub fn lines(&self, at: NodeRef) -> Evaluated {
        Ok(count(self.text_arg(at)?.lines().count()))
    }

    /// The lines of a text, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn split_lines(&self, at: NodeRef) -> Evaluated {
        Ok(texts(self.text_arg(at)?.lines()))
    }

    /// The blocks of lines of a text that blank lines part, each as a text.
    ///
    /// # Errors
    /// It is no text.
    pub fn paragraphs(&self, at: NodeRef) -> Evaluated {
        let lines: Vec<&str> = self.text_arg(at)?.lines().collect();
        let blocks = lines.split(|line| line.trim().is_empty());
        let kept = blocks.filter(|block| !block.is_empty());
        Ok(EvalValue::List(
            kept.map(|block| EvalValue::Text(Box::from(block.join("\n"))))
                .collect(),
        ))
    }

    /// Whether a path starts at the root.
    ///
    /// # Errors
    /// It is no text.
    pub fn absolute(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Truth(self.text_arg(at)?.starts_with('/')))
    }

    /// Whether each step of a path is not empty and does not start with a dot.
    ///
    /// # Errors
    /// It is no text.
    pub fn plain(&self, at: NodeRef) -> Evaluated {
        let mut steps = self.text_arg(at)?.split('/');
        Ok(EvalValue::Truth(
            steps.all(|step| !step.is_empty() && !step.starts_with('.')),
        ))
    }

    /// A path without its last step.
    ///
    /// # Errors
    /// It is no text.
    pub fn parent(&self, at: NodeRef) -> Evaluated {
        let parent = match self.text_arg(at)?.trim_end_matches('/').rsplit_once('/') {
            Some(("", _)) => "/",
            Some((parent, _)) => parent,
            None => "",
        };
        Ok(EvalValue::Text(Box::from(parent)))
    }

    /// The extension of a path's last step, empty where it has none.
    ///
    /// # Errors
    /// It is no text.
    pub fn extension(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(split_name(self.text_arg(at)?).1)))
    }

    /// The stem of a path's last step.
    ///
    /// # Errors
    /// It is no text.
    pub fn stem(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(split_name(self.text_arg(at)?).0)))
    }

    /// The path `q` read from a path: `q` itself where it is absolute or the path is empty.
    ///
    /// # Errors
    /// Either is no text.
    pub fn join_path(&self, q: &EvalValue, at: NodeRef) -> Evaluated {
        let joined = join_path(self.text_arg(at)?, q.text_arg(at)?);
        Ok(EvalValue::Text(Box::from(joined)))
    }

    /// The absolute value of a number.
    ///
    /// # Errors
    /// It is no number, or the value leaves the range of exact numbers.
    pub fn abs(&self, at: NodeRef) -> Evaluated {
        let n = self.num_arg(at)?.abs();
        Ok(EvalValue::Num(
            n.map_err(|why| NoValue::Arith(why.into(), at))?,
        ))
    }

    /// The value a map holds at `key`, `none` where it holds none.
    ///
    /// # Errors
    /// It is no map.
    pub fn lookup(&self, key: &EvalValue, at: NodeRef) -> Evaluated {
        Ok(self
            .map_arg(at)?
            .get(key)
            .cloned()
            .unwrap_or(EvalValue::None))
    }

    /// The keys of a map, as a set.
    ///
    /// # Errors
    /// It is no map.
    pub fn keys(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Set(self.map_arg(at)?.keys().cloned().collect()))
    }

    /// The values of a map, as a list in the order of its keys.
    ///
    /// # Errors
    /// It is no map.
    pub fn values(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::List(
            self.map_arg(at)?.values().cloned().collect(),
        ))
    }

    /// The `(key, value)` pairs of a map, as a set.
    ///
    /// # Errors
    /// It is no map.
    pub fn entries(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Set(
            self.map_arg(at)?
                .iter()
                .map(|(k, v)| EvalValue::Tuple([k.clone(), v.clone()].into()))
                .collect(),
        ))
    }

    /// The set of the members of a list.
    ///
    /// # Errors
    /// It is no list.
    pub fn set_of(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Set(self.list_arg(at)?.iter().cloned().collect()))
    }

    /// A list with each member once, in the place it first has.
    ///
    /// # Errors
    /// It is no list.
    pub fn dedupe(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::List((once_each(&[], self.list_arg(at)?)).into()))
    }

    /// A list then the members of `b` it lacks, in order.
    ///
    /// # Errors
    /// Either is no list.
    pub fn ordered_union(&self, b: &EvalValue, at: NodeRef) -> Evaluated {
        let (a, b) = (self.list_arg(at)?, b.list_arg(at)?);
        Ok(EvalValue::List(
            a.iter().cloned().chain(once_each(a, b)).collect(),
        ))
    }

    /// The first of the numbers 0, 1, 2… or of the texts fresh0, fresh1… that the list or set lacks,
    /// of those its value's type `of` says where it holds no member to tell them by.
    ///
    /// # Errors
    /// It is no list or set, or its members are not all numbers or all texts.
    pub fn fresh_name(&self, types: &Types, of: TyId, at: NodeRef) -> Evaluated {
        // A set that holds no member to tell a number from a text by is told by `of`.
        let numbers = match types.kind(types.ty(of).unrefined().id()) {
            TyForm::Base(kinds::BaseOf(Base::Num(_))) => Some(true),
            TyForm::Base(kinds::BaseOf(Base::Chars(_))) => Some(false),
            _ => None,
        };
        let held: BTreeSet<EvalValue> = self
            .members()
            .ok_or(NoValue::Outside(at))?
            .into_iter()
            .cloned()
            .collect();
        let is_num = held.iter().all(|one| matches!(one, ValueOf::Num(_)));
        let is_text = held.iter().all(|one| matches!(one, ValueOf::Text(_)));
        let (is_num, is_text) = match numbers {
            Some(numbers) => (is_num && numbers, is_text && !numbers),
            None => (is_num, is_text),
        };
        let nth = |n: usize| match (is_num, is_text) {
            (true, false) => Some(count(n)),
            (false, true) => Some(EvalValue::Text(Box::from(format!("fresh{n}")))),
            (true, true) | (false, false) => None,
        };
        let free = (0..=held.len())
            .filter_map(nth)
            .find(|one| !held.contains(one));
        free.ok_or(NoValue::Outside(at))
    }

    /// The set of the members of each member of a list or set.
    ///
    /// # Errors
    /// It is no list or set, or a member is none.
    pub fn union_all(&self, at: NodeRef) -> Evaluated {
        let mut all = BTreeSet::new();
        for set in self.members().ok_or(NoValue::Outside(at))? {
            all.extend(
                set.members()
                    .ok_or(NoValue::Outside(at))?
                    .into_iter()
                    .cloned(),
            );
        }
        Ok(EvalValue::Set(all))
    }

    /// The elements of each list of a list, in order.
    ///
    /// # Errors
    /// It is no list, or an element is no list.
    pub fn flatten(&self, at: NodeRef) -> Evaluated {
        let EvalValue::List(lists) = self else {
            return Err(NoValue::Outside(at));
        };
        let mut out = Vec::new();
        for list in lists {
            let EvalValue::List(items) = list else {
                return Err(NoValue::Outside(at));
            };
            out.extend(items.iter().cloned());
        }
        Ok(EvalValue::List(out.into()))
    }

    /// The first `n` characters of a text.
    ///
    /// # Errors
    /// It is no text or `n` no int.
    pub fn head(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        let n = n.count_arg(at)?;
        let text = self.text_arg(at)?;
        Ok(EvalValue::Text(Box::from(
            text.chars().take(n).collect::<String>(),
        )))
    }

    /// The last `n` characters of a text.
    ///
    /// # Errors
    /// It is no text or `n` no int.
    pub fn tail(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        let (t, n) = (self.text_arg(at)?, n.count_arg(at)?);
        let skip = t.chars().count().saturating_sub(n);
        Ok(EvalValue::Text(Box::from(
            t.chars().skip(skip).collect::<String>(),
        )))
    }

    /// A text in lower case.
    ///
    /// # Errors
    /// It is no text.
    pub fn lower(&self, at: NodeRef) -> Evaluated {
        Ok(EvalValue::Text(Box::from(
            self.text_arg(at)?.to_lowercase(),
        )))
    }

    /// The words of a text, parted by whitespace, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn words(&self, at: NodeRef) -> Evaluated {
        Ok(texts(self.text_arg(at)?.split_whitespace()))
    }

    /// The characters of a text, each as a one-character text, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn chars(&self, at: NodeRef) -> Evaluated {
        let mut buf = [0u8; 4];
        let list: Vec<EvalValue> = self
            .text_arg(at)?
            .chars()
            .map(|c| EvalValue::Text(Box::from(c.encode_utf8(&mut buf) as &str)))
            .collect();
        Ok(EvalValue::List(list.into()))
    }

    /// An int written in base ten, as a text.
    ///
    /// # Errors
    /// It is no int.
    pub fn decimal(&self, at: NodeRef) -> Evaluated {
        let n = self.num_arg(at)?.as_int().ok_or(NoValue::Outside(at))?;
        Ok(EvalValue::Text(Box::from(n.to_string())))
    }

    /// The number a text writes in base ten, `none` where it writes none.
    ///
    /// # Errors
    /// It is no text, or the number leaves the range of exact numbers.
    pub fn parse_decimal(&self, at: NodeRef) -> Evaluated {
        match parse_decimal(self.text_arg(at)?) {
            None => Ok(EvalValue::None),
            Some(Ok(n)) => Ok(EvalValue::Num(n)),
            Some(Err(why)) => Err(NoValue::Arith(why, at)),
        }
    }

    /// The member in the middle of a sorted list, `none` for an empty one.
    ///
    /// # Errors
    /// It is no list.
    pub fn median(&self, at: NodeRef) -> Evaluated {
        let mut sorted = self.list_arg(at)?.to_vec();
        sorted.sort();
        Ok(sorted
            .get(sorted.len() / 2)
            .cloned()
            .unwrap_or(EvalValue::None))
    }
}

/// A text as the evaluator holds it: a text, or a template with a hole,
/// which is a text only once each hole is filled. A template with no hole
/// is its text, so one text has one form.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HeldText(TextRepr);

/// The two forms of a held text, which no reader outside this module cases.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum TextRepr {
    /// A text.
    Text(Box<str>),
    /// A template with a hole.
    HoledText(HoledText),
}

/// The item among `items` whose field is named `name`.
fn field_named<T>(
    symbols: &Symbols,
    items: impl IntoIterator<Item = (FieldId, T)>,
    name: &Name,
) -> Option<(FieldId, T)> {
    items
        .into_iter()
        .find(|(field, _)| symbols.get(field.symbol()).name() == name)
}

/// A template with a hole, at the node it was last left unfilled at. Two
/// are one template where their parts are.
#[derive(Clone)]
pub(crate) struct HoledText {
    at: NodeRef,
    parts: Arc<TextOf<Name>>,
}

impl HeldText {
    /// What the text `parts` written at `at` is: its text where it holds
    /// no hole, else the template. The one maker of a template.
    pub(crate) fn of(at: NodeRef, parts: Arc<TextOf<Name>>) -> HeldText {
        match parts.whole() {
            Some(text) => HeldText(TextRepr::Text(text)),
            None => HeldText(TextRepr::HoledText(HoledText { at, parts })),
        }
    }

    /// The text, none for a template with a hole.
    #[must_use]
    pub(crate) fn text(&self) -> Option<&str> {
        match &self.0 {
            TextRepr::Text(text) => Some(text),
            TextRepr::HoledText(_) => None,
        }
    }

    /// The template with a hole, none for a text.
    #[must_use]
    pub(crate) const fn holed(&self) -> Option<&HoledText> {
        match &self.0 {
            TextRepr::Text(_) => None,
            TextRepr::HoledText(template) => Some(template),
        }
    }

    /// The text it is with its holes.
    pub(crate) fn parts(&self) -> std::borrow::Cow<'_, TextOf<Name>> {
        use std::borrow::Cow;
        match &self.0 {
            TextRepr::Text(text) => Cow::Owned(TextOf::plain(text)),
            TextRepr::HoledText(template) => Cow::Borrowed(&template.parts),
        }
    }

    /// The names of the holes of a template, empty for a plain text.
    pub fn holes(&self) -> impl Iterator<Item = &Name> {
        self.holed()
            .into_iter()
            .flat_map(|template| template.parts.holes())
    }
}

impl HoledText {
    /// The template, left unfilled at `at`.
    #[must_use]
    pub(crate) fn left_at(self, at: NodeRef) -> HeldText {
        HeldText(TextRepr::HoledText(HoledText { at, ..self }))
    }
}

impl PartialEq for HoledText {
    fn eq(&self, other: &HoledText) -> bool {
        self.parts == other.parts
    }
}

impl Eq for HoledText {}

impl PartialOrd for HoledText {
    fn partial_cmp(&self, other: &HoledText) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HoledText {
    fn cmp(&self, other: &HoledText) -> std::cmp::Ordering {
        self.parts.cmp(&other.parts)
    }
}

impl std::hash::Hash for HoledText {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.parts.hash(state);
    }
}

/// Shows where it is, not its parts.
impl std::fmt::Debug for HoledText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (f.debug_struct("HoledText").field("at", &self.at)).finish_non_exhaustive()
    }
}

/// A value as the evaluator computes it, which may hold a template with a
/// hole wherever a text may stand. It is the interpretation's form of a
/// value, which fair-interp's interpreter reads.
pub type Value = ValueOf<HeldText>;

impl From<EvalValue> for Value {
    fn from(value: EvalValue) -> Value {
        let text = |text: Box<str>| {
            Ok::<HeldText, std::convert::Infallible>(HeldText(TextRepr::Text(text)))
        };
        match value.texts(&mut { text }) {
            Ok(value) => value,
            Err(never) => match never {},
        }
    }
}

impl Value {
    /// A text.
    pub fn text(text: impl Into<Box<str>>) -> Value {
        Value::Text(HeldText(TextRepr::Text(text.into())))
    }

    /// The template or text `parts` written at `at` makes.
    #[must_use]
    pub fn templated(at: NodeRef, parts: Arc<TextOf<Name>>) -> Value {
        Value::Text(HeldText::of(at, parts))
    }

    /// The two texts, or a template and a text or another template, joined
    /// at `at`; or the two lists.
    ///
    /// # Errors
    /// Both are neither texts nor lists, so the join is unread at `ty`,
    /// the type of its term.
    pub fn joined(&self, other: &Value, at: NodeRef, ty: TyId) -> Result<Value, NoValue> {
        if let (ValueOf::Text(l), ValueOf::Text(r)) = (self, other) {
            return Ok(Value::templated(at, Arc::new(l.parts().joined(&r.parts()))));
        }
        self.concat(other, ty)
    }

    /// The value as a reader outside the evaluator meets it.
    ///
    /// # Errors
    /// It holds a template with a hole, the first in the order of its
    /// parts: a template has no value outside the evaluator.
    pub fn leave(self) -> Evaluated {
        self.texts(&mut |held| match held.0 {
            TextRepr::Text(text) => Ok(text),
            TextRepr::HoledText(template) => Err(NoValue::Holed(template.at)),
        })
    }

    /// The template it is, where it is one.
    fn as_template(&self) -> Option<&HoledText> {
        let ValueOf::Text(held) = self else {
            return None;
        };
        held.holed()
    }

    /// The parts of the text it holds with each hole resolved to the field
    /// of `fields` its name names and that field's item: a plain text is a
    /// template of one run, so only a hole naming no field, or no text,
    /// gives none.
    #[must_use]
    pub fn template<T: Clone>(
        &self,
        symbols: &Symbols,
        fields: &[(FieldId, T)],
    ) -> Option<Vec<LiteralPart<(FieldId, T)>>> {
        let ValueOf::Text(held) = self else {
            return None;
        };
        held.parts().resolved(|name| {
            field_named(symbols, fields.iter().map(|(f, t)| (*f, t)), name)
                .map(|(field, item)| (field, item.clone()))
        })
    }

    /// The template with each hole filled from the field of `holes` its
    /// name names (a text, or an int's digits): a text once every hole is
    /// filled, else the template left at `at`.
    ///
    /// # Errors
    /// It is no text, so the fill is unread at `ty`.
    pub fn filled(
        &self,
        holes: &Value,
        symbols: &Symbols,
        at: NodeRef,
        ty: TyId,
    ) -> Result<Value, NoValue> {
        let ValueOf::Text(held) = self else {
            return Err(NoValue::Unread(ty));
        };
        let Some(parts) = held.holed().cloned() else {
            return Ok(self.clone());
        };
        let hole = |name: &Name| {
            let ValueOf::Record(fields) = holes else {
                return None;
            };
            let (_, value) = field_named(
                symbols,
                fields.fields.iter().map(|(field, value)| (*field, value)),
                name,
            )?;
            if let ValueOf::Text(text) = value {
                return text.text().map(str::to_owned);
            }
            let ValueOf::Num(n) = value else {
                return None;
            };
            n.as_int().map(|n| n.to_string())
        };
        Ok(match parts.parts.filled(hole) {
            Some(text) => Value::text(text),
            None => Value::Text(parts.left_at(at)),
        })
    }

    /// Whether it and `other` are equal at `at`: on the fields `at` names
    /// where it names some. A template with a hole is no text until filled,
    /// so it equals or differs only from a template.
    ///
    /// # Errors
    /// One side (or a corresponding nested part) is a template with a hole and
    /// the other is not, so it has no value at the template's node; or either
    /// lacks a field `at` names.
    pub fn same(&self, other: &Value, at: &Common) -> Result<bool, NoValue> {
        match at {
            Common::At(_) => self.same_value(other),
            Common::Fields { at, fields } => {
                for field in fields {
                    match (self.field(*field), other.field(*field)) {
                        (Some(l), Some(r)) => {
                            if !l.same_value(r)? {
                                return Ok(false);
                            }
                        }
                        (None, _) | (_, None) => return Err(NoValue::Unread(*at)),
                    }
                }
                Ok(true)
            }
        }
    }

    /// Whether it is equal at `at` to a member of the list or set `of`, a term
    /// of the type `of_ty`, using the one equality rule on [`Value`].
    ///
    /// # Errors
    /// `of` is no list or set, so it is unread at `of_ty`, or a comparison errs.
    pub fn member(&self, of: &Value, at: &Common, of_ty: TyId) -> Result<bool, NoValue> {
        let mut holed: Option<NoValue> = None;
        for one in of.members().ok_or(NoValue::Unread(of_ty))? {
            match self.same(one, at) {
                Ok(true) => return Ok(true),
                Ok(false) => {}
                Err(err @ NoValue::Holed(_)) => {
                    holed.get_or_insert(err);
                }
                Err(err) => return Err(err),
            }
        }
        match holed {
            Some(err) => Err(err),
            None => Ok(false),
        }
    }

    /// Structural equality on [`Value`], applying the template-with-hole rule
    /// everywhere a text may stand.
    fn same_value(&self, other: &Value) -> Result<bool, NoValue> {
        if let (Some(template), None) | (None, Some(template)) =
            (self.as_template(), other.as_template())
        {
            return Err(NoValue::Holed(template.at));
        }
        match (self, other) {
            (ValueOf::Record(l), ValueOf::Record(r)) => {
                Ok(l.of == r.of && same_fields(&l.fields, &r.fields)?)
            }
            (ValueOf::Variant(l), ValueOf::Variant(r)) => {
                Ok(l.of == r.of && same_fields(&l.fields, &r.fields)?)
            }
            (ValueOf::List(l), ValueOf::List(r)) | (ValueOf::Tuple(l), ValueOf::Tuple(r)) => {
                same_list(l, r)
            }
            (ValueOf::Set(l), ValueOf::Set(r)) => same_set(l, r),
            (ValueOf::Map(l), ValueOf::Map(r)) => same_map(l, r),
            (ValueOf::Provided(l), ValueOf::Provided(r)) => {
                let same = l.through == r.through && l.at == r.at;
                Ok(same && l.value.same_value(&r.value)?)
            }
            (ValueOf::Truth(l), ValueOf::Truth(r)) => Ok(l == r),
            (ValueOf::Num(l), ValueOf::Num(r)) => Ok(l == r),
            (ValueOf::Text(l), ValueOf::Text(r)) => Ok(l == r),
            (ValueOf::None, ValueOf::None) => Ok(true),
            (ValueOf::Node(l), ValueOf::Node(r)) => Ok(l == r),
            (ValueOf::Member(l), ValueOf::Member(r)) => Ok(l == r),
            (ValueOf::Type(l), ValueOf::Type(r)) => Ok(l == r),
            (ValueOf::Check(l), ValueOf::Check(r)) => Ok(l == r),
            (ValueOf::Opaque(l), ValueOf::Opaque(r)) => Ok(l == r),
            (
                ValueOf::Truth(_)
                | ValueOf::Num(_)
                | ValueOf::Text(_)
                | ValueOf::None
                | ValueOf::Record(_)
                | ValueOf::Variant(_)
                | ValueOf::List(_)
                | ValueOf::Set(_)
                | ValueOf::Map(_)
                | ValueOf::Tuple(_)
                | ValueOf::Node(_)
                | ValueOf::Member(_)
                | ValueOf::Type(_)
                | ValueOf::Check(_)
                | ValueOf::Opaque(_)
                | ValueOf::Provided(_),
                ValueOf::Truth(_)
                | ValueOf::Num(_)
                | ValueOf::Text(_)
                | ValueOf::None
                | ValueOf::Record(_)
                | ValueOf::Variant(_)
                | ValueOf::List(_)
                | ValueOf::Set(_)
                | ValueOf::Map(_)
                | ValueOf::Tuple(_)
                | ValueOf::Node(_)
                | ValueOf::Member(_)
                | ValueOf::Type(_)
                | ValueOf::Check(_)
                | ValueOf::Opaque(_)
                | ValueOf::Provided(_),
            ) => Ok(false),
        }
    }
}

fn same_fields(left: &[(FieldId, Value)], right: &[(FieldId, Value)]) -> Result<bool, NoValue> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for ((lf, lv), (rf, rv)) in left.iter().zip(right.iter()) {
        if lf != rf || !lv.same_value(rv)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn same_list(left: &[Value], right: &[Value]) -> Result<bool, NoValue> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for (lv, rv) in left.iter().zip(right.iter()) {
        if !lv.same_value(rv)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn same_set(left: &BTreeSet<Value>, right: &BTreeSet<Value>) -> Result<bool, NoValue> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for lv in left {
        let mut matched = false;
        let mut holed: Option<NoValue> = None;
        for rv in right {
            match lv.same_value(rv) {
                Ok(true) => {
                    matched = true;
                    break;
                }
                Ok(false) => {}
                Err(err @ NoValue::Holed(_)) => {
                    holed.get_or_insert(err);
                }
                Err(err) => return Err(err),
            }
        }
        if !matched {
            return match holed {
                Some(err) => Err(err),
                None => Ok(false),
            };
        }
    }
    Ok(true)
}

fn same_map(
    left: &BTreeMap<Value, Value>,
    right: &BTreeMap<Value, Value>,
) -> Result<bool, NoValue> {
    if left.len() != right.len() {
        return Ok(false);
    }
    for (lk, lv) in left {
        let mut matched = false;
        let mut holed: Option<NoValue> = None;
        for (rk, rv) in right {
            match lk.same_value(rk) {
                Ok(true) => {
                    if !lv.same_value(rv)? {
                        return Ok(false);
                    }
                    matched = true;
                    break;
                }
                Ok(false) => {}
                Err(err @ NoValue::Holed(_)) => {
                    holed.get_or_insert(err);
                }
                Err(err) => return Err(err),
            }
        }
        if !matched {
            return match holed {
                Some(err) => Err(err),
                None => Ok(false),
            };
        }
    }
    Ok(true)
}

/// The sound field layout of `of` from `layouts`.
fn record_layout(of: RecordId, layouts: &Layouts) -> Result<&Fields, NoValue> {
    match LaidOut::found(layouts, of) {
        Some(Ok(layout)) => Ok(layout),
        Some(Err(why)) => Err(NoValue::Error(why.clone())),
        None => Err(NoValue::Fault(CheckerFault::Mislaid(of.symbol()))),
    }
}

/// A value as far as it computes, whose texts are `T`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartialOf<T> {
    /// Every part of it computes.
    Whole(ValueOf<T>),
    /// A record built, with each field of its layout once, in order, and
    /// the field's value as far as it computes or why it has none. A
    /// record whose every field computes is whole.
    Record(FieldValues<RecordId, Result<PartialOf<T>, NoValue>>),
}

/// A value as far as it computes, as a reader outside the evaluator meets it.
pub type Partial = PartialOf<Box<str>>;

/// What a term computes to inside the evaluator: a value, which may hold a
/// template with a hole, or a record built field by field. It is the
/// interpretation's form of a term's result, which fair-interp's interpreter
/// reads.
pub type Interim = PartialOf<HeldText>;

impl Partial {
    /// The value as far as it computes, as a message says it, each design
    /// name cited: a field with no value says `?`.
    #[must_use]
    pub fn said(&self, signed: &SignedFiles) -> CitedText<Cited> {
        self.said_of(signed, None)
    }

    /// The value as [`Partial::said`] says it, one of the type `ty` where that is known.
    #[must_use]
    pub fn said_of(&self, signed: &SignedFiles, ty: Option<TyId>) -> CitedText<Cited> {
        let symbols = signed.names().symbols();
        match self {
            PartialOf::Whole(value) => value.said_of(signed, ty),
            PartialOf::Record(given) => {
                let fields = given.fields.iter().map(|(field, value)| {
                    let ty = signed.sigs().of(*field).ok().copied();
                    let said = value.as_ref().map_or_else(
                        |_| CitedText::new().text("?"),
                        |value| value.said_of(signed, ty),
                    );
                    (*field, Some(said))
                });
                said_fields(given.of.symbol(), fields, symbols)
            }
        }
    }
}

impl<T: Clone> PartialOf<T> {
    /// The record `of` laid out from `layouts`, with each field's value or why
    /// it has none from `given`.
    ///
    /// # Errors
    /// `of` has no sound layout, or `given` lacks a field of the layout, or
    /// has one twice or one the layout does not.
    pub fn record(
        of: RecordId,
        layouts: &Layouts,
        given: impl IntoIterator<Item = (FieldId, Result<PartialOf<T>, NoValue>)>,
    ) -> Result<PartialOf<T>, NoValue> {
        let order = field_order(of, layouts)?;
        let fields =
            laid_out(&order, given).ok_or(NoValue::Fault(CheckerFault::Mislaid(of.symbol())))?;
        Ok(PartialOf::laid(FieldValues { of, fields }))
    }

    /// The record of `fields`: whole where every field is.
    fn laid(fields: FieldValues<RecordId, Result<PartialOf<T>, NoValue>>) -> PartialOf<T> {
        let whole = |one: &(FieldId, Result<PartialOf<T>, NoValue>)| {
            matches!(one.1, Ok(PartialOf::Whole(_)))
        };
        if !fields.fields.iter().all(whole) {
            return PartialOf::Record(fields);
        }
        let each = fields.fields.into_vec().into_iter();
        let values = each.filter_map(|(field, value)| match value {
            Ok(PartialOf::Whole(value)) => Some((field, value)),
            Ok(PartialOf::Record(_)) | Err(_) => None,
        });
        PartialOf::Whole(ValueOf::Record(FieldValues {
            of: fields.of,
            fields: values.collect(),
        }))
    }

    /// The whole value, or why it has none: the first field, in layout
    /// order, that has no value.
    ///
    /// # Errors
    /// The first part that has no value.
    pub fn into_whole(self) -> Result<ValueOf<T>, NoValue> {
        match self {
            PartialOf::Whole(value) => Ok(value),
            PartialOf::Record(fields) => {
                let of = fields.of;
                let each = fields.fields.into_vec().into_iter();
                let each = each.map(|(field, value)| Ok((field, value?.into_whole()?)));
                let fields = each.collect::<Result<_, NoValue>>()?;
                Ok(ValueOf::Record(FieldValues { of, fields }))
            }
        }
    }

    /// The whole value it is, or none where a field of it does not compute:
    /// the borrowed twin of [`PartialOf::into_value`].
    #[must_use]
    pub const fn whole(&self) -> Option<&ValueOf<T>> {
        match self {
            PartialOf::Whole(value) => Some(value),
            PartialOf::Record(_) => None,
        }
    }

    /// The whole value it is, or itself where a field of it does not compute.
    ///
    /// # Errors
    ///
    /// The partial value, where a field of it does not compute.
    pub fn into_value(self) -> Result<ValueOf<T>, PartialOf<T>> {
        match self {
            PartialOf::Whole(value) => Ok(value),
            record @ PartialOf::Record(_) => Err(record),
        }
    }

    /// The field `field` of a record or a variant, as far as it computes,
    /// where it has one.
    pub fn field(&self, field: FieldId) -> Option<Result<PartialOf<T>, NoValue>> {
        match self {
            PartialOf::Whole(value) => value
                .field(field)
                .cloned()
                .map(|one| Ok(PartialOf::Whole(one))),
            PartialOf::Record(fields) => fields.get(field).cloned(),
        }
    }

    /// The whole value of the first field `pick` takes of a record, where
    /// it has one.
    pub fn whole_field(&self, pick: impl Fn(FieldId) -> bool) -> Option<&ValueOf<T>> {
        match self {
            PartialOf::Whole(ValueOf::Record(fields)) => fields
                .fields
                .iter()
                .find(|(field, _)| pick(*field))
                .map(|(_, value)| value),
            PartialOf::Whole(_) => None,
            PartialOf::Record(fields) => {
                match fields.fields.iter().find(|(field, _)| pick(*field))? {
                    (_, Ok(PartialOf::Whole(value))) => Some(value),
                    (_, Ok(PartialOf::Record(_)) | Err(_)) => None,
                }
            }
        }
    }

    /// The first field `pick` takes of a record built that has no whole
    /// value, with why.
    pub fn lacking(&self, pick: impl Fn(FieldId) -> bool) -> Option<(FieldId, NoValue)>
    where
        T: Clone,
    {
        let PartialOf::Record(fields) = self else {
            return None;
        };
        let mut picked = fields.fields.iter().filter(|(field, _)| pick(*field));
        picked.find_map(|(field, value)| {
            let why = value.clone().and_then(PartialOf::into_whole).err()?;
            Some((*field, why))
        })
    }

    /// The record as one of `to`, laid out from `layouts`, which takes its
    /// fields from it.
    ///
    /// # Errors
    /// `to` has no sound layout, or it is no record that `to` takes its fields
    /// from.
    pub fn upcast(self, to: RecordId, layouts: &Layouts) -> Result<PartialOf<T>, NoValue> {
        let layout = record_layout(to, layouts)?;
        let laid = |field: &FieldId| layout.member(*field).is_some();
        match self {
            PartialOf::Whole(value) => {
                let ValueOf::Record(fields) = &value else {
                    return Err(NoValue::Fault(CheckerFault::Mislaid(to.symbol())));
                };
                if fields.of == to {
                    return Ok(PartialOf::Whole(value));
                }
                let each = fields.fields.iter().cloned();
                ValueOf::record(to, layouts, each.filter(|(field, _)| laid(field)))
                    .map(PartialOf::Whole)
            }
            PartialOf::Record(fields) if fields.of == to => Ok(PartialOf::Record(fields)),
            PartialOf::Record(fields) => {
                let each = fields.fields.into_vec().into_iter();
                PartialOf::record(to, layouts, each.filter(|(field, _)| laid(field)))
            }
        }
    }
}

impl From<Partial> for Interim {
    fn from(partial: Partial) -> Interim {
        match partial {
            PartialOf::Whole(value) => PartialOf::Whole(Value::from(value)),
            PartialOf::Record(fields) => {
                let fields =
                    fields.try_map(|one| Ok::<_, std::convert::Infallible>(one.map(Interim::from)));
                match fields {
                    Ok(fields) => PartialOf::laid(fields),
                    Err(never) => match never {},
                }
            }
        }
    }
}

impl From<Value> for Interim {
    fn from(value: Value) -> Interim {
        PartialOf::Whole(value)
    }
}

impl From<EvalValue> for Interim {
    fn from(value: EvalValue) -> Interim {
        PartialOf::Whole(Value::from(value))
    }
}

impl Interim {
    /// The value as far as it computes, as a reader outside the evaluator
    /// meets it: a template with a hole has no value.
    ///
    /// # Errors
    /// It is, or holds outside a field of a record built, a template with
    /// a hole.
    pub fn shown(self) -> Result<Partial, NoValue> {
        match self {
            PartialOf::Whole(ValueOf::Record(fields)) => {
                match ValueOf::Record(fields.clone()).leave() {
                    Ok(whole) => Ok(PartialOf::Whole(whole)),
                    Err(NoValue::Holed(_)) => {
                        Ok(PartialOf::Record(fields.try_map(|one| {
                            Ok::<_, NoValue>(PartialOf::Whole(one).shown())
                        })?))
                    }
                    Err(why) => Err(why),
                }
            }
            PartialOf::Whole(value) => Ok(PartialOf::Whole(value.leave()?)),
            PartialOf::Record(fields) => {
                Ok(PartialOf::Record(fields.try_map(|one| {
                    Ok::<_, NoValue>(one.and_then(Interim::shown))
                })?))
            }
        }
    }
}

/// How many tuples a binder's body holds of.
///
/// # Errors
/// The first tuple whose truth did not compute.
pub fn counted(truths: impl IntoIterator<Item = Result<bool, NoValue>>) -> Result<Value, NoValue> {
    let mut count: i128 = 0;
    for truth in truths {
        count = count.saturating_add(i128::from(truth?));
    }
    Ok(Value::Num(Rational::from(count)))
}

/// The total of the numbers a binder's body gives of the tuples it kept:
/// zero when it kept none.
///
/// # Errors
/// A value is no number, or the total leaves the range of exact numbers at `at`.
pub fn summed(values: impl IntoIterator<Item = Value>, at: NodeRef) -> Result<Value, NoValue> {
    let mut total = Rational::from(0);
    for value in values {
        let Value::Num(n) = value else {
            return Err(NoValue::Outside(at));
        };
        total = total
            .checked_add(n)
            .map_err(|why| NoValue::Arith(why.into(), at))?;
    }
    Ok(Value::Num(total))
}

/// The set of the values a binder's body gives of the tuples it kept.
pub fn imaged(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Set(values.into_iter().collect())
}

/// The map of the pairs a binder's body gives of the members it kept, without each whose
/// value is `none`.
///
/// # Errors
/// A value is no pair.
pub fn mapped(pairs: impl IntoIterator<Item = Value>, at: NodeRef) -> Result<Value, NoValue> {
    let mut entries = std::collections::BTreeMap::new();
    for pair in pairs {
        let Value::Tuple(parts) = pair else {
            return Err(NoValue::Outside(at));
        };
        let parts = <Box<[Value; 2]>>::try_from(parts).map_err(|_| NoValue::Outside(at))?;
        let [key, held] = *parts;
        if !matches!(held, Value::None) {
            entries.entry(key).or_insert(held);
        }
    }
    Ok(Value::Map(entries))
}

/// Whether an extremum picks the least or greatest value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum ExtremeOrder {
    /// The least value.
    Least,
    /// The greatest value.
    Greatest,
}

/// Whether a sort key orders ascending or descending.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum KeyOrder {
    /// Smallest key first.
    Ascending,
    /// Largest key first.
    Descending,
}

/// The least or greatest value a binder's body gives of the tuples it kept,
/// according to `order`: `none` where it kept none.
pub fn extreme(values: impl IntoIterator<Item = Value>, order: ExtremeOrder) -> Value {
    let values = values.into_iter();
    let found = match order {
        ExtremeOrder::Greatest => values.max(),
        ExtremeOrder::Least => values.min(),
    };
    found.unwrap_or(Value::None)
}

/// The member least or greatest by its keys in turn, each key ordered by
/// `keys`: `none` where there is no member. Each member comes with the value
/// of each of its keys.
#[must_use]
pub fn first_by(
    members: impl IntoIterator<Item = (Value, Vec<Value>)>,
    keys: &[KeyOrder],
    order: ExtremeOrder,
) -> Value {
    let mut best: Option<(Vec<Value>, Value)> = None;
    for (member, keyed) in members {
        let better = best.as_ref().is_none_or(|(held, _)| {
            let cmp = by_keys(&keyed, held, keys);
            match order {
                ExtremeOrder::Greatest => cmp.is_gt(),
                ExtremeOrder::Least => cmp.is_lt(),
            }
        });
        if better {
            best = Some((keyed, member));
        }
    }
    best.map_or(Value::None, |(_, member)| member)
}

/// The list of the members by their keys in turn, each key ordered by `keys`.
/// Each member comes with the value of each of its keys, and two with the same
/// keys stay in the order they come in.
#[must_use]
pub fn in_order(
    members: impl IntoIterator<Item = (Value, Vec<Value>)>,
    keys: &[KeyOrder],
) -> Value {
    let mut members: Vec<_> = members.into_iter().collect();
    members.sort_by(|(_, a), (_, b)| by_keys(a, b, keys));
    Value::List(members.into_iter().map(|(member, _)| member).collect())
}

/// How the keys `a` of one member stand to the keys `b` of another, each key
/// ordered by `keys`: as the first key that differs says.
fn by_keys(a: &[Value], b: &[Value], keys: &[KeyOrder]) -> std::cmp::Ordering {
    (a.iter().zip(b).zip(keys))
        .map(|((a, b), order)| match order {
            KeyOrder::Descending => b.cmp(a),
            KeyOrder::Ascending => a.cmp(b),
        })
        .fold(std::cmp::Ordering::Equal, std::cmp::Ordering::then)
}

/// A bound the evaluator stops at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    /// Calls nested this deep.
    Depth,
    /// A collection this large.
    Size,
    /// This many bodies of binders and of calls read for one goal.
    Work,
}

impl Bound {
    /// How deep calls nest, or a native follows a value, before evaluation stops.
    pub const DEPTH: usize = 48;

    /// How many members a collection may hold.
    pub const SIZE: usize = 10_000;

    /// How many bodies of binders and of calls one goal reads: one for each
    /// tuple of members, nested binders' included, and one for each call that
    /// is not computed once for every goal.
    pub const WORK: usize = 1_000_000;
}

/// A value, or why the term has none.
pub type Evaluated = Result<EvalValue, NoValue>;

/// Why a term has no value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NoValue {
    /// The term is an error, or rests on one.
    Error(Reported),
    /// The values of this type are not ones the evaluator lists, or a
    /// value of it is not one the evaluator tells the arm of.
    Unread(TyId),
    /// Arithmetic at the node left the range of exact numbers, or divided by zero.
    Arith(NumError, NodeRef),
    /// A call of this function, effect or op, with no body that the check
    /// does not compute.
    Opaque(Sym, NodeRef),
    /// A std function the check computes has no value at these arguments,
    /// at the call: edges in a cycle, a set with no value outside it the
    /// check can name, an argument not of the type the function reads.
    Outside(NodeRef),
    /// A template with a hole, left unfilled at this node, where a value is
    /// asked: its value is a text only once each hole is filled.
    Holed(NodeRef),
    /// A local with no value: a parameter, or a name a form binds.
    Unbound(Sym),
    /// A value the design leaves undecided: a hole, or one the code chooses.
    Undecided(NodeRef),
    /// What a run holds, which the vocabulary does not.
    State,
    /// What a call of this effect or op gave, read at the node, where the
    /// step does not make the call.
    Unmade(Sym, NodeRef),
    /// What the design's own nodes are, which the vocabulary does not
    /// hold: a function of std over them, or a member read of a node.
    Model(Sym),
    /// An operator over the states of a run, written at this node.
    Temporal(NodeRef),
    /// The evaluator stopped at a bound.
    Past(Bound, NodeRef),
    /// A fault of the checker, not of the design.
    Fault(CheckerFault),
}

impl NoValue {
    /// The error of the design it rests on, where it rests on one.
    #[must_use]
    pub fn error(&self) -> Option<&Reported> {
        match self.culprit() {
            Culprit::Erred(why) => Some(why),
            Culprit::Range | Culprit::Checker(_) | Culprit::Open => None,
        }
    }

    /// Why there is no value, as a message says it, each name cited.
    #[must_use]
    pub fn said(&self, signed: &SignedFiles) -> CitedText<Cited> {
        let symbols = signed.names().symbols();
        match self {
            NoValue::Error(_) => CitedText::new().text("it rests on an error"),
            NoValue::Unread(_) => {
                CitedText::new().text("it reads a value of a type evaluation does not list")
            }
            NoValue::Arith(..) => CitedText::new().text("its arithmetic leaves the exact numbers"),
            NoValue::Opaque(callee, _) => CitedText::new()
                .cite(symbols.path(*callee))
                .text(" has no body, and the model gives no value of the call"),
            NoValue::Outside(_) => {
                CitedText::new().text("a std function has no value at its arguments")
            }
            NoValue::Holed(_) => CitedText::new().text("a template's holes are not filled"),
            NoValue::Unbound(of) => CitedText::new()
                .cite(symbols.path(*of))
                .text(" has no value"),
            NoValue::Undecided(_) => {
                CitedText::new().text("it reads a value the model does not give")
            }
            NoValue::State | NoValue::Temporal(_) => {
                CitedText::new().text("it reads what a run holds")
            }
            NoValue::Unmade(callee, _) => CitedText::new()
                .text("it reads what a call of ")
                .cite(symbols.path(*callee))
                .text(" gave, and the step does not make that call"),
            NoValue::Model(of) => CitedText::new()
                .text("it reads the design's node ")
                .cite(symbols.path(*of)),
            NoValue::Past(..) => CitedText::new().text("evaluation stopped at its bound"),
            NoValue::Fault(fault) => fault.said(symbols),
        }
    }

    /// Culprit the missing value is: an error of the design it rests on,
    /// arithmetic that left the range of exact numbers, the checker's own
    /// fault, or a value left open.
    #[must_use]
    pub fn culprit(&self) -> Culprit<'_> {
        match self {
            NoValue::Error(why) => Culprit::Erred(why),
            NoValue::Arith(failed, _) if failed.out_of_range() => Culprit::Range,
            NoValue::Fault(fault) => Culprit::Checker(*fault),
            NoValue::Arith(..)
            | NoValue::Unread(_)
            | NoValue::Opaque(..)
            | NoValue::Outside(_)
            | NoValue::Holed(_)
            | NoValue::Unbound(_)
            | NoValue::Undecided(_)
            | NoValue::State
            | NoValue::Unmade(..)
            | NoValue::Model(_)
            | NoValue::Temporal(_)
            | NoValue::Past(..) => Culprit::Open,
        }
    }
}

/// The checker's own fault behind a missing value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub enum CheckerFault {
    /// Evaluation was given parts other than the layout of this record or
    /// variant.
    Mislaid(Sym),
    /// A declaration lacks the model, type, body, or claimed role expected by
    /// the checker.
    MissingFor(Sym),
    /// The interpretation lacks required std, native, or deliverables context.
    UnboundEnv,
    /// A known value or attribute field does not match the form its type
    /// requires.
    UnexpectedForm,
    /// An elaborated term or step violates a checker invariant.
    MalformedTerm,
    /// A finite sort or arm invariant failed during domain evaluation.
    FiniteDomain,
}

impl CheckerFault {
    /// The fault's words, with any declaration cited by path.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            CheckerFault::Mislaid(of) => CitedText::new()
                .text("evaluation was given parts other than the layout of ")
                .cite(symbols.path(of)),
            CheckerFault::MissingFor(of) => CitedText::new()
                .text("the checker lacks model data for ")
                .cite(symbols.path(of)),
            CheckerFault::UnboundEnv => CitedText::new()
                .text("the interpretation lacks required std, native, or deliverables context"),
            CheckerFault::UnexpectedForm => CitedText::new()
                .text("a value read by the checker does not match its declared type's form"),
            CheckerFault::MalformedTerm => {
                CitedText::new().text("an elaborated term or step violated a checker invariant")
            }
            CheckerFault::FiniteDomain => CitedText::new()
                .text("a finite sort or arm invariant failed during domain evaluation"),
        }
    }
}

/// Culprit a missing value is. A reader that acts on a verdict writes each
/// variant; `NoValue::error` asks one.
#[derive(Clone, Copy, Debug)]
pub enum Culprit<'v> {
    /// The design's: an error it rests on.
    Erred(&'v Reported),
    /// The design's: arithmetic left the range of exact numbers.
    Range,
    /// The checker's own: mislaid parts, or what it read disagreed with the
    /// model.
    Checker(CheckerFault),
    /// No one's: a value left open or not computed.
    Open,
}

#[cfg(test)]
mod tests {
    use super::EvalValue;
    use fair_lang_base::FileId;
    use fair_syntax::{Language, NodeRef};

    fn dummy_node() -> NodeRef {
        let lang = Language::new();
        let file = lang.read(FileId::of_design(0), "# fair\nconst x = 1\n");
        let Some(node) = file.each::<fair_syntax::ConstDecl>().next() else {
            panic!("fixture file should have a const node");
        };
        node.at()
    }

    #[test]
    fn under_handles_empty_root_and_trailing_slashes() {
        let at = dummy_node();
        let under = |p: &str, q: &str| {
            let p_val = EvalValue::Text(Box::from(p));
            let q_val = EvalValue::Text(Box::from(q));
            match p_val.under(&q_val, at) {
                Ok(EvalValue::Truth(b)) => b,
                other => panic!("unexpected result: {other:?}"),
            }
        };
        assert!(!under("/foo", ""));
        assert!(under("", ""));
        assert!(under("/foo", "/"));
        assert!(under("/", "/"));
        assert!(!under("foo", "/"));
        assert!(under("a", "a/"));
        assert!(under("a/", "a"));
        assert!(under("a/b", "a/"));
        assert!(!under("ab", "a"));
    }
}
