//! What the library's natives compute, read over std as it ships.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;
use std::sync::Arc;

use fair_base::{FolderPath, Name};
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered;
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, Evaluated};

/// `text`, after the file's first line, as the one file `a/x.fair` of a
/// design modelled over shipped std, interpreted with std's natives.
fn design(text: &str) -> Interpreted {
    todo!()
}

/// The value of the const `name` of the folder `a` of the design `within`
/// interprets.
fn value_of(within: &Interpreted, constant: &str) -> Evaluated {
    todo!()
}

#[test]
fn the_path_of_a_file_under_a_dir_is_the_dir_path_joined_with_its_own() {
    todo!()
}

#[test]
fn a_name_is_spelled_as_the_wire_case_its_holder_carries_spells_it() {
    todo!()
}

#[derive(Debug)]
struct StubDelivered {
    group: FolderPath,
    public_member: FolderPath,
    private_member: FolderPath,
}

impl Delivered for StubDelivered {
    fn group_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        todo!()
    }

    fn member_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        todo!()
    }

    fn public_of(&self, group: &FolderPath) -> Vec<&FolderPath> {
        todo!()
    }
}

#[test]
fn deliver_natives_report_folders_imports_and_deliverables() {
    todo!()
}
