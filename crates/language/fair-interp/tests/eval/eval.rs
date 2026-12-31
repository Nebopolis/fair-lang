//! What the evaluator computes for a term, whether a refinement holds of
//! a value, and what the checks find where one breaks.

use std::collections::BTreeSet;

use crate::common::{ModelDesign, design as read};
use fair_interp::eval::{Eval, Met};
use fair_names::layout::LaidOut;
use fair_sema::model::declared::kind;
use fair_syntax::NodeRef;
use fair_value::{Bound, Culprit, EvalValue, Evaluated, NoValue, Partial};

/// Loads `text` as the one file of a design, and gives `with` the
/// evaluator over it and the design.
fn design<T>(text: &str, with: impl FnOnce(&ModelDesign) -> T) -> T {
    let text = format!("# fair\n{text}");
    let design = read(&[("a/x.fair", &text)]);
    let said: Vec<String> = (design.diags().into_iter())
        .map(|diag| diag.what().to_string())
        .collect();
    assert_eq!(said, Vec::<String>::new(), "the design is clean");
    with(&design)
}

/// The value of the const `name`.
fn value_of(design: &ModelDesign, name: &str) -> Evaluated {
    value_in(&mut Eval::over(design.interpreted()), design, name)
}

/// The value of the const `name`, a goal of the session `eval`.
fn value_in<'d>(eval: &mut Eval<'d>, design: &'d ModelDesign, name: &str) -> Evaluated {
    let model = design.modelled();
    let constant = model
        .declared_by_design::<kind::Const>()
        .find(|c| c.name().as_str() == name)
        .expect("the const is declared");
    let value = constant.sound().expect("the const has a sound body");
    eval.value(value.root())
        .map(fair_sema::model::value::ModelValue::into_raw)
        .map_err(fair_sema::model::value::ModelNoValue::into_raw)
}

/// Whether each obligation of the declaration `name` holds, in order.
fn mets<'d>(design: &'d ModelDesign, name: &str) -> Vec<Met<'d>> {
    let model = design.modelled();
    let symbols = design.signed().names().symbols();
    let mut eval = Eval::over(design.interpreted());
    let target = format!("a.{name}");
    let ats: BTreeSet<NodeRef> = model
        .written_bodies()
        .filter(|body| symbols.show(body.owner()) == target)
        .flat_map(|body| body.owed().map(|owed| owed.value.at()))
        .collect();
    model
        .obligations()
        .filter(|ob| ats.contains(&ob.at()))
        .map(|ob| eval.meets(ob))
        .collect()
}

/// Whether the one obligation of the declaration `name` holds.
fn met<'d>(design: &'d ModelDesign, name: &str) -> Met<'d> {
    let [one] = <[Met<'d>; 1]>::try_from(mets(design, name)).expect("one obligation");
    one
}

#[test]
fn arithmetic_that_leaves_the_range_has_no_value_and_says_so() {
    let text = "const big: int = 170141183460469231731687303715884105727 + 1\n";
    design(text, |design| {
        let said = value_of(design, "big");
        assert!(
            said.as_ref()
                .is_err_and(|why| matches!(why.culprit(), Culprit::Range)),
            "{said:?}"
        );
    });
}

#[test]
fn a_field_taken_through_a_spread_is_of_the_type_the_spread_gives() {
    use fair_names::symbols::Group as _;
    let text = "record boxed[T] { held: T }\nrecord pair { ...boxed[int], name: text }\n\
        const p: pair = pair { held = 1, name = \"a\" }\n";
    design(text, |design| {
        let model = design.modelled();
        let signed = design.signed();
        let constant = model
            .declared_by_design::<kind::Const>()
            .next()
            .expect("the const is declared");
        let value = constant.sound().expect("the const's body is sound");
        let pair = value.root().ty();
        let Some(record) = signed.types().ty(pair).laid_out_by() else {
            panic!("a pair is a record");
        };
        let fields =
            LaidOut::found(signed.names().layouts(), record).and_then(|one| one.as_ref().ok());
        let held = (fields.expect("pair is laid out").members().iter())
            .map(|one| one.member)
            .find(|field| signed.names().symbols().get(field.symbol()).name().as_str() == "held")
            .expect("pair takes held");
        let int = signed.field_ty(pair, held).expect("the table holds it");
        assert_eq!(
            fair_base::Plainly(&signed.types().said(int, signed.names().symbols())).to_string(),
            "int"
        );
    });
}

