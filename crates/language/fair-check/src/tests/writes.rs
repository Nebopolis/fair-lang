//! The words of the places a call writes: each field read of a root is named,
//! and an effect's `reads` list is checked against what it reads before the step.

use super::Design;
use fair_base::Plainly;
use fair_types::codes::TypesCode;

fn write_findings(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .filter(|shown| shown.code() == TypesCode::Writes.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect()
}

#[test]
fn two_places_that_end_in_one_field_are_both_named() {
    let text = "record leaf { n: int }\nrecord pair { from: leaf, to: leaf }\n\
        effect inner(p: pair) writes p.from.n, p.to.n\n\
        effect short(p: pair) do inner(p)\n";
    let said = write_findings(text);
    let all = said.join("\n");
    assert!(
        all.contains("`a.leaf.n` of `a.pair.from` of `a.short.p`"),
        "{all}"
    );
    assert!(
        all.contains("`a.leaf.n` of `a.pair.to` of `a.short.p`"),
        "{all}"
    );
}

#[test]
fn effect_reads_allows_writes_params_now_and_bodyless_effects() {
    let text = "\
enum ev = login_picked
var config: int
var totals: int
var logins: list[int]
var stamp: time
var extra: int
effect add_figures(f: int) reads config writes totals
  rule r_totaled must then totals' := totals + f + config
effect pick_login reads logins
  rule r_pick_sent must then (length(logins) > 0 ⇒ send(login_picked))
effect record_time reads config writes stamp
  rule r_stamp must then stamp' := now + 1s ∧ config > 0
effect no_reads writes totals
  rule r_no_reads must then totals' := extra
effect abstract_reads reads extra
effect both_lists reads totals writes totals
  rule r_both must then totals' := totals + 1
";
    let said = write_findings(text);
    assert!(
        said.is_empty(),
        "expected no reads/writes findings: {said:#?}"
    );
}

#[test]
fn effect_reads_reports_omitted_by_rule_argument_and_call_and_unused() {
    let text = "\
record box { x: int, y: int }
var a: int
var b: int
var c: int
var d: box
fn add_c(v: int) → int = v + c
effect put(v: int) writes b
  rule r_put must then b' := v
effect leaf(p: box) writes b
  rule r_leaf must then b' := p.x
effect mid(q: box) writes b do leaf(q)
effect by_rule reads a writes b
  rule r_rule must then b' := add_c(a)
effect by_arg reads a writes b do put(a + c)
effect by_call reads d.y writes b do mid(d)
effect prime_only reads a, b writes b
  rule r_prime must then b' := a
";
    let said = write_findings(text);
    let all = said.join("\n");
    assert!(
        said.iter().any(|m| m.contains("this rule reads `a.c`")),
        "expected rule read of c through function: {all}"
    );
    assert!(
        said.iter()
            .any(|m| m.contains("an argument of `a.put` reads `a.c`")),
        "expected argument read of c: {all}"
    );
    assert!(
        said.iter()
            .any(|m| m.contains("this call of `a.mid` reads `a.box.x` of `a.d`")),
        "expected call read of d.x through mid -> leaf: {all}"
    );
    assert!(
        said.iter()
            .any(|m| m.contains("lists `a.box.y` of `a.d` in `reads`, which it does not read")),
        "expected unused read d.y: {all}"
    );
    assert!(
        said.iter()
            .any(|m| m.contains("lists `a.b` in `reads`, which it does not read")),
        "expected unused read b when only b' is primed: {all}"
    );
    assert_eq!(said.len(), 5, "expected exactly 5 findings: {said:#?}");
}

#[test]
fn effect_reads_path_coverage_matches_writes() {
    let text = "\
record box { x: int, y: int }
var d: box
var out: int
effect whole_covers_part reads d writes out
  rule r_part must then out' := d.x
effect part_omits_whole reads d.x writes out
  rule r_whole must then out' := d.x + d.y
";
    let said = write_findings(text);
    assert_eq!(said.len(), 1, "expected only d.y omitted: {said:#?}");
    assert!(
        said[0].contains("this rule reads `a.box.y` of `a.d`"),
        "{said:#?}"
    );
}
