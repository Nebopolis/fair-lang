//! What a rule over a binder of known members decides, as the members
//! grow and as its bodies settle it or fail to compute.

use super::Design;
use crate::codes::{FlowsCode, ShapesCode, StepsCode};
use fair_base::{DeclaredCode, Plainly};

/// Each finding on the design of `text`, with the node on the line it
/// starts at.
pub(super) fn found(text: &str) -> Vec<(&'static DeclaredCode, String)> {
    let source = format!("# fair\n{text}");
    let design = Design::load(text);
    let checked = design.checked();
    let found = checked.findings().map(|shown| {
        let start = usize::try_from(shown.span().start()).expect("a small file");
        let line = source[..start].rfind('\n').map_or(0, |end| end + 1);
        let mut words = source[line..].split_whitespace();
        let node = words.nth(1).expect("a named node");
        (shown.code(), node.to_owned())
    });
    found.collect()
}

/// That each of `rules` breaks.
pub(super) fn breaking(rules: &[&str]) -> Vec<(&'static DeclaredCode, String)> {
    let breaks = StepsCode::Breaks.declared();
    rules
        .iter()
        .map(|rule| (breaks, (*rule).to_owned()))
        .collect()
}

#[test]
fn two_variables_of_one_binder_decide_as_one_binder_nested_in_another() {
    // Two variables over 150 members read 22,500 tuples.
    let ints: Vec<String> = (1..=150).map(|n| n.to_string()).collect();
    let text = format!(
        "const s: set[int] = {{ {} }}\n\
        rule r_pairs must then ∀ a, b ∈ s · a + b > 1\n\
        rule r_nested must then ∀ a ∈ s · ∀ b ∈ s · a + b > 1\n\
        rule r_pairs_break must then ∀ a, b ∈ s · a + b > 2\n\
        rule r_nested_break must then ∀ a ∈ s · ∀ b ∈ s · a + b > 2\n",
        ints.join(", "),
    );
    assert_eq!(found(&text), breaking(&["r_pairs_break", "r_nested_break"]));
}

#[test]
fn a_binder_past_a_goals_work_breaks_on_its_first_false_body_and_else_is_undecided() {
    // Four variables over 32 members read 1,048,576 tuples, past a goal's work.
    let ints: Vec<String> = (1..=32).map(|n| n.to_string()).collect();
    let text = format!(
        "const s: set[int] = {{ {} }}\n\
        rule r_first must then ∀ a, b, c, d ∈ s · a + b + c + d > 4\n\
        rule r_spent must then ∀ a, b, c, d ∈ s · a + b + c + d > 3\n",
        ints.join(", "),
    );
    let mut expected = breaking(&["r_first"]);
    expected.push((StepsCode::Undecided.declared(), "r_spent".to_owned()));
    assert_eq!(found(&text), expected);
}

#[test]
fn a_builder_with_keys_holds_each_member_once_in_the_order_of_its_keys() {
    let text = "use std.sets\n\
        record job { no: int, name: text }\n\
        const jobs: set[job] = { job { no = 2, name = \"b\" }, job { no = 1, name = \"c\" }, job { no = 3, name = \"a\" } }\n\
        fn by_no(s: set[job]) → list[job] = each j ∈ s by j.no · j\n\
        fn small(s: set[job]) → list[job] = each j ∈ s where j.no < 5 by j.no · j\n\
        fn words(s: set[text]) → list[text] = each w ∈ s by w · w\n\
        rule r_numbers must then (each j ∈ jobs by j.no · j.name) = [\"c\", \"b\", \"a\"]\n\
        rule r_last_first must then (each j ∈ jobs where j.no ≠ 2 by j.no desc · j.no) = [3, 1]\n\
        rule r_two_keys must then (each p ∈ { (1, \"b\"), (1, \"a\"), (0, \"z\") } by p.0 desc by p.1 · p.1) = [\"a\", \"b\", \"z\"]\n\
        rule r_all must then ∀ s ∈ set[job] · sets.set_of(by_no(s)) = s\n\
        rule r_once must then ∀ s ∈ set[job] · sets.distinct(by_no(s))\n\
        rule r_in_turn must then ∀ s ∈ set[job] · ∀ a, b ∈ s · sets.precedes(by_no(s), a, b) ⇒ a.no ≤ b.no\n\
        rule r_taken must then ∀ s ∈ set[job] · ∀ j ∈ small(s) · j ∈ s ∧ j.no < 5\n\
        rule r_two must then ∀ s ∈ set[text] · ∀ at ∈ 1 .. length(words(s)) - 1 · nth(words(s), at - 1) ≠ nth(words(s), at)\n\
        rule r_beside must then ∀ s ∈ set[text] · ∀ pair ∈ zip(words(s), drop(words(s), 1)) · pair.0 ≠ pair.1\n\
        rule r_all_small must then ∀ s ∈ set[job] · ∀ j ∈ by_no(s) · j.no < 5\n\
        rule r_never_tied must then ∀ s ∈ set[job] · ∀ a, b ∈ s · sets.precedes(by_no(s), a, b) ⇒ a.no < b.no\n";
    assert_eq!(found(text), breaking(&["r_all_small", "r_never_tied"]));
}

#[test]
fn a_false_body_settles_every_member_where_another_does_not_compute() {
    let text = "const ahead: list[int] = [1, 3]\nconst behind: list[int] = [3, 1]\n\
        rule r_ahead must then ∀ x ∈ ahead · 6 / (x - 3) > 0\n\
        rule r_behind must then ∀ x ∈ behind · 6 / (x - 3) > 0\n";
    assert_eq!(found(text), breaking(&["r_ahead", "r_behind"]));
}

