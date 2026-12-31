//! What a trace of a design's machines is told, and the traces made of them.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::DesignFile;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Judge, Kinds, Std};
use fair_model::TraceGapKind::{NotDecided, NotRecorded};
use fair_model::TraceMismatchKind::{
    FalseGuard, IllegalTransition, MalformedJson, StateDiscontinuity, UnknownField, UnknownMachine,
    UnmodeledAction, VersionMismatch, WrongField,
};
use fair_model::{
    TraceEvent, TraceFieldValue, TraceGapKind, TraceMismatchKind, TraceReport, covering_traces,
    format_jsonl_trace, uncovered_reachable, verify_jsonl_trace, verify_jsonl_trace_report,
};

/// The design of one file, `m/m.fair`, that says `src`.
fn design(src: &str) -> Design {
    let kinds = Kinds::new(Vec::new()).unwrap();
    let std = Std::load(&Declarations::new(kinds, Vec::new()).unwrap()).unwrap();
    let file = DesignFile::fair("m/m.fair".parse().unwrap());
    let text = DesignText::read_bytes(src.as_bytes()).unwrap();
    let design = Design::load(&std, [(file, text)].into_iter().collect());
    let errors = design.errors();
    assert!(
        errors.is_empty(),
        "{:?}",
        errors.first().map(ToString::to_string)
    );
    design
}

fn judge(design: &Design) -> Judge<'_> {
    design.judge(|_| true)
}

/// A step: its state, its event, the next state and the fields it records.
type Step<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, TraceFieldValue)]);

/// The report of a trace of one instance of the machine `m` of the design `src`.
fn traced(src: &str, steps: &[Step<'_>]) -> TraceReport {
    let step = |(state, event, next, fields): &Step<'_>| {
        let step = TraceEvent::step("m.m", Some("g"), *state, *event, *next);
        (fields.iter()).fold(step, |step, (name, value)| {
            step.with_field(*name, value.clone())
        })
    };
    let events: Vec<TraceEvent> = steps.iter().map(step).collect();
    traced_events(src, &events)
}

fn traced_events(src: &str, events: &[TraceEvent]) -> TraceReport {
    let text = format_jsonl_trace(events).unwrap();
    verify_jsonl_trace_report(&judge(&design(src)), &text)
}

fn kinds(report: &TraceReport) -> Vec<(usize, TraceMismatchKind)> {
    (report.mismatches.iter())
        .map(|m| (m.line, m.kind.clone()))
        .collect()
}

fn gaps(report: &TraceReport) -> Vec<(TraceGapKind, &str, usize)> {
    let gaps = report.gaps.iter();
    gaps.map(|gap| (gap.kind.clone(), gap.reason.as_str(), gap.steps))
        .collect()
}

fn not_recorded(field: &str) -> TraceGapKind {
    NotRecorded {
        field: field.to_owned(),
    }
}

fn wrong(field: &str, recorded: &str, allowed: &str) -> TraceMismatchKind {
    WrongField {
        field: field.to_owned(),
        recorded: recorded.to_owned(),
        allowed: vec![allowed.to_owned()],
    }
}

fn held<const N: usize>(each: [(&str, &str); N]) -> TraceMismatchKind {
    let each = each.map(|(name, value)| (name.to_owned(), value.to_owned()));
    FalseGuard { held: each.into() }
}

fn word(value: &str) -> TraceFieldValue {
    TraceFieldValue::Text(value.to_owned())
}

const YES: TraceFieldValue = TraceFieldValue::Bool(true);
const NO: TraceFieldValue = TraceFieldValue::Bool(false);

const DOOR: &str = "\
# fair
enum st = closed | open | locked
enum ev = unlatch | shut | bolt_it
record door { state: st, bolt: bool = false }
effect release writes bolt
  rule r_release must then ¬ bolt'
effect engage writes bolt
  rule r_engage must then bolt'
machine life over door.state on ev initial closed terminal locked otherwise refuse
  closed on unlatch → open do release
  open on shut → closed
  closed on bolt_it → locked do engage
";

