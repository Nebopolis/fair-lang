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
    todo!()
}

/// The flows check's codes on `text`.
fn flows(text: &str) -> Vec<&'static DeclaredCode> {
    todo!()
}

#[test]
fn a_send_no_flow_from_its_component_carries_is_one_finding() {
    todo!()
}

#[test]
fn an_item_a_flow_carries_to_a_receiver_that_takes_it_nowhere_is_one_finding() {
    todo!()
}

#[test]
fn the_delivery_query_answers_the_component_that_brings_an_event() {
    todo!()
}

#[test]
fn rules_over_flows_decide_in_a_design_of_many_flows() {
    todo!()
}
