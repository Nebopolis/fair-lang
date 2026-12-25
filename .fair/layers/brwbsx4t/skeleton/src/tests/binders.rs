//! What a rule over a binder of known members decides, as the members
//! grow and as its bodies settle it or fail to compute.

use super::Design;
use crate::codes::{ShapesCode, StepsCode};
use fair_base::{DeclaredCode, Plainly};

/// Each finding on the design of `text`, with the node on the line it
/// starts at.
pub(super) fn found(text: &str) -> Vec<(&'static DeclaredCode, String)> {
    todo!()
}

/// That each of `rules` breaks.
pub(super) fn breaking(rules: &[&str]) -> Vec<(&'static DeclaredCode, String)> {
    todo!()
}

#[test]
fn two_variables_of_one_binder_decide_as_one_binder_nested_in_another() {
    todo!()
}

#[test]
fn a_binder_past_a_goals_work_breaks_on_its_first_false_body_and_else_is_undecided() {
    todo!()
}

#[test]
fn a_false_body_settles_every_member_where_another_does_not_compute() {
    todo!()
}

#[test]
fn a_false_body_settles_every_member_whatever_the_order_of_its_members() {
    todo!()
}

#[test]
fn a_range_of_any_length_decides_as_its_ints_do() {
    todo!()
}

#[test]
fn a_count_of_pairs_over_a_long_range_of_an_open_end_ends_soon() {
    todo!()
}

#[test]
fn a_range_past_a_goals_work_breaks_on_an_early_int_and_never_faults() {
    todo!()
}

#[test]
fn a_goal_is_charged_the_bodies_a_call_reads_whichever_goal_computed_it_first() {
    todo!()
}

#[test]
fn a_const_that_reads_itself_through_a_const_or_a_call_is_undecided() {
    todo!()
}

#[test]
fn a_const_read_by_calls_at_three_arguments_is_charged_once() {
    todo!()
}

/// The record `p { k, v }` and the const `name` of a `p` with `k = n` and
/// `v = n + 1` for each n from 1 to `most`.
fn pairs(name: &str, most: usize) -> String {
    todo!()
}

#[test]
fn an_equality_conjunct_decides_as_a_scan_of_every_member_does() {
    todo!()
}

#[test]
fn a_join_of_two_variables_decides_as_a_scan_of_every_tuple_does() {
    todo!()
}

#[test]
fn a_conjunct_whose_other_side_reads_the_variable_reads_every_member() {
    todo!()
}

/// The sets `s` of the ints 1 to 10 and `m` of the ints 1 to 245, and the
/// rules of `rules`, where `heavy` reads 60,025 bodies of `a`: read once for
/// each `a`, ten of them fit a goal's work, and twenty do not.
fn heavy(rules: &str) -> String {
    todo!()
}

#[test]
fn a_filter_of_the_first_variable_is_read_once_for_each_of_its_members() {
    todo!()
}

#[test]
fn the_premise_of_an_implication_narrows_every_tuple() {
    todo!()
}

#[test]
fn a_conjunct_of_both_variables_is_read_of_every_tuple() {
    todo!()
}

#[test]
fn a_narrowed_binder_decides_as_a_scan_of_every_tuple_does() {
    todo!()
}

#[test]
fn a_binder_gives_the_solver_the_value_evaluation_computes() {
    todo!()
}

#[test]
fn a_count_of_tuples_over_an_unknown_collection_is_the_count_evaluation_gives() {
    todo!()
}

#[test]
fn a_step_keeps_a_count_of_tuples_over_what_it_does_not_write() {
    todo!()
}

#[test]
fn sum_binder_evaluates_lists_sets_filters_units_and_proves_symbolic_laws() {
    todo!()
}

#[test]
fn filtered_list_each_proves_length_bounds_empty_and_all_pass_length() {
    todo!()
}

#[test]
fn a_filtered_list_equal_to_its_source_where_all_pass_is_never_broken() {
    todo!()
}

#[test]
fn flatten_and_collection_theories_prove_order_membership_and_congruent_sum() {
    todo!()
}

#[test]
fn recursive_record_invariant_verifies_valid_constructors_and_rejects_broken_ones() {
    todo!()
}

#[test]
fn param_refinement_holds_when_first_read_inside_a_binder() {
    todo!()
}

#[test]
fn a_binder_over_a_range_of_no_ints_never_reads_its_whole_numbers_alone() {
    todo!()
}