#[test]
fn each_goal_of_one_session_reads_within_a_whole_goals_work() {
    // Each const reads 600,625 bodies: one fits a goal's work and two do not.
    let ints: Vec<String> = (1..=775).map(|n| n.to_string()).collect();
    let text = format!(
        "const s: set[int] = {{ {} }}\n\
        const over_0: bool = ∀ a, b ∈ s · a + b > 0\n\
        const over_1: bool = ∀ a, b ∈ s · a + b > 1\n",
        ints.join(", "),
    );
    design(&text, |design| {
        let mut eval = Eval::over(design.interpreted());
        for name in ["over_0", "over_1"] {
            let said = value_in(&mut eval, design, name);
            assert_eq!(said, Ok(EvalValue::Truth(true)), "{name}");
        }
    });
}

#[test]
fn a_binder_over_a_range_of_ratios_is_not_listed_as_ints() {
    let text = "const half: bool = ∃ x ∈ 0.5 .. 1.5 · x = 0.75\n\
        const whole: bool = ∃ x ∈ 1 .. 3 · x = 2\n";
    design(text, |design| {
        let half = value_of(design, "half");
        assert!(
            half.as_ref()
                .is_err_and(|why| matches!(why, NoValue::Unread(_))),
            "{half:?}"
        );
        assert_eq!(value_of(design, "whole"), Ok(EvalValue::Truth(true)));
    });
}

#[test]
fn a_template_with_a_hole_stays_with_the_field_that_holds_it() {
    let text = "record held_by { hold: text }\n\
        record subjects { lift: template[held_by], keep: template[held_by], most: int }\n\
        const msgs: subjects = subjects { lift = \"Lift {hold}\", keep = \"Keep {hold}\", most = 3 }\n\
        const most: int = msgs.most\n\
        const kept: text = msgs.keep { hold = \"h\" }\n\
        const lift: template[held_by] = msgs.lift\n\
        record placed_by { ...held_by, n: int }\n\
        const placed: template[placed_by] = msgs.keep ++ \"/{n}\"\n\
        const place: text = placed { hold = \"h\", n = 2 }\n";
    design(text, |design| {
        let three = EvalValue::Num(fair_lang_base::Rational::from(3));
        assert_eq!(value_of(design, "most"), Ok(three));
        assert_eq!(
            value_of(design, "kept"),
            Ok(EvalValue::Text(Box::from("Keep h")))
        );
        assert_eq!(
            value_of(design, "place"),
            Ok(EvalValue::Text(Box::from("Keep h/2")))
        );
        let lift = value_of(design, "lift");
        assert!(
            lift.as_ref()
                .is_err_and(|why| matches!(why, NoValue::Holed(_))),
            "{lift:?}"
        );
        let msgs = value_of(design, "msgs");
        assert!(
            msgs.as_ref()
                .is_err_and(|why| matches!(why, NoValue::Holed(_))),
            "{msgs:?}"
        );
    });
}

#[test]
fn a_template_is_a_value_in_a_list_a_call_and_an_equality() {
    let text = "record held_by { hold: text }\n\
        const greet: template[held_by] = \"Hi {hold}\"\n\
        const both: list[template[held_by]] = [greet, greet]\n\
        fn fill(t: template[held_by]) → text = t { hold = \"h\" }\n\
        const filled: text = fill(greet)\n\
        const same: bool = greet = greet\n\
        const bare: template[held_by] = \"Hi\"\n\
        const spelled: bool = bare = \"Hi\"\n";
    design(text, |design| {
        assert_eq!(
            value_of(design, "filled"),
            Ok(EvalValue::Text(Box::from("Hi h")))
        );
        assert_eq!(value_of(design, "same"), Ok(EvalValue::Truth(true)));
        assert_eq!(value_of(design, "spelled"), Ok(EvalValue::Truth(true)));
        let both = value_of(design, "both");
        assert!(
            both.as_ref()
                .is_err_and(|why| matches!(why, NoValue::Holed(_))),
            "{both:?}"
        );
    });
}

#[test]
fn a_record_equals_its_upcast_at_the_shared_fields() {
    let text = "record pool { held: int, most: int }\n\
        record job { ...pool, key: text }\n\
        const j: job = _ { held = 1, most = 2, key = \"k\" }\n\
        const p: pool = _ { held = 1, most = 2 }\n\
        const q: pool = _ { held = 1, most = 3 }\n\
        const same: bool = p = j\n\
        const differ: bool = q = j\n";
    design(text, |design| {
        assert_eq!(value_of(design, "same"), Ok(EvalValue::Truth(true)));
        assert_eq!(value_of(design, "differ"), Ok(EvalValue::Truth(false)));
    });
}

