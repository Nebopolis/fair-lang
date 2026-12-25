//! Coverage for C6 and C6b paths: misnamed states, three-valued joins, lazy
//! match arms, goal order, doer-ruled op definitions, doer-ordered frame and
//! primed-place checks, and clean `breaks_kept` / `Disjoint` decisions.

use super::{Decision, Design, Goal, Outcome, decided_of, find};
use crate::codes::{OpenCode, ShapesCode, StepsCode};
use fair_base::Plainly;
use fair_prove::{Disjoint, ForInputs};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::StepRef;
use fair_types::codes::TypesCode;

#[test]
fn misnamed_states_report_shape_and_drop_from_overlaps() {
    todo!()
}

#[test]
fn misnamed_states_drop_from_otherwise_and_cross_machine_steps() {
    todo!()
}

/// Each finding on `text` as `(code, declaration name on its line)`.
fn found_at(text: &str) -> Vec<(&'static fair_base::DeclaredCode, String)> {
    todo!()
}

#[test]
fn join_with_failing_side_fails_when_unsettled_and_settles_when_other_side_decides() {
    todo!()
}

#[test]
fn a_later_arm_that_errs_is_unread_after_a_known_true_arm() {
    todo!()
}

#[test]
fn function_goals_are_asked_laws_first_then_function_rules_then_op_definitions() {
    todo!()
}

#[test]
fn ask_definition_asks_a_definition_that_has_only_a_doers_rules() {
    todo!()
}

#[test]
fn frames_and_primed_places_checks_emit_findings_ordered_by_doer() {
    todo!()
}

#[test]
fn breaks_kept_and_disjoint_do_not_fire_removed_defensive_faults() {
    todo!()
}

#[test]
fn callee_writing_above_doer_frame_errors_while_below_is_clean() {
    todo!()
}

#[test]
fn exists_over_int_range_frames_check_and_prover_agree() {
    todo!()
}

#[test]
fn destructured_pattern_payloads_passed_to_callees_do_not_fault() {
    todo!()
}

#[test]
fn multi_parameter_ops_work_across_provisions_rules_writes_and_machines() {
    todo!()
}

#[test]
fn multi_parameter_op_validation_rejects_unnamed_duplicates_and_bad_arity() {
    todo!()
}

#[test]
fn empty_interface_reports_open_silent() {
    todo!()
}

#[test]
fn unconstrained_free_fn_reports_open_silent() {
    todo!()
}

#[test]
fn tautology_rules_and_reflexive_eq_are_flagged_and_do_not_silence_effects() {
    todo!()
}

#[test]
fn internal_open_record_reports_shapes_open_record() {
    todo!()
}

#[test]
fn unused_hole_reports_shapes_unused_hole() {
    todo!()
}

#[test]
fn degenerate_fn_reports_shapes_degenerate_fn() {
    todo!()
}

#[test]
fn prose_comments_outside_header_report_shapes_prose_comment_error() {
    todo!()
}
