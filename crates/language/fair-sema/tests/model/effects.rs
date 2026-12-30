//! What a signature reads and writes, through the calls it makes.

use crate::common::{ModelDesign, design as read};
use fair_base::Plainly;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::StepRef;
use fair_sema::model::place::ReachAt;

/// Loads `text` as the one file of a design, and gives `with` the design.
fn design<T>(text: &str, with: impl FnOnce(&ModelDesign) -> T) -> T {
    let text = format!("# fair\n{text}");
    let design = read(&[("a/x.fair", &text)]);
    let said: Vec<String> = (design.diags().into_iter())
        .map(|diag| diag.what().to_string())
        .collect();
    assert_eq!(said, Vec::<String>::new(), "the design is clean");
    with(&design)
}

fn doer_named<'d>(design: &'d ModelDesign, name: &str) -> Declared<'d, kind::DoerDecl> {
    design
        .modelled()
        .declared_by_design::<kind::DoerDecl>()
        .find(|d| d.name().as_str() == name)
        .expect("the design declares the doer")
}

fn step_on<'d>(design: &'d ModelDesign, event: &str) -> StepRef<'d> {
    let machine = design
        .modelled()
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("the design declares a machine")
        .model()
        .expect("the machine is modelled")
        .expect("the machine has a model");
    machine
        .steps()
        .find(|step| step.events().any(|e| e.name().as_str() == event))
        .expect("the machine has a step on the event")
}

/// Each place `reach` names, formatted through `place.said()`.
fn places_said(reach: &ReachAt<'_>) -> Vec<String> {
    let Some(places) = reach.places() else {
        panic!("it reaches some places: {reach:?}");
    };
    places
        .iter()
        .map(|place| Plainly(&place.said()).to_string())
        .collect()
}

#[test]
fn an_effect_writes_what_its_callee_writes_of_its_argument() {
    let text = "record pool { held: int, most: int }\nvar p: pool\n\
        effect bump(c: pool) writes c.held\neffect top do bump(p)\n";
    design(text, |design| {
        assert_eq!(
            places_said(&doer_named(design, "top").callee().writes()),
            ["`a.pool.held` of `a.p`"]
        );
    });
}

#[test]
fn a_call_of_an_undescribed_function_of_the_design_reads_everything() {
    let text = "var k: int\n\
        fn undescribed(x: int) → int\n\
        fn f(x: int) → int = undescribed(x)\n\
        fn known(x: int) → int = x\n\
        enum s = a | b\n\
        enum ev = call_undescribed | call_known | call_std\n\
        record r { state: s }\n\
        machine m over r.state on ev initial a terminal b otherwise stay\n\
        \x20 a on call_undescribed when f(1) = 0 → b\n\
        \x20 a on call_known when known(1) = 0 → b\n\
        \x20 a on call_std when pow(2, k) = 0 → b\n";
    design(text, |design| {
        let reads = |event| step_on(design, event).reads();
        assert!(reads("call_undescribed").places().is_none());
        assert!(reads("call_known").places().is_some());
        assert_eq!(places_said(&reads("call_std")), ["`a.k`"]);
    });
}

#[test]
fn a_function_its_own_rules_state_reads_its_arguments_and_what_they_read() {
    let text = "var n: int\nvar k: int\n\
        fn stated(x: int) → int\n  rule r_stated must then result ≥ x\n\
        fn beside(x: int) → int\n  rule r_beside must then result ≥ n\n\
        fn allowed(x: int) → int\n  rule r_allowed may then result ≥ x\n\
        enum s = a | b\n\
        enum ev = call_stated | call_beside | call_allowed\n\
        record r { state: s }\n\
        machine m over r.state on ev initial a terminal b otherwise stay\n\
        \x20 a on call_stated when stated(k) = 0 → b\n\
        \x20 a on call_beside when beside(1) = 0 → b\n\
        \x20 a on call_allowed when allowed(1) = 0 → b\n";
    design(text, |design| {
        let reads = |event| step_on(design, event).reads();
        assert_eq!(places_said(&reads("call_stated")), ["`a.k`"]);
        assert_eq!(places_said(&reads("call_beside")), ["`a.n`"]);
        assert!(reads("call_allowed").places().is_none());
    });
}

#[test]
fn a_recursive_pair_reads_what_either_reads() {
    let text = "var n: int\n\
        fn even(k: int) → bool = (k = n) ∨ odd(k - 1)\n\
        fn odd(k: int) → bool = (k ≠ 0) ∧ even(k - 1)\n\
        enum s = a | b\n\
        enum ev = run_odd | run_even\n\
        record r { state: s }\n\
        machine m over r.state on ev initial a terminal b otherwise stay\n\
        \x20 a on run_odd when odd(1) → b\n\
        \x20 a on run_even when even(1) → b\n";
    design(text, |design| {
        assert_eq!(places_said(&step_on(design, "run_odd").reads()), ["`a.n`"]);
        assert_eq!(places_said(&step_on(design, "run_even").reads()), ["`a.n`"]);
    });
}

#[test]
fn inequality_and_non_membership_make_calls_under_them_without_extra_nodes() {
    let text = "var n: int\n\
        effect step(k: int) writes n\n\
        effect eq_caller\n  rule r_eq must then step(1) = false\n\
        effect neq_caller\n  rule r_neq must then step(1) ≠ false\n\
        effect notin_caller\n  rule r_notin must then step(1) ∉ {false}\n\
        effect not_caller\n  rule r_not must then ¬step(1)\n";
    design(text, |design| {
        let model = design.modelled();
        let made_count = |name: &str| {
            model
                .declared_by_design::<kind::DoerDecl>()
                .find(|d| d.name().as_str() == name)
                .expect("the design declares the doer")
                .frame_writes()
                .calls
                .len()
        };
        assert_eq!(made_count("eq_caller"), 1);
        assert_eq!(made_count("neq_caller"), 1);
        assert_eq!(made_count("notin_caller"), 1);
        assert_eq!(made_count("not_caller"), 0);

        let symbols = design.signed().names().symbols();
        let node_count = |rule_name: &str| {
            let body = model
                .written_bodies()
                .find(|body| symbols.get(body.owner()).name().as_str() == rule_name)
                .expect("the rule has a body");
            body.nodes().count()
        };
        assert_eq!(node_count("r_neq"), node_count("r_eq"));
    });
}
