//! What is given and never shown: a plain rule that speaks of a function with no
//! body, and that no step can change, is part of what that function is, and a rule
//! `via observed.fact` is so outside the design. A rule that says neither is a claim,
//! whatever it carries.

use super::{Design, Row};
use fair_base::Plainly;

const BANK: &str = "use std.observed\ncomponent bank\n  via observed.outside\n  var rate: int\n";
const FACT: &str = "  via observed.fact { of = bank, source = \"its statutes\" }\n";

/// Each finding of `text`: its code and its words.
fn found(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    each.collect()
}

/// The code of each finding of `text`.
fn codes(text: &str) -> Vec<String> {
    (found(text).into_iter()).map(|(code, _)| code).collect()
}

#[test]
fn by_assumption_is_no_way_to_show_a_rule_and_says_what_is() {
    let text =
        "fn fee(n: int) → int ∈ int\nrule r_fee must by assumption then ∀ n ∈ int · fee(n) ≥ 0\n";
    let found = found(text);
    let [(code, words), ..] = found.as_slice() else {
        panic!("an error, not {found:?}");
    };
    assert_eq!(code, "names.unresolved");
    assert!(
        words.contains("write a plain rule") && words.contains("via fact { of ="),
        "{words}"
    );
}

#[test]
fn a_fact_of_the_outside_about_what_the_design_defines_is_an_error() {
    let pure = |body: &str| {
        format!(
            "{BANK}fn fee(n: int) → int {body}\nrule r_fee must then ∀ n ∈ int · fee(n) ≥ 0\n{FACT}"
        )
    };
    assert_eq!(codes(&pure("∈ int")), Vec::<String>::new());
    assert_eq!(codes(&pure("= n × n")), ["model.breaks"]);
    let held =
        |place: &str| format!("{BANK}var fees: int\nrule r_held must then {place} ≥ 0\n{FACT}");
    assert_eq!(codes(&held("bank.rate")), Vec::<String>::new());
    assert_eq!(codes(&held("fees")), ["model.breaks"]);
}

#[test]
fn a_claim_rests_on_both_kinds_of_fact_and_names_the_ones_of_the_outside() {
    for (source, is_outside) in [("", false), (FACT, true)] {
        let text = |least: u8| {
            format!(
                "{BANK}fn fee(n: int) → int ∈ int\nrule r_fee must then ∀ n ∈ int · fee(n) ≥ 1\n{source}\
                 fn both(n: int) → int = fee(n) + fee(n + 1)\n  rule r_both must then result ≥ {least}\n"
            )
        };
        let design = Design::load(&text(2));
        let checked = design.checked();
        assert_eq!(checked.findings().count(), 0);
        let rows = checked.ledger.rows().iter();
        let decided = (rows.filter_map(Row::holds_by))
            .find(|by| !by.laws.is_empty() || !by.stated.is_empty());
        let by = decided.expect("the claim rests on the fact");
        assert_eq!(!by.assumed.is_empty(), is_outside, "{by:?}");
        assert_eq!(codes(&text(3)), ["steps.breaks"]);
    }
}

#[test]
fn facts_that_cannot_hold_together_break_and_their_twins_do_not() {
    let share = "fn share(n: int) → int ∈ int where self ≤ 100\n";
    let twice = "fn twice(n: int) → int = share(n) + share(n)\n";
    let rule = |name: &str, says: &str, source: &str| {
        format!("rule {name} must then ∀ n ∈ int · {says}\n{source}")
    };
    let low = rule("r_low", "share(n) ≤ 3", "");
    let pairs = [
        // Two rules of the design.
        (format!("{share}{low}"), "share(n) ≥ 5", "share(n) ≥ 2", ""),
        // A rule of the design and a fact of the outside.
        (
            format!("{share}{low}"),
            "share(n) ≥ 5",
            "share(n) ≥ 2",
            FACT,
        ),
        // A rule and a contract.
        (share.to_owned(), "share(n) ≥ 101", "share(n) ≥ 5", ""),
        // A rule and what is stated of a function that a body calls.
        (
            format!("{share}{twice}{low}"),
            "twice(n) ≥ 10",
            "twice(n) ≥ 1",
            FACT,
        ),
        // A rule and the contract of another function that reads this one.
        (
            format!(
                "{share}fn some(n: int) → int ∈ int where 0 ≤ self ∧ self ≤ share(n)\n\
                 \x20 via met_by {{ answer = 0 }}\n"
            ),
            "share(n) < 0",
            "share(n) ≥ 0",
            "",
        ),
    ];
    for (given, clashes, fits, source) in pairs {
        let of = |says: &str| codes(&format!("{BANK}{given}{}", rule("r_high", says, source)));
        let broken = of(clashes);
        assert!(
            broken.iter().any(|code| code == "steps.breaks"),
            "{given}{clashes}: {broken:?}"
        );
        assert_eq!(of(fits), Vec::<String>::new(), "{given}{fits}");
    }
}

