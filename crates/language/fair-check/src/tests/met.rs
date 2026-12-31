//! What `via met_by` states: one answer that meets the contract of a function with no
//! body. It is asked of every input, and nothing else rests on it.

use super::Design;
use crate::ledger::Row;
use fair_base::Plainly;

/// Each error and warning of `text`, its code and its words, and how many contracts the
/// check leaves open.
fn told(text: &str) -> (Vec<(String, String)>, usize) {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    let open = checked.ledger.rows().iter().filter_map(Row::left_open);
    (each.collect(), open.count())
}

/// The spans that cover a place, and the one that starts last, then ends first.
const INNERMOST: &str = "record span { from: int, to: int }\n\
    fn covers(one: span, at: int) → bool = one.from ≤ at ∧ at < one.to\n\
    fn innermost(spans: list[span], at: int) → span? ∈ span? where (\n\
    \x20 (self = none ⇔ (∀ one ∈ spans · ¬ covers(one, at)))\n\
    \x20 ∧ (self ≠ none ⇒ self ∈ spans ∧ covers(self, at) ∧ (∀ one ∈ spans · covers(one, at)\n\
    \x20   ⇒ one.from < self.from ∨ (one.from = self.from ∧ self.to ≤ one.to)))\n)\n";

#[test]
fn an_answer_that_meets_the_contract_settles_it() {
    let (_, open) = told(INNERMOST);
    assert_eq!(open, 1, "the check finds no answer by itself");
    let answer = "min one ∈ spans where covers(one, at) by one.from desc by one.to";
    let hinted = format!("{INNERMOST}  via met_by {{ answer = {answer} }}\n");
    assert_eq!(told(&hinted), (Vec::new(), 0));
}

