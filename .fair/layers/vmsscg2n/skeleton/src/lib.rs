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
        todo!()
    }
}

/// A value of an opaque type, which only equals or differs, by its
/// place among the values of the type that one run holds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Opaque {
    /// The opaque type.
    of: AliasId,
    /// Its place among the values of the type that one run holds.
    nth: u32,
}

impl Opaque {
    /// The `nth` opaque value of `of` in one run.
    #[must_use]
    pub const fn new(of: AliasId, nth: u32) -> Opaque {
        todo!()
    }

    /// Its opaque type.
    #[must_use]
    pub const fn declared(&self) -> AliasId {
        todo!()
    }
}

/// A value of a type that provides an interface, read as a value of
/// the interface through the provisions it was made from: equal to
/// another where the provisions and the values are each one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ProvidedValue<T> {
    /// The provisions the value was made from.
    pub through: Provisions,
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
        todo!()
    }

    /// Each step, from the record or enum the path starts at.
    #[must_use]
    pub fn steps(&self) -> &[Sym] {
        todo!()
    }

    /// The last step, whose name the member is written under.
    #[must_use]
    pub fn last(&self) -> Sym {
        todo!()
    }

    /// The path as it is written, `keeper.name`.
    #[must_use]
    pub fn written(&self, symbols: &Symbols) -> String {
        todo!()
    }

    /// The path as a message says it, as it is written.
    #[must_use]
    pub fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}

/// A value of an interface whose provider no term says, which only
/// equals or differs, by its place among the interface values one run
/// holds: what an op answers of it, the run gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Answerer(u32);

impl Answerer {
    /// The `nth` abstract interface value in one run.
    #[must_use]
    pub const fn new(nth: u32) -> Answerer {
        todo!()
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
    /// A value of an opaque type.
    Opaque(Opaque),
    /// A provider's value read as a value of an interface.
    Provided(ProvidedValue<T>),
    /// A value of an interface whose provider no term says.
    Answerer(Answerer),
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
        todo!()
    }
}

impl EvalValue {
    /// An optional text value: `Some(None)` for `none`, `Some(Some(text))` for a text,
    /// and `None` for any other form.
    #[must_use]
    pub fn optional_text(&self) -> Option<Option<&str>> {
        todo!()
    }

    /// The literal text or numeric values this value states (directly, or every
    /// member of a list or set of them). `None` if the value holds any other form.
    #[must_use]
    pub fn literals(&self) -> Option<Vec<Literal<'_>>> {
        todo!()
    }

    /// Gives `each` every field of a record or a variant the value is or holds,
    /// with what it holds.
    pub fn each_field<'v>(&'v self, each: &mut impl FnMut(FieldId, &'v EvalValue)) {
        todo!()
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
        todo!()
    }
}

impl<K, V> FieldValues<K, V> {
    /// The value of the field `field`, where it has one.
    #[must_use]
    pub fn get(&self, field: FieldId) -> Option<&V> {
        todo!()
    }

    /// Every `(field, value)` pair in layout order.
    pub fn iter(&self) -> impl Iterator<Item = (FieldId, &V)> {
        todo!()
    }

    /// The same fields, each holding what `each` makes of its value, or
    /// the first error it gives.
    fn try_map<W, E>(
        self,
        mut each: impl FnMut(V) -> Result<W, E>,
    ) -> Result<FieldValues<K, W>, E> {
        todo!()
    }
}

/// `given` in the order `order`, where it has each of them once and no other.
fn laid_out<V: Clone>(
    order: &[FieldId],
    given: impl IntoIterator<Item = (FieldId, V)>,
) -> Option<Box<[(FieldId, V)]>> {
    todo!()
}

/// The order of a record's fields in its layout.
fn field_order(of: RecordId, layouts: &Layouts) -> Result<Vec<FieldId>, NoValue> {
    todo!()
}

impl<T> ValueOf<T> {
    /// The check kind or code, none for any other form.
    #[must_use]
    pub const fn as_check(&self) -> Option<CheckCode> {
        todo!()
    }

