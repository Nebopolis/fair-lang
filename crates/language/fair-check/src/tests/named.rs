//! What `via holds_by` names: rules that show a question in less work, each of
//! which stands in for the body of the function it is under. A name that shows
//! nothing is an error, and none lets a false rule hold.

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

/// The code of each error and warning of `text`.
fn codes(text: &str) -> Vec<String> {
    (found(text).into_iter()).map(|(code, _)| code).collect()
}

/// A queue whose promise a provider keeps by a function that calls itself, which
/// no induction the solver tries reads through: `hint` stands under its
/// definition, and `on` under the promise.
fn queue(on: &str, hint: &str) -> String {
    format!(
        "use std.sets\n\
        interface queue\n  op all() → set[int]\n  op flip() writes this\n\
        rule keeps must when queue.flip then this.all() ⊆ this'.all()\n{on}\
        record listed {{ items: list[int] }}\n  provides queue\n\
        \x20   op all = sets.set_of(this.items)\n    op flip writes items\n{hint}\
        \x20     rule flips must then items' := rev(items)\n\
        fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n\
        \x20 rule keeps_each must then sets.set_of(result) = sets.set_of(xs)\n"
    )
}

#[test]
fn a_provider_keeps_a_promise_by_the_rules_its_definition_names() {
    let bare = found(&queue("", ""));
    let [(code, words)] = bare.as_slice() else {
        panic!("one finding, not {bare:?}");
    };
    assert_eq!(code, "steps.undecided", "{words}");
    assert!(words.contains("via holds_by { rules = { … } }"), "{words}");
    let named = "      via holds_by { rules = { rev.keeps_each } }\n";
    assert_eq!(found(&queue("", named)), []);
}

#[test]
fn a_promise_names_no_rule_of_a_provider() {
    let on = "  via holds_by { rules = { rev.keeps_each } }\n";
    assert_eq!(
        codes(&queue(on, "")),
        ["attrs.no_reason", "steps.undecided"]
    );
}

#[test]
fn a_rule_that_may_be_false_shows_nothing() {
    let wished = |grade: &str| {
        format!(
            "fn same(n: int) → int = n\n  rule is_large {grade} then result ≥ 100\n\
            rule wished must then ∀ n ∈ int · same(n) ≥ 100\n\
            \x20 via holds_by {{ rules = {{ same.is_large }} }}\n"
        )
    };
    assert_eq!(
        codes(&wished("may")),
        ["attrs.no_reason", "steps.breaks", "types.form"]
    );
    let should = codes(&wished("should"));
    assert!(should.contains(&"attrs.no_reason".to_owned()), "{should:?}");
    // The rule it rests on is the one that breaks.
    assert_eq!(codes(&wished("must")), ["steps.breaks"]);
}

#[test]
fn rules_that_rest_on_each_other_show_neither() {
    let text = "fn less(n: int) → int = n - 1\n  rule grows must then result ≥ n\n\
        \x20   via holds_by { rules = { also.grows } }\n\
        fn also(n: int) → int = less(n)\n  rule grows must then result ≥ n\n\
        \x20   via holds_by { rules = { less.grows } }\n";
    let two = |code: &'static str| [code, code];
    assert_eq!(
        codes(text),
        [two("attrs.no_reason"), two("steps.breaks")].concat()
    );
}

#[test]
fn a_rule_under_no_function_is_no_reason() {
    let text = "fn up(n: int) → int = n + 1\nrule free must then ∀ n ∈ int · up(n) > n\n\
        rule from_free must then ∀ n ∈ int · up(n) ≥ n\n  via holds_by { rules = { free } }\n";
    assert_eq!(codes(text), ["attrs.no_reason"]);
}

#[test]
fn a_value_that_a_call_does_not_take_is_an_error_at_that_call_alone() {
    let text = "type pos = int where self ≥ 1\n\
        fn up(n: pos) → int = n + 1\n  rule took must then n ≥ 1\n\
        fn asks(n: int) → bool = up(n) > 0\n  via holds_by { rules = { up.took } }\n\
        \x20 rule so must then n ≥ 1 ∨ ¬ result\n    via holds_by { rules = { up.took } }\n";
    assert_eq!(codes(text), ["types.refinement"]);
}

