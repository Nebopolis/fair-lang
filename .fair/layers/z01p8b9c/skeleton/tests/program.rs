//! What the built `fair` says where the machine it runs on lacks something.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fair_form::Whole;
use fair_os::{By, Disk, End, Exit, Processes, Run, Runner as _, Scratch, WholeFile as _};

const DESIGN: &str = "\
# fair 1.0
enum st = idle | busy
enum ev = go
record item { state: st }
var it: item
machine m over it.state on ev initial idle terminal busy otherwise refuse
  idle on go → busy
rule r for m must when state = busy then state ≠ idle
";

fn write(at: &Path, text: &str) {
    todo!()
}

/// A design folder below `scratch`.
fn design(scratch: &Scratch) -> PathBuf {
    todo!()
}

fn ended(command: Command) -> End {
    todo!()
}

/// The code its program exited with.
fn code(end: &End) -> Option<i32> {
    todo!()
}

/// How `fair` ends with `words`, where the programs in the folder `path` are the only ones.
fn fair(words: &[&str], path: &Path) -> (Option<i32>, String) {
    todo!()
}

#[test]
fn a_verify_that_asks_tlc_fails_where_tlc_does_not_run() {
    todo!()
}

#[test]
fn an_emit_counts_each_script_it_keeps_for_z3() {
    todo!()
}

#[test]
fn a_verify_stops_at_an_error_of_the_design() {
    todo!()
}

#[test]
fn a_verify_fails_where_a_search_stops_at_its_limit() {
    todo!()
}

#[test]
fn a_strict_verify_fails_on_an_unknown_kind_with_no_machine_there() {
    todo!()
}

/// `/dev/full` takes no byte.
#[cfg(target_os = "linux")]
#[test]
fn an_answer_that_cannot_be_written_does_not_pass() {
    todo!()
}
