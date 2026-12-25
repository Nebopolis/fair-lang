//! The case oracle: each case's findings differ from the old core's, in
//! `expected-old.txt`, by severity, code and line only as
//! `cases-oracle.tsv` explains, and each row of the table explains a
//! difference.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fair_base::{DesignFile, Spelt};
use fair_form::Whole;
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std, fixture};
use fair_os::Disk;

/// The text of the test's own file at `path`, the table or a case's old output.
fn text(path: &Path) -> String {
    todo!()
}

/// A finding as the oracle compares it: `severity[code]` and `file:line`.
type OracleSet = BTreeSet<(String, String)>;

/// A kind of difference: the case, the side (`-` the old core's alone,
/// `+` the new core's alone) and `severity[code]`.
type Difference = (String, String, String);

/// Reads every design file under `root` into `files`, by its path from `root`.
fn read(root: &Path, files: &mut DesignFiles) {
    todo!()
}

/// What the new core finds of the design in `dir`.
fn found(std: &Std, dir: &Path) -> OracleSet {
    todo!()
}

/// What the old core found, as its expected output states it.
fn expected(text: &str) -> OracleSet {
    todo!()
}

#[test]
fn each_case_differs_from_the_old_core_only_as_the_table_explains() {
    todo!()
}
