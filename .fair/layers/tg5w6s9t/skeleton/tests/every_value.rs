//! Rules over every value of an endless type, made at random and checked: a
//! rule said to hold, or to hold up to a size, is true, and one said to break
//! is false. Texts that are only compared are told apart by what the rule
//! names and by which of them its set holds, so a few of each kind decide a
//! rule that nests two binders, which this counts out on its own. Numbers are
//! compared with those a term makes too.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::fmt::Write as _;
use std::num::NonZeroU64;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// How many binders a rule nests at most.
const DEEP: usize = 2;

/// How many sets of rules are drawn. A run of a hundred takes an hour.
const SEEDS: u64 = 1;

/// How many texts a rule names: a written one and two inputs.
const NAMED: usize = 3;

/// Numbers that follow one another by a fixed rule.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: u64) -> u64 {
        todo!()
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        todo!()
    }
}

/// A condition. A text is one of those named, then those bound, the outermost
/// first.
enum Said {
    Same(usize, usize),
    Held(usize),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
    Every(Box<Said>),
    Some(Box<Said>),
}

/// The names of the texts, in their order.
const TEXTS: [&str; NAMED + DEEP] = ["\"a\"", "t", "u", "k", "j"];

impl Said {
    /// A condition under `bound` binders, of at most `large` steps.
    fn any(dice: &mut Dice, bound: usize, large: u64) -> Said {
        todo!()
    }

    /// It, as a design writes it under `bound` binders.
    fn shown(&self, bound: usize) -> String {
        todo!()
    }

    /// Whether it holds where the texts are `texts` of `all`, of which the set
    /// has those `held`.
    fn holds(&self, texts: &mut Vec<usize>, held: &[bool]) -> bool {
        todo!()
    }

    /// Whether it holds of every text and set: at each way the named texts
    /// are the same or not, with each set of them and of up to [`DEEP`] more,
    /// and as many texts in none.
    fn is_true(&self) -> bool {
        todo!()
    }
}

/// A number: one named, one bound, or one a term makes of the named.
#[derive(Clone, Copy)]
enum Number {
    Read(usize),
    Made(usize),
}

/// The numbers made of the named ones, as a design writes them: each has at
/// most the size of a few of its parts.
const MADE: [&str; 5] = [
    "(m + 1)",
    "length([m, n])",
    "(m - n)",
    "7",
    "(count x ∈ { m, n, 2 } · x > 1)",
];

/// The names of the numbers, in their order.
const NUMBERS: [&str; 2 + DEEP] = ["m", "n", "k", "j"];

impl Number {
    fn any(dice: &mut Dice, bound: usize) -> Number {
        todo!()
    }

    fn shown(self) -> &'static str {
        todo!()
    }

    fn value(self, each: &[i64]) -> i64 {
        todo!()
    }
}

/// A way to say that two numbers are the same.
#[derive(Clone, Copy)]
enum Way {
    Plain,
    /// By a function that compares them.
    Called,
    /// That one is among the others written.
    Among,
    /// As the one field of a record.
    Held,
    /// That one is in a range of the other alone.
    Ranged,
    /// That one is the key of a map of the other alone.
    Keyed,
}

/// What the ways to say it need.
const HELPERS: &str = "type wide = int where self ∈ -100 .. 100\n\
    record cell { n: int }\n\
    fn same(one: int, other: int) → bool = one = other\n\
    fn either_is(one: int, other: int) → bool = same(one, other) ∨ same(other, one)\n";

impl Way {
    fn any(dice: &mut Dice) -> Way {
        todo!()
    }

    fn says(self, one: &str, other: &str) -> String {
        todo!()
    }
}

/// A binder over every int, or over those from -100 to 100.
#[derive(Clone, Copy)]
struct Binds {
    is_every: bool,
    is_wide: bool,
}

/// A condition on numbers: that two are the same or not, joined by `∧` or
/// `∨`, under binders over many ints.
struct OfNumbers {
    /// Each binder, the outermost first.
    binders: Vec<Binds>,
    /// Whether its parts are joined by `∧`.
    both: bool,
    /// Each part: two numbers, whether they are the same, and how that is
    /// said.
    parts: Vec<(Number, Number, bool, Way)>,
}

impl OfNumbers {
    fn any(dice: &mut Dice) -> OfNumbers {
        todo!()
    }

    fn shown(&self) -> String {
        todo!()
    }

    /// Whether it holds where the numbers are `each`: a binder's number is
    /// one of those it may be compared with, or another.
    fn holds(&self, each: &mut Vec<i64>) -> bool {
        todo!()
    }

    /// Whether it holds of every two inputs from `-size` to `size`.
    fn is_true(&self, size: i64) -> bool {
        todo!()
    }

    /// Whether it holds of every two inputs: those to 8, and those by an end
    /// of the ints a binder may be over, have one of each that it tells apart.
    fn is_true_of_all(&self) -> bool {
        todo!()
    }
}

/// A rule to check.
struct Asked {
    inputs: &'static str,
    says: String,
    /// Whether it holds of every input from size 0 to this one, for each size
    /// to 8.
    is_true: [bool; 9],
    /// Whether it holds of every input.
    is_true_of_all: bool,
}

/// Checks `rules` with `work` for each, and gives how many were said to hold
/// up to a size.
fn check(std: &Std, rules: &[Asked], work: u64) -> usize {
    todo!()
}

/// Asks the rules `any` makes with little work, so more is left to the small
/// values, and with more: some are said to hold up to a size.
fn are_right(any: impl Fn(&mut Dice, usize) -> Asked) {
    todo!()
}

#[test]
fn what_is_said_of_every_text_is_right() {
    todo!()
}

#[test]
fn what_is_said_of_every_int_beside_those_a_term_makes_is_right() {
    todo!()
}
