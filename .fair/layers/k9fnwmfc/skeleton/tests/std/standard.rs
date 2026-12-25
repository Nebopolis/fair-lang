//! Std the core does not read: one that lacks what the core knows by role,
//! marks a word no vocabulary claims, or hides a name of core.

use crate::common::{NO_CLAIMS, NoComputes, core, core_files, design, language, std};
use fair_base::Name;
use fair_lang_base::Diags;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::{StdError, StdFiles};
use fair_sema::model::StdModel;
use fair_sema::std_items::CORE_WORDS;
use fair_sema::std_items::role::ModelRole;

/// Std of `core`'s text and `more`.
fn read(
    core: &str,
    more: Option<(&'static str, &'static str)>,
) -> Result<StdModel<NoComputes>, StdError> {
    todo!()
}

/// Why std of `core`'s text and `more` does not read, where it does not.
fn fails(core: &str, more: Option<(&'static str, &'static str)>) -> Option<StdError> {
    todo!()
}

/// The words of every vocabulary the core's text marks: the core's own and
/// the wire's cases, which fair-std declares.
fn words() -> Vec<Words> {
    todo!()
}

#[test]
fn std_that_lacks_a_role_the_checker_reads_does_not_declare() {
    todo!()
}

#[test]
fn std_that_leaves_a_computed_function_unmarked_does_not_load() {
    todo!()
}

#[test]
fn std_that_leaves_the_wire_spelling_unmarked_does_not_load() {
    todo!()
}

#[test]
fn a_bare_module_that_std_does_not_hold_does_not_load() {
    todo!()
}

#[test]
fn a_mark_no_vocabulary_claims_is_a_fault_of_the_marks() {
    todo!()
}

#[test]
fn std_that_hides_a_name_of_core_does_not_load() {
    todo!()
}

#[test]
fn a_word_in_two_vocabularies_is_claimed_twice() {
    todo!()
}

#[test]
fn marking_a_fn_with_a_record_only_word_is_one_names_mark_fault() {
    todo!()
}

#[test]
fn std_that_removes_the_wire_mark_does_not_load() {
    todo!()
}

#[test]
fn std_that_removes_a_store_mark_does_not_load() {
    todo!()
}

#[test]
fn std_with_wire_case_missing_or_extra_variant_does_not_load() {
    todo!()
}

#[test]
fn adding_a_module_twice_to_std_files_is_a_load_error() {
    todo!()
}

#[test]
fn design_given_run_optional_mark_and_non_declaring_given_are_names_mark_faults() {
    todo!()
}

#[test]
fn design_declaring_std_language_name_is_refused() {
    todo!()
}

#[test]
fn design_declaring_spell_wire_reports_clash_with_std_core() {
    todo!()
}
