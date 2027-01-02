//! What a check says of a design, whichever of its goals is decided first.

use std::fmt::Debug;

use super::{Decision, Design, Goal, ModelCheck, find};
use crate::ProverLimits;
use crate::run::{EachBelow, one_by_one};
use fair_base::Plainly;
use fair_interp::interp::interpreted::Interpreted;
use fair_prove::Holds;
use fair_sema::model::declared::kind;

fn last_to_first(count: usize, one: &(dyn Fn(usize) + Sync)) {
    (0..count).rev().for_each(one);
}

/// What `read` gives of the check of the design `text`: the same with its goals decided in
/// either order.
#[track_caller]
fn in_either_order<T: PartialEq + Debug>(
    text: &str,
    read: impl Fn(&Design, &ModelCheck<'_, Interpreted>) -> T,
) -> T {
    let decided_by = |each: EachBelow| {
        let design = Design::load(text);
        let checked = crate::check_with_limits(&design.interpreted, ProverLimits::defaults(), each)
            .expect("std holds what the checks read");
        read(&design, &checked)
    };
    let said = decided_by(one_by_one);
    assert_eq!(said, decided_by(last_to_first), "first to last, then back");
    said
}

/// Each finding of the design `text`: its code, then its words.
#[track_caller]
fn found(text: &str) -> Vec<String> {
    in_either_order(text, |_, checked| {
        let found = checked.findings();
        let said = found.map(|shown| format!("{} {}", shown.code(), Plainly(&shown.message())));
        said.collect()
    })
}

/// A machine that is warm once it reads a heat of which `guard` holds, beside what is
/// `stated` of the heat.
fn kettle(stated: &str, guard: &str) -> String {
    format!(
        "use std.observed\n\
        {stated}\
        rule r_read must then ∀ n ∈ int · heat_of(n) ≠ 7\n\
        enum phase = cold | warm | done\n\
        enum signal = heat via observed.observed\n\
        record kettle {{ phase: phase, temp: int }}\n\
        machine k over kettle.phase on signal initial cold terminal done otherwise stay\n\
        \x20 cold on heat\n    | {guard} → warm\n    | else → done\n\
        \x20 warm on heat → done\n"
    )
}

#[test]
fn a_guard_is_told_itself_that_a_promise_rules_nothing_out() {
    // Some value is always below, so what `below` promises rules no heat out.
    let stated = "fn heat_of(n: int) → int ∈ int where self ≥ 0\n\
        fn below(n: int) → int ∈ int where self ≤ heat_of(n + n)\n";
    assert_eq!(found(&kettle(stated, "heat_of(temp) = 5")), [""; 0]);
}

#[test]
fn a_guard_that_only_the_promise_of_another_function_rules_out_is_never_taken() {
    let stated = "fn heat_of(n: int) → int ∈ int\n\
        fn below(n: int) → int ∈ int where self ≥ 0 ∧ self ≤ heat_of(n)\n";
    let found = found(&kettle(stated, "heat_of(temp) < 0"));
    let is_never_warm = |said: &String| said.starts_with("machines.unreachable `a.phase.warm`");
    assert!(found.iter().any(is_never_warm), "{found:?}");
}

#[test]
fn a_const_that_a_deep_call_reads_first_is_still_computed_for_the_next_goal() {
    let text = "type nat = int where self ≥ 0\n\
        fn tally(n: nat) → nat = match n | 0 → 0 | _ → 1 + tally(n - 1)\n\
        const deep: nat = tally(30)\n\
        fn below(n: nat) → nat = match n | 0 → deep | _ → below(n - 1)\n\
        rule r_far must then below(30) = deep\n\
        rule r_deep must then deep = 30\n";
    let decided = in_either_order(text, |design, checked| {
        ["r_far", "r_deep"].map(|rule| {
            let rule = find::<kind::Rule>(design.modelled(), rule);
            let decided = super::decided_of(&checked.ledger, &Goal::from(Holds { rule }));
            let decided: Vec<_> = decided.iter().map(|decided| decided.decision()).collect();
            decided
        })
    });
    // Evaluation nests the calls of either alone, and not those of one inside the other.
    assert_eq!(decided, [[Decision::Undecided], [Decision::Holds]]);
}

#[test]
fn a_rule_that_a_promise_rules_out_past_the_size_it_is_checked_to_breaks() {
    // `lamp_at` is dark from 20 down, which only the calls past size 2 show.
    let text = "enum lamp = lit | dark\n\
        fn lamp_at(n: int) → lamp ∈ lamp where \
        match n < 20 | true → self = lamp_at(n + 1) | false → self = dark\n\
        \x20 via met_by { answer = dark }\n\
        fn other(n: int) → lamp ∈ lamp\n\
        rule r must then ∀ n ∈ int · other(n) ≠ lamp_at(n) ∧ (n = 1 ⇒ lamp_at(n) = lit)\n\
        \x20 via upto { size = 2 }\n";
    let breaks = "steps.breaks `a.r` cannot hold with what `a.lamp_at` states";
    assert_eq!(found(text), [breaks]);
}