#[test]
fn a_trace_that_takes_every_step_as_the_design_has_it_covers_the_machine() {
    let trace = concat!(
        "# fair-trace 1\n",
        r#"{"machine":"m.life","instance":"d1","state":"closed","event":"unlatch","next":"open","fields":{"bolt":false},"actions":["release"]}"#,
        "\n",
        r#"{"machine":"m.life","instance":"d1","state":"open","event":"shut","next":"closed"}"#,
        "\n",
        r#"{"machine":"m.life","instance":"d1","state":"closed","event":"bolt_it","next":"locked","actions":["m.engage"]}"#,
        "\n",
    );
    let design = design(DOOR);
    let report = verify_jsonl_trace_report(&judge(&design), trace);
    assert_eq!(report.mismatches, Vec::new());
    assert_eq!(report.events_checked, 3);
    let covered = &report.coverage[0];
    assert_eq!(
        (covered.states_covered, covered.transitions_covered),
        (3, 3)
    );
    assert_eq!(covered.uncovered_transitions, Vec::new());
}

#[test]
fn an_action_a_field_and_a_state_the_design_does_not_have_there_are_told() {
    let trace = concat!(
        r#"{"machine":"m.life","instance":"d2","state":"closed","event":"unlatch","next":"open","fields":{"bogus":1},"actions":["secret_write"]}"#,
        "\n",
        r#"{"machine":"m.life","instance":"d2","state":"closed","event":"bolt_it","next":"locked"}"#,
        "\n",
    );
    let design = design(DOOR);
    let told = verify_jsonl_trace(&judge(&design), trace);
    let field = "bogus".to_owned();
    let action = "secret_write".to_owned();
    let left = "open".to_owned();
    for kind in [
        UnknownField { field },
        UnmodeledAction { action },
        StateDiscontinuity { left },
    ] {
        assert!(told.iter().any(|e| e.kind == kind), "{kind:?}: {told:?}");
    }
}

#[test]
fn a_mismatch_gives_its_step_by_the_path_of_its_machine() {
    let design = design(DOOR);
    let judge = judge(&design);
    let step = r#"{"machine":"life","instance":"d1","state":"closed","event":"unlatch","next":"locked","fields":{"bolt":true}}"#;
    let told = verify_jsonl_trace(&judge, step);
    let at = TraceEvent::step("m.life", Some("d1"), "closed", "unlatch", "locked")
        .with_field("bolt", YES);
    assert_eq!(
        (told.iter().map(|e| (&e.kind, &e.step))).collect::<Vec<_>>(),
        [(&IllegalTransition, &Some(at))]
    );

    for (line, kind) in [
        ("# fair-trace 0", VersionMismatch),
        ("{", MalformedJson),
        (
            r#"{"machine":"gate","state":"closed","event":"unlatch","next":"open"}"#,
            UnknownMachine,
        ),
    ] {
        let told = verify_jsonl_trace(&judge, line);
        assert_eq!(
            (told.iter().map(|e| (&e.kind, &e.step))).collect::<Vec<_>>(),
            [(&kind, &None)]
        );
    }
}

#[test]
fn a_name_that_two_machines_end_in_names_neither() {
    let two = "\
# fair
enum st = closed | open
enum ev = unlatch | shut
record leaf { state: st }
component door
  var one: leaf
  machine life over one.state on ev initial closed otherwise refuse
    closed on unlatch → open
    open on shut → closed
component gate
  var two: leaf
  machine life over two.state on ev initial closed otherwise refuse
    closed on unlatch → open
    open on shut → closed
";
    let design = design(two);
    let judge = judge(&design);
    let line = r#"{"machine":"life","state":"closed","event":"unlatch","next":"open"}"#;
    let told = verify_jsonl_trace(&judge, line);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].kind, UnknownMachine);
    let said = &told[0].message;
    assert!(
        said.contains("m.door.life") && said.contains("m.gate.life"),
        "{said}"
    );
    let whole = line.replace("\"life\"", "\"m.gate.life\"");
    assert_eq!(verify_jsonl_trace(&judge, &whole), Vec::new());
}

