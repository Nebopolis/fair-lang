//! The design tool's edits, made through `Design::edit` on a keyed design:
//! a rename and a move keep the node's key and rewrite every name of it,
//! a qualified one included, and a resolve of a hole const inlines it.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, Name, NodeKey, TextFile};
use fair_edit::{DesignTexts, TextOfDesign};
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, DoubtedTarget, Edit, EditRequest, NodeName, Std, Taken,
    fixture,
};

fn design_text(text: &str) -> DesignText {
    todo!()
}

fn node_name(words: &str) -> NodeName {
    todo!()
}

const JOBS: &str = "# fair
pub record job { key: int, state: text }
pub fn ready(j: job) → bool = j.key > 0
const most: int = ?
fn full(n: int) → bool = n ≥ most
";

const RUNS: &str = "# fair
use jobs { job }
fn start(j: job) → bool = jobs.ready(j)
fn named(j: jobs.job) → int = j.key
";

fn path(text: &str) -> DesignPath {
    todo!()
}

/// The two folders' files, keyed by fmt.
fn keyed() -> Design {
    todo!()
}

/// The files `fair`, a path and its text each, keyed by fmt.
fn keyed_of(fair: &[(&str, &str)]) -> Design {
    todo!()
}

fn key(design: &Design, name: &str) -> NodeKey {
    todo!()
}

/// The edit `request` makes, which its check lets be written.
fn edited(design: &Design, request: &EditRequest) -> Edit {
    todo!()
}

/// The text the edit gives the file `at`.
fn text<'e>(edit: &'e Edit, at: &str) -> &'e str {
    todo!()
}

#[test]
fn a_rename_keeps_the_key_and_rewrites_every_name_of_the_node() {
    todo!()
}

#[test]
fn a_move_to_another_folder_keeps_the_key_and_spells_each_name_for_where_it_stands() {
    todo!()
}

#[test]
fn a_move_of_a_node_that_reads_a_subset_keeps_the_import_of_the_enum_it_sits_under() {
    todo!()
}

#[test]
fn a_resolve_of_a_hole_const_inlines_its_value_and_removes_the_const() {
    todo!()
}

#[test]
fn a_resolve_of_a_hole_const_named_by_another_folder_keeps_the_const_and_its_row() {
    todo!()
}

fn ambiguous_count(design: &Design) -> usize {
    todo!()
}

fn settle_one(design: &Design, target: &str, row: Option<NodeKey>) -> Edit {
    todo!()
}

#[test]
fn settle_resolves_row_ambiguous_on_four_edited_flows_by_pairing_and_minting() {
    todo!()
}

#[test]
fn settle_resolves_a_named_doubted_node_by_name_and_refuses_invalid_rows() {
    todo!()
}

/// The key of the node written at `at`, a file and a line.
fn key_at(design: &Design, at: &str) -> Option<NodeKey> {
    todo!()
}

const PORTS: &str = "# fair
pub interface Api
  op A(text) → int
  op B(text) → int
pub component client
pub component server
flow client → server { Api.A }
flow client → server { Api.B }
";

#[test]
fn a_move_keeps_the_key_of_a_node_without_a_name() {
    todo!()
}

#[test]
fn an_edit_onto_a_name_in_use_leaves_each_node_its_own_key() {
    todo!()
}

#[test]
fn settle_gives_the_row_to_the_node_asked_for_or_refuses() {
    todo!()
}

#[test]
fn a_removal_takes_the_node_with_its_lines_and_its_ids_row() {
    todo!()
}

#[test]
fn edits_round_trip_through_files_write_and_incremental_reload() {
    todo!()
}

#[test]
fn fn_body_changes_model_neither_design() {
    todo!()
}

#[test]
fn record_field_change_lists_the_member_change() {
    todo!()
}

#[test]
fn taken_over_unreadable_base_refuses_only_files_the_writer_wrote() {
    todo!()
}

#[test]
fn rename_member_sharing_provided_interface_name_succeeds_and_provision_edits_refuse() {
    todo!()
}

const STEPS: &str = "# fair
enum kind = small | large
section weights
fn weight(k: kind) → int
  | small → 1
  | large → 2
  rule never_zero must then result > 0
fn doubled(k: kind) → int
  | small → 2
  | large → 2 × weight(large)
fn load(k: kind) → int = doubled(k) + 1
fn alone(n: int) → int = n
  rule beside must then weight(small) > 0
fn other(n: int) → int = n + 1
";

/// The nodes the change of `STEPS` that puts `new` for `old` reaches, each as its name without the folder.
fn reached_by(old: &str, new: &str) -> Vec<String> {
    todo!()
}

#[test]
fn a_changed_case_reaches_its_function_and_each_function_that_rests_on_it() {
    todo!()
}

#[test]
fn a_changed_rule_reaches_the_function_it_is_under_and_its_callers() {
    todo!()
}
