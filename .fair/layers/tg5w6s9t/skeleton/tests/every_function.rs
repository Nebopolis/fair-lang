//! Rules over functions with no body, made at random and checked against every
//! function there is. Each group states something of two functions over three
//! values, by their contracts and by rules outside them, and asks a rule of a
//! function that calls them. A rule said to hold does under each pair of
//! functions that meets all that is stated, one said to break breaks under one
//! of them, and a stated rule said to fit leaves one.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroU64;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// How many values the type of each group has.
const VALUES: usize = 3;

/// How many sets of rules are drawn. A run of a hundred takes an hour.
const SEEDS: u64 = 1;

/// What a function gives at each value.
type Gives = [usize; VALUES];

/// Numbers that follow one another by a fixed rule.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        todo!()
    }
}

/// The type of a group's values, and how a design writes it.
#[derive(Clone, Copy)]
enum Kind {
    /// An enum of three.
    Hue,
    /// The ints from 0 to 2.
    Few,
}

impl Kind {
    fn name(self) -> &'static str {
        todo!()
    }

    fn value(self, nth: usize) -> &'static str {
        todo!()
    }
}

/// A value: a variable, one written, what a function gives, or what the
/// function under which it is stated gives.
enum Term {
    Read(usize),
    Written(usize),
    Call(usize, Box<Term>),
    Given,
}

/// How two values compare.
#[derive(Clone, Copy)]
enum Compared {
    Same,
    Other,
    Less,
}

/// A condition on values.
enum Said {
    Compares(Term, Compared, Term),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
    Follows(Box<Said>, Box<Said>),
}

/// What a condition may read, and how it is written.
#[derive(Clone, Copy)]
struct Names {
    kind: Kind,
    /// The number of the group, which its functions' names have.
    group: usize,
    /// How many variables it has.
    vars: usize,
    /// What a contract calls the value given, where it is one.
    given: Option<&'static str>,
    /// Which of the two functions it may call.
    calls: [bool; 2],
}

impl Term {
    fn any(dice: &mut Dice, names: Names, deep: usize) -> Term {
        todo!()
    }

    fn shown(&self, names: Names) -> String {
        todo!()
    }

    /// Whether it reads each function, and the value given last.
    fn reads(&self) -> [bool; 3] {
        todo!()
    }

    fn value(&self, vars: &[usize], given: usize, functions: &[Gives; 2]) -> usize {
        todo!()
    }
}

impl Said {
    /// A condition of at most `large` steps.
    fn any(dice: &mut Dice, names: Names, large: usize) -> Said {
        todo!()
    }

    fn shown(&self, names: Names) -> String {
        todo!()
    }

    /// Whether it reads each function, and the value given last.
    fn reads(&self) -> [bool; 3] {
        todo!()
    }

    /// One that reads something of `of`, made as [`Said::any`] does.
    fn reading(dice: &mut Dice, names: Names, large: usize, of: &[usize]) -> Said {
        todo!()
    }

    fn holds(&self, vars: &[usize], given: usize, functions: &[Gives; 2]) -> bool {
        todo!()
    }

    /// Whether it holds at every two values.
    fn holds_at_each(&self, functions: &[Gives; 2]) -> bool {
        todo!()
    }
}

/// How a contract is written.
#[derive(Clone, Copy)]
enum Contract {
    /// In the type of what it gives.
    Typed,
    /// In a rule under the function.
    Ruled,
}

/// A group: what is stated of two functions, and a rule that rests on it.
struct Group {
    names: Names,
    contracts: [Option<(Contract, Said)>; 2],
    /// Each rule outside them, and whether it is assumed.
    stated: Vec<(Said, bool)>,
    asked: Said,
}

impl Group {
    /// One whose contracts some two of `every` functions meet.
    fn any(dice: &mut Dice, group: usize, every: &[[Gives; 2]]) -> Group {
        todo!()
    }

    fn made(dice: &mut Dice, group: usize) -> Group {
        todo!()
    }

    /// Writes it after `text`, and gives the 1-based line of each stated rule,
    /// then of the one asked.
    fn write(&self, text: &mut String) -> Vec<usize> {
        todo!()
    }

    /// Which functions what is stated of one that `said` reads rests on.
    fn linked(&self, said: &Said) -> [bool; 2] {
        todo!()
    }

    /// Whether `functions` meet each contract of one `of` them, and each rule
    /// outside them that reads one of those, but the one at `but`.
    fn meets(&self, functions: &[Gives; 2], of: [bool; 2], but: Option<usize>) -> bool {
        todo!()
    }
}

/// Every two functions.
fn every_two() -> Vec<[Gives; 2]> {
    todo!()
}

/// How often each kind of rule had each answer.
type Tally = BTreeMap<(&'static str, String), usize>;

/// Checks `groups` with `work` for each goal, and counts the answers.
fn check(std: &Std, every: &[[Gives; 2]], groups: &[Group], work: u64, tally: &mut Tally) {
    todo!()
}

#[test]
fn what_is_said_of_functions_with_no_body_is_right() {
    todo!()
}
