//! What a signature reads and writes, through the calls it makes.

use crate::common::{ModelDesign, design as read};
use fair_base::Plainly;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::StepRef;
use fair_sema::model::place::ReachAt;

/// Loads `text` as the one file of a design, and gives `with` the design.
fn design<T>(text: &str, with: impl FnOnce(&ModelDesign) -> T) -> T {
    todo!()
}

fn doer_named<'d>(design: &'d ModelDesign, name: &str) -> Declared<'d, kind::DoerDecl> {
    todo!()
}

fn step_on<'d>(design: &'d ModelDesign, event: &str) -> StepRef<'d> {
    todo!()
}

/// Each place `reach` names, formatted through `place.said()`.
fn places_said(reach: &ReachAt<'_>) -> Vec<String> {
    todo!()
}

#[test]
fn an_effect_writes_what_its_callee_writes_of_its_argument() {
    todo!()
}

#[test]
fn a_call_of_an_undescribed_function_reads_everything() {
    todo!()
}

#[test]
fn a_function_its_own_rules_state_reads_its_arguments_and_what_they_read() {
    todo!()
}

#[test]
fn a_recursive_pair_reads_what_either_reads() {
    todo!()
}

#[test]
fn inequality_and_non_membership_make_calls_under_them_without_extra_nodes() {
    todo!()
}
