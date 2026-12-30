//! What `via ends_by` states: a number that each call back to a function makes less, shown
//! with nothing of the functions that it is to show the end of.

use super::Design;
use fair_base::Plainly;

/// Each finding of `text`: its code and its words.
fn told(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        let code = shown.code().to_string();
        assert!(!code.starts_with("parse"), "{text}{words}");
        (code, words)
    });
    each.collect()
}

/// A table whose rows each lead to one of a lesser rank, or to none.
const TABLE: &str = "record table { rank: map[text, int], width: int }\n\
    fn rank_of(t: table, at: text) → int = match lookup(t.rank, at) | none → 0 | @n → n\n\
    fn up(t: table, at: text) → text?\n\
    \x20 rule is_lower must then match result | none → true | @to → 0 ≤ rank_of(t, to) ∧ rank_of(t, to) < rank_of(t, at)\n";

#[test]
fn calls_that_each_make_a_number_less_end_and_the_body_shows_the_rules() {
    let steps = "fn steps(t: table, at: text) → int = match up(t, at) | none → 0 | @to → 1 + steps(t, to)\n\
        \x20 via ends_by { count = rank_of(t, at) }\n\
        \x20 rule is_none must when up(t, at) = none then result = 0\n\
        \x20 rule is_not_below must then result ≥ 0\n";
    let in_turn = "fn walk(t: table, at: text, left: int) → int = match left ≤ 0 \
        | true → (match up(t, at) | none → 0 | @to → walk(t, to, t.width)) \
        | false → walk(t, at, left - 1)\n\
        \x20 via ends_by { count = rank_of(t, at) }\n  via ends_by { count = left }\n\
        \x20 rule is_zero must then result = 0\n";
    let through = "fn steps(t: table, at: text) → int = more(t, at, 1)\n\
        \x20 via ends_by { count = rank_of(t, at) }\n  rule is_not_below must then result ≥ 0\n\
        fn more(t: table, at: text, one: int) → int = match up(t, at) | none → 0 | @to → one + steps(t, to)\n\
        \x20 rule is_not_below must when one ≥ 0 then result ≥ 0\n";
    for text in [steps, in_turn, through] {
        assert_eq!(told(&format!("{TABLE}{text}")), []);
    }
    let broken = told(&format!(
        "{TABLE}{}",
        steps.replace("result = 0", "result = 1")
    ));
    assert!(
        matches!(&broken[..], [(code, _)] if code.starts_with("steps")),
        "{broken:?}"
    );
    let nested = "fn ack(m: int, n: int) → int = match m ≤ 0 | true → n + 1 | false → (\
        match n ≤ 0 | true → ack(m - 1, 1) | false → ack(m - 1, ack(m, n - 1)))\n\
        \x20 via ends_by { count = m }\n  via ends_by { count = n }\n";
    let provided = "interface turns\n  op turn(p: int) → int\n\
        record wheel { x: int }\n  provides turns\n    op turn = turned(this, p) + this.x\n\
        \x20     via ends_by { count = p }\n\
        fn turned(w: wheel, p: int) → int = match p ≤ 0 | true → 0 | false → w.turn(p - 1)\n\
        \x20 via ends_by { count = p }\n";
    let turned = "fn rev(xs: list[int]) → list[int]\n  | [] → []\n  | [@x, ...@rest] → rev(rest) ++ [x]\n\
        \x20 rule is_as_long must then length(result) = length(xs)\n\
        fn from_each_end(xs: list[int]) → int\n  | [] → 0\n  | [@x, ...@rest] → x - from_each_end(rev(rest))\n\
        \x20 via ends_by { count = length(xs) }\n";
    let named = format!("{turned}  via holds_by {{ rules = {{ rev.is_as_long }} }}\n");
    for text in [nested, provided, &named] {
        assert_eq!(told(text), []);
    }
    let unnamed = told(turned);
    assert!(
        matches!(&unnamed[..], [(_, words)] if words.contains("`via holds_by {")),
        "{unnamed:?}"
    );
}

#[test]
fn a_call_that_does_not_make_the_number_less_is_told_with_what_shows_it() {
    let go = |test: &str, args: &str| {
        format!(
            "fn go(n: int) → int = match {test} | true → 0 | false → go({args})\n  via ends_by {{ count = n }}\n"
        )
    };
    let next = "fn go(n: int) → int = match n ≤ 0 | true → 0 | false → next(n - 1)\n\
        \x20 via ends_by { count = n }\nfn next(m: int) → int = go(m)\n";
    let each_way = "fn go(m: int, n: int) → int = match m ≤ 0 ∨ n ≤ 0 | true → 0 | false → go(m - 1, n + 1) + go(m + 1, n - 1)\n\
        \x20 via ends_by { count = m }\n  via ends_by { count = n }\n";
    let not_less = "it is false that the number that `via ends_by` on `a.go` states is less";
    let at = " than before it and at or above zero when `a.go.n` = ";
    for (text, times, parts) in [
        (go("n = 0", "n + 1"), 1, [not_less, at]),
        (go("n = 0", "n - 1"), 1, [not_less, at]),
        (
            go("n = 0", "n"),
            1,
            ["`via ends_by` on `a.go`", " stays as it is"],
        ),
        (
            next.to_owned(),
            1,
            ["call of `a.next`", "State one on `a.next`"],
        ),
        (
            each_way.to_owned(),
            2,
            [
                " as number 1 is less for this call",
                " as number 2 is less for this call",
            ],
        ),
    ] {
        let found = told(&text);
        assert_eq!(found.len(), times, "{text}{found:?}");
        for (code, words) in found {
            assert_eq!(code, "types.recursion");
            assert!(parts.iter().all(|part| words.contains(part)), "{words}");
        }
    }
}

