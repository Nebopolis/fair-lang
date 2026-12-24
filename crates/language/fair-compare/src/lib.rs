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
    // What else a question asks is not that its claim holds of all values.
    if !matches!(question.asks.as_str(), "always" | "stated" | "kept") {
        return Answer::Open;
    }
    let by_name: BTreeMap<&str, &Fact> = (design.facts.iter())
        .map(|shared| (shared.name.as_str(), &shared.fact))
        .collect();
    let shared = (question.shares.iter()).filter_map(|name| by_name.get(name.as_str()).copied());
    // One of any sorts is not read.
    let given = (question.given.iter().chain(shared)).filter(|fact| fact.sorts.is_empty());
    let given: Vec<&Fact> = given.collect();
    let (found, used) = search(design, question, &given, steps);
    match found {
        Found::Candidate => Answer::Open,
        Found::Spent => Answer::Spent,
        Found::Nothing => {
            // The facts it seems to rest on have to show it alone.
            let is_all = used.len() == given.len();
            let is_shown = is_all || search(design, question, &used, steps).0 == Found::Nothing;
            let from = if is_shown { used } else { given };
            Answer::Holds(from.into_iter().map(|fact| fact.from.clone()).collect())
        }
    }
}

/// What a search for values that meet the facts `given` and fail the claim of
/// `question` comes to, and which of them it read.
fn search<'q>(
    design: &'q Questions,
    question: &'q Question,
    given: &[&'q Fact],
    steps: usize,
) -> (Found, Vec<&'q Fact>) {
    let mut reader = Reader::new(design, &question.functions, steps);
    let none = SortNames::new();
    let values: Vec<_> = (question.values.iter())
        .map(|value| {
            let sort = reader.values.read_sort(&value.sort, &none);
            let any = reader.any(sort);
            reader.members.meet(sort, any);
            (value.name.as_str(), any)
        })
        .collect();
    let names = Names::of(none, values);
    let mut asked = Vec::new();
    for fact in given {
        if reader.steps() > steps {
            return (Found::Spent, Vec::new());
        }
        let holds = reader.holds(&fact.holds, &names);
        reader.truths.ask(vec![holds]);
        asked.push((*fact, holds));
    }
    let claim = reader.holds(&question.claim, &names);
    reader.truths.ask(vec![!claim]);
    let found = reader.search(steps);
    let used = asked.iter().filter(|(_, holds)| reader.was_read(*holds));
    let used = used.map(|(fact, _)| *fact).collect();
    // No candidate is left of one that a part not read may have allowed.
    if reader.unread && found == Found::Nothing {
        return (Found::Candidate, used);
    }
    (found, used)
}