#[test]
fn a_false_body_settles_every_member_whatever_the_order_of_its_members() {
    // The solver reads the binder over `0..100` by its ends, and not member by member.
    let text = "const ahead: list[int] = [3, 9]\nconst behind: list[int] = [9, 3]\n\
        rule r_ahead must then ∀ x ∈ ahead · x > 5 ∧ (∀ i ∈ 0..100 · i ≥ 0)\n\
        rule r_behind must then ∀ x ∈ behind · x > 5 ∧ (∀ i ∈ 0..100 · i ≥ 0)\n";
    assert_eq!(found(text), breaking(&["r_ahead", "r_behind"]));
}

#[test]
fn a_range_of_any_length_decides_as_its_ints_do() {
    for last in [64, 65, 100] {
        // Each binder over `1 .. LAST`, with what it gives where `h` is 0.
        let rows = [
            ("count x ∈ 1 .. LAST · x > h + 5", last - 5),
            ("count x, y ∈ 1 .. LAST · x + y > h", last * last),
            ("sum x ∈ 1 .. LAST · x", last * (last + 1) / 2),
            ("max x ∈ 1 .. LAST · x + h", last),
            ("min x ∈ 1 .. LAST · x + h", 1),
            ("length(each x ∈ 1 .. LAST where x > h · x)", last),
        ];
        let mut text = vec![format!(
            "const zero: int = 0\n\
            fn large(h: int) → bool = ∀ x ∈ 1 .. {last} · x > h\n  \
            rule r_all must when h = 0 then result\n  rule r_most must when h = 1 then result\n\
            fn found(h: int) → bool = ∃ x ∈ 1 .. {last} · x > h\n  \
            rule r_some must when h = 63 then result\n  \
            rule r_past must when h = 200 then result\n\
            rule r_large must then ∀ x ∈ 1 .. {last} · x > zero + 5\n\
            rule r_pairs must then ∀ x, y ∈ 1 .. {last} · x + y > zero + 1\n"
        )];
        let mut broken = vec![
            "r_most".to_owned(),
            "r_past".to_owned(),
            "r_large".to_owned(),
        ];
        for (nth, (binder, gives)) in rows.iter().enumerate() {
            let binder = binder.replace("LAST", &last.to_string());
            let more = gives + 1;
            text.push(format!(
                "fn f{nth}(h: int) → int = {binder}\n  \
                rule r_more_{nth} must when h = 0 then result = {more}\n\
                rule r_computed_{nth} must then f{nth}(zero) = {gives}\n"
            ));
            broken.push(format!("r_more_{nth}"));
        }
        let mut said: Vec<String> = Vec::new();
        for (code, node) in found(&text.concat()) {
            assert_eq!(code, StepsCode::Breaks.declared(), "{last}: {node}");
            said.push(node);
        }
        broken.sort();
        said.sort();
        assert_eq!(said, broken, "{last}");
    }
}

#[test]
fn a_count_of_pairs_over_a_long_range_of_an_open_end_ends_soon() {
    // Every model of the range has 100 ints or more, so 10,000 pairs or more.
    let text = "fn far(h: int) → int = count a, b ∈ 1 .. 100 + h · a + b > 9 + h\n  \
        rule r_exact must when h ≥ 0 ∧ h ≤ 1 then result = 60\n\
        fn near(h: int) → int = count a, b ∈ 1 .. h · a ≠ b\n  \
        rule r_near must when h = 3 then result = 6\n  \
        rule r_nearer must when h = 3 then result = 5\n";
    assert_eq!(found(text), breaking(&["r_exact", "r_nearer"]));
}

#[test]
fn a_range_past_a_goals_work_breaks_on_an_early_int_and_never_faults() {
    let text = "rule r_first must then ∀ x ∈ 1 .. 1000000000 · x > 5\n\
        rule r_last must then ∀ x ∈ 1 .. 1000000000 · x < 1000000000\n\
        fn past(h: int) → int = min x ∈ 1 .. 100 where x > h · x\n  \
        rule r_none must when h = 200 then result = 1\n";
    let mut expected = breaking(&["r_first"]);
    let undecided = StepsCode::Undecided.declared();
    expected.extend(["r_none", "r_last"].map(|rule| (undecided, rule.to_owned())));
    let mut said = found(text);
    let order = |(_, node): &(_, String)| node.clone();
    said.sort_by_key(order);
    expected.sort_by_key(order);
    assert_eq!(said, expected);
}

#[test]
fn a_goal_is_charged_the_bodies_a_call_reads_whichever_goal_computed_it_first() {
    // Each call of `all_over` reads 490,000 bodies: two fit a goal's work and three do not.
    let ints: Vec<String> = (1..=700).map(|n| n.to_string()).collect();
    let head = format!(
        "const s: set[int] = {{ {} }}\nfn all_over(k: int) → bool = ∀ a, b ∈ s · a + b > k\n",
        ints.join(", "),
    );
    // Warmed first, the last call `r_spent` makes, past its work, is one `r_warm` computed.
    let warm = "rule r_warm must then all_over(-1) ∧ all_over(1)\n";
    let spent = "rule r_spent must then all_over(0) ∧ all_over(1) ∧ all_over(-1)\n";
    let expected = vec![(StepsCode::Undecided.declared(), "r_spent".to_owned())];
    let without_literal = |src: &str| -> Vec<_> {
        found(src)
            .into_iter()
            .filter(|(code, _)| *code != ShapesCode::LiteralRule.declared())
            .collect()
    };
    assert_eq!(without_literal(&format!("{head}{warm}{spent}")), expected);
    assert_eq!(without_literal(&format!("{head}{spent}{warm}")), expected);
}

