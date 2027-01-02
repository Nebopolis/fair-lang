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

#[test]
fn a_rule_fixing_a_declared_name_computes_at_it() {
    let base = "record row { at: int }\nrow one { at = 4 }\nrow two { at = 5 }\n\
                fn at_of(name: NAME[row]) → int = name.at\n\
                fn uses(name: NAME[row]) → int = at_of(name)\n";
    let got = found(&format!(
        "{base}  rule r_top must when name = one then result = 4\n"
    ));
    assert!(got.is_empty(), "{got:?}");
    let (code, words) = only(&format!(
        "{base}  rule r_top must when name = one then result = 5\n"
    ));
    assert_eq!(code, "steps.breaks", "{words}");
    assert!(words.contains("one"), "{words}");
}

#[test]
fn a_rule_fixing_a_map_decides_map_type_membership() {
    let base = "fn is_of(x: map[int?, bool]) → bool = x ∈ map[int ∪ text, bool]\n";
    let trues = format!(
        "{base}  rule holds must when x = {{}} then result\n\
         \x20 rule none_there must when x = {{none: true}} then ¬ result\n\
         \x20 rule one_there must when x = {{1: true}} then result\n"
    );
    assert!(found(&trues).is_empty(), "{:?}", found(&trues));
    for wrong in [
        "  rule holds must when x = {} then ¬ result\n",
        "  rule none_there must when x = {none: true} then result\n",
        "  rule one_there must when x = {1: true} then ¬ result\n",
    ] {
        let (code, words) = only(&format!("{base}{wrong}"));
        assert_eq!(code, "steps.breaks", "{wrong}: {words}");
    }
}

#[test]
fn a_rule_fixing_the_count_decides_a_recursive_generic_type_test() {
    let base = "type nat = int where self ≥ 0\n\
                fn left[T, U](x: T, y: U, n: nat) → int = (match n > 0 | true → right[U, T](y, x, n - 1) | false → (match x | ∈ int → 1 | _ → 0))\n\
                fn right[T, U](x: T, y: U, n: nat) → int = (match n > 0 | true → left[U, T](y, x, n - 1) | false → (match x | ∈ int → 1 | _ → 0))\n\
                fn asks(n: nat) → int = left[int, text](1, \"a\", n)\n";
    let trues = format!(
        "{base}  rule at_none must when n = 0 then result = 1\n\
         \x20 rule at_one must when n = 1 then result = 0\n"
    );
    assert!(found(&trues).is_empty(), "{:?}", found(&trues));
    for wrong in [
        "  rule at_none must when n = 0 then result = 0\n",
        "  rule at_one must when n = 1 then result = 1\n",
    ] {
        let (code, words) = only(&format!("{base}{wrong}"));
        assert_eq!(code, "steps.breaks", "{wrong}: {words}");
    }
}

#[test]
fn a_generic_sum_arm_coerces_and_tests_at_the_calls_type() {
    let base = "interface sized\n  op size() → int\n\
                record bag { n: int }\n  provides sized\n    op size = this.n\n\
                record sack { n: int }\n\
                fn wide[T](x: (T ∪ bag)) → (T ∪ sized) = x\n\
                fn plain_wide(x: (sack ∪ bag)) → (sack ∪ sized) = x\n";
    let false_design = format!(
        "{base}fn keeps(a: sack) → bool = wide[sack](a) ∈ sack\n  rule r_false must then ¬ result\n\
         fn keeps_plain(a: sack) → bool = plain_wide(a) ∈ sack\n  rule r_false must then ¬ result\n"
    );
    let codes = steps(&false_design);
    assert_eq!(
        codes,
        ["steps.breaks", "steps.breaks"],
        "{:?}",
        found(&false_design)
    );
    let true_design = format!(
        "{base}fn keeps(a: sack) → bool = wide[sack](a) ∈ sack\n  rule r_true must then result\n\
         fn keeps_plain(a: sack) → bool = plain_wide(a) ∈ sack\n  rule r_true must then result\n"
    );
    assert!(found(&true_design).is_empty(), "{:?}", found(&true_design));

    let boxed = "interface sized\n  op size() → int\n\
                 type low = int where self < 10\n\
                 record bag { n: int }\n  provides sized\n    op size = this.n\n\
                 record box[T] { v: T }\n\
                 type ints = box[int]\n  provides sized\n    op size = 1\n\
                 fn is_sized[T](x: (T ∪ bag)) → bool = x ∈ sized\n\
                 fn compares(a: box[int], b: box[low]) → bool = is_sized[box[int]](a) = is_sized[box[low]](b)\n";
    let got = found(&format!(
        "{boxed}  rule r_diff must when a.v = 5 ∧ b.v = 5 then ¬ result\n"
    ));
    assert!(got.is_empty(), "{got:?}");
    let (code, words) = only(&format!(
        "{boxed}  rule r_same must when a.v = 5 ∧ b.v = 5 then result\n"
    ));
    assert_eq!(code, "steps.breaks", "{words}");
}

