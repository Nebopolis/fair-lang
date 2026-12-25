//! What each growth factor of a design is. A factor is a collection whose
//! size grows on its own, such as one account's cards, or a named number a
//! read rests on. A size is a monomial over factors: an account's
//! transactions, the union of its cards' transactions, are its cards times
//! each card's transactions. The design states the structure with std.cost:
//! a collection field of a record is one owner's fan-out, `cost.union` makes
//! a field the union of its members' fields, `cost.key` and `cost.table`
//! say what a lookup picks, and `cost.order` hints at a fan-out's size.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::Rational;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{ConstId, FieldId, Group as _, ParamId, RecordId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::NodeRef;
use fair_types::kind::TyId;
use fair_types::signs::Signs;

use crate::cost::{Choice, Unit};
use crate::eval::Eval;
use crate::interp::interpreted::Interpreted;
use roles::{CostRole, CostRoles};

/// The declarations of std.cost the cost domain reads.
mod roles {
    use fair_lang_derive::Role;

    /// The declarations of std.cost the cost domain reads.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
    #[role(field, find)]
    pub(crate) enum CostRole {
        /// The mark of a record a store holds as a table.
        #[role(record)]
        Table,
        /// The fields of the record a filter on reads through an index.
        TableKeys,
        /// The mark of a field an index picks values of its record by.
        #[role(record)]
        Key,
        /// Whether the index picks one value for each value of the field.
        KeyUnique,
        /// The mark of a field whose collection is the union of its members' fields.
        #[role(record)]
        Union,
        /// The collection field of the same record whose members' fields it joins.
        UnionOver,
        /// The field of each member it joins.
        UnionOf,
        /// The mark of a field whose collection's size a hint states.
        #[role(record)]
        Order,
        /// The power of 10 the collection holds about.
        OrderLog10,
        /// The mark of a function whose calls read other rows than its body.
        #[role(record)]
        Uses,
        /// The collection a call of the function reads.
        UsesRows,
        /// The number of rows more a call of the function reads.
        UsesN,
        /// The mark of an op a function's body says what it reads.
        #[role(record)]
        Runs,
        /// The function whose body says what a call of the op reads.
        RunsBody,
        /// The mark of a function each call of which is one call to another service.
        #[role(record)]
        Call,
        /// The service a call goes to.
        CallTo,
        /// The quota a call draws on.
        CallQuota,
    }
}

/// The words of std.cost's marks the cost domain reads, for the load's mark check.
pub const WORDS: Words = CostRole::WORDS;

/// Checks that `model` declares every std.cost role the cost domain reads.
///
/// # Errors
/// Std lacks a role the cost domain reads.
pub fn declared(model: &Modelled) -> Result<(), StdError> {
    todo!()
}

/// A factor a size is a product of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Factor(Of);

/// What a factor is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Of {
    /// A field of one value of a record: one owner's collection, or a number.
    Field(FieldId),
    /// What one value of a key field picks of the collection of a field,
    /// where the filter reads one field's.
    Key(FieldId, Option<FieldId>),
    /// An input of the body, or a const.
    Input(Sym),
    /// What one call of a function the domain reads by its contract gives,
    /// each call by its number, since each call's arguments bound its own.
    Gives(Sym, u32),
    /// A collection the design names nowhere.
    Unnamed,
}

impl Factor {
    /// The field `field` of one value of its record.
    pub(crate) const fn field(field: FieldId) -> Factor {
        todo!()
    }

    /// The input or const `input`.
    pub(crate) const fn input(input: Sym) -> Factor {
        todo!()
    }

    /// What the call numbered `call` of `function` gives.
    pub(crate) const fn gives(function: Sym, call: u32) -> Factor {
        todo!()
    }

    /// A collection the design names nowhere.
    pub(crate) const UNNAMED: Factor = Factor(Of::Unnamed);

    /// The field or the input it is the value of, where it is one's.
    pub(crate) const fn read(self) -> Option<Choice> {
        todo!()
    }

