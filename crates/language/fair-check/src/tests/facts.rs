//! What is given and never shown: a plain rule that speaks of a function with no
//! body is part of what that function is, and a rule `via observed.fact` is so
//! outside the design. A rule that says neither is a claim, whatever it carries.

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
    assert_eq!(codes(&pure("= n × n")), ["world.own"]);
    let held =
        |place: &str| format!("{BANK}var fees: int\nrule r_held must then {place} ≥ 0\n{FACT}");
    assert_eq!(codes(&held("bank.rate")), Vec::<String>::new());
    assert_eq!(codes(&held("fees")), ["world.own"]);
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
