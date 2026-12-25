//! What the cost check finds of commands `via cost.budget`.

use super::Design;
use crate::codes::CostCode;
use crate::{Breach, CommandCost, CostGrade};
use fair_base::{DeclaredCode, Plainly, Severity};
use fair_interp::cost::Unit;

/// The severity, code and words of each cost finding of `text`, and what
/// the check weighs of each command.
fn checked(
    text: &str,
) -> (
    Vec<(Severity, &'static DeclaredCode, String)>,
    Vec<CommandCost>,
) {
    todo!()
}

/// The findings of `text` of the code `code`, each with its severity.
fn of(text: &str, code: CostCode) -> Vec<(Severity, String)> {
    todo!()
}

/// The command named `name` in what the check weighs of `text`.
fn command(text: &str, name: &str) -> CommandCost {
    todo!()
}

/// The grade of the command named `name` of `text`.
fn grade(text: &str, name: &str) -> CostGrade {
    todo!()
}

/// How many factors the product that sets the grade of the command named
/// `name` of `text` multiplies.
fn factors(text: &str, name: &str) -> u32 {
    todo!()
}

/// The worst product against its budget of `unit` of the command named
/// `name` of `text`, in words, where it spends any: the one that sets its
/// grade where that one counts `unit`.
fn worst_of(text: &str, name: &str, unit: Unit) -> Option<String> {
    todo!()
}

/// The product that sets the grade of the command named `name` of `text`, in words.
fn worst(text: &str, name: &str) -> String {
    todo!()
}

/// An instance's accounts, each with its cards, each with its
/// transactions; an account's transactions and an instance's cards are
/// unions of their members', and `commands` read them.
fn store(commands: &str) -> String {
    todo!()
}

#[test]
fn a_union_reads_each_owner_s_fan_out_and_a_budget_admits_what_its_scope_owns() {
    todo!()
}

#[test]
fn a_loop_that_reads_its_owner_s_whole_collection_for_each_member_is_a_blowup_at_any_scope() {
    todo!()
}

#[test]
fn a_union_states_what_a_loop_over_each_member_s_set_reads() {
    todo!()
}

#[test]
fn a_cap_takes_the_factor_it_caps_out_of_a_product() {
    todo!()
}

#[test]
fn an_order_hint_orders_the_listing_and_changes_no_finding() {
    todo!()
}

/// An account whose cards this month `create_card` adds while the plan's
/// limit allows, `month_start` empties, and `extra` moves between plans,
/// with the commands `commands` over an unpaid account.
fn subscription(paid_limit: &str, extra: &str, commands: &str) -> String {
    todo!()
}

const CANCEL: &str = "  open on subscription_cancelled\n    | plan = paid → stay do to_free\n";
const HOLE: &str = "? where result > free_limit";

/// A scan of the unpaid account's cards this month, `times` each card's
/// transactions or not, with `tolerate` where given.
fn scan(times: bool, tolerate: &str) -> String {
    todo!()
}

#[test]
fn a_transition_that_breaks_a_constant_limit_is_a_regime_that_names_it() {
    todo!()
}

/// A tolerance of a month's cards that names `names`.
fn tolerate(names: &str) -> String {
    todo!()
}

const MONTH: &str = ", regime = { account.cards_this_month }";

#[test]
fn a_tolerance_accepts_the_finding_it_names_and_no_other() {
    todo!()
}

#[test]
fn a_tolerance_covers_a_caller_s_finding_only_where_the_callee_reads_it() {
    todo!()
}

#[test]
fn a_tolerance_that_names_nothing_a_command_has_is_undecided() {
    todo!()
}

#[test]
fn a_bounded_multiple_is_no_regime_and_a_limit_a_state_never_had_gives_none() {
    todo!()
}

#[test]
fn a_limit_a_case_states_holds_only_in_the_states_its_step_leaves() {
    todo!()
}

#[test]
fn a_limit_the_step_check_leaves_unsettled_says_so_where_it_gives_no_regime() {
    todo!()
}

/// A store of transactions with a unique uuid, a card id `card_id`
/// declares, and a command that reads those `filter` picks.
fn indexed(card_id: &str, filter: &str) -> String {
    todo!()
}

#[test]
fn a_keyed_filter_on_a_unique_key_reads_one_value_and_on_another_a_set_of_the_collection() {
    todo!()
}

/// A box of items under the limit `items`, and the command `command`.
fn boxed(items: &str, command: &str) -> String {
    todo!()
}

#[test]
fn a_hole_s_constant_bound_fixes_a_loop_and_a_call_s_result_in_every_command() {
    todo!()
}

#[test]
fn a_page_bounded_by_cases_and_a_key_filter_of_an_owners_rows_are_fixed() {
    todo!()
}

#[test]
fn reads_follow_calls_ranges_ops_and_records_a_command_makes() {
    todo!()
}

#[test]
fn a_comparison_below_a_key_and_a_binder_over_a_type_read_whole_collections() {
    todo!()
}

#[test]
fn a_table_no_union_structures_is_unstructured_and_ranks_above_an_owners_set() {
    todo!()
}

#[test]
fn a_call_of_a_function_with_no_body_and_no_uses_is_unknown() {
    todo!()
}

#[test]
fn a_case_a_call_s_known_guard_rules_out_reads_nothing() {
    todo!()
}

#[test]
fn a_key_among_a_set_reads_the_set_once_whether_the_key_is_optional_or_not() {
    todo!()
}

#[test]
fn an_uncapped_list_is_a_factor_as_a_request_field_and_as_a_parameter() {
    todo!()
}

#[test]
fn a_ceil_of_a_quotient_by_a_constant_is_of_the_dividend_s_size() {
    todo!()
}

#[test]
fn a_disjunction_of_a_whole_read_and_a_key_lookup_reads_the_larger_of_the_two() {
    todo!()
}

#[test]
fn a_none_case_reads_nothing_where_the_argument_is_a_value_put_into_the_optional() {
    todo!()
}

#[test]
fn a_parameter_s_refinement_rules_out_the_cases_it_contradicts() {
    todo!()
}

#[test]
fn a_list_written_with_members_rules_out_the_empty_list_case() {
    todo!()
}

#[test]
fn a_keyed_comparison_written_twice_reads_the_collection_once_for_each_member_picked() {
    todo!()
}

#[test]
fn an_op_s_body_read_first_keeps_a_hole_s_bound_for_every_command() {
    todo!()
}

#[test]
fn a_known_enum_argument_picks_the_cases_of_a_contract_s_rows() {
    todo!()
}

#[test]
fn record_invariants_that_read_each_other_s_store_are_each_asked_once() {
    todo!()
}

#[test]
fn bound_call_arguments_and_match_subjects_pay_their_cost_once() {
    todo!()
}

#[test]
fn a_subset_of_a_union_stands_for_its_factors_whether_an_invariant_or_a_contract_states_it() {
    todo!()
}

#[test]
fn a_factor_a_sum_bounds_stands_for_each_of_its_products_in_turn() {
    todo!()
}

#[test]
fn a_factor_fits_a_budget_through_a_chain_of_limits_and_the_constant_limit_of_one_it_admits() {
    todo!()
}

#[test]
fn a_table_key_a_contract_s_parameter_and_an_optional_s_refinement_bound_what_is_read() {
    todo!()
}

/// A service with a quota and a case of cards whose `commands` make calls
/// of `get_card`, one call to the service on the quota.
fn service(commands: &str) -> String {
    todo!()
}

const EACH_CARD: &str = "length(each c ∈ r.cards · get_card(c))";

#[test]
fn calls_per_member_of_an_unbounded_list_name_the_quota_and_a_constant_number_pass() {
    todo!()
}

#[test]
fn a_listing_row_shows_the_product_whose_judgment_sets_its_grade() {
    todo!()
}

#[test]
fn a_call_budget_left_unstated_allows_a_constant_number_of_calls() {
    todo!()
}

#[test]
fn the_calls_a_call_s_body_makes_are_its_service_s_own() {
    todo!()
}

#[test]
fn unbounded_calls_under_a_time_limit_that_do_not_stop_cannot_finish_and_outlive_the_request() {
    todo!()
}

#[test]
fn a_tolerance_that_names_the_call_factor_accepts_that_breach_alone() {
    todo!()
}

#[test]
fn an_op_that_runs_a_call_and_a_call_with_no_body_are_each_one_call() {
    todo!()
}

#[test]
fn a_call_at_known_arguments_is_one_call_and_its_body_s_calls_are_its_own() {
    todo!()
}

#[test]
fn each_quota_and_each_measure_past_its_budget_is_a_finding_of_its_own() {
    todo!()
}

#[test]
fn a_call_a_cost_uses_names_is_rows_and_no_call() {
    todo!()
}