#[test]
fn a_const_read_by_calls_at_three_arguments_is_charged_once() {
    let ints: Vec<String> = (1..=600).map(|n| n.to_string()).collect();
    let text = format!(
        "const s: set[int] = {{ {} }}\nconst all_pos: bool = ∀ a, b ∈ s · a + b > 0\n\
        fn ok(k: int) → bool = all_pos ∧ k > 0\n\
        rule r must then ok(1) ∧ ok(2) ∧ ok(3)\n",
        ints.join(", "),
    );
    let filtered: Vec<_> = found(&text)
        .into_iter()
        .filter(|(code, _)| *code != ShapesCode::LiteralRule.declared())
        .collect();
    assert_eq!(filtered, Vec::new());
}

/// The record `p { k, v }` and the const `name` of a `p` with `k = n` and
/// `v = n + 1` for each n from 1 to `most`.
fn pairs(name: &str, most: usize) -> String {
    let each: Vec<String> = (1..=most)
        .map(|n| format!("p {{ k = {n}, v = {} }}", n + 1))
        .collect();
    format!("const {name}: set[p] = {{ {} }}\n", each.join(", "))
}

#[test]
fn an_equality_conjunct_decides_as_a_scan_of_every_member_does() {
    // `¬(x.k ≠ 3)` is no equality, so it reads every member.
    let text = format!(
        "record p {{ k: int, v: int }}\n{}\
        rule r_some must then ∃ x ∈ ps · x.k = 3 ∧ x.v = 4\n\
        rule r_some_scan must then ∃ x ∈ ps · ¬(x.k ≠ 3) ∧ x.v = 4\n\
        rule r_none must then ∃ x ∈ ps · 3 = x.k ∧ x.v = 5\n\
        rule r_none_scan must then ∃ x ∈ ps · ¬(x.k ≠ 3) ∧ x.v = 5\n\
        rule r_count must then (count x ∈ ps · x.k = 2) = 1\n\
        rule r_where must then ∀ x ∈ ps where x.k = 4 · x.v = 6\n\
        rule r_where_scan must then ∀ x ∈ ps where ¬(x.k ≠ 4) · x.v = 6\n",
        pairs("ps", 5),
    );
    assert_eq!(
        found(&text),
        breaking(&["r_none", "r_none_scan", "r_where", "r_where_scan"])
    );
}

#[test]
fn a_join_of_two_variables_decides_as_a_scan_of_every_tuple_does() {
    // Over 1,100 members a scan reads 1,210,000 tuples, past a goal's work.
    let text = format!(
        "record p {{ k: int, v: int }}\n{}{}\
        rule r_few must then ∃ a, b ∈ few · a.v = b.k ∧ b.v = 4\n\
        rule r_few_scan must then ∃ a, b ∈ few · ¬(a.v ≠ b.k) ∧ b.v = 4\n\
        rule r_few_none must then ∃ a, b ∈ few · b.k = a.v ∧ a.v = 9\n\
        rule r_few_none_scan must then ∃ a, b ∈ few · ¬(b.k ≠ a.v) ∧ a.v = 9\n\
        rule r_many must then ∃ a, b ∈ many · a.v = b.k ∧ b.v = 1101\n\
        rule r_many_none must then ∃ a, b ∈ many · a.v = b.k ∧ b.v = 0\n\
        rule r_nested_none must then ∃ a ∈ many · (∃ b ∈ many · b.k = a.v ∧ b.v = 0)\n",
        pairs("few", 5),
        pairs("many", 1100),
    );
    let expected = breaking(&[
        "r_few_none",
        "r_few_none_scan",
        "r_many_none",
        "r_nested_none",
    ]);
    assert_eq!(found(&text), expected);
}

#[test]
fn a_conjunct_whose_other_side_reads_the_variable_reads_every_member() {
    let text = format!(
        "record p {{ k: int, v: int }}\n{}{}\
        rule r_self must then ∃ x ∈ few · x.k = x.v - 1\n\
        rule r_self_none must then ∃ x ∈ few · x.k = x.v\n\
        rule r_spent must then ∃ a, b ∈ many · a.v = b.k + 0 ∧ b.v < 0\n\
        enum shade = lit {{ n: int }} | dark\nrecord q {{ s: shade, k: int }}\n\
        const qs: set[q] = {{ q {{ s = shade.lit {{ n = 2 }}, k = 2 }}, q {{ s = shade.dark, k = 3 }} }}\n\
        rule r_bound must then ∃ x ∈ qs · x.s is lit {{ @n }} ∧ x.k = n\n\
        rule r_bound_none must then ∃ x ∈ qs · x.s is lit {{ @n }} ∧ x.k = n + 1\n",
        pairs("few", 5),
        pairs("many", 1100),
    );
    let mut expected = breaking(&["r_self_none", "r_bound_none"]);
    expected.push((StepsCode::Undecided.declared(), "r_spent".to_owned()));
    assert_eq!(found(&text), expected);
}

