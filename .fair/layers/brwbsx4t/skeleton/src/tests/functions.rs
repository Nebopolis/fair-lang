//! Rules under functions: proved for every input by the solver, broken
//! with the inputs evaluation confirms, undecided where the solver lacks a
//! theory, or assumed at each call.

use super::{Decided, Decision, Design, Goal, Outcome, Read as _, Row, decided_of, find};
use crate::Awaits;
use crate::codes::{ModelCode, StepsCode};
use fair_base::DeclaredCode;
use fair_prove::ForInputs;
use fair_sema::model::declared::kind;

/// What was decided of the rule `rule` under the function `function` in
/// `design`, or of the law `function` where `rule` is none, the codes found,
/// and why each open item is open.
fn asked<'d>(
    design: &'d Design,
    function: &str,
    rule: Option<&str>,
) -> (Decided<'d>, Vec<&'static DeclaredCode>, Vec<Awaits>) {
    todo!()
}

#[test]
fn a_rule_the_refinements_imply_holds_for_every_input_with_no_open_item() {
    todo!()
}

#[test]
fn a_rule_an_input_breaks_names_the_input_and_what_the_function_gives() {
    todo!()
}

#[test]
fn a_rule_by_assumption_is_a_given_and_asks_nothing() {
    todo!()
}

#[test]
fn a_law_of_the_design_that_does_not_hold_is_a_finding_and_a_proof_from_it_is_open() {
    todo!()
}

#[test]
fn a_field_of_a_generic_record_is_read_at_the_type_its_value_gives() {
    todo!()
}

#[test]
fn recursive_union_of_decides_keeps_first_and_appends_lacking() {
    todo!()
}

#[test]
fn a_rule_under_a_definition_that_writes_and_reads_the_designs_nodes_is_the_function_checks_alone()
{
    todo!()
}

#[test]
fn dedupe_rule_breaks_kept_whole_without_fault() {
    todo!()
}

#[test]
fn conjunct_order_preserves_verdicts_across_collections_and_records() {
    todo!()
}

#[test]
fn a_record_invariant_whose_calls_give_its_own_record_is_read_to_an_end() {
    todo!()
}

#[test]
fn recursive_tree_functions_prove_by_induction_inside_sum_each_and_mutual_sccs() {
    todo!()
}

/// The codes the check finds in `text`.
fn codes(text: &str) -> Vec<String> {
    todo!()
}

#[test]
fn a_long_circle_that_swaps_its_arguments_ends_in_every_order_of_its_functions() {
    todo!()
}

#[test]
fn an_order_is_promised_only_where_the_edges_have_no_cycle() {
    todo!()
}

#[test]
fn an_interim_is_one_of_the_values_its_hole_may_take() {
    todo!()
}
