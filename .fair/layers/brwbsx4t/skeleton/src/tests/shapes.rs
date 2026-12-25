use fair_base::Severity;
use fair_deliver::Deliverables;

use crate::check;

fn check_files(files: &[(&str, &str)]) -> Vec<(String, Severity, String)> {
    todo!()
}

#[test]
fn duplicate_record_across_folders_with_same_name_is_flagged() {
    todo!()
}

#[test]
fn duplicate_three_variant_enum_across_folders_is_flagged_even_with_different_names() {
    todo!()
}

#[test]
fn duplicate_two_variant_enum_is_flagged_when_folder_imports_the_other() {
    todo!()
}

#[test]
fn unrelated_small_two_variant_enums_with_different_names_are_not_flagged() {
    todo!()
}

#[test]
fn importing_shared_type_with_use_produces_no_duplicate_finding() {
    todo!()
}

#[test]
fn constant_output_match_functions_and_callables_emit_error() {
    todo!()
}

#[test]
fn tautological_subexpressions_and_constant_branches_emit_error() {
    todo!()
}

#[test]
fn detached_bool_tables_emit_error_even_with_extra_scalar_params() {
    todo!()
}

#[test]
fn literal_only_must_rules_and_unused_quantifier_bypasses_emit_error() {
    todo!()
}

#[test]
fn legitimate_functions_and_rules_produce_zero_anti_theatre_findings() {
    todo!()
}

#[test]
fn literal_rule_catches_trivial_when_and_ground_set_membership_bypasses() {
    todo!()
}

#[test]
fn constant_output_match_catches_folded_wrapped_and_payload_make_bypasses() {
    todo!()
}

#[test]
fn tautology_check_catches_contradictions_iff_and_reflexive_neq() {
    todo!()
}

#[test]
fn tautological_child_rule_does_not_mask_unused_parameter_degenerate_fn() {
    todo!()
}

#[test]
fn deep_nested_and_symmetric_terms_check_without_stack_overflow_or_blowup() {
    todo!()
}