#[test]
fn a_false_rule_that_names_a_true_one_breaks_by_every_body() {
    let text = "fn twice(n: int) → int = n + n\n  rule grows must then n < 0 ∨ result ≥ n\n\
        rule r must then ∀ n ∈ int · twice(n) ≥ n\n  via holds_by { rules = { twice.grows } }\n";
    assert_eq!(codes(text), ["steps.breaks"]);
}

#[test]
fn a_true_rule_that_names_too_little_holds_by_every_body() {
    let text = "fn twice(n: int) → int = n + n\n  rule grows must then n < 0 ∨ result ≥ n\n\
        rule r must then ∀ n ∈ int · twice(n) = 2 × n\n  via holds_by { rules = { twice.grows } }\n";
    assert_eq!(found(text), []);
}

#[test]
fn a_type_is_not_shown_by_the_type_of_a_body_that_rests_on_it() {
    let text = "type pos = int where self ≥ 1\n\
        fn odd(n: (int where self ≥ 0)) → pos = match n | 0 → 0 | _ → even(n - 1)\n\
        fn even(n: (int where self ≥ 0)) → pos = match n | 0 → 0 | _ → odd(n - 1)\n";
    assert_ne!(codes(text), Vec::<String>::new());
}

#[test]
fn a_type_that_a_body_does_not_keep_is_an_error_at_that_body_alone() {
    let text = "fn low(n: int) → (int where self ≥ 0) = n\n  rule same must then result = n\n\
        rule r must then ∀ n ∈ int · low(n) ≥ 0\n  via holds_by { rules = { low.same } }\n";
    assert_eq!(codes(text), ["types.refinement"]);
}

#[test]
fn a_type_that_a_named_rule_shows_is_taken_where_a_rule_only_mentions_the_call() {
    let raw = "type pos = int where self ≥ 1\ntype nat = int where self ≥ 0\n\
        fn raw(n: nat) → int = match n | 0 → 1 | _ → raw(n - 1) + 1\n\
        \x20 rule is_large must then result ≥ 1\n";
    let of_a_function = "fn size(n: nat) → pos = raw(n)\n\
        \x20 via holds_by { rules = { raw.is_large } }\n\
        fn same(n: nat) → int = n\n  rule is_up must then size(n) + result ≥ 1\n";
    let of_an_op = "record box { n: nat }\n  op size(self) → pos = raw(self.n)\n\
        \x20   via holds_by { rules = { raw.is_large } }\n\
        fn same(b: box) → int = b.n\n  rule is_up must then b.size() + result ≥ 1\n";
    for sized in [of_a_function, of_an_op] {
        assert_eq!(found(&format!("{raw}{sized}")), []);
    }
}

/// At another input a call gives what no type says, which would show any rule there.
#[test]
fn a_type_is_taken_of_the_inputs_alone_that_the_function_takes() {
    let text = "type pos = int where self ≥ 1\ntype nat = int where self ≥ 0\n\
        fn size(n: nat) → pos = match n < 0 | true → -5 | false → (match n | 0 → 1 | _ → size(n - 1))\n\
        fn same(n: int) → int = n\n  rule is_large must then n ≥ 0 ⇒ size(n) ≥ 1\n\
        fn asks(n: int) → int = same(n)\n  rule is_up must then n ≥ 0\n\
        \x20   via holds_by { rules = { same.is_large } }\n\
        fn is_sized(n: int) → bool = n ≥ 0 ∧ size(n) ≥ 1\n  rule is_up must then n ≥ 0\n";
    assert_eq!(codes(text), ["steps.breaks", "steps.breaks"]);
}

/// A function that breaks `result ≥ 1` at a sum of two cubes alone, which no
/// reading of its body finds.
const HARD: &str = "record two { a: int, b: int }\n\
    fn cubes(p: two) → int = p.a × p.a × p.a + p.b × p.b × p.b\n\
    fn hard(p: two) → int = match cubes(p) = 87539319 | true → 0 | false → 1\n";

#[test]
fn a_law_and_the_rule_that_shows_it_do_not_show_each_other() {
    let law = "fn big(p: two) → bool = part(p) ≥ 1\n  via law\n\
        \x20 via holds_by { rules = { part.big } }\n";
    let stated = "fn open(p: two) → int\n\
        rule big must then ∀ p ∈ two · part(p) + open(p) ≥ 1 + open(p)\n\
        \x20 via holds_by { rules = { part.big } }\n";
    for (says, given) in [
        ("result ≥ 1", law),
        ("result + open(p) ≥ 1 + open(p)", stated),
    ] {
        let part = format!("fn part(p: two) → int = hard(p)\n  rule big must then {says}\n");
        let codes = codes(&format!("{HARD}{part}{given}"));
        // Whether the law holds, or fits what else is stated, is left undecided.
        let undecided = ["steps.undecided", "steps.stated_undecided"];
        assert!(
            codes.iter().any(|code| undecided.contains(&code.as_str())),
            "{codes:?}"
        );
    }
}

