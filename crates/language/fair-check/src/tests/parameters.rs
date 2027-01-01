//! What is stated of a declaration with a type parameter is shown where the parameter is a type
//! of its own. Of one whose values are told apart from `none`, or from those of another type,
//! none of it is so of a type that shares a value with that.

use std::collections::BTreeSet;

use super::Design;
use super::binders::found;
use crate::codes::{FlowsCode, StepsCode};
use fair_types::codes::TypesCode;

const WRAP: &str = "\
fn wrap[T](x: T) → T? = x
  rule is_never_none must then result ≠ none
";

/// Each rule `never_none` below is false of a `none` that a type parameter is given.
#[test]
fn nothing_shown_of_a_type_parameter_hides_the_none_of_an_optional() {
    let named = format!(
        "{WRAP}fn claims(x: int?) → int? = wrap(x)\n  rule never_none must then result ≠ none\n\
        \x20   via holds_by {{ rules = {{ wrap.is_never_none }} }}\n"
    );
    let contract = "fn wrap[T](x: T) → T?\n  rule is_never_none must then result ≠ none\n\
        fn claims(x: int?) → int? = wrap(x)\n  rule never_none must then result ≠ none\n";
    let law = "fn is_some[T](x: T) → bool = x ≠ none\n\
        fn is_always[T](x: T) → bool = is_some(x)\n  via law\n\
        fn claims(x: int?) → bool = is_some(x)\n  rule never_none must then result\n";
    let own_body = "fn has_none[T](xs: list[T]) → bool\n  | [] → false\n\
        \x20 | [@x, ...@rest] → x = none ∨ has_none(rest)\n\
        fn claims(ys: list[int?], x: int?, zs: list[int?]) → bool = has_none(ys)\n\
        \x20 rule never_none must when ys = [x] ++ zs ∧ ¬ has_none(zs) then ¬ result\n";
    let pattern = "record box[T] { v: T }\n\
        fn is_full[T](b: box[T]) → bool = (match b | box { v = none } → false | _ → true)\n\
        \x20 rule is_so must then result\n\
        fn claims(b: box[int?]) → bool = is_full(b)\n  rule never_none must then result\n\
        \x20   via holds_by { rules = { is_full.is_so } }\n";
    let promise = "interface known\n  op is_known() → bool\n\
        rule always must when known.is_known then answer := true\n\
        record box[T] { v: T }\n  provides known\n    op is_known = this.v ≠ none\n\
        fn claims(b: known) → bool = b.is_known()\n  rule never_none must then result\n\
        fn made(x: int?) → bool = claims(box { v = x })\n";
    for text in [&named, contract, law, own_body, pattern, promise] {
        let found = found(text);
        let is_told = found.iter().any(|(_, node)| node == "never_none");
        assert!(is_told, "{text}{found:?}");
    }
    // A promise is still given of a call that gives the interface no optional, wherever
    // another call gives it one.
    let promised = "interface known[X]\n  op is_known() → bool\n  op held() → X\n\
        rule always must when known.is_known then answer := true\n\
        record box[T] { v: T }\n  provides known[T]\n    op is_known = this.v ≠ none\n\
        \x20   op held = this.v\n\
        fn keeps(b: known[int]) → bool = b.is_known()\n  rule is_always must then result\n\
        fn asks[S](b: known[S]) → bool = b.is_known()\n  rule is_shown must then result\n\
        fn claims(b: known[int?]) → bool = asks(b)\n  rule never_none must then result\n\
        \x20   via holds_by { rules = { asks.is_shown } }\n\
        fn made(b: box[int?]) → bool = claims(b)\n";
    let told: Vec<_> = found(promised).into_iter().map(|(_, node)| node).collect();
    assert_eq!(told, ["never_none"]);
    // What no value of the parameter is told apart by is so of an optional too.
    let length = "fn tally[T](xs: list[T]) → int\n  | [] → 0\n  | [_, ...@rest] → 1 + tally(rest)\n\
        \x20 rule is_length must then result = length(xs)\n\
        fn claims(xs: list[int?]) → int = tally(xs)\n\
        \x20 rule is_length must then result = length(xs)\n\
        \x20   via holds_by { rules = { tally.is_length } }\n";
    assert_eq!(found(length), []);
}

const TAGGED: &str = "fn tagged[T](x: T) → T ∪ text = x\n";

