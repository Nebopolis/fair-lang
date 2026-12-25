//! What a design declares for a host to read: its deliverables with their
//! scopes and checks, the holds with what each selects, and the accepts read
//! against the declared codes.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{
    DeclaredCode, DesignFile, DesignHome, DesignPath, FolderPath, Located, RepoDir, StatedAt,
    StatedFinding, StatedSubject, TextFile,
};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{CheckName, CodeFolder, Declarations, Design, DesignText, Std, fixture};

fn design_text(text: &str) -> DesignText {
    todo!()
}

/// The test's own words `text`, as a stating crate's.
fn stating(text: &str) -> fair_lang::FindingWords {
    todo!()
}

/// Std loaded over the language's test kinds and the kinds of finding `codes`.
fn std_with(codes: Vec<&'static [&'static DeclaredCode]>) -> Std {
    todo!()
}

/// The design of `files`, each a path under the design folder and its text, with
/// no ids table.
fn unkeyed(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

/// The design of `files` with the ids table fmt mints for it, so each
/// deliverable has its key.
fn load(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

/// The codes of each finding the design's check gives, but for the ids table's.
fn codes(design: &Design) -> Vec<String> {
    todo!()
}

/// The folder at `path` under the design folder.
fn folder(path: &str) -> FolderPath {
    todo!()
}

#[test]
fn deliverables_resolve_on_their_folders_and_a_check_belongs_to_the_nearest() {
    todo!()
}

/// A kind whose deliverables ship a folder ties name nothing of, derived from the parts of the design they cover.
static SUITE: fair_lang::KindDecl<fair_lang::PlainFolder, fair_lang::Covering> =
    fair_lang::KindDecl {
        name: fair_base::fixed!(fair_lang::KindName, "suite"),
        about: "a folder of files derived from the parts of the design it covers",
        fields: &[],
        scope: fair_lang::Covering,
        form: fair_lang::PlainFolder,
        codes: &[],
    };

#[test]
fn the_uncoded_entries_are_each_page_and_each_covering_plain_folder_not_ephemeral_and_an_ephemeral_page_stays()
 {
     todo!()
 }

/// The codes a docs target states, as a target declares them.
#[derive(Clone, Copy, Debug, fair_base::Codes)]
#[codes(word = "docs")]
enum DocsCode {
    /// A page that states what its design no longer does.
    #[codes(code = "stale", severity = Warning)]
    Stale,
}

/// Each finding of the check of `files`, but for the ids table's, as its report line without its place, and whether any fails the check.
fn lines(files: &[(&str, &str)]) -> (Vec<String>, bool) {
    todo!()
}

#[test]
fn a_stated_finding_with_an_undeclared_code_becomes_an_undeclared_finding() {
    todo!()
}

#[test]
fn a_stated_row_finding_keeps_its_key_when_its_line_moves() {
    todo!()
}

#[test]
fn a_page_whose_path_names_no_markdown_file_is_left_out() {
    todo!()
}

#[test]
fn a_section_and_a_record_sharing_a_name_give_one_error_the_uses_rest_on() {
    todo!()
}

#[test]
fn a_field_pattern_over_a_record_declared_twice_gives_no_missing_member() {
    todo!()
}

#[test]
fn a_field_read_by_an_effect_a_machine_of_a_failed_instance_reaches_rests_on_its_error() {
    todo!()
}

#[test]
fn a_keyword_where_a_name_reads_says_how_to_write_it_as_a_name() {
    todo!()
}

#[test]
fn a_crate_path_climbing_above_the_repository_says_where_it_leads() {
    todo!()
}

/// The design of `files` whose folder sits at `home`, with its report
/// lines, but for the ids table's, and the folder each crate ships, in path
/// order.
fn lying_at(home: &str, files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    todo!()
}

#[test]
fn a_deliverables_path_is_read_from_the_design_folder_wherever_it_sits() {
    todo!()
}

#[test]
fn a_finding_of_a_design_below_the_top_names_its_file_from_the_top() {
    todo!()
}

#[test]
fn a_findings_design_file_has_its_path_from_the_top() {
    todo!()
}

#[test]
fn a_deliverable_in_its_designs_own_folder_below_the_top_is_left_out() {
    todo!()
}

#[test]
fn an_edit_of_a_design_below_the_top_keeps_its_folder() {
    todo!()
}

#[test]
fn named_code_deliverables_split_one_conceptual_folder() {
    todo!()
}

#[test]
fn a_check_field_reads_the_kinds_and_codes_it_names() {
    todo!()
}

#[test]
fn a_check_field_entry_that_names_no_check_is_a_names_check_finding() {
    todo!()
}

#[test]
fn a_check_whose_program_does_not_compute_is_not_dropped_in_silence() {
    todo!()
}

#[test]
fn project_fair_requires_exact_language_version_and_child_files_stay_plain() {
    todo!()
}
