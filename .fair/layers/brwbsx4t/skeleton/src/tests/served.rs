//! Whether the rules that serve an op of a component, which say what its step
//! does, can all hold where the step is taken.

use super::Design;
use crate::codes::{CheckerCode, StepsCode};
use fair_base::{DeclaredCode, Plainly};

/// A component whose rules serve each op of an interface: `Clash` with rules
/// that contradict, `Twice` with two calls that write one place, `Unsaid` with
/// what a function of no body gives, and `Either` with an answer of two types.
const SERVED: &str = "\
use std.observed
enum st = idle | busy
enum ev = go
record page { rows: int }
interface Desk
  op Clash(int) → bool
  op Twice(int) → bool
  op Unsaid(int) → bool
  op Either(int) → page | refused { left: int }
fn level(v: int) → int
component outside
  via observed.outside
component post
  var total: int
  var kept: int
  var s: st
  machine m over s on ev initial idle otherwise stay
    idle on go → busy
  effect put(v: int) writes total
    rule r_put must then total' = v
  effect keep(v: int) writes kept
    rule r_keep must then kept' = level(v) + v
  rule r_low must when Desk.Clash then total' < input
  rule r_high must when Desk.Clash then total' > input
  rule r_one must when Desk.Twice then put(input)
  rule r_two must when Desk.Twice then put(input + 1)
  rule r_unsaid must when Desk.Unsaid then keep(input)
  rule r_page must when Desk.Either ∧ answer ∈ page then answer.rows ≤ 50
flow outside → post { go, Desk.Clash, Desk.Twice, Desk.Unsaid, Desk.Either }
";

/// The words of each finding of `code`.
fn said(code: &'static DeclaredCode) -> Vec<String> {
    todo!()
}

#[test]
fn an_op_whose_rules_cannot_all_hold_breaks_at_its_step() {
    todo!()
}

#[test]
fn an_op_that_some_values_of_what_the_design_leaves_open_let_be_taken_is_decided() {
    todo!()
}
