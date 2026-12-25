//! The words of what the load check finds: the terms of a sum and the factor
//! that is not known.

use super::Design;
use crate::codes::LoadCode;
use fair_base::{DeclaredCode, Plainly};

/// The words of each load finding in `text`, one line each.
fn said(text: &str) -> Vec<String> {
    todo!()
}

/// A store that holds 4 calls at once and a limit of 2s on its one op.
const STORE: &str = "use std.clock\nuse std.load\ninterface Rows\n  op List(text) → int\n    via \
    clock.limit { most = 2s }\ncomponent client\ncomponent gateway\ncomponent store\n  via \
    load.capacity { most = 4 }\n";

#[test]
fn an_over_finding_names_each_flow_and_each_term_of_the_sum() {
    todo!()
}

#[test]
fn an_op_with_no_limit_is_a_hold_that_is_not_known() {
    todo!()
}

#[test]
fn a_flows_own_limit_that_is_tighter_than_the_ops_sets_the_hold() {
    todo!()
}

#[test]
fn a_flow_that_carries_etc_holds_over_each_op_its_receiver_takes() {
    todo!()
}

#[test]
fn a_flow_that_carries_etc_holds_over_an_op_a_rule_of_no_component_serves() {
    todo!()
}

#[test]
fn a_capacity_that_is_no_number_is_not_known() {
    todo!()
}

#[test]
fn a_detached_op_has_no_limit_and_holds_nothing() {
    todo!()
}

#[test]
fn a_reply_flow_into_a_fan_out_sender_does_not_make_downstream_load_unknown() {
    todo!()
}

#[test]
fn a_reply_step_that_fans_out_downstream_still_reports_unknown_rate() {
    todo!()
}

/// A page whose op runs `page`, which calls a gateway `api` on a quota, and
/// whose `page_fn` and `out` are its function and its flow to the gateway.
fn handler(page_fn: &str, out: &str) -> String {
    todo!()
}

/// A page that looks up each card of a review, with no bound on the cards.
const EACH_CARD: &str = "fn page(r: review) → int = length(each c ∈ r.cards · get_card(c.n))\n  \
    via cost.budget { within = review, calls_within = review }\n";

/// A page that looks up two cards.
const TWO_CARDS: &str = "fn page(r: review) → int = get_card(1) + get_card(2)\n  \
    via cost.budget\n";

#[test]
fn calls_that_grow_with_a_factor_exhaust_each_capacity_and_quota_whatever_their_numbers() {
    todo!()
}

#[test]
fn growth_that_enters_a_circle_of_flows_is_found_in_every_order_of_the_flows() {
    todo!()
}

#[test]
fn a_handler_that_does_not_cancel_under_a_limit_adds_a_copy_for_each_retry() {
    todo!()
}

#[test]
fn calls_a_constant_bounds_take_their_count_from_a_fan_out_and_are_an_uncounted_term_without_one() {
    todo!()
}

#[test]
fn a_fan_out_stated_on_calls_that_grow_is_a_conflict() {
    todo!()
}

/// A store behind the gateway, which holds 3 calls at once, and a flow to
/// it whose fan-out `fan` states.
fn store_behind(fan: &str) -> String {
    todo!()
}

#[test]
fn growth_carries_on_downstream_and_its_flows_ends_have_no_other_load_finding() {
    todo!()
}

#[test]
fn a_counted_feed_beside_an_uncounted_one_keeps_its_term_downstream() {
    todo!()
}

#[test]
fn calls_that_grow_downstream_of_an_uncounted_flow_are_unbounded() {
    todo!()
}

#[test]
fn a_call_to_an_op_the_flow_carries_counts_toward_it() {
    todo!()
}

#[test]
fn an_op_that_is_a_command_of_its_own_adds_copies_by_its_own_cancellation() {
    todo!()
}
