//! What a checker answers for a machine that rests on an error of its design.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Kinds, Std};
use fair_model::{BuiltinChecker, CheckOutcome, check_design};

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

/// What the search answers for each machine of the door design with `old` written as `new`.
fn answers(std: &Std, old: &str, new: &str) -> Vec<(String, CheckOutcome)> {
    assert_eq!(DOOR.matches(old).count(), 1, "`{old}` stands once");
    let text = DesignText::read_bytes(DOOR.replace(old, new).as_bytes()).unwrap();
    let file = DesignFile::fair("door.fair".parse().unwrap());
    let design = Design::load(std, [(file, text)].into_iter().collect());
    assert!(design.unread().is_empty(), "`{new}` parses");
    (check_design(&design, &BuiltinChecker).into_iter())
        .map(|(machine, outcome)| (machine.source_name, outcome))
        .collect()
}

#[test]
fn a_machine_that_rests_on_an_error_is_told_and_never_passes() {
    let kinds = Kinds::new(Vec::new()).unwrap();
    let std = Std::load(&Declarations::new(kinds, Vec::new()).unwrap()).unwrap();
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
    ] {
        let found = answers(&std, old, new);
        let [(machine, CheckOutcome::Unavailable { reason })] = found.as_slice() else {
            panic!("`{new}`: {found:?}");
        };
        assert_eq!(machine, "door_life", "`{new}`");
        assert!(
            reason.contains(names) && reason.contains("door.fair:"),
            "`{new}`: {reason}"
        );
    }
    for (old, new) in [
        ("most: int = 3", "most: int = 2"),
        ("var front", "record hinge { size: inch }\nvar front"),
        ("var front", "rule r_far must then hinge = 1\nvar front"),
        ("var front", "fn wide → int = inch\nvar front"),
    ] {
        let found = answers(&std, old, new);
        let [(_, CheckOutcome::Passed { .. })] = found.as_slice() else {
            panic!("`{new}` is no part of the machine: {found:?}");
        };
    }
}