#[test]
fn a_rule_fixing_a_providers_field_decides_interface_equality() {
    let base = "interface sized\n  op size() → int\n\
                record box { v: int }\n  provides sized\n    op size = 1\n\
                record sizes { k: sized }\n\
                fn size(k: sized) → sizes = sizes { k = k }\n\
                fn at(v: int) → box = box { v = v }\n\
                fn mixed(b: box) → bool = size(at(5)) = size(b)\n";
    let design = format!(
        "{base}  rule r_not must then ¬ result\n\
         \x20 rule r_five must when b.v = 5 then result\n\
         \x20 rule r_four must when b.v = 4 then ¬ result\n"
    );
    let (code, words) = only(&design);
    assert_eq!(code, "steps.breaks", "{words}");
    for wrong in [
        "  rule r_five must when b.v = 5 then ¬ result\n",
        "  rule r_four must when b.v = 4 then result\n",
    ] {
        let (code, words) = only(&format!("{base}{wrong}"));
        assert_eq!(code, "steps.breaks", "{wrong}: {words}");
    }
}

#[test]
fn a_known_generic_provider_dispatches_at_its_concrete_type() {
    let base = "interface sized\n  op size(least: int) → int\n\
                record tree[T] { v: T, kids: list[tree[T]] }\n  provides sized\n\
                \x20   op size = least + (sum k ∈ this.kids · k.size(1))\n\
                fn asks(k: sized, n: int) → int = k.size(n)\n\
                fn at_int(v: int) → tree[int] = tree { v = v, kids = [] }\n\
                fn at_bool(v: bool) → tree[bool] = tree { v = v, kids = [tree { v = v, kids = [] }] }\n";
    let trues = format!(
        "{base}fn known_one(n: int) → int = asks(at_int(3), n)\n  rule r_one_true must then result = n\n\
         fn known_two(n: int) → int = asks(at_bool(true), n)\n  rule r_two_true must then result = n + 1\n"
    );
    assert!(found(&trues).is_empty(), "{:?}", found(&trues));
    for wrong in [
        "fn known_one(n: int) → int = asks(at_int(3), n)\n  rule r_one_false must then result = n + 1\n",
        "fn known_two(n: int) → int = asks(at_bool(true), n)\n  rule r_two_false must then result = n\n",
    ] {
        let (code, words) = only(&format!("{base}{wrong}"));
        assert_eq!(code, "steps.breaks", "{wrong}: {words}");
    }
}

#[test]
fn dependent_inputs_match_patterns_and_partial_fields_compute_whole() {
    // Dependent input b = a + 2 with a fixed, and match pattern fixing fields.
    let dep = "record pair { a: int, b: bool }\n\
               fn total(x: int, y: int) → int = x + y\n\
               \x20 rule r_dep must when y = x + 2 ∧ x = 3 then result = 8\n\
               fn matched(p: pair) → int = p.a + (match p.b | true → 1 | false → 0)\n\
               \x20 rule r_match must when (match p | pair { a = 10, b = true } → true | _ → false) then result = 11\n\
               \x20 rule r_partial must when p.a = 10 then result ≥ 10\n";
    assert!(found(dep).is_empty(), "{:?}", found(dep));
    let (code, words) = only(
        "record pair { a: int, b: bool }\n\
         fn matched(p: pair) → int = p.a + (match p.b | true → 1 | false → 0)\n\
         \x20 rule r_partial_false must when p.a = 10 then result = 10\n",
    );
    assert_eq!(code, "steps.breaks", "{words}");
    // Cyclic equalities (a = b ∧ b = a) leave one free rather than looping, and standalone ∀ rules fix inputs too.
    let cyclic = "fn same(a: bool, b: bool) → bool = a = b\n\
                  \x20 rule r_cyc must when a = b ∧ b = a then result\n\
                  fn double(n: int) → int = n + n\n\
                  rule r_forall must then ∀ n ∈ int · n = 6 ⇒ double(n) = 12\n";
    assert!(found(cyclic).is_empty(), "{:?}", found(cyclic));
}

#[test]
fn an_unread_type_test_on_a_fixed_input_does_not_refuse_the_case() {
    // `b = f[T](a)`: at `a = true`, `b = none` passes `is_of`; at `a = false`,
    // `b = 1` hits `Err(NoValue::Unread(T))` in `is_of` and must not drop out
    // as refused while letting `r_false` pass.
    let by_is_of = "fn f[T](a: bool) → (int ∪ T)? = (match a | true → none | false → 1)\n\
                    fn check[T](a: bool, b: (int ∪ T)?) → bool = a\n\
                    \x20 rule r_false must when b = f[T](a) then result\n";
    let (code, words) = only(by_is_of);
    assert_eq!(code, "steps.breaks", "{words}");

    // Refinement `allows` unreadable at `a = false` (open call), readable at `a = true`.
    let by_allows = "fn open_ok(x: int) → bool\n\
                     type sub = int where (match self > 0 | true → true | false → open_ok(self))\n\
                     fn f(a: bool) → int = (match a | true → 1 | false → 0)\n\
                     fn check(a: bool, b: sub) → bool = a\n\
                     \x20 rule r_false must when b = f(a) then result\n";
    assert_eq!(steps(by_allows), ["steps.breaks"], "{:?}", found(by_allows));
}
