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
    match Grammar::of().checked() {
        Ok(checked) => checked,
        Err(conflicts) => panic!("{conflicts:?}"),
    }
}

fn read<E: Entry<Store = Store>>(text: &str) -> FileTree<Store, E::Out> {
    checked::<E>().read(&Lexed::read(FileId::of_design(0), text))
}

/// The text `text` is written as, where each of its lines reads as `E`.
fn written<E: Entry<Store = Store>>(text: &str) -> String
where
    E::Out: Diagnosed,
{
    let tree = read::<E>(text);
    let errors: Vec<_> = Diags::of(&tree)
        .into_iter()
        .map(|diag| (diag.at().start(), diag.what().to_string()))
        .collect();
    assert_eq!(errors, [], "{text}");
    let file = tree.file();
    (checked::<E>().write_from::<E>(tree.lines(), tree.store(), file)).unwrap_or_default()
}

#[test]
fn each_entry_of_the_grammar_reads_in_one_way() {
    assert_eq!(Grammar::<ValueRule>::of().conflicts(), []);
    assert_eq!(Grammar::<ExprRule>::of().conflicts(), []);
    assert_eq!(Grammar::<TypeWhereRule>::of().conflicts(), []);
    assert_eq!(Grammar::<PatRule>::of().conflicts(), []);
    assert_eq!(Grammar::<CaseRule>::of().conflicts(), []);
}

const VALUES: &str = "\
first[int](xs).f' + r { f = v, g, ...h } - _ { held = 0 }
[a, 5ms, \"a\\n\"] ++ [] ∪ { a, b } ∖ {} ∩ r {}
a = b ⇒ c ≠ d ⇔ e < f ∨ (g ≤ h ∧ ¬ (i > j)) ∨ ¬ ¬ k
(a ⇒ b) ⇒ -a × (b + c) / --d
x ∈ 0 .. n - 1 ∧ y ∉ -5 .. 5 ∧ s ⊆ t
x' := y + 1 ∧ z' :∈ text
□ ◇ p ∧ once q ∧ p until q ∧ a before b
◇≤ 2 × limit · ¬ (a ∧ b)
e is v { f = @y, @g, etc } ∨ e is ∈ list[T]? ∨ none? = T[(f(x))]
x ∈ (int where self > 0) ∪ text
(∀ x, y ∈ S where x ≠ y · ∃ z ∈ T · z = x) ∧ Q
each j ∈ js where j.state ∉ ended · j.key
each j ∈ js where j.state ∉ ended by j.at desc by j.key · j.key
min x ∈ S by x.k desc by x.at
the x ∈ S where x.k = 1
(the x ∈ S where p) = none ∨ f(the y ∈ T where q)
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
    assert_eq!(written::<ValueRule>(VALUES), VALUES);
    assert_eq!(written::<CaseRule>(CASES), CASES);
    let types = "list[(pool where held > 0)]? ∪ none ∪ jobs.job where self ≠ none\n";
    assert_eq!(written::<TypeWhereRule>(types), types);
}

#[test]
fn text_that_is_not_in_its_one_form_is_written_in_it() {
    let loose = "\
((a)) ∧ (b ∨ c) ∧ ((d ∧ e))
x∈( set [int] ) ∪ {a,b}
none ? = (none)?
(a .. b) + (c × d) ∪ (e ∪ f)
¬(a = b) ∧ (∀ x ∈ S · (∃ y ∈ T · Q)) ∧ ¬(p)
match (x) | a → (1) | else → (match y | b → 2)
((int where self > 0))
(◇≤ d · (a ∧ b)) ∨ c
";
    let one = "\
a ∧ (b ∨ c) ∧ (d ∧ e)
x ∈ set[int] ∪ { a, b }
none? = none?
(a .. b) + c × d ∪ (e ∪ f)
¬ (a = b) ∧ (∀ x ∈ S · ∃ y ∈ T · Q) ∧ ¬ p
match x | a → 1 | else → (match y | b → 2)
(int where self > 0)
(◇≤ d · a ∧ b) ∨ c
";
    assert_eq!(written::<ValueRule>(loose), one);
    assert_eq!(written::<ValueRule>(one), one);
    // A refinement that ends its form is written with no parentheses.
    assert_eq!(
        written::<TypeWhereRule>("(((int)) where (a))\n"),
        "int where a\n"
    );
}

#[test]
fn a_type_is_the_tree_the_same_text_is_as_an_expression() {
    for text in [
        "set[int]",
        "list[T]?",
        "(int where self > 0)",
        "a ∪ b ∪ jobs.c[K, V]??",
        "none ∪ ({ idle, busy })",
    ] {
        let as_type = read::<TypeRule>(text);
        let as_expr = read::<ExprRule>(text);
        let roots: (Vec<_>, Vec<_>) = (
            as_type
                .lines()
                .iter()
                .map(|line| line.is().ok().copied())
                .collect(),
            as_expr
                .lines()
                .iter()
                .map(|line| line.is().ok().copied())
                .collect(),
        );
        assert_eq!(roots.0, roots.1, "{text}");
        // The same nodes in the same order, each from the same bytes.
        assert_eq!(
            format!("{:?}", as_type.store()),
            format!("{:?}", as_expr.store()),
            "{text}"
        );
    }
}

#[test]
fn a_form_that_would_read_two_ways_does_not_read() {
    // Each line with the byte its one error is at.
    let wrong = [
        ("a = b = c", 6),
        ("¬ a = b", 5),
        ("a ∧ b ∨ c", 8),
        ("◇≤ d · a ∧ b ∨ c", 20),
        ("∀ x ∈ s by k", 12),
        ("x is [a, ..._]", 12),
        ("x is { a + 1 }", 9),
        ("a is b is c", 7),
        ("a ∧ ∀ x ∈ S · P", 6),
        ("a ∨ match x | b → 1", 6),
        ("match x | a → match y | b → 1", 16),
        ("f(?)", 2),
        ("each x ∈ S where P", 20),
        ("min x ∈ S by k1, k2", 17),
        ("the x ∈ S where p · x", 20),
        ("the x ∈ S", 11),
        ("the x, y ∈ S where p", 5),
        ("◇≤ 30s done", 11),
        ("x is (p)", 7),
        ("r { until }", 10),
        ("r { etc = 1 }", 4),
        ("x is retry { until }", 19),
        ("r { f: v }", 5),
        ("a.b[1]", 4),
        ("t.0.01", 2),
        ("t.1e2", 2),
        ("t.1ms", 2),
    ];
    for (text, at) in wrong {
        let tree = read::<ValueRule>(text);
        let found: Vec<_> = Diags::of(&tree)
            .into_iter()
            .map(|diag| diag.at().start())
            .collect();
        assert_eq!(found, [at], "{text}");
    }
}

#[test]
fn tuples_parse_format_and_round_trip_cleanly() {
    let vals = "\
(a, b)
(a, (b, c), d)
t.0 + t.1.2 + t.0.1.2.3 + t.0.field
match pair | (@k, @v) → (v, k) | (_, none) → (0, 1)
x is (p, q) ∧ y is (@a, (@b, _))
";
    assert_eq!(written::<ValueRule>(vals), vals);

    let tys = "\
(int, text)
(int, text)?
(int, text) where self.0 > 0
list[((int, text) where self.0 > 0)]
set[(NodeKey, Link)]
(NodeKey, Cell?)? where self ≠ none
";
    assert_eq!(written::<TypeWhereRule>(tys), tys);
}