#[test]
fn a_promise_does_not_show_the_rule_that_shows_it() {
    let provider = |hint: &str| {
        format!(
            "interface sized\n  op size(p: two) → (int where self ≥ 1)\n\
            record box {{ x: int }}\n  provides sized\n    op size = part(this, p)\n{hint}\
            {HARD}fn part(one: sized, p: two) → int = hard(p)\n\
            \x20 rule big must then one.size(p) ≥ 1\n"
        )
    };
    let hint = "via holds_by { rules = { part.big } }\n";
    let law = "fn big(it: box, p: two) → bool = part(it, p) ≥ 1\n  via law\n";
    // The definition cannot name the rule, which holds by what the definition has to show.
    let named = codes(&provider(&format!("      {hint}")));
    assert_eq!(named, ["attrs.no_reason", "types.undecided"]);
    // A law can, and is then not given to the definition.
    let by_law = codes(&format!("{}{law}  {hint}", provider("")));
    assert_eq!(by_law, ["types.undecided"]);
}

#[test]
fn a_law_and_a_named_rule_may_rest_on_a_promise_that_they_do_not_show() {
    let text = "interface sized\n  op size(n: int) → (int where self ≥ 1)\n\
        record box { x: int }\n  provides sized\n    op size = 1 + abs(n)\n\
        fn more(one: sized, n: int) → int = one.size(n) + 1\n  rule grows must then result ≥ 2\n\
        fn large(one: sized, n: int) → bool = more(one, n) ≥ 2\n  via law\n\
        \x20 via holds_by { rules = { more.grows } }\n";
    assert_eq!(found(text), []);
    // A value the promise allows breaks one that asks more than it.
    let more = codes(&text.replace("≥ 2", "≥ 5"));
    assert_eq!(more, ["steps.breaks"]);
    // A type may, too, but where a definition that keeps the promise reads what is of it.
    let kept = "fn kept(one: sized, n: int) → (int where self ≥ 2) = more(one, n)\n\
        \x20 via holds_by { rules = { more.grows } }\n";
    assert_eq!(found(&format!("{text}{kept}")), []);
    let round = "record ring { of: sized }\n  provides sized\n    op size = kept(this.of, n) - 1\n";
    let round = codes(&format!("{text}{kept}{round}"));
    assert!(round.contains(&"attrs.no_reason".to_owned()), "{round:?}");
}

/// A fact rests on nothing, so what shows another rule may rest on it, whether the
/// design says it or the outside world does.
#[test]
fn a_law_and_a_named_rule_rest_on_what_is_given() {
    let shares = |source: &str, least: u8| {
        let most = least + 1;
        format!(
            "use std.observed\ncomponent bank\n  via observed.outside\n\
            fn share(n: int) → int ∈ int where self ≤ 100\n\
            rule a_share must then ∀ n ∈ int · share(n) ≥ 1\n{source}\
            fn both(n: int) → int = share(n) + share(n + 1)\n\
            \x20 rule is_least must then result ≥ {least}\n\
            fn more(n: int) → int = both(n) + 1\n\
            \x20 rule is_more must then result ≥ {most}\n\
            \x20   via holds_by {{ rules = {{ both.is_least }} }}\n\
            fn law_of(n: int) → bool = share(n) + share(n) ≥ {least}\n  via law\n"
        )
    };
    for source in [
        "",
        "  via observed.fact { of = bank, source = \"its statutes\" }\n",
    ] {
        assert_eq!(found(&shares(source, 2)), []);
        // What rests on a rule that breaks is told at that rule.
        let broken = codes(&shares(source, 3));
        assert_eq!(broken, ["steps.breaks", "steps.breaks"]);
    }
}

