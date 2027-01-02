//! Designs that are wrong, each of which the check finds, and beside each the
//! design nearest to it that is right.

use super::{Design, Outcome, find};
use fair_base::Plainly;
use fair_sema::model::declared::kind;

/// Each finding of the design `text` of the severity error or a warning, by
/// its code, with its words.
fn found(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design reads: {diags:?}");
    let checked = design.checked();
    let failing = checked.findings().filter(|shown| shown.severity().fails());
    let each = failing.map(|shown| {
        let words = Plainly(&shown.message()).to_string();
        (shown.code().to_string(), words)
    });
    each.collect()
}

/// How many findings of `text` say that a step breaks `named`.
#[track_caller]
fn breaks(text: &str, named: &str, times: usize) {
    let found = found(text);
    let said = (found.iter()).filter(|(code, words)| {
        (code == "steps.breaks" || code == "composition.breaks") && words.contains(named)
    });
    assert_eq!(said.count(), times, "of {named}: {found:?}\n{text}");
}

/// A machine whose step on `drop` goes to `to` and calls `spoil`, held to the
/// folder's rule `small`.
fn dropping(to: &str, more: &str) -> String {
    format!(
        "use std.observed\n\
         enum phase = open | shut\n\
         enum ev = close via observed.observed | drop via observed.observed\n\
         record task {{ state: phase, tries: int }}\n\
         var n: int\n\
         effect spoil writes n\n  rule spoiled must then n' := 9\n\
         machine m over task.state on ev initial open terminal shut otherwise stay\n\
         \x20 open on ev.close → shut\n  open on ev.drop → {to}\n{more}"
    )
}

#[test]
fn a_step_that_exits_or_refuses_is_held_to_the_rules_over_what_it_writes() {
    let small = "rule small must then n ≤ 5\n";
    for to in ["open", "stay", "refuse", "exit"] {
        breaks(&dropping(&format!("{to} do spoil"), small), "a.small", 1);
    }
    // A step rule and an event rule are asked across them too.
    let grows = "rule grows for m must then n' ≤ n\n";
    let on_drop = "rule dropped for m must when ev.drop then n' ≤ 5 ∨ n' = n\n";
    for to in ["refuse", "exit"] {
        breaks(&dropping(&format!("{to} do spoil"), grows), "grows", 1);
        breaks(&dropping(&format!("{to} do spoil"), on_drop), "dropped", 1);
    }
}

#[test]
fn a_step_that_refuses_keeps_its_instance_and_one_that_exits_leaves_none() {
    let few = "rule few for m must then tries ≤ 5\n";
    let tried = "effect tried writes tries\n  rule counted must then tries' := 9\n";
    breaks(
        &dropping("refuse do tried", &format!("{tried}{few}")),
        "few",
        1,
    );
    breaks(
        &dropping("exit do tried", &format!("{tried}{few}")),
        "few",
        0,
    );
    // What a step rule reads of the instance before the step excuses nothing after it.
    let earlier = "rule earlier for m must when tries = 1 then n' ≤ 5\n";
    // It breaks at `close` too, which leaves `n` as any state holds it.
    breaks(&dropping("exit do spoil", earlier), "→ exit", 1);
}

#[test]
fn a_rule_across_steps_is_asked_of_each_step_it_is_of_whatever_that_writes() {
    let of = |rule: &str| {
        format!(
            "use std.observed\nuse std.process {{ process_event }}\n\
             enum phase = idle | busy\nenum till = go via observed.observed\n\
             enum door = turn via observed.observed\nenum other = halt\n\
             var paid: phase\nvar open: phase\nvar n: int\nvar k: int\n\
             effect up writes n\n  rule raised must then n' := n + 1\n\
             machine a over paid on till initial idle\n\
             \x20 idle on go → busy do up\n  busy on go → exit\n\
             machine b over open on door initial idle terminal busy\n  idle on turn → busy\n\
             component shelf\n  var m: int\n{rule}"
        )
    };
    for (rule, times) in [
        ("must then n' ≥ n ∧ k' = k", 0),
        ("must then n' > n", 2),
        ("must then k' ≠ k", 3),
        ("must when till.go then n' > n", 1),
        ("must when till.go then open' ≠ open", 2),
        ("must when door.turn then n' = n", 0),
        ("must when door.turn then k' ≠ k", 1),
    ] {
        breaks(&of(&format!("rule asked {rule}\n")), "asked", times);
    }
    for (rule, code) in [
        (
            "rule asked must when other.halt then k' ≠ k",
            "steps.unasked",
        ),
        (
            "  rule asked must when process_event.restarted then m' = m",
            "steps.no_lifespan",
        ),
        ("  rule asked must then m' ≠ m", "steps.undecided"),
        (
            "enum lone = there\nrecord box { at: lone, size: int }\nvar one: box\n\
             machine c over one.at on other initial there\n  there on halt → exit\n\
             rule asked must when other.halt then one.size' = one.size",
            "steps.undecided",
        ),
    ] {
        let found = found(&of(&format!("{rule}\n")));
        let codes: Vec<&str> = found.iter().map(|(code, _)| &code[..]).collect();
        assert_eq!(codes, [code], "{rule}: {found:?}");
    }
}

