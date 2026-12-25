//! What elaboration gives for a body: a typed term, or the diagnostic of
//! the fault.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use crate::common::{Design, design as read, std};
use fair_base::{Parts as _, Plainly};
use fair_lang_base::{Diags, Reported};
use fair_names::scope::Named;
use fair_names::symbols::Group;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::term::Contract;
use fair_terms::{Arose, Constructed, Form, Operation, Owed, TermRef, Terms};

/// Loads `text` as the one file of a design, and gives `with` the design.
fn design<T>(text: &str, with: impl FnOnce(&Design) -> T) -> T {
    todo!()
}

/// The design's diagnostics, each as its code and its text.
fn said(design: &Design) -> Vec<String> {
    todo!()
}

/// The body of the declaration whose name `named` takes.
fn found(design: &Design, named: impl Fn(&str) -> bool) -> &Terms {
    todo!()
}

/// The sound body of the declaration whose name `named` takes.
fn sound(design: &Design, named: impl Fn(&str) -> bool) -> &Terms {
    todo!()
}

/// The one term of a sound body of one expression.
fn root(body: &Terms) -> TermRef<'_> {
    todo!()
}

const POOL: &str = "record pool { held: int, most: int }\nrecord job { ...pool, key: text }\n";

#[test]
fn a_spread_asked_as_a_narrower_record_gives_that_records_fields_only() {
    todo!()
}

#[test]
fn a_field_two_spreads_give_is_an_error_that_names_both() {
    todo!()
}

/// What `with` gives for the root term of the body of `a.f`.
fn root_of_f<T>(text: &str, with: impl FnOnce(&Design, TermRef<'_>) -> T) -> T {
    todo!()
}

#[test]
fn a_value_asked_as_a_sum_keeps_the_arm_it_is() {
    todo!()
}

#[test]
fn a_comparison_asks_no_refinement_of_either_side() {
    todo!()
}

#[test]
fn a_use_of_a_declaration_of_a_broken_type_reports_nothing_more() {
    todo!()
}

#[test]
fn a_match_that_leaves_a_value_out_shows_it() {
    todo!()
}

#[test]
fn what_an_is_test_binds_reaches_only_the_conjuncts_after_it() {
    todo!()
}

#[test]
fn a_value_of_a_sum_compares_with_a_value_of_an_arm_it_meets() {
    todo!()
}

#[test]
fn a_field_of_a_variant_is_read_where_an_is_test_holds() {
    todo!()
}

#[test]
fn a_call_solves_a_type_parameter_by_the_join_of_all_that_mention_it() {
    todo!()
}

#[test]
fn every_mention_of_a_type_parameter_in_one_argument_takes_part_in_the_join() {
    todo!()
}

#[test]
fn a_name_that_is_a_scope_name_and_a_variant_asked_is_an_error_that_names_both() {
    todo!()
}

#[test]
fn a_comparison_of_two_types_no_type_holds_is_an_error_and_no_term() {
    todo!()
}

/// The obligations of the sound body of `name`, with the body.
fn meets_of<T>(text: &str, name: &str, with: impl FnOnce(&Design, &Terms) -> T) -> T {
    todo!()
}

#[test]
fn an_argument_against_a_refined_parameter_owes_it_where_the_guard_holds() {
    todo!()
}

#[test]
fn a_record_built_owes_its_invariant_with_its_fields_bound() {
    todo!()
}

#[test]
fn an_arm_a_construction_tried_and_dropped_owes_nothing() {
    todo!()
}

/// What `with` gives for the rule `name` and its sound body of a design
/// that reads clean.
fn rule_of<T>(
    text: &str,
    name: &str,
    with: impl FnOnce(Declared<'_, kind::Rule>, Contract<'_>) -> T,
) -> T {
    todo!()
}

#[test]
fn a_rule_under_a_function_reads_its_parameters_and_result() {
    todo!()
}

#[test]
fn a_rule_for_a_machine_reads_a_field_of_its_instance_bare_and_after_the_step() {
    todo!()
}

#[test]
fn an_instance_field_hides_a_folder_enum_of_its_name_in_a_rule_for_its_machine() {
    todo!()
}

#[test]
fn machines_over_different_instances_reaching_one_function_is_one_error() {
    todo!()
}

#[test]
fn a_value_line_of_a_generic_record_takes_its_type_argument_from_a_type_field() {
    todo!()
}

#[test]
fn a_type_written_through_a_value_is_one_error_at_the_name_read_of_it() {
    todo!()
}

#[test]
fn a_member_of_a_value_makes_no_call_edge_to_a_function_of_no_parameters_of_its_name() {
    todo!()
}

#[test]
fn a_hole_that_names_no_field_is_a_names_error_at_the_hole() {
    todo!()
}

#[test]
fn a_rule_whose_when_names_an_op_reads_input_and_answer() {
    todo!()
}

#[test]
fn a_refused_variant_of_a_field_carrying_enum_says_kind_variant_takes_it() {
    todo!()
}

#[test]
fn an_opaque_value_is_a_text_only_through_the_function_that_writes_it() {
    todo!()
}

#[test]
fn a_name_under_a_part_that_failed_rests_on_its_error_and_none_is_left() {
    todo!()
}

#[test]
fn a_call_of_an_op_is_lowered_into_a_computed_term() {
    todo!()
}

#[test]
fn a_match_whose_witness_search_hits_a_broken_type_still_reports_shadowed_arms() {
    todo!()
}

#[test]
fn a_broken_do_call_raises_one_error_not_more() {
    todo!()
}

#[test]
fn a_pattern_after_an_error_leftover_fails_with_that_error_and_binds_no_name() {
    todo!()
}

#[test]
fn a_field_of_a_shared_base_is_tested_on_each_record_that_has_it() {
    todo!()
}

#[test]
fn a_case_binds_what_every_case_above_it_leaves() {
    todo!()
}