    /// The truth value, none for any other form.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        todo!()
    }

    /// The numeric value, none for any other form.
    #[must_use]
    pub const fn as_num(&self) -> Option<Rational> {
        todo!()
    }

    /// Whether it is a value of an interface: a provider's read through its
    /// provisions, or one whose provider no term says.
    #[must_use]
    pub(crate) const fn of_interface(&self) -> bool {
        todo!()
    }

    /// The declaration it names: the variant it is a case of, or the
    /// declaration a reflected node is.
    #[must_use]
    pub fn named(&self) -> Option<Sym> {
        todo!()
    }

    /// Whether two values of this form only compare equal or different:
    /// reflected nodes, members and types, `none`, opaque values, and interface
    /// values (provided or not).
    #[must_use]
    pub const fn compares_by_identity(&self) -> bool {
        todo!()
    }

    /// The field `field` of a record or a variant, where it has one.
    #[must_use]
    pub fn field(&self, field: FieldId) -> Option<&ValueOf<T>> {
        todo!()
    }

    /// The `index`-th element of this tuple, or `None` when not a tuple or out of bounds.
    #[must_use]
    pub fn tuple_index(&self, index: usize) -> Option<&ValueOf<T>> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The variant `of` that carries no field, checked against `layouts`.
    ///
    /// # Errors
    /// `of` carries fields in `layouts`.
    pub fn fieldless(of: VariantId, layouts: &Layouts) -> Result<ValueOf<T>, NoValue> {
        todo!()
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
        todo!()
    }
}

impl<T> ValueOf<T> {
    /// The members of a list or a set, in order, where it is one.
    #[must_use]
    pub fn members(&self) -> Option<Vec<&ValueOf<T>>> {
        todo!()
    }

    /// Whether the value is the record or the variant `of`: its fields are
    /// laid out for that declaration.
    #[must_use]
    pub fn is_laid_for(&self, of: FieldOwner) -> bool {
        todo!()
    }
}

impl<T: Ord> ValueOf<T> {
    /// Whether the value lies within `of`: a subset where both are sets,
    /// else equal.
    #[must_use]
    pub fn within(&self, of: &ValueOf<T>) -> bool {
        todo!()
    }

    /// A collection of this one's form, a list or a set, holding
    /// `members`; none for a value that is no collection.
    #[must_use]
    pub fn with_members(&self, members: Vec<ValueOf<T>>) -> Option<ValueOf<T>> {
        todo!()
    }
}

impl EvalValue {
    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self, signed: &SignedFiles) -> CitedText<Cited> {
        todo!()
    }

    /// The value as a message says it, with `...` in place of the fields `left`
    /// of each record and variant.
    #[must_use]
    pub fn said_but(&self, signed: &SignedFiles, left: &BTreeSet<FieldId>) -> CitedText<Cited> {
        todo!()
    }
}

/// `of`, cited, with each of `fields` and the words of its value, or `of`
/// alone where it has none. Those with no words are left out, as `...` says.
fn said_fields(
    of: Sym,
    fields: impl ExactSizeIterator<Item = (FieldId, Option<CitedText<Cited>>)>,
    symbols: &Symbols,
) -> CitedText<Cited> {
    todo!()
}

/// Each of `items`, between commas, inside `open` and `close`.
fn said_each(
    open: &str,
    items: impl Iterator<Item = CitedText<Cited>>,
    close: &str,
) -> CitedText<Cited> {
    todo!()
}

impl<T> ValueOf<T> {
    /// Whether it is below `other`: none where either is no number and
    /// neither is `none`, and false where either is `none`.
    pub fn less(&self, other: &ValueOf<T>) -> Option<bool> {
        todo!()
    }

    /// Whether it is no more than `other`: none where either is no number
    /// and neither is `none`, and false where either is `none`.
    pub fn at_most(&self, other: &ValueOf<T>) -> Option<bool> {
        todo!()
    }

