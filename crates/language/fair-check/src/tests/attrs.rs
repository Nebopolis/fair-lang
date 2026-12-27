//! The attributes in effect on each node of a design, and what the
//! attributes check finds in them.

use super::{Design, Outcome, Read as _};
use crate::codes::AttrsCode;
use fair_base::DeclaredCode;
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
        attrs("record r {}\n  via latest\n"),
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
                Outcome::Held { .. } | Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
            });
        widens.collect::<Vec<_>>()
    });
    let words = "{2, 5} neither equals nor narrows {1, 2, 3}, the value it inherits";
    assert_eq!(shown, [words]);
}
