//! What the evaluator computes for a term, whether a refinement holds of
//! a value, and what the checks find where one breaks.

use std::collections::BTreeSet;

use crate::common::{ModelDesign, design as read};
use fair_interp::eval::{Eval, Met};
use fair_names::layout::LaidOut;
use fair_sema::model::declared::kind;
use fair_syntax::NodeRef;
use fair_value::{Culprit, EvalValue, Evaluated, NoValue, Partial};

/// Loads `text` as the one file of a design, and gives `with` the
/// evaluator over it and the design.
fn design<T>(text: &str, with: impl FnOnce(&ModelDesign) -> T) -> T {
    todo!()
}

/// The value of the const `name`.
fn value_of(design: &ModelDesign, name: &str) -> Evaluated {
    todo!()
}

/// The value of the const `name`, a goal of the session `eval`.
fn value_in<'d>(eval: &mut Eval<'d>, design: &'d ModelDesign, name: &str) -> Evaluated {
    todo!()
}

/// Whether each obligation of the declaration `name` holds, in order.
fn mets<'d>(design: &'d ModelDesign, name: &str) -> Vec<Met<'d>> {
    todo!()
}

/// Whether the one obligation of the declaration `name` holds.
fn met<'d>(design: &'d ModelDesign, name: &str) -> Met<'d> {
    todo!()
}

#[test]
fn arithmetic_that_leaves_the_range_has_no_value_and_says_so() {
    todo!()
}

#[test]
fn a_field_taken_through_a_spread_is_of_the_type_the_spread_gives() {
    todo!()
}

#[test]
fn each_goal_of_one_session_reads_within_a_whole_goals_work() {
    todo!()
}

#[test]
fn a_binder_over_a_range_of_ratios_is_not_listed_as_ints() {
    todo!()
}

#[test]
fn a_template_with_a_hole_stays_with_the_field_that_holds_it() {
    todo!()
}

#[test]
fn a_template_is_a_value_in_a_list_a_call_and_an_equality() {
    todo!()
}

#[test]
fn a_record_equals_its_upcast_at_the_shared_fields() {
    todo!()
}

#[test]
fn a_refinement_holds_fails_or_does_not_compute_with_its_reason() {
    todo!()
}

#[test]
fn a_fact_fixes_a_local_and_a_contradicted_fact_makes_its_value_vacuous() {
    todo!()
}

#[test]
fn a_conjunct_that_is_false_settles_a_refinement_a_local_leaves_unbound() {
    todo!()
}

fn shown_value(design: &ModelDesign, name: &str) -> String {
    todo!()
}

#[test]
fn an_is_test_leaves_its_bound_local_in_scope_for_later_conjuncts() {
    todo!()
}

#[test]
fn a_takes_fact_leaves_its_binds_bound_and_a_passed_fact_does_not() {
    todo!()
}

#[test]
fn inequality_and_non_membership_hold_on_known_and_open_operands() {
    todo!()
}

#[test]
fn type_membership_holds_for_a_value_of_an_arm_of_a_non_sum() {
    todo!()
}

#[test]
fn chained_equalities_fix_each_unbound_side_in_turn() {
    todo!()
}

#[test]
fn a_binder_over_an_unlisted_type_names_that_type_in_its_reason() {
    todo!()
}