#[test]
fn a_refinement_holds_fails_or_does_not_compute_with_its_reason() {
    let text = "type pos = int where self > 0\n\
        const one: pos = 1\n\
        const zero: pos = 0\n\
        fn passed(n: int) → pos = n\n";
    design(text, |design| {
        assert_eq!(met(design, "one"), Met::Holds);
        let zero = EvalValue::Num(fair_lang_base::Rational::from(0));
        assert_eq!(
            met(design, "zero"),
            Met::Fails(fair_sema::model::value::ModelPartial::new(
                design.modelled(),
                Partial::Whole(zero),
            ))
        );
        let said = met(design, "passed");
        assert!(
            matches!(&said, Met::NotComputed(why) if matches!(why.raw(), NoValue::Unbound(_))),
            "{said:?}"
        );
    });
}

#[test]
fn a_fact_fixes_a_local_and_a_contradicted_fact_makes_its_value_vacuous() {
    let text = "type pos = int where self > 0\n\
        const k: int = 1\n\
        fn fixed(n: int) → pos\n  | _ when n = 3 → n\n  | _ → 1\n\
        fn never(n: int) → pos\n  | _ when k = 2 → 0\n  | _ → 1\n";
    design(text, |design| {
        assert_eq!(mets(design, "fixed"), [Met::Holds, Met::Holds]);
        let never = mets(design, "never");
        assert!(
            matches!(never.as_slice(), [Met::Vacuous(_), Met::Holds]),
            "{never:?}"
        );
    });
}

#[test]
fn a_conjunct_that_is_false_settles_a_refinement_a_local_leaves_unbound() {
    let text = "record pool { held: int, most: int } where 0 ≤ held ∧ held ≤ most\n\
        fn drained(x: pool) → pool = pool { held = -1, most = x.most }\n";
    design(text, |design| {
        let said = mets(design, "drained");
        assert!(
            said.iter().any(
                |one| matches!(one, Met::Fails(partial) if partial.clone().into_value().is_err())
            ),
            "no failure holds a partial value: {said:?}"
        );
    });
}

fn shown_value(design: &ModelDesign, name: &str) -> String {
    let val = value_of(design, name).expect("the const evaluates cleanly");
    fair_base::Plainly(&val.said(design.signed())).to_string()
}

#[test]
fn an_is_test_leaves_its_bound_local_in_scope_for_later_conjuncts() {
    let text = "enum maybe = some { y: int } | absent\n\
        fn above_three(x: maybe) = x is some { @y } ∧ y > 3\n\
        const high: bool = above_three(some { y = 5 })\n\
        const low: bool = above_three(some { y = 2 })\n\
        const empty: bool = above_three(absent)\n";
    design(text, |design| {
        assert_eq!(shown_value(design, "high"), "true");
        assert_eq!(shown_value(design, "low"), "false");
        assert_eq!(shown_value(design, "empty"), "false");
    });
}

#[test]
fn a_takes_fact_leaves_its_binds_bound_and_a_passed_fact_does_not() {
    let text = "type pos = int where self > 0\n\
        enum maybe = some { y: int } | absent\n\
        fn needs_pos(n: pos) → int = n\n\
        const held: maybe = some { y = 5 }\n\
        const low: maybe = some { y = -2 }\n\
        const taken: int = match held | some { @y } → needs_pos(y) | absent → needs_pos(1)\n\
        const passed: int = match low | some { @y } when y > 0 → needs_pos(y) | _ → needs_pos(2)\n\
        const guarded: int = match held | some { @y } when y > 0 → needs_pos(y) | _ → needs_pos(2)\n";
    design(text, |design| {
        assert_eq!(mets(design, "taken"), [Met::Holds, Met::Vacuous(0)]);
        assert_eq!(mets(design, "passed"), [Met::Vacuous(1), Met::Holds]);
        assert_eq!(mets(design, "guarded"), [Met::Holds, Met::Vacuous(0)]);
        assert_eq!(shown_value(design, "taken"), "5");
        assert_eq!(shown_value(design, "passed"), "2");
        assert_eq!(shown_value(design, "guarded"), "5");
    });
}

