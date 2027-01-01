//! What `x ∈ T` and a case `∈ T` decide, for each way the values of one
//! type are among those of another, what the narrowed value is, and what a
//! type says of a value and of each part of it.

use super::binders::{breaking, found};
use crate::codes::StepsCode;

/// The types the rows test for.
const TYPES: &str = "\
use std.sets { keys }
use std.observed { observed }
interface Sized
  op Size() → int
type small = int where self < 3
type secret
enum hue = red | green | blue
  subset warm = red | blue
record pot { n: int }
  provides Sized
    op Size = n
record lid { ...pot, m: int }
record pair[T] { a: T, b: int }
record dyed { hue: hue.warm, all: list[hue.warm] }
enum box[T] = full { v: T } | empty
";

/// How the values of the type a row reads are among those of the one it tests for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Are {
    /// Some are and some are not.
    Some,
    /// Each one is.
    All,
    /// None is.
    None,
}

/// The type of `x`, the type tested for, how many of its values are of
/// that, and the same said of `x` with no test for a type.
const ROWS: &[(&str, &str, Are, &str)] = &[
    ("int?", "int", Are::Some, "x ≠ none"),
    (
        "int?",
        "small",
        Are::Some,
        "(match x | none → false | @n → n < 3)",
    ),
    (
        "int?",
        "small?",
        Are::Some,
        "(match x | none → true | @n → n < 3)",
    ),
    (
        "hue?",
        "hue.warm",
        Are::Some,
        "(x = hue.red ∨ x = hue.blue)",
    ),
    ("hue?", "hue.warm?", Are::Some, "x ≠ hue.green"),
    ("hue", "hue.warm?", Are::Some, "x ≠ hue.green"),
    ("text?", "text", Are::Some, "x ≠ none"),
    ("pot?", "pot", Are::Some, "x ≠ none"),
    ("secret?", "secret", Are::Some, "x ≠ none"),
    ("Sized?", "Sized", Are::Some, "x ≠ none"),
    ("lid?", "pot", Are::Some, "x ≠ none"),
    ("(int ∪ text)?", "int ∪ text", Are::Some, "x ≠ none"),
    (
        "list[hue]",
        "list[hue.warm]",
        Are::Some,
        "(∀ h ∈ x · h ≠ hue.green)",
    ),
    ("list[int?]", "list[int]", Are::Some, "(∀ n ∈ x · n ≠ none)"),
    (
        "list[int]?",
        "list[small]",
        Are::Some,
        "(match x | none → false | @ns → (∀ n ∈ ns · n < 3))",
    ),
    (
        "list[list[hue]]",
        "list[list[hue.warm]]",
        Are::Some,
        "(∀ hs ∈ x · ∀ h ∈ hs · h ≠ hue.green)",
    ),
    ("set[hue]", "set[hue.warm]", Are::Some, "hue.green ∉ x"),
    ("set[int?]", "set[int]", Are::Some, "none ∉ x"),
    (
        "map[int, hue]",
        "map[int, hue.warm]",
        Are::Some,
        "(∀ k ∈ keys(x) · lookup(x, k) ≠ hue.green)",
    ),
    (
        "map[hue, int]",
        "map[hue.warm, int]",
        Are::Some,
        "hue.green ∉ keys(x)",
    ),
    (
        "(hue, int)",
        "(hue.warm, int)",
        Are::Some,
        "(match x | (@h, _) → h ≠ hue.green)",
    ),
    (
        "(int?, int)",
        "(int, int)",
        Are::Some,
        "(match x | (@n, _) → n ≠ none)",
    ),
    ("pair[hue]", "pair[hue.warm]", Are::Some, "x.a ≠ hue.green"),
    ("pair[int?]", "pair[int]", Are::Some, "x.a ≠ none"),
    (
        "box[hue]",
        "box[hue.warm]",
        Are::Some,
        "(match x | full { v = @v } → v ≠ hue.green | empty → true)",
    ),
    (
        "hue ∪ int",
        "hue.warm",
        Are::Some,
        "(x = hue.red ∨ x = hue.blue)",
    ),
    ("hue ∪ int", "hue.warm ∪ int", Are::Some, "x ≠ hue.green"),
    ("lid", "pot", Are::All, "true"),
    ("pot", "lid", Are::None, "false"),
    ("pot ∪ int", "lid", Are::None, "false"),
    // A provider's value is one of its interface, and no other value is.
    ("pot", "Sized", Are::All, "true"),
    ("pot ∪ int", "Sized", Are::Some, "x ∈ pot"),
    ("pair[pot]", "pair[Sized]", Are::All, "true"),
    ("secret ∪ int", "Sized", Are::None, "false"),
];