/// What such a contract allows of one call turns on the next, without an end.
#[test]
fn a_fact_is_held_beside_a_contract_that_turns_on_its_own_calls() {
    let by_itself = "fn f(n: int) → bool ∈ bool where self ∨ f(n + 1)\n";
    let answered = format!("{by_itself}  via met_by {{ answer = true }}\n");
    let by_another = "fn f(n: int) → bool ∈ bool where self ∨ g(n + 1)\n\
        \x20 via met_by { answer = true }\n\
        fn g(n: int) → bool ∈ bool where self ∨ f(n + 1)\n\
        \x20 via met_by { answer = true }\n";
    let by_a_rule = "fn f(n: int) → bool\n  via met_by { answer = true }\n\
        \x20 rule kept must then result ∨ f(n + 1)\n";
    let of_an_op = "record box { n: int }\n\
        \x20 op f(self) → bool\n\
        \x20   via met_by { answer = true }\n\
        \x20   rule kept must then result ∨ (box { n = self.n + 1 }).f()\n";
    let each = [
        (answered.as_str(), "∀ n ∈ int · f(n) ⇒ n ≠ 1"),
        (by_another, "∀ n ∈ int · f(n) ⇒ n ≠ 1"),
        (by_a_rule, "∀ n ∈ int · f(n) ⇒ n ≠ 1"),
        (of_an_op, "∀ b ∈ box · b.f() ⇒ b.n ≠ 1"),
    ];
    for (given, says) in each {
        let found = codes(&format!("{given}rule r must then {says}\n"));
        assert_eq!(found, Vec::<String>::new(), "{given}");
    }
    let clashes = format!("{by_itself}rule r must then ∀ n ∈ int · ¬ f(n)\n");
    assert_eq!(codes(&clashes), ["steps.breaks", "steps.breaks"]);
}

/// A value held for a function is no clash where a branch that is not taken reads it.
#[test]
fn facts_that_share_a_function_fit_where_one_reads_it_in_a_branch() {
    let text = "enum small = concluded { n: int } | unfollowed | silent\n\
        fn least(m: int) → int? ∈ int? where m = 0 ⇒ self = none\n\
        fn is_true(m: int) → bool = least(m) = none\n\
        fn tried(m: int) → small ∈ small where m = 1 ⇒ self = small.silent\n\
        rule r_tried must then ∀ m ∈ int · (\n\
        \x20 match tried(m)\n\
        \x20 | small.concluded { etc } → is_true(m)\n\
        \x20 | small.unfollowed → false\n\
        \x20 | small.silent → true\n\
        )\n\
        rule r_least must then ∀ m ∈ int · least(m) = 0 ⇒ tried(m) = small.silent\n";
    assert_eq!(codes(text), Vec::<String>::new());
}

/// A rule named as a hint may rest on the fact that names it, so it does not show it.
#[test]
fn a_fact_is_not_shown_by_a_rule_that_rests_on_it() {
    let text = "fn hard(n: int) → int = match n = 87539319 | true → 0 | false → 1\n\
        fn open(n: int) → int ∈ int\n\
        fn part(n: int) → int = hard(n)\n\
        \x20 rule big must then result + open(n) ≥ 1 + open(n)\n\
        rule r_big must then ∀ n ∈ int · part(n) + open(n) ≥ 1 + open(n)\n\
        \x20 via holds_by { rules = { part.big } }\n";
    assert_ne!(codes(text), Vec::<String>::new());
}

