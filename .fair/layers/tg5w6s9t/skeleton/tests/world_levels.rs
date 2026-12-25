//! Integration tests for Phase G: `fair-extra` built-in third-party world models,
//! `std.world` design levels, open model vocabulary (`components`, `machines`,
//! `refined_by`, `world_facts`), piecewise component refinement, world ownership
//! and overlap checks, and end-to-end journeys.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

fn design_text(text: &str) -> DesignText {
    todo!()
}

fn load_std() -> Std {
    todo!()
}

fn check_findings(files: &[(&str, &str)]) -> Vec<(String, String)> {
    todo!()
}

fn check_codes(files: &[(&str, &str)]) -> Vec<String> {
    todo!()
}

#[test]
fn extra_modules_import_and_check_cleanly() {
    todo!()
}

#[test]
fn extra_modules_are_not_in_bare_prelude() {
    todo!()
}

#[test]
fn open_model_vocabulary_evaluates_components_machines_refined_by_and_world_facts() {
    todo!()
}

#[test]
fn world_level_rejects_machines_effects_and_lower_level_flows() {
    todo!()
}

#[test]
fn below_attr_suppresses_open_silent() {
    todo!()
}

#[test]
fn piecewise_component_refinement_checks_boundary_conservation() {
    todo!()
}

#[test]
fn world_ownership_catches_clobber_of_claude_json() {
    todo!()
}

#[test]
fn world_overlap_warns_on_unguarded_must_rules_on_same_occasion() {
    todo!()
}

/// A world folder whose machine is held to the rules `rules`.
fn world_machine(rules: &str) -> Vec<String> {
    todo!()
}

#[test]
fn world_overlap_counts_a_field_pattern_as_a_guard_of_its_event_alone() {
    todo!()
}

#[test]
fn journeys_check_reachability() {
    todo!()
}

#[test]
fn project_surface_is_deterministic_and_strips_bodies() {
    todo!()
}
