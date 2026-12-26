//! What each check answers for the machines of a design with an error.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Kinds, Std};
use fair_model::{
    BuiltinChecker, CheckOutcome, ProductOutcome, TraceActions, TraceMismatchKind, check_design,
    check_interacting_products, covering_traces, lower_design, trace_report,
};

const DOOR: &str = "\
# fair 1.0
use std.observed { observed }
enum door_state = closed | open | locked
enum door_event = unlatch via observed | shut via observed | bolt via observed
record door { state: door_state, uses: (int where self ≥ 0) = 0 }
var front: door
const most: int = 3
fn limit → int = most
effect used writes uses
  rule r_used must then uses' = uses + 1
machine door_life over front.state on door_event initial closed terminal locked otherwise stay
  closed on unlatch when uses < limit() → open do used
  closed on bolt → locked
  open on shut → closed
rule r_open for door_life must when state = open then state ≠ locked
";

fn std() -> Std {
    todo!()
}

/// The door design with `old` written as `new`.
fn door(std: &Std, old: &str, new: &str) -> Design {
    todo!()
}

/// What the search answers for each machine of `design`.
fn answers(design: &Design) -> Vec<(String, CheckOutcome)> {
    todo!()
}

#[test]
fn a_machine_of_a_design_with_an_error_is_told_and_never_passes() {
    todo!()
}

#[test]
fn a_node_with_no_key_is_no_error_of_a_machine() {
    todo!()
}

#[test]
fn no_trace_and_no_product_is_right_for_a_machine_with_an_error() {
    todo!()
}
