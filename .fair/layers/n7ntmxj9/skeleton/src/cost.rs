//! The rows a body reads: the one interpretation over the cost domain,
//! whose values are the sizes of collections, as monomials over the
//! factors of [`Growth`]. [`Reckoner`] is its one face. A loop reads its
//! collection and its body once per member, a call reads what its body
//! reads, or the rows its `cost.uses` names, and a filter on a key reads
//! what the key picks. What a body reads is a sum of products, each read
//! in the states its guard allows and inside the calls of marked functions
//! and ops that read all of it. What the interpreter assumes of a body's
//! inputs, their refinements and their records' invariants, gives the
//! domain the bounds of the factors it reads.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang_base::Rational;
use fair_names::standard::StdError;
use fair_names::symbols::{Callable, FieldId, Group as _, ParamId, Sym};
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::value::ModelNoValue;
use fair_terms::TermRef;
use fair_value::EvalValue;

use crate::eval::Eval;
use crate::growth::{Factor, Growth, Monomial};
use crate::interp::handles::{
    ArmAt, CallAt, Calling, DataShape, DeclaredData, Entity, Enumerated, Given, OpaqueSort, PartAt,
    ReadOpen, Token, Unmeant,
};
use crate::interp::interpreted::Interpreted;
use crate::interp::session::Interpreting;
use crate::interp::theory::{
    CallBody, CoreNatives, LawBody, MemberKeys, MemberValue, Readout, Sorts, Theory, TupleHolds,
    ValueHolds, World,
};
use crate::limit::Limit;

/// An enum value a guard tells states apart by.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Choice {
    /// A field of a record, of every value of the record.
    Field(FieldId),
    /// An input of the body, or a const.
    Input(Sym),
}

/// The arms of an enum value a truth allows, each by its place from 0.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Arms {
    /// One of these.
    In(BTreeSet<u32>),
    /// None of these.
    Out(BTreeSet<u32>),
}

impl Arms {
    /// The arms both allow.
    fn and(&self, other: &Arms) -> Arms {
        todo!()
    }

    /// The arms either allows.
    fn or(&self, other: &Arms) -> Arms {
        todo!()
    }

    /// Whether every arm it allows, `other` allows.
    fn within(&self, other: &Arms) -> bool {
        todo!()
    }

    /// Whether it allows `arm`.
    fn allows(&self, arm: u32) -> bool {
        todo!()
    }

    /// The arms it names.
    const fn named(&self) -> &BTreeSet<u32> {
        todo!()
    }
}

/// The most states [`Guard::split`] tells apart before it keeps the guard whole.
const MOST_STATES: usize = 1024;

/// The most disjuncts a truth keeps apart for a loop to read each by its
/// own lookup, past which a loop reads the truth whole.
const MOST_DISJUNCTS: usize = 64;

/// What a truth allows of enum values: for each it names, the arms it
/// allows, each one's in turn. It allows every state the truth holds in,
/// and more where the truth reads what the domain does not.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Guard(BTreeMap<Choice, Arms>);

impl Guard {
    /// That `choice` is one of `arms`.
    fn of(choice: Choice, arms: Arms) -> Guard {
        todo!()
    }

    /// Each enum value it names, with the arms it allows.
    pub fn arms(&self) -> impl Iterator<Item = (Choice, &Arms)> {
        todo!()
    }

    /// It where the input `input` is the value `given`. Where `given` is a
    /// known arm, it is none if it allows no such arm. Where `given` is a
    /// field's or an input's value, what it allows of `input` it allows of
    /// that one. Otherwise it allows every arm of `input`.
    fn given(&self, input: Sym, given: &Gauged) -> Option<Guard> {
        todo!()
    }

    /// Whether some state allows both it and `other`.
    #[must_use]
    pub(crate) fn meets(&self, other: &Guard) -> bool {
        todo!()
    }

    /// Whether every state it allows, `other` allows.
    #[must_use]
    pub fn within(&self, other: &Guard) -> bool {
        todo!()
    }

    /// The states it allows that `guards` tell apart, each one arm of each
    /// enum value they name: each arm a guard names, and the first arm none
    /// names where `arms`, the number of arms of a value's enum, leaves
    /// one, or an arm past every enum's where it is not known. None past
    /// [`MOST_STATES`] states.
    #[must_use]
    pub fn split(
        &self,
        guards: &[&Guard],
        arms: impl Fn(Choice) -> Option<usize>,
    ) -> Option<Vec<Guard>> {
        todo!()
    }

    /// What both allow.
    #[must_use]
    pub(crate) fn and(&self, other: &Guard) -> Guard {
        todo!()
    }

    /// What either allows, of the enum values both name.
    fn or(&self, other: &Guard) -> Guard {
        todo!()
    }

    /// The one enum value it names, where it names one.
    fn one(&self) -> Option<(Choice, &Arms)> {
        todo!()
    }

    /// Whether it allows every state `other` allows: it allows every state, or is `other`.
    fn holds_of(&self, other: &Guard) -> bool {
        todo!()
    }
}

/// A monomial of factors, where its guard allows: the rows a loop over each
/// in turn reads in a case its guard picks.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Product {
    size: Monomial,
    when: Guard,
    /// The marked functions and ops whose calls read it, its factors all read inside them.
    inside: BTreeSet<Sym>,
}

