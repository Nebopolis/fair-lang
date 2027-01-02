//! Rules the solver leaves open, computed at each small value of what they
//! read: one a value breaks shows that value, one none breaks says the size
//! it holds up to, and `via upto` accepts that size.

use std::num::NonZeroU64;

use super::Design;
use crate::ModelCheck;
use fair_base::Plainly;
use fair_interp::interp::interpreted::Interpreted;

/// Each finding of `text`: its code and its words.
fn found(text: &str) -> Vec<(String, String)> {
    said(&Design::load(text).checked())
}

/// Each finding of `checked`: its code and its words.
fn said(checked: &ModelCheck<'_, Interpreted>) -> Vec<(String, String)> {
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    each.collect()
}

/// The one finding of `text`.
fn only(text: &str) -> (String, String) {
    let found = found(text);
    let [one] = found.as_slice() else {
        panic!("one finding, not {found:?}");
    };
    one.clone()
}

/// A function that reverses a list by calling itself, which no induction the
/// solver tries reads through.
const REV: &str =
    "fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n";

#[test]
fn a_rule_a_small_value_breaks_shows_it_where_the_solver_runs_out() {
    let design = Design::load(&format!("{REV}  rule r must then rev(result) = result\n"));
    let work = NonZeroU64::new(20_000).expect("some work");
    let found = said(&design.checked_in(work));
    let [(code, words)] = found.as_slice() else {
        panic!("one finding, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
    assert!(words.contains("`a.rev.xs` = [0, 1]"), "{words}");
}

#[test]
fn a_rule_no_small_value_breaks_says_the_size_to_state() {
    let (code, words) = only(&format!("{REV}  rule r must then rev(result) = xs\n"));
    assert_eq!(code, "steps.undecided", "{words}");
    assert!(
        words.contains("it holds at every value up to size "),
        "{words}"
    );
    assert!(words.contains("`via upto { size = "), "{words}");
}

#[test]
fn a_rule_stated_to_a_size_is_checked_to_it_and_shown_as_no_more() {
    let (code, words) = only(&format!(
        "{REV}  rule r must then rev(result) = xs\n    via upto {{ size = 3 }}\n"
    ));
    assert_eq!(code, "steps.up_to", "{words}");
    assert!(words.contains("up to size 3"), "{words}");
}

#[test]
fn a_rule_stated_to_a_size_breaks_at_a_value_of_it() {
    let (code, words) = only(&format!(
        "{REV}  rule r must then rev(result) = result\n    via upto {{ size = 3 }}\n"
    ));
    assert_eq!(code, "steps.breaks", "{words}");
}

#[test]
fn a_law_stated_to_a_size_is_shown_as_no_more() {
    let text = "fn twice(n: int) = n × (n + 1) ≥ 0\n  via law\n  via upto { size = 3 }\n";
    let (code, words) = only(text);
    assert_eq!(code, "steps.up_to", "{words}");
}

#[test]
fn a_rule_that_asks_some_value_of_an_endless_type_is_not_broken_by_the_few_read() {
    // 12 is no small value, and only it answers.
    let text =
        "rule r must then ∀ n ∈ int · n × n ≥ 0 ⇒ (∃ m ∈ int · m × m = 144 ∧ m × n = 12 × n)\n";
    let found = found(text);
    let breaks = found.iter().any(|(code, _)| code == "steps.breaks");
    assert!(!breaks, "{found:?}");
}

#[test]
fn a_function_with_no_body_gives_what_its_contract_allows_and_shows_it() {
    let text = "pub fn load(n: int) → int\n  rule r_load must then result ≥ 0\n\
        fn busy(n: int) = load(n) × load(n) ≥ 1\n  rule r must then result\n    via upto { size = 1 }\n";
    let found = found(text);
    let [(code, words)] = found.as_slice() else {
        panic!("one finding, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
    assert!(words.contains("`a.load`(0) = 0"), "{words}");
}

#[test]
fn a_contract_at_every_key_is_given_at_the_calls_that_name_its_tables() {
    let merged = "fn held(b: int?, o: int?, t: int?) → int? = match o = b | true → t | false → o\n\
        pub fn merged(b: map[text, int], o: map[text, int], t: map[text, int]) → map[text, int]\n\
        rule r_merged must then ∀ b, o, t ∈ map[text, int] · ∀ k ∈ text · \
        lookup(merged(b, o, t), k) = held(lookup(b, k), lookup(o, k), lookup(t, k))\n";
    let rule = |says: &str| {
        let text = format!(
            "{merged}fn asked(b: map[text, int], o: map[text, int]) = {says}\n  rule r must then result\n"
        );
        let codes = steps(&text).into_iter();
        // Whether `r_merged` conflicts with anything is not decided.
        codes
            .filter(|code| code != "steps.stated_undecided")
            .collect::<Vec<_>>()
    };
    assert_eq!(rule("merged(b, b, o) = o"), Vec::<String>::new());
    // It gives `o` there, and what it gives at the keys read is known.
    assert_eq!(rule("merged(b, o, b) = b"), ["steps.breaks"]);
}

/// The codes of the findings of `text` that say a rule holds, breaks or is open.
fn steps(text: &str) -> Vec<String> {
    let each = found(text).into_iter().map(|(code, _)| code);
    each.filter(|code| code.starts_with("steps.")).collect()
}

#[test]
fn a_law_is_no_reason_for_itself() {
    let flag = "pub fn flag(n: bool) → bool\nrule r must then ∀ n ∈ bool · flag(n)\n  via upto { size = 1 }\n";
    // It is part of what `flag` is, and conflicts with nothing.
    assert_eq!(steps(flag), Vec::<String>::new());
}

#[test]
fn a_rule_over_an_endless_type_inside_another_is_read_at_what_its_terms_make() {
    // The length is no value the rule writes, and breaks it or shows it.
    let three = "fn three(b: bool) → int = length([b, b, b])\n";
    let every =
        format!("{three}  rule r must then ∀ n ∈ int · n ≠ result\n    via upto {{ size = 1 }}\n");
    assert_eq!(steps(&every), ["steps.breaks"]);
    let some =
        format!("{three}  rule r must then ∃ n ∈ int · n = result\n    via upto {{ size = 1 }}\n");
    assert_eq!(steps(&some), Vec::<String>::new());
}

#[test]
fn a_value_a_call_was_given_breaks_nothing_where_not_all_said_of_it_was_read() {
    let part = "pub fn f(n: int) → int\npub fn g(n: int) → int\n\
        rule r_link must then ∀ n ∈ int · g(n) = f(n + 1)\nrule r_g must then ∀ n ∈ int · g(n) ≥ 0\n\
        fn total(n: int) → int = f(n) + g(n)\n  rule r must then result ≥ 0\n    via upto { size = 1 }\n";
    let codes = steps(part);
    assert!(
        !codes.iter().any(|code| code == "steps.breaks"),
        "{codes:?}"
    );
    assert!(
        codes.iter().any(|code| code == "steps.undecided"),
        "{codes:?}"
    );
}

#[test]
fn the_values_tried_differ_in_what_a_loop_orders_and_a_set_holds() {
    let top = "fn top(a: int, b: int) → int = max x ∈ { a, b } · x\n  rule r must then result = b\n    via upto { size = 1 }\n";
    assert_eq!(steps(top), ["steps.breaks"]);
    let three = "record Task { done: bool, id: text }\nfn held(s: set[Task]) → int = length(s)\n  rule r must then result ≤ 2\n    via upto { size = 3 }\n";
    assert_eq!(steps(three), ["steps.breaks"]);
}

#[test]
fn a_type_with_few_plain_values_is_tried_at_each_that_differs() {
    // Each set of three is of values the plain ones do not hold.
    let held = |ty: &str, most: usize| {
        steps(&format!(
            "{ty}\nfn held(s: set[Kind]) → int = length(s)\n  rule r must then result ≤ {most}\n    via upto {{ size = {} }}\n",
            most + 1
        ))
    };
    for ty in [
        "type Kind = int where 1900 ≤ self ∧ self ≤ 2100",
        "type Kind = ratio where 0 ≤ self ∧ self ≤ 1",
        "record Kind { read: bool, write: bool }",
    ] {
        assert_eq!(held(ty, 2), ["steps.breaks"], "{ty}");
    }
    // A type that has no more is tried whole, which shows the rule at every size.
    let whole = held("type Kind = int where 1 ≤ self ∧ self ≤ 2", 2);
    assert!(whole.is_empty(), "{whole:?}");
}

#[test]
fn a_value_whose_type_gives_no_answer_is_not_left_out_unsaid() {
    let text = "enum Day = mon | tue\npub fn open_on(d: Day) → bool\n\
        type Slot = Day where self = Day.mon ∨ open_on(self)\nfn f(d: Slot) → bool = d = Day.mon\n\
        rule r must then result\n    via upto { size = 1 }\n";
    let text = text.replace("\nrule r", "\n  rule r");
    let codes = steps(&text);
    assert!(!codes.is_empty(), "{codes:?}");
}

#[test]
fn a_law_that_reads_a_call_the_goal_does_not_make_rules_nothing_out() {
    let text = "pub fn total(xs: list[int]) → int\nrule r_twice must then ∀ xs ∈ list[int] · total(xs ++ xs) = 2 × total(xs)\n\
        fn f(xs: list[int]) → int = total(xs)\n  rule r must then result ≥ 0\n    via upto { size = 1 }\n";
    let codes = steps(text);
    assert!(
        codes.iter().any(|code| code == "steps.undecided"),
        "{codes:?}"
    );
}

#[test]
fn a_type_that_grows_each_time_it_holds_itself_leaves_its_goals_undecided() {
    let (code, words) = only(
        "record nest[T] { item: int, held: T, next: nest[list[T]]? }\n\
         fn f(x: nest[int]) → int = x.item + 1\n  rule r must then result > x.item\n",
    );
    assert_eq!(code, "steps.undecided", "{words}");
    assert!(words.contains("a type that grows each time"), "{words}");
}

#[test]
fn a_rule_only_a_huge_list_breaks_is_undecided_at_the_limit_on_members() {
    for most in ["1_000_000", "4_611_686_018_427_387_904"] {
        let (code, words) = only(&format!(
            "fn size_of(l: list[int]) → int = length(l)\n  rule r must then result ≤ {most}\n"
        ));
        assert_eq!(code, "steps.undecided", "{words}");
        assert!(words.contains("the limit on members"), "{words}");
    }
}

#[test]
fn a_record_compared_whole_with_one_the_design_writes_is_tried_as_that_one() {
    let codes_where = |guard: &str| {
        steps(&format!(
            "use std.observed {{ observed }}\nenum st = open | shut\nenum ev = asked {{ got: size }} via observed\n\
             record size {{ wide: int, high: int }}\nconst usual: size = size {{ wide = 20_000_000, high = 2048 }}\n\
             record box {{ state: st }}\nvar own: box\nmachine m over own.state on ev initial open terminal shut\n\
             \x20 open on asked {{ @got }}\n    | {guard} → shut\n    | else → stay\n  rule r must then ◇ (state = shut)\n"
        ))
    };
    let never = codes_where("got = usual ∧ got ≠ usual");
    assert!(never.contains(&"steps.breaks".to_owned()), "{never:?}");
    let usual = codes_where("got = usual");
    assert!(!usual.contains(&"steps.breaks".to_owned()), "{usual:?}");
}

#[test]
fn a_rule_over_letters_breaks_at_one_that_two_written_texts_share() {
    for in_both in [
        "strings.made_of(t, \"bcd\") ∧ strings.made_of(t, \"cde\")",
        "∀ c ∈ strings.chars(t) · strings.contains(\"bcd\", c) ∧ strings.contains(\"cde\", c)",
    ] {
        let (code, words) = only(&format!(
            "use std.strings\nfn f(t: text) → bool = {in_both}\n\
             \x20 rule r must when result then t = \"\"\n    via upto {{ size = 1 }}\n"
        ));
        assert_eq!(code, "steps.breaks", "{in_both}: {words}");
    }
}

#[test]
fn a_text_only_a_type_writes_is_tried() {
    let (code, words) = only(
        "use std.strings\ntype mark = text where self ∈ { \"a\", \"m\" }\n\
         fn f(m: mark) → text = \"0\" ++ m\n\
         \x20 rule r must then strings.made_of(result, \"0a\")\n    via upto { size = 2 }\n",
    );
    assert_eq!(code, "steps.breaks", "{words}");
    assert!(words.contains("0m"), "{words}");
}

#[test]
fn a_size_no_value_of_which_meets_what_is_given_says_so() {
    let long = "fn long(xs: (list[int] where length(self) ≥ 4)) → list[int] = rev(xs)\n  rule r must then rev(result) = xs\n    via upto { size = 3 }\n";
    let (code, words) = only(&format!("{REV}{long}"));
    assert_eq!(code, "steps.undecided", "{words}");
    assert!(words.contains("no value up to size 3 meets"), "{words}");
}