/// The sets `s` of the ints 1 to 10 and `m` of the ints 1 to 245, and the
/// rules of `rules`, where `heavy` reads 60,025 bodies of `a`: read once for
/// each `a`, ten of them fit a goal's work, and twenty do not.
fn heavy(rules: &str) -> String {
    let ints = |most: usize| {
        (1..=most)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let heavy = "(∀ c, d ∈ m · c + d + a > 0)";
    format!(
        "const s: set[int] = {{ {} }}\nconst m: set[int] = {{ {} }}\n{}",
        ints(10),
        ints(245),
        rules.replace("heavy", heavy),
    )
}

#[test]
fn a_filter_of_the_first_variable_is_read_once_for_each_of_its_members() {
    let text = heavy(
        "rule r_holds must then ∀ a, b ∈ s where heavy · a + b > 0\n\
        rule r_last must then ∀ a, b ∈ s where heavy · a + b < 20\n\
        rule r_after must then ∀ a, b ∈ s where b > 10 ∧ heavy ∧ heavy · a + b < 0\n",
    );
    assert_eq!(found(&text), breaking(&["r_last"]));
}

#[test]
fn the_premise_of_an_implication_narrows_every_tuple() {
    let text = format!(
        "{}record p {{ k: int, v: int }}\n{}\
        rule r_premise_last must then ∀ a, b ∈ many · a.k > 1099 ⇒ b.v < 1101\n\
        rule r_picked_last must then ∀ a, b ∈ many · a.k = 1100 ⇒ b.v < 1101\n",
        heavy(
            "rule r_holds must then ∀ a, b ∈ s · heavy ⇒ a + b > 0\n\
            rule r_last must then ∀ a, b ∈ s · heavy ⇒ a + b < 20\n",
        ),
        pairs("many", 1100),
    );
    assert_eq!(
        found(&text),
        breaking(&["r_last", "r_premise_last", "r_picked_last"])
    );
}

#[test]
fn a_conjunct_of_both_variables_is_read_of_every_tuple() {
    let text = format!(
        "record p {{ k: int, v: int }}\n{}\
        rule r_first must then ∀ a, b ∈ many where a.k < 2 ∧ b.k < 2 · a.v > 0\n\
        rule r_both must then ∀ a, b ∈ many where a.k + b.k < 3 · a.v > 0\n",
        pairs("many", 1100),
    );
    let expected = vec![(StepsCode::Undecided.declared(), "r_both".to_owned())];
    assert_eq!(found(&text), expected);
}

#[test]
fn a_narrowed_binder_decides_as_a_scan_of_every_tuple_does() {
    // Each `_scan` twin reads `b` in its conjunct, which no walk narrows by.
    let text = "fn open(x: int) → bool\n\
        const s: set[int] = { 1, 2, 3, 4 }\n\
        rule r_open must then ∀ a, b ∈ s where a > 2 ∨ open(a) · a + b > 3\n\
        rule r_open_scan must then ∀ a, b ∈ s where a > 2 ∨ open(a) ∨ b < 0 · a + b > 3\n\
        rule r_open_breaks must then ∀ a, b ∈ s where a > 2 ∨ open(a) · a + b > 4\n\
        rule r_open_breaks_scan must then ∀ a, b ∈ s where a > 2 ∨ open(a) ∨ b < 0 · a + b > 4\n\
        rule r_open_false must then ∀ a, b ∈ s where (a > 2 ∨ open(a)) ∧ a > 5 · a + b > 9\n\
        rule r_open_false_scan must then ∀ a, b ∈ s where (a > 2 ∨ open(a) ∨ b < 0) ∧ a > 5 · a + b > 9\n\
        rule r_fails must then ∀ a, b ∈ s where 6 / (a - 3) > 0 · a + b > 5\n\
        rule r_fails_scan must then ∀ a, b ∈ s where 6 / (a - 3) > 0 ∨ b < 0 · a + b > 5\n\
        rule r_some must then ∃ a, b ∈ s · 6 / (a - 3) > 0 ∧ a + b > 8\n\
        rule r_some_scan must then ∃ a, b ∈ s · (6 / (a - 3) > 0 ∨ b < 0) ∧ a + b > 8\n\
        rule r_count must then (count a, b ∈ s · a > 3 ∧ b > 1) = 3\n\
        rule r_count_scan must then (count a, b ∈ s · (a > 3 ∨ b < 0) ∧ b > 1) = 3\n";
    // `r_open` and its twin read `open`, which has no body, so each is a law that states it.
    let stated = StepsCode::StatedUndecided.declared();
    let shown = [
        StepsCode::Breaks,
        StepsCode::Undecided,
        StepsCode::StatedUndecided,
    ]
    .map(StepsCode::declared);
    let decided: Vec<_> = (found(text).into_iter())
        .filter(|(code, _)| shown.contains(code))
        .collect();
    let mut expected = breaking(&[
        "r_open_breaks",
        "r_open_breaks_scan",
        "r_fails",
        "r_fails_scan",
        "r_some",
        "r_some_scan",
    ]);
    expected.extend(["r_open", "r_open_scan"].map(|rule| (stated, rule.to_owned())));
    assert_eq!(decided, expected);
}

#[test]
fn a_binder_gives_the_solver_the_value_evaluation_computes() {
    // Each binder over one, two and three names, with what it gives where `h` is 0.
    let rows = [
        ("count a ∈ triple · a > h + 1", 2),
        ("count a, b ∈ triple · a + b > h", 9),
        ("count a, b ∈ triple where a < b + h · b > h + 2", 2),
        ("count a, b, c ∈ triple · a + b + c > h + 7", 4),
        ("count a ∈ { 1, h + 1, 2 } · a > h", 2),
        ("count a, b ∈ { 1, h + 1, 2 } · a ≠ b", 2),
        ("count a ∈ twice · a = h + 1", 2),
        ("count a, b ∈ twice · a = b + h", 5),
        ("count a, b, c ∈ twice · a + b + c = h + 3", 8),
        ("count a, b ∈ 1 .. 3 · a ≤ b + h", 6),
        ("count a, b ∈ hue · a ≠ b ∨ h > 0", 6),
        ("length(each a ∈ triple · a + h)", 3),
        ("sum a ∈ { 1, h + 1, 2 } · a", 3),
        ("sum a ∈ twice · a + h", 4),
        ("min a ∈ triple · a + h", 1),
        ("max a ∈ triple · a + h", 3),
        ("(∀ a, b ∈ triple · a + b > h + 1) → 1 | _ → 0", 1),
        ("(∃ a, b, c ∈ triple · a + b + c > h + 9) → 1 | _ → 0", 0),
    ];
    let mut text = vec![String::from(
        "const zero: int = 0\nconst triple: set[int] = { 1, 2, 3 }\n\
        const twice: list[int] = [1, 1, 2]\nenum hue = red | green | blue\n",
    )];
    let mut broken = Vec::new();
    for (nth, (binder, gives)) in rows.iter().enumerate() {
        let body = match binder.split_once(" → ") {
            Some((when, rest)) => format!("\n  | _ when {when} → {}", rest.replace(" |", "\n  |")),
            None => format!(" = {binder}"),
        };
        let more = gives + 1;
        text.push(format!(
            "fn f{nth}(h: int) → int{body}\n  \
            rule r_solved_{nth} must when h = 0 then result = {gives}\n  \
            rule r_more_{nth} must when h = 0 then result = {more}\n\
            rule r_computed_{nth} must then f{nth}(zero) = {gives}\n",
        ));
        broken.push(format!("r_more_{nth}"));
    }
    let broken: Vec<&str> = broken.iter().map(String::as_str).collect();
    assert_eq!(found(&text.concat()), breaking(&broken));
}

#[test]
fn a_count_of_tuples_over_an_unknown_collection_is_the_count_evaluation_gives() {
    let text = "fn apart(s: set[int]) → int = count a, b ∈ s · a ≠ b\n  \
        rule r_two must when length(s) = 2 then result = 2\n  \
        rule r_members must when length(s) = 2 then result ≤ 1\n\
        fn alike(xs: list[int]) → int = count a, b ∈ xs · a = b\n  \
        rule r_places must when length(xs) = 2 then result ≥ 2\n  \
        rule r_once must when length(xs) = 2 then result = 2\n\
        fn up(s: set[int], h: int) → int = count a, b, c ∈ s · a < b ∧ b < c + h\n  \
        rule r_none must when length(s) = 2 ∧ h = 0 then result = 0\n  \
        rule r_some must when length(s) = 2 ∧ h = 1 then result = 0\n\
        fn inner(s: set[int]) → bool = ∀ a ∈ s · (count b, c ∈ s · b ≠ a ∧ c = a) = 1\n  \
        rule r_inner must when length(s) = 2 then result\n  \
        rule r_inner_alone must when length(s) = 1 then result\n";
    let broken = ["r_members", "r_once", "r_some", "r_inner_alone"];
    assert_eq!(found(text), breaking(&broken));
}

#[test]
fn a_step_keeps_a_count_of_tuples_over_what_it_does_not_write() {
    let text = "enum state = open | shut\nenum event = tick | take { k: int }\n\
        record box { state: state, held: set[int], log: list[int], n: int }\n\
        machine m over box.state on event initial open\n  \
        open on tick → shut do bump\n  open on take { @k } → open do put(k)\n\
        effect bump writes n\n  rule r_bump must then n' := n + 1\n\
        effect put(k: int) writes held, log\n  \
        rule r_put must then held' := held ∪ { k } ∧ log' := log ++ [k]\n\
        rule r_held for m must when n' > n then (count a, b ∈ held' · a < b) = (count a, b ∈ held · a < b)\n\
        rule r_log for m must when n' > n then (count a, b ∈ log' · a < b) = (count a, b ∈ log · a < b)\n\
        rule r_none for m must then (count a, b ∈ held · a < b) = 0\n";
    let rules: Vec<_> = (found(text).into_iter())
        .filter(|(_, node)| node.starts_with("r_"))
        .collect();
    assert_eq!(rules, breaking(&["r_none"]));
}

#[test]
fn sum_binder_evaluates_lists_sets_filters_units_and_proves_symbolic_laws() {
    let text = "\
const nums: list[int] = [2, 2, 3]
const distinct_nums: set[int] = { 2, 2, 3 }
const empty_nums: list[int] = []
const spans: list[duration] = [10ms, 20ms]
rule r_list_keeps_dups must then (sum x ∈ nums · x) = 7
rule r_set_dedupes must then (sum x ∈ distinct_nums · x) = 5
rule r_empty_is_zero must then (sum x ∈ empty_nums · x) = 0
rule r_filtered must then (sum x ∈ [1, 2, 3, 4] where x > 2 · x) = 7
rule r_range must then (sum x ∈ 1..4 · x) = 10
rule r_units must then (sum d ∈ spans · d) = 30ms
rule r_sym_empty must then ∀ xs ∈ list[int] · xs = [] ⇒ (sum x ∈ xs · x) = 0
rule r_sym_nonneg must then ∀ xs ∈ list[int] · (∀ x ∈ xs · x ≥ 0) ⇒ (sum x ∈ xs · x) ≥ 0
rule r_sym_member_bound must then ∀ xs ∈ list[int] · (∀ x ∈ xs · x ≥ 0) ⇒ (∀ x ∈ xs · (sum y ∈ xs · y) ≥ x)
rule r_sym_set_pair must then ∀ a ∈ int · ∀ b ∈ int · a ≠ b ⇒ (sum x ∈ { a, b } · x) = a + b
rule r_sym_set_same must then ∀ a ∈ int · (sum x ∈ { a, a } · x) = a
";
    assert_eq!(found(text), vec![]);

    let bad_time = "\
const ts: list[time] = []
rule r_time must then (sum t ∈ ts · t) = 0ms
";
    let codes: Vec<_> = found(bad_time).into_iter().map(|(c, _)| c).collect();
    assert!(
        codes.contains(&fair_types::codes::TypesCode::Unit.declared()),
        "expected types.unit when summing time, got: {codes:?}"
    );
}

#[test]
fn filtered_list_each_proves_length_bounds_empty_and_all_pass_length() {
    let text = "\
fn keep_pos(xs: list[int]) → list[int] = each x ∈ xs where x > 0 · x
  rule r_bounded must then length(result) ≤ length(xs)
  rule r_all_positive must then ∀ y ∈ result · y > 0
  rule r_none_pass must when (∀ x ∈ xs · x ≤ 0) then length(result) = 0
  rule r_all_pass_len must when (∀ x ∈ xs · x > 0) then length(result) = length(xs)
const sample: list[int] = [-2, 3, 0, 5]
rule r_known must then keep_pos(sample) = [3, 5]
";
    let design = Design::load(text);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| format!("line {:?} {}: {:?}", f.span(), f.code(), f.message()))
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

#[test]
fn a_filtered_list_is_the_same_list_written_again_and_no_other() {
    let text = "\
record Tile { layer: text, no: int }

fn from(xs: list[int], ys: list[int], n: int) → list[int] = each x ∈ xs where x ≥ n · x × 2
  rule r_again must then result = (each y ∈ xs where y ≥ n · y × 2)
  rule r_equal_source must when xs = ys then result = (each y ∈ ys where y ≥ n · y × 2)
  rule x_condition must then result = (each x ∈ xs where x > n · x × 2)
  rule x_value must then result = (each x ∈ xs where x ≥ n · x × 3)
  rule x_source must then result = from(ys, xs, n)

fn of_layers(tiles: list[Tile], names: set[text]) → list[Tile] = each t ∈ tiles where t.layer ∈ names · t
  rule r_by_a_member must then result = (each t ∈ tiles where t.layer ∈ names · t)

fn some_layers(tiles: list[Tile], names: set[text]) → list[Tile] = each t ∈ tiles where (∃ n ∈ names · n = t.layer) · t
  rule r_by_an_inner_binder must then result = (each t ∈ tiles where (∃ n ∈ names · n = t.layer) · t)

rule x_one_of_three_is_another must then ∀ xs ∈ list[int] · (
  (each x ∈ xs where x > 0 · x) = (each x ∈ xs where x > 0 · x + 1)
  ∨ (each x ∈ xs where x > 0 · x) = (each x ∈ xs where x > 0 · x + 2)
  ∨ (each x ∈ xs where x > 0 · x + 1) = (each x ∈ xs where x > 0 · x + 2)
)
";
    let others = [
        "x_condition",
        "x_value",
        "x_source",
        "x_one_of_three_is_another",
    ];
    assert_eq!(found(text), breaking(&others));
}

#[test]
fn what_a_body_makes_is_one_where_the_values_it_reads_are_equal() {
    let text = "\
fn listed(xs: list[int], a: int, b: int) → list[int] = each x ∈ xs where x > a · x + a
  rule r_listed must when a = b then result = (each x ∈ xs where x > b · x + b)
  rule x_listed must when a ≠ b then result = (each x ∈ xs where x > b · x + b)
  rule x_swapped must then (each x ∈ xs where x > a · x + b) = (each x ∈ xs where x > b · x + a)

fn counted(xs: list[int], a: int, b: int) → int = count x ∈ xs · x = a
  rule r_counted must when a = b then result = (count x ∈ xs · x = b)
  rule x_counted must when a ≠ b then result = (count x ∈ xs · x = b)

fn kept(xs: set[int], a: int, b: int) → set[int] = each x ∈ xs where x > a · x
  rule r_kept must when a = b then result = (each x ∈ xs where x > b · x)
";
    let others = ["x_listed", "x_swapped", "x_counted"];
    assert_eq!(found(text), breaking(&others));
}

#[test]
fn a_filtered_list_equal_to_its_source_where_all_pass_is_never_broken() {
    // The verdict follows the order of the search for instances of
    // laws, so the rule proves or meets a limit as std's laws change.
    let text = "\
fn keep_pos(xs: list[int]) → list[int] = each x ∈ xs where x > 0 · x
  rule r_all_pass_eq must when (∀ x ∈ xs · x > 0) then result = xs
";
    let design = Design::load(text);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| (f.code(), Plainly(&f.message()).to_string()))
        .collect();
    let undecided = StepsCode::Undecided.declared();
    assert!(
        findings.iter().all(|(code, _)| *code == undecided),
        "{findings:?}"
    );
}

