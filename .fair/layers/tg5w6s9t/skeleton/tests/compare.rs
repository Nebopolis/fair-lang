//! Soundness regression suite verifying `Design::compared` matches full
//! `Design::check` across semantic machine, refinement, progress, provision,
//! stated-law, attribute-inheritance, `via law`, reflection, ordering, unkeyed,
//! reached-scope, broken-flow, and `ids.tsv` boundaries.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignFile, DesignPath, NodeKey, TextFile};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    ComparePath, Compared, Declarations, Design, DesignText, DoubtedTarget, EditRequest, Finding,
    NodeName, Std, Taken, WrittenText, fixture,
};

const UNRELATED_BROKEN: &str = "\
# fair
const bad_val: int = 0
rule r_unrelated_bad must then bad_val > 0
";

const ATTRS_ALLOW_TAG: &str = "\
# fair
pub enum tag = a | b | c
pub record allow { only: set[tag] }
  via attr { on = { folder, `section`, `record` } }
";

const API_DISK_STORE: &str = "\
# fair
use std.clock
pub interface Disk
  op Fetch(int) → int
pub interface Store
  op Peek(int) → int
    via clock.limit { most = 2s }
";

const SRV_DISK_STORE: &str = "\
# fair
use std.observed
use api { Disk, Store }
enum sst = ready
enum sev = tick
record srv { state: sst }
pub component disk
pub component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay do Disk.Fetch(input)
    ready on tick → stay
component user
  via observed.outside
flow user → store { tick, Store.Peek }
";

const SHARED_SERVE_OP: &str = "\
# fair
pub enum st = idle | busy
pub enum ev = go
pub record box { state: st }
pub interface S
  op Bump()
pub var total: int
pub effect put(n: int) writes total
  rule r_put must then total' = n
pub rule r_nonneg must then total ≥ 0
pub rule r_serve must when S.Bump then put(-1)
";

fn std_loaded() -> Std {
    todo!()
}

fn path(text: &str) -> DesignPath {
    todo!()
}

fn fair_file(text: &str) -> DesignFile {
    todo!()
}

fn design_text(text: &str) -> DesignText {
    todo!()
}

fn keyed_of(files: &[(&str, &str)]) -> Design {
    todo!()
}

fn load_with_ids(std: &Std, ids: &DesignText, files: &[(&str, &str)]) -> Design {
    todo!()
}

fn with_ids_replaced(base: &Design, new_ids: &str) -> Design {
    todo!()
}

fn with_ids_without(base: &Design, needle: &str) -> Design {
    todo!()
}

fn apply_written(base: &Design, edits: &[(&str, &str)]) -> Design {
    todo!()
}

fn full_compared(before: &Design, after: &Design) -> Compared {
    todo!()
}

/// Reloads cold `Design` copies so `OnceLock` caches can never short-circuit
/// `Design::compared`, verifies the exact comparison path taken, and checks
/// full parity with `Design::check`.
fn assert_matches_full(before: &Design, after: &Design, expected: ComparePath) -> Compared {
    todo!()
}

fn assert_scoped(before: &Design, after: &Design) -> Compared {
    todo!()
}

fn assert_no_parse_or_name_errors(design: &Design, label: &str, allow_no_row: bool) {
    todo!()
}

fn key_of(design: &Design, path_str: &str) -> NodeKey {
    todo!()
}

fn has_file(findings: &[Finding], file: &str) -> bool {
    todo!()
}

fn has_code(findings: &[Finding], code: &str) -> bool {
    todo!()
}

fn has_file_code(findings: &[Finding], file: &str, code: &str) -> bool {
    todo!()
}

#[test]
fn still_meets_on_machine_write_matches_full() {
    todo!()
}

#[test]
fn coupled_state_rules_and_unheld_rules_match_full() {
    todo!()
}

#[test]
fn server_machine_edit_affects_answers_limit_matches_full() {
    todo!()
}

#[test]
fn one_hop_const_to_helper_stated_law_and_provides_match_full() {
    todo!()
}

#[test]
fn parent_folder_via_inheritance_matches_full() {
    todo!()
}

#[test]
fn section_via_inheritance_matches_full() {
    todo!()
}

#[test]
fn transitive_via_law_and_non_model_reflection_match_full() {
    todo!()
}

#[test]
fn case_reordering_unkeyed_child_and_bad_ids_version_match_full() {
    todo!()
}

#[test]
fn places_only_handles_pub_multiline_machine_answers_and_meets() {
    todo!()
}

#[test]
fn unchanged_and_empty_places_only_ids_edit_match_full() {
    todo!()
}

#[test]
fn unchanged_file_unkeyed_pub_and_multiline_counterpart_matches_full() {
    todo!()
}

#[test]
fn folder_reaching_clock_limit_and_multiline_flow_match_full() {
    todo!()
}

#[test]
fn can_take_answer_peer_collision_matches_full() {
    todo!()
}

#[test]
fn interface_includes_multi_provider_matches_full() {
    todo!()
}