#[test]
fn inequality_and_non_membership_hold_on_known_and_open_operands() {
    let text = "type pos = int where self > 0\n\
        const neq_true: bool = 1 ≠ 2\n\
        const neq_false: bool = 2 ≠ 2\n\
        const not_in_true: bool = 4 ∉ [1, 2, 3]\n\
        const not_in_false: bool = 2 ∉ [1, 2, 3]\n\
        const not_in_range: bool = 5 ∉ 1 .. 3\n\
        fn open_neq(n: int) → pos\n  | _ when n ≠ 0 → 1\n  | _ → 1\n\
        fn open_not_in(n: int) → pos\n  | _ when n ∉ {0} → 1\n  | _ → 1\n";
    design(text, |design| {
        assert_eq!(shown_value(design, "neq_true"), "true");
        assert_eq!(shown_value(design, "neq_false"), "false");
        assert_eq!(shown_value(design, "not_in_true"), "true");
        assert_eq!(shown_value(design, "not_in_false"), "false");
        assert_eq!(shown_value(design, "not_in_range"), "true");
        assert_eq!(mets(design, "open_neq"), [Met::Holds, Met::Holds]);
        assert_eq!(mets(design, "open_not_in"), [Met::Holds, Met::Holds]);
    });
}

#[test]
fn type_membership_holds_for_a_value_of_an_arm_of_a_non_sum() {
    let text = "enum phase = init | active | done\n  \
        subset live = init | active\n\
        type pos = int where self > 0\n\
        fn in_subset(p: phase) = p ∈ live\n\
        fn in_opt(n: int?) = n ∈ pos?\n\
        fn sum_in_arm(v: int ∪ text) = v ∈ pos\n\
        const sub_yes: bool = in_subset(active)\n\
        const sub_no: bool = in_subset(done)\n\
        const opt_yes: bool = in_opt(4)\n\
        const opt_no: bool = in_opt(0)\n\
        const opt_none: bool = in_opt(none)\n\
        const arm_yes: bool = sum_in_arm(4)\n\
        const arm_zero: bool = sum_in_arm(0)\n\
        const arm_no: bool = sum_in_arm(\"hi\")\n";
    design(text, |design| {
        assert_eq!(shown_value(design, "sub_yes"), "true");
        assert_eq!(shown_value(design, "sub_no"), "false");
        assert_eq!(shown_value(design, "opt_yes"), "true");
        assert_eq!(shown_value(design, "opt_no"), "false");
        assert_eq!(shown_value(design, "opt_none"), "true");
        assert_eq!(shown_value(design, "arm_yes"), "true");
        assert_eq!(shown_value(design, "arm_zero"), "false");
        assert_eq!(shown_value(design, "arm_no"), "false");
    });
}

/// `twice(20)` makes 2,097,151 calls, none more than 21 deep.
#[test]
fn a_value_that_takes_more_calls_than_a_goal_may_read_is_none() {
    let text = "type nat = int where self ≥ 0\n\
        fn twice(n: nat) → bool = n = 0 ∨ (n > 0 ∧ twice(n - 1) ∧ twice(n - 1))\n\
        const few: bool = twice(10)\nconst many: bool = twice(20)\n";
    design(text, |design| {
        assert_eq!(shown_value(design, "few"), "true");
        let said = value_of(design, "many");
        assert!(
            matches!(said, Err(NoValue::Past(Bound::Work, _))),
            "{said:?}"
        );
    });
}

#[test]
fn chained_equalities_fix_each_unbound_side_in_turn() {
    let text = "type pos = int where self > 0\n\
        fn same(x: int, y: int) → pos\n  | _, _ when x = 3 ∧ x = y → y\n  | _, _ → 1\n";
    design(text, |design| {
        assert_eq!(mets(design, "same"), [Met::Holds, Met::Holds]);
    });
}

#[test]
fn a_binder_over_an_unlisted_type_names_that_type_in_its_reason() {
    let text = "const all_ints: bool = ∀ x ∈ int · x = x\n";
    design(text, |design| {
        let signed = design.signed();
        let said = value_of(design, "all_ints");
        let Err(NoValue::Unread(ty)) = said else {
            panic!("expected Unread(int), got {said:?}");
        };
        assert_eq!(
            fair_base::Plainly(&signed.types().said(ty, signed.names().symbols())).to_string(),
            "int"
        );
    });
}
