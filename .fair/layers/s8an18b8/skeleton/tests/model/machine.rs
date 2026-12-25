//! Machine state ordering and component placement.

use crate::common::design as read;
use fair_names::symbols::ComponentId;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::State;
use fair_sema::model::machine::Event;
use fair_sema::model::place::Reach;

#[test]
fn out_of_order_subset_orders_finite_sort_values_and_state_nth_by_variant_id() {
    todo!()
}

#[test]
fn three_state_machine_enumerates_states_in_sort_order_at_each_index() {
    todo!()
}

#[test]
fn machine_component_agrees_between_home_and_call_graph() {
    todo!()
}

#[test]
fn a_staying_step_that_writes_nothing_reads_guard_places_and_writes_none() {
    todo!()
}

/// How many blocking reads and op crossings the op-serving step of a design makes.
fn served_step_makes(rule: &str) -> (usize, usize) {
    todo!()
}

#[test]
fn a_call_a_rule_only_reads_is_not_one_its_serving_step_makes() {
    todo!()
}

/// What each blocking effect a step of the design waits on is reached through, per `do` list.
fn blocks_through(does: &str) -> Vec<(Option<String>, u32)> {
    todo!()
}

#[test]
fn a_blocking_effect_names_the_effect_the_step_calls_and_each_call_waits() {
    todo!()
}

#[test]
fn a_call_in_a_transitions_guard_is_read_and_one_it_does_is_made() {
    todo!()
}

#[test]
fn a_call_in_a_do_calls_argument_is_read_and_the_do_call_is_made() {
    todo!()
}

#[test]
fn an_op_call_in_an_effect_a_step_calls_twice_is_made_twice() {
    todo!()
}

#[test]
fn step_failure_includes_on_events_error() {
    todo!()
}

#[test]
fn finite_context_tracks_var_backed_machine_effect_updates_and_true_and_true() {
    todo!()
}
