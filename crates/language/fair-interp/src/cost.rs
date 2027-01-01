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
    ProvidedAt, ReadOpen, Token, Unmeant,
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
        match (self, other) {
            (Arms::In(a), Arms::In(b)) => Arms::In(a.intersection(b).copied().collect()),
            (Arms::In(a), Arms::Out(b)) | (Arms::Out(b), Arms::In(a)) => {
                Arms::In(a.difference(b).copied().collect())
            }
            (Arms::Out(a), Arms::Out(b)) => Arms::Out(a.union(b).copied().collect()),
        }
    }

    /// The arms either allows.
    fn or(&self, other: &Arms) -> Arms {
        match (self, other) {
            (Arms::In(a), Arms::In(b)) => Arms::In(a.union(b).copied().collect()),
            (Arms::In(a), Arms::Out(b)) | (Arms::Out(b), Arms::In(a)) => {
                Arms::Out(b.difference(a).copied().collect())
            }
            (Arms::Out(a), Arms::Out(b)) => Arms::Out(a.intersection(b).copied().collect()),
        }
    }

    /// Whether every arm it allows, `other` allows.
    fn within(&self, other: &Arms) -> bool {
        match (self, other) {
            (Arms::In(a), Arms::In(b)) => a.is_subset(b),
            (Arms::In(a), Arms::Out(b)) => a.is_disjoint(b),
            (Arms::Out(_), Arms::In(_)) => false,
            (Arms::Out(a), Arms::Out(b)) => b.is_subset(a),
        }
    }

    /// Whether it allows `arm`.
    fn allows(&self, arm: u32) -> bool {
        match self {
            Arms::In(arms) => arms.contains(&arm),
            Arms::Out(arms) => !arms.contains(&arm),
        }
    }

    /// The arms it names.
    const fn named(&self) -> &BTreeSet<u32> {
        let (Arms::In(named) | Arms::Out(named)) = self;
        named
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
        Guard(BTreeMap::from([(choice, arms)]))
    }

    /// Each enum value it names, with the arms it allows.
    pub fn arms(&self) -> impl Iterator<Item = (Choice, &Arms)> {
        self.0.iter().map(|(choice, arms)| (*choice, arms))
    }

    /// It where the input `input` is the value `given`. Where `given` is a
    /// known arm, it is none if it allows no such arm. Where `given` is a
    /// field's or an input's value, what it allows of `input` it allows of
    /// that one. Otherwise it allows every arm of `input`.
    fn given(&self, input: Sym, given: &Gauged) -> Option<Guard> {
        let mut rest = self.clone();
        let Some(arms) = rest.0.remove(&Choice::Input(input)) else {
            return Some(rest);
        };
        match (given.shape.own.arm, given.shape.own.read) {
            (Some(arm), _) => arms.allows(arm).then_some(rest),
            (None, Some(read)) => Some(rest.and(&Guard::of(read, arms))),
            (None, None) => Some(rest),
        }
    }

    /// Whether some state allows both it and `other`.
    #[must_use]
    pub(crate) fn meets(&self, other: &Guard) -> bool {
        let none = |arms: &Arms| matches!(arms, Arms::In(arms) if arms.is_empty());
        !self.and(other).0.values().any(none)
    }

    /// Whether every state it allows, `other` allows.
    #[must_use]
    pub fn within(&self, other: &Guard) -> bool {
        (other.0.iter())
            .all(|(choice, arms)| self.0.get(choice).is_some_and(|mine| mine.within(arms)))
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
        let mut named: BTreeMap<Choice, BTreeSet<u32>> = BTreeMap::new();
        let each_guard = [self].into_iter().chain(guards.iter().copied());
        for (choice, allowed) in each_guard.flat_map(Guard::arms) {
            named.entry(choice).or_default().extend(allowed.named());
        }
        let mut states = vec![self.clone()];
        for (choice, mut each) in named {
            let other = match arms(choice).and_then(|n| u32::try_from(n).ok()) {
                Some(count) => (0..count).find(|arm| !each.contains(arm)),
                None => Some(u32::MAX),
            };
            each.extend(other);
            let one = |arm: &u32| Guard::of(choice, Arms::In(BTreeSet::from([*arm])));
            let split: Vec<Guard> = (states.iter())
                .flat_map(|state| each.iter().map(|arm| state.and(&one(arm))))
                .filter(|state| state.meets(&Guard::default()))
                .collect();
            if split.len() > MOST_STATES {
                return None;
            }
            states = split;
        }
        Some(states)
    }

    /// What both allow.
    #[must_use]
    pub(crate) fn and(&self, other: &Guard) -> Guard {
        let mut both = self.0.clone();
        for (choice, arms) in &other.0 {
            let held = both
                .get(choice)
                .map_or_else(|| arms.clone(), |mine| mine.and(arms));
            both.insert(*choice, held);
        }
        Guard(both)
    }

    /// What either allows, of the enum values both name.
    fn or(&self, other: &Guard) -> Guard {
        let either = (self.0.iter())
            .filter_map(|(choice, arms)| Some((*choice, arms.or(other.0.get(choice)?))))
            .collect();
        Guard(either)
    }

    /// The one enum value it names, where it names one.
    fn one(&self) -> Option<(Choice, &Arms)> {
        let mut each = self.arms();
        each.next().filter(|_| self.0.len() == 1)
    }

    /// Whether it allows every state `other` allows: it allows every state, or is `other`.
    fn holds_of(&self, other: &Guard) -> bool {
        self.0.is_empty() || self == other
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
        Product {
            size,
            when: Guard::default(),
            inside: BTreeSet::new(),
        }
    }

    /// The factors it multiplies.
    #[must_use]
    pub const fn size(&self) -> &Monomial {
        &self.size
    }

    /// The states where a body reads it.
    #[must_use]
    pub const fn when(&self) -> &Guard {
        &self.when
    }

    /// The marked functions and ops whose calls read it, each of its factors read inside them.
    #[must_use]
    pub const fn inside(&self) -> &BTreeSet<Sym> {
        &self.inside
    }

    /// It times `other`, read inside what both are, or what one is where
    /// the other multiplies no factor.
    fn times(&self, other: &Product) -> Product {
        let inside = match (self.size == Monomial::one(), other.size == Monomial::one()) {
            (true, _) => other.inside.clone(),
            (false, true) => self.inside.clone(),
            (false, false) => self.inside.intersection(&other.inside).copied().collect(),
        };
        Product {
            size: self.size.times(&other.size),
            when: self.when.and(&other.when),
            inside,
        }
    }

    /// Whether `other` multiplies every factor this does in every state it
    /// is read, inside no function this is not, so it is at least as large
    /// and stands for it.
    fn within(&self, other: &Product) -> bool {
        self.size.divides(&other.size)
            && other.when.holds_of(&self.when)
            && other.inside.is_subset(&self.inside)
    }

    /// The one factor the design names that it is in every state, where it is one.
    fn alone(&self) -> Option<Factor> {
        let factor = self.size.alone().filter(|_| self.when.0.is_empty())?;
        (!factor.unnamed()).then_some(factor)
    }
}

/// A sum of products: the rows a body reads, or a collection's size.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Magnitude(Vec<Product>);

impl Magnitude {
    /// One row: a size that rests on no collection.
    fn one() -> Magnitude {
        Magnitude(vec![Product::default()])
    }

    /// The size of `factor` alone.
    fn of(factor: Factor) -> Magnitude {
        Magnitude::sized(Monomial::of(factor))
    }

    /// The size `size`, in every state.
    fn sized(size: Monomial) -> Magnitude {
        Magnitude(vec![Product::of(size)])
    }

    /// It, read only where `guard` allows.
    fn when(&self, guard: &Guard) -> Magnitude {
        let each = self.0.iter().map(|product| Product {
            when: product.when.and(guard),
            ..product.clone()
        });
        Magnitude(each.collect())
    }

    /// Its products, none of which another holds.
    pub fn products(&self) -> impl Iterator<Item = &Product> {
        self.0.iter()
    }

    /// It plus `other`, keeping no product another holds.
    fn plus(&self, other: &Magnitude) -> Magnitude {
        let mut kept: Vec<Product> = Vec::new();
        for product in self.0.iter().chain(&other.0) {
            if kept.iter().any(|held| product.within(held)) {
                continue;
            }
            kept.retain(|held| !held.within(product));
            kept.push(product.clone());
        }
        Magnitude(kept)
    }

    /// It times `other`.
    fn times(&self, other: &Magnitude) -> Magnitude {
        let products = self
            .0
            .iter()
            .flat_map(|a| other.0.iter().map(|b| a.times(b)));
        products.fold(Magnitude::default(), |sum, one| {
            sum.plus(&Magnitude(vec![one]))
        })
    }

    /// It times itself, `n` times over.
    fn power(&self, n: usize) -> Magnitude {
        (1..n).fold(self.clone(), |product, _| product.times(self))
    }

    /// It with `by` put in for each time a product multiplies `factor`.
    fn put(&self, factor: Factor, by: &Magnitude) -> Magnitude {
        let each = self.0.iter().map(|product| {
            let (size, put) = product.size.without(factor);
            let kept = Magnitude(vec![Product {
                size,
                ..product.clone()
            }]);
            (0..put).fold(kept, |product, _| product.times(by))
        });
        each.fold(Magnitude::default(), |sum, one| sum.plus(&one))
    }

    /// It where the input `input` is `given`, as [`Guard::given`] reads each product's guard.
    fn given(&self, input: Sym, given: &Gauged) -> Magnitude {
        let each = self.0.iter().filter_map(|product| {
            let when = product.when.given(input, given)?;
            Some(Magnitude(vec![Product {
                when,
                ..product.clone()
            }]))
        });
        each.fold(Magnitude::default(), |sum, one| sum.plus(&one))
    }

    /// It read inside a call of `of`.
    fn inside(&self, of: Sym) -> Magnitude {
        let each = self.0.iter().map(|product| {
            let mut inside = product.inside.clone();
            inside.insert(of);
            Product {
                inside,
                ..product.clone()
            }
        });
        Magnitude(each.collect())
    }

