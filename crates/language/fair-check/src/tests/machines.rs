//! The step model of a machine, and what the machines check finds in it.

use super::{Decided, Decision, Design, Goal, ModelCheck, Outcome, Read as _, decided_of, find};
use fair_base::DeclaredCode;
use fair_interp::interp::interpreted::Interpreted;
use fair_prove::{Disjoint, Holds, PairCovered, Reached};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::MachineRef;

type Modelled = fair_sema::model::Modelled;

/// What `look` finds in `text` as the one file of a design, modelled and
/// checked.
fn design<T>(
    text: &str,
    look: impl for<'m> FnOnce(&'m Modelled, &ModelCheck<'m, Interpreted>) -> T,
) -> T {
    let design = Design::load(text);
    look(design.modelled(), &design.checked())
}

/// The machines check's findings on `text` as the one file of a design,
/// and whether each machine has a model.
fn machines(text: &str) -> (Vec<&'static DeclaredCode>, Vec<bool>) {
    design(text, |modelled, checked| {
        let found = checked.findings().filter_map(|shown| {
            let code = shown.code();
            MachinesCode::DECLARED.contains(&code).then_some(code)
        });
        let models = (modelled.declared::<kind::Machine>())
            .map(|machine| machine.model().is_some_and(|model| model.is_ok()));
        (found.collect(), models.collect())
    })
}

/// The goal that `state` of `machine` is reached.
fn reaches<'m>(machine: MachineRef<'m>, state: Declared<'m, kind::Variant>) -> Goal<'m> {
    let state = machine
        .states()
        .find(|one| one.path() == state.path())
        .expect("a state of the machine");
    Goal::from(Reached { state })
}

#[test]
fn an_event_type_with_a_condition_on_a_field_does_not_handle_the_whole_variant() {
    let text = |takes: &str| {
        format!(
            "use std.observed\nenum phase = idle | done\n\
             enum ev = go {{ n: int }} via observed.observed\n\
             type big = ev where match self | go {{ @n }} → n > 5\n\
             type any_go = ev where match self | go → true\nrecord task {{ state: phase }}\n\
             machine m over task.state on ev initial idle terminal done\n  \
             idle on ∈ {takes} → done\n"
        )
    };
    let (found, _) = machines(&text("big"));
    assert_eq!(found, [MachinesCode::Unhandled.declared()]);
    let (found, _) = machines(&text("any_go"));
    assert_eq!(found, Vec::<&DeclaredCode>::new());
}

const STATES: &str = "enum state = idle | busy\nenum event = go | stop\n\
    record task { state: state }\n";

/// A component the outside delivers every event to, for a machine `of srv`.
const DELIVERED: &str = "use std.observed\ncomponent user\n  via observed.outside\n\
    component srv\nflow user → srv { go, stop }\n";

#[test]
fn events_of_no_finite_sort_are_a_diagnostic_and_no_model_with_a_row() {
    let text = "enum state = idle | busy\nrecord ev { n: int }\nrecord task { state: state }\n\
        machine m over task.state on ev initial idle\n";
    let (found, models) = machines(text);
    assert_eq!(models, [false]);
    // The goals the missing model keeps from being asked are undecided.
    let codes = found;
    let undecided = MachinesCode::Undecided.declared();
    assert_eq!(codes, [MachinesCode::Shape.declared(), undecided]);
    let unasked = design(text, |_, checked| {
        let rows = checked.ledger.rows().iter();
        rows.filter(|row| matches!(row.outcome(), Outcome::NotAsked(why) if why.is_no_model()))
            .count()
    });
    assert_eq!(unasked, 1, "one row says the machine's goals are not asked");
}

#[test]
fn a_pair_no_transition_takes_is_one_finding_at_the_machine() {
    let text = format!(
        "{STATES}{DELIVERED}machine m of srv over task.state on event initial idle terminal busy\n  idle on go → busy\n"
    );
    let (found, models) = machines(&text);
    assert_eq!(models, [true]);
    let codes = found;
    assert_eq!(codes, [MachinesCode::Unhandled.declared()]);
}

#[test]
fn otherwise_stay_answers_an_event_and_otherwise_refuse_does_not() {
    let machine = |otherwise: &str| {
        format!(
            "{STATES}{DELIVERED}machine m of srv over task.state on event initial idle terminal busy otherwise {otherwise}\n  idle on go → busy\n"
        )
    };
    let (refused, _) = machines(&machine("refuse"));
    let codes = refused;
    assert_eq!(codes, [MachinesCode::Unhandled.declared()]);
    let (stayed, _) = machines(&machine("stay"));
    assert!(stayed.is_empty(), "nothing is left unhandled: {stayed:?}");
}