/// A machine whose step makes the calls `does`, which write what a file keeps,
/// with `rules`.
fn keeping(does: &str, rules: &str) -> String {
    format!(
        "use std.observed\nuse std.process\nuse std.process {{ process_event }}\nuse std.store\n\
         via process.runs\n\
         enum phase = idle | done\nenum ev = go via observed.observed\n\
         store.file saved {{ path = \"s.json\", holds = int }}\n\
         record pair {{ held: int via store.kept {{ in = saved }}, lost: int }}\n\
         record task {{ state: phase, own: pair, lost: (int where self ≥ 0) }}\n\
         var n: int\n  via store.kept {{ in = saved }}\n\
         var other: int\n  via store.kept {{ in = saved }}\nvar gone: int\n\
         effect dirty writes n\n  rule dirtied must then n' := 9\n\
         effect clean writes n\n  rule cleaned must then n' := 0\n\
         machine m over task.state on ev initial idle terminal done otherwise stay\n\
         \x20 idle on go → done do {does}\n{rules}"
    )
}

/// One whose step dirties what it then cleans, with `rules`.
fn saving(rules: &str) -> String {
    keeping("dirty, clean", rules)
}

#[test]
fn a_rule_on_a_crash_or_a_restart_is_asked_wherever_it_stands() {
    let crash = "must when process_event.crashed then n' ≤ 5\n";
    breaks(&saving(&format!("rule kept for m {crash}")), "kept", 1);
    breaks(&saving(&format!("rule kept {crash}")), "kept", 1);
    let either =
        "rule kept must when process_event.crashed ∨ process_event.restarted then n' ≤ 5\n";
    breaks(&saving(either), "kept", 2);
    // A cut carries both `crashed` and `restarted`, so `restarted` breaks at clean end and after `dirty`.
    let restart = "must when process_event.restarted then n' ≤ 5\n";
    breaks(&saving(&format!("rule kept for m {restart}")), "kept", 2);
    breaks(&saving(&format!("rule kept {restart}")), "kept", 2);
    // What no step writes is asked too, as a start may set it.
    let apart = "rule kept must when process_event.crashed then other' = other\n";
    breaks(&saving(apart), "kept", 0);
    let apart = "rule kept must when process_event.crashed then other' = other + 1\n";
    breaks(&saving(apart), "kept", 2);
}

#[test]
fn a_start_of_a_process_leaves_only_what_is_kept() {
    let after = |event: &str, says: &str| {
        saving(&format!(
            "rule left for m must when process_event.{event} then {says}\n"
        ))
    };
    // `restarted` fires at the clean end and at both cuts (3); `crashed` fires at both cuts (2).
    for (event, times) in [("restarted", 3), ("crashed", 2)] {
        for says in ["gone' = gone", "lost' = lost", "own.lost' = own.lost"] {
            breaks(&after(event, says), "starting anew sets", times);
        }
        // What it sets is of its type, and each machine is in its initial state.
        for says in [
            "own.held' = own.held",
            "other' = other",
            "lost' ≥ 0",
            "state' = idle",
        ] {
            breaks(&after(event, says), "left", 0);
        }
    }
    // A rule over memory alone speaks of one life and is not asked at a start.
    let every = "rule grows for m must then gone' ≥ gone\n";
    breaks(&saving(every), "grows", 0);
    // A rule tying kept state to memory is asked at a start, and breaks until the start sets it.
    let tied = "rule tied for m must then other ≤ gone\n";
    breaks(&saving(tied), "tied", 3);
    let restored =
        format!("{tied}rule r_start must when process_event.restarted then gone' := other\n");
    breaks(&saving(&restored), "tied", 0);
    let state = "rule small for m must then gone ≤ 5\n";
    breaks(&saving(state), "small", 0);
}

