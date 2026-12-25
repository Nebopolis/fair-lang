//! The progress check, which decides a rule over a run from the steps of
//! the machines:
//! - `when O then ◇≤ d · P` over one machine's states holds when every
//!   path from the states the occasion leaves the machine in reaches a
//!   state where P holds, each state on the way leaves by a transition on
//!   its own timer's event or the reply it waits for, and what the slowest
//!   path waits, in its states and in the calls its steps make, adds to no
//!   more than d (the timeline module composes the waits);
//! - every call of an op that a step of a machine takes answers within the
//!   op's `clock.limit`, composed the same way;
//! - `when P then once Q` over one machine's states holds when no path
//!   from the initial state reaches a state where P holds without passing
//!   a state where Q holds;
//! - `◇ (R.c = v)`, where `R.c` is a var of the component R and v a var
//!   that holds records E, holds when a flow `via latest` carries E to R,
//!   and every step that changes what v holds sends an E.

use std::collections::{BTreeMap, BTreeSet};

use fair_interp::eval::Eval;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{Branded, MachineRef, Own, Per, State, StepRef};
use fair_sema::model::machine::Asked;
use fair_sema::term::Contract;
use fair_terms::{RunClaim, TermRef};

use crate::lower::{Concluding, NoTerm, Taken};
use crate::prover::Prover;
use crate::timeline::{Cut, Held, Walk};
use crate::verdict::{Blocker, Concluded, Overrun, Stall, StallAt, StallsOmitted, Witness};

/// The most stalling states one progress finding lists before stating how many it left out.
const MOST_STALLS: usize = 16;

/// A value kept for each state of a machine.
type PerState<'m, 'b, V> = Per<'m, 'b, State<'m>, V>;

/// Starts collected for a bounded progress rule, with any undecided guard/condition error.
struct CollectedStarts<'m> {
    starts: Vec<(State<'m>, StepRef<'m>)>,
    undecided: Option<NoTerm<'m>>,
}

/// What the progress check reads besides the rule.
pub(crate) struct Runs<'p, 'm> {
    pub(crate) prover: &'p Prover<'m>,
}

impl<'m> Runs<'_, 'm> {
    /// The verdict on the rule `rule`, opened as `contract`, over a run,
    /// where it is one of the forms the check reads.
    pub(crate) fn decide(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
    ) -> Option<Concluding<'m>> {
        todo!()
    }

    /// Whether every call of `op` that a step of a machine takes answers within the least `clock.limit` in effect on the op: the waits of the calls each such step makes, composed as for a bounded run. An op with a limit that no step takes holds: the limit is a bound no step can break. An op with no limit has no bound to prove.
    pub(crate) fn answers(&self, op: Declared<'m, kind::Op>) -> Concluding<'m> {
        todo!()
    }

    /// The machine a rule stands under.
    fn machine(rule: Declared<'m, kind::Rule>) -> Option<MachineRef<'m>> {
        todo!()
    }

    /// Collects the `(state, step)` starts for a bounded progress rule, along with
    /// the first undecided guard/condition error encountered while filtering steps.
    fn collect_starts<'b>(
        &self,
        m: Branded<'m, 'b>,
        contract: &Contract<'m>,
    ) -> Result<CollectedStarts<'m>, NoTerm<'m>> {
        todo!()
    }

    /// `◇≤ d · P`, from the states the steps on the occasion's events leave
    /// the machine in, of the steps taken where the condition holds.
    fn bounded(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
        (bound, target): (TermRef<'m>, TermRef<'m>),
    ) -> Option<Concluding<'m>> {
        todo!()
    }

    /// `when P then once Q`: a search from the initial state that never
    /// enters a state where Q holds finds no state where P holds. It goes on
    /// by each step that can be taken, and a state it finds only by a step
    /// whose guard is not decided leaves the rule undecided.
    fn once(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
        target: TermRef<'m>,
    ) -> Option<Concluding<'m>> {
        todo!()
    }

    /// `◇ (R.c = v)`.
    fn catches_up(&self, target: TermRef<'m>) -> Option<Concluding<'m>> {
        todo!()
    }
}

/// Builds the witness for a breaking bounded-progress rule from the collected
/// stalls, capping the listing at [`MOST_STALLS`].
fn stalls_witness<'m>(
    stalls: BTreeMap<StallAt<'m>, Stall<'m>>,
    budget_hit: bool,
    unchecked: usize,
) -> Option<Witness<'m>> {
    todo!()
}

/// The states `P` names: `state ∈ S` or `state = v`, where `state` reads
/// the machine's state and the other side computes.
///
/// Returns `Ok(None)` when `target` is not of that syntactic form or fails to
/// evaluate to a known value; returns `Err(Fault::Misformed)` when evaluation
/// produced a value ruled out by the machine's state enum type.
fn targets<'m, 'b>(
    m: Branded<'m, 'b>,
    target: TermRef<'m>,
    eval: &mut Eval<'m>,
) -> Result<Option<PerState<'m, 'b, bool>>, crate::lower::Fault> {
    todo!()
}

/// The steps on one of the occasion's events.
///
/// # Errors
/// The occasion matches an event's fields with a pattern: the steps a run
/// takes on it are not read without the fields.
fn steps_on<'m, 'b>(
    m: Branded<'m, 'b>,
    rule: &Contract<'m>,
) -> Result<Vec<Own<'b, StepRef<'m>>>, NoTerm<'m>> {
    todo!()
}
