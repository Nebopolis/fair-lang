//! Rules about a text cut at a separator, of every length, and what showing
//! them turned on, such as a rule asked in parts.

use super::binders::{breaking, found};

#[test]
fn a_text_is_cut_at_the_first_place_of_a_separator_of_one_letter() {
    let hint = "  via holds_by { rules = { strings.is_cut.is_of_the_whole, strings.is_cut.is_at_one_place } }\n";
    let text = format!(
        "use std.strings\n\
        type single = text where length(self) = 1\n\
        rule r_cut must then ∀ a, b ∈ text · ∀ s ∈ single · ¬ strings.contains(a, s) ⇒ (match split_once(a ++ s ++ b, s) | none → false | (@c, @d) → c = a ∧ d = b)\n{hint}\
        rule r_equal must then ∀ t, a, b ∈ text · ∀ s ∈ single · t = a ++ s ++ b ∧ ¬ strings.contains(a, s) ⇒ split_once(t, s) = (a, b)\n{hint}\
        rule r_none must then ∀ a ∈ text · ∀ s ∈ single · ¬ strings.contains(a, s) ⇒ split_once(a, s) = none\n\
        rule r_two_letters must then ∀ a, b, s ∈ text · length(s) = 2 ∧ ¬ strings.contains(a, s) ⇒ split_once(a ++ s ++ b, s) = (a, b)\n\
        rule r_one_in_it must then ∀ a, b ∈ text · ∀ s ∈ single · split_once(a ++ s ++ b, s) = (a, b)\n",
    );
    assert_eq!(found(&text), breaking(&["r_two_letters", "r_one_in_it"]));
}

#[test]
fn a_text_is_split_at_each_place_of_its_separator() {
    let hint = "  via holds_by { rules = { strings.is_cut.is_of_the_whole, strings.is_cut.is_at_one_place } }\n";
    let text = format!(
        "use std.strings\n\
        type mark = text where self ≠ \"\"\n\
        rule r_written must then strings.split(\"a::b::::c\", \"::\") = [\"a\", \"b\", \"\", \"c\"]\n\
        rule r_written_parts must then ∀ part ∈ strings.split(\"a::b:::c\", \"::\") · ¬ strings.contains(part, \"::\")\n\
        rule r_no_part_holds_it must then ∀ t ∈ text · ∀ s ∈ mark · ∀ part ∈ strings.split(t, s) · ¬ strings.contains(part, s)\n\
        rule r_joined_again must then ∀ t ∈ text · ∀ s ∈ mark · strings.join(strings.split(t, s), s) = t\n\
        rule r_whole must then ∀ t ∈ text · ∀ s ∈ mark · ¬ strings.contains(t, s) ⇒ strings.split(t, s) = [t]\n\
        rule r_one_more must then ∀ a, b ∈ text · ¬ strings.contains(a, \"/\") ⇒ strings.split(a ++ \"/\" ++ b, \"/\") = [a] ++ strings.split(b, \"/\")\n{hint}\
        rule r_always_whole must then ∀ t ∈ text · strings.split(t, \"/\") = [t]\n",
    );
    assert_eq!(found(&text), breaking(&["r_always_whole"]));
}

#[test]
fn a_joined_list_splits_back_into_its_parts() {
    let text = "use std.strings\n\
        fn through(ts: list[text], sep: text) → text\n  \
          | [], _ → \"\"\n  \
          | [@t], _ → t\n  \
          | [@t, ...@rest], @s → strings.joined(t, s, through(rest, s))\n  \
          rule is_what_join_gives must then result = strings.join(ts, sep)\n  \
          rule splits_back must when length(sep) = 1 ∧ ts ≠ [] ∧ (∀ t ∈ ts · ¬ strings.contains(t, sep)) then strings.split(result, sep) = ts\n    \
            via holds_by { rules = { strings.joined.cuts_back } }\n  \
          rule always_splits_back must when length(sep) = 1 ∧ ts ≠ [] then strings.split(result, sep) = ts\n";
    assert_eq!(found(text), breaking(&["always_splits_back"]));
}

#[test]
fn a_list_with_nothing_twice_holds_no_value_before_the_place_it_is_read_at() {
    let text = "use std.sets\n\
        rule r_place must then ∀ l ∈ list[text] · ∀ at ∈ 0 .. length(l) - 1 · sets.distinct(l) ⇒ (match nth(l, at) | none → false | @x → x ∉ take(l, at))\n  \
        via holds_by { rules = { sets.distinct.holds_each_value_at_one_place } }\n\
        rule r_any_list must then ∀ l ∈ list[text] · ∀ at ∈ 0 .. length(l) - 1 · (match nth(l, at) | none → false | @x → x ∉ take(l, at))\n";
    assert_eq!(found(text), breaking(&["r_any_list"]));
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