#[test]
fn a_call_of_the_function_in_its_contract_reads_as_the_answer() {
    let settled = |answer: &str| {
        format!(
            "fn even(n: int) → int ∈ int where even(self) = self ∧ 0 ≤ self\n\
            \x20 via met_by {{ answer = {answer} }}\n"
        )
    };
    assert_eq!(told(&settled("abs(n)")), (Vec::new(), 0));
    let (found, _) = told(&settled("abs(n) + 1"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "steps.breaks");
}

#[test]
fn answers_of_contracts_that_turn_on_each_other_are_asked_together() {
    let pair = |read: &str| {
        format!(
            "fn written(n: int) → int ∈ int where read(self) = n\n  via met_by {{ answer = n + 7 }}\n\
            fn read(at: int) → int ∈ int where written(self) = at\n  via met_by {{ answer = {read} }}\n"
        )
    };
    assert_eq!(told(&pair("at - 7")), (Vec::new(), 0));
    let (found, _) = told(&pair("at - 6"));
    let codes: Vec<_> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks", "steps.breaks"], "{found:?}");
}

/// A value tried of what an op or a function with a type parameter gives is of one type, and is
/// tried of its calls at that type alone.
#[test]
fn what_a_generic_call_is_held_to_is_said_of_its_calls_at_the_same_types() {
    let held = |of_a: &str, of_b: &str, is: &str| {
        format!(
            "interface held[T]\n  op at(n: int) → T\n\
            rule r_met must then ∀ a ∈ held[{of_a}] · ∀ b ∈ held[{of_b}] · a.at(1) = \"a\" ∧ {is}\n"
        )
    };
    assert_eq!(told(&held("text", "int", "b.at(1) = 1")), (Vec::new(), 0));
    for text in [
        held("text", "text", "b.at(1) = \"b\""),
        held("text", "int", "b.at(1) = 1 ∧ b.at(1) = 2"),
    ] {
        let (found, _) = told(&text);
        assert_eq!(found.len(), 1, "{text}{found:?}");
        assert_eq!(found[0].0, "steps.breaks");
    }
    // Two functions whose answers turn on each other say at a type parameter what they do at text.
    let stored = |params: &str, ty: &str| {
        let text = format!(
            "fn code{params}(value: {ty}) → list[int]\n\
            fn kept{params}(value: {ty}) → list[int]\n  via met_by {{ answer = code(value) }}\n\
            \x20 rule reads_back must then read_kept(result) = value\n\
            fn read_kept{params}(bytes: list[int]) → {ty}?\n\
            \x20 via met_by {{ answer = the value ∈ {ty} where kept(value) = bytes }}\n\
            \x20 rule gives_only_what_was_kept must then (\n\
            \x20   match result | none → true | @value → kept(value) = bytes\n  )\n"
        );
        let (found, _) = told(&text);
        found.into_iter().map(|(code, _)| code).collect::<Vec<_>>()
    };
    assert_eq!(stored("[T]", "T"), stored("", "text"));
}

#[test]
fn an_answer_of_a_providers_definition_reads_the_provider_and_the_input() {
    let stall = |op: &str, answer: &str, input: &str| {
        format!(
            "interface shop\n  op price({op}) → int\n\
            record stall {{ base: int }}\n  provides shop\n    op price\n\
            \x20     via met_by {{ answer = {answer} }}\n\
            \x20     rule is_above must then answer > this.base ∧ answer > {input}\n"
        )
    };
    let above = |input: &str| {
        format!("match this.base < {input} | true → {input} + 1 | false → this.base + 1")
    };
    assert_eq!(
        told(&stall("int", &above("input"), "input")),
        (Vec::new(), 0)
    );
    assert_eq!(told(&stall("of_day: int", &above("of_day"), "of_day")).1, 0);
    let (found, _) = told(&stall("int", "this.base + 1", "input"));
    let codes: Vec<_> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks"], "{found:?}");
}

#[test]
fn an_answer_that_does_not_meet_the_contract_breaks_where_it_fails() {
    let (found, _) = told(
        "fn above(n: int) → int\n  via met_by { answer = match n = 3 | true → 0 | false → n + 1 }\n\
        \x20 rule is_above must then result > n\n",
    );
    let [(code, words)] = found.as_slice() else {
        panic!("one break, not {found:?}");
    };
    assert_eq!(code, "steps.breaks");
    assert!(
        words.contains("the answer `via met_by` states does not meet"),
        "{words}"
    );
    assert!(words.contains("`a.above.n` = 3"), "{words}");
}

/// An answer by two functions that call themselves, each of which one rule of the contract
/// reads. The function names what shows the first of these, and `rest` follows the second.
fn ends(rest: &str) -> String {
    format!(
        "fn more(xs: list[int]) → int\n  | [] → 0\n  | [@x, ...@rest] → more(rest) + abs(x)\n\
        \x20 rule is_no_less must then result ≥ 0\n\
        fn less(xs: list[int]) → int\n  | [] → 0\n  | [@x, ...@rest] → less(rest) - abs(x)\n\
        \x20 rule is_no_more must then result ≤ 0\n\
        record ends {{ low: int, high: int }}\n\
        fn ends_of(xs: list[int]) → ends\n\
        \x20 via met_by {{ answer = ends {{ low = less(xs), high = more(xs) }} }}\n\
        \x20 via holds_by {{ rules = {{ more.is_no_less }} }}\n\
        \x20 rule is_high must then result.high ≥ 0\n\
        \x20 rule is_low must then result.low ≤ 0\n{rest}"
    )
}

#[test]
fn a_rule_of_a_contract_is_shown_by_the_rules_it_names_and_else_by_those_of_the_function() {
    let named = ends("    via holds_by { rules = { less.is_no_more } }\n");
    assert_eq!(told(&named), (Vec::new(), 0));
}

#[test]
fn an_answer_that_is_not_shown_names_the_rule_it_is_not_shown_to_meet() {
    let design = Design::load(&ends(""));
    let little = std::num::NonZeroU64::new(200_000).expect("it is not zero");
    let checked = design.checked_in(little);
    let found: Vec<_> = checked.findings().collect();
    let [one] = found.as_slice() else {
        panic!("one finding for the function, not {}", found.len());
    };
    let words = Plainly(&one.message()).to_string();
    assert_eq!(one.code().to_string(), "steps.undecided", "{words}");
    let said = "the answer is not shown to meet `a.ends_of.is_low`";
    assert!(words.contains(said), "{words}");
}

#[test]
fn an_answer_breaks_where_one_rule_does_though_another_is_not_shown() {
    let (found, _) = told(&ends("  rule is_none must then result.low = 0\n"));
    let [(code, words)] = found.as_slice() else {
        panic!("one finding for the function, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
    assert!(words.contains("`a.ends_of.xs` = ["), "{words}");
}

#[test]
fn an_answer_outside_the_type_is_told_once_where_it_is_written() {
    let (found, _) = told(
        "type high = int where self > 3\n\
        fn above(n: int) → high ∈ high where self ≥ n\n  via met_by { answer = n }\n",
    );
    let codes: Vec<_> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["types.refinement"], "{found:?}");
}

#[test]
fn an_undecided_goal_tells_what_the_solver_found_and_whether_it_was_evaluated() {
    let evaluated = "fn doubled(held: list[int]) → int\n  via met_by { answer = sum n ∈ held · n + n }\n\
        \x20 rule is_twice_the_sum must then result = (sum n ∈ held · n) + (sum n ∈ held · n)\n";
    let at_a_few = "fn low(n: int) → int ∈ int where self < n\n\
        rule gives_five must then ∃ n ∈ int · low(n) = 5\n";
    let told_of: [(&str, &[&str]); 2] = [
        (
            evaluated,
            &["evaluation with them shows it holds: ", ".held` = ["],
        ),
        (at_a_few, &["what is stated of every value of a type"]),
    ];
    for (text, parts) in told_of {
        let (found, _) = told(text);
        let [(_, words)] = found.as_slice() else {
            panic!("one undecided goal, not {found:?}");
        };
        assert!(parts.iter().all(|part| words.contains(part)), "{words}");
    }
}

#[test]
fn what_reads_the_function_is_not_given_the_answer() {
    let (found, _) = told(
        "fn above(n: int) → int ∈ int where self > n\n  via met_by { answer = n + 1 }\n\
        fn next(n: int) → int = above(n)\n  rule is_next must then result = n + 1\n",
    );
    let codes: Vec<_> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks"], "{found:?}");
}

#[test]
fn what_rests_on_the_contract_shows_no_wrong_answer_of_it() {
    // `n` is an answer of `f` only where something bounds `g` by `n`, and what bounds it
    // here is what is asked: `f` is at least `g`.
    for bounded in [
        "fn g(n: int) → int ∈ int\nrule is_low must then ∀ n ∈ int · g(n) ≤ f(n)\n\
        fn f(n: int) → int ∈ int where self ≥ g(n)\n",
        "fn h(n: int) → int = f(n)\n  rule is_low must then result ≤ f(n)\n\
        fn g(n: int) → int ∈ int where self ≤ h(n)\nfn f(n: int) → int ∈ int where self ≥ g(n)\n",
        "interface shop\n  op g(n: int) → int\n\
        rule is_low must when shop.g then answer ≤ f(this, n)\n\
        fn f(s: shop, n: int) → int ∈ int where self ≥ s.g(n)\n",
    ] {
        let (found, _) = told(&format!("{bounded}  via met_by {{ answer = n }}\n"));
        let [(code, words)] = found.as_slice() else {
            panic!("one error of {bounded}, not {found:?}");
        };
        assert!(code.starts_with("steps."), "{code}: {words}");
    }
}

#[test]
fn an_answer_is_shown_by_a_rule_that_reads_an_interface_unless_a_definition_reads_the_function() {
    let names = "via holds_by { rules = { above.is_above } }\n";
    let answer = "via met_by { answer = above(s) }\n";
    // The function names it, or the rule of its contract does.
    for contract in [
        format!(" ∈ int where self > s.base()\n  {answer}  {names}"),
        format!("\n  {answer}  rule is_more must then result > s.base()\n    {names}"),
    ] {
        let design = |defined: &str| {
            format!(
                "interface shop\n  op base() → (int where self ≥ 1)\n\
                record stall {{ at: (int where self ≥ 1) }}\n  provides shop\n    op base = {defined}\n\
                fn above(s: shop) → int = s.base() + 1\n  rule is_above must then result > s.base()\n\
                fn f(s: shop) → (int where self ≥ 1){contract}"
            )
        };
        assert_eq!(told(&design("this.at")), (Vec::new(), 0));
        let (found, _) = told(&design("f(this)"));
        let said = found.iter().find(|(code, _)| code == "attrs.no_reason");
        let words = said.map(|(_, words)| words.as_str());
        let why = "a definition of that op reads this";
        assert!(words.is_some_and(|words| words.contains(why)), "{found:?}");
    }
}

#[test]
fn an_answer_takes_what_an_interface_promises_unless_a_definition_reads_the_function() {
    let design = |defined: &str| {
        format!(
            "interface shop\n  op base() → (int where self ≥ 1)\n\
            record stall {{ at: (int where self ≥ 1) }}\n  provides shop\n    op base = {defined}\n\
            fn f(s: shop) → int ∈ int where self = s.base() ∧ self ≥ 1\n\
            \x20 via met_by {{ answer = s.base() }}\n"
        )
    };
    assert_eq!(told(&design("this.at")), (Vec::new(), 0));
    // Each function answers by the op whose definition reads the other.
    let in_turn = "interface shop\n  op base() → (int where self ≥ 1)\n  op other() → (int where self ≥ 1)\n\
        record stall { at: int }\n  provides shop\n    op base = g(this)\n    op other = f(this)\n\
        fn f(s: shop) → int ∈ int where self = s.base() ∧ self ≥ 1\n  via met_by { answer = s.base() }\n\
        fn g(s: shop) → int ∈ int where self = s.other() ∧ self ≥ 1\n  via met_by { answer = s.other() }\n";
    for (text, open) in [(design("f(this)"), 1), (in_turn.to_owned(), 2)] {
        let (found, _) = told(&text);
        let undecided = found.iter().filter(|(code, _)| code.starts_with("steps."));
        assert_eq!(undecided.count(), open, "{text}: {found:?}");
    }
}

#[test]
fn an_answer_that_answers_nothing_is_an_error() {
    let hint = |answer: &str| format!("\n  via met_by {{ answer = {answer} }}\n");
    for (text, why) in [
        (
            format!("fn f(n: int) → int = n{}", hint("n")),
            "its body gives its value",
        ),
        (
            format!("fn f(n: int) → int{}", hint("n")),
            "nothing is stated of what it gives",
        ),
        (
            format!("fn f(n: int) → int ∈ int where self > n{}", hint("f(n)")),
            "the answer rests on it",
        ),
        (
            format!(
                "fn f(n: int) → int ∈ int where self > n{}fn g(n: int) → int ∈ int where self = f(n)\n",
                hint("g(n)")
            ),
            "the answer rests on it",
        ),
        (
            "interface shop\n  op price(int) → int\n    via met_by { answer = 1 }\n".to_owned(),
            "each type that provides the interface gives its own value",
        ),
    ] {
        let (found, _) = told(&text);
        let mut said = found.iter().filter(|(code, _)| code == "attrs.no_answer");
        let Some((_, words)) = said.next() else {
            panic!("no `attrs.no_answer` of {text}, but {found:?}");
        };
        assert!(words.contains(why), "{words}");
    }
}