/// The report of a trace of one gun over a machine whose record has the fields `more` too.
fn gun(more: &str, steps: &[Step<'_>]) -> TraceReport {
    let design = format!(
        "\
# fair
use std.observed
interface Api
  op arm()
  op fire()
component user
  via observed.outside
component gun
enum Phase = idle | busy
record State {{ phase: Phase, armed: bool = false, safe: bool = false{more} }}
effect arming writes armed
  rule r_arm must then armed'
effect disarming writes armed
  rule r_disarm must then ¬ armed'
effect making_safe writes safe
  rule r_safe must then safe'
flow user → gun {{ Api.arm, Api.fire }}
machine m of gun over State.phase initial idle otherwise refuse
  idle on Api.arm → idle do arming
  idle on Api.fire
    | armed → busy do disarming
    | else → stay
  busy on Api.arm → stay
  busy on Api.fire → idle do making_safe
"
    );
    traced(&design, steps)
}

#[test]
fn a_recorded_field_holds_what_the_effects_of_its_step_allow() {
    let start = ("idle", "INIT", "idle", &[("armed", NO), ("safe", NO)][..]);
    let armed = ("idle", "arm", "idle", &[("armed", YES), ("safe", NO)][..]);
    let fired = ("idle", "fire", "busy", &[("armed", NO), ("safe", NO)][..]);
    let good = gun("", &[start, armed, fired]);
    assert_eq!((kinds(&good), &good.gaps), (Vec::new(), &Vec::new()));

    // The effect did nothing.
    let unarmed = ("idle", "arm", "idle", &[("armed", NO), ("safe", NO)][..]);
    let lost = gun("", &[start, unarmed]);
    assert_eq!(kinds(&lost), [(3, wrong("armed", "false", "true"))]);

    // A field another step writes changed with it.
    let moved = ("idle", "arm", "idle", &[("armed", YES), ("safe", YES)][..]);
    let beside = gun("", &[start, moved]);
    assert_eq!(kinds(&beside), [(3, wrong("safe", "true", "false"))]);

    // It fired with nothing armed.
    let early = gun("", &[start, fired]);
    assert_eq!(kinds(&early), [(3, held([("armed", "false")]))]);
}

#[test]
fn a_trace_says_what_of_its_steps_it_leaves_unchecked() {
    let start = ("idle", "INIT", "idle", &[("armed", NO), ("safe", NO)][..]);
    let bare = ("idle", "arm", "idle", &[("safe", NO)][..]);
    let fired = ("idle", "fire", "busy", &[("armed", NO), ("safe", NO)][..]);
    let more = ", owner: text = \"\", seen: list[int] = []";
    let report = gun(more, &[start, bare, fired]);
    assert_eq!(kinds(&report), []);
    assert_eq!(
        gaps(&report),
        [
            (not_recorded("armed"), "the trace leaves out `armed`", 1),
            (not_recorded("owner"), "the trace leaves out `owner`", 2),
            (not_recorded("armed"), "no step before records `armed`", 1),
            (NotDecided, "a trace has no way to record `seen`", 2),
        ]
    );
}

#[test]
fn a_case_is_held_to_its_whole_condition_for_some_value_of_what_is_left_out() {
    // The trace says nothing of `seen` and `asked`.
    for (stays, settles_failed) in [
        ("seen < asked ∨ failed", false),
        ("¬ (seen ≥ asked ∧ ¬ failed)", false),
        ("failed ⇒ seen < asked", true),
    ] {
        let design = format!(
            "\
# fair
enum phase = checking | settled
enum event = told | landed
record look {{ phase: phase, seen: int, asked: int, failed: bool }}
effect hear writes failed
  rule r_hear must then failed'
machine m over look.phase on event initial checking otherwise stay
  checking on told → stay do hear
  checking on landed
    | {stays} → stay
    | else → settled
"
        );
        let settled = |failed: bool| {
            let held = [("failed", TraceFieldValue::Bool(failed))];
            let start = ("checking", "INIT", "checking", &held[..]);
            let land = ("checking", "landed", "settled", &held[..]);
            kinds(&traced(&design, &[start, land]))
        };
        assert_eq!(settled(settles_failed), [], "{stays}");
        let failed = (!settles_failed).to_string();
        assert_eq!(
            settled(!settles_failed),
            [(3, held([("failed", failed.as_str())]))],
            "{stays}"
        );
    }
}

const SETTLE: &str = "\
# fair
enum phase = checking | settled
enum reason = lapsed | moved | asked
enum event = landed { late: bool, why: reason, rows: int } | found { late: bool }
record look { phase: phase, failed: bool }
effect fail writes failed
  rule r_fail must then failed'
machine m over look.phase on event initial checking otherwise stay
  checking on found { @late } when late → stay do fail
  checking on landed { @late, @why, etc }
    | failed ∨ late ∨ why = moved → stay
    | else → settled
";

/// The report of a trace that settles [`SETTLE`]'s look on `landed`, which brought `values`,
/// where nothing failed.
fn settled(values: &[(&str, TraceFieldValue)]) -> TraceReport {
    let step = |event| TraceEvent::step("m.m", Some("g"), "checking", event, "checking");
    let start = step("INIT").with_field("failed", NO);
    let land = TraceEvent {
        next: "settled".to_owned(),
        ..step("landed").with_field("failed", NO)
    };
    let land = (values.iter()).fold(land, |land, (name, value)| {
        land.with_input(*name, value.clone())
    });
    traced_events(SETTLE, &[start, land])
}

#[test]
fn a_guard_is_held_to_the_values_its_event_brings() {
    let good = settled(&[("late", NO), ("why", word("asked"))]);
    assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));

    for (late, why, named) in [
        (YES, "asked", ["late", "why"]),
        (NO, "moved", ["m.event.landed.late", "m.event.landed.why"]),
    ] {
        let bad = settled(&[(named[0], late.clone()), (named[1], word(why))]);
        let held = held([
            ("failed", "false"),
            ("m.event.landed.late", &late.to_string()),
            ("m.event.landed.why", why),
        ]);
        assert_eq!(kinds(&bad), [(3, held)]);
    }
}