    fn ordered(
        &self,
        other: &ValueOf<T>,
        by: impl FnOnce(Rational, Rational) -> bool,
    ) -> Option<bool> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The negation of the number it is, whose term is of the type `ty`.
    ///
    /// # Errors
    /// It is no number, so it is unread at `ty`, or the negation leaves the range of exact numbers at `at`.
    pub fn neg(&self, ty: TyId, at: NodeRef) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    fn number_at(&self, ty: TyId) -> Result<Rational, NoValue> {
        todo!()
    }

    fn arithmetic(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        at: NodeRef,
        by: impl FnOnce(Rational, Rational) -> Result<Rational, NumError>,
    ) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }
}

impl<T: Ord + Clone> ValueOf<T> {
    /// The members it is, as a set: the members of a list or a set, unread at `ty` where it is neither.
    fn members_at(&self, ty: TyId) -> Result<BTreeSet<ValueOf<T>>, NoValue> {
        todo!()
    }

    /// The set of the members of either that `keeps` keeps, given whether
    /// the left holds the member and whether the right does.
    fn set_made(
        &self,
        other: &ValueOf<T>,
        tys: (TyId, TyId),
        keeps: fn(bool, bool) -> bool,
    ) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    /// The set of the members of both, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn union(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    /// The set of the members of both, whose terms are of the types `tys`, that are in each.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn inter(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    /// The set of its members that are not in `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn without(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    /// Whether each member of it is a member of `other`, whose terms are of the types `tys`.
    ///
    /// # Errors
    /// A side is no list or set, so it is unread at its type.
    pub fn subset(&self, other: &ValueOf<T>, tys: (TyId, TyId)) -> Result<bool, NoValue> {
        todo!()
    }

    /// The list of its members then those of `other`, where both are lists.
    ///
    /// # Errors
    /// Either is no list, so the concatenation is unread at `ty`, the type of its term.
    pub(crate) fn concat(&self, other: &ValueOf<T>, ty: TyId) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }
}

impl<T: PartialEq + Ord + Clone> ValueOf<T> {
    /// Whether it is one of the type `ty`, without what its refinements
    /// ask: one match over the type's forms.
    ///
    /// # Errors
    /// The type's values are not ones a value is told apart by.
    pub fn is_of(&self, signed: &SignedFiles, ty: TyId) -> Result<bool, NoValue> {
        todo!()
    }
}

/// Whether `value` is of the record `form` of the type `ty`: it, or one
/// that takes its fields, each of the type `ty` gives it.
fn record_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    form: &kinds::RecordOf,
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    todo!()
}

/// Whether `value` is a variant the type `ty` holds, at the type arguments
/// `args`, with each field it carries of the type `ty` gives it.
fn variant_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    args: &[TyId],
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    todo!()
}

/// Whether each of `held`, a field of a value of `ty` with what the value
/// holds there, is of the type `ty` gives the field.
fn fields_of<'v, T: PartialEq + Ord + Clone + 'v>(
    held: impl Iterator<Item = (FieldId, Option<&'v ValueOf<T>>)>,
    (ty, signed): (TyId, &SignedFiles),
) -> Result<bool, NoValue> {
    todo!()
}

fn tuple_of<T: PartialEq + Ord + Clone>(
    value: &ValueOf<T>,
    elems: &[TyId],
    signed: &SignedFiles,
) -> Result<bool, NoValue> {
    todo!()
}

impl<T: Clone> ValueOf<T> {
    /// The value a plain way of building one gives.
    ///
    /// # Errors
    /// The variant carries fields, which no plain variant does.
    pub fn of_plain(plain: Plain, layouts: &Layouts) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }
}

/// Whether each of `values` is one of the type `ty`.
fn all_of<'v, T: PartialEq + Ord + Clone + 'v>(
    values: impl IntoIterator<Item = &'v ValueOf<T>>,
    ty: TyId,
    signed: &SignedFiles,
) -> Result<bool, NoValue> {
    todo!()
}

/// The count `n` as a number.
fn count(n: usize) -> EvalValue {
    todo!()
}

/// The texts `all` as a list.
fn texts<'t>(all: impl Iterator<Item = &'t str>) -> EvalValue {
    todo!()
}

