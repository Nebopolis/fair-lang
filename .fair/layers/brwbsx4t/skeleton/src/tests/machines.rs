//! The step model of a machine, and what the machines check finds in it.

use super::{Decided, Decision, Design, Goal, ModelCheck, Outcome, Read as _, decided_of, find};
use fair_base::DeclaredCode;
use fair_deliver::DeliveredDesign;
use fair_prove::{Disjoint, Holds, PairCovered, Reached};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::MachineRef;

type Modelled = fair_sema::model::Modelled;

/// What `look` finds in `text` as the one file of a design, modelled and
/// checked.
fn design<T>(
    text: &str,
    look: impl for<'m> FnOnce(&'m Modelled, &ModelCheck<'m, DeliveredDesign>) -> T,
) -> T {
    todo!()
}

/// The machines check's findings on `text` as the one file of a design,
/// and whether each machine has a model.
fn machines(text: &str) -> (Vec<&'static DeclaredCode>, Vec<bool>) {
    todo!()
}

/// The goal that `state` of `machine` is reached.
fn reaches<'m>(machine: MachineRef<'m>, state: Declared<'m, kind::Variant>) -> Goal<'m> {
    todo!()
}

#[test]
fn an_event_type_with_a_condition_on_a_field_does_not_handle_the_whole_variant() {
    todo!()
}

const STATES: &str = "enum state = idle | busy\nenum event = go | stop\n\
    record task { state: state }\n";

/// A component the outside delivers every event to, for a machine `of srv`.
const DELIVERED: &str = "use std.observed\ncomponent user\n  via observed.outside\n\
    component srv\nflow user → srv { go, stop }\n";

#[test]
fn events_of_no_finite_sort_are_a_diagnostic_and_no_model_with_a_row() {
    todo!()
}

#[test]
fn a_pair_no_transition_takes_is_one_finding_at_the_machine() {
    todo!()
}

#[test]
fn otherwise_stay_answers_an_event_and_otherwise_refuse_does_not() {
    todo!()
}

#[test]
fn two_guards_that_overlap_break_disjoint_with_the_values_that_take_both() {
    todo!()
}

#[test]
fn a_state_reached_only_through_a_guard_that_never_holds_is_unreachable() {
    todo!()
}

#[test]
fn a_choice_state_is_reachable_when_one_of_its_values_is() {
    todo!()
}

#[test]
fn a_cycle_through_a_state_outside_a_machines_sort_terminates_with_a_verdict() {
    todo!()
}

#[test]
fn pair_covered_goals_follow_declaration_order_for_states_and_events() {
    todo!()
}

#[test]
fn machine_without_on_serves_ops_with_nondet_or_and_gives_checked_by_op_rules() {
    todo!()
}

#[test]
fn machine_gives_violation_breaks_op_rule() {
    todo!()
}
