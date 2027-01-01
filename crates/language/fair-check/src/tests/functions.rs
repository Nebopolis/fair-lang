//! Rules under functions: proved for every input by the solver, broken
//! with the inputs evaluation confirms, undecided where the solver lacks a
//! theory, or assumed at each call.

use super::{Decided, Decision, Design, Goal, Outcome, Read as _, Row, decided_of, find};
use crate::Awaits;
use crate::codes::{ModelCode, StepsCode};
use fair_base::{DeclaredCode, Plainly};
use fair_prove::ForInputs;
use fair_sema::model::declared::kind;

/// What was decided of the rule `rule` under the function `function` in
/// `design`, or of the law `function` where `rule` is none, the codes found,
/// and why each open item is open.
fn asked<'d>(
    design: &'d Design,
    function: &str,
    rule: Option<&str>,
) -> (Decided<'d>, Vec<&'static DeclaredCode>, Vec<Awaits>) {
    let checked = design.checked();
    let modelled = design.modelled();
    let goal = Goal::from(rule.map_or_else(
        || ForInputs::of_law(find::<kind::Fn>(modelled, function)),
        |rule| {
            let under = find::<kind::Rule>(modelled, rule)
                .for_inputs()
                .expect("a rule under a function");
            assert_eq!(
                under.function(),
                find::<kind::CallableDecl>(modelled, function),
                "the rule stands under the function asked"
            );
            ForInputs::from(under)
        },
    ));
    let decided = decided_of(&checked.ledger, &goal);
    let [decided] = decided.as_slice() else {
        panic!("one rule under a function, not {decided:?}");
    };
    let decided = (*decided).clone();
    let codes = checked.findings().map(|shown| shown.code()).collect();
    let open = checked.open().map(|item| item.awaits()).collect();
    (decided, codes, open)
}

#[test]
fn a_rule_the_refinements_imply_holds_for_every_input_with_no_open_item() {
    let text = "type pos = int where self > 0\nfn double(x: pos) → int = x + x\n  \
        rule r_more must then result > x\n";
    let design = Design::load(text);
    let (decided, codes, open) = asked(&design, "double", Some("r_more"));
    assert_eq!(decided.decision(), Decision::Holds, "{decided:?}");
    assert_eq!((codes, open), (Vec::new(), Vec::new()));
}

#[test]
fn a_rule_an_input_breaks_names_the_input_and_what_the_function_gives() {
    let text = "fn dec(x: int) → int = x - 1\n  rule r_kept must then result ≥ 0\n";
    let design = Design::load(text);
    let (decided, codes, _) = asked(&design, "dec", Some("r_kept"));
    assert_eq!(decided.decision(), Decision::Breaks, "{decided:?}");
    let Some(shown) = decided.shown() else {
        panic!("a break shown by its inputs, not {decided:?}");
    };
    assert!(shown.contains(" breaks it for `a.dec.x` = "), "{shown}");
    assert!(shown.contains(", where it gives "), "{shown}");
    assert_eq!(codes, [StepsCode::Breaks.declared()]);
}

#[test]
fn a_break_says_each_duration_in_its_unit_and_a_number_as_it_is() {
    let text = "record shift { lasts: duration, people: int }\n\
        fn rest(turn: shift) → duration = turn.lasts × turn.people\n  \
        rule r_long must when turn.people = 3 ∧ turn.lasts = 7s then result ≥ 1m\n\
        fn waits(tried: duration?) → list[duration] = [250ms, 2h]\n  \
        rule r_none must when tried = 36h then length(result) = 0\n";
    let design = Design::load(text);
    let shown = |function: &str, rule: &str| {
        let (decided, ..) = asked(&design, function, Some(rule));
        (decided.shown()).unwrap_or_else(|| panic!("a break shown by its inputs, not {decided:?}"))
    };
    let rest = shown("rest", "r_long");
    assert!(rest.contains("lasts` = 7s, "), "{rest}");
    assert!(rest.contains("people` = 3 "), "{rest}");
    assert!(rest.contains(", where it gives 21s"), "{rest}");
    let waits = shown("waits", "r_none");
    assert!(waits.contains("tried` = 36h, "), "{waits}");
    assert!(waits.contains("where it gives [250ms, 2h]"), "{waits}");
}

#[test]
fn a_rule_under_a_function_with_no_body_is_a_given_and_asks_nothing() {
    let text = "type pos = int where self > 0\nfn size(n: int) → int\n  \
        rule r_size must then result > 0\n\
        fn twice(n: int) → pos = size(n) + size(n)\n";
    let design = Design::load(text);
    let checked = design.checked();
    // Std's rules over the model have rows of their own.
    let rows = checked.ledger.rows().iter();
    let rows = rows.filter(|row| row.asked_under() != ModelCode::Undecided.declared());
    // Whether its contract can be met is a question of its own.
    let outcomes = rows.map(Row::outcome).filter(
        |outcome| !matches!(outcome, Outcome::Asked { decided, .. } if decided.is_of_a_contract()),
    );
    let outcomes: Vec<&Outcome<'_>> = outcomes.collect();
    let [Outcome::Asked { decided, .. }, Outcome::NotAsked(why)] = &outcomes[..] else {
        panic!("the refinement asked and the rule not asked, not {outcomes:?}");
    };
    assert_eq!(why.to_string(), "contract");
    assert_eq!(decided.decision(), Decision::Holds, "{decided:?}");
    assert_eq!(checked.findings().count(), 0);
    assert_eq!(checked.open().count(), 0);
}

#[test]
fn a_law_of_the_design_that_does_not_hold_is_a_finding_and_a_proof_from_it_is_open() {
    let text = "type pos = int where self > 0\n\
        fn bogus(a: int, b: int) = 0 < a × b\n  via law\n\
        fn f(x: int, y: int) → pos = x × y\n";
    let design = Design::load(text);
    let (decided, codes, open) = asked(&design, "bogus", None);
    assert_eq!(decided.decision(), Decision::Breaks, "{decided:?}");
    let Some(shown) = decided.shown() else {
        panic!("a broken law shown by its inputs, not {decided:?}");
    };
    assert!(shown.contains(" is false for "), "{shown}");
    assert_eq!(codes, [StepsCode::Breaks.declared()]);
    assert_eq!(open, [Awaits::Law]);
}