    /// It with each call whose result it multiplies numbered by its place
    /// among those calls, so two readings of one body, which number their
    /// calls apart, give the same.
    fn by_call_order(&self) -> Magnitude {
        let calls: BTreeSet<u32> = (self.0.iter())
            .flat_map(|product| product.size.factors())
            .filter_map(|(factor, _)| factor.call())
            .collect();
        let place: BTreeMap<u32, u32> = calls.into_iter().zip(0..).collect();
        let each = self.0.iter().map(|product| Product {
            size: product.size.mapped(|factor| factor.renumbered(&place)),
            ..product.clone()
        });
        Magnitude(each.collect())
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
        f.write_str(match self {
            Unit::Rows => "rows",
            Unit::Calls => "calls",
        })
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
        match self {
            Measure::Rows => Unit::Rows,
            Measure::Calls(_) => Unit::Calls,
        }
    }
}

/// What a body spends, each measure of one reading apart: the rows it
/// reads, which every body has, none where it reads no collection, and its
/// calls of each function it calls.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Work(BTreeMap<Measure, Magnitude>);

impl Default for Work {
    fn default() -> Work {
        Work::of([])
    }
}

impl Work {
    /// `each` measure, with its rows where `each` has none.
    fn of(each: impl IntoIterator<Item = (Measure, Magnitude)>) -> Work {
        let mut each: BTreeMap<Measure, Magnitude> = each.into_iter().collect();
        each.entry(Measure::Rows).or_default();
        Work(each)
    }

    /// One call of `of`.
    fn call(of: Sym) -> Work {
        Work::of([(Measure::Calls(of), Magnitude::one())])
    }

    /// The rows `rows`.
    fn read(rows: &Magnitude) -> Work {
        Work::of([(Measure::Rows, rows.clone())])
    }

    /// Each measure it spends, rows first, then each function's calls.
    pub fn measures(&self) -> impl Iterator<Item = (Measure, &Magnitude)> {
        self.0.iter().map(|(measure, one)| (*measure, one))
    }

    /// It less its measures of `unit`.
    fn without(&self, unit: Unit) -> Work {
        let kept = self
            .measures()
            .filter(|(measure, _)| measure.unit() != unit);
        Work::of(kept.map(|(measure, one)| (measure, one.clone())))
    }

    /// It and `other`, spent one after the other.
    fn plus(&self, other: &Work) -> Work {
        let mut sum = self.0.clone();
        for (measure, more) in &other.0 {
            let both = sum
                .get(measure)
                .map_or_else(|| more.clone(), |held| held.plus(more));
            sum.insert(*measure, both);
        }
        Work::of(sum)
    }

    /// It with `each` of each measure in its place.
    fn each(&self, each: impl Fn(&Magnitude) -> Magnitude) -> Work {
        Work::of(self.0.iter().map(|(measure, one)| (*measure, each(one))))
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
        Cost {
            work: self.work.plus(&other.work),
            unknown: self.unknown.union(&other.unknown).copied().collect(),
            unmeant: self.unmeant || other.unmeant,
        }
    }

    /// Its work done once for each member of a collection of `over`'s size.
    fn looped(&self, over: &Magnitude) -> Cost {
        Cost {
            work: self.work.each(|one| one.times(over)),
            ..self.clone()
        }
    }

    /// It and the rows `rows`.
    fn reading(&self, rows: &Magnitude) -> Cost {
        Cost {
            work: self.work.plus(&Work::read(rows)),
            ..self.clone()
        }
    }

    /// Its work done only where `guard` allows.
    fn when(&self, guard: &Guard) -> Cost {
        Cost {
            work: self.work.each(|one| one.when(guard)),
            ..self.clone()
        }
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
        Shape {
            own,
            ..Shape::default()
        }
    }

    /// It, where it holds at most what it held: a part of it, or one of several.
    fn within(&self) -> Shape {
        Shape {
            exact: false,
            ..self.one_of()
        }
    }

    /// It, as one member of a collection whose first member it is.
    fn one_of(&self) -> Shape {
        Shape {
            own: Own::default(),
            ..self.clone()
        }
    }

    /// It with no members written out, as a collection made of it holds others.
    fn unwritten(&self) -> Shape {
        let mut shape = self.clone();
        shape.own.items = None;
        shape
    }

    /// It with the calls of its size, count, members' shape and members
    /// written out each numbered as [`Magnitude::by_call_order`] numbers them.
    fn by_call_order(&self) -> Shape {
        let item = |item: &Gauged| Gauged {
            cost: Cost {
                work: item.cost.work.each(Magnitude::by_call_order),
                ..item.cost.clone()
            },
            shape: item.shape.by_call_order(),
            origin: item.origin,
        };
        let items = (self.own.items.as_ref()).map(|items| items.iter().map(item).collect());
        Shape {
            size: self.size.as_ref().map(Magnitude::by_call_order),
            count: self.count.as_ref().map(Magnitude::by_call_order),
            each: (self.each.as_ref()).map(|each| Box::new(each.by_call_order())),
            own: Own {
                items,
                ..self.own.clone()
            },
            ..self.clone()
        }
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
    let exact = |side: &Gauged| match (&side.shape.count, side.shape.number) {
        (Some(_), _) => side.shape.exact,
        (None, Some(n)) => keeps(n),
        (None, None) => false,
    };
    let count = |side: &'g Gauged, other: &Gauged| {
        (side.shape.count.as_ref()).or_else(|| side.counted().filter(|_| bounds(other)))
    };
    let count = match (count(a, b), count(b, a)) {
        (Some(x), Some(y)) => Some(join(x, y)),
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (None, None) => None,
    };
    Shape {
        count,
        exact: exact(a) && exact(b),
        ..Shape::default()
    }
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
        match self {
            Origin::Read => Origin::Read,
            Origin::Member(by) => Origin::Key { by, key: field },
            Origin::Key { by, key } => Origin::Below {
                by,
                key,
                first: field,
            },
            Origin::Below { .. } => self,
        }
    }

    /// The loop whose member it is read of, where it is.
    const fn of(self) -> Option<u32> {
        match self {
            Origin::Read => None,
            Origin::Member(by) | Origin::Key { by, .. } | Origin::Below { by, .. } => Some(by),
        }
    }

    /// What `self = other` compares of a key, against a value not read of
    /// the same member.
    fn keyed(self, other: Origin) -> Option<Compared> {
        let (by, key, first) = match self {
            Origin::Key { by, key } => (by, key, None),
            Origin::Below { by, key, first } => (by, key, Some(first)),
            Origin::Read | Origin::Member(_) => return None,
        };
        (other.of() != Some(by)).then_some(Compared {
            by,
            key,
            first,
            among: None,
        })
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
        let cost = parts
            .into_iter()
            .fold(Cost::default(), |sum, one| sum.and(&one.cost));
        Gauged {
            cost,
            ..Gauged::default()
        }
    }

    /// A value of the shape `shape`, costing what `parts` cost together.
    fn shaped<'a>(shape: Shape, parts: impl IntoIterator<Item = &'a Gauged>) -> Gauged {
        Gauged {
            shape,
            ..Gauged::of(parts)
        }
    }

    /// Its size, where it is a collection: none where it is no collection
    /// the domain knows the size of.
    fn size(&self) -> Magnitude {
        (self.shape.size.clone()).unwrap_or_else(|| Magnitude::of(Factor::UNNAMED))
    }

    /// The most it counts: its count, else, where it is an input, a const
    /// or what a call gives read whole, its own size, which is a scalar's
    /// value as a collection's is its length. A field's size is every
    /// value's, so a bound on one value's field bounds no size.
    fn counted(&self) -> Option<&Magnitude> {
        let whole = (self.shape.size.as_ref()).filter(
            |size| matches!(&size.0[..], [one] if one.size.alone().is_some_and(Factor::whole)),
        );
        (self.shape.count.as_ref()).or(whole.filter(|_| self.shape.number.is_none()))
    }

    /// That the one collection it counts exactly holds a member, where it counts one.
    fn member_fill(&self) -> Option<Fill> {
        let count = self.shape.count.as_ref().filter(|_| self.shape.exact)?;
        let factor = one_factor(count)?;
        Some(Fill {
            factor,
            member: true,
        })
    }

    /// That it, an optional of one factor, holds a value.
    fn value_fill(&self) -> Option<Fill> {
        let factor = one_factor(self.shape.size.as_ref()?)?;
        Some(Fill {
            factor,
            member: false,
        })
    }

    /// The rows it stands for as a number of rows: a number, a constant,
    /// its count, or its size. None where it is none the domain knows.
    fn rows(&self) -> Option<Magnitude> {
        match self.shape.number {
            Some(n) if n <= Rational::from(0) => Some(Magnitude::default()),
            Some(_) => Some(Magnitude::one()),
            None => (self.shape.count.clone()).or_else(|| self.shape.size.clone()),
        }
    }

    /// Clears the computation cost on this already-evaluated value and any
    /// literal member items it carries, while preserving its size, shape, and origin.
    fn clear_cost(&mut self) {
        self.cost = Cost::default();
        if let Some(items) = &mut self.shape.own.items {
            for item in items {
                item.clear_cost();
            }
        }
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
        Fills::Implied(BTreeSet::new())
    }
}

impl Fills {
    /// What it states holds.
    fn filled(&self) -> BTreeSet<Fill> {
        match self {
            Fills::Exactly(fill, true) => BTreeSet::from([*fill]),
            Fills::Exactly(_, false) => BTreeSet::new(),
            Fills::Implied(fills) => fills.clone(),
        }
    }

    /// What `count`, at least `least` or more than it where `strict`,
    /// states: that the one size it counts exactly holds a member, where
    /// that follows, and is all it states at a least of 1, or of 0 where `strict`.
    fn at_least(least: &Gauged, count: &Gauged, strict: bool) -> Fills {
        let (Some(n), Some(fill)) = (least.shape.number, count.member_fill()) else {
            return Fills::default();
        };
        let first = Rational::from(i128::from(!strict));
        match n.cmp(&first) {
            std::cmp::Ordering::Less => Fills::default(),
            std::cmp::Ordering::Equal => Fills::Exactly(fill, true),
            std::cmp::Ordering::Greater => Fills::Implied(BTreeSet::from([fill])),
        }
    }
}