#[test]
fn two_guards_that_overlap_break_disjoint_with_the_values_that_take_both() {
    let text = "enum state = idle | busy\nenum event = go | stop\n\
        record task { state: state, n: int }\n\
        machine m over task.state on event initial idle terminal busy otherwise stay\n\
        \x20 idle on go when n > 0 → busy\n  idle on go when n > 5 → stay\n";
    let (broken, takes) = design(text, |modelled, checked| {
        let Some(Ok(model)) = find::<kind::Machine>(modelled, "m").model() else {
            panic!("the machine has a model");
        };
        let mut found = Vec::new();
        for overlap in model.overlaps() {
            let want = Goal::from(Disjoint { overlap });
            for decided in decided_of(&checked.ledger, &want) {
                found.extend(decided.shown());
            }
        }
        let (idle, go) = (
            find::<kind::Variant>(modelled, "state.idle"),
            find::<kind::Event>(modelled, "event.go"),
        );
        let takes = format!("both take (`{}`, `{}`) where `", idle.path(), go.path());
        (found, takes)
    });
    let [shown] = broken.as_slice() else {
        panic!("one break of the two guards: {broken:?}");
    };
    assert!(shown.contains(&takes), "{shown}");
    let n = shown
        .split("n` = ")
        .nth(1)
        .and_then(|rest| rest.split(['`', ',']).next());
    let n: Option<i128> = n.and_then(|n| n.parse().ok());
    assert!(
        n.is_some_and(|n| n > 5),
        "a value of `n` both guards take: {shown}"
    );
}

#[test]
fn a_guard_may_tell_two_values_of_an_opaque_type_apart_where_records_hold_them() {
    let text = "use std.observed\ntype mark\nrecord tag { of: mark }\nenum phase = idle | done\n\
        enum ev = go { on_it: tag } via observed.observed\n\
        record task { state: phase, own: tag }\n\
        machine m over task.state on ev initial idle terminal done\n  \
        idle on go { @on_it }\n    | own = on_it → done\n    | else → stay\n";
    let (found, _) = machines(text);
    assert_eq!(found, Vec::<&DeclaredCode>::new());
}

#[test]
fn a_state_reached_only_through_a_guard_that_never_holds_is_unreachable() {
    let text = "enum state = idle | busy\nenum event = go | stop\n\
        record task { state: state, n: int }\n\
        machine m over task.state on event initial idle otherwise stay\n\
        \x20 idle on go when n > 0 ∧ n < 0 → busy\n  busy on stop → idle\n";
    let busy = design(text, |modelled, checked| {
        let Some(Ok(machine)) = find::<kind::Machine>(modelled, "m").model() else {
            panic!("the machine has a model");
        };
        let state = find::<kind::Variant>(modelled, "state.busy");
        let asked = decided_of(&checked.ledger, &reaches(machine, state));
        asked.into_iter().map(Decided::decision).collect::<Vec<_>>()
    });
    assert_eq!(busy, [Decision::Breaks], "`busy` is unreachable");
}

#[test]
fn a_choice_state_is_reachable_when_one_of_its_values_is() {
    // `lost` is reached from the choice when it is `busy`, which `idle` reaches.
    let text = "enum state = idle | busy | lost\nenum event = go | stop\n\
        record task { state: state }\n\
        const next: state = ? ∈ {busy, lost} interim busy\n\
        machine m over task.state on event initial idle terminal lost otherwise stay\n\
        \x20 idle on go → busy\n  next on stop → lost\n  busy on go → idle\n";
    let (reached, lost) = design(text, |modelled, checked| {
        let Some(Ok(machine)) = find::<kind::Machine>(modelled, "m").model() else {
            panic!("the machine has a model");
        };
        let states = ["idle", "busy", "lost"]
            .map(|name| find::<kind::Variant>(modelled, &format!("state.{name}")));
        let reached = states.map(|state| {
            let want = reaches(machine, state);
            let asked = decided_of(&checked.ledger, &want);
            let [decided] = asked.as_slice() else {
                panic!("one row for the reach of a state: {asked:?}");
            };
            if decided.decision() == Decision::Holds {
                None
            } else {
                decided.shown()
            }
        });
        (reached, states[2].path().to_string())
    });
    let expected = [
        None,
        None,
        Some(format!(
            "`{lost}` is unreachable from the initial state when `a.next` = `{lost}`"
        )),
    ];
    assert_eq!(
        reached, expected,
        "`lost` is unreachable only when `next` is `lost`"
    );
}

