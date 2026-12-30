//! What a check says of a design, whichever of its goals is decided first.

use super::Design;
use crate::ProverLimits;
use crate::run::{EachBelow, one_by_one};
use fair_base::Plainly;

fn last_to_first(count: usize, one: &(dyn Fn(usize) + Sync)) {
    (0..count).rev().for_each(one);
}

/// Each finding of the design `text`, by its code, with its words: the same with its goals
/// decided in either order.
#[track_caller]
fn found(text: &str) -> Vec<(String, String)> {
    let decided_by = |each: EachBelow| -> Vec<(String, String)> {
        let design = Design::load(text);
        let checked = crate::check_with_limits(&design.delivered, ProverLimits::defaults(), each)
            .expect("std holds what the checks read");
        let found = checked.findings().map(|shown| {
            let words = Plainly(&shown.message()).to_string();
            (shown.code().to_string(), words)
        });
        found.collect()
    };
    let found = decided_by(one_by_one);
    assert_eq!(found, decided_by(last_to_first), "first to last, then back");
    found
}

#[test]
fn a_guard_waits_on_no_promise_that_another_goal_was_told_rules_nothing_out() {
    // Some value is always below, so what `below` promises rules no heat out.
    let text = "use std.observed\n\
        fn heat_of(n: int) → int ∈ int where self ≥ 0\n\
        fn below(n: int) → int ∈ int where self ≤ heat_of(n + n)\n\
        rule r_read must then ∀ n ∈ int · heat_of(n) ≠ 7\n\
        enum phase = cold | warm | done\n\
        enum signal = heat via observed.observed\n\
        record kettle { phase: phase, temp: int }\n\
        machine k over kettle.phase on signal initial cold terminal done otherwise stay\n\
        \x20 cold on heat\n    | heat_of(temp) = 5 → warm\n    | else → done\n\
        \x20 warm on heat → done\n";
    assert_eq!(found(text), []);
}

#[test]
fn a_const_that_a_deep_call_reads_first_is_still_computed_for_the_next_goal() {
    let text = "type nat = int where self ≥ 0\n\
        fn tally(n: nat) → nat = match n | 0 → 0 | _ → 1 + tally(n - 1)\n\
        const deep: nat = tally(30)\n\
        fn below(n: nat) → nat = match n | 0 → deep | _ → below(n - 1)\n\
        rule r_far must then below(30) = deep\n\
        rule r_deep must then deep = 30\n";
    let found = found(text);
    // Evaluation nests the calls of either alone, and not those of one inside the other.
    assert!(
        matches!(found.as_slice(), [(code, _)] if code == "steps.undecided"),
        "{found:?}"
    );
}