impl Checked {
    /// A truth that costs what `parts` cost together, and states nothing.
    fn of<'a>(parts: impl IntoIterator<Item = &'a Cost>) -> Checked {
        let cost = parts
            .into_iter()
            .fold(Cost::default(), |sum, one| sum.and(one));
        Checked {
            unlooked: cost,
            ..Checked::default()
        }
    }

    /// What it costs where no key it compares is looked up.
    fn cost(&self) -> Cost {
        self.cost_taking(None)
    }

    /// What it costs where the comparison `taken` is the lookup a loop
    /// reads by: each other comparison of a key among a collection
    /// computes and reads it.
    fn cost_taking(&self, taken: Option<&Compared>) -> Cost {
        // The lookup takes one comparison, so a copy of it written again still reads.
        let at = taken.and_then(|taken| self.keyed.iter().position(|one| one == taken));
        let untaken = (self.keyed.iter().enumerate()).filter(|(nth, _)| Some(*nth) != at);
        let among = untaken.filter_map(|(_, one)| one.among.as_ref());
        among.fold(self.unlooked.clone(), |cost, among| {
            cost.and(&among.cost).reading(&among.size)
        })
    }

    /// Its disjuncts: those it keeps apart, else itself.
    fn into_disjuncts(self) -> Vec<Checked> {
        if self.disjuncts.is_empty() {
            vec![self]
        } else {
            self.disjuncts
        }
    }

    /// It, where it is that `of`, an enum field's or input's value, is one of `arms`.
    fn among(self, of: &Gauged, arms: Arms) -> Checked {
        let Some(choice) = of.shape.own.read else {
            return self;
        };
        Checked {
            guard: Guard::of(choice, arms),
            exact: true,
            ..self
        }
    }

    /// Clears the computation cost on this already-evaluated truth.
    fn clear_cost(&mut self) {
        self.unlooked = Cost::default();
        for compared in &mut self.keyed {
            if let Some(among) = &mut compared.among {
                among.cost = Cost::default();
            }
        }
        for one in &mut self.disjuncts {
            one.clear_cost();
        }
    }
}

/// The one factor the design names that `magnitude` is, where it is one.
fn one_factor(magnitude: &Magnitude) -> Option<Factor> {
    match &magnitude.0[..] {
        [one] => one.alone(),
        _ => None,
    }
}

/// The bounds `a ≤ b` states of what `a` counts exactly, of factors the
/// design names: of a factor alone, and of a product of several by a number.
fn at_most(a: &Gauged, b: &Gauged) -> Vec<Bound> {
    let (Some(count), true) = (a.counted(), a.shape.exact) else {
        return Vec::new();
    };
    // A count of cases is at most the sum of each case's, in every state.
    let unguarded = |product: &Product| {
        let named = !product.size.factors().any(|(factor, _)| factor.unnamed());
        named.then(|| Product::of(product.size.clone()))
    };
    let most = match (&b.shape.number, b.counted()) {
        (Some(n), _) => Most::Constant(n.ceil()),
        (None, Some(Magnitude(products))) if !products.is_empty() => {
            let each = products.iter().map(unguarded).collect::<Option<Vec<_>>>();
            let Some(each) = each else {
                return Vec::new();
            };
            Most::Count(Magnitude(each))
        }
        (None, _) => return Vec::new(),
    };
    let bound = |product: &Product| {
        let named = product.when.0.is_empty() && unguarded(product).is_some();
        let several = matches!(most, Most::Constant(_)) && product.size.highest() > 0;
        (named && (product.alone().is_some() || several)).then(|| Bound {
            when: Guard::default(),
            size: product.size.clone(),
            most: most.clone(),
        })
    };
    count.products().filter_map(bound).collect()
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
    /// For each function or op with a `cost.uses`, its parameters in order
    /// (`None` for an interface op's receiver), for which each call's
    /// arguments stand in what it states.
    params: BTreeMap<Sym, Vec<Option<Sym>>>,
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
        if self.marked.contains(&of) {
            work.each(|one| one.inside(of))
        } else {
            work.clone()
        }
    }

    /// Whether `of` is a call to another service than the command's.
    fn calls_out(&self, of: Sym) -> bool {
        (self.sites.get(&of)).is_some_and(|to| self.serves != Some(*to))
    }

    /// What a call of `of` costs where its callee's part is `callee`: one
    /// call of `of` in place of the calls `callee` makes where `of` is a
    /// call to another service than the command's, else `callee`.
    fn served(&self, of: Sym, callee: Cost) -> Cost {
        if !self.calls_out(of) {
            return callee;
        }
        let work = callee.work.without(Unit::Calls).plus(&Work::call(of));
        Cost {
            work: self.read_by(of, &work),
            ..callee
        }
    }

    /// The member of a new loop, each `each`.
    fn member(&mut self, each: Option<&Shape>) -> (u32, Gauged) {
        self.loops = self.loops.wrapping_add(1);
        let member = Gauged {
            shape: each.map_or_default(Shape::one_of),
            origin: Origin::Member(self.loops),
            ..Gauged::default()
        };
        (self.loops, member)
    }

    /// The members a loop over `over` binding `vars` members at once reads
    /// its body of, each with its loop's number: each item written out, as
    /// itself, where it binds one; else one member of the collection.
    fn members(&mut self, over: &Over, vars: usize) -> Vec<(u32, Gauged)> {
        match &over.items {
            Some(items) if vars == 1 => (items.iter())
                .map(|item| {
                    self.loops = self.loops.wrapping_add(1);
                    (self.loops, item.clone())
                })
                .collect(),
            Some(_) | None => vec![self.member(over.each.as_deref())],
        }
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
        let mut cost = Cost::default();
        let mut bounds = Vec::new();
        for (_, member) in self.members(over, vars) {
            let member = Box::new(member);
            let holds = body(self, &vec![member; vars]);
            cost = cost.and(&looped(over, size, &holds.cost()));
            bounds.extend(holds.bounds);
        }
        (cost, bounds)
    }

    /// One of `reads`, the values a loop over `over` gives read of each of
    /// its members, or a value of the shape `none` where it read none.
    fn either(&mut self, over: &Over, mut reads: Vec<Gauged>, none: Shape) -> Box<Gauged> {
        match reads.len() {
            0 => Box::new(Gauged {
                cost: over.cost.clone(),
                shape: none,
                origin: Origin::default(),
            }),
            1 => Box::new(reads.remove(0)),
            _ => {
                let cases = reads
                    .into_iter()
                    .map(|read| (Box::new(Checked::default()), Box::new(read)));
                self.choose(&(), cases.collect(), false)
            }
        }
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
        // A disjunction reads the members each disjunct picks.
        if let Some(holds) = filter.filter(|holds| !holds.disjuncts.is_empty()) {
            let (mut size, mut cost) = (Magnitude::default(), Cost::default());
            for one in &holds.disjuncts {
                let (picks, read) = self.picked(over, id, Some(one), each);
                (size, cost) = (size.plus(&picks), cost.and(&read));
            }
            return (size, cost);
        }
        let compared = filter.into_iter().flat_map(|holds| &holds.keyed);
        let ours: Vec<&Compared> = compared.filter(|one| one.by == id).collect();
        let picks = ours.iter().find_map(|one| {
            let lookup = self.growth.lookup(one.key)?;
            let (picks, set) = self.growth.picks(one.key, lookup, over.of);
            // What a key picks of a field's collection is among its members.
            if let Some(factor) = set.filter(|_| over.of.is_some()) {
                let most = Most::Count(over.size.clone());
                let bound = Bound {
                    when: Guard::default(),
                    size: Monomial::of(factor),
                    most,
                };
                if !self.bounds.contains(&bound) {
                    self.bounds.push(bound);
                }
            }
            let picks = Magnitude::sized(picks);
            let of_key = ours.iter().filter(|other| other.key == one.key);
            let whole = (of_key.clone().filter(|other| other.first.is_none()))
                .min_by_key(|other| other.among.is_some());
            if let Some(whole) = whole {
                let among = whole.among.as_ref();
                return Some((
                    among.map_or(picks.clone(), |among| among.size.times(&picks)),
                    Some(*whole),
                ));
            }
            let fields: BTreeSet<FieldId> = of_key.filter_map(|other| other.first).collect();
            (fields == lookup.fields).then_some((picks, None))
        });
        let (size, taken) = picks.unwrap_or_else(|| (over.size.clone(), None));
        let filtered = filter.map_or_default(|holds| holds.cost_taking(taken));
        let among = taken.and_then(|one| one.among.as_ref());
        let once = among.map_or_default(|among| among.cost.clone());
        let cost = looped(over, &size, &filtered.and(each)).and(&once);
        (size, cost)
    }

    /// What a call of `of` at `args` does, apart from computing them, where
    /// the domain does not read its body: its `cost.uses`, each parameter
    /// read as the rows its argument stands for, or none the design names,
    /// or its `cost.runs`; else work that is not known.
    fn used(&self, of: Sym, args: &[Gauged]) -> Cost {
        let mut cost = Cost::default();
        match self.uses.get(&of) {
            Some(Some(work)) => cost.work = self.read_by(of, &self.called_at(of, work, args)),
            // A call to another service with no body reads none of its caller's rows.
            None if self.calls_out(of) && !self.open.contains(&of) => {}
            Some(None) | None => {
                cost.unknown.insert(of);
            }
        }
        self.served(of, cost)
    }

    /// `work`, which `of` states, at a call of it at `args`: each parameter
    /// of `of` read as the rows its argument stands for, or none the design
    /// names, and as the enum value its argument is.
    fn called_at(&self, of: Sym, work: &Work, args: &[Gauged]) -> Work {
        work.each(|measure| {
            let params = self.params.get(&of).into_iter().flatten();
            params
                .zip(args)
                .fold(measure.clone(), |measure, (param, arg)| {
                    let Some(param) = param else {
                        return measure;
                    };
                    let stands = arg.rows().unwrap_or_else(|| Magnitude::of(Factor::UNNAMED));
                    measure
                        .put(Factor::input(*param), &stands)
                        .given(*param, arg)
                })
        })
    }
}