#[test]
fn a_value_an_event_brings_is_one_of_its_own_and_each_not_checked_is_said() {
    let none = settled(&[("late", NO), ("why", word("late"))]);
    assert_eq!(
        kinds(&none),
        [(
            3,
            WrongField {
                field: "m.event.landed.why".to_owned(),
                recorded: "late".to_owned(),
                allowed: ["lapsed", "moved", "asked"].map(str::to_owned).to_vec(),
            }
        )]
    );

    // One value the trace leaves out may still hold the guard; a recorded one still breaks it.
    let part = settled(&[("why", word("asked"))]);
    let left = (
        not_recorded("m.event.landed.late"),
        "the trace leaves out `m.event.landed.late`",
        1,
    );
    assert_eq!((kinds(&part), gaps(&part)), (vec![], vec![left]));
    assert!(matches!(
        kinds(&settled(&[("why", word("moved"))]))[..],
        [(3, FalseGuard { .. })]
    ));

    // What nothing of the step reads is no gap, and what its event does not bring is one.
    let two = TraceFieldValue::Int(2);
    let more = settled(&[("late", NO), ("why", word("asked")), ("rows", two.clone())]);
    assert_eq!((kinds(&more), gaps(&more)), (vec![], vec![]));
    let other = settled(&[("late", NO), ("why", word("asked")), ("lines", two)]);
    let other = (
        kinds(&other),
        gaps(&other).len(),
        gaps(&other)[0].1.to_owned(),
    );
    assert_eq!(
        other,
        (vec![], 1, "the step takes in no `lines`".to_owned())
    );
}

const HEARD: &str = "\
# fair
enum phase = checking | settled
enum reason = lapsed | moved | asked
enum event = heard { passed: bool, why: reason } | landed { late: bool }
record look { phase: phase, failed: bool, last: reason, owing: bool }
effect hear(passed: bool, why: reason) writes failed, last
  rule r_hear must then (failed' ⇔ failed ∨ ¬ passed) ∧ last' = why
effect stand(owes: bool) writes owing
  rule r_stand must then owing' = owes
machine m over look.phase on event initial checking terminal settled otherwise stay
  checking on heard { @passed, @why } → stay do hear(passed, why)
  checking on landed { @late } when late → settled do stand(late)
  rule r_owing must when phase = settled then owing
";

#[test]
fn a_field_an_effect_sets_from_what_its_event_brings_is_held_to_it() {
    let heard = |values: &[(&str, TraceFieldValue)], failed: bool, last: &str| {
        let step = |event: &str, failed: bool, last: &str| {
            TraceEvent::step("m.m", Some("g"), "checking", event, "checking")
                .with_field("failed", TraceFieldValue::Bool(failed))
                .with_field("last", word(last))
                .with_field("owing", NO)
        };
        let found = (values.iter()).fold(step("heard", failed, last), |step, (name, value)| {
            step.with_input(*name, value.clone())
        });
        traced_events(HEARD, &[step("INIT", false, "lapsed"), found])
    };
    let brought = [("passed", NO), ("why", word("moved"))];
    let good = heard(&brought, true, "moved");
    assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));

    assert_eq!(
        kinds(&heard(&brought, false, "moved")),
        [(3, wrong("failed", "false", "true"))]
    );
    assert_eq!(
        kinds(&heard(&brought, true, "asked")),
        [(3, wrong("last", "asked", "moved"))]
    );

    // What the trace leaves out may have been any value.
    let part = heard(&brought[1..], true, "moved");
    let left = (
        not_recorded("m.event.heard.passed"),
        "the trace leaves out `m.event.heard.passed`",
        1,
    );
    assert_eq!((kinds(&part), gaps(&part)), (vec![], vec![left]));
}