    /// Whether it is an input or what a call gives, read whole: a value a
    /// bound on one value bounds, unlike a field's, which is every value's.
    pub(crate) const fn whole(self) -> bool {
        todo!()
    }

    /// Whether it is a collection the design names nowhere.
    pub(crate) fn unnamed(self) -> bool {
        todo!()
    }

    /// It with the call it is of renumbered by `place`, where it is one's.
    pub(crate) fn renumbered(self, place: &BTreeMap<u32, u32>) -> Factor {
        todo!()
    }

    /// The number of the call it is of, where it is one's.
    pub(crate) const fn call(self) -> Option<u32> {
        todo!()
    }
}

/// A product of factors, each to a power: the size of a collection, or the
/// rows a loop over each in turn reads.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Monomial(BTreeMap<Factor, u32>);

impl Monomial {
    /// One row: the product of no factor.
    #[must_use]
    pub fn one() -> Monomial {
        todo!()
    }

    /// `factor` alone.
    #[must_use]
    pub fn of(factor: Factor) -> Monomial {
        todo!()
    }

    /// It times `other`.
    #[must_use]
    pub fn times(&self, other: &Monomial) -> Monomial {
        todo!()
    }

    /// Each factor, with its power.
    pub fn factors(&self) -> impl Iterator<Item = (Factor, u32)> + '_ {
        todo!()
    }

    /// The highest power of a factor in it, 0 in one row.
    #[must_use]
    pub fn highest(&self) -> u32 {
        todo!()
    }

    /// How many factors it multiplies, each as often as its power.
    #[must_use]
    pub fn degree(&self) -> u32 {
        todo!()
    }

    /// Whether `other` multiplies each factor it does at least as often.
    #[must_use]
    pub fn divides(&self, other: &Monomial) -> bool {
        todo!()
    }

    /// It less each factor of `part`, to its power, where `part` divides it.
    #[must_use]
    pub fn over(&self, part: &Monomial) -> Monomial {
        todo!()
    }

    /// It with `each` of each factor in its place.
    pub(crate) fn mapped(&self, each: impl Fn(Factor) -> Factor) -> Monomial {
        todo!()
    }

    /// It less `factor`, and the power it had.
    pub(crate) fn without(&self, factor: Factor) -> (Monomial, u32) {
        todo!()
    }

    /// The one factor it is, where it is one to the power 1.
    #[must_use]
    pub fn alone(&self) -> Option<Factor> {
        todo!()
    }
}

/// Where a factor stands in the design's ownership tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// A collection of one value of the record.
    Owned(RecordId),
    /// A named number, such as a plan's limit, that is no collection.
    Limit,
    /// A collection whose owner the design does not state: a table with
    /// no union, what a call gives, a parameter's or an unnamed one.
    Unstructured,
}

/// How large a monomial may grow, least first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Class {
    /// It is one row: a constant bounds it.
    Fixed,
    /// Only named numbers with no constant limit make it.
    Limited,
    /// It grows with a collection.
    Growing,
}

/// How widely a monomial reads, ordered narrowest first: its class, then
/// for a collection one owner's data by its depth in the ownership tree,
/// and last a collection no owner states.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Width(Class, bool, std::cmp::Reverse<usize>);

impl Width {
    /// How large the monomial may grow.
    #[must_use]
    pub const fn class(self) -> Class {
        todo!()
    }
}

/// The most a budget allows a command to read.
#[derive(Clone, Debug)]
pub struct Ceiling {
    allows: Allows,
    said: CitedText<Cited>,
}

/// What a ceiling allows.
#[derive(Clone, Debug)]
enum Allows {
    /// A number a constant bounds.
    Constant,
    /// Each factor of a field's monomial, to its power.
    Of(Monomial),
    /// Each collection of one value of the record or of a record below it.
    Below(RecordId),
    /// Each factor once.
    All,
}

