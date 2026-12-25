//! The expressions, types and patterns of the language at the boundary of
//! their grammar: text in, a tree, the one text out.

use fair_lang_base::{Diagnosed, Diags, FileId};

use crate::expression::{ExprRule, TypeRule, TypeWhereRule, ValueRule};
use crate::lex::Lexed;
use crate::pattern::{CaseRule, PatRule};
use crate::rules::{Firsts, Grammar};
use crate::tree::FileTree;
use crate::{Entry, Store};

fn checked<E: Entry>() -> Firsts<E> {
    todo!()
}

fn read<E: Entry<Store = Store>>(text: &str) -> FileTree<Store, E::Out> {
    todo!()
}

/// The text `text` is written as, where each of its lines reads as `E`.
fn written<E: Entry<Store = Store>>(text: &str) -> String
where
    E::Out: Diagnosed,
{
    todo!()
}

#[test]
fn each_entry_of_the_grammar_reads_in_one_way() {
    todo!()
}

const VALUES: &str = "\
first[int](xs).f' + r { f = v, g, ...h } - _ { held = 0 }
[a, 5ms, \"a\\n\"] ++ [] ∪ { a, b } ∖ {} ∩ r {}
a = b ⇒ c ≠ d ⇔ e < f ∨ (g ≤ h ∧ ¬ (i > j)) ∨ ¬ ¬ k
(a ⇒ b) ⇒ -a × (b + c) / --d
x ∈ 0 .. n - 1 ∧ y ∉ -5 .. 5 ∧ s ⊆ t
□ ◇ p ∧ once q ∧ p until q ∧ a before b
◇≤ 2 × limit · ¬ (a ∧ b)
e is v { f = @y, @g, etc } ∨ e is ∈ list[T]? ∨ none? = T[(f(x))]
x ∈ (int where self > 0) ∪ text
(∀ x, y ∈ S where x ≠ y · ∃ z ∈ T · z = x) ∧ Q
each j ∈ js where j.state ∉ ended · j.key
min x ∈ S by x.k desc by x.at
x.type(a).for[T].on? = r { type = int, `etc` = 1, `until`, ...x.`etc` }
a ∨ (match x | b, _ when c → 1 | else → (match y | @z → z))
? ∈ { queued, parked } interim queued
? where result > 0
?
";

const CASES: &str = "\
| job { state = queued, @result }, [@first, ...@rest] when result ≠ none → retry { until = now }
| running, -1 .. 8, [etc], [_, etc], jobs.type { on = @x, `etc` = _, etc } → (count x ∈ rest · x)
| \"a\", true, none, { a, b }, jobs.queued, retry {}, [] → 0
";

#[test]
fn every_form_reads_and_is_written_back_to_the_same_bytes() {
    todo!()
}

#[test]
fn text_that_is_not_in_its_one_form_is_written_in_it() {
    todo!()
}

#[test]
fn a_type_is_the_tree_the_same_text_is_as_an_expression() {
    todo!()
}

#[test]
fn a_form_that_would_read_two_ways_does_not_read() {
    todo!()
}

#[test]
fn tuples_parse_format_and_round_trip_cleanly() {
    todo!()
}
