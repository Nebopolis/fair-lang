//! The data flow of a design, what the flows check finds in it, and who
//! can deliver an event to a machine.

use super::Design;
use crate::codes::{FlowsCode, StepsCode};
use fair_base::DeclaredCode;
use fair_sema::model::declared::kind;
use fair_sema::model::lines::LineRef;

/// A server whose machine sends `tick` to itself, and the outside that
/// sends it `go`.
const SERVER: &str = "use std.observed\nenum state = idle | busy\nenum event = go | tick\n\
    enum note = ping\nrecord task { state: state }\ncomponent client\n  via observed.outside\n\
    component server\n  var t: task\n  machine m over task.state on event initial idle\n\
    \x20   idle on go → busy do send(tick)\n    busy on tick → idle\n    idle on tick → stay\n\
    \x20   busy on go → stay\nflow client → server { go }\n";

/// Loads `text` as the one file of a design and hands it to `read`.
fn with<T>(text: &str, read: impl FnOnce(&Design) -> T) -> T {
    read(&Design::load(text))
}

/// The flows check's codes on `text`.
fn flows(text: &str) -> Vec<&'static DeclaredCode> {
    with(text, |design| {
        let checked = design.checked();
        let codes = checked.findings().filter_map(|shown| {
            let code = shown.code();
            FlowsCode::DECLARED.contains(&code).then_some(code)
        });
        codes.collect()
    })
}

#[test]
fn a_send_no_flow_from_its_component_carries_is_one_finding() {
    assert_eq!(flows(SERVER), [FlowsCode::Uncarried.declared()]);
}

#[test]
fn an_item_a_flow_carries_to_a_receiver_that_takes_it_nowhere_is_one_finding() {
    let text =
        format!("{SERVER}flow server → server {{ tick }}\nflow client → server {{ ping }}\n");
    assert_eq!(flows(&text), [FlowsCode::Untaken.declared()]);
}

#[test]
fn the_delivery_query_answers_the_component_that_brings_an_event() {
    let text = format!("{SERVER}flow server → server {{ tick }}\n");
    let from = with(&text, |design| {
        let modelled = design.modelled();
        let machine = (modelled.declared::<kind::Machine>())
            .find(|machine| machine.home().is_some())
            .expect("one machine");
        let model = machine
            .model()
            .expect("the machine is modelled")
            .expect("the machine reads");
        let go = model.events().next().expect("go is the first event");
        assert!(model.delivers(go));
        let each = model.origins(go).map(|origin| {
            let from = |line: LineRef<'_>| line.from().name().as_str().to_owned();
            origin.map_or_else(|| "other".to_owned(), from)
        });
        each.collect::<Vec<_>>()
    });
    assert_eq!(from, ["client"]);
}

#[test]
fn rules_over_flows_decide_in_a_design_of_many_flows() {
    let count = 65;
    let components: Vec<String> = (1..=count).map(|n| format!("component c{n}")).collect();
    let flows: Vec<String> = (0..count)
        .map(|n| format!("flow c{n} → c{} {{ I.X }}", n + 1))
        .collect();
    let parts: Vec<String> = (1..=count).map(|n| format!("c{n}")).collect();
    let text = format!(
        "use std.observed\ninterface I\n  op X(int)\ncomponent c0\n  via observed.outside\n\
        {}\n{}\n\
        const outside: set[KIND[`component`]] = {{ c0 }}\n\
        const parts: set[KIND[`component`]] = {{ {} }}\n\
        rule r_bound must then ∀ f ∈ flows · (f.from ∈ outside ⇒ f.to ∈ parts ∪ outside)\n\
        rule r_marked must then (\n  \
        ∀ f ∈ flows · (attr_of(f.from, observed.outside) ≠ none ⇒ f.from ∈ outside)\n)\n\
        fn hop(a: KIND[`component`], b: KIND[`component`], item: KIND[`op` ∪ variant]) = (\n  \
        ∃ f ∈ flows · f.from = a ∧ f.to = b ∧ item ∈ f.items\n)\n\
        rule j_kept must then hop(c0, c1, I.X) ∧ hop(c{}, c{count}, I.X)\n\
        rule j_back must then hop(c1, c0, I.X)\n",
        components.join("\n"),
        flows.join("\n"),
        parts.join(", "),
        count - 1,
    );
    // The file the design reads, whose bytes a finding's span counts.
    let source = format!("# fair\n{text}");
    let found = with(&text, |design| {
        let checked = design.checked();
        let found = checked.findings().filter_map(|shown| {
            let code = shown.code();
            let start = usize::try_from(shown.span().start()).expect("a small file");
            let line = source[..start].rfind('\n').map_or(0, |end| end + 1);
            let rule = source[line..].split(' ').nth(1).expect("a named node");
            (!FlowsCode::DECLARED.contains(&code)).then(|| (code, rule.to_owned()))
        });
        found.collect::<Vec<_>>()
    });
    assert_eq!(found, [(StepsCode::Breaks.declared(), "j_back".to_owned())]);
}
