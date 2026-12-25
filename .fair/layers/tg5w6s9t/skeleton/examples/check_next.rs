//! Loads folders of design files in the new syntax and checks each
//! through the facade: `cargo run -p fair-lang --example check_next --
//! DIR…`. For each folder it prints what the ledger says of each goal,
//! each finding with its key, marked `UNREAD` where the key's text does
//! not read back to it, each open item, then the findings by kind and by
//! code and the ledger's rows by what became of them.
#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use fair_base::{DesignFile, Spelt};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std};
use fair_os::{Disk, Env};

/// Reads every design file under `root` into `files`, by its path from `root`.
fn read(root: &Path, files: &mut DesignFiles) -> Result<(), String> {
    todo!()
}

/// Counts as one line.
fn line(counts: &BTreeMap<String, usize>) -> String {
    todo!()
}

/// Checks `design`, and prints what the ledger says of each goal, each
/// finding with its key, each open item, and the counts. Whether it
/// found no error.
fn check(design: &Design) -> bool {
    todo!()
}

/// Std loaded over the language's test kinds, as the cases are written.
fn loaded() -> Result<Std, String> {
    todo!()
}

fn main() -> ExitCode {
    todo!()
}
