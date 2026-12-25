//! Unit tests of internal `fair-sema` formatting and helpers.

mod words;

use std::collections::BTreeSet;
use std::sync::Arc;

use fair_base::FolderPath;
use fair_syntax::{ConstDecl, FileIds, Language, NodeRef, Parsed};

use crate::form::Goes;
use crate::model::machine::{Frame, Guard, Step, StepBy};
use crate::model::place::{Place, Reach, Root};

fn sample_node() -> NodeRef {
    todo!()
}

fn step_with(to: Goes, writes: Reach) -> Step {
    todo!()
}

#[test]
fn a_step_that_writes_nothing_keeps_every_place() {
    todo!()
}

#[test]
fn named_calls_skip_locals_puns_fields_and_parameterized_functions() {
    todo!()
}
