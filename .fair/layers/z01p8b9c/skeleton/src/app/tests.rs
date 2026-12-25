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
    &["view", "v", "-", "--dir", "@"],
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