#[test]
fn forked_transition_const_state_target_matches_full() {
    todo!()
}

#[test]
fn optional_std_record_quantifier_and_reflecting_folder_via_match_full() {
    todo!()
}

#[test]
fn comment_and_indent_edits_shift_spanned_meets_offset_matching_full() {
    todo!()
}

#[test]
fn compared_matches_full_check_on_section_rename_and_cross_folder_rule() {
    todo!()
}

#[test]
fn compared_matches_full_check_on_settle_with_unrelated_failure() {
    todo!()
}

#[test]
fn top_level_op_contract_rule_edit_reaches_callers_and_matches_full() {
    todo!()
}

#[test]
fn process_event_rule_and_served_op_rule_edits_reach_machine_and_match_full() {
    todo!()
}

#[test]
fn instance_machine_edit_and_addition_reach_catches_up_rule_and_match_full() {
    todo!()
}

#[test]
fn a_rule_that_leaves_no_start_through_another_is_reached_and_matches_full() {
    todo!()
}

#[test]
fn a_rule_that_leaves_no_start_with_or_without_the_one_edited_matches_full() {
    todo!()
}

#[test]
fn a_rule_broken_alone_that_another_comes_to_bear_on_matches_full() {
    todo!()
}

#[test]
fn a_place_a_step_comes_to_write_is_no_longer_one_nothing_changes_and_matches_full() {
    todo!()
}

#[test]
fn machine_transitive_callee_rule_can_take_ids_and_layout_edits_match_full() {
    todo!()
}

#[test]
fn ids_only_deliverables_edit_rechecks_d_public_members_and_reflecting_rule() {
    todo!()
}

#[test]
fn direct_answer_call_op_contract_rule_can_take_and_ids_edit_match_full() {
    todo!()
}

#[test]
fn flow_via_meets_and_reflecting_attr_match_full() {
    todo!()
}

/// An interface with a rule of its op, which `plain` breaks and `whole` breaks
/// where the design it reads says so.
fn two_providers<'a>(whole: &'a str, beside: &[(&'a str, &'a str)]) -> Design {
    todo!()
}

#[test]
fn a_rule_a_definition_that_reads_the_design_shares_with_another_matches_full() {
    todo!()
}

#[test]
fn a_rule_a_definition_that_reads_the_deliverables_shares_with_another_matches_full() {
    todo!()
}

#[test]
fn a_provider_given_where_its_interface_is_asked_for_matches_full() {
    todo!()
}

#[test]
fn what_a_step_s_call_of_a_provider_leaves_is_reached_and_matches_full() {
    todo!()
}

#[test]
fn broken_flow_via_attr_matches_full() {
    todo!()
}

#[test]
fn fn_reading_reached_instance_and_component_scope_matches_full() {
    todo!()
}

#[test]
fn flow_endpoint_outside_toggle_matches_full() {
    todo!()
}

#[test]
fn flow_carried_subset_edit_matches_full() {
    todo!()
}

#[test]
fn sibling_machine_addition_and_removal_served_op_ambiguity_matches_full() {
    todo!()
}

#[test]
fn multi_home_ambiguous_served_op_and_unmodelled_sibling_match_full() {
    todo!()
}

#[test]
fn top_level_reordering_served_rules_matches_full() {
    todo!()
}

#[test]
fn top_level_reordering_folder_via_matches_full() {
    todo!()
}

#[test]
fn use_form_edit_for_unkeyed_target_matches_full() {
    todo!()
}

#[test]
fn unit_scale_edit_in_flow_section_flow_and_folder_via_matches_full() {
    todo!()
}

#[test]
fn default_field_record_in_flow_and_folder_via_matches_full() {
    todo!()
}

thread_local! {
    /// How many goals this test's comparisons decided.
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

fn counted(count: usize, one: &(dyn Fn(usize) + Sync)) {
    todo!()
}

/// How many goals the comparison of `before` with its `edits` decides, held to
/// the full check first.
fn goals_asked(before: &Design, edits: &[(&str, &str)]) -> usize {
    todo!()
}

#[test]
fn a_case_given_by_name_is_reached_through_each_wire_over_it_and_matches_full() {
    todo!()
}

#[test]
fn a_listed_value_that_comes_changes_or_goes_is_reached_and_matches_full() {
    todo!()
}

/// `count` folders with `machine` in each, over a design with a rule of `f.x`.
fn beside_a_rule_at_rest(count: usize, machine: &str) -> Design {
    todo!()
}

fn machine_beside(does: &str) -> String {
    todo!()
}

#[test]
fn a_step_that_comes_to_change_what_was_at_rest_is_reached_everywhere_and_matches_full() {
    todo!()
}

#[test]
fn an_edit_of_one_machine_asks_nothing_more_of_a_design_with_more_beside_it() {
    todo!()
}

#[test]
fn an_edit_of_one_provider_asks_nothing_more_of_a_design_with_more_beside_it() {
    todo!()
}

#[test]
fn the_answer_is_the_same_however_the_goals_are_run() {
    todo!()
}
