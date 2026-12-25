//! The crate's promises, at its public interface.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use crate::{EntrySet, FoundPath};
use fair_base::{
    Decimal, DeliverablePlace, DesignFile, DesignHome, DesignPath, Digits, FolderPath, KeptFolder,
    Name, NamedPath, OutOfRange, PartKey, Refusing, RepoDir, RepoEntry, RepoPath, Sign, Word as _,
};

/// The digits `text` writes, each of `0` to `9`.
fn digits(text: &str) -> Result<Digits, OutOfRange> {
    todo!()
}

/// The number written as `whole`, `.fraction` and `e-exponent`.
fn written(whole: &str, fraction: Option<&str>, exponent: Option<&str>) -> Decimal {
    todo!()
}

#[test]
fn a_literal_keeps_how_it_is_written() {
    todo!()
}

#[test]
fn a_nonzero_alias_preserves_its_sign_and_width() {
    todo!()
}

#[test]
fn a_name_is_a_word_that_starts_with_a_letter_and_shows_bare() {
    todo!()
}

#[test]
fn every_place_of_a_design_is_a_repository_path_that_holds_the_step_rule() {
    todo!()
}

#[test]
fn a_directory_lists_the_files_under_it_and_no_file_beside_it() {
    todo!()
}

#[test]
fn a_deliverable_lies_outside_the_kept_folders_except_an_ephemeral_plain_folder_under_the_shared() {
    todo!()
}

#[test]
fn a_deliverable_lies_outside_its_designs_own_folder_wherever_that_sits() {
    todo!()
}

#[test]
fn kept_folder_of_dir_checks_design_and_shared() {
    todo!()
}

/// A part's name as a store keys it: its tag's word, and a task's number after a slash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, fair_base::Variants)]
#[variants(spelled(sep = "/", what = "part"))]
enum Part {
    Tip,
    Task(u32),
}

/// A part of a change, the change's number and the part apart by a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, fair_base::Spelled)]
#[spelled(sep = " ", what = "part of a change")]
struct PartOf {
    change: u32,
    part: Part,
}

#[test]
fn a_spelled_value_reads_back_the_text_it_shows_and_no_other() {
    todo!()
}

/// Words by this crate, `see ` then the file `src/a⟦b⟧.rs` and the node `jobs.store` cited, with a literal `⟦` in the text.
fn cited_words() -> fair_base::CrateWords {
    todo!()
}

#[test]
fn words_read_back_from_their_marked_form_with_each_reference_typed() {
    todo!()
}

#[test]
fn words_read_plainly_set_each_reference_off_as_code() {
    todo!()
}

#[test]
fn generic_parts_walks_every_type_parameter_unless_opted_out_as_version() {
    todo!()
}