#[test]
fn a_crash_stops_a_step_between_the_calls_its_effects_make() {
    let both = "effect both writes n do dirty, clean\n";
    let outer = format!("effect outer writes n do both\n{both}");
    let small = "rule small for m must when process_event.crashed then n' ≤ 5\n";
    let left = "rule left for m must when process_event.crashed then n' = 9 ∨ n' = 0\n";
    for (does, effects) in [("both", both), ("outer", &outer)] {
        breaks(&keeping(does, &format!("{effects}{small}")), "small", 1);
        breaks(&keeping(does, &format!("{effects}{left}")), "left", 0);
    }
    // What an effect writes besides its calls comes after them, and what its rules say of it.
    let rest = "effect both writes n, other do dirty\n  rule more must then other' := 7\n";
    let later = "rule later for m must when process_event.crashed then other' = 7\n";
    breaks(&keeping("both", &format!("{rest}{later}")), "later", 1);
    // A crash between two calls makes the first alone.
    let made = "rule made for m must when process_event.crashed ∧ dirty then clean\n";
    breaks(&keeping("both", &format!("{both}{made}")), "made", 1);
}

/// A writer that saves before it sends, whose copy a reader keeps, with `rules`.
fn copied(does: &str, rules: &str) -> String {
    let save = match does {
        "both" => {
            "effect save writes kept\n  rule saved must then kept' := kept + 1\n\
             effect both writes kept do save, tell\n"
        }
        _ if does.contains("save") => {
            "effect save writes kept\n  rule saved must then kept' := kept + 1\n"
        }
        _ => "",
    };
    format!(
        "use std.copies\nuse std.process\nuse std.store\n\
         enum phase = idle | busy\nenum recv_state = ready\nenum ev = go | stop\n\
         enum msg = put {{ n: int }}\n\
         store.file kept_file {{ path = \"kept.json\", holds = int }}\n\
         store.file copy_file {{ path = \"copy.json\", holds = int }}\n\
         var kept: int\n  via store.kept {{ in = kept_file }}\n\
         component writer\n{rules}  var s: phase\n\
         component reader\n  via process.runs\n  var s: recv_state\n  var copy: int\n\
         \x20   via store.kept {{ in = copy_file }}\n\
         \x20 machine rm over s on msg initial ready\n\
         \x20   ready on put {{ @n }} → stay do copies.replace(copy, n)\n\
         flow writer → reader {{ msg }}\n  via delivers\n\
         {save}effect tell\n  rule told must then send(msg.put {{ n = kept }})\n\
         machine m of writer over writer.s on ev initial idle\n\
         \x20 idle on go → busy do {does}\n  busy on stop → idle do tell\n\
         \x20 idle on stop → stay\n  busy on go → stay\n\
         rule catches_up must then ◇ (reader.copy = kept)\n"
    )
}

#[test]
fn a_crash_before_a_send_leaves_the_copy_behind() {
    let on_crash = "  via process.runs\n";
    let behind = |does, rules| {
        let found = found(&copied(does, rules));
        found.iter().any(|(code, _)| code == "steps.breaks")
    };
    assert!(!behind("save, tell", ""), "every whole step sends");
    assert!(behind("save", ""), "a step that never sends");
    assert!(
        behind("save, tell", on_crash),
        "the crash after `save` sends nothing"
    );
    assert!(
        !behind("tell", on_crash),
        "the crash after `tell` comes after the send"
    );
    assert!(!behind("both", ""), "every whole step sends");
    assert!(
        behind("both", on_crash),
        "the crash after `save` within `both` sends nothing"
    );
}

