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
        let mut proposed = Vec::new();
        for declared in model.declared::<kind::Machine>() {
            let Some(Ok(machine)) = declared.model() else {
                continue;
            };
            for step in machine.steps() {
                let Ok(StepGuard::Case(case)) = step.step_guard() else {
                    continue;
                };
                let left = step.sets_left().is_ok_and(|sets| {
                    let sets: Vec<_> = sets.collect();
                    let unnamed = |state| !sets.iter().any(|set| set.contains(state));
                    !sets.iter().any(States::chooses) && machine.states().any(unnamed)
                });
                let mut each = Vec::new();
                for holds in case.holds() {
                    conjuncts(holds, &mut each);
                }
                for (at, bound) in each.iter().enumerate() {
                    if !matches!(bound.form(), Form::Op(Operation::Order(..))) {
                        continue;
                    }
                    let mut when = each.clone();
                    when.remove(at);
                    let alone = Limit {
                        step,
                        bound: *bound,
                        when: Vec::new(),
                        left: false,
                        stated: when.is_empty() && !left,
                    };
                    if !when.is_empty() || left {
                        proposed.push(Limit {
                            when,
                            left,
                            stated: true,
                            ..alone.clone()
                        });
                    }
                    proposed.push(alone);
                }
            }
        }
        proposed
    }

    /// The case whose guard states it.
    #[must_use]
    pub const fn step(&self) -> StepRef<'m> {
        self.step
    }

    /// The conditions it holds under.
    pub(crate) fn when(&self) -> &[TermRef<'m>] {
        &self.when
    }

    /// Whether it holds only in the states its step leaves.
    pub(crate) const fn left(&self) -> bool {
        self.left
    }

    /// Whether it is the limit its case states for the states the case
    /// applies in, and not a guess that the case's limit holds in every
    /// state where the case applies in fewer.
    #[must_use]
    pub const fn stated(&self) -> bool {
        self.stated
    }

    /// Whether its guard's comparison is `≤` or `≥`, so a step it allows
    /// reaches one past its most.
    pub(crate) fn inclusive(&self) -> bool {
        matches!(
            self.bound.form(),
            Form::Op(Operation::Order(Ordered::AtMost | Ordered::AtLeast, ..))
        )
    }

    /// Its comparison held at most: `≤` where the guard's is `<` or `≤`,
    /// `≥` where it is `>` or `≥`, with its two sides as written.
    pub(crate) fn bound(&self) -> Option<(TermRef<'m>, Ordered, [TermRef<'m>; 2])> {
        let Form::Op(Operation::Order(op, _, sides)) = self.bound.form() else {
            return None;
        };
        let at_most = match op {
            Ordered::Less | Ordered::AtMost => Ordered::AtMost,
            Ordered::Greater | Ordered::AtLeast => Ordered::AtLeast,
        };
        Some((self.bound, at_most, sides))
    }
}

/// Each conjunct of `term`, through its `∧`s, onto `each`.
fn conjuncts<'m>(term: TermRef<'m>, each: &mut Vec<TermRef<'m>>) {
    if let Form::Op(Operation::Logic(Logic::And, [left, right])) = term.form() {
        conjuncts(left, each);
        conjuncts(right, each);
    } else {
        each.push(term);
    }
}
