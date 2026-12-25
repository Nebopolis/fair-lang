//! Which calls a design's interpretation computes once for every session
//! over it, counted by the deliverables a call reads.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{FolderPath, Name};
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered;
use fair_sema::model::declared::kind;
use fair_value::{EvalValue, Evaluated};

use crate::common::design;

/// Deliverables that place no folder in a group, and count each ask.
#[derive(Debug, Default)]
struct Counted {
    asked: AtomicUsize,
}

impl Delivered for Counted {
    fn group_of(&self, _: &FolderPath) -> Option<&FolderPath> {
        todo!()
    }

    fn member_of(&self, _: &FolderPath) -> Option<&FolderPath> {
        todo!()
    }

    fn public_of(&self, _: &FolderPath) -> Vec<&FolderPath> {
        todo!()
    }
}

/// How many times the deliverables are asked a folder's group while the
/// consts `names` of the design `text` are each evaluated in a session of
/// its own, each of which is true.
fn asked(text: &str, names: &[&str]) -> usize {
    todo!()
}

/// The value of the const `name` in a session of its own.
fn value_of(within: &Interpreted, name: &str) -> Evaluated {
    todo!()
}

#[test]
fn a_call_of_a_declarative_function_at_one_argument_is_computed_once_for_every_session() {
    todo!()
}

#[test]
fn a_function_that_reads_a_var_or_now_is_computed_at_each_call() {
    todo!()
}

#[test]
fn a_records_declared_values_are_evaluated_once_through_the_range_memo() {
    todo!()
}