impl Ceiling {
    /// The ceiling as a reader reads it.
    #[must_use]
    pub const fn said(&self) -> &CitedText<Cited> {
        todo!()
    }
}

/// What a filter on a key reads, and the fields of the key's record it may compare.
#[derive(Clone, Debug)]
pub(crate) struct Lookup {
    picks: Picks,
    /// The fields of the record the key holds, each of which a filter may compare.
    pub(crate) fields: BTreeSet<FieldId>,
}

/// What one value of a key picks.
#[derive(Clone, Copy, Debug)]
enum Picks {
    /// One value: a unique index.
    One,
    /// A set of its own: an index that is not unique.
    Set,
    /// The collection of the key's record that holds the filtered record.
    Held(FieldId),
}

/// The factor table: what each factor of a design is, where it stands in
/// the ownership tree, and what each union and key reads.
pub struct Growth<'m> {
    model: &'m Modelled,
    pub(crate) roles: CostRoles<'m>,
    /// Each union field's field over and field of.
    unions: BTreeMap<FieldId, (FieldId, FieldId)>,
    /// Each key field's lookup.
    keys: BTreeMap<FieldId, Lookup>,
    /// Each field's order of magnitude, where a hint states it.
    orders: BTreeMap<FieldId, i64>,
    /// Each field whose `cost.union` joins no fields as a union does, with
    /// where the union is written.
    misread: Vec<(Declared<'m, kind::Field>, NodeRef)>,
    /// The fields of records a singleton `var` holds whose members are of a
    /// `cost.table` record and which no union structures: whole tables.
    tables: BTreeSet<FieldId>,
    /// Each record's records below it: those its collection fields hold.
    owns: BTreeMap<RecordId, BTreeSet<RecordId>>,
    /// Each record's depth: the longest chain of owners above it.
    depth: BTreeMap<RecordId, usize>,
}