impl Product {
    /// `size`, in every state.
    fn of(size: Monomial) -> Product {
        todo!()
    }

    /// The factors it multiplies.
    #[must_use]
    pub const fn size(&self) -> &Monomial {
        todo!()
    }

    /// The states where a body reads it.
    #[must_use]
    pub const fn when(&self) -> &Guard {
        todo!()
    }

    /// The marked functions and ops whose calls read it, each of its factors read inside them.
    #[must_use]
    pub const fn inside(&self) -> &BTreeSet<Sym> {
        todo!()
    }

    /// It times `other`, read inside what both are, or what one is where
    /// the other multiplies no factor.
    fn times(&self, other: &Product) -> Product {
        todo!()
    }

    /// Whether `other` multiplies every factor this does in every state it
    /// is read, inside no function this is not, so it is at least as large
    /// and stands for it.
    fn within(&self, other: &Product) -> bool {
        todo!()
    }

    /// The one factor the design names that it is in every state, where it is one.
    fn alone(&self) -> Option<Factor> {
        todo!()
    }
}

/// A sum of products: the rows a body reads, or a collection's size.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Magnitude(Vec<Product>);

impl Magnitude {
    /// One row: a size that rests on no collection.
    fn one() -> Magnitude {
        todo!()
    }

    /// The size of `factor` alone.
    fn of(factor: Factor) -> Magnitude {
        todo!()
    }

    /// The size `size`, in every state.
    fn sized(size: Monomial) -> Magnitude {
        todo!()
    }

    /// It, read only where `guard` allows.
    fn when(&self, guard: &Guard) -> Magnitude {
        todo!()
    }

    /// Its products, none of which another holds.
    pub fn products(&self) -> impl Iterator<Item = &Product> {
        todo!()
    }

    /// It plus `other`, keeping no product another holds.
    fn plus(&self, other: &Magnitude) -> Magnitude {
        todo!()
    }

    /// It times `other`.
    fn times(&self, other: &Magnitude) -> Magnitude {
        todo!()
    }

    /// It times itself, `n` times over.
    fn power(&self, n: usize) -> Magnitude {
        todo!()
    }

    /// It with `by` put in for each time a product multiplies `factor`.
    fn put(&self, factor: Factor, by: &Magnitude) -> Magnitude {
        todo!()
    }

    /// It where the input `input` is `given`, as [`Guard::given`] reads each product's guard.
    fn given(&self, input: Sym, given: &Gauged) -> Magnitude {
        todo!()
    }

    /// It read inside a call of `of`.
    fn inside(&self, of: Sym) -> Magnitude {
        todo!()
    }

    /// It with each call whose result it multiplies numbered by its place
    /// among those calls, so two readings of one body, which number their
    /// calls apart, give the same.
    fn by_call_order(&self) -> Magnitude {
        todo!()
    }
}

/// The most a factor may be.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Most {
    /// A number.
    Constant(i128),
    /// A sum of products of factors the design names in every state, such
    /// as a collection a subset is of, or the count of what one of several
    /// cases gives.
    Count(Magnitude),
}

/// A bound that what a body assumes states, in the states its guard allows:
/// on one factor, or on a product of several by a number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bound {
    /// The states it holds in.
    pub when: Guard,
    /// The product bound.
    pub size: Monomial,
    /// The most it is.
    pub most: Most,
}

/// What a budget counts a body's work in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Unit {
    /// The rows it reads.
    Rows,
    /// The calls it makes to other services.
    Calls,
}

impl Unit {
    /// Each unit, rows first.
    pub const ALL: [Unit; 2] = match Unit::Rows {
        // A unit added fails to compile here until the list holds it.
        Unit::Rows | Unit::Calls => [Unit::Rows, Unit::Calls],
    };
}

/// Its word: `rows` or `calls`.
impl std::fmt::Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// One measure of a body's work: the rows it reads, or its calls of one
/// function `via cost.call`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Measure {
    /// The rows it reads.
    Rows,
    /// Its calls of the function.
    Calls(Sym),
}

impl Measure {
    /// The unit it counts in.
    #[must_use]
    pub const fn unit(self) -> Unit {
        todo!()
    }
}

/// What a body spends, each measure of one reading apart: the rows it
/// reads, which every body has, none where it reads no collection, and its
/// calls of each function it calls.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Work(BTreeMap<Measure, Magnitude>);

impl Default for Work {
    fn default() -> Work {
        todo!()
    }
}

impl Work {
    /// `each` measure, with its rows where `each` has none.
    fn of(each: impl IntoIterator<Item = (Measure, Magnitude)>) -> Work {
        todo!()
    }

    /// One call of `of`.
    fn call(of: Sym) -> Work {
        todo!()
    }

    /// The rows `rows`.
    fn read(rows: &Magnitude) -> Work {
        todo!()
    }

    /// Each measure it spends, rows first, then each function's calls.
    pub fn measures(&self) -> impl Iterator<Item = (Measure, &Magnitude)> {
        todo!()
    }

    /// It less its measures of `unit`.
    fn without(&self, unit: Unit) -> Work {
        todo!()
    }

