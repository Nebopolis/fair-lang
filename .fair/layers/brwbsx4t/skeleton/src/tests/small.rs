//! Rules the solver leaves open, computed at each small value of what they
//! read: one a value breaks shows that value, one none breaks says the size
//! it holds up to, and `via upto` accepts that size.

use super::Design;
use fair_base::Plainly;

/// Each finding of `text`: its code and its words.
fn found(text: &str) -> Vec<(String, String)> {
    todo!()
}

/// The one finding of `text`.
fn only(text: &str) -> (String, String) {
    todo!()
}

/// A function that reverses a list by calling itself, which no induction the
/// solver tries reads through.
const REV: &str =
    "fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n";

#[test]
fn a_rule_a_small_value_breaks_shows_it() {
    todo!()
}

#[test]
fn a_rule_no_small_value_breaks_says_the_size_to_state() {
    todo!()
}

#[test]
fn a_rule_stated_to_a_size_is_checked_to_it_and_shown_as_no_more() {
    todo!()
}

#[test]
fn a_rule_stated_to_a_size_breaks_at_a_value_of_it() {
    todo!()
}

#[test]
fn a_law_stated_to_a_size_is_shown_as_no_more() {
    todo!()
}

#[test]
fn a_rule_that_asks_some_value_of_an_endless_type_is_not_broken_by_the_few_read() {
    todo!()
}

#[test]
fn a_function_with_no_body_gives_what_its_contract_allows_and_shows_it() {
    todo!()
}

#[test]
fn a_contract_at_every_key_is_given_at_the_calls_that_name_its_tables() {
    todo!()
}

/// The codes of the findings of `text` that say a rule holds, breaks or is open.
fn steps(text: &str) -> Vec<String> {
    todo!()
}

#[test]
fn a_law_is_no_reason_for_itself() {
    todo!()
}

#[test]
fn a_rule_over_an_endless_type_inside_another_is_read_at_what_its_terms_make() {
    todo!()
}

#[test]
fn a_value_a_call_was_given_breaks_nothing_where_not_all_said_of_it_was_read() {
    todo!()
}

#[test]
fn the_values_tried_differ_in_what_a_loop_orders_and_a_set_holds() {
    todo!()
}

#[test]
fn a_type_with_few_plain_values_is_tried_at_each_that_differs() {
    todo!()
}

#[test]
fn a_value_whose_type_gives_no_answer_is_not_left_out_unsaid() {
    todo!()
}

#[test]
fn a_law_that_reads_a_call_the_goal_does_not_make_rules_nothing_out() {
    todo!()
}

#[test]
fn a_type_that_grows_each_time_it_holds_itself_leaves_its_goals_undecided() {
    todo!()
}

#[test]
fn a_rule_only_a_huge_list_breaks_is_undecided_at_the_limit_on_members() {
    todo!()
}

#[test]
fn a_size_no_value_of_which_meets_what_is_given_says_so() {
    todo!()
}