/// The code of each finding of a step that makes the calls `does`, held to `then`. The op
/// `Srv.Put` is another component's, and `tell` puts what it is given.
fn calling(does: &str, then: &str) -> Vec<String> {
    let text = format!(
        "use std.observed\n\
         enum phase = idle | busy\nenum ev = go via observed.observed\n\
         interface Srv\n  op Put(k: int, v: text) → int\n\
         component till\n  via observed.outside\n\
         component shop\n  var s: phase\n  var n: int\n\
         \x20 effect tell(k: int) do Srv.Put(k, \"a\")\n    rule told must then Srv.Put(k, \"a\")\n\
         \x20 machine m over s on ev initial idle terminal busy\n\
         \x20   idle on go → busy do {does}\n    rule asked must when go then {then}\n\
         flow shop → till {{ Srv.Put }}\n"
    );
    found(&text).into_iter().map(|(code, _)| code).collect()
}

#[test]
fn a_call_of_an_op_a_flow_carries_is_the_one_with_its_arguments() {
    for does in ["Srv.Put(n, \"a\")", "tell(n)"] {
        for made in ["Srv.Put(n, \"a\")", "Srv.Put", "¬ Srv.Put(n + 1, \"a\")"] {
            assert_eq!(
                calling(does, made),
                <[&str; 0]>::default(),
                "{does}, {made}"
            );
        }
        for unmade in [
            "Srv.Put(n + 1, \"a\")",
            "Srv.Put(n, \"b\")",
            "¬ Srv.Put(n, \"a\")",
        ] {
            assert_eq!(calling(does, unmade), ["steps.breaks"], "{does}, {unmade}");
        }
    }
    // Each of two calls answers for itself, and one the step does not make has no answer.
    let alike = "Srv.Put(1, \"a\").answer = Srv.Put(2, \"a\").answer";
    let both = "Srv.Put(1, \"a\"), Srv.Put(2, \"a\")";
    assert_eq!(calling(both, alike), ["steps.breaks"]);
    assert_eq!(calling("tell(1)", alike), ["steps.undecided"]);
}

/// A machine whose step calls an effect with the rules `rules` that writes
/// `m`, a number above 0.
fn put(rules: &str) -> String {
    format!(
        "use std.observed\n\
         enum phase = idle | busy\nenum ev = go via observed.observed\n\
         record task {{ state: phase, m: (int where self > 0), n: int, k: int, low: bool }}\n\
         effect put writes m\n{rules}\
         machine run over task.state on ev initial idle otherwise stay\n\
         \x20 idle on go → busy do put\n  busy on go → idle\n"
    )
}

#[test]
fn a_write_that_breaks_its_type_under_a_condition_is_found() {
    for rules in [
        "  rule less must then m' < 0\n",
        "  rule less must then m' := n - 5\n",
        "  rule less must when n = 5 then m' < 0\n",
        "  rule less must when n = 5 ∧ k = 7 then m' < 0\n",
        "  rule less must when n > 100 then m' := 0\n",
        "  rule some must when n > 3 then m' := 1\n  rule less must when n < 0 ∧ k > n then m' := n\n",
    ] {
        // Where a rule limits the write and none states it, that is the error.
        let expected = if rules.contains("m' :=") {
            "steps.breaks"
        } else {
            "steps.undecided"
        };
        let found = found(&put(rules));
        assert!(
            found.iter().any(|(code, _)| code == expected),
            "{rules}{found:?}"
        );
    }
}

#[test]
fn a_write_that_a_definition_alone_rules_out_of_its_type_is_found() {
    let text = "use std.observed\n\
         enum phase = idle | busy\nenum ev = go via observed.observed\n\
         record task { state: phase, rows: (list[int] where length(self) < 2) }\n\
         fn counted(rows: list[int]) → int\n  | [] → 0\n  | [_, ...@rest] → 1 + counted(rest)\n\
         effect put writes rows\n  rule two must then counted(rows') = 2\n\
         machine run over task.state on ev initial idle otherwise stay\n\
         \x20 idle on go → busy do put\n  busy on go → idle\n";
    let found = found(text);
    let said = found.iter().any(|(code, _)| code.starts_with("steps."));
    assert!(said, "no list of fewer than two rows counts two: {found:?}");
}