impl<'m> Growth<'m> {
    /// The factor table of the model `within` interprets, with what std.cost's marks state.
    ///
    /// # Errors
    /// Std lacks a role the cost domain reads.
    pub(crate) fn of(within: &'m Interpreted) -> Result<Growth<'m>, StdError> {
        todo!()
    }

    /// Reads each field's union, key and hint, and each record's owned records.
    fn read_fields(&mut self, eval: &mut Eval<'m>) {
        todo!()
    }

    /// Whether `over` is a collection field of `field`'s own record and `of`
    /// a field of the records `over` holds, as a union joins them.
    fn joins(
        &self,
        field: Declared<'m, kind::Field>,
        over: Declared<'m, kind::Field>,
        of: Declared<'m, kind::Field>,
    ) -> bool {
        todo!()
    }

    /// Each field whose `cost.union` joins no fields as a union does, which
    /// is a factor of its own, with where the union is written.
    pub fn misread(&self) -> impl Iterator<Item = (Declared<'m, kind::Field>, NodeRef)> + '_ {
        todo!()
    }

    /// Reads each `cost.table`'s keys, after any `cost.key`, and the whole tables.
    fn read_tables(&mut self, eval: &mut Eval<'m>) {
        todo!()
    }

    /// Each record's depth: the longest chain of owners above it, a record
    /// no other owns at 0, and at most the number of owners where owners
    /// own each other in a cycle.
    fn depths(&self) -> BTreeMap<RecordId, usize> {
        todo!()
    }

    /// The type of a field, a parameter or a const.
    fn ty<V: Signs<Sig = TyId>>(&self, of: V) -> Option<TyId> {
        todo!()
    }

    /// Whether the type of `of`, a field, a parameter or a const, is a list or a set.
    fn collects<V: Signs<Sig = TyId>>(&self, of: V) -> bool {
        todo!()
    }

    /// The records a field's type names, through its collection.
    fn records(&self, field: Declared<'m, kind::Field>) -> Vec<Declared<'m, kind::Record>> {
        todo!()
    }

    /// The fields of the records a field's type names.
    fn fields_of(&self, field: Declared<'m, kind::Field>) -> Vec<Declared<'m, kind::Field>> {
        todo!()
    }

    /// The size of `factor`: a field's as [`Growth::field`] gives it, else itself.
    pub(crate) fn size(&self, factor: Factor) -> Monomial {
        todo!()
    }

    /// The size of the field `field` of one value of its record: the
    /// product of its union's factors, where it has one, else itself.
    pub(crate) fn field(&self, field: FieldId) -> Monomial {
        todo!()
    }

    /// The factors `field` of one value of its record multiplies, as [`Growth::field`] gives them.
    pub fn factors_of(&self, field: Declared<'m, kind::Field>) -> impl Iterator<Item = Factor> {
        todo!()
    }

    /// The size of `field`, through no union in `open` again.
    fn expanded(&self, field: FieldId, open: &mut Vec<FieldId>) -> Monomial {
        todo!()
    }

    /// The lookup a filter on the key `key` reads, where it is a key.
    pub(crate) fn lookup(&self, key: FieldId) -> Option<&Lookup> {
        todo!()
    }

    /// What one value of the key of `lookup`, `key`, picks of the
    /// collection of the field `of`, where the filter reads one field's;
    /// and, where it picks a set of its own, that set, which is among the
    /// members of that collection.
    pub(crate) fn picks(
        &self,
        key: FieldId,
        lookup: &Lookup,
        of: Option<FieldId>,
    ) -> (Monomial, Option<Factor>) {
        todo!()
    }

    /// Where `factor` stands in the ownership tree.
    fn place(&self, factor: Factor) -> Place {
        todo!()
    }

    /// How widely `size` reads.
    #[must_use]
    pub fn width(&self, size: &Monomial) -> Width {
        todo!()
    }

    /// Whether `factor` stands for its limit `most` rather than for itself:
    /// where `most` reads no more widely, or, for what a key picks, which
    /// reads less than the collection it is among, less widely.
    #[must_use]
    pub fn stands_for(&self, factor: Factor, most: &Monomial) -> bool {
        todo!()
    }

    /// The order of magnitude of `size` the hints state, the sum of each
    /// hinted factor's power of 10 times its power: none where no factor has one.
    #[must_use]
    pub fn magnitude(&self, size: &Monomial) -> Option<i64> {
        todo!()
    }

    /// The order of magnitude a hint states of `factor`.
    fn hint(&self, factor: Factor) -> Option<i64> {
        todo!()
    }

    /// The ceiling of a plain budget of `unit`: a number a constant bounds.
    #[must_use]
    pub fn constant(unit: Unit) -> Ceiling {
        todo!()
    }

    /// The ceiling of a budget of `unit`, `within` a field or a record,
    /// every factor once where `all`, or a constant's where neither: none
    /// where `within` names neither a field nor a record, or the budget
    /// states both.
    #[must_use]
    pub fn ceiling(
        &self,
        within: Option<Declared<'m, Any>>,
        all: bool,
        unit: Unit,
    ) -> Option<Ceiling> {
        todo!()
    }

    /// The part of `size` past `ceiling`: each factor it does not admit, to its power.
    #[must_use]
    pub fn past(&self, ceiling: &Ceiling, size: &Monomial) -> Monomial {
        todo!()
    }

    /// Whether `ceiling` admits `factor` once.
    #[must_use]
    pub fn admits(&self, ceiling: &Ceiling, factor: Factor) -> bool {
        todo!()
    }

    /// Whether `owner` is `record` or a record below it.
    fn below(&self, record: RecordId, owner: RecordId) -> bool {
        todo!()
    }

    /// A factor as a reader reads it, with its hint where it has one.
    #[must_use]
    pub fn cite(&self, factor: Factor) -> CitedText<Cited> {
        todo!()
    }

    /// The factors of `size`, each with its power, joined by `×`; `1` for one row.
    #[must_use]
    pub fn said(&self, size: &Monomial) -> CitedText<Cited> {
        todo!()
    }
}
