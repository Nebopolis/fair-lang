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
    rule r_put must then total' := v
  effect keep(v: int) writes kept
    rule r_keep must then kept' := level(v) + v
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
    let design = Design::load(SERVED);
    let checked = design.checked();
    let found = checked.findings().filter(|shown| shown.code() == code);
    found
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect()
}

#[test]
fn an_op_whose_rules_cannot_all_hold_breaks_at_its_step() {
    let breaks = said(StepsCode::Breaks.declared());
    assert_eq!(breaks.len(), 2, "{breaks:#?}");
    let of = |op: &str| breaks.iter().find(|one| one.contains(op));
    let clash = of("Desk.Clash").expect("no total is below and above the input");
    let words = "can be taken, and the rules of its op cannot all hold: ";
    assert!(clash.contains(words), "{clash}");
    assert!(
        clash.contains("r_low") && clash.contains("r_high"),
        "{clash}"
    );
    let twice = of("Desk.Twice").expect("nothing says which of the two calls comes last");
    assert!(twice.contains("list them in a `do`"), "{twice}");
}

#[test]
fn an_op_whose_rules_limit_its_answer_and_state_none_is_asked_to_state_it() {
    let undecided = said(StepsCode::Undecided.declared());
    assert_eq!(undecided.len(), 1, "{undecided:#?}");
    let either = undecided.first().expect("one is there");
    let words = "its rules limit answer and none says what that is";
    assert!(
        either.contains("Desk.Either") && either.contains(words),
        "{either}"
    );
    assert_eq!(said(CheckerCode::Fault.declared()), Vec::<String>::new());
}
