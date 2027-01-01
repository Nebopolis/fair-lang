//! Load rules in `std.load`: capacity breaks, missing limits/rates, `etc`,
//! detached ops, selective fan-out feeds, and rate cycles.

use super::Design;
use fair_base::Plainly;

/// `(code, message)` for each `model.*` finding in `text`.
fn said(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .filter(|shown| shown.code().to_string().starts_with("model."))
        .map(|shown| {
            (
                shown.code().to_string(),
                Plainly(&shown.message()).to_string(),
            )
        })
        .collect()
}

/// A store that holds 4 calls at once and a limit of 2s on its one op.
const STORE: &str = "use std.clock\nuse std.load\ninterface Rows\n  op List(text) → int\n    via \
    clock.limit { most = 2s }\ncomponent client\ncomponent gateway\ncomponent store\n  via \
    load.capacity { most = 4 }\n";

#[test]
fn an_over_finding_names_the_component_and_what_its_flows_bring() {
    let text = format!(
        "{STORE}flow client → store {{ Rows.List }}\n  via load.rate {{ most = 5, per = 1s }}\n\
         flow gateway → store {{ Rows.List }}\n  via load.rate {{ most = 3, per = 1s }}\n  via \
         load.hedged {{ copies = 2 }}\n"
    );
    let findings = said(&text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.breaks");
    assert!(findings[0].1.contains("a.store"), "{}", findings[0].1);
    assert!(findings[0].1.contains("holds = 4"), "{}", findings[0].1);
    assert!(findings[0].1.contains("brings = 22"), "{}", findings[0].1);
}

#[test]
fn an_op_with_no_limit_is_a_hold_that_is_not_known() {
    let text = "use std.load\ninterface Rows\n  op List(text) → int\ncomponent client\ncomponent \
        store\n  via load.capacity { most = 4 }\nflow client → store { Rows.List }\n  via \
        load.rate { most = 1, per = 1s }\n";
    let findings = said(text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.undecided");
    assert!(
        findings[0].1.contains("unstated_limit"),
        "{}",
        findings[0].1
    );
}

#[test]
fn a_flows_own_limit_that_is_tighter_than_the_ops_sets_the_hold() {
    let text = format!(
        "{STORE}flow client → store {{ Rows.List }}\n  via load.rate {{ most = 5, per = 1s }}\n  via \
         clock.limit {{ most = 500ms }}\n"
    );
    assert_eq!(said(&text), Vec::new());
}

#[test]
fn a_flow_that_carries_etc_holds_over_each_op_its_receiver_takes() {
    let text = format!(
        "{STORE}  rule r_list must when Rows.List then answer ≥ 0\nflow client → store \
         {{ etc }}\n  via load.rate {{ most = 5, per = 1s }}\n"
    );
    let findings = said(&text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.breaks");
    assert!(findings[0].1.contains("brings = 10"), "{}", findings[0].1);
}

#[test]
fn a_flow_that_carries_etc_holds_over_an_op_a_rule_of_no_component_serves() {
    let text = format!(
        "{STORE}rule r_list must when Rows.List then answer ≥ 0\nflow client → store {{ etc \
         }}\n  via load.rate {{ most = 5, per = 1s }}\n"
    );
    let findings = said(&text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.breaks");
    assert!(findings[0].1.contains("brings = 10"), "{}", findings[0].1);
}

#[test]
fn a_capacity_that_is_no_number_is_not_known() {
    let text = "use std.load\ncomponent store\n  via load.capacity { most = 1 / 0 }\n";
    let findings = said(text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.undecided");
}

#[test]
fn a_detached_op_has_no_limit_and_holds_nothing() {
    let text = "\
use std.clock
use std.load
use std.process
via clock.limit { most = 10s }
interface Jobs
  op Spawn(text) → int
    via process.detached
component client
component runner
  via load.capacity { most = 1 }
flow client → runner { Jobs.Spawn }
  via load.rate { most = 10, per = 1s }
";
    assert_eq!(said(text), Vec::new());

    // Direct Eval::ends_within check on the detached op returns None even with a folder limit.
    let design = Design::load(text);
    let model = design.modelled();
    let op = model
        .declared::<fair_sema::model::declared::kind::Op>()
        .next()
        .expect("Spawn op");
    let line = model.lines().next();
    let mut eval = fair_interp::eval::Eval::over(design.interpreted());
    assert_eq!(eval.ends_within(op, line).expect("evaluates"), None);
}

#[test]
fn a_reply_flow_into_a_fan_out_sender_does_not_make_downstream_load_unknown() {
    let text = "\
use std.clock
use std.load
use std.observed
enum gst = idle | waiting
enum gev = req | reply
record gw { state: gst }
interface Work
  op Run(text) → int
    via clock.limit { most = 1s }
component client
  via observed.outside
component gateway
  var g: gw
  machine gm over gw.state on gev initial idle
    idle on req → waiting do Work.Run(\"x\")
    waiting on reply → idle
    idle on reply → stay
    waiting on req → stay
component worker
  via load.capacity { most = 4 }
  rule r_run must when Work.Run then send(reply)
flow client → gateway { req }
  via load.rate { most = 2, per = 1s }
flow gateway → worker { Work.Run }
  via load.fan_out { calls = 2 }
flow worker → gateway { reply }
";
    // 2/s * 2 calls * 1s = 4 <= capacity 4, and the unrated reply flow causes no error.
    assert_eq!(said(text), Vec::new());

    // Raising fan_out to 3 exceeds capacity 4 with exact load 6.
    let over = text.replace("calls = 2", "calls = 3");
    let findings = said(&over);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.breaks");
    assert!(findings[0].1.contains("holds = 4"), "{}", findings[0].1);
    assert!(findings[0].1.contains("brings = 6"), "{}", findings[0].1);
}

#[test]
fn a_reply_step_that_fans_out_downstream_still_reports_unknown_rate() {
    let text = "\
use std.clock
use std.load
use std.observed
enum gst = idle | waiting
enum gev = req | reply
record gw { state: gst }
interface Work
  op Run(text) → int
    via clock.limit { most = 1s }
component client
  via observed.outside
component gateway
  var g: gw
  machine gm over gw.state on gev initial idle
    idle on req → waiting do Work.Run(\"x\")
    waiting on reply → idle do Work.Run(\"y\")
    idle on reply → stay
    waiting on req → stay
component worker
  via load.capacity { most = 4 }
  rule r_run must when Work.Run then send(reply)
flow client → gateway { req }
  via load.rate { most = 1, per = 1s }
flow gateway → worker { Work.Run }
  via load.fan_out { calls = 1 }
flow worker → gateway { reply }
";
    let findings = said(text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.undecided");
    assert!(findings[0].1.contains("unstated_rate"), "{}", findings[0].1);
}

#[test]
fn a_rate_that_rests_on_itself_is_undecided() {
    let text = "\
use std.clock
use std.load
interface Work
  op Run(text) → int
    via clock.limit { most = 1s }
component a
component b
  via load.capacity { most = 4 }
flow a → b { Work.Run }
  via load.fan_out { calls = 1 }
flow b → a { Work.Run }
  via load.fan_out { calls = 1 }
";
    let findings = said(text);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].0, "model.undecided", "{findings:#?}");
}
