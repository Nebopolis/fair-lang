//! Designs that are wrong, each of which the check finds, and beside each the
//! design nearest to it that is right.

use super::{Design, Outcome, find};
use fair_base::Plainly;
use fair_sema::model::declared::kind;

/// Each finding of the design `text` of the severity error or a warning, by
/// its code, with its words.
fn found(text: &str) -> Vec<(String, String)> {
    todo!()
}

/// How many findings of `text` say that a step breaks `named`.
#[track_caller]
fn breaks(text: &str, named: &str, times: usize) {
    todo!()
}

/// A machine whose step on `drop` goes to `to` and calls `spoil`, held to the
/// folder's rule `small`.
fn dropping(to: &str, more: &str) -> String {
    todo!()
}

#[test]
fn a_step_that_exits_or_refuses_is_held_to_the_rules_over_what_it_writes() {
    todo!()
}

#[test]
fn a_step_that_refuses_keeps_its_instance_and_one_that_exits_leaves_none() {
    todo!()
}

/// A machine that saves and then sends, with `rules`.
fn saving(rules: &str) -> String {
    todo!()
}

#[test]
fn a_rule_on_a_crash_or_a_restart_is_asked_wherever_it_stands() {
    todo!()
}

/// A writer that saves before it sends, whose copy a reader keeps, with `rules`.
fn copied(does: &str, rules: &str) -> String {
    todo!()
}

#[test]
fn a_crash_before_a_send_leaves_the_copy_behind() {
    todo!()
}

/// A machine whose step calls an effect with the rules `rules` that writes
/// `m`, a number above 0.
fn put(rules: &str) -> String {
    todo!()
}

#[test]
fn a_write_that_breaks_its_type_under_a_condition_is_found() {
    todo!()
}

#[test]
fn a_write_that_a_definition_alone_rules_out_of_its_type_is_found() {
    todo!()
}

#[test]
fn a_write_no_rule_gives_under_a_condition_keeps_its_type() {
    todo!()
}

#[test]
fn a_run_goes_by_no_step_that_can_never_be_taken() {
    todo!()
}

#[test]
fn a_law_a_callee_rests_on_is_named_by_its_callers_proof() {
    todo!()
}