/// Each rule `never_that` below is false of a value of the type given for a type parameter that
/// is one of another arm's too.
#[test]
fn nothing_shown_of_a_type_parameter_hides_a_value_of_the_arm_beside_it() {
    let named = format!(
        "{TAGGED}  rule is_no_a must then result ≠ \"a\"\n\
        fn claims(x: text) → text = tagged(x)\n  rule never_that must then result ≠ \"a\"\n\
        \x20   via holds_by {{ rules = {{ tagged.is_no_a }} }}\n"
    );
    let contract = "fn tagged[T](x: T) → T ∪ text\n  rule is_itself must then result = x\n\
        \x20 rule is_no_a must then result ≠ \"a\"\n\
        fn claims(x: text) → text = tagged(x)\n  rule never_that must then result ≠ \"a\"\n";
    let law = format!(
        "{TAGGED}fn tells[T](x: T) → int = (match tagged(x) = \"a\" | true → 0 | false → 1)\n\
        fn is_one[T](x: T) → bool = tells(x) = 1\n  via law\n\
        fn claims(x: text) → int = tells(x)\n  rule never_that must then result = 1\n"
    );
    let promise = format!(
        "{TAGGED}interface known\n  op is_known() → bool\n\
        rule always must when known.is_known then answer := true\n\
        record box[T] {{ v: T }}\n  provides known\n    op is_known = tagged(this.v) ≠ \"a\"\n\
        fn claims(b: known) → bool = b.is_known()\n  rule never_that must then result\n\
        fn made(x: text) → bool = claims(box {{ v = x }})\n"
    );
    let empty = "fn listed[T](x: T) → T ∪ list[int] = x\n  rule is_some must then result ≠ []\n\
        fn claims(x: list[text]) → list[text] ∪ list[int] = listed(x)\n\
        \x20 rule never_that must then result ≠ []\n\
        \x20   via holds_by { rules = { listed.is_some } }\n";
    let both = "fn left[T, U](x: T) → T ∪ U = x\nfn right[T, U](y: U) → T ∪ U = y\n\
        fn same[T, U](x: T, y: U) → bool = left[T, U](x) = right[T, U](y)\n\
        \x20 rule is_never must then ¬ result\n\
        fn claims(x: text, y: text) → bool = same(x, y)\n  rule never_that must then ¬ result\n\
        \x20   via holds_by { rules = { same.is_never } }\n";
    // A list of the parameter's values is told apart from one of whole numbers.
    let within = "fn listed[S](x: list[S]) → list[S] ∪ list[int] = x\n\
        \x20 rule is_no_one must then result ≠ [1]\n\
        fn claims(x: list[int]) → list[int] = listed(x)\n  rule never_that must then result ≠ [1]\n\
        \x20   via holds_by { rules = { listed.is_no_one } }\n";
    let passed = "fn beside[T](x: T) → T ∪ list[int] = x\n\
        fn is_one[T](x: T) → bool = beside(x) = [1]\n\
        fn passes[S](x: list[S]) → bool = is_one(x)\n  rule is_never must then ¬ result\n\
        fn claims(x: list[int]) → bool = passes(x)\n  rule never_that must then ¬ result\n\
        \x20   via holds_by { rules = { passes.is_never } }\n";
    for text in [
        &named, contract, &law, &promise, empty, both, within, passed,
    ] {
        let found = found(text);
        let is_told = found.iter().any(|(_, node)| node == "never_that");
        assert!(is_told, "{text}{found:?}");
    }
    // `is_so` rests on the law, and `is_no_b` on the contract, at a type that shares no value with
    // that arm.
    let beside = format!(
        "fn stated[T](x: T) → T ∪ text\n  rule is_no_a must then result ≠ \"a\"\n\
        fn keeps(x: int) → bool = stated(x) ≠ \"a\"\n  rule is_no_b must then result\n\
        {TAGGED}fn count_of[T](xs: list[T]) → int\n  | [] → 0\n\
        \x20 | [@x, ...@rest] → (match tagged(x) = \"a\" | true → 0 | false → 1) + count_of(rest)\n\
        \x20 rule is_as_long must then result = length(xs)\n\
        fn is_length[T](xs: list[T]) → bool = count_of(xs) = length(xs)\n  via law\n\
        \x20 via holds_by {{ rules = {{ count_of.is_as_long }} }}\n\
        fn keeps_each(xs: list[int]) → int = count_of(xs)\n\
        \x20 rule is_so must then result = length(xs)\n\
        fn claims(xs: list[text], x: text) → bool = count_of(xs) = length(xs) ∧ stated(x) ≠ \"a\"\n\
        \x20 rule never_that must then result\n"
    );
    let told: Vec<_> = found(&beside).into_iter().map(|(_, node)| node).collect();
    assert_eq!(told, ["never_that"]);
}

