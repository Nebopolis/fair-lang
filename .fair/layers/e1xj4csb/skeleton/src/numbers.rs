//! Numbers by how far each is from another: which of what a candidate says
//! of them cannot hold at once, and which are one number whatever they are.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use batsat::Lit;
use fair_lang_base::Rational;

use crate::values::Val;

fn nought() -> Rational {
    todo!()
}

/// The number another is measured from, none for nought.
pub(crate) type Base = Option<Val>;

/// A number, by how far above another it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Place {
    pub(crate) from: Base,
    pub(crate) above: Rational,
}

impl Place {
    /// `value`, measured from itself.
    pub(crate) fn itself(value: Val) -> Place {
        todo!()
    }

    pub(crate) const fn number(above: Rational) -> Place {
        todo!()
    }

    /// This and `other` added, where one is a number.
    pub(crate) fn plus(self, other: Place) -> Option<Place> {
        todo!()
    }

    /// `other` taken from this, where the two are measured alike or `other`
    /// is a number.
    pub(crate) fn less(self, other: Place) -> Option<Place> {
        todo!()
    }
}

/// The most a number may be: `most`, or anything under it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Most {
    most: Rational,
    /// How many times it is under a bound it does not reach.
    under: u32,
}

impl Most {
    fn plus(self, other: Most) -> Option<Most> {
        todo!()
    }

    fn is_below(self, other: Most) -> bool {
        todo!()
    }
}

/// What is said of `left - right`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Said {
    Just(Rational),
    AtMost(Most),
}

/// What two numbers may be said to be of one another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Gap {
    left: Base,
    right: Base,
    said: Said,
    /// Whether both are whole.
    whole: bool,
}

/// A gap, or what is known of it whatever the numbers are.
#[derive(Clone, Copy)]
pub(crate) enum Read {
    Known(bool),
    /// The gap, or where false that it does not hold.
    Gap(Gap, bool),
    /// It is past the numbers that are read.
    Unread,
}

impl Gap {
    /// That `a` and `b` are one number.
    pub(crate) fn same(a: Place, b: Place, is_whole: impl Fn(Base) -> bool) -> Read {
        todo!()
    }

    /// That `a` is under `b`.
    pub(crate) fn under(a: Place, b: Place, is_whole: impl Fn(Base) -> bool) -> Read {
        todo!()
    }

    /// This, with a bound on whole numbers one they can reach.
    fn rounded(self) -> Option<Gap> {
        todo!()
    }

    /// The bound that holds where this one fails.
    fn failed(self) -> Option<Gap> {
        todo!()
    }

    /// The bound this is, which holds where `why` does.
    pub(crate) fn bound(self, why: Lit) -> Option<Edge> {
        todo!()
    }

    /// The bounds this says where it holds, and where it does not.
    fn edges(self, lit: Lit, holds: bool) -> Vec<Edge> {
        todo!()
    }

    /// The two bounds one of which holds where the numbers are not just this
    /// far apart.
    pub(crate) fn sides(self) -> Option<[Gap; 2]> {
        todo!()
    }

    /// The gap a literal is made for, and whether it holds where this does.
    pub(crate) fn as_kept(self) -> Option<(Gap, bool)> {
        todo!()
    }
}

/// That `left - right` is at most `most`, where `why` holds.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    left: Base,
    right: Base,
    most: Most,
    pub(crate) why: Lit,
}

impl Edge {
    /// The bound that follows from this one and `next`, which starts where
    /// this one ends. None where it is past the numbers that are read.
    pub(crate) fn then(self, next: Edge, is_whole: impl Fn(Base) -> bool) -> Option<Gap> {
        todo!()
    }
}

/// What a candidate says of numbers that cannot hold. The bounds of each line
/// start where the one before ends.
pub(crate) enum Clash {
    /// The bounds come round to where they start and add up to less than
    /// nothing.
    Circle(Vec<Edge>),
    /// The two lines put two numbers just as far apart as the literal says.
    Apart([Vec<Edge>; 2], Lit),
}

/// The gaps of a reading, each with its literal.
#[derive(Default)]
pub(crate) struct Numbers {
    each: Vec<(Gap, Lit)>,
    at: HashMap<Gap, Lit>,
    /// The gaps whose two sides were told apart.
    told: HashSet<Gap>,
}

impl Numbers {
    /// The literal that says `gap`, which `open` makes where it is new.
    pub(crate) fn lit(&mut self, gap: Gap, open: impl FnOnce() -> Lit) -> Lit {
        todo!()
    }

    /// What the candidate that says `said` of each literal, none of one it
    /// does not rest on, makes of the numbers.
    ///
    /// # Errors
    /// What it says that cannot hold of any numbers.
    pub(crate) fn sums(&self, said: impl Fn(Lit) -> Option<bool>) -> Result<Sums, Vec<Clash>> {
        todo!()
    }

    /// The whole numbers the candidate says are not just so far apart, where
    /// `sums` puts them so, each told once.
    pub(crate) fn untold(
        &mut self,
        sums: &Sums,
        said: impl Fn(Lit) -> Option<bool>,
    ) -> Vec<(Gap, Lit)> {
        todo!()
    }
}

/// What the gaps a candidate takes come to.
#[derive(Default)]
pub(crate) struct Sums {
    /// Numbers that meet them all.
    at: BTreeMap<Base, Most>,
    /// For each number one of a group of which each is just so far from any
    /// other, the one the group is measured from.
    first: HashMap<Base, Base>,
    /// For each number, the gaps with nothing to spare that bound another by
    /// it.
    tight: HashMap<Base, Vec<Edge>>,
}

impl Sums {
    /// # Errors
    /// Each circle of gaps found that cannot all hold.
    fn of(edges: &[Edge]) -> Result<Sums, Vec<Clash>> {
        todo!()
    }

    /// `number`, measured from the first of its group.
    pub(crate) fn place(&self, number: Base) -> Place {
        todo!()
    }

    /// The bounds by which `left` is as far from `right`, one of its group, as
    /// it is.
    fn line(&self, left: Base, right: Base) -> Vec<Edge> {
        todo!()
    }
}

/// Each circle that following `moved_by` back from number to number comes
/// round to: the gaps round it add up to less than nothing.
fn circles(edges: &[Edge], ends: &[(usize, usize)], moved_by: &[Option<usize>]) -> Vec<Clash> {
    todo!()
}

/// For each of `numbers` the first of those that `tight` leads to and back
/// from.
fn groups(
    numbers: impl Iterator<Item = Base>,
    tight: &HashMap<Base, Vec<Edge>>,
    back: &HashMap<Base, Vec<Base>>,
) -> HashMap<Base, Base> {
    todo!()
}