#[test]
fn a_number_that_can_show_no_end_is_an_error() {
    let steps = "record T { total: int }\ninterface I\n  op Add(T) writes input.total\n\
        rule r_adds must when I.Add then input'.total = input.total + 1\n\
        record A { x: int }\n  provides I\n    op Add writes input.total do again(this, input)\n\
        \x20     via ends_by { count = input.total }\n\
        effect again(a: A, t: T) writes t.total do a.Add(t)\n";
    for (text, why) in [
        (
            "fn go(n: int) → int = n\n  via ends_by { count = n }\n",
            "seen to end without a number",
        ),
        (
            "interface I\n  op o(p: int) → int\n    via ends_by { count = p }\n",
            "on the definition of the op",
        ),
        (
            "fn go(n: int) → int = go(n) + 1\n  via ends_by { count = by_go(n) }\nfn by_go(n: int) → int = go(n)\n",
            "calls a function that comes back to it",
        ),
        (steps, "its `do` list makes its calls"),
        (
            "fn go(n: int) → int = go(n) + 1\n  via ends_by { count = \"n\" }\n",
            "a int is asked here",
        ),
    ] {
        let found = told(text);
        let beside = |(code, _): &(String, String)| code == "steps.undecided";
        assert!(
            matches!(&found[..], [(_, words), rest @ ..] if words.contains(why) && rest.iter().all(beside)),
            "{text}{found:?}"
        );
    }
}

/// Each `f` calls itself at 7 with the same 7, and what is false of it there would show that
/// the call is never made.
#[test]
fn nothing_that_rests_on_a_function_shows_that_its_calls_end() {
    let endless = |read: &str| {
        format!(
            "fn f(n: int) → int = match n = 7 | false → 0 | true → (match {read} = 0 | true → 1 | false → f(n + 0) + 1)\n\
            \x20 via ends_by {{ count = n }}\n"
        )
    };
    let same = "fn h(n: int) → int\n  rule same must then result = f(n)\n";
    let at_seven =
        |fault: &str| format!("  rule no must when n = 7 then {fault} = 2 ∧ {fault} = 3\n");
    let of_an_op = endless("b.size(n)").replace("f(n", "f(b, n");
    let local = |ty: &str, holds: &str, arms: &str| {
        format!(
            "type {ty} = int where {holds}\nfn h(n: int) → int\n  rule same must then result = f(7)\n\
            fn f(n: int) → {ty} = match n = 7 | false → h(n) | true → (match f(0) {arms})\n  via ends_by {{ count = n }}\n"
        )
    };
    let more = |name: &str, count: &str| {
        format!(
            "fn {name}(n: int) → nat = match n < 0 | true → 0 | false → {name}(n + 1) + 1\n  via ends_by {{ count = {count}(n) }}\n"
        )
    };
    let nat = "type nat = int where self ≥ 0\n";
    for text in [
        // Its body, by what is stated of a function that no body gives.
        endless("h(n)") + same,
        // What its body shows of a function, a law, a named rule and an op.
        endless("g(n)") + same + "fn g(n: int) → int = h(n)\n" + &at_seven("result"),
        endless("h(n)") + same + "fn no(n: int) = n ≠ 7 ∨ (h(n) = 2 ∧ h(n) = 3)\n  via law\n",
        endless("h(n) + g(n)")
            + "  via holds_by { rules = { g.no } }\n"
            + same
            + "fn g(n: int) → int = 1\n"
            + &at_seven("h(n)"),
        of_an_op.replace("(b, n: int)", "(b: sized, n: int)")
            + "interface sized\n  op size(p: int) → int\n\
            rule no must when sized.size then p ≠ 7 ∨ (answer = 2 ∧ answer = 3)\n\
            record box { x: int }\n  provides sized\n    op size = h(this, p)\n\
            fn h(b: sized, n: int) → int\n  rule same must then result = f(b, n)\n",
        // Its own type, of what a call before gives.
        local("big", "self > 5", "| @y when y < 3 → f(n + 0) + 1 | @z → 1"),
        local(
            "low",
            "self < 0",
            "| @y → f((match y < 0 | true → 0 | false → n + 0)) + 1",
        ),
        // The number, by its own body and by that of another whose number reads it.
        nat.to_owned() + &more("f", "f"),
        nat.to_owned() + &more("f", "g") + &more("g", "f"),
    ] {
        let found = told(&text);
        let ends = ["types.recursion", "attrs.no_count"];
        let is_told = found.iter().any(|(code, _)| ends.contains(&&**code));
        assert!(is_told, "{text}{found:?}");
    }
}