#[test]
fn a_write_no_rule_gives_under_a_condition_keeps_its_type() {
    for rules in [
        "  rule more must when n > 0 then m' := n + 1\n",
        "  rule more must when n = 5 then m' := 1\n",
        "  rule more must when n > 5 then m' := n\n",
        "  rule more must when low then m' := 3\n  rule most must when n > k ∧ ¬ low then m' := 2\n",
    ] {
        assert_eq!(found(&put(rules)), [], "{rules}");
    }
}

/// A machine whose step makes the calls `does` of effects that count, with
/// `more` and the rule `asked` of the step.
fn counting(does: &str, more: &str, asked: &str) -> String {
    format!(
        "use std.observed\n\
         enum phase = idle | done\nenum ev = go via observed.observed\n\
         record task {{ state: phase }}\nvar n: int\nvar kept: int\n\
         effect up(k: int) → int writes n\n  rule upped must then n' := n + k ∧ result := n'\n\
         effect keep(v: int) writes kept\n  rule kept_it must then kept' := v\n{more}\
         machine m over task.state on ev initial idle terminal done\n\
         \x20 idle on go → done do {does}\nrule asked for m must when go then {asked}\n"
    )
}

#[test]
fn a_rule_that_reads_what_a_call_gave_holds_of_each_call_so_made() {
    // Two calls with the same arguments give two results, and one read is of one of them.
    let twice = "up(1), up(1)";
    // They are alike only where the arguments are.
    let alike = "up(1), up(kept)";
    // An argument is what a call made before it gave.
    let passed = "up(1), up(1), keep(up(1).result)";
    let (between, early) = (
        "up(1), keep(up(1).result), up(1)",
        "keep(up(1).result), up(1)",
    );
    for (does, then, times) in [
        (twice, "up(1).result = 7", 1),
        (twice, "up(1).result = n + 1", 1),
        (twice, "up(1).result = n + 2", 1),
        (twice, "up(1).result ∈ { n + 1, n + 2 }", 0),
        (twice, "up(1).result = up(1).result", 0),
        (alike, "kept = 1 ⇒ up(1).result = 7", 1),
        (alike, "kept ≠ 1 ⇒ up(1).result = n + 1", 0),
        (passed, "kept' = n + 1", 1),
        (passed, "kept' = up(1).result", 1),
        (passed, "kept' > n", 0),
        (between, "kept' = n + 1", 0),
        (early, "kept' = n + 1", 1),
    ] {
        breaks(&counting(does, "", then), "a.asked", times);
    }
    // A rule of an effect is of the calls the effect makes, and holds of each.
    let both = |rule: &str, then: &str| {
        let both = "effect both → int writes n do up(1), up(1)\n  rule summed must then";
        counting("both", &format!("{both} {rule}\n"), then)
    };
    let first = "up(1).result = n + 1 ∧ result = 0";
    breaks(&both(first, "n' > n"), "cannot all hold", 1);
    breaks(&both("result > up(1).result", "n' = n + 2"), "a.", 0);
    let more = |then: &str| both("result > up(1).result", then);
    breaks(&more("both().result > n + 2"), "a.", 0);
    breaks(&more("both().result > n + 3"), "a.asked", 1);
    let after = |then: &str| {
        let own =
            "effect own → int writes n do up(1)\n  rule one must then result := up(1).result\n";
        counting("up(1), own", own, then)
    };
    breaks(&after("own().result = n + 2"), "a.", 0);
    breaks(&after("own().result = n + 1"), "a.asked", 1);
}

#[test]
fn a_run_goes_by_no_step_that_can_never_be_taken() {
    let heated = |guard: &str| {
        found(&format!(
            "use std.observed\n\
             enum phase = idle | warm | hot\n\
             enum ev = heat via observed.observed | jump via observed.observed\n\
             record job {{ state: phase, n: int }}\n\
             machine m over job.state on ev initial idle otherwise stay\n\
             \x20 idle on heat → warm\n  warm on heat → hot\n  hot on heat → idle\n\
             \x20 idle on jump when {guard} → hot\n\
             \x20 rule warmed must when state = hot then once (state = warm)\n"
        ))
    };
    let breaks = |found: &[(String, String)]| found.iter().any(|(_, said)| said.contains("warmed"));
    let never = heated("n > 3 ∧ n < 2");
    assert!(!breaks(&never), "{never:?}");
    let sometimes = heated("n > 3 ∧ n < 9");
    assert!(breaks(&sometimes), "{sometimes:?}");
}

