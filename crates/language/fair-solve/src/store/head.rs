//! The head of an application and the operations it names.

use super::sort::held::{AnySort, FnSym, MapSort, SeqSort, SetSort};

/// An operation on sequences of one sort, a head's payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SeqHead {
    pub(crate) sort: SeqSort,
    pub(crate) op: SeqOp,
}

/// An operation on maps of one sort, a head's payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct MapHead {
    pub(crate) sort: MapSort,
    pub(crate) op: MapOp,
}

/// The variant at a place of a data sort, a head's payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct MakeHead {
    pub(crate) sort: AnySort,
    pub(crate) place: usize,
}

/// The head of an application: a function, or one of the engine's own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Symbol {
    /// A function.
    Fn(FnSym),
    /// `[member, set]`: that the member is in the set.
    Member,
    /// `[set]`: the count of the set's members.
    Size,
    /// A set the operation makes.
    Set(SetOp),
    /// An operation on sequences of the sort.
    Seq(SeqHead),
    /// An operation on maps of the sort.
    Map(MapHead),
    /// The value of the data sort the variant at the place makes of its
    /// fields.
    Make(MakeHead),
    /// An int's text in base ten, or a part of it.
    Decimal(DecimalHead),
}

/// An int's text in base ten or a part of it, over the text sort, a head's
/// payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct DecimalHead {
    pub(crate) text: SeqSort,
    pub(crate) op: DecimalOp,
}

/// What of an int's text in base ten an application gives.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum DecimalOp {
    /// `[n]`: the text, with a `-` before the digits of an int below 0.
    Text,
    /// `[n]`: the digit of `n`'s size at the place, counted from the
    /// ones at 0, an int from 0 to 9.
    Digit(u8),
    /// `[t]`: the int whose text `t` is, and any int where it is of none.
    Read,
}

/// A head a model holds a table of, which only [`Symbol::tabled`] gives.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Tabled(Symbol);

impl Tabled {
    /// The head.
    pub(crate) fn symbol(self) -> Symbol {
        self.0
    }
}

impl Symbol {
    /// How many of `args` arguments are values of their own sort's theory
    /// as well as equality's. The set a membership or a size reads is the
    /// collections' alone: two sets with the same members agree on both.
    pub(crate) fn shared(self, args: usize) -> usize {
        match self {
            Symbol::Member => 1,
            Symbol::Size => 0,
            Symbol::Fn(_)
            | Symbol::Set(_)
            | Symbol::Seq(_)
            | Symbol::Map(_)
            | Symbol::Make(_)
            | Symbol::Decimal(_) => args,
        }
    }

    /// The head as a model's table holds it, where a model holds one, read
    /// where no fact names the value: a function, a data value made of its
    /// fields, and an element past a sequence's end or under no key of a
    /// map.
    pub(crate) fn tabled(self) -> Option<Tabled> {
        let tabled = match self {
            Symbol::Fn(_) | Symbol::Make(_) => true,
            Symbol::Seq(seq) => seq.op.tabled(),
            Symbol::Map(map) => matches!(map.op, MapOp::Get),
            Symbol::Member | Symbol::Size | Symbol::Set(_) | Symbol::Decimal(_) => false,
        };
        tabled.then_some(Tabled(self))
    }

    /// Whether a trigger can stand on an application of it.
    pub(crate) fn triggers(self) -> bool {
        match self {
            Symbol::Fn(_)
            | Symbol::Set(_)
            | Symbol::Seq(_)
            | Symbol::Map(_)
            | Symbol::Decimal(_) => true,
            Symbol::Member | Symbol::Size | Symbol::Make(_) => false,
        }
    }
}

/// An operation on sequences.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum SeqOp {
    /// The elements written, in order.
    Listed,
    /// A sequence of another's elements, whose length and element at a
    /// place a fact of the operation states.
    Moves(Moving),
    /// `[a]`: the count of its elements.
    Length,
    /// `[a, i]`: the element at place `i`, counted from 0, and a value of
    /// its sort past the end.
    At,
    /// `[a]`: the set of its elements, of the set sort.
    Members(SetSort),
    /// `[a, x]`: the first place of `x` in `a`, and -1 where it has none.
    Index,
    /// `[a, x]`: the last place of `x` in `a`, and -1 where it has none.
    LastIndex,
    /// `[a, x]`: `a` without its trailing `x` elements.
    TrimEnd,
    /// `[a, b]`: that `b`'s elements stand in `a` in a row.
    Contains,
    /// `[ll]`: the elements of each sequence in `ll`, in order, of the inner sequence sort.
    Flatten(SeqSort),
}

impl SeqOp {
    /// Whether it reads an int place at argument 1.
    pub(crate) fn reads_place(self) -> bool {
        match self {
            SeqOp::Moves(Moving::Take | Moving::Drop | Moving::Replace | Moving::Insert)
            | SeqOp::At => true,
            SeqOp::Listed
            | SeqOp::Moves(Moving::Join | Moving::Singly(_))
            | SeqOp::Length
            | SeqOp::Members(_)
            | SeqOp::Index
            | SeqOp::LastIndex
            | SeqOp::TrimEnd
            | SeqOp::Contains
            | SeqOp::Flatten(_) => false,
        }
    }

