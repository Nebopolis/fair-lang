use std::path::Path;

use clap::{CommandFactory as _, Parser as _};
use fair_form::Whole;
use fair_os::{Scratch, WholeFile as _};

use super::{Outcome, run};
use crate::cli::Cli;

/// Every command that reads a design, with `@` for the design folder.
const READERS: &[&[&str]] = &[
    &["check", "@"],
    &["fmt", "@"],
    &["fmt", "@", "--check"],
    &["verify", "@"],
    &["surface", "@"],
    &["questions", "@"],
    &["obligations", "@"],
    &["audit", "@"],
    // This crate's manifest stands for a command's output.
    &["view", "v", "Cargo.toml", "--dir", "@"],
    &["costs", "@"],
    &["show", "m", "--dir", "@"],
    &["refs", "m", "--dir", "@"],
    &["interface", "--dir", "@"],
    &["grants", "m", "--dir", "@"],
    &["shape", "@"],
    &["untyped", "@"],
    &["same", "@", "--base", "@"],
    &["poke", "@"],
    &["walk", "@"],
    &["blind", "@", "copy-of-no-design"],
    &["open", "@"],
    &["explain", "m", "--dir", "@"],
    &["profile", "--dir", "@"],
    &["render", "m", "--dir", "@"],
];

const NO_DESIGN_READ: &[&str] = &["reference", "version"];

const DESIGN: &str = "\
# fair 1.0
enum st = idle | busy
enum ev = go
record item { state: st }
var it: item
machine m over it.state on ev initial idle terminal busy otherwise refuse
  idle on go → busy
";

fn write(at: &Path, text: &str) {
    todo!()
}

/// Whether the command passed, with what it printed, or why it did not run,
/// after what it said of that.
fn fair(words: &[&str], dir: &Path) -> Result<(bool, String), String> {
    todo!()
}

#[test]
fn every_command_that_reads_a_design_refuses_a_folder_that_holds_none() {
    todo!()
}

#[test]
fn a_command_that_leaves_a_file_out_names_it_and_does_not_pass() {
    todo!()
}

#[test]
fn a_command_that_read_a_design_says_how_much() {
    todo!()
}

#[test]
fn an_argument_that_matches_nothing_is_refused() {
    todo!()
}

/// A design in a folder of its own that adds `more` to [`DESIGN`], with the folder that holds it.
fn design_with(more: &str) -> (Scratch, std::path::PathBuf) {
    todo!()
}

#[test]
fn a_verify_that_rejects_unregistered_deliverables_fails_on_one() {
    todo!()
}

#[test]
fn coverage_is_required_only_of_what_can_cover() {
    todo!()
}

#[test]
fn a_probe_that_did_not_run_covers_no_node() {
    todo!()
}

#[test]
fn a_verify_says_nothing_of_a_design_with_a_file_that_does_not_read() {
    todo!()
}

#[test]
fn what_reads_a_machine_is_refused_with_z3_too() {
    todo!()
}

#[test]
fn a_scoped_check_fails_on_what_lies_below_its_folder_and_on_a_file_left_out() {
    todo!()
}

#[test]
fn a_row_of_the_ids_table_that_does_not_read_is_neither_lost_nor_passed_over() {
    todo!()
}