#[test]
fn a_body_that_a_call_gives_an_optional_owes_what_its_result_type_asks() {
    let text = "record full[T] { v: T? } where v ≠ none\n\
        fn fill[T](x: T) → full[T] = full { v = x }\n\
        fn may_break(x: int?) → full[int?] = fill(x)\n\
        fn keeps(x: int) → full[int] = fill(x)\n";
    let owed = TypesCode::Refinement.declared();
    assert_eq!(found(text), [(owed, "fill[T](x:".to_owned())]);
}

/// `half` states nothing of 0, which `weight` gives of a `none` alone.
const HALF: &str = "type plus = int where self > 0\n\
    fn half(n: plus) → int\n  rule is_one must then result = 1\n\
    fn weight[T](x: T) → int = (match x = none | true → 0 | false → 1)\n";

#[test]
fn a_text_read_at_an_optional_owes_there_what_it_passes_and_gives() {
    let owed = TypesCode::Refinement.declared();
    let passes = "fn passes[T](x: T) → int = half(weight(x))\n";
    let given = |ty: &str| format!("{HALF}{passes}fn made(x: {ty}) → int = passes(x)\n");
    let told = [(owed, "passes[T](x:".to_owned())];
    assert_eq!(found(&given("int?")), told);
    assert_eq!(found(&given("int")), []);
    let as_an_arm = "fn through[S](x: S ∪ int) → int = passes(x)\n\
        fn made(x: text?) → int = through(x)\n";
    assert_eq!(found(&format!("{HALF}{passes}{as_an_arm}")), told);
    let provides = format!(
        "{HALF}interface sized\n  op size() → plus\n\
        record box[T] {{ v: T }}\n  provides sized\n    op size = weight(this.v)\n\
        fn holds(x: int?) → box[int?] = box {{ v = x }}\n"
    );
    assert_eq!(found(&provides), [(owed, "size".to_owned())]);
    let named = format!(
        "{HALF}record box[T] {{ v: T }}\ntype full[T] = box[T] where half(weight(self.v)) = 1\n\
        fn holds(b: full[int?]) → int? = b.v\n"
    );
    assert_eq!(found(&named), [(owed, "full[T]".to_owned())]);
    let of_a_text = |ty: &str| {
        format!(
            "{HALF}{TAGGED}fn passes[T](x: T) → int = \
            half(match tagged(x) = \"a\" | true → 0 | false → 1)\n\
            fn made(x: {ty}) → int = passes(x)\n"
        )
    };
    assert_eq!(found(&of_a_text("text")), told);
    assert_eq!(found(&of_a_text("int")), []);
}

/// `both` is right where one of its two values is something, as in each call but that of `same`.
#[test]
fn a_text_is_asked_again_at_the_optionals_that_one_call_gives_it_together() {
    let both = "fn both[T, U](x: T, y: U) → int = half(weight(x) + weight(y))\n\
        fn claims(x: int?, y: int) → int = both(x, y)\n\
        fn other(x: int, y: int?) → int = both(x, y)\n";
    assert_eq!(found(&format!("{HALF}{both}")), []);
    let same = "fn same[S](x: S) → int = both(x, x)\nfn made(x: int?) → int = same(x)\n";
    let told = [(TypesCode::Refinement.declared(), "both[T,".to_owned())];
    assert_eq!(found(&format!("{HALF}{both}{same}")), told);
}

/// Where `made` gives `nests` an optional, its body still calls it at the int `y`.
#[test]
fn a_text_read_at_an_optional_reads_a_call_at_the_type_given_there() {
    let nests = |given: &str| {
        format!(
            "{HALF}type few = int where 0 ≤ self ∧ self ≤ 3\n\
            fn nests[T](x: T, ys: list[int], n: few) → int\n  | _, _, 0 → weight(x)\n\
            \x20 | _, _, _ → (\n    match n = 1\n    | true → half(\n\
            \x20     match (∀ y ∈ ys · nests({given}, ys, n - 1) = 1) | true → 1 | false → 0\n\
            \x20   )\n    | false → 2\n  )\n\
            fn made(x: int?) → int = nests(x, [], 1)\n"
        )
    };
    assert_eq!(found(&nests("y")), []);
    let told: Vec<_> = (found(&nests("x")).into_iter().map(|(code, _)| code)).collect();
    assert_eq!(told, [TypesCode::Refinement.declared()]);
}

#[test]
fn what_a_body_gives_at_an_optional_is_taken_to_be_of_its_type() {
    let text = "type nat = int where self ≥ 0\n\
        fn weight[T](x: T) → nat = (match x = none | true → 0 | false → 1)\n\
        fn tally[T](xs: list[T]) → nat\n  | [] → 0\n  | [@x, ...@rest] → weight(x) + tally(rest)\n\
        fn made(xs: list[int?]) → nat = tally(xs)\n";
    assert_eq!(found(text), []);
}

