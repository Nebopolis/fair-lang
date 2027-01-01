//! The attributes in effect on each node of a design, and what the
//! attributes check finds in them.

use super::{Design, Outcome, Read as _};
use crate::codes::AttrsCode;
use fair_base::{DeclaredCode, Plainly};
use fair_sema::model::declared::kind;

/// Loads `text` as the one file of a design and hands it to `read`.
fn with<T>(text: &str, read: impl FnOnce(&Design) -> T) -> T {
    read(&Design::load(text))
}

/// The attributes check's codes on `text`.
fn attrs(text: &str) -> Vec<&'static DeclaredCode> {
    with(text, |design| {
        let checked = design.checked();
        let codes = checked.findings().filter_map(|shown| {
            let code = shown.code();
            AttrsCode::DECLARED.contains(&code).then_some(code)
        });
        codes.collect()
    })
}

#[test]
fn an_attribute_on_a_folder_is_in_effect_on_a_flow_in_it() {
    let text = "via access { scope = all }\ncomponent a\ncomponent b\nflow a → b { etc }\n";
    let from = with(text, |design| {
        let modelled = design.modelled();
        let flow = modelled.lines().next().expect("one flow");
        let each = modelled.effects_at(flow.at()).map(|(_, chain)| {
            let nearest = chain.first().expect("one reaches it");
            let on = nearest.on_declared().expect("a declaration carries it");
            on.as_kind::<kind::Module>().is_some()
        });
        each.collect::<Vec<_>>()
    });
    assert_eq!(from, [true]);
}

#[test]
fn an_attribute_on_a_kind_its_type_does_not_list_is_one_finding() {
    assert_eq!(
        attrs("record r {}\n  via delivers\n"),
        [AttrsCode::Place.declared()]
    );
}

#[test]
fn a_value_that_widens_the_one_it_inherits_breaks_with_both_values() {
    let text = "record allow { only: set[int] }\n  via attr { on = { folder, `record` } }\n\
        via allow { only = 1 .. 3 }\nrecord r {}\n  via allow { only = { 2, 5 } }\n";
    let shown = with(text, |design| {
        let checked = design.checked();
        let widens = checked
            .ledger
            .rows()
            .iter()
            .filter_map(|row| match row.outcome() {
                Outcome::Asked { decided, .. } => decided.shown(),
                Outcome::Held { .. } | Outcome::NotAsked(_) => None,
            });
        widens.collect::<Vec<_>>()
    });
    let words = "{2, 5} neither equals nor narrows {1, 2, 3}, the value it inherits";
    assert_eq!(shown, [words]);
}

fn refinement_codes(text: &str) -> Vec<&'static DeclaredCode> {
    with(text, |design| {
        let checked = design.checked();
        checked
            .findings()
            .filter_map(|shown| {
                let code = shown.code();
                (code == fair_types::codes::TypesCode::Refinement.declared()
                    || code == fair_types::codes::TypesCode::Undecided.declared()
                    || code == crate::codes::StepsCode::Breaks.declared()
                    || code == crate::codes::StepsCode::Undecided.declared()
                    || AttrsCode::DECLARED.contains(&code))
                .then_some(code)
            })
            .collect()
    })
}

