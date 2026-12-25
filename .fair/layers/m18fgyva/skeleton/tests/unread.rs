//! What a checker answers for a machine that rests on an error of its design.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Kinds, Std};
use fair_model::{BuiltinChecker, CheckOutcome, check_design};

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

/// What the search answers for each machine of the door design with `old` written as `new`.
fn answers(std: &Std, old: &str, new: &str) -> Vec<(String, CheckOutcome)> {
    todo!()
}

#[test]
fn a_machine_that_rests_on_an_error_is_told_and_never_passes() {
    todo!()
}