#[test]
fn flatten_and_collection_theories_prove_order_membership_and_congruent_sum() {
    let text = "\
use std.sets { set_of }

record Item { key: text, size: int }
enum Below = leaf | parts { children: list[Part] }
record Part { key: text, size: int, below: Below }

fn leaves(p: Part) → list[text] = (
  match p.below
  | Below.leaf → [p.key]
  | Below.parts { children = @cs } → flatten(each c ∈ cs · leaves(c))
)
  rule r_leaf_key must when p.below is leaf then result = [p.key]

fn resize(p: Part, k: int) → Part = (
  match p.below
  | Below.leaf → Part { key = p.key, size = k, below = Below.leaf }
  | Below.parts { children = @cs } → Part { key = p.key, size = p.size, below = Below.parts { children = each c ∈ cs · resize(c, k) } }
)
  rule r_resize_leaf_leaves must when p.below is leaf then leaves(result) = leaves(p)
  rule r_resize_preserves_leaves must then leaves(result) = leaves(p)

fn keep_pos(xs: list[int]) → list[int] = each x ∈ xs where x > 0 · x
  rule r_filtered_len must then length(result) ≤ length(xs)
  rule r_filtered_pos must then ∀ y ∈ result · y > 0

fn keep_pos_pair(xs: list[int], i: int, j: int) → list[int] = each x ∈ xs where x > 0 · x
  rule r_filtered_mono must when (0 ≤ i ∧ i < j ∧ j < length(result) ∧ (∀ a ∈ 0 .. length(xs) - 1 · nth(xs, a) = a)) then (match nth(result, i) | none → false | @vi → (match nth(result, j) | none → false | @vj → vi < vj))
  rule r_filtered_distinct must when (0 ≤ i ∧ i < j ∧ j < length(result) ∧ (∀ a ∈ 0 .. length(xs) - 1 · ∀ b ∈ 0 .. length(xs) - 1 · a < b ⇒ nth(xs, a) ≠ nth(xs, b))) then nth(result, i) ≠ nth(result, j)

fn sum_congruent(xs: list[Item]) → int = sum x ∈ xs · x.size
  rule r_sum_congruent must when (∀ x ∈ xs · x.size = 1) then result = (sum x ∈ xs · 1)

rule r_flatten_eval must then flatten([[1, 2], [], [3]]) = [1, 2, 3] ∧ flatten[int]([]) = []
rule r_flatten_empty must then ∀ ll ∈ list[list[int]] · length(ll) = 0 ⇒ flatten(ll) = []
rule r_flatten_single must then ∀ a ∈ list[int] · flatten([a]) = a
rule r_flatten_join must then ∀ a, b ∈ list[list[int]] · flatten(a ++ b) = flatten(a) ++ flatten(b)
rule r_flatten_member must then ∀ ll ∈ list[list[int]] · ∀ x ∈ int · (x ∈ flatten(ll)) ⇔ (∃ l ∈ ll · x ∈ l)
rule r_join_members must then ∀ a, b ∈ list[int] · set_of(a ++ b) = set_of(a) ∪ set_of(b)
rule r_sum_join must then ∀ a, b ∈ list[int] · (sum x ∈ a ++ b · x) = (sum x ∈ a · x) + (sum x ∈ b · x)
";
    let design = Design::load(text);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| format!("line {:?} {}: {:?}", f.span(), f.code(), f.message()))
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