    /// It and `other`, spent one after the other.
    fn plus(&self, other: &Work) -> Work {
        todo!()
    }

    /// It with `each` of each measure in its place.
    fn each(&self, each: impl Fn(&Magnitude) -> Magnitude) -> Work {
        todo!()
    }
}

/// What computing a value spends.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Cost {
    work: Work,
    /// The functions it calls whose reads are not known: those with no
    /// body and no `cost.uses` or `cost.runs`, and those that call themselves.
    unknown: BTreeSet<Sym>,
    /// Whether some part of it has no meaning the interpretation reads.
    unmeant: bool,
}

impl Cost {
    /// It and `other`, spent one after the other.
    fn and(&self, other: &Cost) -> Cost {
        todo!()
    }

    /// Its work done once for each member of a collection of `over`'s size.
    fn looped(&self, over: &Magnitude) -> Cost {
        todo!()
    }

    /// It and the rows `rows`.
    fn reading(&self, rows: &Magnitude) -> Cost {
        todo!()
    }

    /// Its work done only where `guard` allows.
    fn when(&self, guard: &Guard) -> Cost {
        todo!()
    }
}

/// What a value of the cost domain is, apart from what it costs.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Shape {
    /// Its size, where it is a collection: the most it holds.
    size: Option<Magnitude>,
    /// The most it is, where it counts members of collections.
    count: Option<Magnitude>,
    /// Whether its size or count is at least each of its products, so a
    /// bound on it bounds them: a field's length is, and a filter's is not.
    exact: bool,
    /// The number it is, where it is one.
    number: Option<Rational>,
    /// What each of its members is, where it is a collection.
    each: Option<Box<Shape>>,
    /// What the domain knows of this one value, which none of a
    /// collection's members keeps.
    own: Own,
}

/// What the domain knows of one value: whose value it is, the enum value
/// or the members it is written as, and the truth it is.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Own {
    /// The field or the input it is the value of, where it is one's.
    read: Option<Choice>,
    /// The enum value it is, by its place among its enum's.
    arm: Option<u32>,
    /// The enum values it holds, where it is a collection written of them.
    arms: Option<BTreeSet<u32>>,
    /// Its members, where it is a collection written of them, each of
    /// which a loop over it reads as itself.
    items: Option<Vec<Gauged>>,
    /// Where it is a truth, what it allows of enum values, and whether
    /// that is the truth, as [`Checked`] holds them.
    allows: Option<(Guard, bool)>,
    /// Where it is a truth the domain knows in every state, that truth, as
    /// [`Checked`] holds it, so a call that gives it keeps it.
    known: Option<bool>,
    /// Where it is an optional made in the body, whether it holds a value:
    /// a value put into one, or `none`.
    held: Option<bool>,
    /// Whether it is a count of at least 1: the length of a collection
    /// written with members.
    nonempty: bool,
}

impl Shape {
    /// A value of which the domain knows `own` alone.
    fn of(own: Own) -> Shape {
        todo!()
    }

    /// It, where it holds at most what it held: a part of it, or one of several.
    fn within(&self) -> Shape {
        todo!()
    }

    /// It, as one member of a collection whose first member it is.
    fn one_of(&self) -> Shape {
        todo!()
    }

    /// It with no members written out, as a collection made of it holds others.
    fn unwritten(&self) -> Shape {
        todo!()
    }

    /// It with the calls of its size, count, members' shape and members
    /// written out each numbered as [`Magnitude::by_call_order`] numbers them.
    fn by_call_order(&self) -> Shape {
        todo!()
    }
}

/// The count `a` and `b` give joined by `join`: exact where each side is
/// an exact count or a number `keeps` keeps it at least as large. A scalar
/// counted whole may be below 0, so it keeps none, and it counts only
/// where the other side is one `bounds` says keeps its bound.
fn joined<'g>(
    a: &'g Gauged,
    b: &'g Gauged,
    join: impl Fn(&Magnitude, &Magnitude) -> Magnitude,
    keeps: impl Fn(Rational) -> bool,
    bounds: impl Fn(&Gauged) -> bool,
) -> Shape {
    todo!()
}

/// Where a value comes from, which a filter on a key reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Origin {
    /// A value of no loop's member.
    #[default]
    Read,
    /// The member of the loop by this number.
    Member(u32),
    /// The field `key` of the member of the loop `by`.
    Key { by: u32, key: FieldId },
    /// A field below the field `key` of the member of the loop `by`,
    /// through the key's field `first`.
    Below {
        by: u32,
        key: FieldId,
        first: FieldId,
    },
}

/// A comparison of a loop's member's key with a value read of no other
/// field of the member: of the key whole, or of its field `first`. Two
/// records compare field by field, so `t.card = c` compares each field of
/// the key. The key whole may be among the members of a collection,
/// `t.card_id ∈ ids`.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Compared {
    by: u32,
    key: FieldId,
    first: Option<FieldId>,
    among: Option<Among>,
}

/// A collection a key whole is among: its size, and what computing it costs.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Among {
    size: Magnitude,
    cost: Cost,
}

impl Origin {
    /// The origin of its field.
    fn field(self, field: FieldId) -> Origin {
        todo!()
    }