#[test]
fn attribute_record_invariant_checks_literal_default_param_and_inherited_fields() {
    let ref_code = fair_types::codes::TypesCode::Refinement.declared();
    // Literal breaking where
    assert_eq!(
        refinement_codes(
            "record size_is { n: int } where n > 0\n  via attr { on = { `fn` } }\n\
             fn f(x: int) → int = x\n  via size_is { n = 0 }\n"
        ),
        [ref_code]
    );
    // Default breaking where
    assert_eq!(
        refinement_codes(
            "record level { n: int = 0 } where n > 0\n  via attr { on = { `fn` } }\n\
             fn f(x: int) → int = x\n  via level\n"
        ),
        [ref_code]
    );
    // Unconstrained parameter breaks where; refined parameter satisfies where
    assert_eq!(
        refinement_codes(
            "record level { n: int } where n > 0\n  via attr { on = { `fn` } }\n\
             fn f(x: int) → int = x\n  via level { n = x }\n"
        ),
        [ref_code]
    );
    assert_eq!(
        refinement_codes(
            "record level { n: int } where n > 0\n  via attr { on = { `fn` } }\n\
             fn f(x: (int where self > 0)) → int = x\n  via level { n = x }\n"
        ),
        Vec::<&DeclaredCode>::new()
    );
    // Inherited field used in effect: parent sets high = 20 (overriding default 10),
    // child writes low = 15 -> effective { low = 15, high = 20 } holds.
    assert_eq!(
        refinement_codes(
            "record bounds { low: int = 0, high: int = 10 } where low ≤ high\n  \
             via attr { on = { `fn`, folder } }\n\
             via bounds { high = 20 }\n\
             fn f(x: int) → int = x\n  via bounds { low = 15 }\n"
        ),
        Vec::<&DeclaredCode>::new()
    );
    // Inherited field breaks invariant when child narrows another field; error stands on child's via.
    let inherited_break = "record allowed { xs: set[int], ys: set[int] } where xs ⊆ ys\n  \
         via attr { on = { `fn`, folder } }\n\
         via allowed { xs = { 1, 2 }, ys = { 1, 2, 3 } }\n\
         fn f(x: int) → int = x\n  via allowed { ys = { 1 } }\n";
    with(inherited_break, |design| {
        let checked = design.checked();
        let findings: Vec<_> = checked.findings().collect();
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].code(), ref_code);
        let span = findings[0].span();
        // `Design::load` prepends `# fair\n`, so locate the span relative to the whole file text.
        let full = format!("# fair\n{inherited_break}");
        let line = &full[span.start() as usize..span.end() as usize];
        assert_eq!(line, "allowed");
        assert!(span.start() as usize > full.find("fn f").expect("fn f"));
    });
}

#[test]
fn variant_spread_invariant_holds_when_read_and_breaks_when_violated_in_value_or_step() {
    let ref_code = fair_types::codes::TypesCode::Refinement.declared();
    // Reading a variant value assumes its spread record's invariant.
    with(
        "record parcel { w: int } where w > 0\n\
         enum delivery = boxed { ...parcel } | loose\n\
         fn weight(d: delivery) → int = match d | boxed { @w } → w | loose → 1\n  \
         rule r_pos must then result > 0\n",
        |design| {
            let checked = design.checked();
            let msgs: Vec<_> = checked
                .findings()
                .map(|f| format!("{}: {:?}", f.code(), f.message()))
                .collect();
            assert_eq!(msgs, Vec::<String>::new());
        },
    );
    // Spread record invariant referencing `self` as a whole record works on a variant.
    with(
        "record parcel { w: int } where ok(self)\n\
         fn ok(p: parcel) → bool = p.w > 0\n\
         enum delivery = boxed { ...parcel } | loose\n\
         fn weight(d: delivery) → int = match d | boxed { @w } → w | loose → 1\n  \
         rule r_pos must then result > 0\n",
        |design| {
            let checked = design.checked();
            let msgs: Vec<_> = checked
                .findings()
                .map(|f| format!("{}: {:?}", f.code(), f.message()))
                .collect();
            assert_eq!(msgs, Vec::<String>::new());
        },
    );
    // A generic record spread in two variants at different type arguments checks its invariant.
    assert_eq!(
        refinement_codes(
            "record wrap[T] { v: T, n: int } where n > 0\n\
             enum patch[T] = put { ...wrap[T] } | fixed { ...wrap[int] }\n\
             const ok: patch[text] = patch.put { v = \"a\", n = 1 }\n\
             const bad: patch[text] = patch.fixed { v = 1, n = 0 }\n"
        ),
        [ref_code]
    );
    // A step writing a variant payload that breaks its spread record's invariant fails.
    let step_breaks = refinement_codes(
        "record parcel { w: int } where w > 0\n\
         enum delivery = boxed { ...parcel } | loose\n\
         enum phase = idle | sent\n\
         enum ev = go { n: int }\n\
         record job { state: phase, item: delivery }\n\
         component worker\n  var j: job\n  effect pack(n: int) writes j.item\n    \
           rule r_pack must then j.item' := delivery.boxed { w = n }\n  \
         machine m over j.state on ev initial idle\n    \
           idle on go { @n } → sent do pack(n)\n",
    );
    assert!(
        step_breaks.contains(&ref_code)
            || step_breaks.contains(&crate::codes::StepsCode::Breaks.declared()),
        "expected step writing invalid variant payload to fail, got {step_breaks:?}"
    );
}

