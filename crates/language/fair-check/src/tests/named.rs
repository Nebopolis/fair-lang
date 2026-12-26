//! Rules and definitions that name by `via holds_by` the bodies that show
//! them: a hint decides a question in less work, and never lets a false one
//! hold.

use super::Design;
use fair_base::Plainly;

/// Each error and warning of `text`: its code and its words.
fn found(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    each.collect()
}

/// A function that reverses a list by calling itself, which no induction the
/// solver tries reads through.
const REV: &str =
    "fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n";

#[test]
fn an_undecided_rule_says_to_name_the_bodies_that_show_it() {
    let rule = "rule r must then ∀ xs ∈ list[int] · rev(rev(xs)) = xs\n";
    let named = format!("{REV}{rule}  via holds_by {{ bodies = {{ rev }} }}\n");
    for (text, said) in [
        (
            format!("{REV}{rule}"),
            "name the functions and ops whose bodies show it by `via holds_by { bodies = { … } }`",
        ),
        (named, "what `via holds_by` names does not show it"),
    ] {
        let found = found(&text);
        let [(code, words)] = found.as_slice() else {
            panic!("one finding, not {found:?}");
        };
        assert_eq!(code, "steps.undecided", "{words}");
        assert!(words.contains(said), "{words}");
    }
}

#[test]
fn a_false_rule_that_names_too_little_breaks_by_every_body() {
    let text = "fn twice(n: int) → int = n + n\n\
        fn thrice(n: int) → int = twice(n) + n\n\
        rule r must then ∀ n ∈ int · thrice(n) ≥ n\n  via holds_by { bodies = { thrice } }\n";
    let found = found(text);
    let [(code, words)] = found.as_slice() else {
        panic!("one finding, not {found:?}");
    };
    assert_eq!(code, "steps.breaks", "{words}");
}

#[test]
fn a_true_rule_that_names_too_little_holds_by_every_body() {
    let text = "fn same(n: int) → int = n\n\
        fn passes(m: int, n: int) → bool = 2 × m ≥ 3 × n + 1 ∧ m ≥ 0\n\
        fn above(n: int) → int ∈ int where passes(self, n)\n\
        fn of_a_contract(n: int) → int = above(n)\n\
        \x20 rule r_contract must then result ≥ n\n    via holds_by { bodies = { same } }\n\
        fn of_a_type(n: (int where passes(self, 0))) → int = 3 × n\n\
        \x20 rule r_type must then result ≥ 2\n    via holds_by { bodies = { same } }\n";
    assert_eq!(found(text), []);
}

#[test]
fn a_body_left_unread_shows_no_type_it_does_not_keep() {
    let text = "fn low(n: int) → (int where self ≥ 0) = n\n\
        fn same(n: int) → int = n\n\
        rule r must then ∀ n ∈ int · low(n) ≥ 0\n  via holds_by { bodies = { same } }\n";
    let codes: Vec<String> = (found(text).into_iter()).map(|(code, _)| code).collect();
    assert_eq!(codes, ["steps.breaks", "types.refinement"]);
}

#[test]
fn a_type_is_not_shown_by_the_type_of_a_body_that_rests_on_it() {
    let cycle = |hint: &str| {
        format!(
            "type pos = int where self ≥ 1\n\
            fn odd(n: (int where self ≥ 0)) → pos = match n | 0 → 0 | _ → even(n - 1)\n{hint}\
            fn even(n: (int where self ≥ 0)) → pos = match n | 0 → 0 | _ → odd(n - 1)\n{hint}"
        )
    };
    let codes = |text: &str| -> Vec<String> {
        let found = found(text);
        found.into_iter().map(|(code, _)| code).collect()
    };
    let bare = codes(&cycle(""));
    assert_ne!(bare, Vec::<String>::new());
    assert_eq!(codes(&cycle("  via holds_by { bodies = { odd } }\n")), bare);
}
