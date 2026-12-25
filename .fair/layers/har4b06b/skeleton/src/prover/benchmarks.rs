//! Prover idiom benchmark suite (Pillar 4): exercises real `.fair` modeling
//! idioms with explicit verdict, work-unit, and wall-time ceilings, dumping the
//! full [`crate::GoalProfile`] on any regression.

use std::fmt::Write as _;

use fair_deliver::fixture;
use fair_sema::model::declared::kind;

use crate::{Decision, Goal, GoalProfile, Holds, Meets, Prover};

/// Formats a compact profiler dump when a benchmark exceeds its budget or
/// returns an unexpected verdict.
fn format_profile(label: &str, decision: Decision, profile: Option<&GoalProfile>) -> String {
    todo!()
}

/// Checks every rule named in `expected` against its expected verdict, work
/// ceiling, and wall-time ceiling (ms).
fn check_rules(text: &str, expected: &[(&str, Decision, u64, u64)]) {
    todo!()
}

/// Checks every refinement obligation (`Meets`) across `text` holds within the
/// given work and wall-time ceilings.
fn check_obligations(text: &str, min_count: usize, max_work_each: u64, max_ms_each: u64) {
    todo!()
}

#[test]
fn idiom_three_way_set_merge_unique_keys() {
    todo!()
}

#[test]
fn idiom_multi_step_fixpoint_pruning() {
    todo!()
}

#[test]
fn idiom_positive_over_sort_contract_lookup() {
    todo!()
}

#[test]
fn idiom_skolemized_rule_and_counterexample_readback() {
    todo!()
}

#[test]
fn idiom_multi_field_constructor_projection_and_opaque_wrapper() {
    todo!()
}
