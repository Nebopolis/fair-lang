//! What is stated of a declaration with a type parameter is shown where each value of the
//! parameter is something. Of one that tells `none` apart, none of it is so of an optional.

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
        rule always must when known.is_known then answer\n\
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
        rule always must when known.is_known then answer\n\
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

#[test]
fn a_call_that_gives_an_optional_owes_what_its_result_type_asks() {
    let text = "record full[T] { v: T? } where v ≠ none\n\
        fn fill[T](x: T) → full[T] = full { v = x }\n\
        fn may_break(x: int?) → full[int?] = fill(x)\n\
        fn keeps(x: int) → full[int] = fill(x)\n";
    let owed = TypesCode::Refinement.declared();
    assert_eq!(found(text), [(owed, "may_break(x:".to_owned())]);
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
            effect put(b: box[{given}], x: {is}) writes b.v\n  rule r_is must then b.v' = x\n\
            rule is_put for m must when state = idle then held'.v = x\n\
            rule is_kept for m must when state = idle then held'.v = held.v\n"
        );
        let mut found = found(&text);
        found.retain(|(code, _)| *code != FlowsCode::Unbrought.declared());
        let breaks = StepsCode::Breaks.declared();
        assert_eq!(found, [(breaks, "is_kept".to_owned())], "{text}");
    }
}

#[test]
fn a_call_owes_again_only_what_its_callee_may_not_have_shown() {
    let design = Design::load(
        "type pos = int where self > 0\n\
        enum res[T] = fine { v: T } | bad { n: pos }\n\
        fn passed[T](n: pos) → res[T] = res.bad { n }\n\
        fn tested[T](x: T) → res[T] = match x | none → res.bad { n = 1 } | _ → res.fine { v = x }\n\
        interface sized[N]\n  op size() → N\n\
        record box[T] { v: T }\n  provides sized[pos]\n\
        \x20   op size = match this.v | none → 1 | _ → 2\n\
        fn of_passed(n: pos) → res[int?] = passed(n)\n\
        fn of_tested(x: int?) → res[int?] = tested(x)\n\
        fn of_tested_at_int(x: int) → res[int] = tested(x)\n\
        fn of_sized(b: sized[pos]) → pos = b.size()\n\
        fn of_box(x: int?) → pos = (box { v = x }).size()\n\
        fn of_box_at_int(x: int) → pos = (box { v = x }).size()\n",
    );
    let owed = design.modelled().obligations();
    let owners: BTreeSet<String> = owed
        .map(|one| one.owner().name().to_string())
        .filter(|name| name.starts_with("of_"))
        .collect();
    let owing = ["of_box", "of_sized", "of_tested"];
    assert_eq!(owners, owing.map(String::from).into());
}