#[test]
fn an_induction_takes_no_rule_that_names_one_of_the_same_recursion() {
    // `one` takes `two` at a longer value, where `two` would take `one` back by induction.
    let text = "enum nat = zero | next { after: nat }\n\
        fn down(p: two, n: nat) → int = match n | nat.zero → hard(p) | nat.next { @after } → down(p, after)\n\
        \x20 rule one must then down(p, n) ≥ 1 ∨ down(p, nat.next { after = n }) < 0\n\
        \x20   via holds_by { rules = { down.two } }\n\
        \x20 rule two must then (match n | nat.zero → true | nat.next { @after } → down(p, after) ≥ 1 ∨ result < 0)\n";
    assert_eq!(codes(&format!("{HARD}{text}")), ["steps.undecided"]);
}

#[test]
fn a_rule_is_no_induction_where_only_its_own_statement_comes_back_to_the_function() {
    let text = "fn one(n: int) → int = 1\n\
        \x20 rule is_two must then again(n) = 2\n\
        fn again(n: int) → int = one(n)\n";
    assert_eq!(codes(text), ["steps.breaks"]);
}

#[test]
fn a_type_or_a_promise_does_not_show_itself() {
    // Each is false at one far value, and says so of a call that no body makes.
    let by_type = "type pos = int where self ≥ 1\n\
        fn part(p: two) → pos = raw(p)\nHINT\
        fn raw(p: two) → int = hard(p)\n  rule same must then part(p) = result\n";
    let hinted = by_type.replace("HINT", "  via holds_by { rules = { raw.same } }\n");
    let by_law =
        by_type.replace("HINT", "") + "fn linked(p: two) → bool = raw(p) = part(p)\n  via law\n";
    let by_promise = "interface sized\n  op size(p: two) → int\n\
        rule large must when sized.size then answer ≥ 1 ∧ answer := this.size(p)\n\
        record box { x: int }\n  provides sized\n    op size = hard(p)\n";
    for (text, code) in [
        (hinted.as_str(), "types.undecided"),
        (by_law.as_str(), "types.undecided"),
        (by_promise, "steps.undecided"),
    ] {
        assert_eq!(codes(&format!("{HARD}{text}")), [code], "{text}");
    }
}

#[test]
fn a_type_that_comes_back_to_itself_shows_nothing() {
    // Each but the last is false at one far value, and the last is of a value that no call gives.
    let over_two_functions = "fn part(p: two) → pos = raw(p)\n\
        \x20 via holds_by { rules = { raw.is_large } }\n\
        fn whole(p: two) → pos = part(p)\n\
        fn raw(p: two) → int = hard(p)\n  rule is_large must then result ≥ 1 ∨ whole(p) < 1\n";
    let over_two_rules = "fn part(p: two) → pos = raw(p)\n\
        \x20 via holds_by { rules = { raw.is_large } }\n\
        fn deep(p: two) → int = hard(p)\n  rule is_large must then result ≥ 1 ∨ part(p) < 1\n\
        fn raw(p: two) → int = deep(p)\n  rule is_large must then result ≥ 1\n\
        \x20   via holds_by { rules = { deep.is_large } }\n";
    let by_a_condition = "type good = two where part(self) ≥ 1 ⇔ hard(self) ≥ 1\n\
        fn given_so(p: two) → good = p\n\
        fn part(p: two) → pos = hard(given_so(p))\n";
    let by_an_answer = "fn open(p: two) → int\n\
        \x20 rule is_hard must then result = hard(p) ∧ part(p) ≥ 1\n\
        \x20 via met_by { answer = hard(p) }\n\
        fn part(p: two) → pos = open(p)\n";
    let by_a_default = "fn one_two(n: int) → two\n\
        record held { n: int, top: pos = part(one_two(1)) }\n\
        fn made(n: int) → held = held { n }\n\
        fn part(p: two) → pos = match p = one_two(1) | true → made(1).top | false → 1\n";
    for (text, code) in [
        (over_two_functions, "types.undecided"),
        (over_two_rules, "steps.undecided"),
        (by_a_condition, "types.undecided"),
        (by_an_answer, "steps.undecided"),
        (by_a_default, "types.undecided"),
    ] {
        let codes = codes(&format!("{HARD}type pos = int where self ≥ 1\n{text}"));
        assert!(codes.iter().any(|one| one == code), "{codes:?} of {text}");
    }
}