    /// The loop whose member it is read of, where it is.
    const fn of(self) -> Option<u32> {
        todo!()
    }

    /// What `self = other` compares of a key, against a value not read of
    /// the same member.
    fn keyed(self, other: Origin) -> Option<Compared> {
        todo!()
    }
}

/// A value of the cost domain.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Gauged {
    cost: Cost,
    shape: Shape,
    origin: Origin,
}

impl Gauged {
    /// A value that costs what `parts` cost together, and is nothing the domain reads.
    fn of<'a>(parts: impl IntoIterator<Item = &'a Gauged>) -> Gauged {
        todo!()
    }

    /// A value of the shape `shape`, costing what `parts` cost together.
    fn shaped<'a>(shape: Shape, parts: impl IntoIterator<Item = &'a Gauged>) -> Gauged {
        todo!()
    }

    /// Its size, where it is a collection: none where it is no collection
    /// the domain knows the size of.
    fn size(&self) -> Magnitude {
        todo!()
    }

    /// The most it counts: its count, else, where it is an input, a const
    /// or what a call gives read whole, its own size, which is a scalar's
    /// value as a collection's is its length. A field's size is every
    /// value's, so a bound on one value's field bounds no size.
    fn counted(&self) -> Option<&Magnitude> {
        todo!()
    }

    /// That the one collection it counts exactly holds a member, where it counts one.
    fn member_fill(&self) -> Option<Fill> {
        todo!()
    }

    /// That it, an optional of one factor, holds a value.
    fn value_fill(&self) -> Option<Fill> {
        todo!()
    }

    /// The rows it stands for as a number of rows: a number, a constant,
    /// its count, or its size. None where it is none the domain knows.
    fn rows(&self) -> Option<Magnitude> {
        todo!()
    }

    /// Clears the computation cost on this already-evaluated value and any
    /// literal member items it carries, while preserving its size, shape, and origin.
    fn clear_cost(&mut self) {
        todo!()
    }
}

/// A truth of the cost domain: what computing it costs, the bounds it
/// states, the keys of loops it compares, and the arms of enum values it
/// allows, which are the truth where `exact`, and whether it is a constant.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Checked {
    /// What it costs, less computing and reading the collections of
    /// `keyed` that a key is among, which a lookup does once and
    /// [`Checked::cost`] adds.
    unlooked: Cost,
    bounds: Vec<Bound>,
    keyed: Vec<Compared>,
    guard: Guard,
    exact: bool,
    /// The truth it is in every state, where it is a constant, which the
    /// interpreter folds so a case it rules out is never read.
    known: Option<bool>,
    /// Where it is a disjunction of which some disjunct compares a key, its
    /// disjuncts, none a disjunction, so a loop reads the members each picks
    /// apart: a lookup in place of a whole read where one does.
    disjuncts: Vec<Checked>,
    /// What it states of whether collections hold a member and optionals a value.
    fills: Fills,
}

/// That a collection holds a member, or that an optional holds a value,
/// each by its factor: an optional of a list and the list share one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Fill {
    factor: Factor,
    /// Whether it is a collection's member, rather than an optional's value.
    member: bool,
}

/// What a truth states of whether collections hold a member and optionals
/// a value, which an input's type that states it makes known.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Fills {
    /// It is that the size holds it, or that it holds none.
    Exactly(Fill, bool),
    /// Where it holds, each of these holds.
    Implied(BTreeSet<Fill>),
}

impl Default for Fills {
    fn default() -> Fills {
        todo!()
    }
}

impl Fills {
    /// What it states holds.
    fn filled(&self) -> BTreeSet<Fill> {
        todo!()
    }

    /// What `count`, at least `least` or more than it where `strict`,
    /// states: that the one size it counts exactly holds a member, where
    /// that follows, and is all it states at a least of 1, or of 0 where `strict`.
    fn at_least(least: &Gauged, count: &Gauged, strict: bool) -> Fills {
        todo!()
    }
}

impl Checked {
    /// A truth that costs what `parts` cost together, and states nothing.
    fn of<'a>(parts: impl IntoIterator<Item = &'a Cost>) -> Checked {
        todo!()
    }

    /// What it costs where no key it compares is looked up.
    fn cost(&self) -> Cost {
        todo!()
    }

    /// What it costs where the comparison `taken` is the lookup a loop
    /// reads by: each other comparison of a key among a collection
    /// computes and reads it.
    fn cost_taking(&self, taken: Option<&Compared>) -> Cost {
        todo!()
    }

    /// Its disjuncts: those it keeps apart, else itself.
    fn into_disjuncts(self) -> Vec<Checked> {
        todo!()
    }

    /// It, where it is that `of`, an enum field's or input's value, is one of `arms`.
    fn among(self, of: &Gauged, arms: Arms) -> Checked {
        todo!()
    }

    /// Clears the computation cost on this already-evaluated truth.
    fn clear_cost(&mut self) {
        todo!()
    }
}

/// The one factor the design names that `magnitude` is, where it is one.
fn one_factor(magnitude: &Magnitude) -> Option<Factor> {
    todo!()
}

/// The bounds `a ≤ b` states of what `a` counts exactly, of factors the
/// design names: of a factor alone, and of a product of several by a number.
fn at_most(a: &Gauged, b: &Gauged) -> Vec<Bound> {
    todo!()
}