/// A step sets `top` to 0, so what rests on `top` may be another value after it.
#[test]
fn what_is_stated_of_a_function_by_a_place_is_no_value_that_a_step_keeps() {
    let after = |stated: &str, rule: &str| {
        let mut codes = codes(&format!(
            "enum state = idle | busy\nenum event = go\nrecord task {{ state: state }}\n\
             var top: int\ntype near = int where self = top\n\
             effect up writes top\n  rule r_up must then top' := 0\n\
             machine m over task.state on event initial idle terminal busy otherwise stay\n  \
             idle on go → busy do up\n{stated}\n{rule}\n"
        ));
        codes.retain(|code| code != "flows.unbrought");
        codes
    };
    let by_a_rule = "fn good(n: int) → int\n  rule r_good must then result = top + n";
    let by_its_type = "fn good(n: int) → near\n  rule r_good must then result ≥ top - n × n";
    let by_what_it_calls = &format!(
        "{}\nfn good(n: int) → int\n  rule r_calls must then result = low(n)",
        by_a_rule.replace("good", "low")
    );
    let of_an_op = "record box { k: int }\n  op size(self, n: int) → int\n    \
        rule r_size must then result = top + n\n\
        fn good(n: int) → int = (box { k = n }).size(n)";
    for stated in [by_a_rule, by_its_type, by_what_it_calls, of_an_op] {
        for of in ["good(n)", "high(n)"] {
            let stated = format!("{stated}\nfn high(n: int) → int = good(n) + 0");
            let kept = after(
                &stated,
                &format!("rule r must then ∀ n ∈ {{ 1, 2 }} · {of} > 2"),
            );
            assert_ne!(kept, Vec::<String>::new(), "{stated}: {of}");
        }
    }
    let is_low = "rule r for m must when task.state = busy then ∀ n ∈ { 1, 2 } · good(n) ≤ 2";
    for stated in [by_a_rule, by_its_type] {
        assert_eq!(after(stated, is_low), Vec::<String>::new(), "{stated}");
    }
    // It rests on no place, so what a step finds of it stays.
    let beside = "fn good(n: int) → int\n  rule r_good must then result ≥ n";
    let stays = "rule r for m must when task.state = busy then good(3) ≥ 3";
    assert_eq!(after(beside, stays), Vec::<String>::new());
}

/// Each reads `top` through `least`. Where no step writes `top`, such a rule says what `top`
/// starts at, as `top > 0` written out does.
#[test]
fn a_rule_that_reads_a_place_through_a_function_is_a_claim_where_a_step_writes_it() {
    let rows: [(_, _, &[&str]); 3] = [
        ("top", "top' := top - 1", &["steps.breaks"]),
        ("top", "top' := top + 1", &[]),
        ("low", "low' := low - 1", &[]),
    ];
    for (written, then, expected) in rows {
        let mut codes = codes(&format!(
            "enum state = idle | busy\nenum event = go\nrecord task {{ state: state }}\n\
             var top: int\nvar low: int\n\
             effect move writes {written}\n  rule r_move must then {then}\n\
             machine m over task.state on event initial idle terminal busy otherwise stay\n  \
             idle on go → busy do move\n\
             fn least(n: int) → int\n  rule r_least must then result = top\n\
             rule r must then ∀ n ∈ {{ 1, 2 }} · least(n) > 0\n"
        ));
        codes.retain(|code| code != "flows.unbrought");
        assert_eq!(codes, expected, "{then}");
    }
}

/// A value of an interface is the provisions it was read through too, so what a `leaf` gives
/// as a `tag[int]` says nothing of what it gives as a `tag[text]`.
#[test]
fn a_value_read_through_two_provisions_is_two_values() {
    let of = |provided: &str, stated: &str| codes(&format!("{provided}\n{stated}\n"));
    let plain = "interface tag[T]\n  op own() → bool\nrecord leaf { v: int }\n  \
        provides tag[int]\n    op own = this.v > 0\n  \
        provides tag[text]\n    op own = this.v > 5\n\
        fn asks[T](k: tag[T]) → bool = k.own()\n\
        fn by_int(k: tag[int]) → bool = asks(k)\nfn by_text(k: tag[text]) → bool = asks(k)";
    let alike = "fn alike(t: leaf) → bool = by_int(t) = by_text(t)\n  \
        rule r_alike must then result";
    let weaker = "fn weaker(t: leaf) → bool = by_text(t) ⇒ by_int(t)\n  \
        rule r_weaker must then result";
    assert_eq!(of(plain, alike), ["steps.breaks"]);
    assert_eq!(of(plain, weaker), Vec::<String>::new());
    let through_itself = "interface tag[T]\n  op own(l: list[int]) → bool\n\
        record leaf { v: int }\n  \
        provides tag[int]\n    \
        op own = (match l | [] → this.v > 0 | [_, ...@rest] → by_int(this, rest))\n  \
        provides tag[text]\n    \
        op own = (match l | [] → this.v > 5 | [_, ...@rest] → by_text(this, rest))\n\
        fn by_int(k: tag[int], l: list[int]) → bool = k.own(l)\n\
        fn by_text(k: tag[text], l: list[int]) → bool = k.own(l)";
    let alike = "fn alike(t: leaf, l: list[int]) → bool = by_int(t, l) = by_text(t, l)\n  \
        rule r_alike must then result";
    assert_eq!(of(through_itself, alike), ["steps.breaks"]);
    // One is read as a `source` alone, the other as a `sink` first.
    let included = "interface source\n  op get() → int\n\
        interface sink\n  ...source\n  op size() → int\n\
        record mem { v: int }\n  provides source\n    op get = this.v\n  \
        provides sink\n    op size = this.v + 1\n\
        record wrap { k: source }\nfn as_source(m: sink) → source = m\n\
        fn read(w: wrap) → int = w.k.get()";
    let same = "fn same(m: mem) → bool = wrap { k = m } = wrap { k = as_source(m) }\n  \
        rule r_same must then result";
    let one_op = "fn one_op(m: mem) → bool = \
        read(wrap { k = m }) = read(wrap { k = as_source(m) })\n  \
        rule r_one_op must then result";
    assert_eq!(of(included, same), ["steps.breaks"]);
    assert_eq!(of(included, one_op), Vec::<String>::new());
}