#[test]
fn recursive_record_invariant_verifies_valid_constructors_and_rejects_broken_ones() {
    let base = "\
enum Below = leaf | parts { children: list[Part] }

fn size_of(p: Part) → int = (
  match p.below
  | Below.leaf → p.size
  | Below.parts { children = @cs } → (sum c ∈ cs · size_of(c))
)

record Part {
  key: text,
  size: int,
  below: Below
} where size = size_of(self)
";
    let valid = format!(
        "{base}\n\
fn rebuild(p: Part, n: int) → Part = (
  match p.below
  | Below.leaf → Part {{ key = p.key, size = n, below = Below.leaf }}
  | Below.parts {{ children = @cs }} → Part {{
      key = p.key,
      size = (sum c ∈ cs · c.size),
      below = Below.parts {{ children = cs }}
    }}
)

fn make_pair(a: Part, b: Part) → Part = Part {{
  key = \"root\",
  size = a.size + b.size,
  below = Below.parts {{ children = [a, b] }}
}}

fn rebuild_parts(k: text, cs: list[Part]) → Part = Part {{
  key = k,
  size = (sum c ∈ cs · c.size),
  below = Below.parts {{ children = cs }}
}}

fn scale_all(p: Part, n: int) → Part = (
  match p.below
  | Below.leaf → Part {{ key = p.key, size = n, below = Below.leaf }}
  | Below.parts {{ children = @cs }} → rebuild_parts(p.key, each c ∈ cs · scale_all(c, n))
)
"
    );
    let design = Design::load(&valid);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| format!("line {:?} {}: {:?}", f.span(), f.code(), f.message()))
        .collect();
    assert_eq!(
        findings,
        Vec::<String>::new(),
        "valid recursive Part constructors should satisfy `where size = size_of(self)`"
    );

    let invalid = format!(
        "{base}\n\
fn broken_rebuild(p: Part) → Part = (
  match p.below
  | Below.leaf → Part {{ key = p.key, size = p.size, below = Below.leaf }}
  | Below.parts {{ children = @cs }} → Part {{
      key = p.key,
      size = (sum c ∈ cs · c.size) + 1,
      below = Below.parts {{ children = cs }}
    }}
)
"
    );
    let bad_design = Design::load(&invalid);
    let bad_msgs: Vec<_> = bad_design
        .checked()
        .findings()
        .map(|f| format!("{}: {:?}", f.code(), f.message()))
        .collect();
    let bad_codes: Vec<_> = bad_design.checked().findings().map(|f| f.code()).collect();
    assert!(
        bad_codes
            .iter()
            .any(|c| *c == fair_types::codes::TypesCode::Refinement.declared()),
        "broken recursive constructor must fail types.refinement, got {bad_msgs:?}"
    );
}