/// What a loop ranges over: its members' size, what computing the
/// collection costs, and what each member is.
#[derive(Clone, Debug)]
pub(crate) struct Over {
    cost: Cost,
    size: Magnitude,
    /// The field whose collection it is, where it is one's.
    of: Option<FieldId>,
    each: Option<Box<Shape>>,
    /// The members written out, where it ranges over items, each of which
    /// a body reads as itself.
    items: Option<Vec<Gauged>>,
}

/// The cost domain: what each value costs, the bounds assumed, and the
/// design's factors, keyed lookups and `cost.uses`.
pub(crate) struct Gauge<'m> {
    /// What each factor is, and what a filter on each key reads.
    growth: Growth<'m>,
    /// For each function with a `cost.uses` and each op with a
    /// `cost.runs`, the work a call of it does: none where it has no
    /// meaning the interpretation reads.
    uses: BTreeMap<Sym, Option<Work>>,
    /// Each function `via cost.call`, with the service its calls go to.
    sites: BTreeMap<Sym, Sym>,
    /// The service the command read last is a call to, where it is one,
    /// whose own functions it calls as its own work.
    serves: Option<Sym>,
    /// For each function with a `cost.uses`, its parameters in order, for
    /// which each call's arguments stand in what it states.
    params: BTreeMap<Sym, Vec<Sym>>,
    /// For each op with a `cost.runs`, what a call of it gives.
    gives: BTreeMap<Sym, Shape>,
    /// The calls read by a contract, which number what each gives.
    calls: u32,
    /// Each function std declares, which reads no rows of a store but the
    /// members of the collections it takes, with the places of the
    /// parameters that take one.
    std: BTreeMap<Sym, Vec<usize>>,
    /// The bounds of consts what a `cost` attribute states reads, which hold in every body.
    standing: Vec<Bound>,
    /// The bounds the body read last assumes.
    bounds: Vec<Bound>,
    /// What the body read last assumes of enum values.
    facts: Guard,
    /// The collections that the body read last assumes hold a member, and
    /// the optionals it assumes hold a value.
    filled: BTreeSet<Fill>,
    /// The loops begun, which number each loop's member.
    loops: u32,
    /// The callees whose bodies are being read, so a call of itself ends.
    open: Vec<Sym>,
    /// The functions and ops whose calls mark what they read as read inside them.
    marked: BTreeSet<Sym>,
}

impl Gauge<'_> {
    /// `work`, which a call of `of` does, done inside it where it is marked.
    fn read_by(&self, of: Sym, work: &Work) -> Work {
        todo!()
    }

    /// Whether `of` is a call to another service than the command's.
    fn calls_out(&self, of: Sym) -> bool {
        todo!()
    }

    /// What a call of `of` costs where its callee's part is `callee`: one
    /// call of `of` in place of the calls `callee` makes where `of` is a
    /// call to another service than the command's, else `callee`.
    fn served(&self, of: Sym, callee: Cost) -> Cost {
        todo!()
    }

    /// The member of a new loop, each `each`.
    fn member(&mut self, each: Option<&Shape>) -> (u32, Gauged) {
        todo!()
    }

    /// The members a loop over `over` binding `vars` members at once reads
    /// its body of, each with its loop's number: each item written out, as
    /// itself, where it binds one; else one member of the collection.
    fn members(&mut self, over: &Over, vars: usize) -> Vec<(u32, Gauged)> {
        todo!()
    }

    /// What a loop over `over` binding `vars` members at once costs,
    /// reading `body` for each member over its `size` members, and the
    /// bounds each states.
    fn held_of_each(
        &mut self,
        over: &Over,
        (vars, size): (usize, &Magnitude),
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> (Cost, Vec<Bound>) {
        todo!()
    }

    /// One of `reads`, the values a loop over `over` gives read of each of
    /// its members, or a value of the shape `none` where it read none.
    fn either(&mut self, over: &Over, mut reads: Vec<Gauged>, none: Shape) -> Box<Gauged> {
        todo!()
    }

    /// The members `over` reads where `filter` holds of the loop `id`'s
    /// member: those its key picks, where it compares the key whole or
    /// each of the key's fields, for each member of a collection the key
    /// whole is among; and what the loop costs, each member read costing
    /// `filter` and `each`, and the collection the key is among computed once.
    fn picked(
        &mut self,
        over: &Over,
        id: u32,
        filter: Option<&Checked>,
        each: &Cost,
    ) -> (Magnitude, Cost) {
        todo!()
    }

    /// What a call of `of` at `args` does, apart from computing them, where
    /// the domain does not read its body: its `cost.uses`, each parameter
    /// read as the rows its argument stands for, or none the design names,
    /// or its `cost.runs`; else work that is not known.
    fn used(&self, of: Sym, args: &[Gauged]) -> Cost {
        todo!()
    }

    /// `work`, which `of` states, at a call of it at `args`: each parameter
    /// of `of` read as the rows its argument stands for, or none the design
    /// names, and as the enum value its argument is.
    fn called_at(&self, of: Sym, work: &Work, args: &[Gauged]) -> Work {
        todo!()
    }
}

