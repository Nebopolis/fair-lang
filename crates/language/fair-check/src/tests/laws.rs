//! Laws of the design no step is held to: one over functions that all have
//! bodies is a theorem of them, and one that rests on a function with no
//! body is a statement of that function, an error only where it cannot
//! hold with what else the design states of it.

use super::{Design, Goal, find};
use crate::Awaits;
use fair_base::{Plainly, Severity};
use fair_prove::{Decision, Holds};
use fair_sema::model::declared::kind;

/// A function the design states by its result's bound alone, and one it
/// states by a contract alone.
const OPEN: &str = "pub fn probe_free(n: int) → int ∈ int where self ≥ 0\n\
    pub fn probe_ruled(n: int) → int\n  rule r_ruled must then result ≥ 0\n";

/// Each finding of `design` whose words are of `rule`: its code, its
/// severity and its words.
fn found_of(design: &Design, rule: &str) -> Vec<(String, Severity, String)> {
    let checked = design.checked();
    let path = find::<kind::Rule>(design.modelled(), rule)
        .path()
        .to_string();
    let findings = checked.findings().filter(|shown| {
        let words = Plainly(&shown.message()).to_string();
        words.starts_with(&format!("`{path}`"))
    });
    let each = findings.map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), shown.severity(), words)
    });
    each.collect()
}

/// What the check decided of the law `rule`.
fn decided(design: &Design, rule: &str) -> Decision {
    let checked = design.checked();
    let rule = find::<kind::Rule>(design.modelled(), rule);
    let goal = Goal::from(Holds { rule });
    let decided = super::decided_of(&checked.ledger, &goal);
    let [decided] = decided.as_slice() else {
        panic!("one goal of the law, not {decided:?}");
    };
    decided.decision()
}

#[test]
fn a_law_that_narrows_a_function_with_no_body_is_stated_and_fails_nothing() {
    for (rule, over) in [
        ("r_probe_new", "probe_free"),
        ("r_ruled_new", "probe_ruled"),
    ] {
        let text = format!("{OPEN}rule {rule} must then ∀ n ∈ int · {over}(n) ≤ 10\n");
        let design = Design::load(&text);
        let found = found_of(&design, rule);
        let [(code, severity, words)] = found.as_slice() else {
            panic!("one finding of {rule}, not {found:?}");
        };
        assert_eq!(code, "steps.stated", "{words}");
        assert_eq!(*severity, Severity::Gap, "{words}");
        assert!(words.contains(&format!("`a.{over}`")), "{words}");
        let checked = design.checked();
        let failing = checked.findings().filter(|shown| shown.severity().fails());
        assert_eq!(failing.count(), 0, "{found:?}");
    }
}

