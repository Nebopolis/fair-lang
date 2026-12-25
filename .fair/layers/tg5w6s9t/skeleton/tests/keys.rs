//! The keys the new core gives a design's nodes: minted by fmt into the
//! ids table, and kept across a rename and an edit.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, NodeKey, RepoPath, TextFile, Word as _};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, NodeName, Notes, Part, Query, Std, Taken, WrittenText,
    fixture,
};

fn design_text(text: &str) -> DesignText {
    todo!()
}

/// Std loaded over the language's test kinds.
fn loaded() -> Std {
    todo!()
}

const JOBS: &str = "# fair\nrecord job { key: int, state: text }\nenum ev = go | stop\nmachine life over job.state on ev initial idle\n  idle on go\n    | key > 0 → busy\n    | else → stay\n  busy on stop → idle\n";

fn load(std: &Std, text: &str, ids: Option<DesignText>) -> Design {
    todo!()
}

fn load_at(std: &Std, path: &str, text: &str, ids: Option<DesignText>) -> Design {
    todo!()
}

#[test]
fn a_folder_named_as_a_key_keeps_its_rows() {
    todo!()
}

fn key(design: &Design, name: &str) -> Option<fair_base::NodeKey> {
    todo!()
}

/// The ids table fmt mints for `design`.
fn minted(design: &Design) -> Option<DesignText> {
    todo!()
}

#[test]
fn fmt_mints_a_key_for_each_node() {
    todo!()
}

const CALLS: &str = "\
# fair
fn below(left: int, right: int) → bool = match left ≤ 0 | true → 0 < right | false → below(left - 1, right - 1)
fn within(at: int, most: int) → bool = 0 < at ∧ ¬ below(most, at)
fn outside(at: int, most: int) → bool = ¬ within(at, most)
fn inside(at: int, most: int) → bool = within(at, most)
rule r_apart must then ∀ at ∈ int · ∀ most ∈ int · outside(at, most) ⇔ ¬ inside(at, most)
fn one(at: int) → int = at + 1
fn two(at: int) → int = at + 1
";

#[test]
fn a_renamed_node_keeps_its_key_whatever_its_text_loses_to_the_rename() {
    todo!()
}

#[test]
fn a_node_renamed_and_written_anew_keeps_its_key_where_its_readers_name_it() {
    todo!()
}

#[test]
fn a_node_that_reads_as_two_did_takes_the_key_of_neither() {
    todo!()
}

#[test]
fn a_blank_in_a_quoted_text_is_content_and_one_between_words_is_not() {
    todo!()
}

#[test]
fn a_key_holds_across_a_rename_and_an_edit_of_a_case() {
    todo!()
}

#[test]
fn text_written_outside_the_language_keeps_its_keys_and_mints_by_the_seed_alone() {
    todo!()
}

/// `base` with `text` written as its one file by the language, and the ids table it then holds.
fn taken_text(std: &Std, base: &Design, text: &str) -> (Design, Option<DesignText>) {
    todo!()
}

#[test]
fn a_table_written_over_one_design_keeps_the_keys_another_minted_since() {
    todo!()
}

#[test]
fn a_written_table_that_does_not_read_is_refused() {
    todo!()
}

#[test]
fn an_unnamed_node_shows_one_key_form_across_review_trace_and_error() {
    todo!()
}

#[test]
fn record_and_enum_member_changes_report_added_removed_and_rewritten() {
    todo!()
}

#[test]
fn bulk_minting_keeps_moved_child_under_new_parent_and_stays_idempotent() {
    todo!()
}

#[test]
fn ids_table_requires_exact_version_header_and_blocks_fmt_overwrite() {
    todo!()
}

#[test]
fn resolve_accepts_provided_op_paths_and_leaves_ambiguous_provisions_keyed() {
    todo!()
}

#[test]
fn provided_edge_cases_keep_unnamed_labels_and_report_edits_without_renames() {
    todo!()
}

/// Two consts, and a function with three case lines.
const PAIRS: &str = "# fair
const one: int = 1
const two: int = 1
enum Kind = item | file | page
fn weighs(kind: Kind) → int
  | Kind.item → 1
  | Kind.file → 2
  | _ → 0
";

/// Edits of `PAIRS` that leave rows no one node alone could take.
const EDITS: &[(&str, &str)] = &[
    (
        "const one: int = 1\nconst two: int = 1\n",
        "const uno: int = 1\n",
    ),
    (
        "  | Kind.item → 1\n  | Kind.file → 2\n",
        "  | Kind.page → 5\n  | Kind.file → 6\n  | Kind.item → 7\n",
    ),
];

#[test]
fn rows_in_doubt_go_where_nothing_knows_them_by_their_keys() {
    todo!()
}

/// The files `fair`, a path and its text each, read over the table `ids`.
fn design_of(std: &Std, fair: &[(&str, &str)], ids: Option<DesignText>) -> Design {
    todo!()
}

/// `fair` keyed by fmt, and its ids table.
fn keyed_first(std: &Std, fair: &[(&str, &str)]) -> (Design, DesignText) {
    todo!()
}

/// `fair` over the table `ids` as fmt writes it, with the count of nodes it leaves in doubt
/// where `named` are the keys something names.
fn followed(
    std: &Std,
    fair: &[(&str, &str)],
    ids: &DesignText,
    named: Option<&BTreeSet<NodeKey>>,
) -> (Design, usize) {
    todo!()
}

/// The key of the node written at `at`, a file and a line.
fn key_at(design: &Design, at: &str) -> Option<NodeKey> {
    todo!()
}

#[test]
fn a_key_with_two_takers_goes_to_neither_and_both_are_told() {
    todo!()
}

#[test]
fn a_node_that_moves_with_the_node_above_it_keeps_its_key_from_a_copy() {
    todo!()
}

#[test]
fn a_node_moved_beside_one_of_its_name_leaves_each_its_own_key() {
    todo!()
}