#[test]
fn a_call_reads_the_state_the_calls_before_it_in_its_step_left() {
    let design = "\
# fair
enum phase = idle | busy
enum event = go
type natural = int where self ≥ 0
record lamp { phase: phase, lit: bool, seen: bool, turns: natural }
effect turn writes turns
  rule r_turn must then turns' = turns + 1
effect light writes lit
  rule r_light must then lit'
effect look writes seen
  rule r_look must when lit then seen'
  rule r_dark must when ¬ lit then ¬ seen'
machine m over lamp.phase on event initial idle otherwise stay
  idle on go when turns < 3 → busy do turn, turn, light, look
";
    let went = |seen: bool, turns: i64| {
        let held = |lit: bool, seen: bool, turns: i64| {
            [
                ("lit", TraceFieldValue::Bool(lit)),
                ("seen", TraceFieldValue::Bool(seen)),
                ("turns", TraceFieldValue::Int(turns)),
            ]
        };
        let (start, after) = (held(false, false, 0), held(true, seen, turns));
        traced(
            design,
            &[
                ("idle", "INIT", "idle", &start),
                ("idle", "go", "busy", &after),
            ],
        )
    };
    let good = went(true, 2);
    assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));
    assert_eq!(
        kinds(&went(false, 2)),
        [(3, wrong("seen", "false", "true"))]
    );
    assert_eq!(kinds(&went(true, 1)), [(3, wrong("turns", "1", "2"))]);
}

#[test]
fn a_rule_over_two_fields_after_the_step_is_held_to_both() {
    let design = "\
# fair
enum phase = idle | busy
enum event = go
record lamp { phase: phase, lit: bool, seen: bool }
effect light writes lit, seen
  rule r_light must then lit' ⇔ seen'
machine m over lamp.phase on event initial idle otherwise stay
  idle on go → busy do light
";
    let went = |seen: TraceFieldValue| {
        let start = [("lit", NO), ("seen", NO)];
        let after = [("lit", YES), ("seen", seen)];
        traced(
            design,
            &[
                ("idle", "INIT", "idle", &start),
                ("idle", "go", "busy", &after),
            ],
        )
    };
    let good = went(YES);
    assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));
    assert_eq!(kinds(&went(NO)), [(3, wrong("seen", "false", "true"))]);
}

#[test]
fn a_count_is_held_to_its_value_however_large() {
    let design = "\
# fair
enum phase = counting | counted
enum event = tick | stop
type natural = int where self ≥ 0
record tally { phase: phase, seen: natural, asked: natural }
effect add writes seen
  rule r_add must then seen' = seen + 1
machine m over tally.phase on event initial counting otherwise stay
  counting on tick → stay do add
  counting on stop when seen ≥ asked → counted
";
    let went = |event: &str, next: &str, seen: i64| {
        let held = |seen: i64| {
            [
                ("seen", TraceFieldValue::Int(seen)),
                ("asked", TraceFieldValue::Int(5_000)),
            ]
        };
        let (start, after) = (held(4_000), held(seen));
        let steps = [
            ("counting", "INIT", "counting", &start[..]),
            ("counting", event, next, &after[..]),
        ];
        kinds(&traced(design, &steps))
    };
    assert_eq!(went("tick", "counting", 4_001), []);
    assert_eq!(
        went("tick", "counting", 4_002),
        [(3, wrong("seen", "4002", "4001"))]
    );
    assert_eq!(
        went("stop", "counted", 4_000),
        [(3, held([("asked", "5000"), ("seen", "4000")]))]
    );
}