#[test]
fn param_refinement_holds_when_first_read_inside_a_binder() {
    let text = "\
record Row { k: int, v: int }
fn uniq(rows: set[Row]) → bool = ∀ a, b ∈ rows · a.k = b.k ⇒ a = b
record Table { entries: set[Row] } where uniq(entries)
record Edit { added: set[Row], removed: set[Row], stamped: set[Row] } where uniq(added ∪ stamped) ∧ uniq(removed)
fn row_keys(rows: set[Row]) → set[int] = each row ∈ rows · row.k
fn diff(prior: Table, after: Table) → Edit = Edit {
  added = each row ∈ after.entries where ¬ (∃ old ∈ prior.entries · old.k = row.k) · row,
  removed = each old ∈ prior.entries where old.k ∉ row_keys(after.entries) · old,
  stamped = each row ∈ after.entries where (∃ old ∈ prior.entries · old.k = row.k ∧ old.v ≠ row.v) · row
}
";
    let design = Design::load(text);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| format!("{}: {:?}", f.code(), f.message()))
        .collect();
    assert_eq!(findings, Vec::<String>::new());
}

#[test]
fn a_binder_over_a_range_of_no_ints_never_reads_its_whole_numbers_alone() {
    let undecided = StepsCode::Undecided.declared();
    for (low, half, high) in [
        ("1.0", "1.5", "3.0"),
        ("1ms", "1.5ms", "3ms"),
        ("0.0", "0.5", "900.0"),
    ] {
        // The first two hold, and each of the others needs the value between two whole numbers.
        let text = format!(
            "rule r_inside must then {half} ∈ {low} .. {high}\n\
            rule r_every must then ∀ x ∈ {low} .. {high} · x ≥ {low}\n\
            rule r_missed must then ∀ x ∈ {low} .. {high} · x ≠ {half}\n\
            rule r_some must then ∃ x ∈ {low} .. {high} · x = {half}\n\
            rule r_least must then (min x ∈ {low} .. {high} where x > {low} · x) > {half}\n",
        );
        let decided: Vec<_> = found(&text)
            .into_iter()
            .filter(|(code, _)| *code != ShapesCode::LiteralRule.declared())
            .collect();
        let expected = ["r_missed", "r_some", "r_least"].map(|rule| (undecided, rule.to_owned()));
        assert_eq!(decided, expected, "{low} .. {high}");
    }
}

