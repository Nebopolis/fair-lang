//! Shows that what a question claims holds for values of any size, by
//! comparing them alone.
//!
//! It looks for a candidate against the claim. A text or a name is only ever
//! compared with others, a number read by how far it is from another, a set
//! or a map by the members and keys that come up, and a function with no
//! body by its calls. Anything else may be any value, which only lets more
//! candidates stand. So where none is left, the claim holds for every size.
//! Where one is left it may be no counterexample, and nothing is said.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod candidate;
mod collections;
mod equal;
mod facts;
mod leaves;
mod numbers;
mod read;
mod search;
mod truths;
mod values;

use std::collections::{BTreeMap, BTreeSet};

use fair_core::question::{Fact, Question, Questions};

use crate::read::{Names, Reader};
use crate::search::Found;
use crate::values::SortNames;

/// What a reading says of a question.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    /// Its claim holds of all values, by where each fact it was read from
    /// comes from.
    Holds(BTreeSet<String>),
    /// Values may be left that fail the claim.
    Open,
    /// It took more steps than it may.
    Spent,
}

/// Reads `question`, one of `design`, in at most `steps` steps, which are
/// the same on every machine.
#[must_use]
pub fn read(design: &Questions, question: &Question, steps: usize) -> Answer {
    todo!()
}

/// What a search for values that meet the facts `given` and fail the claim of
/// `question` comes to, and which of them it read.
fn search<'q>(
    design: &'q Questions,
    question: &'q Question,
    given: &[&'q Fact],
    steps: usize,
) -> (Found, Vec<&'q Fact>) {
    todo!()
}