#[test]
fn a_field_another_machine_writes_is_not_held_to_what_a_step_before_left() {
    let design = "\
# fair
enum phase = off | lit
enum switch = down | up
enum event = warm | start
enum other = press
record lamp { phase: phase, warmed: bool, switch: switch }
var one: lamp
effect warming writes one.warmed
  rule r_warm must then one.warmed'
effect cooling writes one.warmed
  rule r_cool must then ¬ one.warmed'
machine m over one.phase on event initial off otherwise stay
  off on warm → stay do warming
  off on start when one.warmed → lit
machine n over one.switch on other initial down otherwise stay
  down on press → up do cooling
";
    let warmed = |held: TraceFieldValue| [("warmed", held), ("switch", word("down"))];
    let (yes, no) = (warmed(YES), warmed(NO));
    // The other machine cooled it between two steps.
    let cooled = [
        ("off", "INIT", "off", &no[..]),
        ("off", "warm", "off", &yes[..]),
        ("off", "start", "off", &no[..]),
    ];
    let report = traced(design, &cooled);
    assert_eq!((kinds(&report), gaps(&report)), (vec![], vec![]));
    // It starts only where it is warm, which no step of its own changes then.
    let started = [cooled[0], cooled[1], ("off", "start", "lit", &no[..])];
    let told = kinds(&traced(design, &started));
    assert_eq!(told, [(4, held([("warmed", "false")]))]);
    // A step that reads it and then writes it leaves no trace of what it read.
    let cools = design.replace("one.warmed → lit", "one.warmed → lit do cooling");
    let report = traced(&cools, &started);
    let why = "something else may change `warmed` before the step";
    assert_eq!(
        (kinds(&report), gaps(&report)),
        (vec![], vec![(NotDecided, why, 1)])
    );
}

#[test]
fn a_field_nothing_writes_is_held_to_what_the_step_before_left() {
    let src = "\
# fair
enum phase = off | lit | broken
enum event = start | fall
record lamp { phase: phase, dropped: bool }
machine m over lamp.phase on event initial off otherwise stay
  off on start → lit
  lit on fall when dropped → broken
rule r_whole for m must when phase = off then ¬ dropped
";
    let fell = |after: TraceFieldValue| {
        let (whole, after) = ([("dropped", NO)], [("dropped", after)]);
        let steps = [
            ("off", "INIT", "off", &whole[..]),
            ("off", "start", "lit", &whole[..]),
            ("lit", "fall", "broken", &after[..]),
        ];
        kinds(&traced(src, &steps))
    };
    assert_eq!(fell(NO), [(4, held([("dropped", "false")]))]);
    assert_eq!(fell(YES), [(4, held([("dropped", "false")]))]);

    let design = design(src);
    let traces = covering_traces(&judge(&design), 0);
    let untaken: Vec<_> = (traces.untaken.iter()).map(ToString::to_string).collect();
    assert_eq!(untaken, ["lit --(m.event.fall)--> broken"]);
}

#[test]
fn a_machine_stays_only_where_the_values_recorded_leave_the_step_to_no_case() {
    let design = "\
# fair
enum phase = checking | settled
enum event = found { late: bool }
record look { phase: phase, failed: bool }
machine m over look.phase on event initial checking otherwise stay
  checking on found { @late } when late ∧ failed → settled
";
    let stayed = |failed: bool, late: Option<bool>| {
        let step = |event| {
            TraceEvent::step("m.m", Some("g"), "checking", event, "checking")
                .with_field("failed", TraceFieldValue::Bool(failed))
        };
        let found = match late {
            Some(late) => step("found").with_input("late", TraceFieldValue::Bool(late)),
            None => step("found"),
        };
        traced_events(design, &[step("INIT"), found])
    };
    for (failed, late) in [(false, true), (true, false), (false, false)] {
        let report = stayed(failed, Some(late));
        assert_eq!((kinds(&report), gaps(&report)), (vec![], vec![]));
    }
    assert_eq!(kinds(&stayed(true, Some(true))), [(3, IllegalTransition)]);
    let unsaid = stayed(true, None);
    let left = (
        not_recorded("m.event.found.late"),
        "the trace leaves out `m.event.found.late`",
        1,
    );
    assert_eq!((kinds(&unsaid), gaps(&unsaid)), (vec![], vec![left]));
}

#[test]
fn a_guard_over_a_var_is_no_gap_a_fuller_trace_closes() {
    let design = "\
# fair
enum phase = off | lit
enum event = warm | start
record lamp { phase: phase }
var warmed: bool
effect warming writes warmed
  rule r_warm must then warmed'
machine m over lamp.phase on event initial off otherwise refuse
  off on warm → off do warming
  off on start when warmed → lit
";
    let warmed = [
        ("off", "INIT", "off", &[][..]),
        ("off", "warm", "off", &[]),
        ("off", "start", "lit", &[]),
    ];
    let report = traced(design, &warmed);
    assert_eq!(kinds(&report), []);
    assert_eq!(
        gaps(&report),
        [(NotDecided, "a trace has no way to record `m.warmed`", 2)]
    );
}