#[test]
fn a_field_of_a_generic_record_is_read_at_the_type_its_value_gives() {
    let text = "record box[T] { v: T }\n\
        fn get(b: box[int]) → int = b.v\n  \
        rule r_same must then result = b.v\n";
    let design = Design::load(text);
    let (decided, _, open) = asked(&design, "get", Some("r_same"));
    assert_eq!(decided.decision(), Decision::Holds, "{decided:?}");
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn recursive_union_of_decides_keeps_first_and_appends_lacking() {
    let u1 = "fn union_of(kept: list[text], later: list[text]) → list[text]\n  \
        | _, [] → kept\n  \
        | _, [@line, ...@rest] when line ∈ kept → union_of(kept, rest)\n  \
        | _, [@line, ...@rest] → union_of(kept ++ [line], rest)\n  \
        rule r_keeps_first must then take(result, length(kept)) = kept ∧ (∀ x ∈ later · x ∈ result)\n  \
        rule r_appends_lacking must then ∀ x ∈ drop(result, length(kept)) · x ∈ later ∧ x ∉ kept\n";
    let d1 = Design::load(u1);
    let (v1a, _, _) = asked(&d1, "union_of", Some("r_keeps_first"));
    let (v1b, _, _) = asked(&d1, "union_of", Some("r_appends_lacking"));
    assert_eq!(v1a.decision(), Decision::Holds, "u1 keeps_first: {v1a:?}");
    assert_eq!(
        v1b.decision(),
        Decision::Holds,
        "u1 appends_lacking: {v1b:?}"
    );

    let u2 = "fn union_of(kept: list[text], later: list[text]) → list[text]\n  \
        | _, [] → kept\n  \
        | _, [@line, ...@rest] → union_of(kept ++ [line], rest)\n  \
        rule r_keeps_first must then take(result, length(kept)) = kept ∧ (∀ x ∈ later · x ∈ result)\n  \
        rule r_appends_lacking must then ∀ x ∈ drop(result, length(kept)) · x ∈ later ∧ x ∉ kept\n";
    let d2 = Design::load(u2);
    let (v2a, _, _) = asked(&d2, "union_of", Some("r_keeps_first"));
    let (v2b, _, _) = asked(&d2, "union_of", Some("r_appends_lacking"));
    assert_eq!(v2a.decision(), Decision::Holds, "u2 keeps_first: {v2a:?}");
    assert_eq!(
        v2b.decision(),
        Decision::Breaks,
        "u2 appends_lacking: {v2b:?}"
    );
}

#[test]
fn a_rule_under_a_definition_that_writes_and_reads_the_designs_nodes_is_the_function_checks_alone()
{
    let text = "interface Api\n  op Get(int) → int\n\
        var tally: int\ninterface Log\n  op Add(int) writes tally\n\
        record book { n: int }\n  provides Log\n    op Add writes tally\n      \
        rule r_own must then tally' ≥ tally ∨ ops_of(Api) = {}\n";
    let design = Design::load(text);
    let checked = design.checked();
    let modelled = design.modelled();
    let under = find::<kind::Rule>(modelled, "r_own")
        .for_inputs()
        .expect("a rule under a definition");
    assert_eq!(
        under.function(),
        find::<kind::CallableDecl>(modelled, "Add")
    );
    let goal = Goal::from(ForInputs::from(under));
    let decided = decided_of(&checked.ledger, &goal);
    assert_eq!(decided.len(), 1, "the function check asks the rule once");
    let codes: Vec<_> = checked.findings().map(|shown| shown.code()).collect();
    assert!(
        !codes.contains(&ModelCode::Undecided.declared()),
        "{codes:?}"
    );
}

#[test]
fn dedupe_rule_breaks_kept_whole_without_fault() {
    let text = "use std.sets\n\
        fn `once`(l: list[text]) → list[text] = sets.dedupe(l)\n  \
        rule r_once must then (\n    \
          sets.distinct(result) ∧ sets.set_of(result) = sets.set_of(l) ∧ sets.in_order_of(result, l)\n  \
        )\n  \
        rule r_kept_whole must then result = l\n";
    let design = Design::load(text);
    let (v1, _, _) = asked(&design, "once", Some("r_once"));
    let (v2, codes, _) = asked(&design, "once", Some("r_kept_whole"));
    assert_eq!(v1.decision(), Decision::Holds, "r_once: {v1:?}");
    assert_eq!(v2.decision(), Decision::Breaks, "r_kept_whole: {v2:?}");
    assert_eq!(codes, [StepsCode::Breaks.declared()]);
}

#[test]
fn conjunct_order_preserves_verdicts_across_collections_and_records() {
    let forward = "use std.sets\n\
        fn put(xs: list[text], i: int, x: text) → list[text] = replace_at(xs, i, x)\n  \
        rule r_hold must then (\n    \
          length(result) = length(xs)\n    \
          ∧ (∃ k ∈ 0 .. length(xs) · take(result, k) = take(xs, k) ∧ drop(result, k + 1) = drop(xs, k + 1))\n  \
        )\n  \
        rule r_break must then length(result) = length(xs) ∧ result = xs\n\
        fn next_free(s: set[int]) → int = sets.least_free(s, 2)\n  \
        rule r_free must then result ≥ 2 ∧ result ∉ s ∧ (s = { 2, 3 } ⇒ result = 4)\n";
    let reversed = "use std.sets\n\
        fn put(xs: list[text], i: int, x: text) → list[text] = replace_at(xs, i, x)\n  \
        rule r_hold must then (\n    \
          (∃ k ∈ 0 .. length(xs) · drop(result, k + 1) = drop(xs, k + 1) ∧ take(result, k) = take(xs, k))\n    \
          ∧ length(result) = length(xs)\n  \
        )\n  \
        rule r_break must then result = xs ∧ length(result) = length(xs)\n\
        fn next_free(s: set[int]) → int = sets.least_free(s, 2)\n  \
        rule r_free must then (s = { 2, 3 } ⇒ result = 4) ∧ result ∉ s ∧ result ≥ 2\n";
    let d_fwd = Design::load(forward);
    let d_rev = Design::load(reversed);
    for (func, rule, expected) in [
        ("put", "r_hold", Decision::Holds),
        ("put", "r_break", Decision::Breaks),
        ("next_free", "r_free", Decision::Holds),
    ] {
        let (vf, _, _) = asked(&d_fwd, func, Some(rule));
        let (vr, _, _) = asked(&d_rev, func, Some(rule));
        assert_eq!(vf.decision(), expected, "forward {func}.{rule}: {vf:?}");
        assert_eq!(vr.decision(), expected, "reversed {func}.{rule}: {vr:?}");
    }
}

#[test]
fn a_record_invariant_whose_calls_give_its_own_record_is_read_to_an_end() {
    let design = Design::load(
        "use std.sets\nrecord core_db { nodes: list[node] }\nvar db: core_db\n\
         record node { children: list[node] } where (\n  \
           length(sets.union_all(each c ∈ children · sets.set_of(c.children))) ≤ length(db.nodes)\n)\n\
         record account { pairs: list[text] } where length(pairs) ≤ length(db.nodes)\n\
         fn pair_of(a: account) → (set[text] where length(self) ≤ 1) ∈ set[text] where (\n  \
           ∀ p ∈ self · p ∈ a.pairs\n)\n",
    );
    assert_eq!(design.checked().findings().count(), 0);
}

#[test]
fn recursive_tree_functions_prove_by_induction_inside_sum_each_and_mutual_sccs() {
    let valid = "\
record part { size: int, below: below } where size ≥ 0
enum below = leaf | split { children: list[part] }

fn total_size(p: part) → int
  | part { below = leaf } → p.size
  | part { below = split { children = @cs } } → p.size + (sum c ∈ cs · total_size(c))
  rule r_nonneg must then result ≥ 0
  rule r_at_least_own must then result ≥ p.size

fn bump_all(p: part) → part
  | part { below = leaf } → part { size = p.size + 1, below = leaf }
  | part { below = split { children = @cs } } → part {
    size = p.size + 1,
    below = split { children = each c ∈ cs · bump_all(c) }
  }
  rule r_positive must then result.size ≥ 1

fn mutual_part(p: part) → int = p.size + mutual_below(p.below)
  rule r_part_nonneg must then result ≥ 0

fn mutual_below(b: below) → int
  | leaf → 0
  | split { children = @cs } → (sum c ∈ cs · mutual_part(c))
  rule r_below_nonneg must then result ≥ 0
";
    let design = Design::load(valid);
    let findings: Vec<_> = design
        .checked()
        .findings()
        .map(|f| format!("{}: {:?}", f.code(), f.message()))
        .collect();
    assert_eq!(findings, Vec::<String>::new(), "unexpected findings");

    let broken = "\
record part { size: int, below: below } where size ≥ 0
enum below = leaf | split { children: list[part] }

fn total_size(p: part) → int
  | part { below = leaf } → p.size
  | part { below = split { children = @cs } } → p.size + (sum c ∈ cs · total_size(c))
  rule r_too_strong must then result > 0
";
    let broken_design = Design::load(broken);
    let (verdict, _, _) = asked(&broken_design, "total_size", Some("r_too_strong"));
    assert_eq!(verdict.decision(), Decision::Breaks, "{verdict:?}");

    let non_shortening = "\
fn ping(x: int) → int = pong(x)
fn pong(x: int) → int = ping(x)
";
    let bad_design = Design::load(non_shortening);
    let codes: Vec<_> = bad_design.checked().findings().map(|f| f.code()).collect();
    assert!(
        codes.contains(&fair_types::codes::TypesCode::Recursion.declared()),
        "expected types.recursion on non-shortening mutual cycle, got: {codes:?}"
    );
}

/// A walk over the parts that a function lists ends where each member it gives is a part.
#[test]
fn a_call_on_a_member_of_what_a_function_lists_ends_where_each_is_a_part() {
    let walk = |arms: &str| {
        format!(
            "enum tree = leaf {{ n: int }} | node {{ left: tree, right: tree? }} | many {{ all: list[tree] }}\n\
             fn inside(t: tree) → list[tree]\n{arms}\n\
             fn size(t: tree) → int = 1 + (sum one ∈ inside(t) · size(one))\n  \
               rule is_above_zero must then result ≥ 1\n"
        )
    };
    let lists = "  | node { left = @l, right = @r } → [l] ++ (match r | none → [] | @one → [one])\n  \
        | many { all = @all } → (each one ∈ all where one is leaf · one)\n  \
        | _ → []";
    assert_eq!(codes(&walk(lists)), Vec::<String>::new());
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    for lists in [
        "  | many { all = @all } → all\n  | _ → [t]",
        "  | many { all = @all } → (each one ∈ all · many { all = [one] })\n  | _ → []",
    ] {
        let found = codes(&walk(lists));
        assert!(found.contains(&recursion), "{lists}: {found:?}");
    }
}

/// The codes the check finds in `text`.
fn codes(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .map(|one| one.code().to_string())
        .collect()
}

#[test]
fn a_long_circle_that_swaps_its_arguments_ends_in_every_order_of_its_functions() {
    const MANY: usize = 24;
    let one = |at: usize| {
        let next = (at + 1) % MANY;
        let args = if at % 4 == 1 { "ys, xs" } else { "xs, ys" };
        format!("fn g{at}(xs: list[int], ys: list[int]) → int = g{next}({args})\n")
    };
    let first = "fn g0(xs: list[int], ys: list[int]) → int\n  | [], _ → 0\n  | _, [] → 0\n  \
        | [_, ...@r], [_, ...@q] → g1(r, q)\n";
    let in_order: String = (1..MANY).map(one).collect();
    let evens = (2..MANY).step_by(2);
    let evens_first: String = evens.chain((1..MANY).step_by(2)).map(one).collect();
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    for rest in [in_order, evens_first] {
        let found = codes(&format!("{first}{rest}"));
        assert!(!found.contains(&recursion), "{found:?}");
    }
}

/// A call of an op on a value leads to the definition of each provider, so a
/// circle through one never ends, and one that goes to a part of its value does.
#[test]
fn a_circle_through_an_interface_ends_only_where_a_provider_passes_a_part_on() {
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    let reads = "interface I\n  op o(p: int) → int\n";
    let writes = "record T { total: int }\ninterface I\n  op Add(T) writes input.total\n\
        rule r_adds must when I.Add then input'.total := input.total + 1\n";
    let endless = [
        (
            reads,
            "record A { x: int }\n  provides I\n    op o = g(this, p)\n\
             fn g(a: I, p: int) → int = a.o(p) - 5\n",
        ),
        (
            reads,
            "record A { x: int }\n  provides I\n    op o = g(this, p)\n\
             record B { x: int }\n  provides I\n    op o = p\n\
             fn g(a: I, p: int) → int = a.o(p) - 5\n",
        ),
        (
            reads,
            "record A { inner: I }\n  provides I\n    op o = turned(this, p)\n\
             fn turned(a: A, p: int) → int = asked(a, p)\n\
             fn asked(a: I, p: int) → int = a.o(p)\n",
        ),
        (
            writes,
            "record A { x: int }\n  provides I\n\
             \x20   op Add writes input.total do again(this, input)\n\
             effect again(a: I, t: T) writes t.total do a.Add(t)\n",
        ),
        (
            writes,
            "record A { x: int }\n  provides I\n\
             \x20   op Add writes input.total do again(this, input)\n\
             effect again(a: A, t: T) writes t.total do a.Add(t)\n",
        ),
    ];
    for (op, rest) in endless {
        let found = codes(&format!("{op}{rest}"));
        assert!(found.contains(&recursion), "{rest}{found:?}");
    }
    let ends = [
        (
            reads,
            "record A { x: int }\n  provides I\n    op o = p + this.x\n\
             fn g(a: I, p: int) → int = a.o(p) - 5\n",
        ),
        (
            reads,
            "record A { inner: I }\n  provides I\n    op o = this.inner.o(p) + 1\n",
        ),
        (
            reads,
            "record A { inner: I }\n  provides I\n    op o = asked(this.inner, p)\n\
             fn asked(a: I, p: int) → int = a.o(p)\n",
        ),
        (
            writes,
            "record A { inner: I }\n  provides I\n\
             \x20   op Add writes input.total do again(this.inner, input)\n\
             effect again(a: I, t: T) writes t.total do a.Add(t)\n",
        ),
    ];
    for (op, rest) in ends {
        let found = codes(&format!("{op}{rest}"));
        assert!(!found.contains(&recursion), "{rest}{found:?}");
    }
}

/// Each chain of calls has to make some value less, whichever that is, and a
/// number goes down without end where its type has no least one.
#[test]
fn a_circle_ends_where_each_chain_of_it_makes_some_value_less() {
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    let ends = [
        "type few = int where self ∈ 0 .. 9\ntype some = int where 0 ≤ self\n\
         fn f(n: few, m: some) → int\n  | 0, 0 → 0\n  | 0, @m → f(9, m - 1)\n  \
         | @n, @m → f(n - 1, m)\n",
        "fn f(a: list[int], b: list[int]) → int = (\n  match (a, b)\n  | ([], _) → 0\n  \
         | (_, []) → 1\n  | ([_, ...@xs], [_, ...@ys]) → f(xs, b) + f(a, ys)\n)\n",
        "fn f(a: list[int], b: list[int]) → int\n  | [], _ → 0\n  | [_, ...@xs], @b → f(b, xs)\n",
    ];
    for text in ends {
        let found = codes(text);
        assert!(!found.contains(&recursion), "{text}{found:?}");
    }
    let endless = [
        "fn f(n: int) → int\n  | 0 → 0\n  | @n → f(n - 1)\n",
        "type some = int where self ≥ 0\nfn f(n: some) → int\n  | 0 → 0\n  | @n → f(n + 1)\n",
        "fn f(a: list[int], b: list[int]) → int\n  | [@x, ...@xs], @b → f(xs, [x] ++ b)\n  \
         | @a, [@y, ...@ys] → f([y] ++ a, ys)\n  | _, _ → 0\n",
    ];
    for text in endless {
        let found = codes(text);
        assert!(found.contains(&recursion), "{text}{found:?}");
    }
}

/// A circle of effects alone is told of once, where the calls are read.
#[test]
fn an_effect_that_calls_itself_is_told_of_once() {
    let text = "record T { total: int }\neffect twice(t: T) writes t.total do twice(t)\n";
    let recursion = fair_types::codes::TypesCode::Recursion.declared();
    let found = codes(text);
    let told = found
        .iter()
        .filter(|code| **code == recursion.to_string())
        .count();
    assert_eq!(told, 1, "{found:?}");
}

/// A const, a declared value and a default have no parameter that a circle could
/// make less, so each circle through one is an error, and nothing is proved from it.
#[test]
fn a_value_that_comes_back_to_itself_is_an_error_that_names_its_circle() {
    let circles = [
        (
            "`a.c` → `a.k` → `a.c`",
            "fn k(n: int) → int = c + n × n + 1\nconst c: int = k(some_int(1))\n\
             fn uses(n: int) → int = c\n",
        ),
        (
            "`a.one` → `a.two` → `a.one`",
            "record row { at: int }\nrow one { at = two.at + 1 }\nrow two { at = one.at + 1 }\n\
             fn uses(n: int) → int = one.at\n",
        ),
        (
            "`a.row.at` → `a.k` → `a.row.at`",
            "record row { at: int = k(1) }\nfn k(n: int) → int = (row { }).at + 1\n\
             fn uses(n: int) → int = (row { }).at\n",
        ),
        (
            "`a.c` → `a.k` → `a.box.Sized.size` → `a.c`",
            "interface Sized\n  op size() → int\nrecord box { n: int }\n  provides Sized\n    \
             op size = c + n × n + 1\nfn k(s: Sized) → int = s.size()\n\
             const c: int = k(box { n = some_int(1) })\nfn uses(n: int) → int = c\n",
        ),
        (
            "`a.one` → `a.k` → `a.one`",
            "use std.cost\nuse std.world\ncomponent gateway\n\
             fn k(n: int) → int = (count q ∈ world.declared(cost.quota) · q.most = none) + n\n\
             cost.quota one { of = gateway, scope = \"a\", shared = \"b\", source = \"c\", most = k(1) }\n\
             fn uses(n: int) → int = (match one.most | none → n | _ → 2)\n",
        ),
        (
            "`a.one` → `a.one`",
            "record row { at: int }\nrow one { at = at_of(one, some_int(1)) }\n\
             fn at_of(name: NAME[row], n: int) → int = name.at + n × n + 1\n\
             fn uses(n: int) → int = one.at\n",
        ),
        (
            "`a.one` → `a.one`",
            "record row { at: int, near: NAME[row]? }\nrow one { at = next(two), near = two }\n\
             row two { at = 1, near = one }\n\
             fn next(name: NAME[row]) → int = (match name.near | none → 0 | @near → near.at)\n\
             fn uses(n: int) → int = one.at\n",
        ),
    ];
    for (circle, text) in circles {
        let found = told(&format!(
            "{text}  rule r_false must then result = result + 1\nfn some_int(n: int) → int\n"
        ));
        let ends = |code: &str| {
            let of = found.iter().filter(|(one, _)| one == code);
            of.map(|(_, words)| words.ends_with(circle))
                .collect::<Vec<_>>()
        };
        assert_eq!(ends("types.recursion"), [true], "{text}{found:?}");
        assert_eq!(ends("steps.undecided"), [true], "{text}{found:?}");
    }
    let bounded = "fn f(n: int) → int ∈ int where self ≥ c\nconst c: int = f(1)\n";
    let of_another_type = "use std.world\nrecord row { at: int }\nrecord other { at: int }\n\
        fn but[T](x: T) → set[T] = each y ∈ world.declared(T) where y ≠ x · y\n\
        row one { at = length(but(other { at = 4 })) }\n";
    for ends in [bounded, of_another_type] {
        let found = codes(ends);
        assert!(
            !found.iter().any(|code| code == "types.recursion"),
            "{found:?}"
        );
    }
}

/// A record or an enum whose every value needs another one first has none, so it is an
/// error where it is declared, and nothing is asked of it.
#[test]
fn a_type_whose_every_value_needs_another_first_is_an_error_that_names_the_fields() {
    let first_of = "fn first_of(k: int) → node ∈ node where self.n = k\n";
    let refused = [
        (
            "`a.node.next`",
            "record node { n: int, next: node }\nfn depth(at: node) → int = 1 + depth(at.next)\n",
        ),
        (
            "`a.node.next`",
            &format!("record node {{ n: int, next: node }}\n{first_of}"),
        ),
        (
            "`a.left.r` → `a.right.l`",
            "record left { r: right }\nrecord right { l: left }\nfn f(a: left) → right = a.r\n",
        ),
        (
            "`a.node.w` → `a.wrap.v`",
            "record wrap[T] { v: T }\nrecord node { w: wrap[node] }\n",
        ),
        // The rest of this chain is each time a type not met before.
        (
            "`a.node.c` → `a.chain.stop.v`",
            "enum chain[T] = stop { v: T } | more { rest: chain[box[T]] }\n\
             record box[T] { b: T }\nrecord node { c: chain[node] }\n",
        ),
        (
            "`a.node.next` → `a.link.more.rest`",
            "enum link = stop | more { rest: node }\n  subset going = more\n\
             record node { next: link.going }\n",
        ),
        (
            "`a.node.next`",
            "record node { n: int, next: (node where n > 0) }\n",
        ),
    ];
    for (through, text) in refused {
        let found = told(text);
        let [(code, words)] = &found[..] else {
            panic!("one error of {text}, not {found:?}");
        };
        assert_eq!(code, "types.recursion", "{text}{words}");
        assert!(
            words.contains(&format!("through {through}: ")),
            "{text}{words}"
        );
    }
    let ruled = "record node { n: int, next: node }\n\
        rule both must then (∀ x ∈ node · x.n = 1 ∧ x.n = 2)\n";
    let found = told(ruled);
    let each: Vec<&str> = found.iter().map(|(code, _)| &**code).collect();
    assert_eq!(each, ["steps.undecided", "types.recursion"], "{found:?}");
    let rests = format!("not asked, as it rests on an error: {}", found[1].1);
    assert_eq!(found[0].1, rests);
    let ends = [
        "record node { n: int, next: node? }\n",
        "record node { n: int, below: list[node] }\n",
        "enum link = stop | more { rest: node }\nrecord node { n: int, next: link }\n",
        "record wrap[T] { v: list[T] }\nrecord node { n: int, w: wrap[node] }\n",
    ];
    for text in ends {
        let found = told(&format!("{text}{first_of}"));
        assert!(found.is_empty(), "{text}{found:?}");
    }
}

/// What a type asks of a value is run by each test for the type and each binder over it, so
/// a circle through one with nothing less is an error.
#[test]
fn a_condition_that_comes_back_to_itself_is_an_error_that_names_its_circle() {
    let through_wrong = "`a.fits` → `a.wrong` → `a.fits`";
    let circles = [
        (
            through_wrong,
            "type fits = int where wrong(self)\nfn wrong(n: int) → bool = n ∉ fits\n\
             fn uses(n: int) → bool = wrong(n)\n  rule r_never must then n = n + 1\n",
        ),
        (
            through_wrong,
            "type fits = int where wrong(self)\n\
             fn wrong(n: int) → bool = (match n | ∈ fits → false | _ → true)\n",
        ),
        (
            through_wrong,
            "type fits = int where wrong(self)\nfn wrong(n: int) → bool = [n] ∉ list[fits]\n",
        ),
        (
            through_wrong,
            "type fits = int where wrong(self)\n\
             fn wrong(n: int) → bool = ¬ (∃ m ∈ fits · m = n)\n",
        ),
        (
            through_wrong,
            "type fits = int where wrong(self)\n\
             fn wrong(n: int) → bool = ¬ (∃ s ∈ Sized · s.size() = n)\n\
             interface Sized\n  op size() → int\nrecord box { n: fits }\n  provides Sized\n    \
             op size = n\n",
        ),
        (
            "`a.fits` → `a.fits`",
            "type fits = int where ¬ is_one(none_yet, self)\nconst none_yet: list[fits] = []\n\
             fn is_one[T](xs: list[T], x: T ∪ int) → bool = x ∈ T\n",
        ),
        (
            through_wrong,
            "use std.world\nrecord row { n: int }\nrow one { n = 1 }\n\
             type fits = row where wrong(self)\n\
             fn wrong(r: row) → bool = ¬ (∃ s ∈ world.declared(fits) · s.n = r.n)\n",
        ),
    ];
    for (circle, text) in circles {
        let found = told(text);
        let named = found.iter().any(|(code, words)| {
            code == "types.recursion"
                && words.starts_with("the condition of `a.fits`")
                && words.contains(circle)
        });
        assert!(named, "{text}{found:?}");
    }
    let value = "type small = int where self < c\nconst c: int = k(some_int(1))\n\
         fn some_int(n: int) → int\nfn k(n: int) → int = (match n ∈ small | true → n | false → 0)\n";
    let found = told(value);
    let ends =
        (found.iter()).any(|(_, words)| words.ends_with("`a.c` → `a.k` → `a.small` → `a.c`"));
    assert!(ends, "{found:?}");
}

/// A condition that tests a part of its value or a lesser number for its own type ends, and
/// each test gives what the condition says.
#[test]
fn a_condition_tests_a_lesser_value_for_its_own_type() {
    let text = "type nat = int where self ≥ 0\n\
         type even = nat where self = 0 ∨ self - 2 ∈ even\n\
         record tree { n: int, kids: list[tree] }\n\
         type heap = tree where (∀ k ∈ self.kids · k.n ≤ self.n ∧ k ∈ heap)\n\
         fn is_even(n: int) → bool = n ∈ even\n  \
           rule r_four must when n = 4 then result\n  \
           rule r_three must when n = 3 then ¬ result\n\
         fn halved(n: even) → int = n\n  \
           rule r_next must when n ≠ 0 then n - 2 ∈ even\n\
         fn above(n: int) → tree = tree { n = 3, kids = [tree { n = 2, kids = [tree { n = n, kids = [] }] }] }\n\
         fn is_heap(n: int) → bool = above(n) ∈ heap\n  \
           rule r_as_its_kids_are must then result = (n ≤ 2)\n";
    assert_eq!(told(text), []);
}

/// A value that goes deeper into the condition of its own type than evaluation does is not
/// told to be of the type or not. Any other condition is read in the deepest call too.
#[test]
fn a_value_past_the_bound_of_its_own_condition_is_undecided() {
    // Calls nest 48 deep.
    let text = "type nat = int where self ≥ 0\n\
         type even = nat where self = 0 ∨ self - 2 ∈ even\n\
         fn far(n: int) → bool = 200 ∈ even\n  \
           rule r_yes must then result\n  rule r_no must then ¬ result\n\
         fn down(n: nat) → bool = (match n | 0 → n ∈ nat | _ → down(n - 1))\n\
         fn uses(n: int) → bool = down(48)\n  rule r_no must then ¬ result\n";
    assert_eq!(
        codes(text),
        ["steps.breaks", "steps.undecided", "steps.undecided"]
    );
}

/// A walk from one declared value to the next by a name ends where the names in the fields
/// that it reads do not come back, whatever the other fields name.
#[test]
fn a_walk_by_names_ends_only_where_the_names_it_reads_do() {
    let folders = |under: &str, walk: &str| {
        format!(
            "record folder {{ size: int, under: NAME[folder]?, kids: list[NAME[folder]] }}\n\
             folder top {{ size = 1, under = {under}, kids = [mid] }}\n\
             folder mid {{ size = 2, under = top, kids = [] }}\n\
             fn total(name: NAME[folder]) → int = name.size + ({walk})\n\
             fn uses(n: int) → int = total(mid)\n  rule r_three must then result = 3\n"
        )
    };
    let up = "match name.under | none → 0 | @up → total(up)";
    assert_eq!(told(&folders("none", up)), []);
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    // The condition of a type may walk by names too.
    let rooted = |under: &str| {
        format!(
            "record folder {{ under: NAME[folder]? }}\nfolder top {{ under = {under} }}\n\
             folder mid {{ under = top }}\n\
             type rooted = NAME[folder] where (match self.under | none → true | @up → up ∈ rooted)\n\
             fn uses(n: int) → bool = mid ∈ rooted\n  rule r_yes must then result\n"
        )
    };
    assert_eq!(told(&rooted("none")), []);
    let endless = [
        folders("mid", up),
        folders("none", &format!("({up}) + (sum k ∈ name.kids · total(k))")),
        rooted("mid"),
    ];
    for text in endless {
        let found = codes(&text);
        assert!(found.contains(&recursion), "{text}{found:?}");
    }
    let rows = "record row { at: int, near: NAME[row]? }\nrow one { at = 4, near = two }\n\
         fn at_of(name: NAME[row]) → int = name.at + 1\n";
    let end = [
        // Each names the other, and no body reads the field.
        "row two { at = at_of(one), near = one }\nfn uses(n: int) → int = two.at\n  \
           rule r_five must then result = 5\n",
        // One reads a number of the value whose name the other holds.
        "row two { at = at_of(one), near = none }\n\
         fn total(name: NAME[row]) → int = name.at + (match name.near | none → 0 | @near → total(near))\n\
         fn uses(n: int) → int = total(one)\n  rule r_nine must then result = 9\n",
    ];
    for text in end {
        assert_eq!(told(&format!("{rows}{text}")), [], "{text}");
    }
}

/// A list of names that is read as a list of their values leads to each of them, wherever the
/// list is read so: at a call, in what a function lists, and in a declared value.
#[test]
fn a_list_of_names_read_as_values_is_followed_to_each_value() {
    let walk = |near: &str, walk: &str| {
        format!(
            "record row {{ at: int, near: list[NAME[row]] }}\n\
             row one {{ at = 1, near = {near} }}\nrow two {{ at = 2, near = [] }}\n{walk}\
             fn uses(n: int) → int = total([one])\n  rule r_three must then result = 3\n"
        )
    };
    let at_a_call = "fn total(rows: list[row]) → int = sum r ∈ rows · r.at + total(r.near)\n";
    let listed = "fn near(r: row) → list[row] = r.near\n\
         fn size(r: row) → int = r.at + (sum k ∈ near(r) · size(k))\n\
         fn total(rows: list[row]) → int = sum r ∈ rows · size(r)\n";
    let recursion = fair_types::codes::TypesCode::Recursion
        .declared()
        .to_string();
    for by in [at_a_call, listed] {
        assert_eq!(told(&walk("[two]", by)), [], "{by}");
        let found = codes(&walk("[one]", by));
        assert!(found.contains(&recursion), "{by}{found:?}");
    }
    let value = "record row { at: int }\nfn total(rows: list[row]) → int = sum r ∈ rows · r.at\n\
         fn of_names(names: list[NAME[row]]) → int = total(names)\nrow one { at = of_names([one]) }\n";
    assert_eq!(codes(value), [recursion]);
}

#[test]
fn an_order_is_promised_only_where_the_edges_have_no_cycle() {
    let text = "use std.graph\nuse std.sets\n\
        fn placed(es: set[graph.edge[int]], l: list[int]) → list[int] = graph.topo_order(es, l)\n  \
        rule r_circle must when graph.edge { from = 1, to = 2 } ∈ es \
        ∧ graph.edge { from = 2, to = 1 } ∈ es ∧ l = [1, 2] then 1 = 2\n  \
        rule r_order must when graph.acyclic(es) ∧ graph.edge { from = 1, to = 2 } ∈ es \
        ∧ l = [1, 2] then sets.precedes(result, 2, 1)\n";
    let design = Design::load(text);
    let (circle, _, _) = asked(&design, "placed", Some("r_circle"));
    assert_eq!(circle.decision(), Decision::Breaks, "{circle:?}");
    let (order, _, _) = asked(&design, "placed", Some("r_order"));
    assert_eq!(order.decision(), Decision::Holds, "{order:?}");
}

#[test]
fn an_interim_is_one_of_the_values_its_hole_may_take() {
    let holes = |[days, tries, big, listen]: [&str; 4]| {
        codes(&format!(
            "type port = int where self ≥ 1024\nrecord keeps {{ days: int = ? ∈ {{ 1, 30 }} interim {days} }}\n\
             const tries: int = ? ∈ 1 .. 5 interim {tries}\n\
             const big: int = ? where result > 3 interim {big}\n\
             const listen: int = ? ∈ port interim {listen}\n"
        ))
    };
    let interim = |codes: Vec<String>| codes.iter().filter(|code| *code == "open.interim").count();
    assert_eq!(interim(holes(["7", "9", "3", "80"])), 4);
    assert_eq!(interim(holes(["30", "5", "4", "8080"])), 0);
}

/// What the check says of `text`, each finding by its code and its words.
fn told(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    each.collect()
}

/// The words of each break that the check names in `text`, whatever it leaves undecided.
fn breaks_of(text: &str) -> Vec<String> {
    let each = told(text).into_iter();
    let breaks = each.filter(|(code, _)| code != "steps.undecided");
    let words = breaks.map(|(code, words)| {
        assert_eq!(code, "steps.breaks", "{words}");
        words
    });
    words.collect()
}

/// The words of each finding of `text`, all of which say that a question is not decided.
fn undecided(text: &str) -> Vec<String> {
    let each = told(text).into_iter().map(|(code, words)| {
        assert_eq!(code, "steps.undecided", "{words}");
        words
    });
    each.collect()
}

/// Only the comparison shows the case of `ty.open`, and only the solver the other.
#[test]
fn a_rule_holds_by_cases_that_are_each_shown_in_another_way() {
    let settled = "use std.sets\n\
        enum ty = open { id: int } | many { inner: list[ty] } | plain\n\
        fn vars_in(t: ty) → set[int]\n  | ty.open { @id } → { id }\n  \
          | ty.many { @inner } → sets.union_all(each one ∈ sets.set_of(inner) · vars_in(one))\n  \
          | _ → {}\n\
        type solved = map[int, ty] where ∀ to ∈ sets.values(self) · ∀ id ∈ vars_in(to) · lookup(self, id) = none\n\
        fn settled(s: solved, t: ty, n: int, m: int) → ty\n  \
          | _, ty.open { @id }, _, _ → (match lookup(s, id) | none → t | @to → to)\n  \
          | _, _, _, _ → (match n + m > 4 ∧ n < 2 ∧ m < 2 | true → t | false → ty.plain)\n  \
          rule holds_none must then ∀ id ∈ vars_in(result) · lookup(s, id) = none\n";
    assert_eq!(told(settled), []);
}

/// What an induction assumes is said of each list there is, the lists it makes among them.
#[test]
fn an_induction_says_what_a_function_gives_of_a_list_parted_at_a_separator() {
    let parted = "fn split_at(all: list[text], sep: text, held: text) → list[text]\n  \
          | [], _, _ → [held]\n  \
          | [@one, ...@rest], _, _ when one = sep → [held] ++ split_at(rest, sep, \"\")\n  \
          | [@one, ...@rest], _, _ → split_at(rest, sep, held ++ one)\n  \
          rule parts_two must then (\n    \
            ∀ more ∈ list[text]\n    \
            · split_at(all ++ [sep] ++ more, sep, held) = result ++ split_at(more, sep, \"\")\n  \
          )\n";
    assert_eq!(told(parted), []);
}

/// What is stated of a function speaks of the values its parameters take. A call
/// that stands beside a condition may name another, of which nothing is said.
#[test]
fn what_is_stated_of_a_function_says_nothing_of_a_value_it_does_not_take() {
    let same = "fn f(n: Count) → int\n  rule same must then result = n ∧ result ≥ 0\n";
    let at_n = "fn uses(n: int) → bool = n ≥ 0 ∧ f(n) ≥ 1\n";
    let counts = "interface Counts\n  op at(n: Count) → int\n";
    let of_n = "n ≥ 0";
    let stated = [
        (format!("{same}{at_n}"), of_n),
        (
            format!("fn f(n: Count) → int ∈ int where self = n ∧ self ≥ 0\n{at_n}"),
            of_n,
        ),
        (
            "record box { n: Count }\nfn f(b: box) → int\n  \
             rule same must then result = b.n ∧ result ≥ 0\n\
             fn uses(n: int) → bool = n ≥ 0 ∧ f(box { n = n }) ≥ 1\n"
                .to_owned(),
            of_n,
        ),
        (
            format!(
                "{counts}rule same must when Counts.at then answer := n ∧ answer ≥ 0\n\
                 fn uses(c: Counts, n: int) → bool = n ≥ 0 ∧ c.at(n) ≥ 1\n"
            ),
            of_n,
        ),
        (
            format!(
                "{counts}record one {{ k: int }}\n  provides Counts\n    op at\n      \
                 rule same must then answer = n ∧ answer ≥ 0\n\
                 fn uses(c: one, n: int) → bool = n ≥ 0 ∧ c.at(n) ≥ 1\n"
            ),
            of_n,
        ),
        (
            format!("{same}fn uses(l: list[int]) → bool = ∀ n ∈ l where n ≥ 0 · f(n) ≥ 0\n"),
            "∀ n ∈ l · n ≥ 0",
        ),
        (
            format!("{same}type Big = Count where f(self) ≥ 1\nfn uses(n: int) → bool = n ∈ Big\n"),
            of_n,
        ),
        // The body of `h` is read once, and tells the same on the other path to it.
        (
            format!(
                "{same}fn h(n: Count) → int = f(n) + 1\nfn uses(n: int, b: bool) → bool = \
                 (b ∧ n ≥ 0 ∧ h(n) ≥ 1) ∨ (¬b ∧ n ≥ 0 ∧ h(n) ≥ 1)\n  \
                 rule r_true must then result = (n ≥ 0)\n"
            ),
            of_n,
        ),
    ];
    let steps = |text: &str| -> Vec<String> {
        let found = codes(text).into_iter();
        found.filter(|one| one.starts_with("steps.")).collect()
    };
    for (text, claim) in stated {
        let text =
            format!("type Count = int where self ≥ 0\n{text}  rule r_false must then {claim}\n");
        assert_eq!(steps(&text), ["steps.breaks"], "{text}");
    }
    let machine = format!(
        "use std.observed\ntype Count = int where self ≥ 0\n{same}\
         enum phase = idle | done\nenum ev = go {{ n: int }} via observed.observed\n\
         record task {{ state: phase }}\n\
         machine m over task.state on ev initial idle terminal done\n  \
         idle on go {{ @n }} when n ≥ 0 ∧ f(n) ≥ 0 → done\n"
    );
    let found = codes(&machine);
    assert!(
        found.iter().any(|one| one == "machines.unhandled"),
        "{found:?}"
    );
    let by_itself = "type Count = int where self ≥ 5\nfn g(n: int) → int\n\
        fn f(n: Count) → bool = (n ≤ 5 ∧ g(n) > 0) ∨ (n > 5 ∧ f(n - 1))\n  \
        rule r_false must then result = true ∧ n ≥ 5\n";
    assert_eq!(steps(by_itself), ["steps.undecided"]);
}

#[test]
fn a_contract_no_value_meets_breaks_though_nothing_reads_it() {
    for (contract, input) in [
        (" ∈ int where self > n ∧ self < n", "when `a.odd_one.n` = "),
        (
            "\n  rule r_up must then result > n\n  rule r_down must then result < n",
            "when `a.odd_one.n` = ",
        ),
        (" ∈ int where 0 ≤ self ∧ self ≤ n", "when `a.odd_one.n` = -"),
    ] {
        let found = told(&format!("fn odd_one(n: int) → int{contract}\n"));
        let [(code, words)] = &found[..] else {
            panic!("one break of {contract}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks");
        assert!(
            words.contains("no value meets what is stated of "),
            "{words}"
        );
        assert!(words.contains(input), "{words}");
    }
}

#[test]
fn a_contract_some_value_meets_at_each_input_says_nothing() {
    for contract in [
        " ∈ int where self > n ∧ self < n + 2",
        "\n  rule r_up must then result > n\n  rule r_near must then result < n + 2",
        " ∈ int where 0 ≤ self ∧ (n ≥ 0 ⇒ self ≤ n)",
    ] {
        let found = told(&format!("fn odd_one(n: int) → int{contract}\n"));
        assert_eq!(found, [], "{contract}");
    }
}

#[test]
fn contracts_that_cannot_be_met_together_break_though_each_can_alone() {
    let over =
        |of: &str, other: &str| format!("fn {of}(n: int) → int ∈ int where self > {other}(n)\n");
    for (contracts, others) in [
        (
            [over("f", "g"), over("g", "f")].concat(),
            vec!["`a.g`", "`a.f`"],
        ),
        (
            [over("f", "g"), over("g", "h"), over("h", "f")].concat(),
            vec!["`a.g`", "`a.h`", "`a.f`"],
        ),
        (
            [
                over("f", "h"),
                "fn h(n: int) → int = g(n)\n".to_owned(),
                over("g", "f"),
            ]
            .concat(),
            vec!["`a.h`", "`a.f`"],
        ),
        (over("f", "f"), vec!["what it says of one call"]),
        (
            "fn f(n: int) → int\n  rule r_over must then result > g(n)\n\
            fn g(n: int) → int\n  rule r_over must then result > f(n)\n"
                .to_owned(),
            vec!["`a.g`", "`a.f`"],
        ),
        // The type of what one gives reads the other, or other calls of it.
        (
            format!(
                "type above = int where self > level(0)\nfn give(at: int) → above\n  \
                rule r_give must then result > 0\n{}",
                over("level", "give")
            ),
            vec!["`a.level`", "`a.give`"],
        ),
        (
            "type above = int where self > give(0)\n\
            fn give(at: int) → above ∈ int where self > at\n"
                .to_owned(),
            vec!["what it says of one call"],
        ),
    ] {
        let found = told(&contracts);
        assert_eq!(found.len(), others.len(), "{contracts}: {found:?}");
        for ((code, words), other) in found.iter().zip(others) {
            assert_eq!(code, "steps.breaks");
            assert!(words.contains(other), "{contracts}: {words}");
        }
    }
}

#[test]
fn contracts_that_turn_on_each_other_are_open_until_they_are_shown_to_be_met_together() {
    let open = undecided(
        "fn f(n: int) → int ∈ int where self ≥ g(n)\nfn g(n: int) → int ∈ int where self ≥ f(n)\n\
        fn h(n: int) → int ∈ int where self ≥ f(n)\n",
    );
    assert_eq!(open.len(), 2, "`h` can be met whatever `f` gives: {open:?}");
}

#[test]
fn a_contract_over_a_type_that_asks_the_same_contract_does_not_pass_where_an_input_breaks_it() {
    let evens = "type evens = int where self ≥ 0 ∧ even(self)\n";
    for contract in [
        "∃ m ∈ evens · m = n - 1",
        "(n = 0 ⇒ self) ∧ (n > 0 ⇒ (self ⇔ ¬ even(n - 1))) ∧ (n = 2 ⇒ (∃ m ∈ evens · m = n - 1))",
    ] {
        let contract = format!("fn even(n: int) → bool ∈ bool where ({contract})\n");
        assert_ne!(told(&format!("{contract}{evens}")), [], "{contract}");
    }
}

/// Rows with a name, and what a contract may give of them.
const ROWS: &str = "enum mode = off | slow | fast\n\
    record row { id: text, print: text, at: int }\n";

#[test]
fn a_contract_is_answered_by_what_it_says_of_the_value() {
    for contract in [
        // Another value in each case.
        "sized(n: int) → int ∈ int where (match n ≥ 0 | true → self = n + 1 | false → self = 0 - n)",
        // A part of the member that meets it, found among others that do not.
        "print_of(rows: list[row], id: text) → text? ∈ text? where (\n  match self\n  \
         | none → (∀ r ∈ rows · r.id ≠ id)\n  \
         | @print → (∃ r ∈ rows · r.id = id ∧ r.print = print)\n)",
        // The parts of one member, each for a part of the value.
        "copied(rows: list[row], id: text) → row? ∈ row? where (\n  match self\n  \
         | none → (∀ r ∈ rows · r.id ≠ id)\n  \
         | @one → (∃ r ∈ rows · r.id = id ∧ one.print = r.print ∧ one.at = r.at)\n)",
        // A member itself.
        "one_on(modes: list[mode]) → mode ∈ mode where (\n  \
         match (∃ m ∈ modes · m ≠ mode.off)\n  \
         | true → self ∈ modes ∧ self ≠ mode.off\n  | false → self = mode.off\n)",
        // Collections that hold what the call takes.
        "around(key: text) → set[text] ∈ set[text] where key ∈ self",
        "one_held(a: text, n: int) → map[text, int] ∈ map[text, int] where lookup(self, a) = n",
        "two_held(a: text, b: text) → map[text, int] ∈ map[text, int] where (\n  \
         a ≠ b ⇒ lookup(self, a) = 1 ∧ lookup(self, b) = 2\n)",
        // What another function gives at the type it is itself called at.
        "written[T](x: T) → text? ∈ text? where (\n  \
         match self | none → true | @b → read_from(b, x) = x\n)\n\
         fn read_from[T](b: text, x: T) → T ∈ T where b ≠ \"\" ⇒ self = x",
    ] {
        let found = told(&format!("{ROWS}fn {contract}\n"));
        assert_eq!(found, [], "{contract}");
    }
}

#[test]
fn a_collection_is_answered_by_what_is_said_of_each_key_of_it() {
    let given = "use std.sets\nrecord spot { row: int, name: text }\n\
        record change { removed: set[text], written: map[text, int] }\n\
        fn stamped(rows: map[text, int], key: text) → int? = \
        match lookup(rows, key) | none → none | @n → n + 1\n";
    for contract in [
        // Under each key, what a map the call takes holds there.
        "laid(under: map[text, int], top: map[text, int], names: set[text]) → map[text, int] \
         ∈ map[text, int] where (\n  ∀ key ∈ text\n  · lookup(self, key) = (match key ∈ names \
         | true → lookup(top, key) | false → lookup(under, key))\n)",
        // What a function gives of the key.
        "all_stamped(rows: map[text, int]) → map[text, int] ∈ map[text, int] where (\n  \
         ∀ key ∈ text · lookup(self, key) = stamped(rows, key)\n)",
        // Two collections, each a part of the value.
        "between(was: map[text, int], now: map[text, int]) → change ∈ change where (\n  \
         (∀ p ∈ text · p ∈ self.removed ⇔ lookup(was, p) ≠ none ∧ lookup(now, p) = none)\n  \
         ∧ (∀ p ∈ text · (match lookup(now, p) = lookup(was, p) \
         | true → lookup(self.written, p) = none \
         | false → lookup(self.written, p) = lookup(now, p)))\n)",
        // The keys as a set, and what is held under them.
        "with_key(table: map[text, int], name: text, one: int) → map[text, int] \
         ∈ map[text, int] where (\n  sets.keys(self) = sets.keys(table) ∪ { name }\n  \
         ∧ lookup(self, name) = one\n  \
         ∧ (∀ key ∈ sets.keys(table) · key ≠ name ⇒ lookup(self, key) = lookup(table, key))\n)",
        // One key that is no text: a number, a record, and one made of what the call takes.
        "numbered(held: map[int, int], at: int, to: int) → map[int, int] ∈ map[int, int] where (\n  \
         ∀ k ∈ int · lookup(self, k) = (match k = at | true → to | false → lookup(held, k))\n)",
        "placed(held: map[spot, int], at: spot, to: int) → map[spot, int] ∈ map[spot, int] where (\n  \
         ∀ k ∈ spot · lookup(self, k) = (match k = at | true → to | false → lookup(held, k))\n)",
        "after(held: map[spot, int], row: int, to: int) → map[spot, int] ∈ map[spot, int] where (\n  \
         ∀ k ∈ spot · lookup(self, k) = (match k = spot { row = row + 1, name = \"a\" } \
         | true → to | false → lookup(held, k))\n)",
        // The members of a set, and those of a list.
        "heavy(rows: list[row]) → set[text] ∈ set[text] where (\n  \
         ∀ n ∈ text · n ∈ self ⇔ (∃ r ∈ rows · r.id = n ∧ r.at > 9)\n)",
        "listed(rows: list[row]) → list[text] ∈ list[text] where (\n  \
         ∀ n ∈ text · n ∈ self ⇔ (∃ r ∈ rows · r.id = n ∧ r.at > 9)\n)",
    ] {
        let found = told(&format!("{given}{ROWS}fn {contract}\n"));
        assert_eq!(found, [], "{contract}");
    }
}

#[test]
fn a_contract_reads_the_first_of_a_filtered_list_of_a_type() {
    let given = "type hash = text where length(self) = 8\nrecord due { node: hash, seen: hash }\n";
    for contract in [
        "seen_or(asks: list[due], other: hash) → hash ∈ hash where (\n  \
         match first(each one ∈ asks where one.node = other · one) \
         | none → self = other | @one → self = one.seen\n)",
        "turned(asks: list[due]) → due? ∈ due? where (\n  \
         match first(each one ∈ asks where one.seen = one.node · one) | none → self = none \
         | @one → self = due { node = one.seen, seen = one.node }\n)",
        "seen_at(asks: list[due]) → map[hash, hash] ∈ map[hash, hash] where (\n  \
         ∀ node ∈ hash\n  \
         · lookup(self, node) = first(each one ∈ asks where one.node = node · one.seen)\n)",
    ] {
        let found = told(&format!("{given}fn {contract}\n"));
        assert_eq!(found, [], "{contract}");
    }
}

#[test]
fn a_contract_that_names_a_value_of_a_type_is_answered_by_one_of_it() {
    let found = told(
        "type named = text where self ≠ \"\"\n\
         enum ty = word { name: named } | many { parts: list[ty] } | none_of\n\
         record field { at: named, held: ty }\n\
         fn simpler(t: ty) → ty = (\n  match t\n  \
         | ty.many { @parts } → (match first(parts) | none → ty.none_of | @one → simpler(one))\n  \
         | _ → t\n)\n\
         fn kept(t: ty) → ty ∈ ty where self = simpler(t)\n\
         fn with_simpler(f: field) → field ∈ field where (\n  \
         self = field { at = f.at, held = simpler(f.held) }\n)\n",
    );
    assert_eq!(found, []);
}

#[test]
fn an_answer_of_a_type_that_holds_itself_is_held_to_what_the_type_says_of_each_part() {
    let asked = |states: &str| {
        told(&format!(
            "record tree {{ n: (int where self ≥ 0), kids: list[tree] }}\n\
             record row {{ lo: int, hi: int, under: list[row] }} where lo ≤ hi\n\
             fn made(t: tree) → {states}\n"
        ))
    };
    let found = asked("tree ∈ tree where ∃ k ∈ self.kids · k.n < 0");
    let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks"], "{found:?}");
    for kept in [
        "tree ∈ tree where t.kids ≠ [] ⇒ self ∈ t.kids",
        "list[row] ∈ list[row] where t.n = 0 ⇔ self = []",
    ] {
        assert_eq!(asked(kept), [], "{kept}");
    }
}

#[test]
fn a_promise_of_a_call_shows_nothing_of_the_type_of_what_it_takes() {
    let given = "type nat = int where self ≥ 0\n\
        fn root(n: nat) → int ∈ int where 0 ≤ self ∧ self × self ≤ n\n";
    for contract in [
        "kept(n: int) → nat ∈ nat where self = n",
        "with_root(n: int) → nat ∈ nat where self = n ∧ root(self) ≥ 0",
    ] {
        let found = told(&format!("{given}fn {contract}\n"));
        let [(code, words)] = &found[..] else {
            panic!("one break of {contract}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks");
        assert!(words.contains(".n` = -"), "{words}");
    }
}

#[test]
fn a_list_is_answered_by_what_is_said_of_each_place_of_it() {
    let found = told(&format!(
        "{ROWS}fn raised(rows: list[row]) → list[int] ∈ list[int] where (\n  \
         length(self) = length(rows)\n  ∧ (\n    ∀ i ∈ 0 .. length(self) - 1\n    \
         · match (nth(self, i), nth(rows, i)) \
         | (@a, @b) when a ≠ none ∧ b ≠ none → a = b.at + 1 | _ → false\n  )\n)\n"
    ));
    assert_eq!(found, []);
}

#[test]
fn a_set_that_would_have_no_end_is_not_decided() {
    let open = undecided(
        "fn above(low: int) → set[int] ∈ set[int] where (∀ n ∈ int · n ∈ self ⇔ n > low)\n",
    );
    assert_eq!(open.len(), 1, "{open:?}");
}

#[test]
fn a_contract_met_at_most_inputs_breaks_at_the_others() {
    for (contract, input) in [
        // Two rows of one name with other prints.
        (
            "print_of(rows: list[row], id: text) → text? ∈ text? where (\n  \
             ∀ r ∈ rows · r.id = id ⇒ self = r.print\n)",
            "`a.print_of.rows` = [`a.row` ",
        ),
        // One key with two values.
        (
            "two_held(a: text, b: text) → map[text, int] ∈ map[text, int] where (\n  \
             lookup(self, a) = 1 ∧ lookup(self, b) = 2\n)",
            "when `a.two_held.a` = ",
        ),
        (
            "one_on(modes: list[mode]) → mode ∈ mode where self ∈ modes ∧ self ≠ mode.off",
            "`a.one_on.modes` = []",
        ),
        // Two rows of one name, one that has it in the set and one that keeps it out.
        (
            "ids_of(rows: list[row]) → set[text] ∈ set[text] where (\n  \
             ∀ r ∈ rows · r.at > 0 ⇔ r.id ∈ self\n)",
            "`a.ids_of.rows` = [`a.row` ",
        ),
    ] {
        let found = told(&format!("{ROWS}fn {contract}\n"));
        let [(code, words)] = &found[..] else {
            panic!("one break of {contract}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks");
        assert!(words.contains(input), "{words}");
    }
}

#[test]
fn a_contract_that_nothing_meets_at_some_input_is_never_answered() {
    let is_answered = |gives: &str, states: &str| {
        let found = told(&format!(
            "use std.sets\n{ROWS}record both {{ items: list[text], count: int }}\n\
             fn made(rows: list[row], s: set[text]) → {gives} ∈ {gives} where (\n  {states}\n)\n"
        ));
        found.is_empty()
    };
    for (gives, states) in [
        ("map[text, int]", "∀ r ∈ rows · lookup(self, r.id) = r.at"),
        ("set[text]", "{ \"a\" } ⊆ self ∧ length(self) ≤ length(s)"),
        // A list read off of its members holds each once.
        (
            "list[text]",
            "¬ sets.distinct(self) ∧ sets.set_of(self) = {}",
        ),
        (
            "list[text]",
            "sets.set_of(self) = {} ∧ (∀ r ∈ rows · r.id ∈ self)",
        ),
        // The count is read off beside the list, which decides it.
        (
            "both",
            "sets.set_of(self.items) = s ∧ self.count = length(self.items) ∧ self.count > 1000",
        ),
    ] {
        assert!(!is_answered(gives, states), "{states}");
    }
    assert!(is_answered("list[text]", "sets.set_of(self) = s"));
}

#[test]
fn a_key_that_a_binder_of_its_statement_names_is_no_fault() {
    let open = undecided(&format!(
        "{ROWS}fn applied(rows: list[row]) → map[text, int] ∈ map[text, int] where (\n  \
         ∀ r ∈ rows · ∃ last ∈ rows · last.id = r.id ∧ lookup(self, last.id) = last.at\n)\n"
    ));
    assert_eq!(open.len(), 1, "{open:?}");
}

#[test]
fn a_contract_not_decided_names_the_inputs_where_each_answer_tried_fails() {
    let open = undecided(
        "use std.strings { chars }\nfn zeros(n: (int where self ≥ 0)) → text ∈ text where (\n  \
         length(self) = n ∧ (∀ c ∈ chars(self) · c = \"0\")\n)\n",
    );
    let [said] = &open[..] else {
        panic!("one not decided, not {open:?}");
    };
    assert!(said.contains("fails when `a.zeros.n` = "), "{said}");
}

#[test]
fn a_contract_is_no_break_at_an_input_that_another_contract_rules_out() {
    for text in [
        "fn is_good(n: int) → bool ∈ bool where self ⇔ n > 0\n\
         fn kept(n: (int where is_good(self))) → int ∈ int where self = n ∧ self > 0\n",
        "fn cap(n: int) → int ∈ int where self ≥ n\n\
         record pair { low: int, high: int } where cap(low) = high\n\
         fn between(p: pair) → int ∈ int where p.low ≤ self ∧ self ≤ p.high\n",
        "fn is_word(t: text) → bool ∈ bool where self ⇒ t ≠ \"\"\n\
         fn headed(t: (text where is_word(self))) → text ∈ text where self = t ∧ self ≠ \"\"\n",
    ] {
        assert_eq!(told(text), [], "{text}");
    }
}

#[test]
fn no_contract_rules_out_the_input_at_which_it_fails_itself() {
    let (kept, held) = ("`a.kept.n` = 20", "`a.held.n` = 20");
    let seven = "(int where g(self) = 7)";
    for (gives, (takes, says), breaks) in [
        ("self ≥ 0", ("int", "self = (n < 20)"), &[kept][..]),
        // Each would rule the input of the other out.
        ("self ≥ 0", (seven, "g(n) = 1 ∨ n < 20"), &[kept, held]),
        (
            "self ≥ 0",
            ("int", "self = (g(n) = 7) ∧ n < 20"),
            &[kept, held],
        ),
        // The other is met only by what the first states.
        (
            "self ≥ 0",
            (seven, "(kept(n) ∧ g(n) = 0) ∨ n < 20"),
            &[kept],
        ),
        // What the first states leaves the other no input at all.
        (
            "n < 20 ⇒ self = 0",
            (seven, "kept(n) ∧ (g(n) = 1 ∨ n < 20)"),
            &[kept],
        ),
    ] {
        let other = format!("fn held(n: {takes}) → bool ∈ bool where {says}\n");
        let found = breaks_of(&format!(
            "fn g(n: int) → int ∈ int where {gives}\n\
             fn kept(n: {seven}) → bool ∈ bool where g(n) = 0 ∨ n < 20\n{other}"
        ));
        assert_eq!(found.len(), breaks.len(), "{other}: {found:?}");
        for (words, at) in found.iter().zip(breaks) {
            assert!(words.contains(at), "{other}: {words}");
        }
    }
}

#[test]
fn a_contract_that_a_rule_reads_does_not_rule_out_the_input_at_which_it_fails() {
    let found = told(
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         fn kept(n: (int where g(self) = 7)) → int ∈ int where self = g(n) ∧ (n < 20 ∨ self = 0)\n\
         rule r_seven must then ∀ n ∈ (int where g(self) = 7) · kept(n) = 7\n",
    );
    let named = |(_, words): &(String, String)| words.contains("`a.kept.n` = ");
    assert!(found.iter().any(named), "{found:?}");
}

#[test]
fn a_rule_says_nothing_of_a_call_at_a_value_the_function_does_not_take() {
    // What `g` states fails at 11, which it does not take and a step from 10 reads.
    let stated = "type few = int where self ≤ 10\n\
                  fn g(n: few) → int ∈ int where n ≤ 10 ∧ self ≥ 0\n";
    for step in [
        "rule r_up must then ∀ n ∈ (int where self < 10) · g(n + 1) ≥ g(n)",
        "rule r_up must then ∀ n ∈ few · n < 10 ⇒ g(n + 1) ≥ g(n)",
    ] {
        for asked in [
            "fn is_low(n: few) → bool = g(n) ≥ 0 ∧ n < 10\n\
             rule r_low must then ∀ n ∈ few · is_low(n)",
            "fn kept(n: (few where g(self) = 4)) → bool ∈ bool where n < 10",
        ] {
            let found = told(&format!("{stated}{step}\n{asked}\n"));
            let breaks = found.iter().any(|(code, _)| code == "steps.breaks");
            assert!(breaks, "{step}\n{asked}: {found:?}");
        }
    }
}

/// Whether a number is even, by whether the one before it is.
const EVEN: &str = "fn even(n: int) → bool ∈ bool where (\n  \
    (n = 0 ⇒ self) ∧ (n > 0 ⇒ (self ⇔ ¬ even(n - 1)))\n)\n\
    type evens = int where self ≥ 0 ∧ even(self)\n";

#[test]
fn nothing_breaks_at_an_input_that_a_contract_rules_out_by_calling_itself() {
    for stated in [
        "rule r must then ∀ n ∈ evens · n ≠ 1",
        // Four calls further on.
        "rule r must then ∀ n ∈ evens · n ≠ 5",
        // Too many calls to follow.
        "rule r must then ∀ n ∈ evens · n ≠ 1001",
        "fn kept(n: evens) → int ∈ int where self = n ∧ self ≠ 1",
        "fn kept(l: list[evens]) → bool ∈ bool where self ∧ 1 ∉ l",
        // It rules the input out in each state.
        "var x: int\nfn odd(n: int) → bool ∈ bool where (\n  \
         (n = 0 ⇒ ¬ self) ∧ (n > 0 ⇒ (self ⇔ ¬ odd(n - 1))) ∧ (x > 7 ⇒ n ≠ 0 ∨ ¬ self)\n)\n\
         fn kept(n: (int where self ≥ 0 ∧ odd(self))) → int ∈ int where self = n ∧ self ≠ 2",
        // A rule, or another contract, says what the call it comes to gives.
        "fn down(n: int) → int ∈ int where n > 10 ⇒ self = down(n - 1)\n\
         rule r_down must then ∀ n ∈ int · n > 20 ∧ n < 30 ⇒ down(n) = 0\n\
         fn kept(n: (int where down(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        "fn down(n: int) → int ∈ int where n > 10 ⇒ self = down(n - 1)\n\
         fn is_low(n: int) → bool ∈ bool where down(n) = 0 ∨ ¬ self\n\
         rule r_low must then ∀ n ∈ int · n > 20 ∧ n < 30 ⇒ is_low(n)\n\
         fn kept(n: (int where down(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        // Each call takes one of twice the size, without end, and all give 3 far on.
        "fn grown(t: text) → int ∈ int where (\n  \
         self = grown(t ++ \"a\" ++ t) ∧ (length(t) > 1000 ⇒ self = 3)\n)\n\
         rule r must then ∀ t ∈ (text where grown(self) = 9) · t ≠ \"b\"",
    ] {
        let found = told(&format!("{EVEN}{stated}\n"));
        assert!(
            found.iter().all(|(code, _)| code != "steps.breaks"),
            "{found:?}"
        );
    }
}

#[test]
fn nothing_breaks_at_an_input_that_another_contract_or_rule_rules_out_from_call_to_call() {
    let kept = [
        "fn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        "rule r_kept must then ∀ n ∈ (int where g(self) = 7) · n ≠ 41",
    ];
    for stated in [
        // Another contract ties what each call gives to what the next one does.
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         fn f(n: int) → int ∈ int where self = g(n + 1) ∧ (n > 20 ⇒ self = 0)",
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         fn f(n: int) → bool ∈ bool where g(n + 1) = 0 ∨ n < 20",
        "fn g(n: int) → int ∈ int where n > 20 ∧ n < 30 ⇒ self = 0\n\
         fn f(n: int) → bool ∈ bool where n < 45 ⇒ g(n + 1) = g(n)",
        "fn g(n: int) → int ∈ int where n ≤ 0 ⇒ self = 0\n\
         fn f(n: int) → bool ∈ bool where g(n) = g(n - 1)",
        // A rule does, through a function whose own contract, or another rule, says what
        // it gives where nothing calls it.
        "fn g(n: int) → int ∈ int where n ≤ 30 ⇒ self = 0\n\
         fn next(n: int) → int ∈ int where self = n + 1\n\
         rule r_same must then ∀ n ∈ (int where self < 50) · g(next(n)) = g(n)",
        "fn g(n: int) → int ∈ int where n ≤ 30 ⇒ self = 0\n\
         fn next(n: int) → int ∈ int\n\
         rule r_next must then ∀ n ∈ int · next(n) = n + 1\n\
         rule r_same must then ∀ n ∈ (int where self < 50) · g(next(n)) = g(n)",
        // It is ruled out at a second input, which the call does not take.
        "fn g(n: int) → int ∈ int\nfn f(n: int, m: int) → int ∈ int\n\
         rule r_same must then ∀ n ∈ int · ∀ m ∈ int · f(n, m) = g(n)\n\
         rule r_high must then ∀ n ∈ int · ∀ m ∈ int · m > 1000 ⇒ f(n, m) = 5",
        "fn g(n: int) → int ∈ int\n\
         fn f(n: int, m: int) → int ∈ int where self = g(n) ∧ (m > 1000 ⇒ self = 5)",
        "fn g(n: int) → int ∈ int where (n ≤ 0 ⇒ self = 0) ∧ (n > 1000 ⇒ self = 3)\n\
         rule r_up must then ∀ a, b ∈ int · a ≤ b ⇒ g(a) ≤ g(b)",
        // The body of a helper makes the other call.
        "fn g(n: int) → int ∈ int where self ≥ 0\nfn next(n: int) → int = g(n + 1)\n\
         rule r_next must then ∀ n ∈ int · g(n) ≥ 0 ∧ (n ≠ 40 ∨ next(n) = 0)",
        // What a second function gives is a number that no small one meets.
        "fn g(n: int) → int ∈ int where self ≥ 0\nfn least(n: int) → int ∈ int where self ≥ 1000\n\
         rule r_least must then ∀ n ∈ int · g(n) ≥ least(n)",
        // What the rule takes of another function is said there too, or in what gives it.
        "fn g(n: int) → int ∈ int\nfn at(n: int) → int ∈ int where n > 100 ⇒ self = 41\n\
         rule r_at must then ∀ n ∈ int · n > 100 ⇒ g(at(n)) = 0",
        "fn g(n: int) → int ∈ int\nfn at(n: int) → int ∈ int\n\
         rule r_at must then ∀ n ∈ int · n > 100 ⇒ at(n) = 41 ∧ g(at(n)) = 0",
        "fn g(n: int) → int ∈ int where self ≥ 0\nfn far(n: int) → int ∈ int where n > 100 ⇒ self = 41\n\
         fn at(n: int) → int = far(n)\n\
         rule r_at must then ∀ n ∈ int · n > 100 ⇒ g(at(n)) = 0",
        // A rule says what each call gives by itself.
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         rule r_low must then ∀ n ∈ int · n > 20 ⇒ g(n) = 0",
        // It rules the value out at an input too large to try.
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         rule r_seven must then ∀ n ∈ int · ∀ m ∈ int · m > 100000 ⇒ g(n) ≠ 7 ∨ m = 3",
        // The condition of a type makes the call: of a record, of what a function gives,
        // with a contract or none, and of a variable of a rule.
        "fn g(n: int) → int ∈ int where self ≥ 0\nrecord cell { n: int } where n < 20 ∨ g(n) = 0\n\
         fn made(n: int) → cell ∈ cell where self.n = n",
        "fn g(n: int) → int ∈ int where self ≥ 0\ntype one = int where self = 41 ∧ g(self) = 0\n\
         fn made(n: int) → one",
        "fn g(n: int) → int ∈ int where self ≥ 0\ntype calm = int where self < 20 ∨ g(self) = 0\n\
         fn made(n: int) → calm ∈ calm where self = n",
        "fn g(n: int) → int ∈ int where self ≥ 0\nfn h(n: int) → int ∈ int where n > 20 ⇒ self ≥ 1\n\
         type live = int where g(self) > 0\nrule r_h must then ∀ n ∈ live · h(n) = 0",
        // Two rules read a const that the design leaves open.
        "fn g(n: int) → int ∈ int\nconst c: int = ? ∈ { 0, 7 } interim 0\n\
         rule r_all must then ∀ n ∈ int · g(n) = c\n\
         rule r_low must then ∀ n ∈ int · n ≤ 0 ⇒ g(n) = 0",
        // What it gives at one input it gives at each, and that is 0 past 1000.
        "fn g(n: int) → int ∈ int where self = g(41) ∧ (n > 1000 ⇒ self = 0)",
        // Some value of each call meets this contract, and those of two calls conflict.
        "fn g(n: int) → int ∈ int where n ≤ 0 ⇒ self = 0\n\
         fn less(a: int, b: int) → int ∈ int where self = g(a + 1) - less(b, a)",
    ] {
        for asked in kept {
            let found = told(&format!("{stated}\n{asked}\n"));
            assert!(
                found.iter().all(|(code, _)| code != "steps.breaks"),
                "{stated}\n{asked}: {found:?}"
            );
        }
    }
}

#[test]
fn a_contract_is_met_where_steps_rule_out_each_input_at_which_it_is_not() {
    let same = "rule r_g must then ∀ n ∈ int · g(n + 1) = g(n)";
    let is_four = "fn kept(n: (int where g(self) = 4)) → bool ∈ bool where n < 60";
    for (stated, asked) in [
        // What `g` gives stays, rises or falls from step to step.
        (
            format!("fn g(n: int) → int ∈ int where n ≤ 38 ⇒ self = 6\n{same}"),
            is_four,
        ),
        (
            "fn g(n: int) → int ∈ int where n ≤ 38 ⇒ self ≥ 6\n\
             rule r_g must then ∀ n ∈ int · g(n + 1) ≥ g(n)"
                .to_owned(),
            is_four,
        ),
        (
            "fn g(n: int) → int ∈ int where n > 99 ⇒ self ≥ 6\n\
             rule r_g must then ∀ n ∈ int · g(n + 1) ≤ g(n)"
                .to_owned(),
            "fn kept(n: (int where g(self) = 4)) → bool ∈ bool where n > 60",
        ),
        // A rule states the far value.
        (
            "fn g(n: int) → int ∈ int where self ≥ 0\n\
             rule r_late must then ∀ n ∈ (int where self > 1000) · g(n) = 3\n\
             rule r_g must then ∀ n ∈ int · g(n + 1) ≥ g(n)"
                .to_owned(),
            "fn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        ),
        // A rule already states it of any two calls, and none reads the far one.
        (
            "fn g(n: int) → int ∈ int where n ≤ 38 ⇒ self ≥ 6\n\
             rule r_g must then ∀ a, b ∈ int · a ≤ b ⇒ g(a) ≤ g(b)"
                .to_owned(),
            is_four,
        ),
        // It gives no number.
        (
            format!("fn g(n: int) → text ∈ text where n = 0 ⇒ self = \"a\"\n{same}"),
            "fn kept(n: (int where g(self) = \"b\")) → bool ∈ bool where n < 60",
        ),
        (
            "fn g(n: int) → bool ∈ bool where n = 90 ⇒ self\n\
             rule r_g must then ∀ n ∈ int · g(n + 1) ⇒ g(n)"
                .to_owned(),
            "fn kept(n: (int where ¬g(self))) → bool ∈ bool where n > 60",
        ),
        // It takes more than the int, or ints from 0 on.
        (
            "fn g(t: text, n: int) → int ∈ int where n ≤ 38 ⇒ self = 6\n\
             rule r_g must then ∀ t ∈ text · ∀ n ∈ int · g(t, n + 1) = g(t, n)"
                .to_owned(),
            "fn kept(n: (int where g(\"x\", self) = 4)) → bool ∈ bool where n < 60",
        ),
        (
            "type from_0 = int where self ≥ 0\n\
             fn g(n: from_0) → int ∈ int where (n = 0 ⇒ self = 6) ∧ (n > 0 ⇒ self = g(n - 1))\n\
             \x20 via met_by { answer = 6 }"
                .to_owned(),
            "fn kept(n: (from_0 where g(self) = 4)) → bool ∈ bool where n < 60",
        ),
        // The steps are those of another function that it reads.
        (
            "fn h(n: int) → int ∈ int where n = 0 ⇒ self = 6\n\
             rule r_h must then ∀ n ∈ int · h(n + 1) = h(n)\n\
             fn g(n: int) → int ∈ int where self = h(n)"
                .to_owned(),
            is_four,
        ),
    ] {
        let found = told(&format!("{stated}\n{asked}\n"));
        assert_eq!(found, [], "{stated}\n{asked}");
    }
}

#[test]
fn steps_rule_out_no_input_that_they_do_not_reach() {
    for (stated, asked) in [
        // No step leads over the ints that `g` does not take.
        (
            "fn g(n: (int where self ≤ 10 ∨ self ≥ 20)) → int ∈ int where n = 5 ⇒ self = 6\n\
             rule r_g must then ∀ n ∈ int · n ≤ 9 ∨ n ≥ 20 ⇒ g(n + 1) = g(n)",
            "fn kept(n: (int where self ≥ 20 ∧ g(self) = 4)) → bool ∈ bool where n < 20",
        ),
        // What `g` states of an int that it does not take shows no step and says nothing of
        // one that it takes.
        (
            "fn g(n: (int where self ≤ 10 ∨ self ≥ 20)) → int ∈ int where (n = 5 ⇒ self = 6) ∧ n ≠ 11\n\
             rule r_g must then ∀ n ∈ (int where self ≤ 9 ∨ self ≥ 20) · g(n + 1) = g(n)",
            "fn kept(n: (int where self ≥ 20 ∧ g(self) = 4)) → bool ∈ bool where n < 20",
        ),
        (
            "fn g(n: (int where 39 ≤ self ∧ self ≤ 48)) → int ∈ int where n < 21 ⇒ self = 5\n\
             rule r_g must then ∀ n ∈ (int where 39 ≤ self ∧ self ≤ 47) · g(n + 1) = g(n)",
            "fn kept(n: (int where 39 ≤ self ∧ self ≤ 48 ∧ g(self) = 4)) → bool ∈ bool where n > 45",
        ),
        // Each step passes over an int, or starts at none below 10.
        (
            "fn g(n: int) → int ∈ int where n = 0 ⇒ self = 6\n\
             rule r_g must then ∀ n ∈ int · g(n + 2) = g(n)",
            "fn kept(n: (int where g(self) = 4)) → bool ∈ bool where n < 60",
        ),
        (
            "fn g(n: int) → int ∈ int where n = 10 ⇒ self = 6\n\
             rule r_g must then ∀ n ∈ int · n ≥ 10 ⇒ g(n + 1) = g(n)",
            "fn kept(n: (int where g(self) = 4)) → bool ∈ bool where n > 9",
        ),
        // The steps are of calls that take another first number.
        (
            "fn g(a: int, n: int) → int ∈ int where a = 0 ∧ n = 0 ⇒ self = 6\n\
             rule r_g must then ∀ a, n ∈ int · g(a, n + 1) = g(a, n)",
            "fn kept(n: (int where g(1, self) = 4)) → bool ∈ bool where n < 60",
        ),
        // What ties the steps to a number fails itself.
        (
            "fn g(n: int) → int ∈ int\n\
             rule r_g must then ∀ n ∈ int · g(n + 1) = g(n)\n\
             fn low(n: int) → bool ∈ bool where g(0) = 6",
            "fn kept(n: (int where g(self) = 4)) → bool ∈ bool where n < 60",
        ),
    ] {
        let found = told(&format!("{stated}\n{asked}\n"));
        let is_open = |code: &str| ["steps.breaks", "steps.undecided"].contains(&code);
        assert!(
            found.iter().any(|(code, _)| is_open(code)),
            "{stated}\n{asked}: {found:?}"
        );
    }
}

#[test]
fn a_contract_is_met_where_a_rule_rules_out_each_input_at_which_it_is_not() {
    for (stated, contract) in [
        (
            "fn is_word(s: text) → bool ∈ bool\n\
             rule r_word must then ∀ s ∈ text · is_word(s) ⇒ s ≠ \"\"",
            "fn kept(s: (text where is_word(self))) → text ∈ text where self = s ∧ self ≠ \"\"",
        ),
        (
            "fn g(n: int) → int ∈ int where self ≥ 0\n\
             rule r_low must then ∀ n ∈ int · n > 20 ⇒ g(n) = 0",
            "fn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        ),
    ] {
        assert_eq!(told(&format!("{stated}\n{contract}\n")), []);
        // The rule alone does so.
        let without = stated.split("\nrule").next().unwrap_or(stated);
        let found = told(&format!("{without}\n{contract}\n"));
        assert!(
            found.iter().any(|(code, _)| code == "steps.breaks"),
            "{found:?}"
        );
    }
}

#[test]
fn a_break_not_shown_to_be_possible_is_an_error_that_names_the_values() {
    // `g` never gives 7 at 41, which no few of its calls show.
    for late in [
        // The rule says so itself, and the contract asked would show it there.
        "fn g(n: int) → int ∈ int where self ≥ 0\n\
         rule r_up must then ∀ n ∈ int · g(n + 1) ≥ g(n)\n\
         rule r_kept must then ∀ n ∈ (int where g(self) = 7) · n ≠ 41 ∧ kept(n) = n",
        // Only the steps from 0 on go up.
        "fn g(n: int) → int ∈ int where n > 1000 ⇒ self = 3\n\
         rule r_up must then ∀ n ∈ (int where self ≥ 0) · g(n + 1) ≥ g(n)",
    ] {
        let found = undecided(&format!(
            "{late}\nfn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41\n"
        ));
        let [words] = &found[..] else {
            panic!("one finding beside {late}, not {found:?}");
        };
        let values = "breaks when `a.kept.n` = 41, and whether functions";
        assert!(words.contains(values), "{words}");
    }
}

#[test]
fn a_break_is_named_beside_a_rule_of_every_call() {
    for (stated, input) in [
        // It takes what another function gives, which may be any number.
        (
            "fn g(n: int) → int ∈ int\nfn back(n: int) → int ∈ int\n\
             rule r_back must then ∀ n ∈ int · g(back(n)) = n\n\
             fn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 10",
            "`a.kept.n` = 10",
        ),
        // The type has few values, so it is asked of each.
        (
            "enum color = red | green | blue\nfn next(c: color) → color\n\
             fn rank(c: color) → int ∈ int\n\
             rule r_next must then ∀ c ∈ color · next(c) ≠ c ∧ rank(next(c)) = rank(c)\n\
             fn kept(c: (color where rank(self) = 4)) → color ∈ color where (\n  \
             self = c ∧ self ≠ color.green\n)",
            "`a.kept.c` = `a.color.green`",
        ),
        // It is of an op of an interface.
        (
            "interface store\n  op size(n: int) → int\n\
             record at { s: store, n: int } where s.size(n) = 3\n\
             rule r_size must then ∀ s ∈ store · ∀ n ∈ int · s.size(n) ≥ 0\n\
             fn kept(p: at) → int ∈ int where self = p.n ∧ self ≠ 9",
            "`a.at.n` = 9",
        ),
    ] {
        let found = told(&format!("{stated}\n"));
        let mut breaks = found.iter().filter(|(code, _)| code == "steps.breaks");
        let words = breaks.next().map_or("", |(_, words)| words);
        assert!(words.contains(input), "{stated}: {found:?}");
    }
}

#[test]
fn a_break_is_named_where_each_function_may_give_one_value_at_every_input() {
    let kept = "fn kept(n: (int where g(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41";
    let both = "fn both(n: int) → int ∈ int\nrule r_both must then ∀ n ∈ int · both(n) =";
    let plus = &format!("{both} g(n) + 1000");
    for (stated, kept) in [
        ("rule r_up must then ∀ n ∈ int · g(n + 1) ≥ g(n)", kept),
        (
            "rule r_up must then ∀ a, b ∈ int · a ≤ b ⇒ g(a) ≤ g(b)",
            kept,
        ),
        (&format!("{both} g(n) + g(n + 1)"), kept),
        (plus, kept),
        (
            plus,
            "rule kept must then ∀ n ∈ (int where g(self) = 7) · n ≠ 41",
        ),
        // What the contract asked says of `g` is no reason against it.
        (
            "rule r_same must then ∀ n ∈ int · g(n + 1) = g(n)",
            "fn kept(n: (int where g(self) = 7)) → bool ∈ bool where g(n) = 0 ∨ n < 41",
        ),
        // What a function promises may read its own calls.
        (
            "fn up(n: int) → int ∈ int where self ≤ up(n + 1)",
            "fn kept(n: (int where up(self) = 7)) → int ∈ int where self = n ∧ self ≠ 41",
        ),
    ] {
        let g = "fn g(n: int) → int ∈ int where self ≥ 0";
        let found = breaks_of(&format!("{g}\n{stated}\n{kept}\n"));
        let [words] = &found[..] else {
            panic!("one break beside {stated}, not {found:?}");
        };
        assert!(words.contains("`a.kept.n` = 41"), "{stated}: {words}");
    }
}

#[test]
fn a_rule_of_every_value_of_a_type_with_few_is_shown_to_hold_with_the_rest() {
    let found = told(
        "enum color = red | green\nfn next(c: color) → color\n\
         rule r_two must then ∀ c ∈ color · next(next(c)) = c ∧ next(c) ≠ c\n",
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn results_are_found_up_to_a_size_where_the_calls_they_take_go_on_past_it() {
    let found = told(
        "fn next(n: int) → int ∈ int\nfn g(n: int) → int ∈ int\n\
         rule r_next must then ∀ n ∈ int · next(n) = n + 1\n\
         rule r_same must then ∀ n ∈ int · g(next(n)) = g(n)\n",
    );
    let [(code, words)] = &found[..] else {
        panic!("one finding, not {found:?}");
    };
    assert_eq!(code, "steps.stated_undecided");
    assert!(
        words.contains("are found at every value up to size 8, and are not shown past it"),
        "{words}"
    );
}

#[test]
fn a_break_is_named_where_a_contract_that_does_not_bear_on_it_is_not_told() {
    for (stated, input) in [
        // No small result meets it.
        (
            "fn made(h: int) → int ∈ int where self = cost(h) × 1000 + 1",
            "`a.r.n` = 4",
        ),
        // It is read at no one type.
        (
            "fn beside[T](n: int, t: T) → int ∈ int where self = cost(n) + 1",
            "`a.r.n` = 4",
        ),
    ] {
        let found = breaks_of(&format!(
            "fn cost(n: int) → int ∈ int where self ≥ n\n{stated}\n\
             rule r must then ∀ n ∈ (int where cost(self) = 9) · n ≠ 4\n"
        ));
        let [words] = &found[..] else {
            panic!("one break beside {stated}, not {found:?}");
        };
        assert!(words.contains(input), "{words}");
    }
}

#[test]
fn a_break_is_named_at_an_input_that_a_contract_allows_by_calling_itself() {
    for (stated, input) in [
        ("rule r must then ∀ n ∈ evens · n ≠ 2", "`a.r.n` = 2"),
        (
            "fn kept(n: evens) → int ∈ int where self = n ∧ self ≠ 2",
            "`a.kept.n` = 2",
        ),
    ] {
        let found = breaks_of(&format!("{EVEN}{stated}\n"));
        let [words] = &found[..] else {
            panic!("one break of {stated}, not {found:?}");
        };
        assert!(words.contains(input), "{words}");
    }
}

#[test]
fn a_contract_is_no_break_where_what_it_calls_decides_whether_one_meets_it() {
    let found = breaks_of(
        "fn ahead(a: int, b: int) → bool ∈ bool where (\n  \
         (a = b ⇒ ¬ self) ∧ (a ≠ b ⇒ self ⇔ ¬ ahead(b, a)) ∧ (a + 1 = b ⇒ self)\n)\n",
    );
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_contract_no_value_meets_fails_the_check() {
    let design = Design::load("fn odd_one(n: int) → int ∈ int where self > n ∧ self < n\n");
    let checked = design.checked();
    let weighs: Vec<_> = checked.findings().map(|shown| shown.severity()).collect();
    assert_eq!(weighs, [fair_base::Severity::ERROR]);
}

#[test]
fn a_contract_that_counts_members_beside_the_one_it_gives_is_asked() {
    // No fault of the checker, whether an answer is found or not.
    undecided(
        "fn middle(passed: list[int]) → int? ∈ int? where (\n  match self\n  \
         | none → passed = []\n  \
         | @u → u ∈ passed ∧ 2 × (count t ∈ passed · t ≤ u) ≥ length(passed)\n)\n",
    );
}

#[test]
fn a_contract_over_a_generic_type_filled_in_by_what_it_holds_is_answered() {
    let held = "record fields_held[V] { order: list[one_field[V]] }\n\
        record one_field[V] { name: text, held: V }\nrecord holder[T] { held: value[T] }\n\
        type worded = value[text]\n";
    for text in [
        // No line writes `one_field[value[text]]`, which the values of `worded` hold.
        "enum value[T] = whole { n: (int where self ≥ 0) } | kept { t: T } \
         | many { items: list[value[T]] } | fielded { fields: fields_held[value[T]] }\n\
         fn listed(l: list[worded]) → list[worded] ∈ list[worded] where length(self) = length(l)\n\
         fn of_any[T](l: list[value[T]]) → list[value[T]] ∈ list[value[T]] \
         where length(self) = length(l)\n\
         fn perhaps(v: worded) → worded? ∈ worded? where self ≠ none\n",
        "enum value[T] = whole { n: int } | kept { t: T } | nested { inner: holder[T] } \
         | fielded { fields: fields_held[value[T]] }\n\
         fn same(l: list[worded]) → bool ∈ bool\n\
         rule r_same must then ∀ l ∈ list[worded] · same(l) ∨ length(l) > 0\n",
        // The condition on `pairs` names the type parameter of the enum it is written in.
        "fn one_key[T](these: set[pair[T]]) → bool = \
         ∀ a ∈ these · ∀ b ∈ these · a.key = b.key ⇒ a = b\n\
         enum value[T] = whole { n: int } | kept { t: T } | nested { inner: holder[T] } \
         | mapped { pairs: (set[pair[T]] where one_key(self)) }\n\
         record pair[T] { key: value[T], held: value[T] }\n\
         fn perhaps(v: worded) → worded? ∈ worded? where self ≠ none\n",
    ] {
        let found = told(&format!("{held}{text}"));
        assert_eq!(found, [], "{text}");
    }
}

#[test]
fn a_contract_may_set_a_value_beside_an_optional_of_its_type() {
    let found = told(
        "use std.sets\nrecord place { n: int, at: text }\nrecord truth { at: place? }\n\
         type diff = map[text, int?]\n\
         fn read_out(t: truth) → place ∈ place where t.at ≠ none ⇒ self = t.at\n\
         fn put_in(t: place) → place? ∈ place? where self = t\n\
         fn last_of(l: (list[place] where length(self) > 0)) → place ∈ place \
         where nth(l, length(l) - 1) = self\n\
         fn copied(a: diff) → diff ∈ diff \
         where ∀ p ∈ sets.keys(a) · lookup(self, p) = lookup(a, p)\n\
         fn first_kept(l: list[int?]) → int? ∈ int? where self = first(l)\n\
         fn at_place(l: list[int?], n: int) → int? ∈ int? where self = nth(l, n)\n",
    );
    assert_eq!(found, []);
}

#[test]
fn a_definition_known_by_its_contract_is_asked_at_the_types_its_provider_states() {
    let asked = |provider: &str, contract: &str| {
        let found = told(&format!(
            "interface adds[T]\n  op add(more: T) → list[T]\n{provider}\n    op add\n{contract}"
        ));
        found.into_iter().map(|(code, _)| code).collect::<Vec<_>>()
    };
    let total = "record total { at: int }\n  provides adds[int]";
    let met = "      rule r_added must then answer = [at + more]\n";
    assert_eq!(asked(total, met), Vec::<String>::new());
    let unmet = "      rule r_up must then length(answer) > more\n      \
         rule r_down must then length(answer) < more\n";
    assert_eq!(asked(total, unmet), ["steps.breaks"]);
    let pile = "record pile[N] { all: list[N] }\n  provides adds[N]";
    let kept = "      rule r_kept must then answer = all ++ [more]\n";
    assert_eq!(asked(pile, kept), Vec::<String>::new());
}

#[test]
fn a_generic_function_that_calls_itself_in_its_contract_is_asked() {
    // No fault of the checker, whether an answer is found or not.
    undecided(
        "fn apart[T](a: list[T], b: list[T]) → int ∈ int where (\n  \
         match (a, b)\n  | ([], _) → self = length(b)\n  | (_, []) → self = length(a)\n  \
         | ([_, ...@xs], [_, ...@ys]) → self = 1 + apart(xs, ys)\n)\n",
    );
}

#[test]
fn a_contract_no_value_of_a_generic_record_with_a_condition_meets_breaks() {
    let found = told(
        "fn kept[T](l: list[T]) → list[T]\n  | [] → []\n  | [@one, ...@rest] → [one] ++ kept(rest)\n\
         record pile[T] { all: list[T] } where kept(all) = all\n  \
         op beside(self) → pile[T]\n    \
         rule r_more must then length(result.all) > length(self.all)\n    \
         rule r_less must then length(result.all) < length(self.all)\n",
    );
    let codes: Vec<&str> = found.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks"], "{found:?}");
}

#[test]
fn a_type_that_grows_each_time_it_holds_itself_ends_the_check() {
    let open = undecided(
        "record grows[T] { v: T, more: grows[list[T]]? }\n\
         fn again(g: grows[int]) → grows[int] ∈ grows[int] where self = g\n\
         fn lead(g: grows[int]) → int = g.v\n  rule r_lead must then result = g.v\n",
    );
    assert_eq!(open.len(), 2, "{open:?}");
}

#[test]
fn a_function_that_tests_for_a_type_that_grows_at_each_call_ends_the_check() {
    let found = told(
        "type nat = int where self ≥ 0\n\
         fn deep[T](x: T, n: nat) → int = \
         (match n > 0 | true → deep([x], n - 1) | false → (match x ∈ T | true → 0 | false → 1))\n\
         fn claims(x: text, n: nat) → int = deep(x, n)\n  rule r_none_left must then result = 0\n",
    );
    let [(code, words)] = &found[..] else {
        panic!("one finding, not {found:?}");
    };
    assert_eq!(code, "steps.undecided");
    let grows = "deep` calls itself at a type that grows each time";
    assert!(words.contains(grows), "{words}");
}

/// `deep` calls itself at a type that grows each time, and `turned` at its two in turn.
#[test]
fn a_function_that_calls_itself_at_other_types_is_read_at_each() {
    let text = "\
type nat = int where self ≥ 0
fn deep[T](x: T, n: nat) → int = (match n > 0 | true → deep([x], n - 1) | false → 0)
  rule r_nought must then result = 0
fn claims(x: text) → int = deep(x, 3)
  rule r_one must then result = 1
fn turned[T, U](x: T, y: U, n: nat) → (T ∪ U) = (
  match n > 0 | true → turned[U, T](y, x, n - 1) | false → x
)
  rule r_either must then result = x ∨ result = y
  rule r_first must then result = x
";
    let breaks = super::binders::breaking(&["r_one", "r_first"]);
    assert_eq!(super::binders::found(text), breaks);
}

/// A type of texts by what each letter is, which many texts meet.
const ID: &str = "use std.strings\ntype id = text where length(self) = 8 \
    ∧ (∀ c ∈ strings.chars(self) · strings.contains(\"0123456789abcdef\", c))\n";

#[test]
fn a_contract_that_gives_a_text_of_a_type_is_answered_by_one_that_meets_it() {
    let found = told(&format!(
        "{ID}record row {{ key: id, at: int }}\nfn any_id(raw: text) → id ∈ id\n\
         fn same_as(one: id) → id ∈ id where self = one\n\
         fn row_at(at: int) → row ∈ row where self.at = at\n"
    ));
    assert_eq!(found, []);
}

#[test]
fn a_step_that_only_compares_texts_is_decided_whatever_their_letters_are() {
    let found = told(&format!(
        "{ID}enum phase = idle | begun\n\
         enum event = begin {{ one: id, base: id }} | find {{ one: id, base: id }} | end\n\
         record entry {{ phase: phase, at: id?, onto: id?, branch: id }}\n\
         effect mark(one: id, base: id) writes entry.at, entry.onto\n  \
         rule r_mark must then at' := one ∧ onto' := base\n\
         effect move(one: id) writes entry.branch\n  \
         rule r_move must then branch' := one\n\
         machine entries over entry.phase on event initial idle\n  \
         idle on begin {{ @one, @base }} → begun do mark(one, base)\n  \
         begun on begin → stay\n  \
         begun on find {{ @one, @base }}\n    \
         | at ≠ one ∨ onto ≠ base → stay\n    \
         | branch = one → idle do move(base)\n    \
         | else → stay\n  \
         idle on find → stay\n  \
         idle, begun on end → idle\n"
    ));
    let errors = found.iter().filter(|(code, _)| code != "flows.unbrought");
    assert_eq!(errors.collect::<Vec<_>>(), Vec::<&(String, String)>::new());
}

#[test]
fn a_type_of_texts_that_reads_a_var_is_read_at_each_moment() {
    let found = told(
        "enum phase = idle | done\nenum event = go\nrecord desk { phase: phase, note: text }\n\
         var held: set[text]\ntype known = text where self ∈ held\n\
         effect swap writes held\n  rule r_swap must then held' := { \"b\" }\n\
         machine desks over desk.phase on event initial idle terminal done\n  \
         idle on go → done do swap\n  \
         rule r_note must then note ∈ known ∧ \"c\" ∉ held\n",
    );
    let errors = found.iter().filter(|(code, _)| code != "flows.unbrought");
    let codes: Vec<&str> = errors.map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["steps.breaks"], "{found:?}");
}

#[test]
fn what_the_letters_of_a_text_decide_is_shown_and_a_break_names_texts_of_the_type() {
    let of = |rule: &str| told(&format!("{ID}rule r_ids must then {rule}\n"));
    assert_eq!(of("∀ a ∈ id · length(a) = 8"), []);
    // A few texts of the type stand for all of them only where a break is sought.
    for rule in [
        "∀ a, b ∈ id · a = b",
        "∀ a, b, c, d, e ∈ id · a ∈ { b, c, d, e } ∨ b ∈ { c, d, e } ∨ c ∈ { d, e } ∨ d = e",
    ] {
        let found = of(rule);
        let [(code, words)] = &found[..] else {
            panic!("one break of {rule}, not {found:?}");
        };
        assert_eq!(code, "steps.breaks", "{words}");
        let named = words.split('"').skip(1).step_by(2);
        let is_id =
            |one: &str| one.len() == 8 && one.chars().all(|c| "0123456789abcdef".contains(c));
        assert!(
            named.clone().count() > 1 && named.clone().all(is_id),
            "{words}"
        );
    }
}

/// A function that takes names hands them on as the values another takes. Evaluation answers the
/// rules about `n = 1`, and the solver those about every `n`.
#[test]
fn a_name_is_read_as_its_value_wherever_a_type_holds_it() {
    for (names, of, given, body, sum) in [
        (
            "list[NAME[row]]",
            "list[row]",
            "[one, two]",
            "sum r ∈ x · r.at",
            9,
        ),
        (
            "NAME[row]?",
            "row?",
            "two",
            "match x | none → 0 | @r → r.at",
            5,
        ),
        (
            "(NAME[row], int)",
            "(row, int)",
            "(one, 2)",
            "match x | (@r, @more) → r.at + more",
            6,
        ),
        (
            "map[text, NAME[row]]",
            "map[text, row]",
            "{ \"a\": one }",
            "match lookup(x, \"a\") | none → 0 | @r → r.at",
            4,
        ),
        (
            "box[NAME[row]]",
            "box[row]",
            "box { held = two }",
            "x.held.at",
            5,
        ),
        (
            "NAME[row] ∪ int",
            "row ∪ int",
            "chosen",
            "match x | ∈ int → 1 | @r → r.at",
            4,
        ),
    ] {
        let more = sum + 1;
        let found = super::binders::found(&format!(
            "record row {{ at: int }}\nrow one {{ at = 4 }}\nrow two {{ at = 5 }}\n\
             const chosen: NAME[row] = one\nrecord box[T] {{ held: T }}\n\
             fn total(x: {of}, n: int) → int = ({body}) + n\n\
             fn through(x: {names}, n: int) → int = total(x, n)\n\
             fn stated(n: int) → int = through({given}, n)\n  \
             rule r_at_one must then through({given}, 1) = {more}\n  \
             rule r_not_at_one must then through({given}, 1) = {sum}\n  \
             rule r_at_each must then result = {sum} + n\n  \
             rule r_not_at_each must then result = {sum}\n"
        ));
        let breaks = super::binders::breaking(&["r_not_at_one", "r_not_at_each"]);
        assert_eq!(found, breaks, "{names}");
    }
}

/// Two names of equal values are two members of a set of names and one member of the set of their
/// values, by its length and by a count. Evaluation answers this of the names that are written,
/// and the solver of any two.
#[test]
fn names_of_equal_values_are_one_member_of_the_set_of_values() {
    let found = super::binders::found(
        "record row { at: int }\nrow one { at = 4 }\nrow two { at = 4 }\n\
         fn rows_of(x: set[NAME[row]]) → set[row] = x\n\
         fn names_in(x: set[NAME[row]]) → int = length(x)\n\
         fn rows_in(x: set[NAME[row]]) → int = length(rows_of(x))\n\
         fn fours_in(x: set[NAME[row]]) → int = count r ∈ rows_of(x) · r.at = 4\n\
         fn known(n: int) → int = 0\n  \
         rule r_two_names must then names_in({ one, two }) = 2\n  \
         rule r_one_row must then rows_in({ one, two }) = 1\n  \
         rule r_one_four must then fours_in({ one, two }) = 1\n  \
         rule r_two_rows must then rows_in({ one, two }) = 2\n  \
         rule r_two_fours must then fours_in({ one, two }) = 2\n\
         fn asked(x: NAME[row], y: NAME[row]) → int = 0\n  \
         rule r_any_two_names must when x ≠ y then names_in({ x, y }) = 2\n  \
         rule r_any_one_row must when x.at = y.at then rows_in({ x, y }) = 1\n  \
         rule r_any_one_four must when x.at = 4 ∧ y.at = 4 then fours_in({ x, y }) = 1\n  \
         rule r_any_two_rows must when x ≠ y then rows_in({ x, y }) = 2\n  \
         rule r_any_two_fours must when x ≠ y ∧ x.at = 4 ∧ y.at = 4 then fours_in({ x, y }) = 2\n",
    );
    let mut not_shown = super::binders::breaking(&["r_two_rows", "r_two_fours"]);
    let undecided = StepsCode::Undecided.declared();
    not_shown.extend(["r_any_two_rows", "r_any_two_fours"].map(|rule| (undecided, rule.into())));
    assert_eq!(found, not_shown);
}

/// The name of a declared value that is written beside a name is that name, so a map by names is
/// read at the name that is written, and not at its value.
#[test]
fn a_name_written_beside_a_name_is_the_name_and_not_its_value() {
    let found = super::binders::found(
        "record row { at: int }\nrow one { at = 4 }\nrow two { at = 4 }\n\
         const held: map[NAME[row], int] = { one: 1, two: 2 }\n\
         const only: set[NAME[row]] = { one }\n\
         fn known(n: int) → int = 0\n  \
         rule r_one must then lookup(held, one) = 1\n  \
         rule r_two must then lookup(held, two) = 2\n  \
         rule r_not_two must then lookup(held, one) = 2\n  \
         rule r_out must then two ∉ only\n  \
         rule r_not_in must then two ∈ only\n\
         fn asked(m: map[NAME[row], int], s: set[NAME[row]], x: NAME[row]) → int = 0\n  \
         rule r_is must when one = x then x = one\n  \
         rule r_at_the_name must when x = one ∧ lookup(m, x) = 3 then lookup(m, one) = 3\n  \
         rule r_in_the_set must when x = one ∧ x ∈ s then one ∈ s\n\
         fn any_map(m: map[NAME[row], int]) → int = 0\n  \
         rule r_at_another must when lookup(m, one) = 3 then lookup(m, two) = 3\n\
         fn any_set(s: set[NAME[row]]) → int = 0\n  \
         rule r_another_in must when one ∈ s then two ∈ s\n",
    );
    let breaks = ["r_not_two", "r_not_in", "r_at_another", "r_another_in"];
    assert_eq!(found, super::binders::breaking(&breaks));
}

/// What stands beside a written name may be written before it or after it, inside a list as
/// inside a call. Two names of equal values are told apart in each place.
#[test]
fn a_written_name_is_the_name_wherever_a_name_stands_beside_it() {
    let places = [
        "one = x",
        "[one] = [x]",
        "[x] = [one]",
        "{ one: 1 } = { x: 1 }",
        "one ∈ { x }",
        "x ∈ { one }",
        "length({ one, x }) = 1",
        "length({ x, one }) = 1",
        "(one, 1) = (x, 1)",
        "[one] ++ xs = [x] ++ xs",
        "({ one } ∪ { x }) = { x }",
        "(match n | 0 → one | _ → x) = x",
        "same(one, x)",
        "same(x, one)",
        "holds(x, [(one, 1)])",
        "alike(pair { a = one, b = x })",
        "alike(pair { a = x, b = one })",
        "lookup({ one: 1, two: 2 }, x) = 1",
    ];
    let asked = places.iter().enumerate().map(|(at, place)| {
        format!(
            "fn at_{at}(x: NAME[row], xs: list[NAME[row]], n: int) → bool = {place}\n  \
             rule r_same_{at} must when n = 0 ∧ x = one then result\n  \
             rule r_other_{at} must when n = 0 ∧ x = two then ¬ result\n  \
             rule r_wrong_{at} must when n = 0 ∧ x = two then result\n"
        )
    });
    let found = super::binders::found(&format!(
        "record row {{ at: int }}\nrow one {{ at = 4 }}\nrow two {{ at = 4 }}\n\
         record pair[T] {{ a: T, b: T }}\n\
         fn same[T](a: T, b: T) → bool = a = b\n\
         fn alike[T](both: pair[T]) → bool = both.a = both.b\n\
         fn holds[K, V](key: K, all: list[(K, V)]) → bool = ∃ one_of ∈ all · one_of.0 = key\n{}",
        asked.collect::<String>()
    ));
    let wrong: Vec<String> = (0..places.len())
        .map(|at| format!("r_wrong_{at}"))
        .collect();
    let wrong: Vec<&str> = wrong.iter().map(String::as_str).collect();
    assert_eq!(found, super::binders::breaking(&wrong));
}

/// Where a sum is asked of which an arm is a name, a written name is the name if no arm takes
/// its value, and the value if one does.
#[test]
fn a_written_name_is_the_arm_of_a_sum_that_takes_it() {
    let found = super::binders::found(
        "enum tone = low | high\nrecord row { at: int }\nrow one { at = 4 }\nrow two { at = 4 }\n\
         const beside_a_number: NAME[row] ∪ int = one\n\
         const beside_a_text: NAME[row] ∪ text = one\n\
         const beside_a_tone: NAME[row] ∪ tone = one\n\
         const of_any: NAME ∪ int = one\n\
         const maybe: NAME[row]? = one\n\
         const listed: list[NAME[row] ∪ int] = [one, 3]\n\
         const taken: row ∪ NAME[row] = one\n\
         fn known(n: int) → int = 0\n  \
         rule r_name must then (match beside_a_number | ∈ int → false | @x → x = one)\n  \
         rule r_not_two must then (match beside_a_number | ∈ int → false | @x → x = two)\n  \
         rule r_value must then taken ∈ row\n",
    );
    assert_eq!(found, super::binders::breaking(&["r_not_two"]));
}

/// Two keys that are read as one value and hold different things make no map that says what is
/// held there.
#[test]
fn a_map_whose_keys_are_read_as_one_value_does_not_choose_between_them() {
    let undecided = StepsCode::Undecided.declared();
    let neither = ["r_first", "r_last"].map(|rule| (undecided, rule.to_owned()));
    for (keys, one, two) in [
        ("NAME[row]", "one", "two"),
        (
            "wide",
            "wide { at = 4, more = 1 }",
            "wide { at = 4, more = 2 }",
        ),
    ] {
        let found = super::binders::found(&format!(
            "record row {{ at: int }}\nrecord wide {{ ...row, more: int }}\n\
             row one {{ at = 4 }}\nrow two {{ at = 4 }}\n\
             fn at_four(m: map[row, int]) → int? = lookup(m, row {{ at = 4 }})\n\
             fn through(m: map[{keys}, int]) → int? = at_four(m)\n\
             fn known(n: int) → int = 0\n  \
             rule r_same must then through({{ {one}: 3, {two}: 3 }}) = 3\n  \
             rule r_first must then through({{ {one}: 1, {two}: 2 }}) = 1\n  \
             rule r_last must then through({{ {one}: 1, {two}: 2 }}) = 2\n"
        ));
        assert_eq!(found, neither, "{keys}");
    }
}

#[test]
fn a_name_read_as_a_record_that_its_value_takes_from_is_a_value_of_that_record() {
    let found = told(
        "record row { at: int }\nrecord wide { ...row, more: int }\n\
         wide one { at = 4, more = 1 }\nwide two { at = 4, more = 2 }\n\
         fn row_of(x: NAME[wide]) → row = x\nfn rows_of(x: set[NAME[wide]]) → set[row] = x\n\
         fn same(n: int) → int = length({ row_of(one), row_of(two) })\n  \
         rule r_one must then result = 1\n\
         fn listed(n: int) → int = length(rows_of({ one, two }))\n  \
         rule r_one must then result = 1\n",
    );
    assert_eq!(found, []);
}

#[test]
fn declarations_that_no_value_meets_break_once_where_stated() {
    for (label, text, expected_name) in [
        (
            "free const",
            "const n: int ∈ int where self > 0 ∧ self < 0\n",
            "`a.n`",
        ),
        (
            "const hole",
            "const k: int = ? where result > 0 ∧ result < 0\n",
            "`a.k`",
        ),
        (
            "field default hole",
            "record r { k: int = ? where result > 0 ∧ result < 0 }\n",
            "`a.r.k`",
        ),
        (
            "declared type reused everywhere",
            "type odd = int where self > 0 ∧ self < 0\n\
             effect one → odd\n\
             effect either → odd ∪ text\n\
             interface I\n  op Give() → odd\n\
             record r { f: odd }\n\
             var v: odd\n\
             fn use_it(p: odd) → int = p\n",
            "`a.odd`",
        ),
        (
            "record invariant",
            "record bad { x: int } where x > 0 ∧ x < 0\nvar v: bad\n",
            "`a.bad`",
        ),
        (
            "inline effect result sum arm",
            "effect one → (int where self > 0 ∧ self < 0) ∪ text\n",
            "`a.one`",
        ),
        (
            "inline op result",
            "interface I\n  op Give() → (int where self > 0 ∧ self < 0)\n",
            "`a.I.Give`",
        ),
        (
            "inline var type",
            "var v: (int where self > 0 ∧ self < 0)\n",
            "`a.v`",
        ),
        (
            "inline field type",
            "record r { f: (int where self > 0 ∧ self < 0) }\n",
            "`a.r.f`",
        ),
        (
            "inline param type",
            "fn use_it(p: (int where self > 0 ∧ self < 0)) → int = p\n",
            "`a.use_it.p`",
        ),
    ] {
        let found: Vec<_> = told(text)
            .into_iter()
            .filter(|(code, _)| code != "shapes.unused_hole")
            .collect();
        let [(code, words)] = &found[..] else {
            panic!("{label}: expected one error, got {found:?}");
        };
        assert_eq!(code, "steps.breaks", "{label}: {words}");
        assert!(
            words.contains(expected_name),
            "{label}: expected {expected_name} in {words}"
        );
    }
    let ok: Vec<_> = told(
        "type few = int where self > 0 ∧ self < 9\n\
         record uncited {} where false\n\
         const n: int ∈ int where self > 0 ∧ self < 10\n\
         const k: int = ? where result > 0 ∧ result < 10\n\
         record r { f: few, d: int = ? where result > 0 ∧ result < 10 } where f > 0\n\
         effect one → few ∪ text\n\
         var v: (int where self > 0 ∧ self < 10)\n",
    )
    .into_iter()
    .filter(|(code, _)| code != "shapes.unused_hole")
    .collect();
    assert_eq!(ok, []);
}