    /// Whether it reads a second sequence at argument 1.
    pub(crate) fn reads_second(self) -> bool {
        match self {
            SeqOp::Moves(Moving::Join) | SeqOp::Contains => true,
            SeqOp::Listed
            | SeqOp::Moves(
                Moving::Take | Moving::Drop | Moving::Replace | Moving::Insert | Moving::Singly(_),
            )
            | SeqOp::Length
            | SeqOp::At
            | SeqOp::Members(_)
            | SeqOp::Index
            | SeqOp::LastIndex
            | SeqOp::TrimEnd
            | SeqOp::Flatten(_) => false,
        }
    }

    /// Whether it reads a value of the elements' sort at argument 1.
    pub(crate) fn reads_element(self) -> bool {
        match self {
            SeqOp::Index | SeqOp::LastIndex | SeqOp::TrimEnd => true,
            SeqOp::Listed
            | SeqOp::Moves(_)
            | SeqOp::Length
            | SeqOp::At
            | SeqOp::Members(_)
            | SeqOp::Contains
            | SeqOp::Flatten(_) => false,
        }
    }

    /// How it makes a sequence of another's elements, where it does.
    pub(crate) fn moving(self) -> Option<Moving> {
        match self {
            SeqOp::Moves(how) => Some(how),
            SeqOp::Listed
            | SeqOp::Length
            | SeqOp::At
            | SeqOp::Members(_)
            | SeqOp::Index
            | SeqOp::LastIndex
            | SeqOp::TrimEnd
            | SeqOp::Contains
            | SeqOp::Flatten(_) => None,
        }
    }

    /// Whether a model reads it from a table of its applications: an
    /// element past a sequence's end.
    pub(crate) fn tabled(self) -> bool {
        match self {
            SeqOp::At => true,
            SeqOp::Listed
            | SeqOp::Moves(_)
            | SeqOp::Length
            | SeqOp::Members(_)
            | SeqOp::Index
            | SeqOp::LastIndex
            | SeqOp::TrimEnd
            | SeqOp::Contains
            | SeqOp::Flatten(_) => false,
        }
    }
}

/// How a sequence operation makes a sequence of another's elements.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Moving {
    /// `[a, b]`: `a`'s elements, then `b`'s.
    Join,
    /// `[a, n]`: the first `n` elements of `a`, all where it has fewer.
    Take,
    /// `[a, n]`: `a` without its first `n` elements.
    Drop,
    /// `[a, i, x]`: `a` with `x` at place `i`, and `a` where `i` is no
    /// place of it.
    Replace,
    /// `[a, i, x]`: `a` with `x` put at place `i`, first where `i` is below
    /// 0 and last where it is past `a`'s end.
    Insert,
    /// `[a]`: each element of `a` as a sequence of it alone, in order, of
    /// the sort of sequences of those.
    Singly(SeqSort),
}

/// How a set is made of two: the group of set operations that every
/// reader names together.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Combine {
    /// `[a, b]`: the members of either.
    Union,
    /// `[a, b]`: the members of both.
    Inter,
    /// `[a, b]`: the members of `a` not of `b`.
    Without,
}

/// What a combination asks of two memberships: `bool` for the evaluator, a
/// term for the facts.
pub(crate) trait Truths<T> {
    /// Either holds.
    fn or(&mut self, a: T, b: T) -> T;
    /// Both hold.
    fn and(&mut self, a: T, b: T) -> T;
    /// The first holds and the second does not.
    fn and_not(&mut self, a: T, b: T) -> T;
}

impl Combine {
    /// Whether a value is in the made set, of whether it is in each
    /// operand.
    pub(crate) fn holds<T>(self, in_a: T, in_b: T, by: &mut impl Truths<T>) -> T {
        match self {
            Combine::Union => by.or(in_a, in_b),
            Combine::Inter => by.and(in_a, in_b),
            Combine::Without => by.and_not(in_a, in_b),
        }
    }
}

/// The members written, of the set sort: a set operation's payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Listed(pub(super) SetSort);

/// `[low, high]`: the ints from `low` to `high`, of the set sort: a set
/// operation's payload.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Range(pub(super) SetSort);

/// A set made of others or of its members.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum SetOp {
    /// A set made of two.
    Combined(Combine),
    /// The members written.
    Listed(Listed),
    /// A range of ints.
    Range(Range),
}

impl SetOp {
    /// The members written, of the set sort.
    pub(crate) fn listed(sort: SetSort) -> SetOp {
        SetOp::Listed(Listed(sort))
    }

    /// The ints from a low to a high, of the set sort.
    pub(crate) fn range(sort: SetSort) -> SetOp {
        SetOp::Range(Range(sort))
    }
}

/// An operation on maps.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum MapOp {
    /// `[]`: the map of no key.
    Empty,
    /// `[m]`: the set of its keys, of the set sort.
    Keys(SetSort),
    /// `[m, k]`: what it holds under `k`, and a value of its sort where `k`
    /// is no key of it.
    Get,
}