/// What a loop over `over` costs, each of the `size` members read costing `each`.
fn looped(over: &Over, size: &Magnitude, each: &Cost) -> Cost {
    todo!()
}

/// Every sort is `()`: the domain reads no sort.
impl<'m> Sorts<'m> for Gauge<'m> {
    type Sort = ();
    type Family = ();
    type Unlaid = ();

    fn truth_sort(&mut self) {
        todo!()
    }

    fn int_sort(&mut self) {
        todo!()
    }

    fn ratio_sort(&mut self) {
        todo!()
    }

    fn text_sort(&mut self) {
        todo!()
    }

    fn list_sort(&mut self, (): &()) {
        todo!()
    }

    fn set_sort(&mut self, (): &()) {
        todo!()
    }

    fn map_sort(&mut self, (): &(), (): &()) {
        todo!()
    }

    fn finite_sort(&mut self, _: Enumerated<'m>) {
        todo!()
    }

    fn family(&mut self, _: DeclaredData<'m>, _: &[()]) {
        todo!()
    }

    fn define(&mut self, (): &(), _: DataShape<'m, ()>) -> Result<(), ()> {
        todo!()
    }

    fn data_sort(&mut self, (): &(), _: &[()]) -> ((), ()) {
        todo!()
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, ()>) {
        todo!()
    }

    fn opaque_sort(&mut self, _: OpaqueSort<'m>) {
        todo!()
    }

    fn failed_sort(&mut self, _: Unmeant<'m>) {
        todo!()
    }
}

