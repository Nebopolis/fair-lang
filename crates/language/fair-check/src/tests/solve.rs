//! What the solver decides of a refinement that evaluation leaves open:
//! a proof, a break whose values evaluation confirms, and a form it has no
//! theory for, each as the prover says it.

use super::{Decided, Decision, Design, Outcome, Read, find};
use crate::codes::ModelCode;
use fair_interp::eval::Eval;
use fair_lang_base::Rational;
use fair_sema::model::declared::kind;
use fair_sema::model::value::ModelValue;

/// What was decided of each row of the ledger the checks
/// write for `design`, the one file of a design.
fn verdicts(design: &Design) -> Vec<Decided<'_>> {
    assert_eq!(design.diags().into_iter().count(), 0, "the design is clean");
    let checked = design.checked();
    let rows = checked
        .ledger
        .rows()
        .iter()
        .filter(|row| row.asked_under() != ModelCode::Undecided.declared())
        .filter_map(|row| match row.outcome() {
            Outcome::Asked { decided, .. } => Some(decided.clone()),
            Outcome::Held { .. } | Outcome::NotAsked(_) => None,
        });
    rows.collect()
}

#[test]
fn the_solver_proves_a_refinement_from_a_fact_it_names() {
    let text = "type pos = int where self > 0\n\
        fn less(n: int) → pos\n  | _ when n > 2 → n - 1\n  | _ → 1\n";
    let design = Design::load(text);
    let rows = verdicts(&design);
    assert!(!rows.is_empty(), "the design asks refinement goals");
    assert!(
        rows.iter()
            .all(|decided| decided.decision() == Decision::Holds),
        "the solver proves the guarded case: {rows:?}"
    );
}

#[test]
fn the_solver_breaks_a_refinement_with_values_evaluation_confirms() {
    let text = "type pos = int where self > 0\n\
        fn below(n: int) → pos\n  | _ when n < 5 → n\n  | _ → 1\n";
    let design = Design::load(text);
    let rows = verdicts(&design);
    let broken = rows.iter().find_map(Read::shown);
    let shown = broken.expect("the solver breaks the case under 5");
    assert!(shown.contains(" breaks the refinement "), "{shown}");
    let (value, read) = shown
        .split_once(" where `")
        .expect("the value and what `n` reads");
    let read = (read.split_once("n` = "))
        .and_then(|(_, read)| read.split([' ', ',']).next())
        .expect("what `n` reads");
    assert_eq!(value, read, "the witness gives `n` as the value asked");
    let n: i128 = value.parse().expect("an int");
    let below = find::<kind::Fn>(design.modelled(), "below");
    let mut eval = Eval::over(design.interpreted());
    let n = ModelValue::num(design.modelled(), Rational::from(n));
    let asks = below.result_asks();
    let [ask] = asks.as_slice() else {
        panic!("one refinement asked of `pos`: {asks:?}");
    };
    assert_eq!(eval.refines(ask, n.clone()), Ok(false), "n = {n:?}");
}

/// Checks that every non-model goal of `design` holds, returning them.
fn proved(design: &Design) -> Vec<Decided<'_>> {
    let rows = verdicts(design);
    assert!(!rows.is_empty(), "the design asks goals");
    assert!(
        rows.iter()
            .all(|decided| decided.decision() == Decision::Holds),
        "the solver proves the goal: {rows:?}"
    );
    rows
}

#[test]
fn a_proof_names_the_law_it_used() {
    let design = Design::load(
        "type pos = int where self > 0\n\
        fn area(a: int, b: int) → pos\n  | _, _ when a > 0 ∧ b > 0 → a × b\n  | _, _ → 1\n",
    );
    let rows = proved(&design);
    assert!(
        rows.iter().any(|decided| !decided.laws().is_empty()),
        "{rows:?}"
    );
}

#[test]
fn a_goal_over_paths_is_proved_with_a_path_law() {
    let design = Design::load(
        "use std.paths { base_name, join_path, path }\n\
        type based = path where base_name(self) ≠ \"\"\n\
        fn put(p: path) → based = join_path(p, \"b\")\n",
    );
    let rows = proved(&design);
    assert!(
        rows.iter().any(|decided| !decided.laws().is_empty()),
        "{rows:?}"
    );
}

#[test]
fn the_collections_theory_decides_a_set_goal() {
    proved(&Design::load(
        "type within = set[int] where self ⊆ {1, 2, 3}\n\
        fn clip(s: set[int]) → within = s ∩ {1, 2}\n",
    ));
}

#[test]
fn a_match_is_decided_by_its_cases() {
    proved(&Design::load(
        "type pos = int where self > 0\n\
        fn size(n: int) → pos = (\n  match (n > 0)\n  | true → n\n  | false → 1 - n\n)\n",
    ));
}

#[test]
fn a_map_taken_whole_is_decided() {
    let text = "type filled = map[int, int] where self ≠ {}\n\
        fn kept(l: map[int, int]) → filled = l\n";
    let design = Design::load(text);
    let decided = one_verdict(&design);
    assert_eq!(decided.decision(), Decision::Breaks, "{decided:?}");
}

/// What was decided of the one goal the checks ask of `design`, apart from
/// contract-inhabitance goals.
fn one_verdict(design: &Design) -> Decided<'_> {
    let rows: Vec<_> = verdicts(design)
        .into_iter()
        .filter(|decided| !decided.is_of_a_contract())
        .collect();
    let [decided] = &rows[..] else {
        panic!("one goal, not {rows:?}");
    };
    decided.clone()
}

