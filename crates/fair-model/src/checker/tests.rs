use std::collections::BTreeMap;

use super::*;
use crate::lower::lower_machine;
use fair_base::NodePath;
use fair_form::Format as _;
use fair_lang::MachineSpec;

/// The machines of a design of one file, `m/m.fair`, that says `src`.
fn lowered(src: &str) -> Vec<LoweredMachine> {
    let kinds = fair_lang::Kinds::new(Vec::new()).unwrap_or_else(|e| panic!("kinds failed: {e:?}"));
    let decls = fair_lang::Declarations::new(kinds, Vec::new())
        .unwrap_or_else(|e| panic!("decls failed: {e:?}"));
    let std = fair_lang::Std::load(&decls).unwrap_or_else(|e| panic!("std load failed: {e:?}"));
    let path: fair_base::DesignPath = "m/m.fair".parse().unwrap_or_else(|_| unreachable!());
    let text = fair_lang::DesignText::read_bytes(src.as_bytes())
        .unwrap_or_else(|e| panic!("text failed: {e:?}"));
    let files: fair_lang::DesignFiles = [(fair_base::DesignFile::fair(path), text)]
        .into_iter()
        .collect();
    crate::lower::lower_design(&fair_lang::Design::load(&std, files))
}

fn sample_machine() -> MachineSpec {
    MachineSpec {
        name: "door.life"
            .parse::<NodePath>()
            .unwrap_or_else(|_| unreachable!()),
        component: None,
        refines: None,
        state_fields: vec!["state".into(), "bolt".into()],
        phase_field: Some("state".into()),
        finite_fields: Vec::new(),
        inputs: Vec::new(),
        within: Vec::new(),
        within_whole: true,
        states: vec!["closed".into(), "open".into(), "locked".into()],
        initial: vec!["closed".into()],
        terminal: vec!["locked".into()],
        events: vec!["ev.unlock".into(), "ev.close".into(), "ev.lock".into()],
        transitions: vec![
            MachineTransition {
                from: "closed".into(),
                event: "ev.unlock".into(),
                to: "open".into(),
                guarded: false,
                calls: vec!["hw.Actuator.Release".into()],
                guard_expr: None,
                binds: true,
                field_updates: BTreeMap::new(),
                reads: Vec::new(),
                lost_updates: Vec::new(),
                guard_whole: true,
            },
            MachineTransition {
                from: "open".into(),
                event: "ev.close".into(),
                to: "closed".into(),
                guarded: false,
                calls: Vec::new(),
                guard_expr: None,
                binds: true,
                field_updates: BTreeMap::new(),
                reads: Vec::new(),
                lost_updates: Vec::new(),
                guard_whole: true,
            },
            MachineTransition {
                from: "closed".into(),
                event: "ev.lock".into(),
                to: "locked".into(),
                guarded: false,
                calls: vec!["hw.Actuator.Engage".into()],
                guard_expr: None,
                binds: true,
                field_updates: BTreeMap::new(),
                reads: Vec::new(),
                lost_updates: Vec::new(),
                guard_whole: true,
            },
        ],
        rules: Vec::new(),
        invariants: Vec::new(),
        refusals: Vec::new(),
        exits: Vec::new(),
        pairs: Vec::new(),
        losses: Vec::new(),
        unstated: Vec::new(),
    }
}

#[test]
fn a_machine_whose_field_combinations_pass_the_bound_is_checked_and_says_it_was_cut() {
    let mut spec = sample_machine();
    spec.finite_fields = (0..5)
        .map(|i| fair_lang::StateFieldSpec {
            name: format!("f{i}"),
            values: fair_lang::FieldValues::Named,
            domain: (0..7).map(|v| v.to_string()).collect(),
            default: None,
            var: None,
        })
        .collect();
    let outcome = BuiltinChecker.check(&lower_machine(&spec));
    assert!(matches!(outcome, CheckOutcome::Passed { cut: Some(_), .. }));
}