/// The two ways to ask whether `x` is of a type.
const WAYS: [(&str, &str); 2] = [
    ("test", "x ∈ TYPE"),
    ("case", "(match x | ∈ TYPE → true | _ → false)"),
];

#[test]
fn a_test_for_a_type_holds_of_the_values_whose_every_part_is_of_it() {
    let mut wrong = Vec::new();
    for (own, asked, are, same) in ROWS {
        for (way, holds) in WAYS {
            let holds = holds.replace("TYPE", asked);
            let text = format!(
                "{TYPES}fn f(x: {own}) → bool = {holds}\n  \
                rule r_same must then result ⇔ {same}\n  \
                rule r_all must then result\n  \
                rule r_none must then ¬result\n"
            );
            let broken: &[&str] = match are {
                Are::Some => &["r_all", "r_none"],
                Are::All => &["r_none"],
                Are::None => &["r_all"],
            };
            let mut found = found(&text);
            // A case no value reaches, or that leaves none for the next, is a finding of the function's own.
            if *are != Are::Some {
                found.retain(|(_, node)| node.starts_with("r_"));
            }
            if found != breaking(broken) {
                wrong.push(format!("a {way} of {own} for {asked}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_known_value_is_tested_as_any_value_is() {
    let green = "pair { a = hue.green, b = 1 }";
    let said = "pair { a = \"s\", b = 1 }";
    let known = [
        ("pair[hue]", green, "pair[hue.warm]", false),
        (
            "pair[hue]",
            "pair { a = hue.red, b = 1 }",
            "pair[hue.warm]",
            true,
        ),
        ("pair[int?]", "pair { a = none, b = 1 }", "pair[int]", false),
        (
            "box[hue]",
            "box.full { v = hue.green }",
            "box[hue.warm]",
            false,
        ),
        ("box[hue]", "box.empty", "box[hue.warm]", true),
        ("hue ∪ int", "hue.red", "hue.warm", true),
        ("hue ∪ int", "hue.green", "hue.warm", false),
        ("list[int?]", "[1, none]", "list[int]", false),
        ("list[int?]", "[1, 2]", "list[int]", true),
        ("ratio", "0.5", "int", false),
        ("ratio", "2", "int", true),
        ("pair[int] ∪ pair[text]", said, "pair[text]", true),
        ("pair[int] ∪ pair[text]", said, "pair[int]", false),
    ];
    let mut wrong = Vec::new();
    for (own, value, asked, is) in known {
        let text = format!(
            "{TYPES}const c: {own} = {value}\n\
            rule r_in must then c ∈ {asked}\n\
            rule r_out must then c ∉ {asked}\n"
        );
        let found = found(&text);
        if found != breaking(&[if is { "r_out" } else { "r_in" }]) {
            wrong.push(format!("{value} of {own} for {asked}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each rule `never_that` is false of a value that both arms of a sum hold. `length(ys) = 40`
/// keeps the search of small values from finding it, so the solver has to.
#[test]
fn two_values_of_a_sum_are_one_where_both_arms_hold_the_value() {
    let of_two = |one: &str, other: &str| {
        format!(
            "{TYPES}fn at_one(x: {one}) → {one} ∪ {other} = x\n\
            fn at_other(x: {other}) → {one} ∪ {other} = x\n\
            fn tells(x: {one}, y: {other}, ys: list[int]) → int = \
            (match at_one(x) = at_other(y) | true → 0 | false → 1)\n\
            \x20 rule never_that must when length(ys) = 40 then result = 1\n"
        )
    };
    let beside_a_parameter = "fn listed[S](x: list[S]) → list[S] ∪ list[int] = x\n\
        \x20 rule never_that must then result ≠ []\n";
    // 15 is no `low`, so it is at the arm of `high` until it is read at `wide`. The order of the
    // arms is that in which the design first names them.
    let widened = |low: &str, wide: &str, value: &str| {
        format!(
            "type low = int where self ≤ 10\ntype wide = int where self ≤ 20\n\
            type high = int where self ≥ 5\n\
            fn named(x: list[wide], y: list[low]) → int = length(x) + length(y)\n\
            record kept[T] {{ v: (list[T] ∪ list[high]) }}\n\
            fn at_high(x: list[high]) → {low} = {value}\n\
            fn widened(x: {low}) → {wide} = x\n\
            fn at_wide(x: list[wide]) → {wide} = {value}\n\
            fn tells(x: list[high], y: list[wide], ys: list[int]) → bool = \
            widened(at_high(x)) = at_wide(y)\n\
            \x20 rule is_same must when x = y then result\n\
            \x20 rule never_that must when length(ys) = 40 ∧ x = y ∧ 15 ∈ x then ¬ result\n"
        )
    };
    let mut wrong = Vec::new();
    for text in [
        of_two("list[text]", "list[int]"),
        of_two("set[text]", "set[int]"),
        of_two("pair[int?]", "pair[int]"),
        of_two("small", "int"),
        beside_a_parameter.to_owned(),
        widened("list[low] ∪ list[high]", "list[wide] ∪ list[high]", "x"),
        widened("kept[low]", "kept[wide]", "kept { v = x }"),
    ] {
        let found = found(&text);
        if found != breaking(&["never_that"]) {
            wrong.push(format!("{text}{found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where one arm of a sum holds every value of another as it is and no test tells the two
/// apart, a value stands at the wider arm in evaluation and in the solver, in either arm order.
#[test]
fn a_wider_interface_stands_at_the_arm_that_holds_all_of_it() {
    let base = "interface Sized\n  op Size() → int\n\
        interface Wider\n  ...Sized\n  op More() → int\n\
        interface Named\n  op Tag() → int\n\
        record box { a: int, b: int }\n  \
        provides Sized\n    op Size = a\n  \
        provides Wider\n    op Size = a\n    op More = b\n  \
        provides Named\n    op Tag = a\n\
        record wrap[T] { v: T }\n\
        enum opt_box[T] = one { v: T } | empty\n";
    let cases = [
        ("list[Sized]", "list[Wider]", "[x]"),
        ("wrap[Sized]", "wrap[Wider]", "wrap { v = x }"),
        ("wrap[Sized?]", "wrap[Wider?]", "wrap { v = x }"),
        ("wrap[Sized?]", "wrap[Wider]", "wrap { v = x }"),
        ("list[Sized?]", "list[Wider?]", "[x]"),
        ("set[wrap[Sized]]", "set[wrap[Wider]]", "{ wrap { v = x } }"),
        ("map[int, Sized]", "map[int, Wider]", "{ 1: x }"),
        ("opt_box[Sized]", "opt_box[Wider]", "opt_box.one { v = x }"),
        ("(int, Sized)", "(int, Wider)", "(1, x)"),
        ("list[Sized ∪ int]", "list[Wider ∪ int]", "[x]"),
        ("list[Sized ∪ int]", "list[Wider]", "[x]"),
        ("list[Sized]", "list[Sized ∩ Named]", "[x]"),
    ];
    let mut wrong = Vec::new();
    for (wide_ty, narrow_ty, make) in cases {
        for (first, second) in [(wide_ty, narrow_ty), (narrow_ty, wide_ty)] {
            let text = format!(
                "{base}\
                 record named {{ p: {first}, q: {second} }}\n\
                 fn wide(x: box) → {narrow_ty} = {make}\n\
                 fn less(x: {narrow_ty}) → {wide_ty} = x\n\
                 fn into(x: {wide_ty}) → {first} ∪ {second} = x\n\
                 fn placed(x: {narrow_ty}) → {first} ∪ {second} = x\n\
                 fn same(x: box, ys: list[int]) → bool = into(less(wide(x))) = placed(wide(x))\n  \
                   rule s_never must when length(ys) = 40 then ¬ result\n  \
                   rule s_always must then result\n\
                 const one: box = box {{ a = 1, b = 2 }}\n\
                 rule k_always must then into(less(wide(one))) = placed(wide(one))\n\
                 rule k_never must then into(less(wide(one))) ≠ placed(wide(one))\n"
            );
            let found = found(&text);
            if found != breaking(&["s_never", "k_never"]) {
                wrong.push(format!("{first} ∪ {second}: {found:?}"));
            }
        }
    }
    // A sum of two interfaces directly inside a record, in either arm order.
    for (first, second) in [("Sized", "Wider"), ("Wider", "Sized")] {
        let text = format!(
            "{base}\
             record named {{ p: {first}, q: {second} }}\n\
             fn wide(x: box) → Wider = x\n\
             fn less(x: Wider) → Sized = x\n\
             fn into(x: Sized) → {first} ∪ {second} = x\n\
             fn placed(x: Wider) → {first} ∪ {second} = x\n\
             fn same(x: box, ys: list[int]) → bool = \
               wrap {{ v = into(less(wide(x))) }} = wrap {{ v = placed(wide(x)) }}\n  \
               rule s_never must when length(ys) = 40 then ¬ result\n  \
               rule s_always must then result\n"
        );
        let found = found(&text);
        if found != breaking(&["s_never"]) {
            wrong.push(format!("wrap[{first} ∪ {second}]: {found:?}"));
        }
    }
    // A sum with a third unrelated arm keeps [] at the first arm while merging Wider into Sized.
    for (first, second, third) in [
        ("list[Wider]", "list[int]", "list[Sized]"),
        ("list[Sized]", "list[int]", "list[Wider]"),
        ("list[int]", "list[Wider]", "list[Sized]"),
    ] {
        let text = format!(
            "{base}\
             record named {{ a: {first}, b: {second}, c: {third} }}\n\
             fn wide(x: box) → list[Wider] = [x]\n\
             fn less(x: list[Wider]) → list[Sized] = x\n\
             fn into(x: list[Sized]) → {first} ∪ {second} ∪ {third} = x\n\
             fn placed(x: list[Wider]) → {first} ∪ {second} ∪ {third} = x\n\
             fn same(x: box, ys: list[int]) → bool = into(less(wide(x))) = placed(wide(x))\n  \
               rule s_never must when length(ys) = 40 then ¬ result\n  \
               rule s_always must then result\n"
        );
        let found = found(&text);
        if found != breaking(&["s_never"]) {
            wrong.push(format!("{first} ∪ {second} ∪ {third}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `low` is the first arm that fits but for its refinement, and the value given is none.
#[test]
fn a_value_is_not_held_at_an_arm_whose_refinement_it_breaks() {
    let placed = |of: &str, sum: &str, other: &str, value: &str| {
        format!(
            "type low = int where self ≤ 10\ntype high = int where self ≥ 5\n\
            type wide = int where self ≤ 20\nfn placed(x: {of}) → {sum} = x\n\
            fn tells(x: {of}) → bool = placed(x) = {other}\n\
            \x20 rule never_that must when x = {value} then result\n"
        )
    };
    for text in [
        placed("wide", "low ∪ wide", "6", "15"),
        placed("list[low]", "list[high] ∪ list[wide]", "[]", "[1]"),
    ] {
        assert_eq!(found(&text), breaking(&["never_that"]), "{text}");
    }
}

/// Read as the first arm, each value is another one, which has less: `b` may differ where `a`
/// does not.
#[test]
fn a_value_stays_at_its_own_arm_beside_one_that_reads_it_as_another_value() {
    let types = "record base { a: int }\ninterface Sized\n  op Size() → int\n\
        interface Wider\n  ...Sized\n  op More() → int\ninterface Named\n  op Tag() → int\n\
        record ext { ...base, b: int }\n  provides Sized\n    op Size = a\n\
        \x20 provides Wider\n    op Size = a\n    op More = a\n  provides Named\n    op Tag = a\n\
        record held[T] { it: T }\n";
    let mut wrong = Vec::new();
    for (less, form, value) in [
        ("base", "_", "x"),
        ("base", "list[_]", "[x]"),
        ("base", "held[_]", "held { it = x }"),
        ("Sized", "list[_]", "[x]"),
        ("Wider", "map[int, _]", "{1: x}"),
        ("Sized ∩ Named", "held[_]", "held { it = x }"),
    ] {
        let (less, own) = (form.replace('_', less), form.replace('_', "ext"));
        let text = format!(
            "{types}fn placed(x: ext) → {less} ∪ {own} = {value}\n\
            fn tells(x: ext, y: ext) → bool = placed(x) = placed(y)\n\
            \x20 rule never_that must when x.a = y.a then result\n\
            fn is_own(x: ext) → bool = placed(x) ∈ {own}\n  rule is_so must then result\n\
            fn is_less(x: ext) → bool = placed(x) ∈ {less}\n  rule is_so must then result\n"
        );
        let found = found(&text);
        if found != breaking(&["never_that"]) {
            wrong.push(format!("{less}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is so of the values of a sum that each arm alone holds stays so, and of what a type
/// parameter beside another arm holds.
#[test]
fn values_that_one_arm_alone_holds_are_told_apart_by_it() {
    let text = format!(
        "{TYPES}fn at_one(x: list[text]) → list[text] ∪ list[int] = x\n\
        fn at_other(x: list[int]) → list[text] ∪ list[int] = x\n\
        fn tells(x: list[text], y: list[int]) → bool = at_one(x) = at_other(y)\n\
        \x20 rule is_empty must then result ⇔ x = [] ∧ y = []\n\
        fn at_small(x: small) → small ∪ int = x\n\
        fn at_int(x: int) → small ∪ int = x\n\
        fn is_same(x: small, y: int) → bool = at_small(x) = at_int(y)\n\
        \x20 rule is_so must then result ⇔ x = y\n\
        fn is_small(n: int) → bool = at_int(n) ∈ small\n\
        \x20 rule is_told must then result ⇔ n < 3\n\
        fn is_numbers(x: list[text] ∪ list[int]) → bool = x ∈ list[int]\n\
        \x20 rule is_so must when x = [] then result\n\
        \x20 rule is_no_text must when x = [\"a\"] then ¬ result\n\
        fn tagged[T](x: T) → T ∪ text = x\nfn other[T](x: text) → T ∪ text = x\n\
        fn is_text[T](x: T, y: text) → bool = tagged(x) = other[T](y)\n\
        \x20 rule is_never must then ¬ result\n\
        fn beside[T](x: T) → T ∪ list[int] = x\n  rule is_not_empty must then result ≠ []\n\
        record tree {{ v: int, kids: list[good] ∪ list[tree] }}\n\
        type good = tree where self.v < 3 ∧ self.kids ∈ list[good]\n\
        fn is_good(x: tree) → bool = x ∈ good\n  rule is_low must when result then x.v < 3\n"
    );
    assert_eq!(found(&text), []);
}

#[test]
fn a_case_that_names_the_narrowed_value_binds_it_as_the_type_it_is_of() {
    let rows = [
        (
            "ratio",
            "@n ∈ int → n + 1",
            "x = 2 ⇒ result = 3",
            "x = 2 ⇒ result = 0",
        ),
        (
            "list[ratio]",
            "@ns ∈ list[int] → length(ns) + 1",
            "(x = [0.5] ⇒ result = 0) ∧ (x = [1, 2] ⇒ result = 3)",
            "x = [1, 0.5] ⇒ result = 3",
        ),
        (
            "list[int?]",
            "@ns ∈ list[int] → (match (∀ n ∈ ns · n > 0) | true → 1 | false → 2)",
            "x = [1, 2] ⇒ result = 1",
            "x = [1, 2] ⇒ result = 0",
        ),
        (
            "(int?, int)",
            "@p ∈ (int, int) → (match p | (@a, @b) → a + b + 1)",
            "x = (3, 4) ⇒ result = 8",
            "x = (3, 4) ⇒ result = 0",
        ),
        (
            "pair[int?]",
            "@p ∈ pair[int] → p.a + p.b + 1",
            "x = pair { a = 3, b = 4 } ⇒ result = 8",
            "x = pair { a = 3, b = 4 } ⇒ result = 0",
        ),
        (
            "hue ∪ int",
            "@h ∈ hue.warm → (match h | red → 1 | blue → 2)",
            "x = hue.blue ⇒ result = 2",
            "x = hue.blue ⇒ result = 0",
        ),
        (
            "map[int, int?]",
            "@m ∈ map[int, int] → (match lookup(m, 1) | none → 1 | @n → n + 1)",
            "keys(x) = {} ⇒ result = 1",
            "keys(x) = {} ⇒ result = 0",
        ),
    ];
    let mut wrong = Vec::new();
    for (own, case, holds, breaks) in rows {
        let text = format!(
            "{TYPES}fn f(x: {own}) → int = (match x | {case} | _ → 0)\n  \
            rule r_holds must then {holds}\n  \
            rule r_breaks must then {breaks}\n"
        );
        let found = found(&text);
        if found != breaking(&["r_breaks"]) {
            wrong.push(format!("{own}, {case}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_type_says_which_variants_each_part_of_a_value_is_among() {
    let rows = [
        ("hue.warm?", "x ≠ HUE"),
        ("(hue.warm, int)", "(match x | (@h, _) → h ≠ HUE)"),
        ("list[hue.warm]", "(∀ h ∈ x · h ≠ HUE)"),
        ("set[hue.warm]", "HUE ∉ x"),
        ("map[int, hue.warm]", "(∀ k ∈ keys(x) · lookup(x, k) ≠ HUE)"),
        ("pair[hue.warm]", "x.a ≠ HUE"),
        ("dyed", "x.hue ≠ HUE"),
        ("dyed", "(∀ h ∈ x.all · h ≠ HUE)"),
        (
            "box[hue.warm]",
            "(match x | full { v = @v } → v ≠ HUE | empty → true)",
        ),
    ];
    // Where the value comes from, and how a function says SAID of it.
    let from = [
        ("a parameter", "(x: OWN) → bool = SAID"),
        (
            "a member of the type",
            "(n: int) → bool = n < 0 ∨ (∀ x ∈ OWN · SAID)",
        ),
        (
            "a call's result",
            "(n: int) → bool = (match made(n) | @x → SAID)",
        ),
    ];
    let undecided = StepsCode::Undecided.declared();
    let mut wrong = Vec::new();
    for (own, said) in rows {
        for (label, body) in from {
            let of = |hue: &str| body.replace("SAID", said).replace("HUE", hue);
            let made = format!("fn made(n: int) → {own} ∈ {own}\n  via observed\n");
            let text = format!(
                "{TYPES}{}fn f{}\n  rule r_holds must then result\n\
                fn g{}\n  rule r_breaks must then result\n",
                if label == "a call's result" {
                    &made
                } else {
                    ""
                },
                of("hue.green").replace("OWN", own),
                of("hue.red").replace("OWN", own),
            );
            let found = found(&text);
            // Evaluation lists no values of most types, and gives no value of a function with no body.
            let unread = label != "a parameter" && found == [(undecided, "r_breaks".to_owned())];
            if !unread && found != breaking(&["r_breaks"]) {
                wrong.push(format!("{said} of {own}, {label}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_test_no_type_decides_is_left_undecided() {
    let rows = [
        // The type parameter may stand for an int.
        "fn f[T](x: T ∪ int) → bool = x ∈ int\n  \
            rule r_apart must when x ∈ T then ¬result\n",
        // The name may be of a `pot` or of anything else.
        "fn f(x: NAME) → bool = x ∈ NAME[pot]\n  \
            rule r_apart must then result\n",
        "fn f(x: NAME) → bool = x ∈ KIND[`record`]\n  \
            rule r_apart must then ¬result\n",
        "enum chain[T] = end | link { v: T, rest: chain[T] }\n\
            fn f(x: chain[NAME]) → bool = x ∈ chain[NAME[pot]]\n  \
            rule r_apart must then result\n",
        // What provides the value is told by no test.
        "fn f(x: pair[Sized]) → bool = x ∈ pair[pot]\n  \
            rule r_apart must then result\n",
        "fn f(x: pair[Sized]) → bool = x ∈ pair[pot]\n  \
            rule r_apart must then ¬result\n",
    ];
    let undecided = StepsCode::Undecided.declared();
    for text in rows {
        let found = found(&format!("{TYPES}{text}"));
        assert_eq!(found, vec![(undecided, "r_apart".to_owned())], "{text}");
    }
}

#[test]
fn a_part_of_a_generic_type_keeps_the_conditions_of_each_argument() {
    // `p[p[pos]]` holds `p` at two types, and the inner one holds a `pos`.
    let found = found(
        "type pos = int where self > 0\nrecord w[T] { v: T }\nrecord p[T] { a: w[T] }\n\
         fn two(x: p[p[pos]]) → int = x.a.v.a.v\n  rule r_positive must then result > 0\n",
    );
    assert_eq!(found, []);
}

#[test]
fn a_generic_type_that_holds_itself_keeps_the_conditions_of_the_values_it_holds() {
    let walked = "type nat = int where self ≥ 0\n\
        enum walked[D] = said { diag: D } | row { at: nat } | held { fields: list[walked[D]] }\n";
    let rows = [
        "fn at_of[D](v: walked[D]) → int\n  \
            | walked.held { fields = [walked.row { @at }, ...@rest] } → at\n  | _ → 0\n  \
            rule r_nat must then result ≥ 0\n",
        "fn all_nat[D](fields: list[walked[D]]) → bool = ∀ one ∈ fields · (match one \
            | walked.held { fields = @more } → (∀ two ∈ more \
            · (match two | walked.row { @at } → at ≥ 0 | _ → true)) | _ → true)\n  \
            rule r_nat must then result\n",
    ];
    for text in rows {
        assert_eq!(found(&format!("{walked}{text}")), [], "{text}");
    }
}

#[test]
fn what_a_type_that_holds_itself_says_holds_of_each_part_however_deep_it_stands() {
    let nat = "type nat = int where self ≥ 0\n";
    let listed = "enum walked = row { at: nat } | held { fields: list[walked] }\n";
    let of_any =
        "enum walked[D] = said { diag: D } | row { at: nat } | held { fields: list[walked[D]] }\n";
    let tree = "enum tree = leaf { at: nat } | node { left: tree, right: tree }\n";
    let each_other = "record held { at: nat, by: list[holder] }\nrecord holder { of: held }\n";
    let in_list = "walked.held { fields = [walked.held { fields = [walked.row { @at }, ...@more] }, \
         ...@rest] }";
    let in_tree =
        "tree.node { left = tree.node { right = tree.node { left = tree.leaf { @at } } } }";
    let in_other = "held { by = [holder { of = held { @at, etc } }, ...@rest], etc }";
    for (declared, head, inside) in [
        (listed, "deep(v: walked)", in_list),
        (of_any, "deep[D](v: walked[D])", in_list),
        (tree, "deep(v: tree)", in_tree),
        (each_other, "deep(v: held)", in_other),
    ] {
        let codes = |says: &str| -> Vec<String> {
            let text = format!(
                "{nat}{declared}fn {head} → int\n  | {inside} → at\n  | _ → 0\n  \
                 rule r_deep must then {says}\n"
            );
            let found = found(&text).into_iter();
            found.map(|(code, _)| code.to_string()).collect()
        };
        let breaks = "steps.breaks".to_owned();
        assert_eq!(codes("result ≥ 0"), Vec::<String>::new(), "{head}");
        assert_eq!(codes("result ≤ 5"), [breaks], "{head}");
    }
}

#[test]
fn a_value_of_a_type_that_holds_itself_is_of_a_narrower_one_where_each_part_however_deep_is() {
    let deep = "tree.node { left = tree.node { right = tree.leaf { @v }, etc }, etc }";
    for (own, asked, meets) in [
        ("int", "small", "v < 3"),
        ("hue", "hue.warm", "v ≠ hue.green"),
    ] {
        let text = format!(
            "{TYPES}enum tree[T] = leaf {{ v: T }} | node {{ left: tree[T], right: tree[T] }}\n\
             fn f(x: tree[{own}]) → bool = x ∈ tree[{asked}]\n  \
             rule r_leaf must then (match x | tree.leaf {{ @v }} → (result ⇔ {meets}) | _ → true)\n  \
             rule r_deep must when result then (match x | {deep} → {meets} | _ → true)\n  \
             rule r_all must then result\n  \
             rule r_none must then ¬result\n\
             fn kept(x: tree[{own}]) → tree[{asked}]? = (match x | @y ∈ tree[{asked}] → y | _ → none)\n  \
             rule r_itself must when x ∈ tree[{asked}] then result = x\n"
        );
        assert_eq!(found(&text), breaking(&["r_all", "r_none"]), "{own}");
    }
}

#[test]
fn a_value_that_the_type_of_an_input_does_not_admit_breaks_nothing() {
    // The solver takes what `trim` gives of a text it does not know to be any text.
    let bare = "type bare = text where ¬ starts_with(trim(self), \"Fair-\")\n";
    let lined = "use std.strings { split }\ntype bare = text where (\n  \
         ∀ line ∈ split(self, \"\\n\") · ¬ starts_with(trim(line), \"Fair-\")\n)\n";
    let rule = "fn starts_none(one: bare) → bool = ¬ starts_with(one, SOUGHT)\n  \
         rule r must then result\n";
    let field = "record held { one: bare, n: int }\n\
         fn starts_none(h: held) → bool = ¬ starts_with(h.one, SOUGHT)\n  \
         rule r must then result\n";
    let given = "type wanted = text where ¬ starts_with(self, SOUGHT)\n\
         fn same(one: bare) → wanted = one\n";
    for (declared, asked, broken) in [
        (bare, rule, "steps.breaks"),
        (lined, rule, "steps.breaks"),
        (bare, field, "steps.breaks"),
        (bare, given, "types.refinement"),
    ] {
        let breaks = |sought: &str| {
            let found = found(&format!("{declared}{}", asked.replace("SOUGHT", sought)));
            found.iter().any(|(code, _)| code.to_string() == broken)
        };
        assert!(!breaks("\"Fair-Cause: \""), "{declared}{asked}");
        assert!(breaks("\"Cause: \""), "{declared}{asked}");
    }
}

#[test]
fn what_an_operator_makes_is_asked_the_condition_that_both_its_sides_meet() {
    let codes = |ty: &str, op: &str| -> Vec<String> {
        let found = found(&format!(
            "type few = set[int] where length(self) ≤ 2\n\
             type some = set[int] where length(self) ≥ 1\n\
             type short = list[int] where length(self) ≤ 2\n\
             type large = list[int] where ∀ x ∈ self · x > 3\n\
             fn made(a: {ty}, b: {ty}) → {ty} = a {op} b\n"
        ));
        found.iter().map(|(code, _)| code.to_string()).collect()
    };
    for (ty, op) in [("few", "∪"), ("some", "∩"), ("some", "∖"), ("short", "++")] {
        assert_eq!(codes(ty, op), ["types.refinement"], "{ty} {op}");
    }
    for (ty, op) in [("some", "∪"), ("few", "∩"), ("few", "∖"), ("large", "++")] {
        assert_eq!(codes(ty, op), Vec::<String>::new(), "{ty} {op}");
    }
}

#[test]
fn a_break_is_named_beside_a_part_whose_type_asks_what_the_design_says_nothing_of() {
    let found = found(
        "fn is_known(n: int) → bool\nrecord part { m: (int where is_known(self)) }\n\
         fn f(p: part, n: int) → bool = n ≠ 3\n  rule r must then result\n",
    );
    assert!(found.contains(&breaking(&["r"])[0]), "{found:?}");
}

#[test]
fn a_case_for_a_generic_type_leaves_the_values_its_arguments_rule_out() {
    // The first case does not take a `full` of `hue.green`, and the second is reached.
    let text =
        format!("{TYPES}fn f(x: box[hue]) → int = (match x | ∈ box[hue.warm] → 1 | empty → 2)\n");
    let codes: Vec<_> = (found(&text).into_iter())
        .map(|(code, _)| code.to_string())
        .collect();
    assert_eq!(codes, ["matches.undecided"]);
}
