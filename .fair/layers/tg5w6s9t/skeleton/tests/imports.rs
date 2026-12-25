//! A project imported whole: its folders, what they export, and the check of
//! the parts another design rests on.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, Name, NodePath};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TEAM: &str = "# fair
pub type rota = int where 4 ≤ self ∧ self ≤ 6
fn hidden(n: rota) → int = n
";

const REST: &str = "# fair
use team { rota }
pub fn spare(n: rota) → int = n - 4
  rule never_empty must then result ≥ 1
pub fn doubled(n: team.rota) → int = n + n
  rule grows must then result ≥ n
";

const LIBRARY: [(&str, &str); 3] = [
    ("project.fair", "# fair 1.0\n"),
    ("team/team.fair", TEAM),
    ("rest/rest.fair", REST),
];

fn std() -> Std {
    todo!()
}

fn people() -> Name {
    todo!()
}

fn path(text: &str) -> DesignPath {
    todo!()
}

fn design(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

fn importing(library: &[(&str, &str)], text: &str) -> Design {
    todo!()
}

fn failing(design: &Design) -> Vec<String> {
    todo!()
}

fn named(paths: &[&str]) -> BTreeSet<NodePath> {
    todo!()
}

#[test]
fn an_imported_project_keeps_its_folders_and_reads_its_own_names() {
    todo!()
}

#[test]
fn a_node_an_imported_folder_does_not_export_is_not_seen() {
    todo!()
}

#[test]
fn a_broken_claim_is_found_for_a_reader_of_its_node_alone() {
    todo!()
}

#[test]
fn a_rule_that_states_an_open_function_is_checked_for_its_readers_alone() {
    todo!()
}

#[test]
fn a_false_law_is_found_for_every_reader() {
    todo!()
}