#[test]
fn a_break_through_a_callee_the_solver_cannot_read_is_undecided() {
    let text = "type pos = int where self > 0\n\
        fn one(x: int) → int\n\
        fn g(x: int) → pos = one(x)\n";
    let design = Design::load(text);
    let decided = one_verdict(&design);
    assert_eq!(decided.decision(), Decision::Undecided, "{decided:?}");
}

#[test]
fn a_const_out_of_range_is_undecided() {
    let text = "type pos = int where self > 0\n\
        const big: int = 170141183460469231731687303715884105727 + 1\n\
        const m: pos = big\n";
    let design = Design::load(text);
    let decided = one_verdict(&design);
    assert_eq!(decided.decision(), Decision::Undecided, "{decided:?}");
    let words = fair_base::Plainly(&decided.words()).to_string();
    let said = "not decided whether a value keeps the refinement `a.pos` states, \
        which the const `a.m` asks: evaluation does not compute it:";
    assert!(words.starts_with(said), "{words}");
}

#[test]
fn a_case_under_a_guard_that_stops_does_not_break_what_its_value_is_asked() {
    // The list holds 100 members, so the guard is false and `0` is never given.
    let members = vec!["1"; 100].join(", ");
    let text = format!(
        "type pos = int where self > 0\n\
        const l: list[int] = [{members}]\n\
        fn len(xs: list[int]) → int\n  | [] → 0\n  | [_, ...@r] → 1 + len(r)\n\
        fn g(n: int) → pos\n  | _ when len(l) < 100 → 0\n  | _ → 1\n"
    );
    let design = Design::load(&text);
    let rows = verdicts(&design);
    assert!(
        rows.iter()
            .all(|decided| decided.decision() != Decision::Breaks),
        "no value of g breaks pos: {rows:?}"
    );
}

#[test]
fn a_case_under_a_guard_stated_false_does_not_break_what_its_value_is_asked() {
    let text = "type pos = int where self > 0\n\
        const b: bool = ? where result = false\n\
        fn g(n: int) → pos\n  | _ when b → 0\n  | _ → 1\n";
    let design = Design::load(text);
    let rows = verdicts(&design);
    assert!(
        rows.iter()
            .all(|decided| decided.decision() != Decision::Breaks),
        "no value of g breaks pos: {rows:?}"
    );
}

/// What is decided of the one goal `guard` leaves, with `before` declared.
fn under_guard(before: &str, guard: &str, value: &str) -> Vec<Decision> {
    let text = format!(
        "type pos = int where self > 0\n{before}\
        fn g(n: int) → pos\n  | _ when {guard} → {value}\n  | _ → 1\n"
    );
    let design = Design::load(&text);
    verdicts(&design).iter().map(Decided::decision).collect()
}

#[test]
fn a_case_under_a_guard_that_may_hold_breaks_what_its_value_is_asked() {
    let open = under_guard("const b: bool = ?\n", "b", "0");
    assert!(open.contains(&Decision::Breaks), "{open:?}");
    let some = under_guard(
        "fn p(n: int) → bool = ? where result ⇒ n < 5\n",
        "p(n)",
        "n",
    );
    assert!(some.contains(&Decision::Breaks), "{some:?}");
}

#[test]
fn a_case_under_a_guard_of_no_body_is_undecided() {
    for value in ["0", "n"] {
        let decided = under_guard("fn p(n: int) → bool\n", "p(n)", value);
        assert!(
            decided.contains(&Decision::Undecided) && !decided.contains(&Decision::Breaks),
            "{value}: {decided:?}"
        );
    }
}

#[test]
fn a_goal_under_a_binder_assumes_its_member_is_in_its_domain() {
    let text = "type pos = int where self > 0\n\
        fn need(p: pos) → int = p\n\
        const s: set[int] = {1, 2}\n\
        const ok: bool = ∀ x ∈ s · need(x) > 0\n";
    let design = Design::load(text);
    let decided = one_verdict(&design);
    assert_eq!(decided.decision(), Decision::Holds, "{decided:?}");
}

#[test]
fn lowered_is_inequality_non_membership_and_type_membership_hold_on_open_operands() {
    proved(&Design::load(
        "type pos = int where self > 0\n\
        enum maybe = some { y: int } | absent\n\
        fn from_is(x: maybe) → pos\n  | _ when x is some { @y } ∧ y > 3 → y\n  | _ → 1\n",
    ));
    proved(&Design::load(
        "type pos = int where self > 0\n\
        fn nonzero_nonneg(n: int) → pos\n  | _ when n ≥ 0 ∧ n ≠ 0 → n\n  | _ → 1\n",
    ));
    proved(&Design::load(
        "type above_one = int where self > 1\n\
        fn without_one(s: set[int], x: int) → above_one\n  \
        | _, _ when s ⊆ {1, 2, 3} ∧ 1 ∉ s ∧ x ∈ s → x\n  | _, _ → 2\n",
    ));
    proved(&Design::load(
        "enum phase = init | active | done\n  subset live = init | active\n\
        type live_phase = phase where self ≠ done\n\
        fn kept_live(p: phase) → live_phase\n  | _ when p ∈ live → p\n  | _ → init\n",
    ));
    proved(&Design::load(
        "type pos = int where self > 0\n\
        type tagged = pos ∪ text\n\
        fn in_tagged(n: int) → pos\n  | _ when n ∈ tagged → n\n  | _ → 1\n",
    ));
}
