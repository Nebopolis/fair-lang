//! The small changes of a file at the boundary of the language: each reads,
//! and none is of what the file states.

use fair_lang_base::{Diags, FileId};

use crate::Language;

/// Each change of `text`, as what it changes and what to.
fn changes(text: &str) -> Vec<(&str, String)> {
    let file = Language::new().read(FileId::of_design(0), text);
    assert!(Diags::of(&file).into_iter().next().is_none(), "{text}");
    (file.changes(text).into_iter())
        .map(|change| {
            let was = &text[change.at.start() as usize..change.at.end() as usize];
            (was, change.becomes)
        })
        .collect()
}

fn assert_changes(line: &str, expected: &[(&str, &str)]) {
    let text = format!("# fair\n{line}\n");
    let expected: Vec<(&str, String)> = (expected.iter())
        .map(|(was, becomes)| (*was, (*becomes).to_owned()))
        .collect();
    assert_eq!(changes(&text), expected, "{line}");
}

#[test]
fn each_condition_of_a_row_goes_in_turn() {
    assert_changes(
        "fn f(a: bool, b: bool, c: bool) → bool = a ∧ ¬ b ∧ (a ∨ c)",
        &[
            ("a", "true"),
            ("¬", ""),
            ("¬ b", "true"),
            ("a", "false"),
            ("a ∨ c", "true"),
            ("c", "false"),
        ],
    );
}

#[test]
fn an_operator_a_number_and_an_answer_become_another_of_their_kind() {
    assert_changes("fn f(a: int) → int = a + 1", &[("+", "-"), ("1", "2")]);
    assert_changes(
        "fn f(a: set[int]) → bool = ∀ x ∈ a · x ∈ a",
        &[("∀", "∃"), ("∈", "∉")],
    );
    assert_changes("fn f(a: set[int]) → int = min x ∈ a · x", &[("min", "max")]);
    assert_changes(
        "fn f(a: int, b: int) → int = match a | 0 → a | 1 when a < b → b | _ → a",
        &[
            ("a", "b"),
            ("when a < b ", ""),
            ("<", "≤"),
            ("b", "a"),
            ("a", "b"),
        ],
    );
}

#[test]
fn a_case_line_answers_as_another_does_and_a_step_drops_what_it_calls() {
    assert_changes(
        "fn f(a: int) → bool\n  | 0 → true\n  | _ → false",
        &[("true", "false"), ("false", "true")],
    );
    assert_changes(
        "machine m over a.b on c initial d\n  d on e when a.x → f do g(a), h",
        &[("when a.x ", ""), ("do g(a), h", "")],
    );
}

#[test]
fn a_rule_and_an_attribute_change_in_nothing() {
    assert_changes("rule r must then ∀ x ∈ int · x > 1 ∧ x < 3", &[]);
    assert_changes(
        "fn f(a: int) → bool = a > 1\n  via lib.x { on = true, most = 3 }",
        &[(">", "≥"), ("1", "2")],
    );
    assert_changes(
        "record r { a: int = 1 via x.y { n = 2 }, b: int = 3 }",
        &[("1", "2"), ("3", "4")],
    );
}
