//! Rules about a text cut at a separator, of every length, and what showing
//! them turned on: a rule that names its own function, and one asked in parts.

use super::binders::{breaking, found};

#[test]
fn a_text_is_cut_at_the_first_place_of_a_separator_of_one_letter() {
    let hint = "  via holds_by { rules = { strings.is_cut.is_at_one_place } }\n";
    let text = format!(
        "use std.strings\n\
        type single = text where length(self) = 1\n\
        rule r_cut must then ∀ a, b ∈ text · ∀ s ∈ single · ¬ strings.contains(a, s) ⇒ split_once(a ++ s ++ b, s) = (a, b)\n{hint}\
        rule r_equal must then ∀ t, a, b ∈ text · ∀ s ∈ single · t = a ++ s ++ b ∧ ¬ strings.contains(a, s) ⇒ split_once(t, s) = (a, b)\n{hint}\
        rule r_none must then ∀ a ∈ text · ∀ s ∈ single · ¬ strings.contains(a, s) ⇒ split_once(a, s) = none\n\
        rule r_two_letters must then ∀ a, b, s ∈ text · length(s) = 2 ∧ ¬ strings.contains(a, s) ⇒ split_once(a ++ s ++ b, s) = (a, b)\n\
        rule r_one_in_it must then ∀ a, b ∈ text · ∀ s ∈ single · split_once(a ++ s ++ b, s) = (a, b)\n",
    );
    assert_eq!(found(&text), breaking(&["r_two_letters", "r_one_in_it"]));
}

#[test]
fn a_list_with_nothing_twice_holds_each_value_at_the_place_it_is_read_at() {
    let text = "use std.sets\n\
        rule r_place must then ∀ l ∈ list[text] · ∀ at ∈ 0 .. length(l) - 1 · sets.distinct(l) ⇒ (match nth(l, at) | none → false | @x → index(l, x) = at)\n  \
        via holds_by { rules = { sets.distinct.holds_each_value_at_one_place } }\n\
        rule r_any_list must then ∀ l ∈ list[text] · ∀ at ∈ 0 .. length(l) - 1 · (match nth(l, at) | none → false | @x → index(l, x) = at)\n";
    assert_eq!(found(text), breaking(&["r_any_list"]));
}

/// A rule states what its function gives, so one that names the function is no
/// call of it, and the function is read by its body as before.
#[test]
fn a_rule_that_names_its_own_function_leaves_the_function_read_by_its_body() {
    let text = "\
fn within(xs: set[int], most: int) → bool = ∀ x ∈ xs · x ≤ most
  rule of_more must when result then ∀ more ∈ int · most ≤ more ⇒ within(xs, more)
  rule of_less must when result then ∀ less ∈ int · less ≤ most ⇒ within(xs, less)
rule r_both must then ∀ a, b ∈ set[int] · ∀ m ∈ int · within(a, m) ∧ within(b, m) ⇒ within(a ∪ b, m)
";
    assert_eq!(found(text), breaking(&["of_less"]));
}

/// Each heading alone is shown in little work, and the two at once in more than
/// a rule has.
#[test]
fn a_rule_over_a_written_set_is_shown_at_each_member() {
    let text = "use std.strings\n\
        fn below(raw: text) → text = (\n  \
          match strings.first_line(raw)\n  \
          | @line when starts_with(line, \"#\") → strings.tail(raw, length(raw) - length(line) - 1)\n  \
          | _ → raw\n\
        )\n\
        rule r_each must then ∀ h ∈ { \"# a\", \"# a 1\" } · ∀ rest ∈ text · strings.first_line(h ++ \"\\n\" ++ rest) = h ∧ below(h ++ \"\\n\" ++ rest) = rest\n\
        rule r_not_the_last must then ∀ h ∈ { \"# a\", \"b\" } · ∀ rest ∈ text · below(h ++ \"\\n\" ++ rest) = rest\n";
    assert_eq!(found(text), breaking(&["r_not_the_last"]));
}