#[test]
fn a_law_a_callee_rests_on_is_named_by_its_callers_proof() {
    let text = "fn base(n: int) → int\n\
         rule base_is_up must then ∀ n ∈ int · base(n) > 0\n\
         fn middle(n: int) → int = base(n)\n\
         fn top(n: int) → int = middle(n) + 1\n  rule top_is_up must then result > 1\n";
    let design = Design::load(text);
    let checked = design.checked();
    let top = find::<kind::Rule>(design.modelled(), "top_is_up").node();
    let laws: Vec<String> = (checked.ledger.rows().iter())
        .filter(|row| row.about().node == top)
        .filter_map(|row| match row.outcome() {
            Outcome::Asked { decided, .. } => Some(decided.stated_laws()),
            Outcome::Held { .. } | Outcome::NotAsked(_) => None,
        })
        .flatten()
        .map(|law| law.path().to_string())
        .collect();
    assert_eq!(laws, ["a.base_is_up"]);
}

#[test]
fn a_machine_whose_state_outlives_stays_on_restart_and_still_breaks_on_mid_step_crash() {
    let claim = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.file claim_file { path = \"claim\", holds = text, format = store.format.text }
enum Phase = unclaimed | held
enum ClaimEvent = take via observed | release via observed
record Claim {
  phase: Phase via store.kept { in = claim_file },
  stored: text? via store.kept { in = claim_file }
} where phase = Phase.held ⇔ stored ≠ none
var claim: Claim
machine claiming over claim.phase on ClaimEvent initial unclaimed
  unclaimed on take → held do write_mark
  held on release → unclaimed do clear_mark
  unclaimed on release → stay
  held on take → stay
effect write_mark writes claim.stored
  rule says_who must then claim.stored' := \"me\"
effect clear_mark writes claim.stored
  rule says_nobody must then claim.stored' := none
";
    let findings = found(claim);
    // Clean restart does not break `Claim`, while crashes after `write_mark` and `clear_mark` do.
    let restart_breaks = findings
        .iter()
        .filter(|(code, text)| code == "steps.breaks" && text.contains("restarted"))
        .count();
    let crash_breaks = findings
        .iter()
        .filter(|(code, text)| code == "steps.breaks" && text.contains("crashed"))
        .count();
    assert_eq!(restart_breaks, 0, "clean restart must hold: {findings:?}");
    assert_eq!(
        crash_breaks, 2,
        "mid-step crashes after write_mark and clear_mark must break: {findings:?}"
    );
}

#[test]
fn start_was_reports_must_and_may_and_gives_the_check_nothing() {
    for grade in ["must", "may"] {
        let design = format!(
            "\
use std.observed {{ observed }}
use std.process
via process.runs
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {{
  id: text via unique,
  phase: Phase,
  tally: (int where self ≥ 0)
}}
var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule stays for job_life {grade} when process.process_event.restarted then tally' := tally + 1
rule impossible must when process.process_event.restarted then (
  ∀ b ∈ jobs' · b.tally = 0 ∧ b.id = \"no\"
)
"
        );
        let findings = found(&design);
        assert!(
            findings.iter().any(|(code, text)| code == "steps.start_was"
                && text.contains("starts anew")
                && text.contains("via unique")),
            "expected steps.start_was for `{grade}` rule: {findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|(code, text)| code == "steps.breaks" && text.contains("impossible")),
            "rule with steps.start_was must give the check nothing (`{grade}`): {findings:?}"
        );
        assert!(
            !findings.iter().any(|(code, _)| code == "steps.unasked"),
            "rule with steps.start_was must not also emit steps.unasked (`{grade}`): {findings:?}"
        );
    }
}

#[test]
fn start_was_checks_when_clause_and_allows_kept_fields() {
    let in_when = "\
use std.observed { observed }
use std.process
via process.runs
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique,
  phase: Phase,
  tally: (int where self ≥ 0)
}
var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule cond for job_life must when process.process_event.restarted ∧ phase = Phase.busy then tally' := 0
";
    let findings = found(in_when);
    assert!(
        findings.iter().any(|(code, _)| code == "steps.start_was"),
        "expected steps.start_was on unprimed field in `when`: {findings:?}"
    );
    let kept_field = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique,
  phase: Phase,
  stored: bool via store.kept { in = home }
}
var jobs: list[job]
fn phase_of(b: bool) → Phase = match b | true → Phase.busy | false → Phase.idle
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule from_disk for job_life must when process.process_event.restarted then phase' := phase_of(stored)
";
    let findings = found(kept_field);
    assert!(
        !findings.iter().any(|(code, _)| code == "steps.start_was"),
        "outliving field must not emit steps.start_was: {findings:?}"
    );
}