/// What a loop over `over` costs, each of the `size` members read costing `each`.
fn looped(over: &Over, size: &Magnitude, each: &Cost) -> Cost {
    over.cost.reading(size).and(&each.looped(size))
}

/// Every sort is `()`: the domain reads no sort.
impl<'m> Sorts<'m> for Gauge<'m> {
    type Sort = ();
    type Family = ();
    type Unlaid = ();

    fn truth_sort(&mut self) {}

    fn int_sort(&mut self) {}

    fn ratio_sort(&mut self) {}

    fn text_sort(&mut self) {}

    fn list_sort(&mut self, (): &()) {}

    fn set_sort(&mut self, (): &()) {}

    fn map_sort(&mut self, (): &(), (): &()) {}

    fn finite_sort(&mut self, _: Enumerated<'m>) {}

    fn family(&mut self, _: DeclaredData<'m>, _: &[()]) {}

    fn define(&mut self, (): &(), _: DataShape<'m, ()>) -> Result<(), ()> {
        Ok(())
    }

    fn data_sort(&mut self, (): &(), _: &[()]) -> ((), ()) {
        ((), ())
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, ()>) {}

    fn opaque_sort(&mut self, _: OpaqueSort<'m>) {}

    fn failed_sort(&mut self, _: Unmeant<'m>) {}
}

impl<'m> Theory<'m> for Gauge<'m> {
    type Value = Box<Gauged>;
    type Truth = Box<Checked>;

    fn answered(&self, v: &Box<Gauged>) -> Readout<EvalValue> {
        // A truth a call gives that the domain knows, and that reads nothing, is that truth.
        match v.shape.own.known {
            Some(holds) if v.cost == Cost::default() => Readout::Known(EvalValue::Truth(holds)),
            Some(_) | None => Readout::Own,
        }
    }

    fn answered_truth(&self, t: &Box<Checked>) -> Readout<bool> {
        // A known truth that reads rows keeps them, so the interpreter folds only one that reads none.
        match t.known {
            Some(holds) if t.cost() == Cost::default() => Readout::Known(holds),
            Some(_) | None => Readout::Own,
        }
    }

    fn truth_of(&mut self, holds: bool) -> Box<Checked> {
        // True allows every state; false allows none, which no guard says.
        Box::new(Checked {
            exact: holds,
            known: Some(holds),
            ..Checked::default()
        })
    }

    fn number(&mut self, n: Rational, (): &()) -> Box<Gauged> {
        let shape = Shape {
            number: Some(n),
            ..Shape::default()
        };
        Box::new(Gauged::shaped(shape, []))
    }

    fn text(&mut self, _: &str, (): &()) -> Box<Gauged> {
        Box::new(Gauged::default())
    }

    fn finite(&mut self, (): &(), arm: ArmAt<'m>) -> Box<Gauged> {
        let own = Own {
            arm: Some(arm.index()),
            ..Own::default()
        };
        Box::new(Gauged::shaped(Shape::of(own), []))
    }

    fn opaque(&mut self, (): &(), _: Token<'m>) -> Box<Gauged> {
        Box::new(Gauged::default())
    }

    fn as_value(&mut self, t: Box<Checked>) -> Box<Gauged> {
        let cost = t.cost();
        let own = Own {
            allows: Some((t.guard, t.exact)),
            known: t.known,
            ..Own::default()
        };
        Box::new(Gauged {
            cost,
            shape: Shape::of(own),
            origin: Origin::default(),
        })
    }

    fn as_truth(&mut self, v: Box<Gauged>) -> Box<Checked> {
        let (guard, exact) = v.shape.own.allows.unwrap_or_default();
        Box::new(Checked {
            guard,
            exact,
            known: v.shape.own.known,
            ..Checked::of([&v.cost])
        })
    }

    fn not(&mut self, a: Box<Checked>) -> Box<Checked> {
        let fills = match a.fills {
            Fills::Exactly(size, holds) => Fills::Exactly(size, !holds),
            Fills::Implied(_) => Fills::default(),
        };
        let not = Checked {
            known: a.known.map(|holds| !holds),
            fills,
            ..Checked::of([&a.cost()])
        };
        Box::new(match a.guard.one().filter(|_| a.exact) {
            Some((field, Arms::In(arms))) => Checked {
                guard: Guard::of(field, Arms::Out(arms.clone())),
                exact: true,
                ..not
            },
            Some((field, Arms::Out(arms))) => Checked {
                guard: Guard::of(field, Arms::In(arms.clone())),
                exact: true,
                ..not
            },
            None => not,
        })
    }

    fn and(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        // A conjunction of a disjunction is the disjunction of each disjunct's conjunction.
        let cases = (a.disjuncts.len().max(1)).saturating_mul(b.disjuncts.len().max(1));
        let mut disjuncts = Vec::new();
        if cases > 1 && cases <= MOST_DISJUNCTS {
            let right = (*b).clone().into_disjuncts();
            for one in (*a).clone().into_disjuncts() {
                for other in &right {
                    disjuncts.push(*self.and(Box::new(one.clone()), Box::new(other.clone())));
                }
            }
        }
        Box::new(Checked {
            unlooked: a.unlooked.and(&b.unlooked),
            guard: a.guard.and(&b.guard),
            exact: a.exact && b.exact,
            bounds: [a.bounds, b.bounds].concat(),
            keyed: [a.keyed, b.keyed].concat(),
            // A side known to be false makes the two false.
            known: match (a.known, b.known) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                (Some(true) | None, None) | (None, Some(true)) => None,
            },
            disjuncts,
            fills: Fills::Implied(&a.fills.filled() | &b.fills.filled()),
        })
    }

    fn or(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        // A side known to be false allows no state, so the other is what the two allow.
        let (a, b) = if a.known == Some(false) {
            (b, a)
        } else {
            (a, b)
        };
        if b.known == Some(false) {
            return Box::new(Checked {
                unlooked: a.unlooked.and(&b.cost()),
                ..*a
            });
        }
        // Either one field's arms, or every state, is what the two allow and no more.
        let one = |c: &Checked| c.guard.one().map(|(field, _)| field);
        let exact = a.exact
            && b.exact
            && (a.guard.0.is_empty()
                || b.guard.0.is_empty()
                || one(&a).is_some_and(|field| one(&b) == Some(field)));
        let keys = |c: &Checked| !c.keyed.is_empty() || !c.disjuncts.is_empty();
        let disjuncts = if keys(&a) || keys(&b) {
            let disjuncts = [(*a).clone().into_disjuncts(), (*b).clone().into_disjuncts()].concat();
            if disjuncts.len() <= MOST_DISJUNCTS {
                disjuncts
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        Box::new(Checked {
            guard: a.guard.or(&b.guard),
            exact,
            disjuncts,
            fills: Fills::Implied(&a.fills.filled() & &b.fills.filled()),
            ..Checked::of([&a.cost(), &b.cost()])
        })
    }

    fn implies(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        // The bounds `b` states hold where `a` holds, read only where it is exactly known.
        let cost = Checked::of([&a.cost(), &b.cost()]);
        let bounds = (b.bounds.into_iter().filter(|_| a.exact))
            .map(|bound| Bound {
                when: bound.when.and(&a.guard),
                ..bound
            })
            .collect();
        Box::new(Checked { bounds, ..cost })
    }

    fn iff(&mut self, a: Box<Checked>, b: Box<Checked>) -> Box<Checked> {
        Box::new(Checked::of([&a.cost(), &b.cost()]))
    }

    fn equal(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        let keyed = [a.origin.keyed(b.origin), b.origin.keyed(a.origin)]
            .into_iter()
            .flatten();
        // A count of 0 is that a collection holds no member, and `none` that an
        // optional holds no value, which an input's type may rule out.
        let zero = Some(Rational::from(0));
        let emptied =
            |one: &Gauged, other: &Gauged| match (other.shape.number, other.shape.own.held) {
                (number, _) if number == zero => one.member_fill(),
                (_, Some(false)) => one.value_fill(),
                _ => None,
            };
        let emptied = emptied(&a, &b).or_else(|| emptied(&b, &a));
        let written =
            |one: &Gauged, other: &Gauged| one.shape.own.nonempty && other.shape.number == zero;
        let known = written(&a, &b)
            || written(&b, &a)
            || emptied.is_some_and(|fill| self.filled.contains(&fill));
        let checked = Checked {
            unlooked: a.cost.and(&b.cost),
            bounds: [at_most(&a, &b), at_most(&b, &a)].concat(),
            keyed: keyed.collect(),
            known: known.then_some(false),
            fills: emptied.map_or_default(|fill| Fills::Exactly(fill, false)),
            ..Checked::default()
        };
        Box::new(match (a.shape.own.arm, b.shape.own.arm) {
            (_, Some(arm)) => checked.among(&a, Arms::In(BTreeSet::from([arm]))),
            (Some(arm), None) => checked.among(&b, Arms::In(BTreeSet::from([arm]))),
            (None, None) => checked,
        })
    }

    fn less(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        let fills = Fills::at_least(&a, &b, true);
        let base = *self.at_most(a, b, &());
        Box::new(Checked { fills, ..base })
    }

    fn at_most(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        Box::new(Checked {
            bounds: at_most(&a, &b),
            fills: Fills::at_least(&a, &b, false),
            ..Checked::of([&a.cost, &b.cost])
        })
    }

    fn add(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        let zero = Rational::from(0);
        // Upper bounds add whatever their signs.
        let shape = joined(&a, &b, Magnitude::plus, |n| n >= zero, |_| true);
        Box::new(Gauged::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn sub(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::of([a.as_ref(), b.as_ref()]))
    }

    fn mul(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        let one = Rational::from(1);
        // A signed scalar's bound holds times a count or a number of at least 0, and times no other.
        let zero = Rational::from(0);
        let unsigned = |other: &Gauged| {
            other.shape.count.is_some() || other.shape.number.is_some_and(|n| n >= zero)
        };
        let shape = joined(&a, &b, Magnitude::times, |n| n >= one, unsigned);
        Box::new(Gauged::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn div(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::of([a.as_ref(), b.as_ref()]))
    }

    fn neg(&mut self, a: Box<Gauged>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::of([a.as_ref()]))
    }

    fn union(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        let shape = Shape {
            size: Some(a.size().plus(&b.size())),
            exact: a.shape.exact && b.shape.exact,
            each: a.shape.each.clone().or_else(|| b.shape.each.clone()),
            ..Shape::default()
        };
        Box::new(Gauged::shaped(shape, [a.as_ref(), b.as_ref()]))
    }

    fn inter(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::shaped(a.shape.within(), [a.as_ref(), b.as_ref()]))
    }

    fn without(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::shaped(a.shape.within(), [a.as_ref(), b.as_ref()]))
    }

    fn concat(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Gauged> {
        self.union(a, b, &())
    }

    fn subset(&mut self, a: Box<Gauged>, b: Box<Gauged>, (): &()) -> Box<Checked> {
        let (sizes, most) = (a.size(), b.size());
        let counted = |size: Magnitude, exact: bool| {
            let shape = Shape {
                count: Some(size),
                exact,
                ..Shape::default()
            };
            Gauged::shaped(shape, [])
        };
        let cost = a.cost.and(&b.cost).reading(&sizes).reading(&most);
        let (a, b) = (counted(sizes, a.shape.exact), counted(most, b.shape.exact));
        Box::new(Checked {
            unlooked: cost,
            bounds: at_most(&a, &b),
            ..Checked::default()
        })
    }

    fn member(&mut self, v: Box<Gauged>, of: Box<Gauged>, (): &()) -> Box<Checked> {
        let among = (v.origin.keyed(of.origin))
            .filter(|key| key.first.is_none())
            .map(|key| Compared {
                among: Some(Among {
                    size: of.size(),
                    cost: of.cost.clone(),
                }),
                ..key
            });
        // A key among the collection computes and reads it, once where a lookup takes it.
        let read = match among {
            Some(_) => Cost::default(),
            None => of.cost.reading(&of.size()),
        };
        let checked = Checked {
            keyed: among.into_iter().collect(),
            ..Checked::of([&v.cost, &read])
        };
        Box::new(match of.shape.own.arms {
            Some(arms) => checked.among(&v, Arms::In(arms)),
            None => checked,
        })
    }

    fn list(&mut self, (): &(), items: Vec<Box<Gauged>>) -> Box<Gauged> {
        // Members written out are few, and none are no rows.
        let size = if items.is_empty() {
            Magnitude::default()
        } else {
            Magnitude::one()
        };
        let unboxed: Vec<Gauged> = items.into_iter().map(|item| *item).collect();
        let own = Own {
            arms: unboxed.iter().map(|item| item.shape.own.arm).collect(),
            items: Some(unboxed.clone()),
            ..Own::default()
        };
        let shape = Shape {
            size: Some(size),
            each: unboxed.first().map(|item| Box::new(item.shape.clone())),
            ..Shape::of(own)
        };
        Box::new(Gauged::shaped(shape, &unboxed))
    }

    fn set(&mut self, (): &(), items: Vec<Box<Gauged>>) -> Box<Gauged> {
        self.list(&(), items)
    }

    fn empty_map(&mut self, (): &()) -> Box<Gauged> {
        Box::new(Gauged::default())
    }

    fn map(&mut self, (): &(), pairs: Vec<(Box<Gauged>, Box<Gauged>)>) -> Box<Gauged> {
        Box::new(Gauged::of(
            pairs
                .iter()
                .flat_map(|(key, held)| [key.as_ref(), held.as_ref()]),
        ))
    }

    fn range(&mut self, low: Box<Gauged>, high: Box<Gauged>, (): &()) -> Box<Gauged> {
        let size = high
            .rows()
            .unwrap_or_else(|| Magnitude::of(Factor::UNNAMED));
        let shape = Shape {
            size: Some(size),
            ..Shape::default()
        };
        Box::new(Gauged::shaped(shape, [low.as_ref(), high.as_ref()]))
    }

    fn make(&mut self, (): &(), at: ArmAt<'m>, parts: Vec<Box<Gauged>>) -> Box<Gauged> {
        // A sum's arm, or an optional's value, made of one value is that
        // value, but a sum's arm is of none of its enum value's arms and is no optional's.
        match <[Box<Gauged>; 1]>::try_from(parts) {
            Ok([mut whole]) if at.is_held() => {
                whole.shape.own.held = Some(true);
                whole
            }
            Ok([mut whole]) => {
                whole.shape.own.arm = None;
                whole.shape.own.held = None;
                whole
            }
            Err(parts) => {
                let mut made = Gauged::of(parts.iter().map(Box::as_ref));
                made.shape.own.held = at.is_absent().then_some(false);
                Box::new(made)
            }
        }
    }

    fn part(&mut self, v: Box<Gauged>, part: PartAt<'m>, (): &(), (): &()) -> Box<Gauged> {
        let Some(field) = part.field() else {
            return v;
        };
        let own = Own {
            read: Some(Choice::Field(field)),
            ..Own::default()
        };
        let shape = Shape {
            size: Some(Magnitude::sized(self.growth.field(field))),
            exact: true,
            ..Shape::of(own)
        };
        Box::new(Gauged {
            origin: v.origin.field(field),
            ..Gauged::shaped(shape, [v.as_ref()])
        })
    }

    fn is_arm(&mut self, v: Box<Gauged>, arm: ArmAt<'m>, (): &()) -> Box<Checked> {
        // A value put into an optional is no `none`, and `none` holds no value.
        if let Some(held) = v.shape.own.held {
            let base = *self.truth_of(arm.is_held() == held);
            return Box::new(Checked {
                unlooked: v.cost,
                ..base
            });
        }
        // A bound on a present value's sizes holds of each, as a field's size is each value's.
        if arm.is_held() {
            let held = v.value_fill();
            return Box::new(Checked {
                exact: true,
                known: held.filter(|fill| self.filled.contains(fill)).map(|_| true),
                fills: held.map_or_default(|fill| Fills::Exactly(fill, true)),
                ..Checked::of([&v.cost])
            });
        }
        // An enum value the domain knows is of one arm in every state.
        if let Some(held) = v.shape.own.arm {
            let base = *self.truth_of(held == arm.index());
            return Box::new(Checked {
                unlooked: v.cost,
                ..base
            });
        }
        Box::new(Checked::of([&v.cost]).among(&v, Arms::In(BTreeSet::from([arm.index()]))))
    }

    fn inject(&mut self, v: Box<Gauged>, (): &(), (): &()) -> Box<Gauged> {
        v
    }

    fn provide(&mut self, v: Box<Gauged>, (): &(), (): &(), _: ProvidedAt) -> Box<Gauged> {
        v
    }

    fn whole_part(&mut self, v: Box<Gauged>, (): &(), (): &()) -> Box<Gauged> {
        v
    }

    fn choose(&mut self, (): &(), cases: Vec<(Box<Checked>, Box<Gauged>)>, _: bool) -> Box<Gauged> {
        // A case is read, and its value is, only where its guard allows, and a case known not to hold reads only its test.
        let mut chosen = Gauged::default();
        let (ruled_out, cases): (Vec<_>, Vec<_>) = cases
            .into_iter()
            .partition(|(test, _)| test.known == Some(false));
        for (test, _) in &ruled_out {
            chosen.cost = chosen.cost.and(&test.cost());
        }
        // A number one case gives stands for each case's number or count, where they differ.
        let numbers: Vec<Option<Rational>> = cases.iter().map(|(_, v)| v.shape.number).collect();
        let counts = cases
            .iter()
            .any(|(_, v)| v.shape.count.is_some() || v.shape.number.is_some());
        let each = (cases.iter()).map(|(test, v)| {
            let rows = v.rows().unwrap_or_else(|| Magnitude::of(Factor::UNNAMED));
            rows.when(&test.guard)
        });
        let joined = each.fold(Magnitude::default(), |sum, one| sum.plus(&one));
        let differ = (numbers.first())
            .is_none_or(|first| first.is_none() || numbers.iter().any(|one| one != first));
        for (test, value) in cases {
            let given = value.shape.size.as_ref().map(|size| size.when(&test.guard));
            let size = match (&chosen.shape.size, given) {
                (Some(a), Some(b)) => Some(a.plus(&b)),
                (a, b) => a.clone().or(b),
            };
            let cost = chosen
                .cost
                .and(&test.cost())
                .and(&value.cost.when(&test.guard));
            chosen = Gauged {
                cost,
                shape: Shape {
                    size,
                    ..value.shape.within()
                },
                origin: Origin::default(),
            };
        }
        if counts && differ {
            chosen.shape.number = None;
            chosen.shape.count = Some(joined);
        }
        Box::new(chosen)
    }

    fn failed(&mut self, _: Unmeant<'m>, (): &()) -> Box<Gauged> {
        let mut failed = Gauged::default();
        failed.cost.unmeant = true;
        Box::new(failed)
    }

    fn tracks_value_cost(&self) -> bool {
        true
    }

    fn bound_value(&mut self, mut value: Box<Gauged>) -> Box<Gauged> {
        value.clear_cost();
        value
    }

    fn bound_truth(&mut self, mut truth: Box<Checked>) -> Box<Checked> {
        truth.clear_cost();
        truth
    }

    fn after(&mut self, evaluated: &[Box<Gauged>], mut result: Box<Gauged>) -> Box<Gauged> {
        result.cost = Gauged::of(evaluated.iter().map(Box::as_ref))
            .cost
            .and(&result.cost);
        result
    }

    fn after_truth(&mut self, evaluated: &[Box<Gauged>], mut result: Box<Checked>) -> Box<Checked> {
        result.unlooked = Gauged::of(evaluated.iter().map(Box::as_ref))
            .cost
            .and(&result.unlooked);
        result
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
    use fair_terms::Op;
    let each = first.shape.each.as_deref().cloned().unwrap_or_default();
    let (reads, shape) = match op {
        Op::Length => (
            true,
            Shape {
                count: Some(first.size()),
                exact: first.shape.exact,
                ..Shape::of(Own {
                    nonempty: (first.shape.own.items.as_ref())
                        .is_some_and(|items| !items.is_empty()),
                    ..Own::default()
                })
            },
        ),
        Op::UnionAll | Op::Flatten => (
            true,
            Shape {
                size: Some(
                    first
                        .size()
                        .times(&each.size.clone().unwrap_or_else(Magnitude::one)),
                ),
                each: each.each.clone(),
                ..Shape::default()
            },
        ),
        Op::SetOf | Op::Dedupe => (true, first.shape.clone()),
        Op::Index | Op::Median => (true, Shape::default()),
        Op::Take | Op::Drop => (false, first.shape.within()),
        Op::InsertAt | Op::ReplaceAt | Op::Keys | Op::Values | Op::Entries | Op::Zip => {
            (false, first.shape.unwritten())
        }
        Op::OrderedUnion => {
            let size = rest
                .iter()
                .fold(first.size(), |size, one| size.plus(&one.size()));
            let exact = rest.iter().all(|one| one.shape.exact) && first.shape.exact;
            let shape = Shape {
                size: Some(size),
                exact,
                ..first.shape.unwritten()
            };
            (false, shape)
        }
        Op::First | Op::Nth | Op::Lookup => (false, each.one_of()),
        Op::Sees
        | Op::SplitOnce
        | Op::Split
        | Op::StartsWith
        | Op::Under
        | Op::PathText
        | Op::Lines
        | Op::SplitLines
        | Op::Trim
        | Op::Paragraphs
        | Op::Absolute
        | Op::Plain
        | Op::Parent
        | Op::Extension
        | Op::BaseName
        | Op::Stem
        | Op::JoinPath
        | Op::Abs
        | Op::Fresh
        | Op::Head
        | Op::Tail
        | Op::EndsWith
        | Op::Contains
        | Op::TrimEnd
        | Op::Lower
        | Op::Words
        | Op::Chars
        | Op::Decimal
        | Op::ParseDecimal => (false, Shape::default()),
    };
    let read = if reads {
        first.cost.reading(&first.size())
    } else {
        first.cost.clone()
    };
    let cost = rest.iter().fold(read, |sum, one| sum.and(&one.cost));
    Gauged {
        cost,
        shape,
        origin: Origin::default(),
    }
}

impl<'m> World<'m> for Gauge<'m> {
    type Ranges = Box<Over>;
    type Callee = ();
    type Func = ();

    fn fresh(&mut self, (): &(), of: Entity<'m>) -> Box<Gauged> {
        let factor = of.sized();
        let own = Own {
            read: factor.read(),
            ..Own::default()
        };
        let shape = Shape {
            size: Some(Magnitude::sized(self.growth.size(factor))),
            exact: true,
            ..Shape::of(own)
        };
        Box::new(Gauged::shaped(shape, []))
    }

    /// A case's cost reads alike whatever selects it: `choose` guards it.
    fn under<T>(&mut self, _: Box<Checked>, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    /// A place's cost reads alike wherever it is read.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    fn assume(&mut self, holds: Box<Checked>, given: Given<'m>) {
        self.bounds.extend(holds.bounds);
        if given.asked() {
            self.facts = self.facts.and(&holds.guard);
            self.filled.extend(holds.fills.filled());
        }
    }

    fn read_open(&mut self, _: ReadOpen<'m>, _: Option<Box<Checked>>) {}

    fn callee(&mut self, _: Calling<'m>) {}

    fn computed_callee(&mut self, _: Calling<'m>) {}

    fn function(&mut self, (): &(), _: &[()], (): &()) {}

    // A call to another service is one call wherever its arguments are known.
    fn reads_each_call(&self, of: Callable) -> bool {
        self.sites.contains_key(&of.symbol())
    }

    fn apply(&mut self, (): &(), at: CallAt<'m>, args: &[Box<Gauged>]) -> Box<Gauged> {
        let given = Gauged::of(args.iter().map(Box::as_ref));
        match at.read_by() {
            Some(of) => {
                let of = of.callee().symbol();
                // What a call gives is a collection of its own, which its type's refinements bound.
                self.calls = self.calls.wrapping_add(1);
                let this_call = Factor::gives(of, self.calls);
                let shape = self.gives.get(&of).cloned().unwrap_or_else(|| Shape {
                    size: Some(Magnitude::of(this_call)),
                    exact: true,
                    ..Shape::default()
                });
                let unboxed: Vec<Gauged> = args.iter().map(|a| (**a).clone()).collect();
                let cost = match self.std.get(&of) {
                    Some(collections) => (collections.iter())
                        .filter_map(|at| args.get(*at))
                        .fold(given.cost, |cost, arg| cost.reading(&arg.size())),
                    None => given.cost.and(&self.used(of, &unboxed)),
                };
                Box::new(Gauged {
                    cost,
                    shape,
                    origin: Origin::default(),
                })
            }
            None => Box::new(given),
        }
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
        let given = Gauged::of(args.iter().map(Box::as_ref)).cost;
        let of = at.read_by().map(|of| of.callee().symbol());
        if let Some(of) = of
            && self.open.contains(&of)
        {
            let unboxed: Vec<Gauged> = args.into_iter().map(|a| *a).collect();
            return Box::new(Gauged {
                cost: given.and(&self.used(of, &unboxed)),
                ..Gauged::default()
            });
        }
        // The body gives the call's value, and its work where no `cost.uses` replaces it.
        self.open.extend(of);
        let gave = *body(self);
        if of.is_some() {
            self.open.pop();
        }
        let cost = match of {
            Some(of) if self.uses.contains_key(&of) => {
                let unboxed: Vec<Gauged> = args.into_iter().map(|a| *a).collect();
                given.and(&self.used(of, &unboxed))
            }
            Some(of) => {
                let callee = Cost {
                    work: self.read_by(of, &gave.cost.work),
                    unknown: gave.cost.unknown.clone(),
                    unmeant: gave.cost.unmeant,
                };
                given.and(&self.served(of, callee))
            }
            None => given.and(&gave.cost),
        };
        Box::new(Gauged { cost, ..gave })
    }

    fn made(&mut self, _: CallAt<'m>, args: Vec<(Box<Gauged>, ())>) -> Box<Checked> {
        Box::new(Checked::of(args.iter().map(|(arg, ())| &arg.cost)))
    }

    fn gave(&mut self, _: CallAt<'m>, args: Vec<(Box<Gauged>, ())>, (): &()) -> Box<Gauged> {
        Box::new(Gauged::of(args.iter().map(|(arg, ())| arg.as_ref())))
    }

    fn over_items(&mut self, items: Vec<Box<Gauged>>, (): &()) -> Box<Over> {
        let listed = self.list(&(), items);
        self.over_collection(listed, &())
    }

    fn over_collection(&mut self, of: Box<Gauged>, (): &()) -> Box<Over> {
        let field = match of.shape.own.read {
            Some(Choice::Field(field)) => Some(field),
            Some(Choice::Input(_)) | None => None,
        };
        Box::new(Over {
            size: of.size(),
            cost: of.cost,
            of: field,
            each: of.shape.each,
            items: of.shape.own.items,
        })
    }

    fn over_sort(
        &mut self,
        (): &(),
        _: Unmeant<'m>,
        _: ValueHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Over> {
        // An open type's values are a collection the design names nowhere.
        Box::new(Over {
            cost: Cost::default(),
            size: Magnitude::of(Factor::UNNAMED),
            of: None,
            each: None,
            items: None,
        })
    }

    fn over_range(
        &mut self,
        (low, high): (Box<Gauged>, Box<Gauged>),
        _: Option<usize>,
        (): &(),
    ) -> Box<Over> {
        let range = self.range(low, high, &());
        self.over_collection(range, &())
    }

    fn every(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Checked> {
        let size = over.size.power(vars);
        let (cost, bounds) = self.held_of_each(&over, (vars, &size), body);
        Box::new(Checked {
            unlooked: cost,
            bounds,
            ..Checked::default()
        })
    }

    fn some(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
    ) -> Box<Checked> {
        let size = over.size.power(vars);
        let (cost, _) = self.held_of_each(&over, (vars, &size), body);
        Box::new(Checked::of([&cost]))
    }

    fn count(
        &mut self,
        over: Box<Over>,
        vars: usize,
        body: TupleHolds<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        let size = over.size.power(vars);
        let (cost, _) = self.held_of_each(&over, (vars, &size), body);
        Box::new(Gauged {
            cost,
            shape: Shape {
                count: Some(size),
                ..Shape::default()
            },
            origin: Origin::default(),
        })
    }

    fn sum(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        let mut reads = Vec::new();
        for (id, member) in self.members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let (size, cost) = self.picked(&over, id, filter.as_deref(), &value.cost);
            reads.push(Gauged {
                cost,
                shape: Shape {
                    count: (value.shape.count.as_ref()).map(|count| size.times(count)),
                    exact: over.items.is_some() && value.shape.exact,
                    ..Shape::default()
                },
                origin: Origin::default(),
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn image(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        (): &(),
    ) -> Box<Gauged> {
        let mut reads = Vec::new();
        for (id, member) in self.members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let (size, cost) = self.picked(&over, id, filter.as_deref(), &value.cost);
            reads.push(Gauged {
                cost,
                shape: Shape {
                    size: Some(size),
                    each: Some(Box::new(value.shape)),
                    ..Shape::default()
                },
                origin: Origin::default(),
            });
        }
        let empty = Shape {
            size: Some(Magnitude::default()),
            ..Shape::default()
        };
        self.either(&over, reads, empty)
    }

    fn extreme(
        &mut self,
        over: Box<Over>,
        body: MemberValue<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        (): &(),
    ) -> Box<Gauged> {
        let mut reads = Vec::new();
        for (id, member) in self.members(&over, 1) {
            let member = Box::new(member);
            let (filter, value) = body(self, &member);
            let (_, cost) = self.picked(&over, id, filter.as_deref(), &value.cost);
            reads.push(Gauged {
                cost,
                shape: value.shape,
                origin: Origin::default(),
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn first_by(
        &mut self,
        over: Box<Over>,
        keys: MemberKeys<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        (): &(),
    ) -> Box<Gauged> {
        let mut reads = Vec::new();
        for (id, member) in self.members(&over, 1) {
            let member = Box::new(member);
            let (filter, keys) = keys(self, &member);
            let read = keys
                .iter()
                .fold(Cost::default(), |sum, (key, _)| sum.and(&key.cost));
            let (_, cost) = self.picked(&over, id, filter.as_deref(), &read);
            reads.push(Gauged {
                cost,
                shape: member.shape,
                origin: Origin::default(),
            });
        }
        self.either(&over, reads, Shape::default())
    }

    fn law(
        &mut self,
        _: &[()],
        _: &[()],
        _: LawBody<'_, Self, Box<Checked>, Box<Gauged>>,
        _: bool,
        _: Given<'m>,
    ) -> bool {
        false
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

/// What [`Reckoner`] reads the cost of: a function, an inherent op, or an interface's op.
#[derive(Clone, Copy)]
pub enum Target<'m> {
    /// A function or an inherent op.
    Callable(Declared<'m, kind::CallableDecl>),
    /// An op of an interface.
    Op(Declared<'m, kind::Op>),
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
    /// Each op that carries its own `cost.uses`, which takes the place of any `cost.runs`.
    explicit_uses: BTreeSet<Sym>,
    /// What reading each declaration's `cost.uses` assumed of its inputs and fields.
    uses_context: BTreeMap<Sym, (Vec<Bound>, Guard)>,
}

impl<'m> Reckoner<'m> {
    /// The reckoner of the bodies of the model `within` interprets, with
    /// its factor table and each `cost.uses` and `cost.runs` read, which
    /// marks each product a call of one of `marked` reads as read inside it.
    ///
    /// # Errors
    /// Std lacks a role the cost domain reads.
    pub fn over(within: &'m Interpreted, marked: BTreeSet<Sym>) -> Result<Reckoner<'m>, StdError> {
        let growth = Growth::of(within)?;
        let session = Interpreting::evaluating(within);
        let signed = session.model.signed();
        let functions = session.model.every::<kind::Fn>();
        let functions =
            functions.filter(|function| !signed.names().symbols().is_design(function.id()));
        let collects = |param: &ParamId| {
            let ty = signed.sigs().of(*param);
            ty.is_ok_and(|ty| signed.types().ty(*ty).unrefined().element().is_some())
        };
        let std = (functions.map(|function| {
            let params = signed.sigs().of(function.id()).map(|sig| &sig.params[..]);
            let params = params.unwrap_or_default().iter().enumerate();
            let collections = params
                .filter(|(_, param)| collects(param))
                .map(|(at, _)| at);
            (function.id().symbol(), collections.collect())
        }))
        .collect();
        let mut reckoner = Reckoner {
            session,
            domain: Gauge {
                growth,
                std,
                uses: BTreeMap::new(),
                sites: BTreeMap::new(),
                serves: None,
                params: BTreeMap::new(),
                gives: BTreeMap::new(),
                calls: 0,
                standing: Vec::new(),
                bounds: Vec::new(),
                facts: Guard::default(),
                filled: BTreeSet::new(),
                loops: 0,
                open: Vec::new(),
                marked,
            },
            runs: BTreeMap::new(),
            quotas: BTreeMap::new(),
            explicit_uses: BTreeSet::new(),
            uses_context: BTreeMap::new(),
        };
        reckoner.read_marks(within);
        Ok(reckoner)
    }

    /// Reads each function's, inherent op's and interface op's `cost.uses` and `cost.call`,
    /// and each op's `cost.runs`.
    fn read_marks(&mut self, within: &'m Interpreted) {
        let model = within.model();
        let roles = self.domain.growth.roles.clone();
        let mut eval = Eval::over(within);
        let callables: Vec<Declared<'m, kind::CallableDecl>> = model
            .declared::<kind::Fn>()
            .map(Declared::<kind::CallableDecl>::from)
            .chain(
                model
                    .declared::<kind::Method>()
                    .map(Declared::<kind::CallableDecl>::from),
            )
            .collect();
        let mut read_call =
            |symbol: Sym, at, sites: &mut BTreeMap<Sym, Sym>, quotas: &mut BTreeMap<Sym, Sym>| {
                let Some(call) = model.nearest(at, roles.call) else {
                    return;
                };
                if let Some(to) = eval
                    .given(call, roles.call_to)
                    .ok()
                    .and_then(|to| to.declared())
                {
                    sites.insert(symbol, to.sym());
                }
                let quota = eval.given(call, roles.call_quota).ok();
                if let Some(quota) = quota.and_then(|quota| quota.declared()) {
                    quotas.insert(symbol, quota.sym());
                }
            };
        for callable in &callables {
            if let Some(at) = callable.at() {
                read_call(
                    callable.id().symbol(),
                    at,
                    &mut self.domain.sites,
                    &mut self.quotas,
                );
            }
        }
        for op in model.declared::<kind::Op>() {
            if let Some(at) = op.at() {
                read_call(
                    op.id().symbol(),
                    at,
                    &mut self.domain.sites,
                    &mut self.quotas,
                );
            }
        }
        for callable in &callables {
            let uses = callable.at().and_then(|at| model.nearest(at, roles.uses));
            if let Some(uses) = uses
                && let Some(rows) = uses.field_or_default(roles.uses_rows)
                && let Some(n) = uses.field_or_default(roles.uses_n)
            {
                let params = self.params_of(*callable).into_iter().map(Some).collect();
                self.uses(callable.id().symbol(), params, [rows, n]);
            }
        }
        for op in model.declared::<kind::Op>() {
            let uses = op.at().and_then(|at| model.nearest(at, roles.uses));
            if let Some(uses) = uses
                && let Some(rows) = uses.field_or_default(roles.uses_rows)
                && let Some(n) = uses.field_or_default(roles.uses_n)
            {
                let symbol = op.id().symbol();
                let params = model.bodies().sound(uses.site()).map_or_default(|body| {
                    std::iter::once(None)
                        .chain(body.params().iter().map(|p| Some(p.symbol())))
                        .collect()
                });
                self.uses(symbol, params, [rows, n]);
                self.explicit_uses.insert(symbol);
            }
        }
        let ops = model.declared::<kind::Op>().filter_map(|op| {
            let runs = model.nearest(op.at()?, roles.runs)?;
            let body = eval.given(runs, roles.runs_body).ok()?;
            Some((op, body.declared()?.as_kind::<kind::Fn>()?))
        });
        let ops: Vec<_> = ops.collect();
        self.runs = (ops.iter())
            .map(|(op, body)| (op.id().symbol(), *body))
            .collect();
        // A call of an op is a call of its function, to the service it calls on the quota it draws on.
        for (op, body) in &ops {
            let (op, body) = (op.id().symbol(), body.id().symbol());
            if let Some(to) = self.domain.sites.get(&body).copied() {
                self.domain.sites.entry(op).or_insert(to);
            }
            if let Some(quota) = self.quotas.get(&body).copied() {
                self.quotas.entry(op).or_insert(quota);
            }
        }
        self.read_runs(&ops);
    }

    /// Whether `of` has a body that says what a call of it gives, and not only a contract or hole.
    #[must_use]
    pub fn has_body(&self, of: Callable) -> bool {
        crate::interp::laws::gives_value(self.session.model.bodies(), of)
    }

    /// The factor table the reckoner reads sizes by.
    #[must_use]
    pub const fn growth(&self) -> &Growth<'m> {
        &self.domain.growth
    }

    /// Each function `via cost.call` that names a quota, with the `cost.quota` its calls draw on.
    pub fn quotas(&self) -> impl Iterator<Item = (Sym, Sym)> + '_ {
        self.quotas.iter().map(|(site, quota)| (*site, *quota))
    }

    /// The service or op a call of `function` is a call to, where it is `via cost.call`.
    #[must_use]
    pub fn calls_to(&self, function: Sym) -> Option<Sym> {
        self.domain.sites.get(&function).copied()
    }

    /// The function the `cost.runs` of `op` names, where it has one that reads.
    #[must_use]
    pub fn runs(&self, op: Declared<'m, kind::Op>) -> Option<Declared<'m, kind::Fn>> {
        self.runs.get(&op.id().symbol()).copied()
    }

    /// Takes the members of the collection `rows` and `n` rows more as what
    /// each call of `symbol` reads, where a parameter they name stands
    /// for what the call's argument does. Where `rows` or `n` has no
    /// meaning the interpretation reads, or `n` stands for no number of
    /// rows, a call of `symbol` reads rows that are not known. It states
    /// rows alone, so a call it names makes no call.
    fn uses(&mut self, symbol: Sym, params: Vec<Option<Sym>>, [rows, n]: [TermRef<'m>; 2]) {
        self.domain.bounds.clone_from(&self.domain.standing);
        self.domain.facts = Guard::default();
        self.domain.filled.clear();
        let (rows, n) = (self.stated(rows), self.stated(n));
        let bounds = std::mem::take(&mut self.domain.bounds);
        let facts = std::mem::take(&mut self.domain.facts);
        self.keep(&bounds);
        let read = rows
            .zip(n.as_ref().and_then(Gauged::rows))
            .and_then(|(rows, more)| {
                let cost = rows.cost.reading(&rows.size()).reading(&more);
                let work = cost.work.without(Unit::Calls);
                (cost.unknown.is_empty() && !cost.unmeant).then_some(work)
            });
        self.domain.params.insert(symbol, params);
        self.domain.uses.insert(symbol, read);
        self.uses_context.insert(symbol, (bounds, facts));
    }

    /// The domain's value of `term`, which a `cost` attribute states.
    fn stated(&mut self, term: TermRef<'m>) -> Option<Gauged> {
        self.session
            .reading(term, &mut self.domain)
            .ok()
            .flatten()
            .map(|boxed| *boxed)
    }

    /// Keeps what the last reading assumed of consts alone, such as a
    /// hole's contract, as holding in every body, and drops the rest.
    fn keep_consts(&mut self) {
        let assumed = std::mem::take(&mut self.domain.bounds);
        self.keep(&assumed);
    }

    /// Keeps each of `assumed` of consts alone as holding in every body,
    /// since the session reads a const's contract once, in the first body
    /// that reads the const.
    fn keep(&mut self, assumed: &[Bound]) {
        let model = self.session.model;
        let of_const = |factor: Factor| {
            let Some(Choice::Input(sym)) = factor.read() else {
                return false;
            };
            model.declaration(sym).as_kind::<kind::Const>().is_some()
        };
        let of_consts = |bound: &Bound| {
            let most = match &bound.most {
                Most::Constant(_) => None,
                Most::Count(most) => Some(most),
            };
            let products = most.into_iter().flat_map(Magnitude::products);
            let mut factors =
                (bound.size.factors()).chain(products.flat_map(|product| product.size.factors()));
            factors.all(|(factor, _)| of_const(factor))
        };
        for bound in assumed.iter().filter(|bound| of_consts(bound)) {
            if !self.domain.standing.contains(bound) {
                self.domain.standing.push(bound.clone());
            }
        }
    }

    /// The parameters of `function`, in order.
    fn params_of(&self, function: Declared<'m, kind::CallableDecl>) -> Vec<Sym> {
        let sigs = self.session.model.signed().sigs();
        let params: &[ParamId] = match function.id() {
            Callable::Fn(id) => sigs.of(id).map_or(&[], |sig| &sig.params[..]),
            Callable::Method(id) => sigs.of(id).map_or(&[], |sig| &sig.params[..]),
            Callable::Answer(_) => &[],
        };
        params.iter().map(|param| param.symbol()).collect()
    }

    /// Takes, for each op and the function its `cost.runs` names, what a
    /// call of the function reads and gives as what each call of the op
    /// does, read again until none changes but in the numbers of its calls,
    /// so an op's function may call another op. Where that is not known, a
    /// call of the op reads rows that are not known. An op with its own
    /// `cost.uses` keeps those reads and still gives what its function gives.
    fn read_runs(&mut self, ops: &[(Declared<'m, kind::Op>, Declared<'m, kind::Fn>)]) {
        for _ in 0..=ops.len() {
            let mut changed = false;
            for (op, body) in ops {
                let callable = Declared::<kind::CallableDecl>::from(*body);
                let gave = self.read_body(callable).ok().map(|(gave, ..)| gave);
                // A call of the op narrows no case on its function's parameters.
                let params = self.params_of(callable);
                let any = |read: &Magnitude| {
                    let any = |read: Magnitude, param: &Sym| read.given(*param, &Gauged::default());
                    params.iter().fold(read.clone(), any)
                };
                // A call of the op is a call of its function, which reads it inside that function too.
                let symbol = op.id().symbol();
                let read = if self.explicit_uses.contains(&symbol) {
                    self.domain
                        .uses
                        .get(&symbol)
                        .and_then(Option::as_ref)
                        .cloned()
                } else {
                    gave.as_ref().and_then(|gave| {
                        let known = gave.cost.unknown.is_empty() && !gave.cost.unmeant;
                        let work = || self.domain.read_by(body.id().symbol(), &gave.cost.work);
                        known.then(|| work().each(any))
                    })
                };
                let shape = gave.map_or_default(|gave| Shape {
                    size: gave.shape.size.as_ref().map(any),
                    count: gave.shape.count.as_ref().map(any),
                    ..gave.shape
                });
                // Each pass numbers its calls anew, so only a change past those numbers is one.
                let ordered = |read: Option<&Work>, shape: &Shape| {
                    (
                        read.map(|work| work.each(Magnitude::by_call_order)),
                        shape.by_call_order(),
                    )
                };
                let now = ordered(read.as_ref(), &shape);
                let was_shape = self.domain.gives.insert(symbol, shape);
                let was_read = self.domain.uses.insert(symbol, read);
                let was =
                    (was_read.zip(was_shape)).map(|(read, shape)| ordered(read.as_ref(), &shape));
                changed |= was != Some(now);
            }
            if !changed {
                break;
            }
        }
    }

    /// The bounds each of `limits` states of factors in the states its guard
    /// allows, and what a call of each of `targets` reads, or why its
    /// body has no meaning the interpretation reads: its `cost.uses` where
    /// it has one, else its body's reads, its inputs each a value of its own
    /// of what its type asks, in each case the inputs' types allow. Each
    /// holds the bounds of the consts any of them, or any limit, reads.
    pub fn reckon(
        &mut self,
        limits: &[Limit<'m>],
        targets: &[Target<'m>],
    ) -> (Vec<Vec<Bound>>, Vec<Result<Reckoning, ModelNoValue<'m>>>) {
        let stated: Vec<_> = limits.iter().map(|limit| self.limit(limit)).collect();
        let read: Vec<_> = (targets.iter()).map(|target| self.of(*target)).collect();
        let standing = &self.domain.standing;
        let each = read.into_iter().map(|read| {
            let mut reckoning = read?;
            for bound in standing {
                if !reckoning.bounds.contains(bound) {
                    reckoning.bounds.push(bound.clone());
                }
            }
            Ok(reckoning)
        });
        (stated, each.collect())
    }

    /// What a call of `target` does, in each case its inputs' types allow.
    fn of(&mut self, target: Target<'m>) -> Result<Reckoning, ModelNoValue<'m>> {
        match target {
            Target::Callable(function) => self.of_callable(function),
            Target::Op(op) => {
                let symbol = op.id().symbol();
                if !self.explicit_uses.contains(&symbol)
                    && let Some(body) = self.runs(op)
                {
                    return self.of_callable(Declared::<kind::CallableDecl>::from(body));
                }
                self.domain.serves = self.domain.sites.get(&symbol).copied();
                let cost = self.domain.used(symbol, &[]);
                self.domain.serves = None;
                let (bounds, facts) = self.uses_context.get(&symbol).cloned().unwrap_or_default();
                Ok(finish(cost, bounds, &facts))
            }
        }
    }

    /// What a call of `function` does, in each case its inputs' types
    /// allow: where it is a call to a service, the calls it makes to that
    /// service are its own work.
    fn of_callable(
        &mut self,
        function: Declared<'m, kind::CallableDecl>,
    ) -> Result<Reckoning, ModelNoValue<'m>> {
        self.domain.serves = self.domain.sites.get(&function.id().symbol()).copied();
        let read = self.read_body(function);
        self.domain.serves = None;
        let (gave, bounds, facts) = read?;
        Ok(finish(gave.cost, bounds, &facts))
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
        self.domain.bounds.clone_from(&self.domain.standing);
        self.domain.facts = Guard::default();
        let gave = self.called(function);
        let mut bounds = std::mem::take(&mut self.domain.bounds);
        let mut facts = std::mem::take(&mut self.domain.facts);
        if let Some((uses_bounds, uses_facts)) = self.uses_context.get(&function.id().symbol()) {
            for bound in uses_bounds {
                if !bounds.contains(bound) {
                    bounds.push(bound.clone());
                }
            }
            facts = facts.and(uses_facts);
        }
        self.keep(&bounds);
        Ok((gave?, bounds, facts))
    }

    /// The bounds `limit` states of factors in the states its guard allows,
    /// none where the domain does not read it.
    fn limit(&mut self, limit: &Limit<'m>) -> Vec<Bound> {
        self.domain.filled.clear();
        let held = self.session.limit_held(limit, &mut self.domain);
        self.session.clear_goal();
        self.keep_consts();
        held.map_or_default(|held| held.bounds)
    }

    /// The value a call of `function` gives, costing what it reads: its
    /// body's, where a `cost.uses` replaces what the body reads, or its
    /// `cost.uses` alone where no body gives its value.
    fn called(
        &mut self,
        function: Declared<'m, kind::CallableDecl>,
    ) -> Result<Gauged, ModelNoValue<'m>> {
        let symbol = function.id().symbol();
        let has_body = self.has_body(function.id());
        let opened = function.owner().bodies().open(function.id());
        let body = opened.ok().flatten().map(|callable| callable.root());
        let used = |domain: &Gauge<'_>| domain.used(symbol, &[]);
        // What another body's inputs held rules out no case of this one.
        self.domain.filled.clear();
        let Some(body) = body.filter(|_| has_body || self.domain.uses.contains_key(&symbol)) else {
            return Ok(Gauged {
                cost: used(&self.domain),
                ..Gauged::default()
            });
        };
        self.domain.open.push(symbol);
        let value = self.reading(body);
        self.domain.open.pop();
        if has_body && !self.domain.uses.contains_key(&symbol) {
            return value;
        }
        Ok(Gauged {
            cost: used(&self.domain),
            ..value.unwrap_or_default()
        })
    }

    /// The domain's value of `term`, read as a goal of its own.
    fn reading(&mut self, term: TermRef<'m>) -> Result<Gauged, ModelNoValue<'m>> {
        let model = self.session.model;
        let value = self.session.reading(term, &mut self.domain);
        let value = value.map_err(|why| ModelNoValue::new(model, why))?;
        Ok(value.map_or_default(|boxed| *boxed))
    }
}

/// What a command spends narrowed by what its inputs' types rule out.
fn finish(cost: Cost, bounds: Vec<Bound>, facts: &Guard) -> Reckoning {
    // A case whose guard the inputs rule out does nothing.
    let narrowed = |measure: &Magnitude| {
        let allowed = measure
            .products()
            .filter(|product| product.when.meets(facts));
        let narrowed = allowed.map(|product| Product {
            when: product.when.and(facts),
            ..product.clone()
        });
        Magnitude(narrowed.collect())
    };
    Reckoning {
        work: cost.work.each(narrowed),
        unknown: cost.unknown,
        unmeant: cost.unmeant,
        bounds,
    }
}