#[test]
fn an_input_named_as_a_field_is_its_own_variable_chosen_at_each_step() {
    let bool_spec = |name: &str| fair_lang::StateFieldSpec {
        name: name.to_owned(),
        values: fair_lang::FieldValues::Bool,
        domain: vec!["false".to_owned(), "true".to_owned()],
        default: Some("false".to_owned()),
        var: None,
    };
    let mut spec = sample_machine();
    spec.finite_fields = vec![bool_spec("bolt")];
    spec.inputs = vec![fair_lang::StateFieldSpec {
        default: None,
        ..bool_spec("bolt")
    }];
    spec.transitions[0].guard_expr = Some(fair_lang::StateExpr::InputIs {
        input: "bolt".to_owned(),
        value: "true".to_owned(),
    });
    let lowered = lower_machine(&spec);
    assert!(
        lowered
            .tla
            .contains("VARIABLES state, last_event, f_bolt\n")
            && lowered
                .tla
                .contains("/\\ \\E in_bolt \\in BOOLEAN : in_bolt = TRUE"),
        "{}",
        lowered.tla
    );
    assert!(
        matches!(BuiltinChecker.check(&lowered), CheckOutcome::Passed { .. }),
        "the step is taken at the input's value where it holds"
    );
}

#[test]
fn lowers_and_checks_a_machine() {
    let lowered = lower_machine(&sample_machine());
    assert!(lowered.tla.contains("---- MODULE door_life ----"));
    assert!(lowered.tla.contains("Step_closed_ev_unlock_open =="));
    assert!(lowered.cfg.contains("SPECIFICATION Spec"));

    let outcome = BuiltinChecker.check(&lowered);
    assert_eq!(
        outcome,
        CheckOutcome::Passed {
            distinct_states: 3,
            transitions_explored: 3,
            diameter: 1,
            unreachable_states: Vec::new(),
            trap_cycles: Vec::new(),
            cut: None,
        }
    );
}

#[test]
fn builtin_checker_detects_deadlock_and_non_terminal_trap_cycle() {
    let mut dead_spec = sample_machine();
    dead_spec.transitions.retain(|t| t.from != "open");
    let dead = lower_machine(&dead_spec);
    match BuiltinChecker.check(&dead) {
        CheckOutcome::Deadlock { state, trace } => {
            assert_eq!(state, "open");
            assert_eq!(trace.len(), 2);
        }
        other => panic!("expected Deadlock, got {other:?}"),
    }

    // Replace `open -> closed` with a self-loop `open -> open` so `open` is a non-terminal trap cycle.
    let mut trap_spec = sample_machine();
    for tr in &mut trap_spec.transitions {
        if tr.from == "open" {
            tr.to = "open".into();
        }
    }
    let trap = lower_machine(&trap_spec);
    match BuiltinChecker.check(&trap) {
        CheckOutcome::Passed { trap_cycles, .. } => {
            assert_eq!(trap_cycles, vec![vec!["open".to_owned()]]);
        }
        other => panic!("expected Passed with trap_cycles, got {other:?}"),
    }
}