#[test]
fn start_was_catches_hidden_unprimed_reads_through_op_fn_and_definition() {
    let cases = [
        (
            "record_op",
            "",
            "  op cur(self) → int = self.tally\n",
            "tally' := j.cur() + 1",
        ),
        (
            "whole_instance_fn",
            "fn next_tally(x: job) → int = x.tally + 1\n",
            "",
            "tally' := next_tally(j)",
        ),
        (
            "provider_def",
            "interface Counter\n  op cur() → int\nfn read_counter(c: Counter) → int = c.cur()\n",
            "  provides Counter\n    op cur = this.tally\n",
            "tally' := read_counter(j) + 1",
        ),
    ];
    for (name, extra_top, extra_record, assign) in cases {
        let design = format!(
            "\
use std.observed {{ observed }}
use std.process
via process.runs
{extra_top}enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {{
  id: text via unique,
  phase: Phase,
  tally: (int where self ≥ 0)
}}
{extra_record}var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule stays for job_life must when process.process_event.restarted then {assign}
rule impossible must when process.process_event.restarted then (
  ∀ b ∈ jobs' · b.tally = 0 ∧ b.id = \"no\"
)
"
        );
        let findings = found(&design);
        assert!(
            findings.iter().any(|(code, _)| code == "steps.start_was"),
            "{name}: expected steps.start_was: {findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|(code, text)| code == "steps.breaks" && text.contains("impossible")),
            "{name}: false rule must still break: {findings:?}"
        );
    }
}

#[test]
fn kept_machine_state_with_kept_members_reads_before_and_after_in_start_rule() {
    let design = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique via store.kept { in = home },
  phase: Phase via store.kept { in = home },
  tally: (int where self ≥ 0)
}
var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule stays for job_life must when process.process_event.restarted then tally' := tally + 1
rule good must when process.process_event.restarted then (
  ∀ b ∈ jobs' · ∀ c ∈ jobs · b.id = c.id ⇒ b.tally = c.tally + 1 ∧ b.phase = c.phase
)
rule bad must when process.process_event.restarted then (
  ∀ b ∈ jobs' · b.tally = 0
)
";
    let findings = found(design);
    assert!(
        !findings.iter().any(|(_, text)| text.contains("good")),
        "good rule must hold: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|(code, text)| code == "steps.breaks" && text.contains("bad")),
        "bad rule must break: {findings:?}"
    );
}

