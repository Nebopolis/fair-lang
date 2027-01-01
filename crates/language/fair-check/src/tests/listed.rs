//! What a rule says of the calls its body makes: a `do` list holds each call
//! that a rule beside it names, and calls without one are asked for an order
//! only where it changes what the design states.

use super::Design;
use crate::codes::StepsCode;
use fair_base::{DeclaredCode, Plainly};
use fair_types::codes::TypesCode;

/// A machine whose event `go_*` calls the effect of that name, over two files
/// and two fields.
const STEPS: &str = "\
use std.store
enum st = idle | busy
enum ev = go_left_out | go_deeper | go_denied | go_files | go_flagged | go_told | go_filled | go_saved | go_twice
store.file fa { path = \"a.txt\", holds = text }
store.file fb { path = \"b.txt\", holds = text }
record task { state: st, ok: bool, was: bool }
machine m over task.state on ev initial idle otherwise stay
  idle on go_left_out → busy do left_out
  idle on go_deeper → busy do deeper
  idle on go_denied → busy do denied
  idle on go_files → busy do files
  idle on go_flagged → busy do flagged
  idle on go_told → busy do told
  idle on go_filled → busy do filled
  idle on go_saved → busy do saved
  idle on go_twice → busy do twice
effect mark(v: bool) writes ok
  rule r_mark must then ok' := v
effect save writes was
  rule r_save must then was' := ok
effect fill(f: store.file[text, text], v: text) writes f
  rule r_fill must then store.content(f') := v
effect listed writes ok, was do mark(true), save
effect left_out writes ok, was do mark(true)
  rule r_left must then mark(true) ∧ save()
effect deeper writes ok, was do listed
  rule r_deeper must then save() ∧ mark(true)
effect denied writes ok do mark(true)
  rule r_denied must then ¬ mark(false) ∧ ¬ save()
effect files writes fa, fb
  rule r_files must then ∀ f ∈ { fa, fb } · fill(f, \"x\")
effect flagged writes ok, fa, fb
  rule r_flagged must then mark(true) ∧ (∀ f ∈ { fa, fb } · fill(f, \"x\"))
fn heard(v: bool) → bool
effect hear writes was
  rule r_hear must then was' := heard(true)
effect told writes ok, was
  rule r_told must then mark(true) ∧ hear()
effect fill_one writes fa
  rule r_fill_one must then fill(fa, \"x\")
effect filled writes ok, fa
  rule r_filled must then mark(true) ∧ fill_one()
effect saved writes ok, was
  rule r_saved must then mark(true) ∧ save()
effect twice writes fa
  rule r_twice must then fill(fa, \"x\") ∧ fill(fa, \"y\")
";

/// The words of each finding of `code`.
fn said(design: &Design, code: &'static DeclaredCode) -> Vec<String> {
    let checked = design.checked();
    let found = checked.findings().filter(|shown| shown.code() == code);
    found
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect()
}

#[test]
fn a_rule_that_names_a_call_its_do_list_leaves_out_is_one_error() {
    let design = Design::load(STEPS);
    assert_eq!(
        said(&design, TypesCode::Calls.declared()),
        [
            "this rule says that `a.save` was called, and the `do` of `a.left_out` does not call \
          it: a rule only states, so list the call in the `do`, where it is made"
        ]
    );
}

#[test]
fn an_order_is_asked_for_only_where_it_changes_what_the_calls_leave() {
    let design = Design::load(STEPS);
    let breaks = said(&design, StepsCode::Breaks.declared());
    let of = |event: &str| breaks.iter().find(|one| one.contains(event));
    assert_eq!(breaks.len(), 2, "{breaks:#?}");
    let saved = of("go_saved").expect("`save` reads what `mark` writes");
    assert!(
        saved.contains(
            "makes both `a.mark`(true) and `a.save`, and what `a.task.ok` holds after them \
             depends on which comes first: list them in a `do`"
        ),
        "{saved}"
    );
    assert!(of("go_twice").is_some(), "{breaks:#?}");
}
