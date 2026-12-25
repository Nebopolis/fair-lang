//! What a goal of a machine's reach claims, as one question of the consts
//! that choose among its states: the reach written out, step by step, over
//! its recorded cases.

use fair_core::question::{AtState, Case, Machine, Question, Term};

/// Whether the guard of a case can hold.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Can {
    /// It cannot.
    Never,
    /// It is not known.
    Maybe,
    /// It can.
    Holds,
}

/// What a goal asks of a state of a machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reach {
    /// That the initial state reaches it.
    Reached,
    /// That a case leaves it, for another state or out of the machine,
    /// wherever the initial state reaches it.
    Left,
}

/// A machine with, for each case, whether its guard can hold.
pub(super) struct Followed<'q> {
    pub(super) machine: &'q Machine,
    pub(super) can: Vec<Can>,
}

fn truth(v: bool) -> Term {
    todo!()
}

fn op(op: &str, args: Vec<Term>) -> Term {
    todo!()
}

/// That both hold.
fn both(a: Term, b: Term) -> Term {
    todo!()
}

/// That one of `each` holds.
fn any(each: impl IntoIterator<Item = Term>) -> Term {
    todo!()
}

/// Whether `term`, made here, reads the name `of`.
fn reads(term: &Term, of: &str) -> bool {
    todo!()
}

/// That `state` is one of `among`, whose consts take the states they name.
fn is_in(among: &[AtState], state: &str) -> Term {
    todo!()
}

impl Followed<'_> {
    /// Each case whose guard is at least as sure as `sure`.
    fn cases(&self, sure: Can) -> impl Iterator<Item = &Case> {
        todo!()
    }

    /// Each state the machine names.
    fn states(&self) -> Vec<&str> {
        todo!()
    }

    /// `read` of whether the initial state reaches `state` over the cases at
    /// least as sure as `sure`: each state's reach in one more case is a name
    /// for the next, where it is no known truth.
    fn reached(&self, state: &str, sure: Can, read: impl FnOnce(Term) -> Term) -> Term {
        todo!()
    }

    /// That a case at least as sure as `sure` leaves `state` for another, or
    /// out of the machine.
    fn left(&self, state: &str, sure: Can) -> Term {
        todo!()
    }

    /// What `asked` claims of `state` with the cases that may be taken on
    /// the side that makes it hold least, where `strict`, or else on the side
    /// that makes it hold most: it holds where the first always does, and
    /// breaks where the second may not.
    pub(super) fn claims(&self, asked: Reach, state: &str, strict: bool) -> Question {
        todo!()
    }
}

/// Adds to `all` each of `more` it lacks.
fn add<T: Clone + PartialEq>(all: &mut Vec<T>, more: &[T]) {
    todo!()
}

#[cfg(test)]
mod tests {
    use fair_core::question::{AtState, Case, Machine, Term};

    use super::{Can, Followed, Reach, truth};

    fn at(states: &[&str]) -> Vec<AtState> {
        todo!()
    }

    fn case(from: &[&str], to: &[&str]) -> Case {
        todo!()
    }

    /// What is shown of a claim, and what is denied: none where neither.
    fn settled(followed: &Followed<'_>, asked: Reach, state: &str) -> Option<bool> {
        todo!()
    }

    #[test]
    fn a_state_is_reached_and_left_by_the_cases_whose_guards_can_hold() {
        todo!()
    }

    #[test]
    fn a_reach_that_rests_on_a_const_is_a_claim_of_the_const() {
        todo!()
    }
}