#[test]
fn a_function_the_design_leaves_open_is_recorded_by_its_path() {
    let design = "\
# fair
enum phase = off | lit
enum event = start
record lamp { phase: phase }
fn is_warm → bool ∈ bool
machine m over lamp.phase on event initial off otherwise stay
  off on start when is_warm() → lit
";
    let start = TraceEvent::step("m.m", Some("g"), "off", "INIT", "off");
    let lit = TraceEvent::step("m.m", Some("g"), "off", "start", "lit");
    let warm = |value| lit.clone().with_input("m.is_warm", value);
    let good = traced_events(design, &[start.clone(), warm(YES)]);
    assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));
    let cold = traced_events(design, &[start.clone(), warm(NO)]);
    assert_eq!(kinds(&cold), [(3, held([("m.is_warm", "false")]))]);
    let unsaid = traced_events(design, &[start, lit]);
    let left = (
        not_recorded("m.is_warm"),
        "the trace leaves out `m.is_warm`",
        1,
    );
    assert_eq!((kinds(&unsaid), gaps(&unsaid)), (vec![], vec![left]));
}

#[test]
fn a_trace_may_stay_only_where_the_machine_does() {
    let staying = "\
# fair
enum st = idle | busy | done
enum ev = go | stop
record item { state: st, lit: bool = false }
var it: item
machine m over it.state on ev initial idle terminal done otherwise stay
  idle on go → busy
  busy on go
    | lit → done
";
    let design_of = design(staying);
    let judge_of = judge(&design_of);
    let kinds = |steps: &[&str]| {
        let line = |step: &&str| format!("{{\"machine\":\"m\",\"instance\":\"1\",{step}}}\n");
        let text: String = steps.iter().map(line).collect();
        let told = verify_jsonl_trace(&judge_of, &text);
        told.into_iter().map(|one| one.kind).collect::<Vec<_>>()
    };
    let went = r#""state":"idle","event":"go","next":"busy""#;
    // `stop` moves neither, and the guard of `busy on go` may not hold.
    assert_eq!(
        kinds(&[r#""state":"idle","event":"stop","next":"idle""#]),
        []
    );
    for stays in [
        r#""state":"busy","event":"stop","next":"busy""#,
        r#""state":"busy","event":"go","next":"busy""#,
        r#""state":"busy","event":"stop","next":"busy","fields":{"lit":false}"#,
    ] {
        assert_eq!(kinds(&[went, stays]), [], "{stays}");
    }
    for wrong in [
        r#""state":"idle","event":"go","next":"idle""#,
        r#""state":"idle","event":"stop","next":"busy""#,
        r#""state":"idle","event":"none","next":"idle""#,
    ] {
        assert_eq!(kinds(&[wrong]), [IllegalTransition], "{wrong}");
    }
    let act = r#""state":"idle","event":"stop","next":"idle","actions":["act"]"#;
    let action = "act".to_owned();
    assert_eq!(kinds(&[act]), [UnmodeledAction { action }]);

    let refusing = design(&staying.replace("otherwise stay", "otherwise refuse"));
    let line = r#"{"machine":"m","state":"idle","event":"stop","next":"idle"}"#;
    assert_eq!(verify_jsonl_trace(&judge(&refusing), line).len(), 1);
}

#[test]
fn the_traces_made_of_a_machine_take_each_transition_and_are_held_to_it() {
    let taking = "\
# fair
use std.observed
interface Api
  op take() → bool
  op drop_it()
component user
  via observed.outside
component srv
enum Phase = free | held
record State { phase: Phase, ready: bool = false, locked: bool = false }
effect prepare writes ready
  rule r_prep must then ready'
effect acquire writes locked
  rule r_acq must then locked'
effect release writes locked
  rule r_rel must then ¬ locked'
flow user → srv { Api.take, Api.drop_it }
machine m of srv over State.phase initial free otherwise refuse
  free on Api.take
    | ¬ ready → held do prepare, acquire gives true
    | or → held do acquire gives true
    | or → stay gives false
  held on Api.take → stay gives false
  held on Api.drop_it → free do release
rule r_held for m must when phase = held then (ready ∧ locked)
rule r_free for m must when phase = free then ¬ locked
";
    for src in [DOOR, SETTLE, HEARD, taking] {
        let design = design(src);
        let judge = judge(&design);
        let traces = covering_traces(&judge, 0);
        assert_eq!(traces.untaken, Vec::new());
        let flat: Vec<TraceEvent> = traces.runs.into_iter().flatten().collect();
        assert!(
            flat.iter().any(|event| !event.fields.is_empty()),
            "{flat:?}"
        );
        let text = format_jsonl_trace(&flat).unwrap();
        let report = verify_jsonl_trace_report(&judge, &text);
        assert_eq!((kinds(&report), gaps(&report)), (vec![], vec![]), "{text}");
        assert!(report.is_complete(), "{:?}", report.coverage);

        // Without the last step the transition only it takes is not covered.
        let text = format_jsonl_trace(&flat[..flat.len() - 1]).unwrap();
        let part = verify_jsonl_trace_report(&judge, &text);
        assert_eq!(part.mismatches, Vec::new());
        assert_eq!(part.coverage[0].uncovered_transitions.len(), 1);
    }
}

#[test]
fn a_transition_no_run_takes_is_told_of_the_traces_made() {
    let design = design(
        "\
# fair
enum phase = off | lit | broken
enum event = start | fall
record lamp { phase: phase, dropped: bool }
machine m over lamp.phase on event initial off otherwise stay
  off on start → lit
  lit on fall when dropped ∧ ¬ dropped → broken
",
    );
    let judge = judge(&design);
    let traces = covering_traces(&judge, 0);
    let untaken: BTreeMap<_, _> = (traces.untaken.iter())
        .map(|one| (one.from.as_str(), one.to.as_str()))
        .collect();
    assert_eq!(untaken, BTreeMap::from([("lit", "broken")]));
    assert_eq!(traces.runs.len(), 1);
}

/// Only `r_note`, over a step, reads `todos`, so `r_few` rules no run out and none needs a list.
#[test]
fn a_run_is_found_beside_a_rule_over_a_step_that_reads_another_place() {
    let design = design(
        "\
# fair
enum phase = open | active | done
enum event = start | finish | reopen
record item { state: phase, finished: int?, reopens: int }
var todos: (list[item] where length(self) ≤ 100)
rule r_few must then (count x ∈ todos · x.state ≠ phase.done) ≤ 90
effect note(n: int)
rule r_note must then ¬ note(count x ∈ todos · x.state = phase.done)
effect stamp writes finished
  rule r_stamp must then finished' ≠ none
effect clear writes finished
  rule r_clear must then finished' = none
effect bump writes reopens
  rule r_bump must then reopens' = reopens + 1
machine m over item.state on event initial open otherwise stay
  open on start → active
  active on finish → done do stamp
  done on reopen
    | reopens < 3 → active do clear, bump
    | else → stay
  rule r_done must when state = done then finished ≠ none
  rule r_live must when state ≠ done then finished = none
  rule r_most must then reopens ≤ 3
",
    );
    let traces = covering_traces(&judge(&design), 0);
    assert_eq!(traces.untaken, Vec::new());
}

#[test]
fn two_cases_between_the_same_states_are_covered_one_by_one() {
    let design = design(
        "\
# fair
enum phase = cold | hot
enum event = heat | cool
record stove { phase: phase, power: int }
machine m over stove.phase on event initial cold otherwise stay
  cold on heat
    | power > 3 → hot
    | or → hot
  hot on cool → cold
",
    );
    let judge = judge(&design);
    let machine = judge.machines().next().unwrap();
    let left_by = |power: i64| {
        let step = |state: &str, event: &str, next: &str| {
            TraceEvent::step("m.m", Some("g"), state, event, next)
                .with_field("power", TraceFieldValue::Int(power))
        };
        let events = [step("cold", "INIT", "cold"), step("cold", "heat", "hot")];
        let text = format_jsonl_trace(&events).unwrap();
        let report = verify_jsonl_trace_report(&judge, &text);
        assert_eq!(report.mismatches, Vec::new());
        let left = uncovered_reachable(machine, &[report]);
        left.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let cool = "hot --(m.event.cool)--> cold";
    assert_eq!(left_by(5), ["cold --(m.event.heat)--> hot #2", cool]);
    assert_eq!(left_by(1), ["cold --(m.event.heat)--> hot", cool]);
}