impl<'m> Theory<'m> for Gauge<'m> {
    type Value = Box<Gauged>;
    type Truth = Box<Checked>;

    fn answered(&self, v: &Box<Gauged>) -> Readout<EvalValue> {
        todo!()
    }

    fn answered_truth(&self, t: &Box<Checked>) -> Readout<bool> {
        todo!()
    }

    fn truth_of(&mut self, holds: bool) -> Box<Checked> {
        todo!()
    }

    fn number(&mut self, n: Rational, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn text(&mut self, _: &str, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn finite(&mut self, (): &(), arm: ArmAt<'m>) -> Box<Gauged> {
        todo!()
    }

    fn opaque(&mut self, (): &(), _: Token<'m>) -> Box<Gauged> {
        todo!()
    }

    fn as_value(&mut self, t: Box<Checked>) -> Box<Gauged> {
        todo!()
    }

    fn as_truth(&mut self, v: Box<Gauged>) -> Box<Checked> {
        todo!()
    }

    fn not(&mut self, a: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn and(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn or(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn implies(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn iff(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn equal(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn less(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn at_most(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn add(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn sub(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn mul(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn div(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn neg(&mut self, a: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn union(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn inter(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn without(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn concat(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn subset(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn member(&mut self, v: Box<Gauged>, of: Box<Gauged>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn list(&mut self, (): &(), items: Vec<Box<Gauged>>) -> Box<Gauged> {
        todo!()
    }

    fn set(&mut self, (): &(), items: Vec<Box<Gauged>>) -> Box<Gauged> {
        todo!()
    }

    fn empty_map(&mut self, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn map(&mut self, (): &(), pairs: Vec<(Box<Gauged>, Box<Gauged>)>) -> Box<Gauged> {
        todo!()
    }

    fn range(&mut self, low: Box<Gauged>, high: Box<Gauged>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn make(&mut self, (): &(), at: ArmAt<'m>, parts: Vec<Box<Gauged>>) -> Box<Gauged> {
        todo!()
    }

    fn part(&mut self, v: Box<Gauged>, part: PartAt<'m>, (): &(), (): &()) -> Box<Gauged> {
        todo!()
    }

    fn is_arm(&mut self, v: Box<Gauged>, arm: ArmAt<'m>, (): &()) -> Box<Checked> {
        todo!()
    }

    fn inject(&mut self, v: Box<Gauged>, (): &(), (): &()) -> Box<Gauged> {
        todo!()
    }

    fn whole_part(&mut self, v: Box<Gauged>, (): &(), (): &()) -> Box<Gauged> {
        todo!()
    }

    fn choose(&mut self, (): &(), cases: Vec<(Box<Checked>, Box<Gauged>)>, _: bool) -> Box<Gauged> {
        todo!()
    }

    fn failed(&mut self, _: Unmeant<'m>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn tracks_value_cost(&self) -> bool {
        todo!()
    }

    fn bound_value(&mut self, mut value: Box<Gauged>) -> Box<Gauged> {
        todo!()
    }

    fn bound_truth(&mut self, mut truth: Box<Checked>) -> Box<Checked> {
        todo!()
    }

    fn after(&mut self, evaluated: &[Box<Gauged>], mut result: Box<Gauged>) -> Box<Gauged> {
        todo!()
    }

    fn after_truth(&mut self, evaluated: &[Box<Gauged>], mut result: Box<Checked>) -> Box<Checked> {
        todo!()
    }
}

/// The natives, one for each row of the table: each reads its arguments,
/// and those over collections read their members.
macro_rules! gauge_natives {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        impl<'m> CoreNatives<'m> for Gauge<'m> {
            $( fn $method(
                &mut self,
                $first: Box<Gauged>,
                $($rest: Box<Gauged>,)*
                (): &(),
            ) -> Option<Box<Gauged>> {
                Some(Box::new(native(fair_terms::Op::$variant, &$first, &[$(&$rest),*])))
            } )*
        }
    };
}

fair_terms::with_computations!(gauge_natives);

/// The value of the native `op` at `first` and `rest`.
fn native(op: fair_terms::Op, first: &Gauged, rest: &[&Gauged]) -> Gauged {
    todo!()
}

impl<'m> World<'m> for Gauge<'m> {
    type Ranges = Box<Over>;
    type Callee = ();
    type Func = ();

    fn fresh(&mut self, (): &(), of: Entity<'m>) -> Box<Gauged> {
        todo!()
    }

    /// A case's cost reads alike whatever selects it: `choose` guards it.
    fn under<T>(&mut self, _: Box<Checked>, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    /// A place's cost reads alike wherever it is read.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn assume(&mut self, holds: Box<Checked>, given: Given<'m>) {
        todo!()
    }

    fn read_open(&mut self, _: ReadOpen<'m>, _: Option<Box<Checked>>) {
        todo!()
    }

    fn read_unstated(&mut self, _: ReadOpen<'m>) {
        todo!()
    }

    fn callee(&mut self, _: Calling<'m>) {
        todo!()
    }

    fn computed_callee(&mut self, _: Calling<'m>) {
        todo!()
    }

    fn function(&mut self, (): &(), _: &[()], (): &()) {
        todo!()
    }

    // A call to another service is one call wherever its arguments are known.
    fn reads_each_call(&self, of: Callable) -> bool {
        todo!()
    }

    fn apply(&mut self, (): &(), at: CallAt<'m>, args: &[Box<Gauged>]) -> Box<Gauged> {
        todo!()
    }

    fn call(
        &mut self,
        (): &(),
        at: CallAt<'m>,
        args: Vec<Box<Gauged>>,
        (): &(),
        body: CallBody<'_, Self, Box<Gauged>>,
        _: ValueHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Gauged> {
        todo!()
    }

    fn made(&mut self, _: CallAt<'m>, args: Vec<(Box<Gauged>, ())>) -> Box<Checked> {
        todo!()
    }

    fn gave(&mut self, _: CallAt<'m>, args: Vec<(Box<Gauged>, ())>, (): &()) -> Box<Gauged> {
        todo!()
    }

    fn over_items(&mut self, items: Vec<Box<Gauged>>, (): &()) -> Box<Over> {
        todo!()
    }

    fn over_collection(&mut self, of: Box<Gauged>, (): &()) -> Box<Over> {
        todo!()
    }

    fn over_sort(
        &mut self,
        (): &(),
        _: Unmeant<'m>,
        _: ValueHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Over> {
        todo!()
    }

    fn over_range(
        &mut self,
        (low, high): (Box<Gauged>, Box<Gauged>),
        _: Option<usize>,
        (): &(),
    ) -> Box<Over> {
        todo!()
    }

    fn every(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Checked> {
        todo!()
    }

    fn some(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Checked> {
        todo!()
    }

    fn count(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        todo!()
    }

    fn sum(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        todo!()
    }

    fn image(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        todo!()
    }

    fn extreme(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        (): &(),
    ) -> Box<Gauged> {
        todo!()
    }

    fn first_by(
        &mut self,
        over: Box<Over>,
        keys: MemberKeys<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        (): &(),
    ) -> Box<Gauged> {
        todo!()
    }

    fn law(
        &mut self,
        _: &[()],
        _: &[()],
        _: LawBody<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        _: Given<'m>,
    ) -> bool {
        todo!()
    }
}

/// What a body reads, in every state its inputs' types allow.
#[derive(Clone, Debug)]
pub struct Reckoning {
    /// The rows it reads and the calls it makes.
    pub work: Work,
    /// The functions and ops it calls whose reads are not known: those
    /// with no body and no `cost.uses` or `cost.runs`, and those that call
    /// themselves.
    pub unknown: BTreeSet<Sym>,
    /// Whether some part of it has no meaning the interpretation reads.
    pub unmeant: bool,
    /// The bounds on factors it assumes: its inputs' refinements, their
    /// records' invariants, what its calls state, and the contracts of the
    /// consts any body reads.
    pub bounds: Vec<Bound>,
}

/// The cost interpretation of a design's model: one session over the cost
/// domain, which reads no run.
pub struct Reckoner<'m> {
    session: Interpreting<'m, Gauge<'m>>,
    domain: Gauge<'m>,
    /// Each op with a `cost.runs`, and the function it runs.
    runs: BTreeMap<Sym, Declared<'m, kind::Fn>>,
    /// Each function `via cost.call` that names a quota, and the quota.
    quotas: BTreeMap<Sym, Sym>,
}

impl<'m> Reckoner<'m> {
    /// The reckoner of the bodies of the model `within` interprets, with
    /// its factor table and each `cost.uses` and `cost.runs` read, which
    /// marks each product a call of one of `marked` reads as read inside it.
    ///
    /// # Errors
    /// Std lacks a role the cost domain reads.
    pub fn over(within: &'m Interpreted, marked: BTreeSet<Sym>) -> Result<Reckoner<'m>, StdError> {
        todo!()
    }

    /// Reads each function's and inherent op's `cost.uses` and `cost.call`, and each op's `cost.runs`.
    fn read_marks(&mut self, within: &'m Interpreted) {
        todo!()
    }

    /// The factor table the reckoner reads sizes by.
    #[must_use]
    pub const fn growth(&self) -> &Growth<'m> {
        todo!()
    }

    /// Each function `via cost.call` that names a quota, with the `cost.quota` its calls draw on.
    pub fn quotas(&self) -> impl Iterator<Item = (Sym, Sym)> + '_ {
        todo!()
    }

    /// The service or op a call of `function` is a call to, where it is `via cost.call`.
    #[must_use]
    pub fn calls_to(&self, function: Sym) -> Option<Sym> {
        todo!()
    }

    /// The function the `cost.runs` of `op` names, where it has one that reads.
    #[must_use]
    pub fn runs(&self, op: Declared<'m, kind::Op>) -> Option<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// Takes the members of the collection `rows` and `n` rows more as what
    /// each call of `function` reads, where a parameter they name stands
    /// for what the call's argument does. Where `rows` or `n` has no
    /// meaning the interpretation reads, or `n` stands for no number of
    /// rows, a call of `function` reads rows that are not known. It states
    /// rows alone, so a call it names makes no call.
    fn uses(&mut self, function: Declared<'m, kind::CallableDecl>, [rows, n]: [TermRef<'m>; 2]) {
        todo!()
    }

    /// The domain's value of `term`, which a `cost` attribute states: what
    /// reading it assumes of consts holds in every body, and nothing else
    /// it assumes does.
    fn stated(&mut self, term: TermRef<'m>) -> Option<Gauged> {
        todo!()
    }

    /// Keeps what the last reading assumed of consts alone, such as a
    /// hole's contract, as holding in every body, and drops the rest.
    fn keep_consts(&mut self) {
        todo!()
    }

    /// Keeps each of `assumed` of consts alone as holding in every body,
    /// since the session reads a const's contract once, in the first body
    /// that reads the const.
    fn keep(&mut self, assumed: &[Bound]) {
        todo!()
    }

    /// Takes the parameters of `function`, for which each call's arguments
    /// stand in what its `cost.uses` states.
    fn takes(&mut self, function: Declared<'m, kind::CallableDecl>) {
        todo!()
    }

    /// The parameters of `function`, in order.
    fn params_of(&self, function: Declared<'m, kind::CallableDecl>) -> Vec<Sym> {
        todo!()
    }

    /// Takes, for each op and the function its `cost.runs` names, what a
    /// call of the function reads and gives as what each call of the op
    /// does, read again until none changes but in the numbers of its calls,
    /// so an op's function may call another op. Where that is not known, a
    /// call of the op reads rows that are not known.
    fn read_runs(&mut self, ops: &[(Declared<'m, kind::Op>, Declared<'m, kind::Fn>)]) {
        todo!()
    }

    /// The bounds each of `limits` states of factors in the states its guard
    /// allows, and what a call of each of `functions` reads, or why its
    /// body has no meaning the interpretation reads: its `cost.uses` where
    /// it has one, else its body's reads, its inputs each a value of its own
    /// of what its type asks, in each case the inputs' types allow. Each
    /// holds the bounds of the consts any of them, or any limit, reads.
    pub fn reckon(
        &mut self,
        limits: &[Limit<'m>],
        functions: &[Declared<'m, kind::CallableDecl>],
    ) -> (Vec<Vec<Bound>>, Vec<Result<Reckoning, ModelNoValue<'m>>>) {
        todo!()
    }

    /// What a call of `function` does, in each case its inputs' types
    /// allow: where it is a call to a service, the calls it makes to that
    /// service are its own work.
    fn of(
        &mut self,
        function: Declared<'m, kind::CallableDecl>,
    ) -> Result<Reckoning, ModelNoValue<'m>> {
        todo!()
    }

    /// The value a call of `function` gives, as [`Reckoner::called`] reads it
    /// from the bounds that hold in every body, with the bounds and the
    /// facts of enum values its body assumes. The bounds it assumes of
    /// consts alone hold in every body from then on.
    ///
    /// # Errors
    /// Its body has no meaning the interpretation reads.
    fn read_body(
        &mut self,
        function: Declared<'m, kind::CallableDecl>,
    ) -> Result<(Gauged, Vec<Bound>, Guard), ModelNoValue<'m>> {
        todo!()
    }

    /// The bounds `limit` states of factors in the states its guard allows,
    /// none where the domain does not read it.
    fn limit(&mut self, limit: &Limit<'m>) -> Vec<Bound> {
        todo!()
    }

    /// The value a call of `function` gives, costing what it reads: its
    /// body's, where a `cost.uses` replaces what the body reads.
    fn called(
        &mut self,
        function: Declared<'m, kind::CallableDecl>,
    ) -> Result<Gauged, ModelNoValue<'m>> {
        todo!()
    }

    /// The domain's value of `term`, read as a goal of its own.
    fn reading(&mut self, term: TermRef<'m>) -> Result<Gauged, ModelNoValue<'m>> {
        todo!()
    }
}
