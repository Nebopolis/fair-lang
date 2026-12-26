//! What a trace is told of the machines of a design with an error.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Kinds, Std};
use fair_model::{TraceActions, TraceMismatchKind, covering_traces, trace_report};

const DOOR: &str = "\
# fair 1.0
use std.observed { observed }
enum door_state = closed | open | locked
enum door_event = unlatch via observed | shut via observed | bolt via observed
record door { state: door_state, uses: (int where self ≥ 0) = 0 }
var front: door
const most: int = 3
fn limit → int = most
effect used writes uses
  rule r_used must then uses' = uses + 1
machine door_life over front.state on door_event initial closed terminal locked otherwise stay
  closed on unlatch when uses < limit() → open do used
  closed on bolt → locked
  open on shut → closed
rule r_open for door_life must when state = open then state ≠ locked
";

fn std() -> Std {
    let kinds = Kinds::new(Vec::new()).unwrap();
    Std::load(&Declarations::new(kinds, Vec::new()).unwrap()).unwrap()
}

/// The door design with `old` written as `new`.
fn door(std: &Std, old: &str, new: &str) -> Design {
    assert_eq!(DOOR.matches(old).count(), 1, "`{old}` stands once");
    let text = DesignText::read_bytes(DOOR.replace(old, new).as_bytes()).unwrap();
    let file = DesignFile::fair("door.fair".parse().unwrap());
    let design = Design::load(std, [(file, text)].into_iter().collect());
    assert!(design.unread().is_empty(), "`{new}` parses");
    design
}

/// A step the door design allows.
const STEP: &str = "{\"machine\":\"door_life\",\"instance\":\"a\",\"state\":\"closed\",\
                    \"event\":\"bolt\",\"next\":\"locked\"}";

#[test]
fn a_trace_of_a_machine_of_a_design_with_an_error_is_told_and_never_right() {
    let std = std();
    for (old, new, names) in [
        // Its own lines.
        ("bolt → locked", "bolt → opened", "`opened`"),
        ("open on shut", "opened on shut", "`opened`"),
        ("open on shut", "open on slam", "`slam`"),
        ("when uses <", "when used_up <", "`used_up`"),
        ("do used", "do worn", "`worn`"),
        ("initial closed", "initial shut", "`shut`"),
        ("terminal locked", "terminal sealed", "`sealed`"),
        ("over front.state", "over back.state", "`back`"),
        ("on door_event", "on gate_event", "`gate_event`"),
        ("door_life over", "door_life refines gate over", "`gate`"),
        // A rule for it, or for no machine there is.
        ("then state ≠ locked", "then state ≠ sealed", "`sealed`"),
        ("for door_life must", "for door_life must by luck", "`luck`"),
        ("for door_life must", "for gate_life must", "`gate_life`"),
        // What these name, to any depth.
        ("uses' = uses + 1", "uses' = worn + 1", "`worn`"),
        ("used writes uses", "used writes worn", "`worn`"),
        ("int = most", "int = least", "`least`"),
        ("most: int = 3", "most: int = three", "`three`"),
        ("(int where", "(itn where", "`itn`"),
        ("self ≥ 0", "self ≥ zero", "`zero`"),
        ("≥ 0) = 0", "≥ 0) = zero", "`zero`"),
        ("front: door", "front: gate", "`gate`"),
        ("open | locked", "open | locked { by: person }", "`person`"),
        ("| bolt", "| bolt { by: person }", "`person`"),
        // A rule of the design that no `for` ties to the machine.
        (
            "rule r_open for door_life must when state = open then state ≠ locked",
            "rule r_open must then front.state ≠ sealed",
            "`sealed`",
        ),
        // The machine's own state, declared twice.
        (
            "var front: door",
            "var front: door\nvar front: door",
            "`front`",
        ),
        // What the machine does not name.
        (
            "var front",
            "record hinge { size: inch }\nvar front",
            "`inch`",
        ),
        (
            "var front",
            "rule r_far must then hinge = 1\nvar front",
            "`hinge`",
        ),
        ("var front", "fn wide → int = \"a\"\nvar front", "text"),
    ] {
        let design = door(&std, old, new);
        assert!(!design.errors().is_empty(), "`{new}`");
        let judge = design.judge(|_| true);
        let report = trace_report(&judge, STEP, TraceActions::Observed);
        let [told] = report.mismatches.as_slice() else {
            panic!("`{new}`: {:?}", report.mismatches);
        };
        assert_eq!(told.kind, TraceMismatchKind::UnknownMachine, "`{new}`");
        let said = &told.message;
        assert!(
            said.contains("rests on an error")
                && said.contains(names)
                && said.contains("door.fair:"),
            "`{new}`: {said}"
        );
    }
}

#[test]
fn no_witness_is_made_of_a_machine_with_an_error() {
    let std = std();
    // No node of it has a key, which is no error of its machine.
    let whole = door(&std, "most: int = 3", "most: int = 2");
    assert_eq!(whole.errors(), Vec::new());
    let judge = whole.judge(|_| true);
    assert_ne!(covering_traces(&judge, 0).runs, Vec::<Vec<_>>::new());
    let report = trace_report(&judge, STEP, TraceActions::Observed);
    assert_eq!(report.mismatches, Vec::new());

    let broken = door(&std, "var front: door", "var front: door\nvar front: door");
    let judge = broken.judge(|_| true);
    let traces = covering_traces(&judge, 0);
    assert_eq!(traces.runs, Vec::<Vec<_>>::new());
    let all = judge.machines().next().map(|one| one.transitions.clone());
    assert_eq!(Some(traces.untaken), all.filter(|all| !all.is_empty()));
}