#[test]
fn unnamed_step_rule_across_lifespan_end_checks_kept_member_pairs() {
    let base = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique via store.kept { in = home },
  stored: int via store.kept { in = home },
  phase: Phase,
  tally: int
}
var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
";
    let breaks_cases = [
        (
            "step_same",
            "rule r_same for job_life must then stored' = stored ∧ tally' = tally\n",
        ),
        (
            "step_mixed",
            "rule r_up for job_life must then tally' - stored' = tally - stored\n",
        ),
        (
            "nost_start_false",
            "rule up for job_life must when process.process_event.restarted then tally' := tally + 1\n\
             rule r_same for job_life must then stored' = stored ∧ tally' = tally\n",
        ),
        (
            "ev_start_false",
            "rule up for job_life must when process.process_event.restarted then tally' := tally + 1\n\
             rule r_event for job_life must when process.process_event.restarted then tally' = tally\n",
        ),
    ];
    for (name, extra) in breaks_cases {
        let findings = found(&format!("{base}{extra}"));
        assert!(
            findings.iter().any(|(code, _)| code == "steps.breaks"),
            "{name} must break: {findings:?}"
        );
    }

    let holds_cases = [
        (
            "stored_only",
            "rule r_same for job_life must then stored' = stored\n",
        ),
        (
            "nost_start_true",
            "rule keep_it for job_life must when process.process_event.restarted then tally' := tally\n\
             rule r_same for job_life must then stored' = stored ∧ tally' = tally\n",
        ),
        (
            "ev_start_true",
            "rule keep_it for job_life must when process.process_event.restarted then tally' := tally\n\
             rule r_event for job_life must when process.process_event.restarted then tally' = tally\n",
        ),
        (
            "step_kept",
            "rule r_kept for job_life must when process.process_event.restarted then stored' = stored\n",
        ),
    ];
    for (name, extra) in holds_cases {
        let findings = found(&format!("{base}{extra}"));
        assert!(findings.is_empty(), "{name} must hold: {findings:?}");
    }

    let unkept = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique,
  stored: int via store.kept { in = home },
  phase: Phase,
  tally: int
}
var jobs: list[job]
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
rule r_same for job_life must then stored' = stored ∧ tally' = tally
";
    let findings = found(unkept);
    assert!(
        findings.is_empty(),
        "unkept collection step rule must hold: {findings:?}"
    );
}

#[test]
fn unnamed_step_rule_across_lifespan_cut_checks_kept_member_pairs() {
    let other_machine_cut = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
enum Work = go via observed
record job {
  id: text via unique via store.kept { in = home },
  stored: int via store.kept { in = home },
  phase: Phase,
  tally: int
}
var jobs: list[job]
var wphase: Phase
var counter: int
effect bump writes counter
  rule r_bump must then counter' := counter + 1
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
machine worker over wphase on Work initial idle
  idle on go → busy do bump, bump
  busy on go → idle
";
    let bad = found(&format!(
        "{other_machine_cut}rule r_same for job_life must then stored' = stored ∧ tally' = tally\n"
    ));
    assert!(
        bad.iter()
            .any(|(code, text)| code == "steps.breaks" && text.contains("after call 1")),
        "cut of another machine must break r_same: {bad:?}"
    );

    let good = found(&format!(
        "{other_machine_cut}\
         rule keep_it for job_life must when process.process_event.restarted then tally' := tally\n\
         rule r_same for job_life must then stored' = stored ∧ tally' = tally\n"
    ));
    assert!(
        good.is_empty(),
        "cut of another machine with start rule must hold: {good:?}"
    );

    let own_machine_cut = "\
use std.observed { observed }
use std.process
use std.store
via process.runs
store.dir home { path = \".x\" }
enum Phase = idle | busy
enum Tick = start via observed | stop via observed
record job {
  id: text via unique via store.kept { in = home },
  stored: int via store.kept { in = home },
  phase: Phase,
  tally: int
}
var jobs: list[job]
var counter: int
effect bump writes counter
  rule r_bump must then counter' := counter + 1
machine job_life over job.phase on Tick initial idle for j ∈ jobs
  idle on start → busy do bump, bump
  busy on stop → idle
  idle on stop → stay
  busy on start → stay
";
    // Start rule preserves tally only for idle members; on a cut of `idle on start`, the stepping
    // instance is idle, but non-stepping busy members in `jobs` still lose tally.
    let cond_bad = found(&format!(
        "{own_machine_cut}\
         rule keep_idle for job_life must when process.process_event.restarted ∧ phase = Phase.idle then tally' := tally\n\
         rule r_same for job_life must then stored' = stored ∧ tally' = tally\n"
    ));
    assert!(
        cond_bad
            .iter()
            .any(|(code, text)| code == "steps.breaks" && text.contains("after call 1")),
        "cut of job_life itself must check non-stepping kept members too: {cond_bad:?}"
    );

    let own_good = found(&format!(
        "{own_machine_cut}\
         rule keep_it for job_life must when process.process_event.restarted then tally' := tally\n\
         rule r_same for job_life must then stored' = stored ∧ tally' = tally\n"
    ));
    assert!(
        own_good.is_empty(),
        "cut of job_life itself with full start rule must hold: {own_good:?}"
    );
}