/// Each `never_none` holds only by what `half` states of a call that no goal shows to fit.
#[test]
fn a_text_read_at_an_optional_is_given_no_contract_of_a_call_that_may_not_fit() {
    let body = "fn passes[T](x: T) → int = half(weight(x))\n\
        fn claims(x: int?) → int = passes(x)\n  rule never_none must then result = 1\n";
    let every = "fn passes[T](x: T) → int = half(weight(x))\n\
        fn claims(xs: set[int?]) → bool = ∀ x ∈ xs · passes(x) = 1\n\
        \x20 rule never_none must then result\n";
    let condition = "record kept[T] { v: T } where half(weight(self.v)) = 1\n\
        fn never_none(x: int?) → kept[int?] = kept { v = x }\n";
    for text in [body, every, condition] {
        let found = found(&format!("{HALF}{text}"));
        let is_told = found.iter().any(|(_, node)| node.starts_with("never_none"));
        assert!(is_told, "{text}{found:?}");
    }
}

/// The type of a part may fold at the arguments: `T?` where `T` is an optional is no optional
/// of one, and `T ∪ int` where `T` is an int is no sum. A part taken through a spread is of the
/// type that the spread's arguments give. A step writes and reads it all the same.
#[test]
fn a_part_is_written_and_read_at_the_type_the_arguments_give_it() {
    let rows = [
        ("v: T?", "int?", "int?"),
        ("v: list[T?]", "int?", "list[int?]"),
        ("v: inner[T]", "int?", "inner[int?]"),
        ("v: T ∪ int", "int", "int"),
        ("v: T ∪ int", "text ∪ bool", "int ∪ text ∪ bool"),
        ("v: T ∪ int", "text?", "(int ∪ text)?"),
        ("...lent[T]", "int", "int"),
        ("...lent[T?]", "int?", "int?"),
    ];
    for (stated, given, is) in rows {
        let text = format!(
            "enum state = idle | busy\nenum event = go\nrecord inner[T] {{ of: T? }}\n\
            record lent[U] {{ v: U }}\nrecord box[T] {{ {stated} }}\n\
            record task {{ state: state, held: box[{given}], x: {is} }}\n\
            machine m over task.state on event initial idle terminal busy otherwise stay\n\
            \x20 idle on go → busy do put(held, x)\n\
            effect put(b: box[{given}], x: {is}) writes b.v\n  rule r_is must then b.v' := x\n\
            rule is_put for m must when state = idle then held'.v = x\n\
            rule is_kept for m must when state = idle then held'.v = held.v\n"
        );
        let brings = (FlowsCode::Unbrought.declared(), "m".to_owned());
        let breaks = (StepsCode::Breaks.declared(), "is_kept".to_owned());
        assert_eq!(found(&text), [brings, breaks], "{text}");
    }
}

#[test]
fn a_call_owes_again_only_what_its_callee_may_not_have_shown() {
    let design = Design::load(
        "type pos = int where self > 0\n\
        enum res[T] = fine { v: T } | bad { n: pos }\n\
        fn passed[T](n: pos) → res[T] = res.bad { n }\n\
        fn tested[T](x: T) → res[T] = match x | none → res.bad { n = 1 } | _ → res.fine { v = x }\n\
        fn stated[T](x: T) → res[T]\n  rule is_tested must when x = none then result is bad\n\
        interface sized[N]\n  op size() → N\n\
        record box[T] { v: T }\n  provides sized[pos]\n\
        \x20   op size = match this.v | none → 1 | _ → 2\n\
        fn of_passed(n: pos) → res[int?] = passed(n)\n\
        fn of_tested(x: int?) → res[int?] = tested(x)\n\
        fn of_stated(x: int?) → res[int?] = stated(x)\n\
        fn of_stated_at_int(x: int) → res[int] = stated(x)\n\
        fn of_sized(b: sized[pos]) → pos = b.size()\n\
        fn of_box(x: int?) → pos = (box { v = x }).size()\n\
        fn of_box_at_int(x: int) → pos = (box { v = x }).size()\n",
    );
    let owed = design.modelled().obligations();
    let owners = owed.map(|one| (one.owner().name().to_string(), !one.types().is_empty()));
    let (again, once): (BTreeSet<_>, BTreeSet<_>) = owners.partition(|(_, is_again)| *is_again);
    let named = |each: BTreeSet<(String, bool)>| Vec::from_iter(each.into_iter().map(|(of, _)| of));
    assert_eq!(named(again), ["size", "tested"]);
    assert_eq!(named(once), ["of_sized", "of_stated", "size", "tested"]);
}