/// A rule that no step can change is asked by itself, and is given to the steps that read what it
/// speaks of alone.
#[test]
fn a_rule_that_reads_no_state_is_asked_by_itself_beside_any_machine() {
    let part = "rule r must then ∀ s ∈ set[int] · kept(s) ⊆ s\n";
    let all = "rule r must then ∀ s ∈ set[int] · s ⊆ kept(s)\n";
    let apart = "rule low must then ∀ n ∈ int · size_of(n) < 1\n\
        rule high must then ∀ n ∈ int · size_of(n) > 5\n";
    let sized = "rule low must then ∀ n ∈ int · size_of(n) > 0\n\
        rule pos for m must when state = idle then seen' > 0\n\
        rule more for m must when state = idle then seen' > 1\n";
    let by_place = "fn fits(n: int) → bool = good(n) ⇒ top > 0\n\
        rule r must then ∀ n ∈ {1, 2} · fits(n)\n";
    let rows: [(_, _, &[&str]); 6] = [
        (part, "seen' := n + 1", &[]),
        (all, "seen' := n + 1", &["r"]),
        // The step is on the line whose second word is `on`.
        (part, "seen' = n + 1 ∧ seen' = n - 1", &["on"]),
        (apart, "seen' := n + 1", &["low", "high"]),
        (sized, "seen' := size_of(n)", &["more"]),
        (by_place, "top' := 0", &["r"]),
    ];
    for (rules, then, breaks) in rows {
        let mut found = found(&format!(
            "use std.observed {{ observed }}\nenum state = idle | busy\nenum event = go\n\
            record task {{ state: state, seen: int }}\nvar top: int\n\
            machine m over task.state on event initial idle terminal busy otherwise stay\n\
            \x20 idle on go → busy do up(seen)\n\
            fn good(n: int) → bool\n  via observed\nfn size_of(n: int) → int\n  via observed\n\
            fn kept(s: set[int]) → set[int] = each n ∈ s where good(n) · n\n{rules}\
            effect up(n: int) writes seen, top\n  rule r_up must then {then}\n"
        ));
        found.retain(|(code, _)| {
            *code != FlowsCode::Unbrought.declared()
                && *code != crate::codes::OpenCode::Silent.declared()
        });
        assert_eq!(found, breaking(breaks), "{rules}{then}");
    }
}
