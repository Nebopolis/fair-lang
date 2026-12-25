//! What the solver decides of a refinement that evaluation leaves open:
//! a proof, a break whose values evaluation confirms, and a form it has no
//! theory for, each as the prover says it.

use super::{Decided, Decision, Design, Outcome, Read, find};
use crate::codes::ModelCode;
use fair_interp::eval::Eval;
use fair_lang_base::Rational;
use fair_sema::model::declared::kind;
use fair_sema::model::value::ModelValue;

/// What was decided of each row of the ledger the checks
/// write for `design`, the one file of a design.
fn verdicts(design: &Design) -> Vec<Decided<'_>> {
    todo!()
}

#[test]
fn the_solver_proves_a_refinement_from_a_fact_it_names() {
    todo!()
}

#[test]
fn the_solver_breaks_a_refinement_with_values_evaluation_confirms() {
    todo!()
}

/// Checks that every non-model goal of `design` holds, returning them.
fn proved(design: &Design) -> Vec<Decided<'_>> {
    todo!()
}

#[test]
fn a_proof_names_the_law_it_used() {
    todo!()
}

#[test]
fn a_goal_over_paths_is_proved_with_a_path_law() {
    todo!()
}

#[test]
fn the_collections_theory_decides_a_set_goal() {
    todo!()
}

#[test]
fn a_match_is_decided_by_its_cases() {
    todo!()
}

#[test]
fn a_map_taken_whole_is_decided() {
    todo!()
}

/// What was decided of the one goal the checks ask of `design`.
fn one_verdict(design: &Design) -> Decided<'_> {
    todo!()
}

#[test]
fn a_break_through_a_callee_the_solver_cannot_read_is_undecided() {
    todo!()
}

#[test]
fn a_const_out_of_range_is_undecided() {
    todo!()
}

#[test]
fn a_case_under_a_guard_that_stops_does_not_break_what_its_value_is_asked() {
    todo!()
}

#[test]
fn a_case_under_a_guard_stated_false_does_not_break_what_its_value_is_asked() {
    todo!()
}

/// What is decided of the one goal `guard` leaves, with `before` declared.
fn under_guard(before: &str, guard: &str, value: &str) -> Vec<Decision> {
    todo!()
}

#[test]
fn a_case_under_a_guard_that_may_hold_breaks_what_its_value_is_asked() {
    todo!()
}

#[test]
fn a_case_under_a_guard_of_no_body_is_undecided() {
    todo!()
}

#[test]
fn a_goal_under_a_binder_assumes_its_member_is_in_its_domain() {
    todo!()
}

#[test]
fn lowered_is_inequality_non_membership_and_type_membership_hold_on_open_operands() {
    todo!()
}