#[test]
fn a_law_that_contradicts_the_contract_of_a_function_with_no_body_names_both() {
    for (rule, over) in [
        ("r_probe_bad", "probe_free"),
        ("r_ruled_bad", "probe_ruled"),
    ] {
        let text = format!("{OPEN}rule {rule} must then ∀ n ∈ int · {over}(n) < 0\n");
        let design = Design::load(&text);
        assert_eq!(decided(&design, rule), Decision::Breaks);
        let found = found_of(&design, rule);
        let [(code, severity, words)] = found.as_slice() else {
            panic!("one finding of {rule}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks", "{words}");
        assert_eq!(*severity, Severity::Error, "{words}");
        let said = format!("`a.{rule}` cannot hold with what `a.{over}");
        assert!(words.contains(&said), "{words}");
    }
}

#[test]
fn a_false_law_over_functions_with_bodies_breaks_as_computed() {
    let text = "fn inc(n: int) → int = n + 1\n\
        rule r_inc_small must then ∀ n ∈ int · inc(n) ≤ 10\n";
    let design = Design::load(text);
    assert_eq!(decided(&design, "r_inc_small"), Decision::Breaks);
    let found = found_of(&design, "r_inc_small");
    let [(code, severity, words)] = found.as_slice() else {
        panic!("one finding of the law, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
    assert_eq!(*severity, Severity::Error, "{words}");
    assert!(words.contains("computes to false where "), "{words}");
}

#[test]
fn two_laws_over_a_function_with_no_body_that_cannot_both_hold_name_each_other() {
    let text = format!(
        "{OPEN}rule r_low must then ∀ n ∈ int · probe_ruled(n) ≤ 10\n\
         rule r_high must then ∀ n ∈ int · probe_ruled(n) ≥ 20\n"
    );
    let design = Design::load(&text);
    for (rule, other) in [("r_low", "r_high"), ("r_high", "r_low")] {
        assert_eq!(decided(&design, rule), Decision::Breaks);
        let found = found_of(&design, rule);
        let [(code, severity, words)] = found.as_slice() else {
            panic!("one finding of {rule}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks", "{words}");
        assert_eq!(*severity, Severity::Error, "{words}");
        assert!(
            words.contains(&format!("`a.{rule}` cannot hold")),
            "{words}"
        );
        assert!(words.contains(&format!("`a.{other}`")), "{words}");
    }
}

#[test]
fn a_law_false_at_an_input_whatever_its_function_with_no_body_gives_breaks_as_computed() {
    let text = format!(
        "{OPEN}fn inc(n: int) → int = n + 1\n\
         rule r_mixed must then ∀ n ∈ int · inc(n) ≤ 10 ∧ probe_free(n) ≤ 10\n"
    );
    let design = Design::load(&text);
    assert_eq!(decided(&design, "r_mixed"), Decision::Breaks);
    let found = found_of(&design, "r_mixed");
    let [(code, severity, words)] = found.as_slice() else {
        panic!("one finding of the law, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
    assert_eq!(*severity, Severity::Error, "{words}");
    assert!(words.contains("computes to false where "), "{words}");
}

#[test]
fn a_law_another_stated_law_implies_is_stated_and_names_that_law() {
    let text = format!(
        "{OPEN}rule r_low must then ∀ n ∈ int · probe_ruled(n) ≤ 10\n\
         rule r_lower must then ∀ n ∈ int · probe_ruled(n) ≤ 20\n"
    );
    let design = Design::load(&text);
    assert_eq!(decided(&design, "r_lower"), Decision::Holds);
    let found = found_of(&design, "r_lower");
    let [(code, severity, words)] = found.as_slice() else {
        panic!("one finding of the law, not {found:?}");
    };
    assert_eq!(code, "steps.stated", "{words}");
    assert_eq!(*severity, Severity::Gap, "{words}");
    assert!(words.contains("`a.r_low` already says it"), "{words}");
}

#[test]
fn a_callers_rule_that_follows_from_a_stated_law_alone_holds_and_waits_on_that_law() {
    let text = format!(
        "{OPEN}rule r_low must then ∀ n ∈ int · probe_ruled(n) ≤ 10\n\
         pub fn caller(n: int) → int = probe_ruled(n)\n  \
         rule r_caller_small must then result ≤ 10\n"
    );
    let design = Design::load(&text);
    let checked = design.checked();
    let modelled = design.modelled();
    let under = find::<kind::Rule>(modelled, "r_caller_small")
        .for_inputs()
        .expect("a rule under a function");
    let goal = Goal::from(fair_prove::ForInputs::from(under));
    let decided = super::decided_of(&checked.ledger, &goal);
    let [decided] = decided.as_slice() else {
        panic!("one goal of the caller's rule, not {decided:?}");
    };
    assert_eq!(decided.decision(), Decision::Holds, "{decided:?}");
    let open: Vec<(Awaits, String)> = (checked.open())
        .map(|item| (item.awaits(), Plainly(&item.message()).to_string()))
        .collect();
    let [(awaits, words)] = open.as_slice() else {
        panic!("one open item, not {open:?}");
    };
    assert_eq!(*awaits, Awaits::Law, "{words}");
    assert!(words.contains("`a.r_low`"), "{words}");
}

/// What the check decided of the rule `rule`, which stands under a function.
fn decided_under(design: &Design, rule: &str) -> Decision {
    let checked = design.checked();
    let under = find::<kind::Rule>(design.modelled(), rule)
        .for_inputs()
        .expect("a rule under a function");
    let goal = Goal::from(fair_prove::ForInputs::from(under));
    let decided = super::decided_of(&checked.ledger, &goal);
    let [decided] = decided.as_slice() else {
        panic!("one goal of {rule}, not {decided:?}");
    };
    decided.decision()
}

/// A rule over `told`, `ruled` and `kin`, a call it shows is at least 0 and
/// one it does not, each with its caller's parameters.
type Stated = (
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str),
);

/// Rules a goal is given at the calls it makes.
const GIVEN: &[Stated] = &[
    (
        "∀ n ∈ nat · told(n) ≥ 0",
        ("n: nat", "told(n)"),
        ("n: int", "told(n)"),
    ),
    (
        "∀ n ∈ int where n > 2 · told(n) ≥ 0",
        ("n: int", "told(match n > 2 | true → n | _ → 3)"),
        ("n: int", "told(n)"),
    ),
    (
        "∀ q ∈ ratio · scaled(q) ≥ 0",
        ("n: int", "scaled(n)"),
        ("n: int", "told(n)"),
    ),
    (
        "∀ xs ∈ list[nat] · many(xs) ≥ 0",
        ("n: nat", "many([n])"),
        ("n: int", "many([n])"),
    ),
    (
        "∀ s ∈ set[int] · (∀ x ∈ s · x ≥ 0) ⇒ held(s) ≥ 0",
        ("n: nat", "held({ n })"),
        ("n: int", "held({ n })"),
    ),
    (
        "∀ s ∈ set[int] · (∃ x ∈ s · x ≥ 0) ⇒ held(s) ≥ 0",
        ("n: nat", "held({ n })"),
        ("n: int", "held({ n })"),
    ),
    (
        "∀ s ∈ set[int] · held(s) ≥ 0 ∨ (∃ x ∈ s · x < 0)",
        ("n: nat", "held({ n })"),
        ("n: int", "held({ n })"),
    ),
    (
        "∀ s ∈ set[int] · s ⊆ { 1, 2 } ⇒ held(s) ≥ 0",
        ("n: (int where self = 1)", "held({ n })"),
        ("n: nat", "held({ n })"),
    ),
    (
        "∀ s ∈ set[int] · ∀ x ∈ s · held(s) ≥ x",
        ("n: nat", "held({ n })"),
        ("n: int", "held({ n })"),
    ),
    (
        "∀ c ∈ counted · weigh(c) ≥ c.n",
        ("c: counted", "weigh(c)"),
        ("c: counted", "weigh(c) - 1"),
    ),
    // The second rule is of a function the goal reads through the first alone.
    (
        "∀ n ∈ int · told(n) ≥ kin(n)\nrule r_next must then ∀ n ∈ int · kin(n) ≥ 0",
        ("n: int", "told(n)"),
        ("n: int", "told(n) - 1"),
    ),
];

/// Rules the solver is not given at a call, as no call is of their variables
/// alone, which comparing reads at the values that come up.
const COMPARED: &[Stated] = &[
    (
        "∀ n ∈ int · told(n + n) ≥ 0",
        ("n: int", "told(n + n)"),
        ("n: int", "told(n)"),
    ),
    (
        "∀ c ∈ counted · told(c.n) ≥ 0",
        ("c: counted", "told(c.n)"),
        ("n: int", "told(n)"),
    ),
];

/// Rules no call of whose variables alone a goal is given them at.
const NOT_GIVEN: &[Stated] = &[
    (
        "∀ s ∈ set[int] · ∀ n ∈ s · told(n) ≥ 0",
        ("n: int", "told(n)"),
        ("n: int", "told(n) - 1"),
    ),
    (
        "∀ n ∈ int · ∀ m ∈ int · told(n) = kin(m)",
        ("n: int, m: int", "told(n) - told(m)"),
        ("n: int", "told(n)"),
    ),
];

/// The design that states `rule` and calls what it is of twice.
fn calling((rule, shown, not): &Stated) -> Design {
    let caller = |name: &str, (takes, gives): (&str, &str)| {
        format!(
            "fn {name}({takes}) → int = {gives}\n  \
             rule r_{name} must then result ≥ 0\n"
        )
    };
    Design::load(&format!(
        "type nat = int where self ≥ 0\n\
         record counted {{ n: nat }}\n\
         fn told(n: int) → int ∈ int\n\
         fn kin(n: int) → int ∈ int\n\
         fn scaled(q: ratio) → int ∈ int\n\
         fn many(xs: list[int]) → int ∈ int\n\
         fn held(s: set[int]) → int ∈ int\n\
         fn weigh(c: counted) → int ∈ int\n\
         rule r_stated must then {rule}\n{}{}",
        caller("shown", *shown),
        caller("not_shown", *not),
    ))
}

#[test]
fn a_call_keeps_what_each_rule_states_of_its_function_and_no_more() {
    for row in GIVEN {
        let design = calling(row);
        assert_eq!(
            decided_under(&design, "r_shown"),
            Decision::Holds,
            "{row:?}"
        );
        assert_eq!(
            decided_under(&design, "r_not_shown"),
            Decision::Breaks,
            "{row:?}"
        );
    }
}

#[test]
fn a_rule_the_solver_is_not_given_at_a_call_shows_what_comparing_reads_from_it() {
    for row in COMPARED {
        let design = calling(row);
        assert_eq!(
            decided_under(&design, "r_shown"),
            Decision::Holds,
            "{row:?}"
        );
        assert_eq!(
            decided_under(&design, "r_not_shown"),
            Decision::Undecided,
            "{row:?}"
        );
        assert_eq!(naming_the_stated(&design), 1, "{row:?}");
    }
}

/// How many findings of `design` say a goal reads what `r_stated` gives.
fn naming_the_stated(design: &Design) -> usize {
    let checked = design.checked();
    let words = checked
        .findings()
        .map(|shown| Plainly(&shown.message()).to_string());
    words
        .filter(|words| words.contains("`a.r_stated` states what a function it reads gives"))
        .count()
}

#[test]
fn a_goal_not_given_a_rule_of_a_function_it_reads_is_undecided_and_names_the_rule() {
    for row in NOT_GIVEN {
        let design = calling(row);
        let undecided = |rule| decided_under(&design, rule) == Decision::Undecided;
        assert!(undecided("r_shown"), "{row:?}");
        assert!(undecided("r_not_shown"), "{row:?}");
        assert_eq!(naming_the_stated(&design), 2, "{row:?}");
    }
}

#[test]
fn a_law_says_nothing_of_a_value_that_is_none_of_its_parameters_type() {
    let design = Design::load(
        "type nat = int where self ≥ 0\n\
         record counted { n: nat }\n\
         fn size_of(c: counted) → int = c.n\n\
         fn sized(c: counted) = size_of(c) ≥ 0\n  via law\n\
         pub fn made(n: int) → int = size_of(counted { n = n })\n  \
         rule r_made must then result ≥ 0\n",
    );
    assert_eq!(decided_under(&design, "r_made"), Decision::Breaks);
}

/// A law of the design is asked with std's alone, so what a stated rule says
/// of a function it reads is not known to be broken.
#[test]
fn a_law_that_reads_a_function_a_rule_states_is_undecided_and_never_false() {
    let design = Design::load(
        "type nat = int where self ≥ 0\n\
         fn told(n: int) → int ∈ int\n\
         rule r_told must then ∀ n ∈ nat · told(n) ≥ 0\n\
         fn told_law(n: nat) = told(n) ≥ 0\n  via law\n",
    );
    let checked = design.checked();
    let words: Vec<String> = (checked.findings())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    let of_law = |words: &&String| words.contains("told_law");
    assert_eq!(words.iter().find(of_law), None);
    let named = "`a.r_told` states what a function it reads gives";
    assert!(words.iter().any(|one| one.contains(named)), "{words:?}");
}

#[test]
fn a_law_what_else_is_stated_implies_holds_with_no_finding() {
    for (rule, over) in [
        ("r_probe_said", "probe_free"),
        ("r_ruled_said", "probe_ruled"),
    ] {
        let text = format!("{OPEN}rule {rule} must then ∀ n ∈ int · {over}(n) ≥ 0\n");
        let design = Design::load(&text);
        assert_eq!(decided(&design, rule), Decision::Holds);
        assert_eq!(found_of(&design, rule), Vec::new());
    }
}

#[test]
fn a_law_beside_another_that_contradicts_the_contract_is_not_found_for_it() {
    let text = format!(
        "{OPEN}rule r_probe_new must then ∀ n ∈ int · probe_free(n) ≤ 10\n\
         rule r_probe_bad must then ∀ n ∈ int · probe_free(n) < 0\n"
    );
    let design = Design::load(&text);
    let codes = |rule| {
        let found = found_of(&design, rule);
        found.into_iter().map(|(code, ..)| code).collect::<Vec<_>>()
    };
    // What `r_probe_bad` states cannot hold, so whether `r_probe_new` can is not decided.
    assert_eq!(codes("r_probe_new"), ["steps.stated_undecided"]);
    assert_eq!(codes("r_probe_bad"), ["steps.breaks"]);
    let found = found_of(&design, "r_probe_new");
    let said = found.iter().any(|(.., words)| words.contains("already"));
    assert!(!said, "a law that cannot hold says nothing: {found:?}");
}

#[test]
fn a_law_that_contradicts_a_contract_read_at_its_input_is_not_found_to_hold() {
    let text = "pub fn next(n: int) → int\n  rule r_next must then result > n\n\
        rule r_cap must then ∀ n ∈ int · next(n) ≤ 100\n";
    let said = |text: &str| {
        let found = found_of(&Design::load(text), "r_cap");
        let [(code, _, words)] = found.as_slice() else {
            panic!("one finding of the law, not {found:?}");
        };
        (code.clone(), words.clone())
    };
    let (code, words) = said(text);
    assert_eq!(code, "steps.stated_undecided", "{words}");
    // They clash past each size it can be asked at, and the finding says it is asked to one.
    assert!(words.contains("`via upto { size = 8 }`"), "{words}");
    let (code, words) = said(&format!("{text}  via upto {{ size = 3 }}\n"));
    assert_eq!(code, "steps.stated", "{words}");
    assert!(
        words.contains("up to size 3, as far as `via upto` asks"),
        "{words}"
    );
}

#[test]
fn a_law_over_a_recursive_function_and_one_with_no_body_is_not_found_to_hold_where_it_cannot() {
    let text = "fn total(xs: list[int]) → int\n  \
        | [] → 0\n  \
        | [@x, ...@rest] → x + total(rest)\n\
        pub fn price(n: int) → int\n  rule r_price must then result ≥ n\n\
        rule r_cap must then ∀ xs ∈ list[int] · price(total(xs)) ≤ 100\n";
    let design = Design::load(text);
    let found = found_of(&design, "r_cap");
    let [(code, _, words)] = found.as_slice() else {
        panic!("one finding of the law, not {found:?}");
    };
    assert_ne!(code, "steps.stated", "{words}");
}

#[test]
fn two_laws_that_clash_at_some_inputs_alone_are_found() {
    let text = format!(
        "{OPEN}rule r_below must then ∀ n ∈ int · n ≥ 0 ⇒ probe_ruled(n) ≤ n\n\
         rule r_above must then ∀ n ∈ int · probe_ruled(n) ≥ 10\n"
    );
    let design = Design::load(&text);
    let clash = |rule: &str, other: &str| {
        let found = found_of(&design, rule);
        found.iter().any(|(code, _, words)| {
            code == "steps.breaks" && words.contains(&format!("`a.{other}`"))
        })
    };
    assert!(
        clash("r_below", "r_above") || clash("r_above", "r_below"),
        "{:?} {:?}",
        found_of(&design, "r_below"),
        found_of(&design, "r_above")
    );
}