#[test]
fn condition_field_narrows_by_implication_and_reports_counterexample_state() {
    let base = "use std.observed\n\
        var n: int\n\
        component client\n  via observed.outside\n\
        component server\n\
        interface Api\n  op Ping()\n";

    // Narrower condition (`n > 10` implies `n > 5`) holds.
    assert_eq!(
        attrs(&format!(
            "{base}via access {{ scope = own, unless = n > 5 }}\n\
             flow client → server {{ Api.Ping }}\n  via access {{ unless = n > 10 }}\n"
        )),
        Vec::<&'static DeclaredCode>::new()
    );

    // `false` implies any condition.
    assert_eq!(
        attrs(&format!(
            "{base}via access {{ scope = own, unless = n > 5 }}\n\
             flow client → server {{ Api.Ping }}\n  via access {{ unless = false }}\n"
        )),
        Vec::<&'static DeclaredCode>::new()
    );

    // Wider condition (`n > 0` does not imply `n > 5`) fails with `attrs.widens` and a state for `n`.
    with(
        &format!(
            "{base}via access {{ scope = own, unless = n > 5 }}\n\
             flow client → server {{ Api.Ping }}\n  via access {{ unless = n > 0 }}\n"
        ),
        |design| {
            let checked = design.checked();
            let widens: Vec<_> = checked
                .ledger
                .rows()
                .iter()
                .filter_map(|row| match row.outcome() {
                    Outcome::Asked { decided, .. } => decided.shown(),
                    Outcome::Held { .. } | Outcome::NotAsked(_) => None,
                })
                .collect();
            assert_eq!(widens.len(), 1, "expected one attrs.widens, got {widens:?}");
            assert!(
                widens[0].contains("widens the condition it inherits when")
                    && widens[0].contains("= 1"),
                "expected counterexample state naming `n`, got {}",
                widens[0]
            );
        },
    );

    // Constant `true` widens constant `false`.
    assert_eq!(
        attrs(&format!(
            "{base}via access {{ scope = own, unless = false }}\n\
             flow client → server {{ Api.Ping }}\n  via access {{ unless = true }}\n"
        )),
        [AttrsCode::Widens.declared()]
    );
}

#[test]
fn two_lifespans_on_one_node_conflict_at_the_second() {
    let common = "use std.process\nenum tab_event = closed\n\
        record opened {}\n  via attr { on = { `component` } }\n  via lifespan { ends = tab_event.closed }\n";
    let two_on_one = format!("{common}component page\n  via process.runs\n  via opened\n");
    let source = format!("# fair\n{two_on_one}");
    let findings = with(&two_on_one, |design| {
        let checked = design.checked();
        checked
            .findings()
            .filter(|shown| shown.code() == AttrsCode::Conflicts.declared())
            .map(|shown| {
                let start = usize::try_from(shown.span().start()).expect("a small file");
                let end = usize::try_from(shown.span().end()).expect("a small file");
                (
                    source[start..end].trim().to_owned(),
                    Plainly(&shown.message()).to_string(),
                )
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].0, "opened",
        "stood at the second via: {findings:?}"
    );
    assert_eq!(
        findings[0].1,
        "via `a.opened` conflicts with via `std.process.runs` from the component `a.page`"
    );

    let nested = format!("{common}via process.runs\ncomponent page\n  via opened\n");
    assert_eq!(attrs(&nested), Vec::<&DeclaredCode>::new());
}

#[test]
fn reads_held_requires_a_single_parameter() {
    let text = "\
use std.store
fn ok_read(f: store.file[text]) → text
  via reads_held
fn two_args(f: store.file[text], k: int) → text
  via reads_held
fn zero_args → text
  via reads_held
";
    assert_eq!(
        attrs(text),
        [
            AttrsCode::ReadsHeld.declared(),
            AttrsCode::ReadsHeld.declared()
        ]
    );
}