#[test]
fn a_cycle_through_a_state_outside_a_machines_sort_terminates_with_a_verdict() {
    let text = "\
use std.clock
enum state = idle | waiting | done | stray
  subset valid = idle | waiting | done
enum event = start | tick via clock.timer { after = 1s }
record task { state: state.valid }
machine m over task.state on event initial idle terminal done
  idle on start → waiting
  waiting on tick → stray
  stray on tick → waiting
rule r_ends for m must when start then ◇≤ 5s · state = done
rule r_once for m must when state = done then once (state = waiting)
";
    design(text, |modelled, checked| {
        let codes: Vec<_> = checked
            .findings()
            .map(|shown| shown.code().to_string())
            .collect();
        let shape_findings = checked
            .findings()
            .filter(|shown| shown.code() == MachinesCode::Shape.declared())
            .count();
        assert_eq!(
            shape_findings, 2,
            "both transitions naming the out-of-sort state are flagged: {codes:?}"
        );

        let r_ends = Goal::from(Holds {
            rule: find::<kind::Rule>(modelled, "r_ends"),
        });
        let r_once = Goal::from(Holds {
            rule: find::<kind::Rule>(modelled, "r_once"),
        });
        assert_eq!(
            decided_of(&checked.ledger, &r_ends)
                .into_iter()
                .map(Decided::decision)
                .collect::<Vec<_>>(),
            [Decision::Breaks],
            "bounded progress terminates with a verdict: the run's step from `waiting` goes to no state of the sort, so it never reaches `done`"
        );
        assert_eq!(
            decided_of(&checked.ledger, &r_once)
                .into_iter()
                .map(Decided::decision)
                .collect::<Vec<_>>(),
            [Decision::Holds],
            "once progress terminates with a verdict"
        );
    });
}

#[test]
fn pair_covered_goals_follow_declaration_order_for_states_and_events() {
    // `Api.Early` is declared before `enum event = mid | late`, and `subset picked`
    // lists `late` before `mid`. `owed_pairs` orders states in declaration order
    // and events (variants and case-taken ops together) in declaration order:
    // `Api.Early`, `mid`, `late`.
    let text = "\
use std.observed
interface Api
  op Early(int)
component user
  via observed.outside
component srv
enum state = idle | ready | done
enum event = mid | late
  subset picked = late | mid
record task { state: state }
flow user → srv { Api.Early, mid, late }
machine m of srv over task.state on event.picked initial idle terminal done
  idle on mid → ready
  ready on Api.Early → done
";
    design(text, |modelled, checked| {
        let Some(Ok(machine)) = find::<kind::Machine>(modelled, "m").model() else {
            panic!("the machine has a model");
        };
        let idle = machine
            .states()
            .find(|s| s.name().as_str() == "idle")
            .expect("idle state");
        let ready = machine
            .states()
            .find(|s| s.name().as_str() == "ready")
            .expect("ready state");
        let early = find::<kind::Event>(modelled, "Api.Early").id();
        let mid = find::<kind::Event>(modelled, "event.mid").id();
        let late = find::<kind::Event>(modelled, "event.late").id();
        assert!(early < mid && mid < late);

        let expected: Vec<Goal<'_>> = [idle, ready]
            .into_iter()
            .flat_map(|state| {
                [early, mid, late].into_iter().map(move |event| {
                    Goal::from(PairCovered {
                        pair: state.on(event),
                    })
                })
            })
            .collect();
        let actual: Vec<Goal<'_>> = checked
            .ledger
            .rows()
            .iter()
            .filter_map(|row| match row.outcome() {
                Outcome::Asked { decided, breaks }
                    if breaks.code == MachinesCode::Unhandled.declared() =>
                {
                    Some(decided.goal().clone())
                }
                Outcome::Asked { .. } | Outcome::Held { .. } | Outcome::NotAsked(_) => None,
            })
            .collect();
        assert_eq!(actual, expected);
    });
}

