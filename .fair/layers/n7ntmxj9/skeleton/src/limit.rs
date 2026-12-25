//! Limits a machine's guards keep: where a case is taken only while a
//! count is below a most, the count may stay at most the most, in the
//! states the case's step leaves and under the case's other conditions,
//! or in every state. A limit is a guess until a check shows each step of
//! every machine keeps it.

use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{States, StepGuard, StepRef};
use fair_terms::{Form, Logic, Operation, Ordered, TermRef};

/// A limit a case's guard states: its comparison `bound`, held at most
/// where it is below, where each of `when` holds and, where `left`, in the
/// states its step leaves.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Limit<'m> {
    step: StepRef<'m>,
    bound: TermRef<'m>,
    when: Vec<TermRef<'m>>,
    left: bool,
    /// Whether it is the limit its case states for the states the case
    /// applies in: in the states its step leaves, under the case's other
    /// conditions, or in every state where the case has neither.
    stated: bool,
}

impl<'m> Limit<'m> {
    /// Each limit the guards of `model`'s machines state: for each
    /// comparison a case's guard makes, the limit in the states its step
    /// leaves, where those are some but not all and no const chooses
    /// them, and under the guard's other conditions, where it has any;
    /// and the limit in every state.
    #[must_use]
    pub fn proposed(model: &'m Modelled) -> Vec<Limit<'m>> {
        todo!()
    }

    /// The case whose guard states it.
    #[must_use]
    pub const fn step(&self) -> StepRef<'m> {
        todo!()
    }

    /// The conditions it holds under.
    pub(crate) fn when(&self) -> &[TermRef<'m>] {
        todo!()
    }

    /// Whether it holds only in the states its step leaves.
    pub(crate) const fn left(&self) -> bool {
        todo!()
    }

    /// Whether it is the limit its case states for the states the case
    /// applies in, and not a guess that the case's limit holds in every
    /// state where the case applies in fewer.
    #[must_use]
    pub const fn stated(&self) -> bool {
        todo!()
    }

    /// Whether its guard's comparison is `≤` or `≥`, so a step it allows
    /// reaches one past its most.
    pub(crate) fn inclusive(&self) -> bool {
        todo!()
    }

    /// Its comparison held at most: `≤` where the guard's is `<` or `≤`,
    /// `≥` where it is `>` or `≥`, with its two sides as written.
    pub(crate) fn bound(&self) -> Option<(TermRef<'m>, Ordered, [TermRef<'m>; 2])> {
        todo!()
    }
}

/// Each conjunct of `term`, through its `∧`s, onto `each`.
fn conjuncts<'m>(term: TermRef<'m>, each: &mut Vec<TermRef<'m>>) {
    todo!()
}