/// The members of `all`, each once, in the place it first has.
fn once_each(seen: &[EvalValue], all: &[EvalValue]) -> Vec<EvalValue> {
    todo!()
}

/// The last step of a path, as Rust's `Path::file_name` reads it: empty for `..`.
fn last_step(path: &str) -> &str {
    todo!()
}

/// The stem and extension of a path's last step, as Rust's `file_stem`
/// and `extension` read them: a dot that starts the step parts nothing.
fn split_name(path: &str) -> (&str, &str) {
    todo!()
}

/// `q` read from `p`: `q` itself where it is absolute or `p` is empty.
fn join_path(p: &str, q: &str) -> String {
    todo!()
}

/// The number a text writes in base ten, with an optional sign,
/// fraction and exponent. `None` where it writes none.
fn parse_decimal(text: &str) -> Option<Result<Rational, NumError>> {
    todo!()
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
        todo!()
    }

    fn num_arg(&self, at: NodeRef) -> Result<Rational, NoValue> {
        todo!()
    }

    /// The int it is as a count of places: below zero is zero, past any list is its end.
    fn count_arg(&self, at: NodeRef) -> Result<usize, NoValue> {
        todo!()
    }

    /// The int it is as a place in a list, where it is one.
    fn place_arg(&self, at: NodeRef) -> Result<Option<usize>, NoValue> {
        todo!()
    }

    fn list_arg(&self, at: NodeRef) -> Result<&[EvalValue], NoValue> {
        todo!()
    }

    fn map_arg(&self, at: NodeRef) -> Result<&BTreeMap<EvalValue, EvalValue>, NoValue> {
        todo!()
    }

    /// The count of characters of a text, or of members of a list or set.
    ///
    /// # Errors
    /// It is no text, list or set.
    pub fn length(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether the declaration `node` is seen from the module of the declaration it is.
    ///
    /// # Errors
    /// Either is no declaration.
    pub fn sees(&self, node: &EvalValue, symbols: &Symbols, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The first member of a list, `none` for an empty one.
    ///
    /// # Errors
    /// It is no list.
    pub fn first(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The place of `x` in a list, `none` where it is not there.
    ///
    /// # Errors
    /// It is no list.
    pub fn index(&self, x: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The first `n` members of a list.
    ///
    /// # Errors
    /// It is no list or `n` no int.
    pub fn take(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A list without its first `n` members.
    ///
    /// # Errors
    /// It is no list or `n` no int.
    pub fn drop(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The member of a list at place `i`, `none` where there is none or it is no list.
    ///
    /// # Errors
    /// `i` is no int.
    pub fn nth(&self, i: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A list with `x` put in at place `i`, at its end where `i` is past it.
    ///
    /// # Errors
    /// It is no list or `i` no int.
    pub fn insert_at(&self, i: &EvalValue, x: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A list with `x` in place of its member at place `i`, as it is where there is none.
    ///
    /// # Errors
    /// It is no list or `i` no int.
    pub fn replace_at(&self, i: &EvalValue, x: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The texts before and after the first `sep` in a text as a `(text, text)` pair, or `none` where `sep` is absent.
    ///
    /// # Errors
    /// Either is no text.
    pub fn split_once(&self, sep: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Pairs elements of two lists position-by-position up to the shorter list's length.
    ///
    /// # Errors
    /// Either is no list.
    pub fn zip(&self, other: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether a text starts with `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn starts_with(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether a text ends with `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn ends_with(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether a text holds `of`.
    ///
    /// # Errors
    /// Either is no text.
    pub fn contains(&self, of: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether a path is `q` or lies below it.
    ///
    /// # Errors
    /// Either is no text.
    pub fn under(&self, q: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A path as text.
    ///
    /// # Errors
    /// It is no text.
    pub fn path_text(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A text without the whitespace at both ends.
    ///
    /// # Errors
    /// It is no text.
    pub fn trim(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A text without the whitespace at its end.
    ///
    /// # Errors
    /// It is no text.
    pub fn trim_end(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The last step of a path, empty for `..`.
    ///
    /// # Errors
    /// It is no text.
    pub fn base_name(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The count of lines of a text.
    ///
    /// # Errors
    /// It is no text.
    pub fn lines(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The lines of a text, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn split_lines(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The blocks of lines of a text that blank lines part, each as a text.
    ///
    /// # Errors
    /// It is no text.
    pub fn paragraphs(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether a path starts at the root.
    ///
    /// # Errors
    /// It is no text.
    pub fn absolute(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// Whether each step of a path is not empty and does not start with a dot.
    ///
    /// # Errors
    /// It is no text.
    pub fn plain(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A path without its last step.
    ///
    /// # Errors
    /// It is no text.
    pub fn parent(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The extension of a path's last step, empty where it has none.
    ///
    /// # Errors
    /// It is no text.
    pub fn extension(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The stem of a path's last step.
    ///
    /// # Errors
    /// It is no text.
    pub fn stem(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The path `q` read from a path: `q` itself where it is absolute or the path is empty.
    ///
    /// # Errors
    /// Either is no text.
    pub fn join_path(&self, q: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The absolute value of a number.
    ///
    /// # Errors
    /// It is no number, or the value leaves the range of exact numbers.
    pub fn abs(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The value a map holds at `key`, `none` where it holds none.
    ///
    /// # Errors
    /// It is no map.
    pub fn lookup(&self, key: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The keys of a map, as a set.
    ///
    /// # Errors
    /// It is no map.
    pub fn keys(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The values of a map, as a list in the order of its keys.
    ///
    /// # Errors
    /// It is no map.
    pub fn values(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The `(key, value)` pairs of a map, as a set.
    ///
    /// # Errors
    /// It is no map.
    pub fn entries(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The set of the members of a list.
    ///
    /// # Errors
    /// It is no list.
    pub fn set_of(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A list with each member once, in the place it first has.
    ///
    /// # Errors
    /// It is no list.
    pub fn dedupe(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A list then the members of `b` it lacks, in order.
    ///
    /// # Errors
    /// Either is no list.
    pub fn ordered_union(&self, b: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The first of the numbers 0, 1, 2… or of the texts fresh0, fresh1… that the list or set lacks,
    /// of those its value's type `of` says where it holds no member to tell them by.
    ///
    /// # Errors
    /// It is no list or set, or its members are not all numbers or all texts.
    pub fn fresh_name(&self, types: &Types, of: TyId, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The set of the members of each member of a list or set.
    ///
    /// # Errors
    /// It is no list or set, or a member is none.
    pub fn union_all(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The elements of each list of a list, in order.
    ///
    /// # Errors
    /// It is no list, or an element is no list.
    pub fn flatten(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The first `n` characters of a text.
    ///
    /// # Errors
    /// It is no text or `n` no int.
    pub fn head(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The last `n` characters of a text.
    ///
    /// # Errors
    /// It is no text or `n` no int.
    pub fn tail(&self, n: &EvalValue, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// A text in lower case.
    ///
    /// # Errors
    /// It is no text.
    pub fn lower(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The words of a text, parted by whitespace, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn words(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The characters of a text, each as a one-character text, as a list.
    ///
    /// # Errors
    /// It is no text.
    pub fn chars(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// An int written in base ten, as a text.
    ///
    /// # Errors
    /// It is no int.
    pub fn decimal(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The number a text writes in base ten, `none` where it writes none.
    ///
    /// # Errors
    /// It is no text, or the number leaves the range of exact numbers.
    pub fn parse_decimal(&self, at: NodeRef) -> Evaluated {
        todo!()
    }

    /// The member in the middle of a sorted list, `none` for an empty one.
    ///
    /// # Errors
    /// It is no list.
    pub fn median(&self, at: NodeRef) -> Evaluated {
        todo!()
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
    todo!()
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
        todo!()
    }

    /// The text, none for a template with a hole.
    #[must_use]
    pub(crate) fn text(&self) -> Option<&str> {
        todo!()
    }

    /// The template with a hole, none for a text.
    #[must_use]
    pub(crate) const fn holed(&self) -> Option<&HoledText> {
        todo!()
    }

    /// The text it is with its holes.
    pub(crate) fn parts(&self) -> std::borrow::Cow<'_, TextOf<Name>> {
        todo!()
    }
}

impl HoledText {
    /// The template, left unfilled at `at`.
    #[must_use]
    pub(crate) fn left_at(self, at: NodeRef) -> HeldText {
        todo!()
    }
}

impl PartialEq for HoledText {
    fn eq(&self, other: &HoledText) -> bool {
        todo!()
    }
}

impl Eq for HoledText {}

impl PartialOrd for HoledText {
    fn partial_cmp(&self, other: &HoledText) -> Option<std::cmp::Ordering> {
        todo!()
    }
}

impl Ord for HoledText {
    fn cmp(&self, other: &HoledText) -> std::cmp::Ordering {
        todo!()
    }
}

impl std::hash::Hash for HoledText {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        todo!()
    }
}

/// Shows where it is, not its parts.
impl std::fmt::Debug for HoledText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// A value as the evaluator computes it, which may hold a template with a
/// hole wherever a text may stand. It is the interpretation's form of a
/// value, which fair-interp's interpreter reads.
pub type Value = ValueOf<HeldText>;

impl From<EvalValue> for Value {
    fn from(value: EvalValue) -> Value {
        todo!()
    }
}

impl Value {
    /// A text.
    pub fn text(text: impl Into<Box<str>>) -> Value {
        todo!()
    }

    /// The template or text `parts` written at `at` makes.
    #[must_use]
    pub fn templated(at: NodeRef, parts: Arc<TextOf<Name>>) -> Value {
        todo!()
    }

    /// The two texts, or a template and a text or another template, joined
    /// at `at`; or the two lists.
    ///
    /// # Errors
    /// Both are neither texts nor lists, so the join is unread at `ty`,
    /// the type of its term.
    pub fn joined(&self, other: &Value, at: NodeRef, ty: TyId) -> Result<Value, NoValue> {
        todo!()
    }

    /// The value as a reader outside the evaluator meets it.
    ///
    /// # Errors
    /// It holds a template with a hole, the first in the order of its
    /// parts: a template has no value outside the evaluator.
    pub fn leave(self) -> Evaluated {
        todo!()
    }

    /// The template it is, where it is one.
    fn as_template(&self) -> Option<&HoledText> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether it is equal at `at` to a member of the list or set `of`, a term
    /// of the type `of_ty`, using the one equality rule on [`Value`].
    ///
    /// # Errors
    /// `of` is no list or set, so it is unread at `of_ty`, or a comparison errs.
    pub fn member(&self, of: &Value, at: &Common, of_ty: TyId) -> Result<bool, NoValue> {
        todo!()
    }

    /// Structural equality on [`Value`], applying the template-with-hole rule
    /// everywhere a text may stand.
    fn same_value(&self, other: &Value) -> Result<bool, NoValue> {
        todo!()
    }
}

fn same_fields(left: &[(FieldId, Value)], right: &[(FieldId, Value)]) -> Result<bool, NoValue> {
    todo!()
}

fn same_list(left: &[Value], right: &[Value]) -> Result<bool, NoValue> {
    todo!()
}

fn same_set(left: &BTreeSet<Value>, right: &BTreeSet<Value>) -> Result<bool, NoValue> {
    todo!()
}

fn same_map(
    left: &BTreeMap<Value, Value>,
    right: &BTreeMap<Value, Value>,
) -> Result<bool, NoValue> {
    todo!()
}

/// The sound field layout of `of` from `layouts`.
fn record_layout(of: RecordId, layouts: &Layouts) -> Result<&Fields, NoValue> {
    todo!()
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
        todo!()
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
        todo!()
    }

    /// The record of `fields`: whole where every field is.
    fn laid(fields: FieldValues<RecordId, Result<PartialOf<T>, NoValue>>) -> PartialOf<T> {
        todo!()
    }

    /// The whole value, or why it has none: the first field, in layout
    /// order, that has no value.
    ///
    /// # Errors
    /// The first part that has no value.
    pub fn into_whole(self) -> Result<ValueOf<T>, NoValue> {
        todo!()
    }

    /// The whole value it is, or none where a field of it does not compute:
    /// the borrowed twin of [`PartialOf::into_value`].
    #[must_use]
    pub const fn whole(&self) -> Option<&ValueOf<T>> {
        todo!()
    }

    /// The whole value it is, or itself where a field of it does not compute.
    ///
    /// # Errors
    ///
    /// The partial value, where a field of it does not compute.
    pub fn into_value(self) -> Result<ValueOf<T>, PartialOf<T>> {
        todo!()
    }

    /// The field `field` of a record or a variant, as far as it computes,
    /// where it has one.
    pub fn field(&self, field: FieldId) -> Option<Result<PartialOf<T>, NoValue>> {
        todo!()
    }

    /// The whole value of the first field `pick` takes of a record, where
    /// it has one.
    pub fn whole_field(&self, pick: impl Fn(FieldId) -> bool) -> Option<&ValueOf<T>> {
        todo!()
    }

    /// The first field `pick` takes of a record built that has no whole
    /// value, with why.
    pub fn lacking(&self, pick: impl Fn(FieldId) -> bool) -> Option<(FieldId, NoValue)>
    where
        T: Clone,
    {
        todo!()
    }

    /// The record as one of `to`, laid out from `layouts`, which takes its
    /// fields from it.
    ///
    /// # Errors
    /// `to` has no sound layout, or it is no record that `to` takes its fields
    /// from.
    pub fn upcast(self, to: RecordId, layouts: &Layouts) -> Result<PartialOf<T>, NoValue> {
        todo!()
    }
}

impl From<Partial> for Interim {
    fn from(partial: Partial) -> Interim {
        todo!()
    }
}

impl From<Value> for Interim {
    fn from(value: Value) -> Interim {
        todo!()
    }
}

impl From<EvalValue> for Interim {
    fn from(value: EvalValue) -> Interim {
        todo!()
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
        todo!()
    }
}

/// How many tuples a binder's body holds of.
///
/// # Errors
/// The first tuple whose truth did not compute.
pub fn counted(truths: impl IntoIterator<Item = Result<bool, NoValue>>) -> Result<Value, NoValue> {
    todo!()
}

/// The total of the numbers a binder's body gives of the tuples it kept:
/// zero when it kept none.
///
/// # Errors
/// A value is no number, or the total leaves the range of exact numbers at `at`.
pub fn summed(values: impl IntoIterator<Item = Value>, at: NodeRef) -> Result<Value, NoValue> {
    todo!()
}

/// The set of the values a binder's body gives of the tuples it kept.
pub fn imaged(values: impl IntoIterator<Item = Value>) -> Value {
    todo!()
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
    todo!()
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
    todo!()
}

/// A bound the evaluator stops at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    /// Calls nested this deep.
    Depth,
    /// A collection this large.
    Size,
    /// This many bodies of binders read for one goal.
    Work,
}

impl Bound {
    /// How deep calls nest, or a native follows a value, before evaluation stops.
    pub const DEPTH: usize = 48;

    /// How many members a collection may hold.
    pub const SIZE: usize = 10_000;

    /// How many bodies of binders one goal reads, one for each tuple of
    /// members, nested binders' included.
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
        todo!()
    }

    /// Why there is no value, as a message says it, each name cited.
    #[must_use]
    pub fn said(&self, signed: &SignedFiles) -> CitedText<Cited> {
        todo!()
    }

    /// Culprit the missing value is: an error of the design it rests on,
    /// arithmetic that left the range of exact numbers, the checker's own
    /// fault, or a value left open.
    #[must_use]
    pub fn culprit(&self) -> Culprit<'_> {
        todo!()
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
        todo!()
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
        todo!()
    }

    #[test]
    fn under_handles_empty_root_and_trailing_slashes() {
        todo!()
    }
}