/// `kept` says that what it takes is no less than 0, so a rule that passes it a value says that
/// of the value. Each such rule is false, and would hold of any value that `kept` takes.
#[test]
fn what_shows_that_a_call_takes_a_value_does_not_rest_on_what_the_call_gives() {
    let by_a_named_rule = "fn up(n: int) → int = n + 1\n\
        \x20 rule large must then result ≥ 0 ∧ of_up(n) > n\n\
        fn of_up(n: int) → int = kept(up(n))\n  via holds_by { rules = { up.large } }\n";
    let by_a_contract = "fn some(n: int) → int\n  rule fits must then kept(of_some(n)) ≥ 0\n\
        \x20   via holds_by { rules = { of_some.large } }\n\
        fn of_some(n: int) → int = some(n)\n  rule large must then result ≥ 0\n";
    let by_a_promise = "interface less\n  op one(x: int) → int\n\
        rule fits must when less.one then kept(this.one(x)) ≥ 0\n\
        record by_five { n: int }\n  provides less\n    op one = x - 5\n";
    for (text, code) in [
        (by_a_named_rule, "steps.breaks"),
        (by_a_contract, "steps.undecided"),
        (by_a_promise, "steps.undecided"),
    ] {
        let kept = "type nat = int where self ≥ 0\n\
            fn kept(x: nat) → int\n  rule same must then result = x ∧ result ≥ 0\n";
        let codes = codes(&format!("{kept}{text}"));
        assert!(codes.iter().any(|one| one == code), "{codes:?} of {text}");
    }
}

/// Without an induction, which only a function that calls itself has, no body here says what
/// `again` holds.
#[test]
fn a_rule_is_told_what_another_says_of_the_same_result() {
    let told = found(
        "use std.sets\n\
         fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n\
         \x20 rule keeps_each must then sets.set_of(result) = sets.set_of(xs)\n\
         fn again(xs: list[int]) → list[int] = rev(rev(xs))\n\
         \x20 rule keeps_each must then sets.set_of(result) = sets.set_of(xs)\n\
         \x20   via holds_by { rules = { rev.keeps_each } }\n\
         \x20 rule holds_no_other must then ∀ one ∈ result · one ∈ xs\n\
         \x20   via holds_by { rules = { again.keeps_each } }\n",
    );
    assert!(told.is_empty(), "{told:?}");
}

/// Each condition on an answer that no body gives is asked of that answer, so none shows
/// another.
#[test]
fn a_condition_on_an_answer_is_no_reason_for_another() {
    let of = |body: &str| {
        found(&format!(
            "fn half(n: int) → int{body}\n\
             \x20 rule is_no_more must when n ≥ 0 then result ≤ n\n\
             \x20 rule is_little_more must when n ≥ 0 then result ≤ n + 1\n\
             \x20   via holds_by {{ rules = {{ half.is_no_more }} }}\n"
        ))
    };
    let stated = of("");
    assert!(
        (stated.iter()).any(|(_, words)| words.contains("a function with no body")),
        "{stated:?}"
    );
    let given = of(" = n - 1");
    assert!(given.is_empty(), "{given:?}");
}

