//! What the checks say where a value they read does not compute.

use super::Design;

/// The code of each finding of `text`.
fn found(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .map(|finding| finding.code().to_string())
        .collect()
}

/// The code of each finding of a design whose `token` stays in `server`, as
/// `stays` says, and is given to `to`, with the log `entry` and `more` beside.
/// `len(l)` stops at the depth of calls, and is 100.
fn codes(stays: &str, to: &str, entry: &str, more: &str) -> Vec<String> {
    let members = vec!["1"; 100].join(", ");
    found(&format!(
        "use std.secret {{ secret }}\nuse std.store\nuse std.observed\n\
        const l: list[int] = [{members}]\n\
        fn len(xs: list[int]) → int\n  | [] → 0\n  | [_, ...@r] → 1 + len(r)\n\
        {more}\
        record token {{ value: text }}\n  via secret {{ stays = {stays}, to = {to} }}\n\
        record start {{ token: token, n: int }}\n\
        interface Node\n  op Start(start) → int\n\
        component server\n\
        component node\n  via observed.outside\n\
        component issuer\n  via observed.outside\n\
        flow server → node {{ Node.Start }}\n\
        flow server → issuer {{ Node.Start }}\n\
        enum logged = started {{ with: start }} | stopped\n\
        store.log server_log {{ entry = {entry}, most = 100 }}\n"
    ))
}

#[test]
fn a_secret_whose_component_does_not_compute_is_said_not_to_be_checked() {
    let home = "fn home(n: int) → KIND[`component`]\n  \
        | _ when len(l) < 100 → node\n  | _ → server\n";
    let found = codes("home(0)", "{ issuer }", "logged", home);
    assert!(
        !found.is_empty() && found.iter().all(|c| c == "model.undecided"),
        "{found:?}"
    );
}

#[test]
fn a_log_whose_entry_does_not_compute_is_said_not_to_be_checked() {
    let what = "fn what(n: int) → KIND[`record` ∪ `enum`]\n  \
        | _ when len(l) < 100 → start\n  | _ → logged\n";
    let found = codes("server", "{ node, issuer }", "what(0)", what);
    assert_eq!(found, ["model.undecided"]);
}

#[test]
fn a_secret_given_to_a_set_that_does_not_compute_is_no_leak() {
    // The set is { node, issuer }, so no flow carries the secret where it may not go.
    let who = "fn who(n: int) → set[KIND[`component`]]\n  \
        | _ when len(l) < 100 → {}\n  | _ → { node, issuer }\n";
    let found = codes("server", "who(0)", "logged", who);
    assert!(
        !found.iter().any(|code| code == "model.breaks"),
        "no flow leaks: {found:?}"
    );
    assert!(
        found.iter().any(|code| code == "model.undecided"),
        "{found:?}"
    );
}

#[test]
fn a_level_a_part_and_a_journey_that_do_not_compute_are_said_not_to_be_checked() {
    let level = found(
        "use std.world\nconst how: world.design_level = ?\nvia world.level { kind = how }\n\
         var x: int\neffect work writes x\n  rule r_w must then x' := 1\n",
    );
    assert!(
        level.iter().any(|one| one == "model.undecided"),
        "level: {level:?}"
    );
    let part = found(
        "use std.world\ncomponent whole\nconst which: KIND[`component`] = ?\n\
         component part\n  via world.part_of { of = which }\n",
    );
    assert!(
        part.iter().any(|one| one == "model.undecided"),
        "part: {part:?}"
    );
    let journey = found(
        "use std.world\ninterface Api\n  op Get(int) → int\nconst goal: KIND[`op`] = ?\n\
         world.journey trip { from = Api.Get, to = goal }\n",
    );
    assert!(
        journey.iter().any(|one| one == "model.undecided"),
        "journey: {journey:?}"
    );
}

#[test]
fn a_fact_whose_outside_is_a_hole_is_said_not_to_be_checked() {
    let found = found(
        "use std.observed\ncomponent node\n  via observed.outside\n\
        const who: KIND[`component`] = ?\n\
        fn v(n: int) → int\n  via observed.fact { of = who, source = \"x\" }\n",
    );
    assert!(
        found.iter().any(|code| code == "model.undecided"),
        "{found:?}"
    );
}

/// The codes of a design with a machine that ends, a var that it leaves alone, and `more`,
/// but that nothing brings the machine its event.
fn beside_a_machine(does: &str, more: &str) -> Vec<String> {
    let mut codes = found(&format!(
        "enum state = idle | done\nenum event = go\nrecord task {{ state: state }}\n\
        var seen: int\nvar kept: int\n\
        effect note(n: int) writes seen\n  rule r_note must then seen' := n\n\
        machine m over task.state on event initial idle terminal done otherwise stay\n  \
        idle on go → done{does}\n{more}"
    ));
    codes.retain(|code| code != "flows.unbrought");
    codes
}

#[test]
fn an_error_is_told_where_it_is_and_by_what_rests_on_it_and_by_no_machine_beside() {
    // A function whose body is of another type: the rule that calls it is not asked.
    let calls = "fn wrong(n: int) → int = \"a\"\nrule r_calls must then ∀ n ∈ int · wrong(n) > n\n";
    let found = beside_a_machine("", calls);
    assert_eq!(found, ["steps.undecided", "types.mismatch"]);
    // A rule that names nothing.
    let names = "rule r_names must then ∀ n ∈ int · nothing_here(n) > n\n";
    let found = beside_a_machine("", names);
    assert_eq!(found, ["names.unresolved", "steps.undecided"]);
    // A rule that also reads a place is held where that place is written: by the effect alone,
    // or by the step that calls it.
    let reads = "fn wrong(n: int) → int = \"a\"\nrule r_reads must then seen ≥ wrong(1)\n";
    for does in ["", " do note(1)"] {
        let found = beside_a_machine(does, reads);
        let told = ["steps.undecided", "steps.undecided", "types.mismatch"];
        assert_eq!(found, told, "{does}");
    }
}