/// Each design is clean with the rule `a` graded `must`, and rests on it.
#[test]
fn a_rule_graded_may_promises_nothing_wherever_it_stands() {
    let step = "enum state = idle | busy\nenum event = go\nrecord task { state: state }\n\
        var top: int\nvar low: int\n\
        machine m over task.state on event initial idle terminal busy\n  \
        idle on go → busy do move\neffect move writes low\n";
    let rows = [
        "fn f(n: int) → int\n  rule a GRADE then result = 5\n\
         fn g(n: int) → int = f(n)\n  rule b must then result = 5"
            .to_owned(),
        "fn f(n: int) → int\nrule a GRADE then ∀ n ∈ int · f(n) = 5\n\
         fn g(n: int) → int = f(n)\n  rule b must then result = 5"
            .to_owned(),
        "interface source\n  op get(int) → int\nrule a GRADE when source.get then answer := 5\n\
         fn g(s: source, n: int) → int = s.get(n)\n  rule b must then result = 5"
            .to_owned(),
        format!("{step}  rule a GRADE then low' := 5\nrule b for m must when go then low' = 5"),
        format!(
            "{step}  rule r_move must then low' := top\n\
             rule a GRADE then top = 5\nrule b for m must when go then low' = 5"
        ),
    ];
    for row in rows {
        let found = |grade: &str| {
            let mut codes = codes(&format!("{}\n", row.replace("GRADE", grade)));
            codes.retain(|code| code != "flows.unbrought");
            codes
        };
        assert_eq!(found("must"), Vec::<String>::new(), "{row}");
        assert_ne!(found("may"), Vec::<String>::new(), "{row}");
    }
}

#[test]
fn a_plain_rule_about_an_observed_function_is_asked_and_not_assumed() {
    let head = format!("{BANK}fn seen(n: int) → (int where self ≥ 0)\n  via observed.observed\n");
    // Entailed by the observed function's type.
    assert_eq!(
        codes(&format!(
            "{head}rule r_ok must then ∀ n ∈ int · seen(n) ≥ 0\n"
        )),
        Vec::<String>::new()
    );
    // Claims more than the type without `via observed.fact`: breaks and is not assumed.
    assert_eq!(
        codes(&format!(
            "{head}rule r_bad must then ∀ n ∈ int · seen(n) ≥ 1\n\
             fn read_it(n: int) → int = seen(n)\n  rule r_use must then result ≥ 1\n"
        )),
        ["steps.breaks", "steps.breaks"]
    );
    // Backed by `via observed.fact`: holds and may be used.
    assert_eq!(
        codes(&format!(
            "{head}rule r_fact must then ∀ n ∈ int · seen(n) ≥ 1\n{FACT}\
             fn read_it(n: int) → int = seen(n)\n  rule r_use must then result ≥ 1\n"
        )),
        Vec::<String>::new()
    );
    // A conjunct over an observed function beside an unbuilt function is still asked and not assumed.
    assert_eq!(
        codes(&format!(
            "{head}fn build_me(n: int) → int\n\
             rule r_both must then (∀ n ∈ int · build_me(n) > 0) ∧ (∀ n ∈ int · seen(n) ≥ 1)\n\
             fn use_both(n: int) → int = build_me(n) + seen(n)\n  rule r_use must then seen(n) ≥ 1\n"
        )),
        ["steps.breaks", "steps.breaks"]
    );
    // When the observed conjunct follows from the type, the combined rule holds.
    assert_eq!(
        codes(&format!(
            "{head}fn build_me(n: int) → int\n\
             rule r_both must then (∀ n ∈ int · build_me(n) > 0) ∧ (∀ n ∈ int · seen(n) ≥ 0)\n"
        )),
        Vec::<String>::new()
    );
}
