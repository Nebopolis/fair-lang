//! The sorts and the values a reading comes across, each held once.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::{Family, Named, Sort};
use fair_lang_base::Rational;

/// A sort, by its place among those of a reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SortId(usize);

/// A value, by its place among those of a reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Val(usize);

/// A loop of the design read under names, by its place among them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct LoopId(pub(crate) usize);

/// What the values of a sort are.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Kind {
    Truth,
    Int,
    Ratio,
    Text,
    /// Values of which only whether two are one is known.
    Opaque(Rc<str>),
    List(SortId),
    Set(SortId),
    /// Keys, then what each holds.
    Map(SortId, SortId),
    Data(Rc<str>, Rc<[SortId]>),
}

impl Kind {
    pub(crate) const fn is_collection(&self) -> bool {
        todo!()
    }

    pub(crate) const fn is_number(&self) -> bool {
        todo!()
    }
}

/// What gives a value of others that nothing computes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Giver {
    /// A function of the design with no body, or one called too deep, at
    /// these sorts.
    Function(Rc<str>, Rc<[SortId]>),
    /// An operation of the language, or what a loop comes to, of values of
    /// these sorts, the last that of what it gives.
    Op(Rc<str>, Rc<[SortId]>),
}

/// How a value is known.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Form {
    Truth(Lit),
    Number(Rational),
    /// A text or an atom the design writes: two are one where they are
    /// written alike.
    Written(Rc<str>),
    /// Any value of its sort.
    Any(usize),
    /// What this gives of these.
    Given(Giver, Rc<[Val]>),
    /// Data at this arm, of these parts.
    Made(usize, Rc<[Val]>),
    /// The first where the literal holds, else the second.
    Either(Lit, Val, Val),
    /// A collection of these, a map's keys each before what it holds.
    Members(Rc<[Val]>),
    /// A collection an operation makes of others, read member by member.
    Op(Rc<str>, Rc<[Val]>),
    /// The collection a loop makes.
    Image(LoopId),
}

/// The sorts and the values of one reading.
pub(crate) struct Values<'q> {
    families: HashMap<&'q str, &'q Family>,
    kinds: Vec<Kind>,
    kind_at: HashMap<Kind, SortId>,
    each: Vec<(Form, SortId)>,
    /// How far from the question each was made, and what is made now is.
    far: Vec<u32>,
    pub(crate) now: u32,
    at: HashMap<(Form, SortId), Val>,
    /// Whether each sort asked about has a value.
    valued: HashMap<SortId, bool>,
}

/// What the names of sorts stand for.
pub(crate) type SortNames = BTreeMap<String, SortId>;

/// The family of the data a value there may be none of is.
const OPTIONAL: &str = "optional";
/// The family of two values.
const PAIR: &str = "tuple of 2";
/// The arm of an optional there is a value at.
pub(crate) const SOME: usize = 1;

/// How many sorts of data deep in one another a value of one is looked for.
const NESTED: usize = 32;

impl<'q> Values<'q> {
    pub(crate) fn over(families: &'q [Family]) -> Values<'q> {
        todo!()
    }

    pub(crate) fn sort(&mut self, kind: Kind) -> SortId {
        todo!()
    }

    /// The sort `sort` writes, where names stand for sorts as `with` says.
    pub(crate) fn read_sort(&mut self, sort: &Sort, with: &SortNames) -> SortId {
        todo!()
    }

    pub(crate) fn optional(&mut self, of: SortId) -> SortId {
        todo!()
    }

    pub(crate) fn pair(&mut self, first: SortId, second: SortId) -> SortId {
        todo!()
    }

    pub(crate) fn kind(&self, sort: SortId) -> &Kind {
        todo!()
    }

    pub(crate) fn kind_of(&self, value: Val) -> &Kind {
        todo!()
    }

    pub(crate) fn sort_of(&self, value: Val) -> SortId {
        todo!()
    }

    pub(crate) fn form(&self, value: Val) -> &Form {
        todo!()
    }

    pub(crate) fn len(&self) -> usize {
        todo!()
    }

    /// The value of `form`, and whether it is new.
    pub(crate) fn value(&mut self, form: Form, sort: SortId) -> (Val, bool) {
        todo!()
    }

    /// How many facts were read one after another to come to `value`.
    pub(crate) fn far(&self, value: Val) -> u32 {
        todo!()
    }

    /// How many arms the data of `sort` has.
    pub(crate) fn arms(&self, sort: SortId) -> usize {
        todo!()
    }

    /// The parts of the data of `sort` at `arm`.
    pub(crate) fn parts(&self, sort: SortId, arm: usize) -> &'q [Named] {
        todo!()
    }

    fn family(&self, sort: SortId) -> Option<&'q Family> {
        todo!()
    }

    /// The sorts of those parts.
    pub(crate) fn part_sorts(&mut self, sort: SortId, arm: usize) -> Vec<SortId> {
        todo!()
    }

    /// The sort each value of `a` and of `b` is of, where one is: a whole
    /// number is a ratio too.
    pub(crate) fn wider(&mut self, a: SortId, b: SortId) -> Option<SortId> {
        todo!()
    }

    /// Whether there is a value of `sort`: data that always holds more of its
    /// own sort has none, and what a family the design does not record has is
    /// not known.
    pub(crate) fn has_value(&mut self, sort: SortId) -> bool {
        todo!()
    }

    fn has_value_past(&mut self, sort: SortId, around: &mut Vec<SortId>) -> bool {
        todo!()
    }

    /// Whether a value of `sort` is a collection or has one in its parts.
    pub(crate) fn has_collection(&self, sort: SortId) -> bool {
        todo!()
    }
}