#[test]
fn machine_without_on_serves_ops_with_nondet_or_and_gives_checked_by_op_rules() {
    let text = "\
use std.observed
interface LockApi
  op take(key: text) → bool
  op release()
component user
  via observed.outside
component srv
enum Phase = free | held
record LockState { phase: Phase, locked: bool = false }
effect acquire writes locked
  rule r_acq must then locked' := true
effect release writes locked
  rule r_rel must then locked' := false
flow user → srv { LockApi.take, LockApi.release }
machine m of srv over LockState.phase initial free otherwise refuse
  free on LockApi.take
    | or → held do acquire gives true
    | or → stay gives false
  held on LockApi.take → stay gives false
  held on LockApi.release → free do release
rule r_held_has_lock for m must when phase = held then locked
rule r_free_no_lock for m must when phase = free then ¬ locked
rule r_take_answer_matches_phase for m must when LockApi.take then (answer := (phase = free ∧ phase' = held))
";
    design(text, |_, checked| {
        let codes: Vec<_> = checked.findings().map(|f| f.code()).collect();
        assert!(
            codes.is_empty(),
            "expected zero findings for op-only machine with | or and gives, got {codes:?}"
        );
    });
}

#[test]
fn machine_gives_violation_breaks_op_rule() {
    let text = "\
use std.observed
interface LockApi
  op take(key: text) → bool
component user
  via observed.outside
component srv
enum Phase = free | held
record LockState { phase: Phase, locked: bool = false }
effect acquire writes locked
  rule r_acq must then locked' := true
flow user → srv { LockApi.take }
machine m of srv over LockState.phase initial free otherwise refuse
  free on LockApi.take
    | or → held do acquire gives false
    | or → stay gives false
  held on LockApi.take → stay gives false
rule r_take_answer_matches_phase for m must when LockApi.take then (answer := (phase = free ∧ phase' = held))
";
    design(text, |_, checked| {
        let codes: Vec<_> = checked.findings().map(|f| f.code()).collect();
        assert!(
            codes
                .iter()
                .any(|c| *c == crate::codes::StepsCode::Breaks.declared()),
            "expected steps.breaks when gives contradicts op rule, got {codes:?}"
        );
    });
}

#[test]
fn a_target_hole_narrows_to_its_bound_states() {
    let text = |bound: &str, rule: &str| {
        format!(
            "enum phase = idle | busy | shut\n\
             enum event = go\n\
             const dest: phase = ? {bound} interim busy\n\
             var p: int\n\
             record job {{ state: phase }}\n\
             component worker\n  \
               var work: job\n  \
               effect put writes p\n    \
                 rule r_set must then p' := 1\n  \
               machine turning over work.state on event initial idle\n    \
                 idle on go → dest do put\n\
             {rule}\n"
        )
    };
    for bound in ["∈ { busy, shut }", "where result ≠ idle"] {
        design(&text(bound, "rule r must then p ≠ 2"), |_, checked| {
            let errors: Vec<_> = checked
                .findings()
                .filter(|f| f.severity() == fair_base::Severity::Error)
                .map(|f| f.code().to_string())
                .collect();
            assert_eq!(errors, Vec::<String>::new(), "{bound}: {errors:?}");
        });
        design(
            &text(
                bound,
                "rule r for worker.turning must when go then state' ≠ shut",
            ),
            |_, checked| {
                let errors: Vec<_> = checked
                    .findings()
                    .filter(|f| f.severity() == fair_base::Severity::Error)
                    .map(|f| f.code().to_string())
                    .collect();
                assert!(
                    errors.contains(&"steps.breaks".to_owned()),
                    "{bound}: {errors:?}"
                );
            },
        );
    }
}

#[test]
fn a_state_only_a_start_rule_enters_with_no_exit_is_a_dead_end_and_not_unreachable() {
    let text = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.file state_file { path = \"state.json\", holds = bool }
enum Phase = starting | live | stuck
enum Ev = go via observed
record Job { phase: Phase, had_work: bool via store.kept { in = state_file } }
var job: Job
machine worker over job.phase on Ev initial starting terminal live
  starting on go → live
  stuck on go → stay
  rule r_start must when process.process_event.restarted ∧ job.had_work then (
    job.phase' := Phase.stuck
  )
";
    design(text, |_, checked| {
        let codes: Vec<_> = checked
            .findings()
            .map(|shown| shown.code().to_string())
            .collect();
        assert!(
            !codes.iter().any(|c| c == "machines.unreachable"),
            "start-entered state must count as reached: {codes:?}"
        );
        assert!(
            codes.iter().any(|c| c == "machines.dead_end"),
            "start-entered non-terminal state with no exit must be dead_end: {codes:?}"
        );
    });
}