#[test]
fn a_step_that_rests_on_an_error_joins_no_run_of_another_machine_and_asks_no_rule_beside() {
    let beside = |guard: &str| {
        found(&format!(
            "use std.observed\nenum st = a | b | d\nenum ev = go\nenum at = one | two\n\
            enum ev2 = turn\nrecord box {{ s: st, open: bool }}\nrecord other {{ s: at }}\n\
            interface Feed\n  op told(n: int)\n\
            component feed\n  via observed.outside\ncomponent user\n  via observed.outside\n\
            flow user → desk {{ go }}\nflow desk → feed {{ Feed.told }}\n\
            component desk\n  var own: box\n  \
            machine m over own.s on ev initial a terminal d otherwise stay\n    \
            a on go → b\n    b on go when own.open → d\n  \
            rule r_told for m must then own.s = b ⇒ ¬ Feed.told(1)\n\
            var seen: int\neffect note(n: int) writes seen\n  rule r_note must then seen' := n\n\
            machine w over other.s on ev2 initial one terminal two otherwise stay\n  \
            one on turn when {guard} → two do note(1)\n"
        ))
    };
    let count = |found: &[String], code: &str| found.iter().filter(|one| *one == code).count();
    let sound = beside("1 > 0");
    assert_eq!(count(&sound, "machines.no_end"), 1, "{sound:?}");
    // Only a run shows that `m` may never end, and only what is asked of `w` rests on the error.
    let failed = beside("nothing_here");
    assert_eq!(count(&failed, "machines.no_end"), 1, "{failed:?}");
    assert_eq!(count(&failed, "machines.end_undecided"), 1, "{failed:?}");
    assert_eq!(count(&failed, "steps.undecided"), 1, "{failed:?}");
}

#[test]
fn a_rule_across_steps_says_nothing_of_a_step_that_rests_on_an_error() {
    for more in ["", "  busy on stop → idle\n"] {
        for asked in ["must then", "must when ev.go then"] {
            let found = found(&format!(
                "use std.observed\nenum st = idle | busy\n\
                 enum ev = go via observed.observed | stop via observed.observed\n\
                 var s: st\nvar n: int\n\
                 machine m over s on ev initial idle terminal busy otherwise stay\n  \
                 idle on go → busy do up\n{more}\
                 effect up writes nothing_here\n\
                 rule r_kept {asked} n' = n\n"
            ));
            let told: Vec<&String> = (found.iter())
                .filter(|code| code.starts_with("steps.") || code.starts_with("names."))
                .collect();
            assert_eq!(told, ["names.unresolved"], "{more}{asked}");
        }
    }
}

#[test]
fn a_log_whose_kept_does_not_compute_is_not_guessed_as_memory() {
    let found = found(
        "use std.process\nuse std.store\n\
         via process.runs\n\
         record entry { n: int }\n\
         const k: store.keeping = ?\n\
         store.log audit { entry = entry, most = 10, kept = k }\n",
    );
    assert!(
        found.iter().any(|code| code == "steps.undecided"),
        "{found:?}"
    );
}

#[test]
fn a_wait_function_that_cannot_be_computed_for_one_op_is_reported_once_at_that_op() {
    let text = "\
use std.clock
record flag { skip: bool }
  via attr { on = { `op`, `effect` } }
const open_flag: bool = ?
fn custom_not_waited(n: KIND[`op` ∪ `effect`]) → bool = (
  match attr_of(n, flag) | none → false | @f → f.skip
)
  via not_waited
interface Api
  op Good(int) → int
    via clock.limit { most = 1s }
  op Bad(int) → int
    via flag { skip = open_flag }
component srv
component cli
flow cli → srv { Api.Good, Api.Bad }
";
    let design = Design::load(text);
    let checked = design.checked();
    let waits: Vec<_> = checked
        .findings()
        .filter(|f| f.code().to_string() == "waits.undecided")
        .collect();
    assert_eq!(waits.len(), 1, "expected one waits.undecided: {waits:?}");
    let rendered = fair_base::Plainly(&waits[0].message()).to_string();
    assert!(
        rendered.contains("custom_not_waited") && rendered.contains("Api.Bad"),
        "{rendered}"
    );
    let full = format!("# fair\n{text}");
    let start = usize::try_from(waits[0].span().start()).expect("small file");
    assert!(
        full[start..].starts_with("op Bad"),
        "finding stands at Api.Bad, got {:?}",
        &full[start..full.len().min(start + 24)]
    );
}

#[test]
fn a_comes_within_function_that_cannot_be_computed_does_not_count_as_a_timer() {
    let text = "\
record pulse { wait: duration }
  via attr { on = { variant } }
const open_wait: duration = ?
fn custom_timer(e: KIND[variant]) → duration? = (
  match attr_of(e, pulse) | none → none | @p → p.wait
)
  via comes_within
enum st = idle | done
enum ev = tick via pulse { wait = open_wait }
record job { s: st }
machine m over job.s on ev initial idle terminal done otherwise stay
  idle on tick → done
";
    let design = Design::load(text);
    let checked = design.checked();
    let codes: Vec<_> = checked.findings().map(|f| f.code().to_string()).collect();
    assert!(
        codes.iter().any(|c| c == "waits.undecided"),
        "expected waits.undecided: {codes:?}"
    );
    assert!(
        codes.iter().any(|c| c == "flows.unbrought"),
        "uncomputable comes_within must not count as a timer: {codes:?}"
    );
}
