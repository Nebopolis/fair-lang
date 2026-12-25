//! End-to-end tests for unified inherent `op` declarations on `record` and `enum`:
//! solver lowering (proof + counterexample refutation), pattern cases, refinement
//! postconditions, nested rules, `via` attributes, validation rejections, interpreter
//! evaluation, derived obligations, and `ids.tsv` round-tripping.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath, Plainly, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, NodeName, ObligationKind, PartKind, Std, fixture,
};

fn load_design(entries: &[(&str, &str)]) -> Design {
    todo!()
}

fn check_codes(design: &Design) -> Vec<(String, String)> {
    todo!()
}

#[test]
fn inherent_op_proves_quantified_map_law_and_refutes_false_law() {
    todo!()
}

#[test]
fn inherent_op_supports_cases_postconditions_nested_rules_via_and_associated_calls() {
    todo!()
}

#[test]
fn inherent_op_rejects_collisions_bad_writes_and_private_leaks() {
    todo!()
}

#[test]
fn inherent_op_evaluates_in_fair_interp_on_record_and_enum() {
    todo!()
}

#[test]
fn inherent_op_emits_typed_obligations_and_round_trips_ids_tsv() {
    todo!()
}

#[test]
fn inherent_op_state_reading_is_moment_indexed_across_steps() {
    todo!()
}

#[test]
fn inherent_op_cyclic_framed_ops_report_recursion_error() {
    todo!()
}

#[test]
fn inherent_op_degenerate_bodies_trigger_shapes_degenerate_fn() {
    todo!()
}

#[test]
fn inherent_op_accepts_via_observed_and_observed_fact() {
    todo!()
}

#[test]
fn inherent_op_generics_collisions_frame_violations_aliases_and_opaque_leaks() {
    todo!()
}