#[test]
fn a_goal_takes_no_private_rule_of_another_folder_by_itself_or_via_holds_by() {
    let check_files = |files: &[(&str, &str)]| -> Vec<(String, String)> {
        let design = Design::load_files(files);
        let checked = design.checked();
        checked
            .findings()
            .map(|shown| {
                (
                    shown.code().to_string(),
                    Plainly(&shown.message()).to_string(),
                )
            })
            .collect()
    };

    // Standalone rule: private is not assumed across folders, pub rule is.
    let use_pick = "fn use_pick(x: int) → int = sub.pick(x)\n  rule r_use must then result > 0\n";
    let priv_sub = "pub fn pick(x: int) → int\nrule r_pos must then ∀ x ∈ int · pick(x) > 0\n";
    let pub_sub = "pub fn pick(x: int) → int\npub rule r_pos must then ∀ x ∈ int · pick(x) > 0\n";
    let priv_out = check_files(&[("sub/a.fair", priv_sub), ("b.fair", use_pick)]);
    assert_eq!(
        priv_out.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(),
        ["steps.breaks"],
        "{priv_out:?}"
    );
    assert_eq!(
        check_files(&[("sub/a.fair", pub_sub), ("b.fair", use_pick)]),
        []
    );

    // When the callee has a weaker contract, a private standalone rule neither proves
    // the caller's stronger claim nor suppresses its counterexample.
    let contracted_priv = "pub fn pick(x: int) → int\n  rule r_ge must then result ≥ 0\n\
                           rule r_pos must then ∀ x ∈ int · pick(x) > 0\n";
    let contracted_pub = "pub fn pick(x: int) → int\n  rule r_ge must then result ≥ 0\n\
                          pub rule r_pos must then ∀ x ∈ int · pick(x) > 0\n";
    let breaks_out = check_files(&[("sub/a.fair", contracted_priv), ("b.fair", use_pick)]);
    assert_eq!(
        breaks_out
            .iter()
            .map(|(c, _)| c.as_str())
            .collect::<Vec<_>>(),
        ["steps.breaks"],
        "{breaks_out:?}"
    );
    assert_eq!(
        check_files(&[("sub/a.fair", contracted_pub), ("b.fair", use_pick)]),
        []
    );

    // A rule under a `pub` declaration is exported with it and usable across folders.
    let under_pub_sub = "pub fn pick(x: int) → int\n  rule r_pos must then result > 0\n";
    assert_eq!(
        check_files(&[("sub/a.fair", under_pub_sub), ("b.fair", use_pick)]),
        []
    );

    // `via holds_by` naming a private rule of another folder is a private-name error at that name.
    let sub_fn = "fn helper(x: int) → int = x + 1\n  rule r_priv must then result > x\n\
                  pub fn bump(x: int) → int = helper(x)\n  rule r_pub must then result > x\n\
                  rule r_alone must then ∀ x ∈ int · bump(x) > x\n";
    let holds_priv = "fn caller(x: int) → int = sub.bump(x)\n  \
                      rule r_call must then result > x\n    \
                      via holds_by { rules = { sub.helper.r_priv } }\n";
    let holds_alone = "fn caller(x: int) → int = sub.bump(x)\n  \
                       rule r_call must then result > x\n    \
                       via holds_by { rules = { sub.r_alone } }\n";
    let holds_pub = "fn caller(x: int) → int = sub.bump(x)\n  \
                     rule r_call must then result > x\n    \
                     via holds_by { rules = { sub.bump.r_pub } }\n";
    let err = check_files(&[("sub/a.fair", sub_fn), ("b.fair", holds_priv)]);
    assert!(
        err.iter()
            .any(|(c, w)| c == "names.private" && w.contains("is not exported")),
        "expected private-name error at `via holds_by`, got {err:?}"
    );
    let err_alone = check_files(&[("sub/a.fair", sub_fn), ("b.fair", holds_alone)]);
    assert!(
        err_alone
            .iter()
            .any(|(c, w)| c == "names.private" && w.contains("is not exported")),
        "expected private-name error at `via holds_by` for standalone rule, got {err_alone:?}"
    );
    assert_eq!(
        check_files(&[("sub/a.fair", sub_fn), ("b.fair", holds_pub)]),
        []
    );
}

#[test]
fn two_private_rules_of_different_folders_that_contradict_each_other_break_and_name_each_other() {
    let check_files = |files: &[(&str, &str)]| -> Vec<(String, String)> {
        let design = Design::load_files(files);
        let checked = design.checked();
        checked
            .findings()
            .map(|shown| {
                (
                    shown.code().to_string(),
                    Plainly(&shown.message()).to_string(),
                )
            })
            .collect()
    };

    let a = "pub fn rate(x: int) → int\n";
    let b = "rule r_one must then ∀ x ∈ int · a.rate(x) = 1\n\
             fn use_it(x: int) → int = a.rate(x)\n  rule r_is must then result = 1\n";
    let c_clash = "rule r_two must then ∀ x ∈ int · a.rate(x) = 2\n\
                   fn use_it(x: int) → int = a.rate(x)\n  rule r_is must then result = 2\n";
    let c_ok = "rule r_two must then ∀ x ∈ int · a.rate(x) = 1\n\
                fn use_it(x: int) → int = a.rate(x)\n  rule r_is must then result = 1\n";

    let clash = check_files(&[("a/x.fair", a), ("b/x.fair", b), ("c/x.fair", c_clash)]);
    assert!(
        clash.iter().any(|(c, w)| {
            c == "steps.breaks" && w.contains("`b.r_one` cannot hold with what `c.r_two` states")
        }),
        "expected b.r_one to break against c.r_two, got {clash:?}"
    );
    assert!(
        clash.iter().any(|(c, w)| {
            c == "steps.breaks" && w.contains("`c.r_two` cannot hold with what `b.r_one` states")
        }),
        "expected c.r_two to break against b.r_one, got {clash:?}"
    );

    assert_eq!(
        check_files(&[("a/x.fair", a), ("b/x.fair", b), ("c/x.fair", c_ok)]),
        []
    );
}
