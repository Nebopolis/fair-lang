//! Concrete vector synthesis tests for maps, sets, deep nested records, cycles,
//! round-trip parse+eval fidelity, and bounded runtime.

use std::time::Instant;

use fair_base::{NodeKey, Plainly};
use fair_interp::eval::Eval;
use fair_interp::vectors::{SynthesizedVector, VectorHooks, synthesize_vectors};
use fair_sema::model::declared::kind;
use fair_syntax::NodeRef;

use crate::common::{ModelDesign, design as load_design};

struct EmptyHooks;

impl VectorHooks for EmptyHooks {
    fn keyed(&self, _at: NodeRef) -> Option<NodeKey> {
        todo!()
    }

    fn is_trivial_const_fn(&self, _key: NodeKey) -> bool {
        todo!()
    }

    fn whole_source(&self, _key: NodeKey) -> Option<&str> {
        todo!()
    }

    fn reads_under(&self, _key: NodeKey) -> Vec<NodeKey> {
        todo!()
    }

    fn expression(&self, _at: NodeRef) -> Option<String> {
        todo!()
    }
}

fn clean_design(src: &str) -> ModelDesign {
    todo!()
}

/// Round-trips every synthesized vector by embedding each `vec.call.expr` as a probe `fn`
/// (matching `Design::eval_exprs_in`), parsing + elaborating + evaluating it through
/// `fair-interp`, and asserting exact equality with `vec.expected`.
fn assert_all_vectors_round_trip(base_src: &str, vectors: &[SynthesizedVector]) {
    todo!()
}

#[test]
fn synth_map_generates_empty_distinct_singletons_and_two_key_maps() {
    todo!()
}

#[test]
fn synth_set_generates_empty_distinct_singletons_and_two_element_sets() {
    todo!()
}

#[test]
fn deeply_nested_table_of_map_of_records_synthesizes_non_trivial_merge_vectors_and_round_trips() {
    todo!()
}

#[test]
fn recursive_types_terminate_cleanly_and_round_trip() {
    todo!()
}

#[test]
fn sum_types_with_maps_and_sets_disambiguate_empty_braces_and_round_trip() {
    todo!()
}

#[test]
fn deeply_nested_table_inherent_op_merged_synthesizes_non_trivial_covering_vectors_and_round_trips()
{
    todo!()
}

#[test]
fn inherent_op_associated_and_enum_cases_synthesize_and_round_trip() {
    todo!()
}

#[test]
fn inherent_op_skips_private_framed_postcondition_hole_and_generic_ops() {
    todo!()
}

#[test]
fn skips_outside_code_and_refined_postcondition_ops_while_keeping_refined_and_keyword_ops() {
    todo!()
}

#[test]
fn synthesizes_refined_records_with_cross_field_where_and_rejects_invalid_inputs() {
    todo!()
}

struct SourceHooks<'a> {
    key: NodeKey,
    src: &'a str,
}

impl VectorHooks for SourceHooks<'_> {
    fn keyed(&self, _at: NodeRef) -> Option<NodeKey> {
        todo!()
    }

    fn is_trivial_const_fn(&self, _key: NodeKey) -> bool {
        todo!()
    }

    fn whole_source(&self, _key: NodeKey) -> Option<&str> {
        todo!()
    }

    fn reads_under(&self, _key: NodeKey) -> Vec<NodeKey> {
        todo!()
    }

    fn expression(&self, _at: NodeRef) -> Option<String> {
        todo!()
    }
}

fn assert_no_opaque_or_private_leaks(vecs: &[SynthesizedVector]) {
    todo!()
}

#[test]
fn chains_public_opaque_constructors_skips_unconstructible_and_restricted_and_escapes_tabs() {
    todo!()
}