#[test]
fn product_checker_catches_cross_machine_deadlock() {
    // Machine A wants `sync` from `ready`, Machine B only accepts `sync` from `armed`,
    // but Machine B starts in `idle` and has no move to `armed` without `sync`.
    let a = lower_machine(&MachineSpec {
        name: "a.m".parse::<NodePath>().unwrap_or_else(|_| unreachable!()),
        component: None,
        refines: None,
        state_fields: Vec::new(),
        phase_field: None,
        finite_fields: Vec::new(),
        inputs: Vec::new(),
        within: Vec::new(),
        within_whole: true,
        states: vec!["ready".into(), "done".into()],
        initial: vec!["ready".into()],
        terminal: vec!["done".into()],
        events: vec!["shared.sync".into()],
        transitions: vec![MachineTransition {
            from: "ready".into(),
            event: "shared.sync".into(),
            to: "done".into(),
            guarded: false,
            calls: Vec::new(),
            guard_expr: None,
            binds: true,
            field_updates: BTreeMap::new(),
            reads: Vec::new(),
            lost_updates: Vec::new(),
            guard_whole: true,
        }],
        rules: Vec::new(),
        invariants: Vec::new(),
        refusals: Vec::new(),
        exits: Vec::new(),
        pairs: Vec::new(),
        losses: Vec::new(),
        unstated: Vec::new(),
    });
    let b = lower_machine(&MachineSpec {
        name: "b.m".parse::<NodePath>().unwrap_or_else(|_| unreachable!()),
        component: None,
        refines: None,
        state_fields: Vec::new(),
        phase_field: None,
        finite_fields: Vec::new(),
        inputs: Vec::new(),
        within: Vec::new(),
        within_whole: true,
        states: vec!["idle".into(), "armed".into(), "done".into()],
        initial: vec!["idle".into()],
        terminal: vec!["done".into()],
        events: vec!["shared.sync".into(), "b.go".into()],
        transitions: vec![MachineTransition {
            from: "armed".into(),
            event: "shared.sync".into(),
            to: "done".into(),
            guarded: false,
            calls: Vec::new(),
            guard_expr: None,
            binds: true,
            field_updates: BTreeMap::new(),
            reads: Vec::new(),
            lost_updates: Vec::new(),
            guard_whole: true,
        }],
        rules: Vec::new(),
        invariants: Vec::new(),
        refusals: Vec::new(),
        exits: Vec::new(),
        pairs: Vec::new(),
        losses: Vec::new(),
        unstated: Vec::new(),
    });
    match check_product(&[a, b], 1000) {
        ProductOutcome::Deadlock { states, .. } => {
            assert_eq!(states.len(), 2);
            assert_eq!(states[0].1, "ready");
            assert_eq!(states[1].1, "idle");
        }
        other @ (ProductOutcome::Passed { .. } | ProductOutcome::Unavailable { .. }) => {
            panic!("expected product Deadlock, got {other:?}")
        }
    }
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
fn the_guard_and_the_updates_of_one_step_read_one_value_of_its_event() {
    let lowered = lowered(HEARD);
    let found = BuiltinChecker.check(&lowered[0]);
    assert!(matches!(found, CheckOutcome::Passed { .. }), "{found:?}");
    let chosen = "\\E in_m_event_landed_late \\in BOOLEAN : \
                      (in_m_event_landed_late = TRUE) /\\ \
                      ((IF in_m_event_landed_late = TRUE THEN (f_owing' = TRUE) ELSE (f_owing' = FALSE)))";
    assert!(lowered[0].tla.contains(chosen), "{}", lowered[0].tla);
}

fn checked(src: &str) -> CheckOutcome {
    let lowered = lowered(src);
    BuiltinChecker.check(&lowered[0])
}

#[test]
fn a_machine_starts_and_goes_on_only_where_its_record_can_be() {
    let design = |condition: &str| {
        format!(
            "\
# fair
enum phase = asked | settled
enum event = answered | dropped
type natural = int where self ≥ 0
record look {{ phase: phase, fixes: natural, lost: bool }}{condition}
effect let_go writes lost, fixes
  rule r_let_go must then fixes' = 0
machine m over look.phase on event initial asked terminal settled otherwise stay
  asked on answered → settled
  asked on dropped → settled do let_go
  rule r_unfixed must when phase = settled then fixes = 0 ∧ ¬ lost
"
        )
    };
    let within = " where fixes = 0 ∧ ¬ lost";
    let found = checked(&design(within));
    assert!(matches!(found, CheckOutcome::Passed { .. }), "{found:?}");
    let found = checked(&design(""));
    assert!(matches!(found, CheckOutcome::Violation { .. }), "{found:?}");
    // TLC reads a variable only after the line that sets it.
    let tla = &lowered(&design(within))[0].tla;
    let start = "  /\\ f_lost \\in BOOLEAN\n  /\\ Within\n  /\\ Inv_m_m_r_unfixed\n\n";
    let step = "  /\\ UNCHANGED <<f_fixes, f_lost>>\n  /\\ Within'\n\n";
    assert!(tla.contains(start) && tla.contains(step), "{tla}");
}

#[test]
fn a_step_to_more_states_than_are_followed_is_cut_where_its_record_holds_none_of_them() {
    let names: Vec<String> = (0..7).map(|nth| format!("f{nth}")).collect();
    let fields: Vec<String> = (names.iter())
        .map(|name| format!("{name}: bool = false"))
        .collect();
    let found = checked(&format!(
        "# fair\nenum phase = asked | settled\nenum event = answered\n\
             record look {{ phase: phase, {} }} where phase = asked\n\
             effect shuffle writes {}\n\
             machine m over look.phase on event initial asked terminal settled otherwise stay\n  \
             asked on answered → settled do shuffle\n",
        fields.join(", "),
        names.join(", ")
    ));
    let CheckOutcome::Passed { cut: Some(cut), .. } = found else {
        panic!("{found:?}");
    };
    assert!(cut.successors());
}

#[test]
fn a_machine_whose_record_can_hold_no_start_is_told() {
    let found = checked(
        "\
# fair
enum phase = asked | settled
enum event = answered
record look { phase: phase, lost: bool = true } where ¬ lost
machine m over look.phase on event initial asked terminal settled otherwise stay
  asked on answered → settled
  rule r_found must when phase = settled then ¬ lost
",
    );
    let CheckOutcome::Violation { property, .. } = &found else {
        panic!("{found:?}");
    };
    assert_eq!(
        property,
        "no initial state is one the state record can hold"
    );
}

#[test]
fn a_violation_only_through_a_guard_the_model_does_not_read_is_not_decided() {
    let design = |effect: &str, more: &str| {
        format!(
            "\
# fair
enum phase = staging | done
enum event = all_staged | broke
type natural = int where self ≥ 0
record batch {{ phase: phase, staged: natural, removed: natural, broken: bool = false }}
{effect}machine m over batch.phase on event initial staging terminal done otherwise stay
  staging on all_staged when staged + removed = 0 → done
{more}  rule r_empty must when phase = done then staged = 0 ∧ ¬ broken
"
        )
    };
    let found = checked(&design("", ""));
    assert!(matches!(found, CheckOutcome::Undecided { .. }), "{found:?}");
    // A step it reads whole breaks the rule for sure.
    let brk = "effect brk writes broken\n  rule r_brk must then broken'\n";
    let found = checked(&design(brk, "  staging on broke → done do brk\n"));
    let CheckOutcome::Violation { trace, .. } = &found else {
        panic!("{found:?}");
    };
    let events: Vec<&str> = trace.iter().map(|step| step.event.as_str()).collect();
    assert_eq!(events, ["INIT", "m.event.broke"]);
}

#[test]
fn finite_fields_and_invariants_pass_and_catch_violations_in_builtin_bfs() {
    let good_src = "\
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
    let lowered = lowered(good_src);
    assert_eq!(lowered.len(), 1);
    assert!(
        lowered[0]
            .tla
            .contains("VARIABLES state, last_event, f_ready, f_locked"),
        "unexpected tla:\n{}",
        lowered[0].tla
    );
    assert!(
        lowered[0].tla.contains("Inv_m_r_held =="),
        "missing Inv_m_r_held in:\n{}",
        lowered[0].tla
    );
    assert!(lowered[0].cfg.contains("INVARIANT Inv_m_r_held"));

    let outcome = BuiltinChecker.check(&lowered[0]);
    assert!(
        matches!(outcome, CheckOutcome::Passed { .. }),
        "expected finite-field BFS pass, got {outcome:?}"
    );

    // With no `prepare`, `ready` stays false in `held`.
    let prepare = "effect prepare writes ready\n  rule r_prep must then ready'\n";
    let bad_src = (good_src.replace(prepare, "")).replace("do prepare, acquire", "do acquire");
    let bad_lowered = self::lowered(&bad_src);
    match BuiltinChecker.check(&bad_lowered[0]) {
        CheckOutcome::Violation { property, trace } => {
            assert!(
                property.contains("r_held"),
                "expected violation of r_held, got {property}"
            );
            assert_eq!(
                trace.len(),
                2,
                "expected 2-step trace INIT -> take: {trace:?}"
            );
        }
        other => panic!("expected CheckOutcome::Violation for broken effect, got {other:?}"),
    }
}

/// The head of a small machine over `st` that hears `ev`, for its transitions to follow.
fn small(more: &str, head: &str) -> String {
    format!(
        "# fair\nenum st = idle | busy | done\nenum ev = go | stop\n{more}\n\
             machine m over it.state on ev initial idle {head}\n"
    )
}

#[test]
fn a_state_left_by_exit_alone_is_no_deadlock_and_no_trap() {
    let var = "record item { state: st }\nvar it: item";
    let with_field = "record item { state: st, lit: bool = false }\nvar it: item\n\
                          rule r for m must when state = idle then ¬ lit";
    for more in [var, with_field] {
        for head in [
            "otherwise refuse\n  idle on go → busy\n  busy on stop → exit",
            "terminal done otherwise refuse\n  idle on go → busy\n  busy on go → idle\n  \
                 busy on stop → exit",
        ] {
            let machine = &lowered(&small(more, head))[0];
            match BuiltinChecker.check(machine) {
                CheckOutcome::Passed { trap_cycles, .. } => {
                    assert_eq!(trap_cycles, Vec::<Vec<String>>::new(), "{head}");
                }
                other => panic!("{head}: {other:?}"),
            }
            assert!(machine.tla.contains("Exit_busy_"), "{}", machine.tla);
        }
    }
}

#[test]
fn a_state_whose_only_way_out_never_opens_is_a_deadlock() {
    let var = "record item { state: st }\nvar it: item";
    for way in ["→ done", "→ exit"] {
        let head = format!(
            "terminal done otherwise refuse\n  idle on go → busy\n  \
                 busy on stop\n    | state = idle {way}"
        );
        let machine = &lowered(&small(var, &head))[0];
        let outcome = BuiltinChecker.check(machine);
        assert!(
            matches!(&outcome, CheckOutcome::Deadlock { state, .. } if state == "busy"),
            "{way}: {outcome:?} of {:?}",
            machine.transitions
        );
    }
}

#[test]
fn an_exit_open_at_one_value_of_a_field_leaves_the_other_stuck() {
    let more = "record item { state: st, lit: bool }\nvar it: item";
    let head = "otherwise refuse\n  idle on go → busy\n  busy on stop\n    | lit → exit";
    let outcome = BuiltinChecker.check(&lowered(&small(more, head))[0]);
    assert!(
        matches!(&outcome, CheckOutcome::Deadlock { state, .. } if state == "busy (lit=false)"),
        "{outcome:?}"
    );
}

#[test]
fn machines_that_end_together_do_not_stop() {
    let two = "# fair\nenum st = idle | busy\nenum ev = go | stop\nenum other = tick\n\
                   record a { state: st }\nrecord b { state: st }\nvar x: a\nvar y: b\n\
                   machine m over x.state on ev initial idle otherwise refuse\n  \
                   idle on go → busy\n  busy on stop → exit\n\
                   machine n over y.state on ev initial idle otherwise refuse\n  \
                   idle on go → busy\n  busy on stop → exit\n";
    let outcome = check_product(&lowered(two), 1000);
    assert!(
        matches!(
            outcome,
            ProductOutcome::Passed {
                distinct_states: 3,
                ..
            }
        ),
        "{outcome:?}"
    );
}

#[test]
fn a_product_with_more_first_states_than_its_bound_says_it_was_cut() {
    // Each machine only stays, so no step finds a state the bound left out.
    let staying = |event: &str| {
        let mut spec = sample_machine();
        spec.initial.clone_from(&spec.states);
        spec.events = vec![event.to_owned()];
        for (step, state) in spec.transitions.iter_mut().zip(&spec.states) {
            step.from.clone_from(state);
            step.to.clone_from(state);
            event.clone_into(&mut step.event);
        }
        lower_machine(&spec)
    };
    let outcome = check_product(&[staying("a.one"), staying("b.two")], 4);
    assert!(
        matches!(
            outcome,
            ProductOutcome::Passed {
                truncated: true,
                ..
            }
        ),
        "{outcome:?}"
    );
}
