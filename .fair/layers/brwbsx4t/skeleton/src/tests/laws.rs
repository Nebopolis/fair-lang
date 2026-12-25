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
    todo!()
}

/// What the check decided of the law `rule`.
fn decided(design: &Design, rule: &str) -> Decision {
    todo!()
}

#[test]
fn a_law_that_narrows_a_function_with_no_body_is_stated_and_fails_nothing() {
    todo!()
}

#[test]
fn a_law_that_contradicts_the_contract_of_a_function_with_no_body_names_both() {
    todo!()
}

#[test]
fn a_false_law_over_functions_with_bodies_breaks_as_computed() {
    todo!()
}

#[test]
fn two_laws_over_a_function_with_no_body_that_cannot_both_hold_name_each_other() {
    todo!()
}

#[test]
fn a_law_false_at_an_input_whatever_its_function_with_no_body_gives_breaks_as_computed() {
    todo!()
}

#[test]
fn a_law_another_stated_law_implies_is_stated_and_names_that_law() {
    todo!()
}

#[test]
fn a_callers_rule_that_follows_from_a_stated_law_alone_holds_and_waits_on_that_law() {
    todo!()
}

/// What the check decided of the rule `rule`, which stands under a function.
fn decided_under(design: &Design, rule: &str) -> Decision {
    todo!()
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
    todo!()
}

#[test]
fn a_call_keeps_what_each_rule_states_of_its_function_and_no_more() {
    todo!()
}

#[test]
fn a_rule_the_solver_is_not_given_at_a_call_shows_what_comparing_reads_from_it() {
    todo!()
}

/// How many findings of `design` say a goal reads what `r_stated` gives.
fn naming_the_stated(design: &Design) -> usize {
    todo!()
}

#[test]
fn a_goal_not_given_a_rule_of_a_function_it_reads_is_undecided_and_names_the_rule() {
    todo!()
}

#[test]
fn a_law_says_nothing_of_a_value_that_is_none_of_its_parameters_type() {
    todo!()
}

/// A law of the design is asked with std's alone, so what a stated rule says
/// of a function it reads is not known to be broken.
#[test]
fn a_law_that_reads_a_function_a_rule_states_is_undecided_and_never_false() {
    todo!()
}

#[test]
fn a_law_what_else_is_stated_implies_holds_with_no_finding() {
    todo!()
}

#[test]
fn a_law_beside_another_that_contradicts_the_contract_is_not_found_for_it() {
    todo!()
}

#[test]
fn a_law_that_contradicts_a_contract_read_at_its_input_is_not_found_to_hold() {
    todo!()
}

#[test]
fn a_law_over_a_recursive_function_and_one_with_no_body_is_not_found_to_hold_where_it_cannot() {
    todo!()
}

#[test]
fn two_laws_that_clash_at_some_inputs_alone_are_found() {
    todo!()
}
