//! The steps check: rules and refinements across a machine's steps, and
//! the calls a step makes.

use super::binders::{breaking, found};
use super::{Decided, Decision, Design, Goal, Outcome, Read, decided_of};
use crate::codes::{FlowsCode, StepsCode};
use fair_base::{Plainly, Severity};
use fair_prove::{CanTake, Keeps, Taken};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{Graded as _, MachineRef, StepRef};
use fair_syntax::NodeRef;
use fair_types::codes::TypesCode;

/// Each step of each machine of the design, with the node it is written at.
fn steps(modelled: &Modelled) -> Vec<(StepRef<'_>, NodeRef)> {
    let mut found = Vec::new();
    for machine in modelled.declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        for step in model.steps() {
            found.push((step, step.at()));
        }
    }
    found
}

/// The machine and the verdict on each rule of `design` a machine keeps
/// across a step.
fn kept(design: &Design) -> Vec<(MachineRef<'_>, Decided<'_>)> {
    let checked = design.checked();
    let modelled = design.modelled();
    let mut found = Vec::new();
    for (step, _) in steps(modelled) {
        let machine = step.machine();
        let held_rules = step.held_rules();
        for held in held_rules.filter(|held| held.rule().at_design().is_some()) {
            let want = Goal::from(Keeps { held });
            for decided in decided_of(&checked.ledger, &want) {
                found.push((machine, decided.clone()));
            }
        }
    }
    found
}

/// The verdict on each refinement of a place a step writes
/// in `design`: what is asked at a step's own node but the calls it makes
/// and the rules it keeps.
fn still_meets(design: &Design) -> Vec<Decided<'_>> {
    let checked = design.checked();
    let mut found = Vec::new();
    for (step, at) in steps(design.modelled()) {
        let calls = Goal::from(CanTake {
            step: Taken::Machine(step),
        });
        let keeps = step.held_rules().map(|held| Goal::from(Keeps { held }));
        let others: Vec<_> = keeps.chain([calls]).collect();
        for row in checked.ledger.rows() {
            match row.outcome() {
                Outcome::Asked { decided, .. }
                    if row.asked_under() == StepsCode::Undecided.declared()
                        && row.about().node == at
                        && !others.contains(decided.goal()) =>
                {
                    found.push(decided.clone());
                }
                Outcome::Asked { .. } | Outcome::Held { .. } | Outcome::NotAsked(_) => {}
            }
        }
    }
    found
}

const MACHINE: &str = "enum state = idle | busy\nenum event = go\n\
    record task { state: state, n: (int where self ≤ 3), m: int }\n\
    machine m over task.state on event initial idle otherwise stay\n";

#[test]
fn a_step_that_writes_a_field_past_its_refinement_breaks_with_the_value() {
    let text = format!(
        "{MACHINE}  idle on go → busy do push\neffect push writes n\n  rule r must then n' := 4\n"
    );
    let design = Design::load(&text);
    let found = still_meets(&design);
    let broken = found.iter().find_map(Read::shown);
    let Some(shown) = broken else {
        panic!("no break of the refinement with a value: {found:?}");
    };
    assert!(shown.contains(" leaves 4 "), "{shown}");
}

#[test]
fn a_step_that_writes_a_field_no_rule_gives_keeps_its_type() {
    let text = format!("{MACHINE}  idle on go → busy do push\neffect push writes n\n");
    let design = Design::load(&text);
    let found = still_meets(&design);
    let decisions: Vec<Decision> = found.iter().map(Decided::decision).collect();
    assert_eq!(decisions, [Decision::Holds], "{found:?}");
}

/// What a value's own type says holds of it wherever it is written, so the step is asked the
/// rest alone: a place that asks more, a type a parameter stands for, a value read amid the
/// step or after it, and one a rule states in some states only.
#[test]
fn a_step_is_not_asked_what_the_type_of_a_value_it_writes_whole_says() {
    const HOLDS: Decision = Decision::Holds;
    const BREAKS: Decision = Decision::Breaks;
    let rows: [(&str, &str, &[Decision]); 7] = [
        (
            "one(q)",
            "one(v: pos) writes n\n  rule r must then n' := v",
            &[],
        ),
        (
            "one(q)",
            "one(v: int) writes n\n  rule r must then n' := v + 1",
            &[HOLDS],
        ),
        (
            "one(q, b)",
            "one(v: pos, to: pos) writes to\n  rule r must then to' := v",
            &[BREAKS],
        ),
        (
            "one(n, 0)",
            "one[T](to: T, v: T) writes to\n  rule r must then to' := v",
            &[BREAKS],
        ),
        (
            "one, two, three",
            "one writes m\n  rule r must then m' := -4\n\
             effect two writes n\n  rule r must then n' := m\n\
             effect three writes m\n  rule r must then m' := 1",
            &[BREAKS, HOLDS],
        ),
        (
            "one",
            "one writes n, m\n  rule r must then n' := m' ∧ m' := n' ∧ n' < 1",
            &[BREAKS, BREAKS],
        ),
        (
            "one(q, false)",
            "one(v: pos, is_v: bool) writes n\n  rule r must when is_v then n' := v\n  \
             rule s must when ¬ is_v then n' := 0",
            &[BREAKS],
        ),
    ];
    for (calls, effects, decisions) in rows {
        let design = Design::load(&format!(
            "type pos = int where self > 0\ntype big = int where self > 5\n\
             enum state = idle | busy\nenum event = go {{ q: pos }}\n\
             record desk {{ state: state, n: pos, m: pos, b: big }}\n\
             machine d over desk.state on event initial idle otherwise stay\n  \
             idle on go {{ @q }} → busy do {calls}\neffect {effects}\n"
        ));
        let mut found: Vec<Decision> = all_still_meets(&design)
            .iter()
            .map(Decided::decision)
            .collect();
        found.sort_by_key(|one| *one != BREAKS);
        assert_eq!(found, decisions, "{calls}\n{effects}");
    }
}

/// A lit lamp is wired. `on` is the step that lights one.
fn lamp(on: &str) -> String {
    format!(
        "enum light = dark | lit\nenum press = go | rest\n\
         record lamp {{ state: light, wired: bool, seen: bool }} where state = lit ⇒ wired\n\
         record desk {{ lamp: lamp, open: bool }} where lamp.state = lit ⇒ open\n\
         component room\n  var d: desk\n  \
         machine m over d.lamp.state on press initial dark otherwise stay\n    \
         {on}\n    lit on rest → dark\n  \
         effect look writes d.lamp.seen\n    rule r_look must then d.lamp.seen' := true\n  \
         effect connect writes d.lamp.wired\n    rule r_connect must then d.lamp.wired' := true\n"
    )
}

#[test]
fn a_step_that_moves_its_state_is_held_to_each_record_that_reads_it() {
    let broken = |on: &str| {
        let design = Design::load(&lamp(on));
        let found = all_still_meets(&design);
        let count = |of: Decision| found.iter().filter(|each| each.decision() == of).count();
        (count(Decision::Breaks), count(Decision::Undecided))
    };
    for (on, breaks) in [
        ("dark on go → lit", 2),
        ("dark on go → lit do look", 2),
        ("dark on go when d.open → lit do look", 1),
        ("dark on go → lit do connect", 1),
        ("dark on go when d.open → lit do connect", 0),
        ("dark on go when d.lamp.wired ∧ d.open → lit", 0),
        ("dark on go → stay do look", 0),
    ] {
        assert_eq!(broken(on), (breaks, 0), "{on}");
    }
}

#[test]
fn a_rule_a_step_keeps_holds() {
    let text = format!(
        "{MACHINE}  idle on go → busy do bump\neffect bump writes m\n  rule r must then m' := m + 1\n\
         rule r_up for m must then m ≥ 0\n"
    );
    let design = Design::load(&text);
    let keeps = kept(&design);
    let held = keeps
        .iter()
        .filter(|(_, verdict)| verdict.decision() == Decision::Holds)
        .count();
    assert_eq!((held, keeps.len()), (1, 1), "{keeps:?}");
}

#[test]
fn a_rule_that_names_a_type_is_asked_of_each_step_that_writes_what_its_condition_reads() {
    let design = |then: &str| {
        Design::load(&format!(
            "enum state = idle | busy\nenum event = go\nrecord task {{ state: state, note: text }}\n\
             machine m over task.state on event initial idle otherwise stay\n  \
             idle on go → busy do swap\nvar known: set[text]\n\
             effect swap writes known\n  rule r_swap must then known' = {{ \"z\" }}\n\
             fn held(t: text) → bool = t ∈ known\nfn is_known(t: text) → bool = t ∈ Known\n\
             type Known = text where self ∈ known\ntype Held = text where held(self)\n\
             type Named = text where self ∈ Known\nrule r_known for m must then {then}\n"
        ))
    };
    for (then, decision) in [
        ("note ∈ Known", Decision::Breaks),
        ("note ∈ Held", Decision::Breaks),
        ("note ∈ Named", Decision::Breaks),
        ("is_known(note)", Decision::Breaks),
        ("match note | ∈ Known → true | _ → false", Decision::Breaks),
        // What a type's condition says of every value is asked at a few alone.
        ("∀ t ∈ Named · t ≠ \"z\"", Decision::Undecided),
    ] {
        let design = design(then);
        let keeps = kept(&design);
        let said: Vec<Decision> = keeps.iter().map(|(_, one)| one.decision()).collect();
        assert_eq!(said, [decision], "{then}: {keeps:?}");
    }
}

#[test]
fn a_rule_that_names_a_file_and_not_what_it_holds_leaves_no_step_undecided() {
    for (name, declares) in [
        ("store.path_of(claim_file)", ""),
        (
            "name(claim_file)",
            "fn name(f: store.file[text]) → path = (\n  match f.tolerant | true → \"old\" | false → store.path_of(f)\n)\n",
        ),
        (
            "name(claim_file)",
            "fn name(f: store.file[text]) → path\n  rule r_name must then result = \"claim\"\n",
        ),
    ] {
        let undecided = undecided_words_and_nodes(&format!(
            "use std.store\nenum step = moving_refs | landed | restoring\n\
             enum event = refs_answered {{ moved: bool }}\nrecord land {{ step: step, refs: bool }}\n\
             machine land_steps over land.step on event initial moving_refs terminal landed, restoring\n  \
             moving_refs on refs_answered {{ @moved }}\n    | moved → landed do write_refs\n    \
             | else → restoring\neffect write_refs writes refs\n  rule r_moves must then refs' := true\n\
             rule r_only_in_a_land for land_steps must when refs_answered {{ @moved }} then (\n  \
             write_refs ⇒ moved\n)\n\
             store.file claim_file {{ path = \"claim\", holds = text }}\n{declares}\
             record claim {{ root: path, lock: path }} where lock = join_path(root, {name})\n\
             rule r_one_lock must then (\n  \
             ∀ one, other ∈ claim · one.root = other.root ⇒ one.lock = other.lock\n)\n"
        ));
        assert_eq!(undecided, [], "{declares}{name}");
    }
}

#[test]
fn a_rule_one_machine_keeps_is_not_proved_of_another_machine() {
    let text = "enum state = idle | busy\nenum event = go\n\
        record ta { state: state, m: int }\nrecord tb { state: state, m: int }\n\
        machine a over ta.state on event initial idle otherwise stay\n  idle on go → busy do up\n\
        machine b over tb.state on event initial idle otherwise stay\n  idle on go → busy do down\n\
        effect up writes m\n  rule r_up must then m' := m + 1\n\
        effect down writes m\n  rule r_down must then m' := m - 1\n\
        rule r_a for a must then m ≥ 0\nrule r_b for b must then m ≥ 0\n";
    let design = Design::load(text);
    let keeps = kept(&design);
    let of = |holds: bool| -> Vec<_> {
        let kept = |verdict: &Decided| {
            let decision = verdict.decision();
            if decision == Decision::Holds {
                Some(true)
            } else if decision == Decision::Breaks {
                Some(false)
            } else {
                None
            }
        };
        keeps
            .iter()
            .filter(|(_, v)| kept(v) == Some(holds))
            .collect()
    };
    let (held, broken) = (of(true), of(false));
    assert_eq!((held.len(), broken.len()), (1, 1), "{keeps:?}");
    assert_ne!(
        held[0].0.declared().path(),
        broken[0].0.declared().path(),
        "{keeps:?}"
    );
}

#[test]
fn a_named_subset_decides_as_the_set_of_its_variants_written() {
    let text = "enum state = idle | busy | done\n  subset resting = idle | done\n\
        enum event = go | stop\nrecord task { state: state, held: bool }\n\
        machine m over task.state on event initial idle otherwise stay\n\
        \x20 idle on go → busy do grab\n  busy on stop → done do give\n\
        effect grab writes held\n  rule r_grab must then held' := true\n\
        effect give writes held\n  rule r_give must then held' := false\n\
        rule r_named for m must when state ∈ resting then ¬ held\n\
        rule r_written for m must when state ∈ { idle, done } then ¬ held\n";
    let design = Design::load(text);
    let keeps = kept(&design);
    let held = keeps
        .iter()
        .filter(|(_, verdict)| verdict.decision() == Decision::Holds)
        .count();
    assert_eq!((held, keeps.len()), (4, 4), "{keeps:?}");
}

#[test]
fn a_held_rules_goal_stays_at_the_rule_while_the_goal_of_a_steps_calls_moves_to_the_call_rule_that_blocked_it()
 {
    let text = "enum stage = idle | sending | done\nenum signal = go | sent\n\
         record parcel { stage: stage, weight: int }\n\
         pub interface Courier\n  op Ship(int) → bool\n\
         fn heavy(p: parcel) → bool\n\
         const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]\n\
         const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few\n\
         fn long(xs: list[int]) → int\n\
         \x20 | [] → 0\n\
         \x20 | [_, ...@rest] → 1 + long(rest)\n\
         component desk\n  var p: parcel\n\
         \x20 machine shipping over p.stage on signal initial idle terminal done otherwise stay\n\
         \x20   idle on go → sending do dispatch\n    sending on sent → done\n\
         \x20 effect dispatch writes p\n    rule d_heavy must then p.weight' := long(many ++ [p.weight]) ∧ p.weight' > 0\n\
         rule r_held for desk.shipping must when heavy(p) then p.weight ≥ 2\n";
    let design = Design::load(text);
    let checked = design.checked();
    let undecided: Vec<_> = checked
        .ledger
        .rows()
        .iter()
        .filter(|row| {
            row.asked_under() == StepsCode::Undecided.declared()
                && matches!(row.outcome(), Outcome::Asked { decided, .. }
                    if decided.decision() == Decision::Undecided)
        })
        .collect();
    let nodes: std::collections::BTreeSet<_> =
        undecided.iter().map(|row| row.about().node).collect();
    assert_eq!(undecided.len(), 3, "{undecided:?}");
    assert_eq!(nodes.len(), 2, "the held rule and the call rule: {nodes:?}");
    let found = checked
        .findings()
        .filter(|finding| finding.code() == StepsCode::Undecided.declared())
        .count();
    assert_eq!(found, 3, "one finding for each goal");
}

/// The words and the node of each `steps.undecided` finding of `text`.
fn undecided_words_and_nodes(text: &str) -> Vec<(String, NodeRef)> {
    let design = Design::load(text);
    let checked = design.checked();
    (checked.ledger.rows().iter())
        .filter(|row| row.asked_under() == StepsCode::Undecided.declared())
        .filter_map(|row| match row.outcome() {
            Outcome::Asked { decided, .. } if decided.decision() == Decision::Undecided => Some((
                fair_base::Plainly(&decided.words()).to_string(),
                row.about().node,
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn an_undecided_goal_of_a_steps_calls_names_the_rule_of_the_first_call_that_is_open() {
    let one = "enum stage = idle | sending | done\nenum signal = go | sent\n\
         record parcel { stage: stage, weight: int }\n\
         pub interface Courier\n  op Ship(int) → bool\n\
         const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]\n\
         const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few\n\
         fn long(xs: list[int]) → int\n\
         \x20 | [] → 0\n\
         \x20 | [_, ...@rest] → 1 + long(rest)\n\
         component desk\n  var p: parcel\n\
         \x20 machine shipping over p.stage on signal initial idle terminal done otherwise stay\n\
         \x20   idle on go → sending do dispatch\n    sending on sent → done\n\
         effect dispatch writes p\n  rule d_heavy must then p.weight' := long(many ++ [p.weight]) ∧ p.weight' > 0\n";
    let said = undecided_words_and_nodes(one);
    let [(words, _)] = said.as_slice() else {
        panic!("one undecided goal, not {said:?}");
    };
    assert!(
        words.contains("the rule `a.dispatch.d_heavy` of a call"),
        "{words}"
    );

    let two = format!(
        "{}effect notify writes p\n  rule n_heavy must then p.weight' := long(many ++ [p.weight]) ∧ p.weight' > 0\n",
        one.replace("do dispatch", "do dispatch, notify")
    );
    let said = undecided_words_and_nodes(&two);
    let [(words, node)] = said.as_slice() else {
        panic!("one undecided goal, not {said:?}");
    };
    assert!(
        words.contains("the rule `a.dispatch.d_heavy` of a call"),
        "{words}"
    );
    let design = Design::load(&two);
    assert!(
        steps(design.modelled())
            .into_iter()
            .all(|(_, at)| at != *node),
        "the first call that is open is told of at its rule"
    );
}

#[test]
fn two_calls_whose_rules_contradict_cannot_be_taken() {
    let text = format!(
        "{MACHINE}  idle on go → busy do put, check\neffect put writes m\n  rule r_set must then m' := 1\n\
         effect check writes n\n  rule r_check must then m = 2\n"
    );
    let design = Design::load(&text);
    let checked = design.checked();
    let taken: Vec<String> = steps(design.modelled())
        .into_iter()
        .flat_map(|(step, _)| {
            let want = Goal::from(CanTake {
                step: Taken::Machine(step),
            });
            let asked = decided_of(&checked.ledger, &want);
            asked
                .into_iter()
                .filter_map(Read::shown)
                .collect::<Vec<_>>()
        })
        .collect();
    let [shown] = taken.as_slice() else {
        panic!("one contradicting step, not {taken:?}");
    };
    assert!(
        shown.contains("the rules of its calls cannot all hold"),
        "{shown}"
    );
}

#[test]
fn a_step_of_several_events_is_asked_whether_its_calls_rules_can_hold_on_each() {
    let machine = MACHINE.replace("event = go", "event = go | stop");
    let on_stop = "e = event.stop ⇒ n' := 1 ∧ n' = 2";
    for (on, then, said) in [
        ("@e", "m = 2", Decision::Breaks),
        ("@e when e = event.stop", "m = 2", Decision::Breaks),
        ("@e", on_stop, Decision::Breaks),
        ("@e when e = event.go", on_stop, Decision::Holds),
        // A run takes it on `go`, which says nothing of `stop`.
        ("@e", "e = event.stop ⇒ n' × n' = 7", Decision::Undecided),
    ] {
        let design = Design::load(&format!(
            "{machine}  idle on {on} → busy do put, check(e)\n\
             effect put writes m\n  rule r_set must then m' := 1\n\
             effect check(e: event) writes n\n  rule r_check must then {then}\n"
        ));
        let checked = design.checked();
        let mut taken = Vec::new();
        for (step, _) in steps(design.modelled()) {
            let step = Taken::Machine(step);
            taken.extend(decided_of(&checked.ledger, &Goal::from(CanTake { step })));
        }
        let decisions: Vec<Decision> = taken.iter().map(|one| one.decision()).collect();
        assert_eq!(decisions, [said], "on {on}, {then}: {taken:?}");
    }
}

#[test]
fn an_every_step_rule_across_a_step_with_unreadable_event_is_not_proved_vacuously() {
    let text = format!(
        "{MACHINE}  idle on no_such_event → busy\n\
         rule r_every for m must then m' = 999\n"
    );
    let design = Design::load(&text);
    let checked = design.checked();
    let has_error = checked
        .findings()
        .any(|finding| finding.severity().is_error());
    assert!(has_error, "expected event error in findings");
    let keeps = kept(&design);
    let vacuous_holds = keeps
        .iter()
        .filter(|(_, verdict)| verdict.decision() == Decision::Holds)
        .count();
    assert_eq!(
        vacuous_holds, 0,
        "every-step rule across unreadable event must not be proved vacuously: {keeps:?}"
    );
}

#[test]
fn per_instance_machine_decides_identically_with_4_or_24_invariants_and_rotated_rules() {
    fn build(extra_rules: usize, rotate: usize, unused_fields: usize) -> String {
        let mut fields = vec![
            "state: command_state".to_owned(),
            "wrote: bool".to_owned(),
            "committed: bool".to_owned(),
            "ok: bool".to_owned(),
            "answered: bool".to_owned(),
        ];
        for i in 0..extra_rules {
            fields.push(format!("flag_{i}: bool"));
        }
        for i in 0..unused_fields {
            fields.push(format!("unused_{i}: bool"));
        }
        let fields = fields.join(",\n  ");
        let mut rules = Vec::with_capacity(extra_rules + 1);
        rules.push(
            "    rule r_ok_means_committed must when answered ∧ ok ∧ wrote then committed\n"
                .to_owned(),
        );
        for i in 0..extra_rules {
            rules.push(format!(
                "    rule r_extra_{i:02} must when state = idle ∧ ¬ answered then ¬ flag_{i}\n"
            ));
        }
        let shift = rotate % rules.len();
        rules.rotate_left(shift);
        let rules_body: String = rules.into_iter().collect();
        format!(
            "enum command_state = idle | done\n\
             enum command_event = fail\n\
             record command {{\n  {fields}\n}}\n\
             record command_queue {{ commands: list[command] }}\n\
             component node\n\
             \x20 var queue: command_queue\n\
             \x20 machine lifecycle over command.state on command_event initial done otherwise stay for c ∈ queue.commands\n\
             \x20   done on fail → stay do roll_back, finish\n\
             {rules_body}\
             effect roll_back writes committed\n\
             \x20 rule r_rolled_back must then ¬ committed'\n\
             effect finish writes answered\n\
             \x20 rule r_finished must then answered'\n"
        )
    }

    let summary = |text: &str| -> (usize, usize, usize) {
        let design = Design::load(text);
        let keeps = kept(&design);
        let holds = keeps
            .iter()
            .filter(|(_, v)| v.decision() == Decision::Holds)
            .count();
        let breaks = keeps
            .iter()
            .filter(|(_, v)| v.decision() == Decision::Breaks)
            .count();
        let undecided = keeps
            .iter()
            .filter(|(_, v)| v.decision() == Decision::Undecided)
            .count();
        (holds, breaks, undecided)
    };

    assert_eq!(summary(&build(3, 0, 0)), (3, 1, 0), "4 invariants");
    assert_eq!(summary(&build(23, 0, 0)), (23, 1, 0), "24 invariants");
    assert_eq!(
        summary(&build(23, 11, 0)),
        (23, 1, 0),
        "24 invariants rotated"
    );
    assert_eq!(
        summary(&build(23, 11, 8)),
        (23, 1, 0),
        "24 invariants rotated with unused fields"
    );
}

#[test]
fn path_parent_inversion_with_distinct_enum_paths_decides() {
    let text = "\
use std.store
enum cmd = claude | codex | agy | other
store.dir bin_dir { path = \"~/.local/bin\" }
fn launcher_path(c: cmd) → path ∈ path where (
  parent(self) = store.path_of(bin_dir) ∧ (∀ d ∈ cmd · d ≠ c ⇒ self ≠ launcher_path(d))
)
  via met_by { answer = join_path(store.path_of(bin_dir), name(c)) }
fn name(c: cmd) → path = match c | claude → \"claude\" | codex → \"codex\" | agy → \"agy\" | other → \"other\"
enum st = idle | done
enum ev = go
record r { s: st, changed: bool }
effect place writes changed, bin_dir
  rule r_done must then changed' := true ∧ (∀ c ∈ cmd · store.link(launcher_path(c), \"/usr/bin/app\"))
machine m over r.s on ev initial idle terminal done otherwise refuse
  idle on go → done do place
";
    let design = Design::load(text);
    let checked = design.checked();
    let undecided: Vec<_> = checked
        .findings()
        .filter(|f| f.code() == StepsCode::Undecided.declared())
        .collect();
    assert!(undecided.is_empty(), "expected 0 undecideds: {undecided:?}");
    let breaks: Vec<_> = checked
        .findings()
        .filter(|f| f.code() == StepsCode::Breaks.declared())
        .collect();
    assert!(breaks.is_empty(), "expected 0 breaks: {breaks:?}");
}

#[test]
#[ignore = "ML-6575: undecided, at the limit on rounds of ties between theories"]
fn step_refinement_with_count_and_alternating_quantifiers_decides() {
    let text = "\
use std.sets
enum profile = work | personal
enum mark_state = shown | hidden
type pct = int where self ≥ 0
record spend { limit_minor: (int where self > 0), decimal_places: (int where self ≥ 0) }
record cfg_item { name: text, p: profile }
record cfg { items: (list[cfg_item] where (count x ∈ self · x.p = work) = 1) }
record win { used: pct }
record item { name: text, enabled: bool, windows: list[win], spend: spend? }
record rec { item: item, mark: mark_state } where item.enabled ⇔ mark = shown
type recs = list[rec] where (∀ a, b ∈ self · a.item.name = b.item.name ⇒ a = b)
enum st = loaded | kept
enum ev = reload
record state { f: st, ok: bool }
var config: cfg
var records: recs
effect do_reload writes config, records
  rule r_diff must then send(sets.set_of(records') ∖ sets.set_of(records))
  rule r_follow must then (
    (∀ l ∈ config'.items · ∃ r ∈ records' · r.item.name = l.name)
    ∧ (∀ r ∈ records' · ∃ l ∈ config'.items · r.item.name = l.name)
    ∧ (∀ r ∈ records' · ∀ o ∈ records · r.item.name = o.item.name ⇒ r.mark = o.mark)
  )
machine m over state.f on ev initial loaded otherwise refuse
  loaded, kept on reload
    | ok → loaded do do_reload
    | else → kept
";
    let design = Design::load(text);
    let checked = design.checked();
    let bad: Vec<_> = checked
        .findings()
        .filter(|f| {
            f.code() == StepsCode::Undecided.declared() || f.code() == StepsCode::Breaks.declared()
        })
        .collect();
    assert!(bad.is_empty(), "expected 0 undecideds/breaks: {bad:?}");
}

#[test]
fn per_instance_counterexample_prints_stepped_instance_and_read_members_under_1kb() {
    let text = "\
enum state = idle | busy | done
enum event = go | finish
record task {
  key: text via unique,
  state: state,
  note: text,
  retries: int,
  active: bool
}
component server
  var tasks: list[task]
  machine m over task.state on event initial idle terminal done for t ∈ tasks
    idle on go → busy
    busy on finish → done
    idle on finish → stay
    busy on go → stay
rule r_one_busy for server.m must then ∀ a, b ∈ tasks · a ≠ b ∧ a.state = busy ⇒ b.state ≠ busy
";
    let design = Design::load(text);
    let checked = design.checked();
    let breaks: Vec<String> = checked
        .findings()
        .filter(|f| f.code() == crate::codes::CompositionCode::Breaks.declared())
        .map(|f| fair_base::Plainly(&f.message()).to_string())
        .collect();
    assert_eq!(breaks.len(), 1, "expected 1 composition break: {breaks:?}");
    let shown = &breaks[0];
    assert!(
        shown.len() < 1024,
        "counterexample exceeded 1 KB ({} bytes): {shown}",
        shown.len()
    );
    for unread in ["task.note", "task.retries", "task.active"] {
        assert!(
            !shown.contains(unread),
            "counterexample must leave out what nothing reads: {shown}"
        );
    }
    assert!(
        shown.contains("task.key") && shown.contains("task.state"),
        "counterexample should show what tells the two members apart and what the rule reads: {shown}"
    );
    assert!(
        shown.contains("state.idle") && shown.contains("event.go"),
        "counterexample should name the breaking step: {shown}"
    );
}

#[test]
fn top_level_rule_over_per_instance_collection_breaks_on_step() {
    let text = "\
enum state = pending | answered
enum event = reply
record cmd { id: int via unique, state: state, status: int }
component slave_node
  var commands: list[cmd]
  machine slave_command over cmd.state on event initial pending terminal answered for c ∈ commands
    pending on reply → answered
    answered on reply → stay
rule r_bad must then ∀ c ∈ slave_node.commands · c.state = answered ⇒ c.status ≠ c.status
";
    let design = Design::load(text);
    let checked = design.checked();
    let breaks: Vec<String> = checked
        .findings()
        .filter(|f| {
            f.code() == crate::codes::CompositionCode::Breaks.declared()
                || f.code() == StepsCode::Breaks.declared()
        })
        .map(|f| fair_base::Plainly(&f.message()).to_string())
        .collect();
    assert!(
        !breaks.is_empty(),
        "expected top-level rule over per-instance collection to break: {breaks:?}"
    );
}

#[test]
fn top_level_rule_over_two_components_per_instance_collections_is_asked_on_both() {
    let text = "\
enum cstate = pending | answered
enum cevent = reply
enum mstate = waiting | done
enum mevent = finish
record cmd { id: int via unique, state: cstate, status: int }
record copy { id: int via unique, state: mstate, status: int }
effect set_cmd_status writes status
  rule r_cmd must then status' := 1
effect set_copy_status writes status
  rule r_copy must then status' := 2
component slave_node
  var commands: list[cmd]
  machine slave_command over cmd.state on cevent initial pending terminal answered for c ∈ commands
    pending on reply → answered do set_cmd_status
    answered on reply → stay
component master_node
  var copies: list[copy]
  machine master_copy over copy.state on mevent initial waiting terminal done for m ∈ copies
    waiting on finish → done do set_copy_status
    done on finish → stay
rule r_match must then ∀ c ∈ slave_node.commands · ∀ m ∈ master_node.copies · c.id = m.id ∧ c.state = answered ∧ m.state = done ⇒ c.status = m.status
";
    let design = Design::load(text);
    let checked = design.checked();
    let breaks: Vec<String> = checked
        .findings()
        .filter(|f| {
            f.code() == crate::codes::CompositionCode::Breaks.declared()
                || f.code() == StepsCode::Breaks.declared()
        })
        .map(|f| fair_base::Plainly(&f.message()).to_string())
        .collect();
    assert!(
        breaks.len() >= 2,
        "expected rule over both collections to break on both machines' steps: {breaks:#?}"
    );
}

/// A desk whose parcel's refinement calls `refusal_of`, a match over
/// `forms` variants whose arms each call small helpers, while no step's
/// call reads the parcel's form.
fn desk(forms: usize) -> String {
    let fields = "{ title: text?, note: text?, target: text?, tag: text?, grams: int }";
    let variants: Vec<String> = (0..forms).map(|i| format!("  | f{i} {fields}\n")).collect();
    let refusals: Vec<String> = (0..forms)
        .map(|i| {
            let last = if i % 2 == 0 {
                "when_refused(target = none, reason.no_target)"
            } else {
                "when_refused(grams > 1000, reason.too_heavy)"
            };
            format!(
                "  | f{i} {{ @title, @note, @target, @tag, @grams }} → first_of(\n\
                 \x20   when_refused(label_of(title, note, target, tag) = \"\", reason.empty_label),\n\
                 \x20   when_refused(title = none, reason.no_title),\n    {last}\n  )\n"
            )
        })
        .collect();
    let weights: Vec<String> = (0..forms)
        .map(|i| format!("  | f{i} {{ @grams, etc }} → grams ≥ 0\n"))
        .collect();
    let (variants, refusals, weights) = (variants.concat(), refusals.concat(), weights.concat());
    format!(
        "use std.strings\n\
         enum phase = idle | reading | filing | sending | done\n\
         enum signal = open | read | file | send\n\
         enum reason = no_title | no_target | empty_label | too_heavy\n\
         enum form =\n{variants}\
         fn part(t: text?) → text = match t | @x when x ≠ none → x | _ → \"\"\n\
         fn when_refused(cond: bool, r: reason) → reason? = match r | @x when cond → x | _ → none\n\
         fn first_of(a: reason?, b: reason?, c: reason?) → reason? = (\n\
         \x20 match a | @x when x ≠ none → x | _ → (match b | @y when y ≠ none → y | _ → c)\n)\n\
         fn label_of(title: text?, note: text?, target: text?, tag: text?) → text = strings.join(\n\
         \x20 [part(title), part(note), part(target), part(tag), part(title), part(note)], \" \"\n)\n\
         fn refusal_of(f: form) → reason?\n{refusals}\
         fn form_ok(f: form) → bool\n{weights}\
         record parcel {{ phase: phase, chosen: form, count: int, printed: text }} where (\n\
         \x20 phase ∉ {{ idle, reading }} ⇒ form_ok(chosen) ∧ refusal_of(chosen) = none\n)\n\
         component desk\n\
         \x20 var p: parcel\n\
         \x20 machine handling over p.phase on signal initial idle terminal done otherwise stay\n\
         \x20   idle on open → reading do log_open\n\
         \x20   reading on read → filing do bump\n\
         \x20   filing on file → sending do bump\n\
         \x20   sending on send → done do say_failure\n\
         \x20 effect log_open writes p\n\
         \x20   rule r_logged must then p.count' := p.count + 1 ∧ p.phase' := p.phase ∧ p.chosen' := p.chosen\n\
         \x20 effect bump writes p\n\
         \x20   rule r_bumped must then p.count' := p.count + 1 ∧ p.phase' := p.phase ∧ p.chosen' := p.chosen\n\
         \x20 effect say_failure writes p\n\
         \x20   rule r_said must then p.printed' := \"failed\" ∧ p.phase' := p.phase ∧ p.chosen' := p.chosen\n"
    )
}

#[test]
fn a_steps_questions_decide_where_its_records_refinement_calls_a_large_function_no_call_reads() {
    let design = Design::load(&desk(16));
    let checked = design.checked();
    let mut undecided: Vec<_> = still_meets(&design)
        .into_iter()
        .filter(|decided| decided.decision() == Decision::Undecided)
        .collect();
    for (step, _) in steps(design.modelled()) {
        let step = Taken::Machine(step);
        let can_take = decided_of(&checked.ledger, &Goal::from(CanTake { step }));
        undecided.extend(
            can_take
                .into_iter()
                .filter(|decided| decided.decision() == Decision::Undecided)
                .cloned(),
        );
    }
    let words: Vec<String> = (undecided.iter())
        .map(|decided| fair_base::Plainly(&decided.words()).to_string())
        .collect();
    assert!(words.is_empty(), "{words:#?}");
}

/// Every broken `CanTake` finding's plain words across `text`, verifying the
/// design itself has no parse, name, or type errors.
fn can_take_breaks(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    let unexpected: Vec<String> = checked
        .findings()
        .filter(|f| f.severity().is_error() && f.code() != StepsCode::Breaks.declared())
        .map(|f| format!("{}: {}", f.code(), fair_base::Plainly(&f.message())))
        .collect();
    assert!(
        unexpected.is_empty(),
        "test design has unexpected errors: {unexpected:#?}"
    );
    let mut out = Vec::new();
    let modelled = design.modelled();
    let of_machines = steps(modelled)
        .into_iter()
        .map(|(step, _)| Taken::Machine(step));
    for step in of_machines.chain(modelled.lone_steps().map(Taken::Lone)) {
        for decided in decided_of(&checked.ledger, &Goal::from(CanTake { step })) {
            if decided.decision() == Decision::Breaks {
                out.push(fair_base::Plainly(&decided.words()).to_string());
            }
        }
    }
    out
}

#[test]
fn an_effects_unprimed_precondition_breaks_unguarded_callers_and_holds_when_guarded_or_by_invariant()
 {
    let text = "\
enum stage = peeking | replicating | done
enum signal = peek_answered | replicated | replication_failed
pub interface Peering
  op EscalateResponse()
record cmd { stage: stage, remote: bool, initiator_up: bool, answered: bool }
component node
  var cur: cmd
  machine lifecycle over cur.stage on signal initial peeking terminal done otherwise stay
    peeking on peek_answered → done do finish
    replicating on replicated
      | remote ∧ ¬ initiator_up → done
      | else → done do finish
    replicating on replication_failed → done do finish
  effect finish writes answered
    rule r_finish_answered must then answered' := true
    rule r_finish_remote must when remote then initiator_up ∧ Peering.EscalateResponse
  rule r_peeking_up for lifecycle must when stage = peeking ∧ remote then initiator_up
";
    let breaks = can_take_breaks(text);
    assert_eq!(
        breaks.len(),
        1,
        "only the unguarded replication_failed step should break: {breaks:#?}"
    );
    assert!(
        breaks[0].contains("replication_failed") && breaks[0].contains("finish"),
        "{}",
        breaks[0]
    );
}

#[test]
fn an_effects_implied_preconditions_through_primed_equalities_bounds_and_disjunctions() {
    let text = "\
enum stage = idle | busy
enum signal = go_a | go_b | go_ok
enum kind = file | dir | other
record task {
  stage: stage,
  k: kind,
  free: bool,
  held: bool,
  ok: bool,
  n: int,
  lim: int,
  floor: int,
  cap: int,
  lo: int,
  hi: int
}
machine m over task.stage on signal initial idle otherwise stay
  idle on go_a → busy do grab, sort, span
  busy on go_b → idle do keep, inc
  idle on go_ok
    | floor + 1 < cap → busy do span
    | else → stay
effect grab writes held
  rule r_grab must then held' := free ∧ held' := true
effect sort writes ok
  rule r_sort must then k ∈ { file, dir } ∧ (ok' := (k = file))
effect keep writes held, ok
  rule r_keep must then (held' := (k = file)) ∧ (k ≠ file ⇒ ok' := free)
effect inc writes n
  rule r_inc must then n' := n + 1 ∧ n' ≤ lim
effect span writes lo, hi
  rule r_span must then floor ≤ lo' ∧ lo' < hi' ∧ hi' ≤ cap
  rule r_widest may when floor < cap then lo' := floor ∧ hi' := cap
";
    let breaks = can_take_breaks(text);
    assert_eq!(breaks.len(), 2, "go_a and go_b should break: {breaks:#?}");
    assert!(
        breaks.iter().any(|w| w.contains("go_a")
            && w.contains("grab")
            && w.contains("sort")
            && w.contains("span")),
        "{breaks:#?}"
    );
    assert!(
        breaks
            .iter()
            .any(|w| w.contains("go_b") && w.contains("inc") && !w.contains("keep")),
        "{breaks:#?}"
    );
    assert!(
        !breaks.iter().any(|w| w.contains("go_ok")),
        "guarded go_ok should hold: {breaks:#?}"
    );
}

/// What is stated of a function that a call's rules read under a condition is no reason for
/// the condition to hold where the call is made.
#[test]
fn a_calls_precondition_is_not_shown_by_what_its_rules_read_under_it() {
    let (breaks, undecided) = ("steps.breaks", "steps.undecided");
    for (rules, code) in [
        ("r_put must then n ≥ 0 ∧ j' := f(n)", breaks),
        ("r_put must then k' := n ∧ k' ≥ 0 ∧ j' := f(n)", undecided),
        (
            "r_put must then (n ≥ 0 ⇒ j' := f(n)) ∧ (n < 0 ⇒ k > 0)",
            breaks,
        ),
        (
            "r_put must then (match n ≥ 0 | true → j' := f(n) | false → k > 0)",
            breaks,
        ),
        (
            "r_put must when n ≥ 0 then j' := f(n)\n  rule r_low must when n < 0 then k > 0",
            breaks,
        ),
        (
            "r_put must then k' := n ∧ k' ∈ 0..10 ∧ j' := f(n) ∧ n ≥ 0",
            undecided,
        ),
    ] {
        let text = format!(
            "\
type Count = int where self ≥ 0
fn f(n: Count) → int
  rule same must then result = n ∧ result ≥ 0
enum stage = idle | done
enum signal = go
record task {{ stage: stage, n: int, k: int, j: int }}
machine m over task.stage on signal initial idle terminal done otherwise stay
  idle on go → done do put
effect put writes k, j
  rule {rules}
"
        );
        let design = Design::load(&text);
        let checked = design.checked();
        let errors = (checked.findings())
            .filter(|found| found.severity().is_error())
            .map(|found| found.code().to_string());
        assert_eq!(errors.collect::<Vec<_>>(), [code], "{rules}");
    }
}

#[test]
fn a_chained_second_call_sees_the_state_left_by_the_first_call() {
    let text = "\
enum stage = idle | done
enum signal = go_bad | go_ok
record task { stage: stage, n: int }
machine m over task.stage on signal initial idle terminal done otherwise stay
  idle on go_bad
    | n < 2 → done do bump, bump
    | else → stay
  idle on go_ok
    | n < 1 → done do bump, bump
    | else → stay
effect bump writes n
  rule r_bumped must then n' := n + 1
  rule r_room must then n < 2
";
    let breaks = can_take_breaks(text);
    assert_eq!(breaks.len(), 1, "only go_bad should break: {breaks:#?}");
    assert!(
        breaks[0].contains("go_bad") && breaks[0].contains("bump"),
        "{}",
        breaks[0]
    );
}

#[test]
fn a_rule_named_calls_precondition_is_enforced_under_its_guard() {
    let text = "\
enum stage = idle | busy
enum signal = go_bad | go_ok
record task { stage: stage, flag: bool, ready: bool, done_flag: bool }
component node
  var cur: task
  machine m over cur.stage on signal initial idle otherwise stay
    idle on go_bad → busy do outer
    idle on go_ok
      | ¬ cur.flag ∨ cur.ready → busy do outer
      | else → stay
  effect outer writes cur.done_flag
    rule r_outer must when cur.flag then inner
  effect inner writes cur.done_flag
    rule r_inner must then cur.ready ∧ cur.done_flag' := true
";
    let breaks = can_take_breaks(text);
    assert_eq!(breaks.len(), 1, "only go_bad should break: {breaks:#?}");
    assert!(
        breaks[0].contains("go_bad") && breaks[0].contains("outer"),
        "{}",
        breaks[0]
    );
}

/// A machine whose event `go_*` calls the effect of that name, over an
/// effect whose result is its own at each slot.
const MARKS: &str = "\
enum state = idle | busy
enum event = go_every | go_written | go_some | go_through | go_twice | go_spread | go_need
enum slot = left | right
record task { state: state, ok: bool, was: bool, ready: bool, at: slot }
machine m over task.state on event initial idle otherwise stay
  idle on go_every → busy do every
  idle on go_written → busy do written
  idle on go_some → busy do some
  idle on go_through → busy do through
  idle on go_twice → busy do one(left), save, one(right)
  idle on go_spread → busy do spread
  idle on go_need → busy do need
effect mark(s: slot) → bool
  rule r_mark must then result := (s = left)
effect put(s: slot) writes ok
  rule r_put must then ok' := (s = left)
fn marks(s: slot) → bool = mark(s)
fn marks_where(s: slot, when_ready: bool) → bool = when_ready ∧ mark(s)
effect one(s: slot) writes ok
  rule r_one must then mark(s) ∧ ok' := mark(s).result
effect save writes was
  rule r_save must then was' := ok
effect every writes ok
  rule r_every must then (∀ s ∈ slot · mark(s)) ∧ ok' := (mark(left).result ∧ ¬ mark(right).result)
effect written writes ok
  rule r_written must then (∀ s ∈ { at, right } · mark(s)) ∧ ok' := mark(right).result
effect some writes ok
  rule r_some must then ∃ s ∈ slot · put(s)
effect through writes ok
  rule r_through must then marks(left) ∧ marks(right) ∧ ok' := mark(right).result
effect spread writes ok
  rule r_spread must then ∀ s ∈ slot · put(s)
effect need writes ok
  rule r_need must then (∀ s ∈ slot · marks_where(s, ready)) ∧ ok' := mark(left).result
";

#[test]
fn each_call_a_rule_names_is_made_and_answers_for_itself() {
    let breaks = can_take_breaks(MARKS);
    // `some` does not say which of two calls it makes, `spread` puts two values and says no
    // order, and `need` calls where `ready` is false.
    let said = |event: &str| breaks.iter().filter(|w| w.contains(event)).count();
    let each = ["go_some", "go_spread", "go_need"].map(said);
    assert_eq!((breaks.len(), each), (3, [1, 1, 1]), "{breaks:#?}");
}

#[test]
fn a_rule_over_two_calls_of_one_effect_reads_what_each_gave() {
    let text = "enum state = idle | busy\nenum event = go\nenum slot = left | right\n\
        record task { state: state, ok: bool, was: bool }\n\
        machine m over task.state on event initial idle otherwise stay\n  idle on go → busy do two\n\
        effect mark(s: slot) → bool\n  rule r_mark must then result := (s = left)\n\
        effect one(s: slot) writes ok\n  rule r_one must then mark(s) ∧ ok' := mark(s).result\n\
        effect save writes was\n  rule r_save must then was' := ok\n\
        effect two writes ok, was do one(left), save, one(right)\n\
        rule r_apart for m must when state = idle then was' ∧ ¬ ok'\n\
        rule r_alike for m must when state = idle then was' = ok'\n";
    let design = Design::load(text);
    let keeps = kept(&design);
    let count = |decision| {
        let of = |(_, verdict): &&(_, Decided<'_>)| verdict.decision() == decision;
        keeps.iter().filter(of).count()
    };
    // The step on `go` breaks `r_alike` alone, and the step that stays breaks neither.
    let (held, broken) = (count(Decision::Holds), count(Decision::Breaks));
    assert_eq!((held, broken, keeps.len()), (3, 1, 4), "{keeps:?}");
}

/// What a call of a generic effect or op gave is of the types the call gives, and is nothing
/// that a call with the same arguments gave at other types.
#[test]
fn what_a_generic_call_gave_is_read_at_the_types_of_the_call() {
    let fill = "effect fill[T](x: T) → T?\n  rule r_is must then result := x\n";
    let make = "effect make[T](n: int) → T?\n  rule r_is must then result := none\n";
    let add = "record bag[T] { items: list[T] }\n  op add(self, item: T) → T? writes self.items\n\
        \x20   rule r_is must then result := item ∧ self.items' := self.items\n";
    let push = "interface stack[T]\n  op push(item: T) → T? writes this\n\
        rule r_is must when stack.push then answer := item\n";
    let twice = "make[text](x) ∧ make[int](x) ∧ seen' := make[int](x).result";
    let rows = [
        ("fill(x) ∧ seen' := fill(x).result", "x", "int", "", fill),
        (twice, "none", "int", "", make),
        (
            "held.add(x) ∧ seen' := held.add(x).result",
            "x",
            "bag[int]",
            ", held.items",
            add,
        ),
        (
            "held.push(x) ∧ seen' := held.push(x).answer",
            "x",
            "stack[int]",
            ", held",
            push,
        ),
    ];
    let told = |then: &str, held: &str, rest: &str| {
        let text = format!(
            "enum state = idle | busy\nenum event = go\n\
            record task {{ state: state, seen: int?, x: int, held: {held} }}\n\
            machine m over task.state on event initial idle terminal busy otherwise stay\n\
            \x20 idle on go → busy do uses(x)\n{rest}  rule r_seen must then {then}\n"
        );
        let mut found = found(&text);
        let first = found.remove(0);
        assert_eq!(first, (FlowsCode::Unbrought.declared(), "m".to_owned()));
        found
    };
    for (then, is, held, writes, called) in rows {
        let rest = format!(
            "rule is_so for m must when state = idle then seen' = {is}\n\
            rule is_not_so for m must when state = idle then seen' ≠ {is}\n\
            {called}effect uses(x: int) writes seen{writes}\n"
        );
        assert_eq!(told(then, held, &rest), breaking(&["is_not_so"]), "{then}");
    }
    // Neither the arguments nor the line that calls it say what `T` is.
    let unsaid = told(
        "make(x) ∧ seen' := none",
        "int",
        &format!("{make}effect uses(x: int) writes seen\n"),
    );
    let form = (TypesCode::Form.declared(), "r_seen".to_owned());
    assert_eq!(unsaid, [form]);
}

#[test]
fn a_later_gated_call_reading_a_target_written_field_does_not_false_positive() {
    let text = "\
use std.process
use std.store
via process.runs
enum stage = idle | busy
enum signal = go
store.file fa { path = \"a.txt\", holds = text }
record task { stage: stage, flag: bool }
machine m over task.stage on signal initial idle otherwise stay
  idle on go → busy do e_no, e_maybe
effect e_no writes fa, flag
  rule r_no must then ¬ store.write(fa) ∧ flag' := false
effect e_maybe writes fa
  rule r_maybe must when flag then store.write(fa)
";
    let breaks = can_take_breaks(text);
    assert!(
        breaks.is_empty(),
        "e_no leaves flag false, so e_maybe does not write fa: {breaks:#?}"
    );
}

#[test]
fn a_writing_op_definition_enforces_its_called_effects_preconditions() {
    let text = "\
record ticket { fee: int, ready: bool }
interface Desk
  op Take(ticket) writes input.fee
effect bump_ready(t: ticket) writes t.fee
  rule r_bump must then t.ready ∧ t'.fee := t.fee + 1
record tidy { n: int }
  provides Desk
    op Take writes input.fee do bump_ready(input)
";
    let breaks = can_take_breaks(text);
    assert_eq!(
        breaks.len(),
        1,
        "writing op definition calling unguarded bump_ready should break: {breaks:#?}"
    );
    assert!(breaks[0].contains("bump_ready"), "{}", breaks[0]);
}

const COUNT_OVER_RECORDS_FIXTURE: &str = "\
enum role = searching | mastering
enum cmd_state = ready | processing | done
enum ev = take_ok | take_bad | push_ok | evict_push | push_bad

record peer {
  id: text,
  name: text,
  host: text,
  port: (int where self > 0),
  priority: (int where self ≥ 0),
  commits: (int where self ≥ 0),
  subscribed: bool,
  logged_in: bool,
  approved: bool,
  mastering: bool
}

record cmd {
  state: cmd_state,
  priority: (int where self ∈ 0 .. 1000),
  throttled: bool,
  wrote: bool,
  ok: bool
}

record node_state {
  role: role,
  peers: list[peer],
  uncommitted: bool
}

record cmd_queue {
  commands: list[cmd]
} where (count c ∈ commands · c.throttled) ≤ 100

component node
  var here: node_state
  var queue: cmd_queue
  var cur: cmd

  fn majority_subscribed → bool = 2 × (count p ∈ here.peers · p.subscribed) ≥ length(here.peers)

  effect process_write writes cur.wrote, here.uncommitted
    rule r_proc must then here.uncommitted' := cur.wrote'

  effect push_unthrottled writes queue
    rule r_push_ok must then ¬ cur.throttled ⇒ queue' := cmd_queue { commands = queue.commands ++ [cur] }

  effect evict_and_push writes queue
    rule r_evict must then (
      length(queue.commands) ≥ 1 ∧ queue.commands[0].throttled
      ⇒ queue' = cmd_queue { commands = drop(queue.commands, 1) ++ [cur] }
    )

  effect push_unguarded writes queue
    rule r_push_bad must then queue'.commands := queue.commands ++ [cur]

  machine lifecycle over cur.state on ev initial ready terminal done otherwise stay
    ready on take_ok
      | here.role ≠ role.mastering → stay
      | ¬ majority_subscribed → stay
      | else → processing do process_write
    ready on take_bad → processing
    ready on push_ok
      | ¬ cur.throttled → stay do push_unthrottled
      | else → stay
    ready on evict_push
      | length(queue.commands) ≥ 1 ∧ queue.commands[0].throttled → stay do evict_and_push
      | else → stay
    ready on push_bad
      | cur.throttled → stay do push_unguarded
      | else → stay
    processing on push_ok → done

  rule r_write_needs_majority for lifecycle must when cur.state = cmd_state.processing then majority_subscribed
";

#[test]
fn count_over_record_list_proves_majority_and_queue_cap_and_confirms_breaks() {
    let design = Design::load(COUNT_OVER_RECORDS_FIXTURE);
    // Guarded majority step holds; unguarded take_bad breaks with a confirmed counterexample.
    let kept_rows = kept(&design);
    assert!(
        kept_rows
            .iter()
            .all(|(_, d)| d.decision() != Decision::Undecided),
        "expected no undecided kept rules: {kept_rows:#?}"
    );
    let kept_breaks: Vec<_> = kept_rows
        .iter()
        .filter(|(_, d)| d.decision() == Decision::Breaks)
        .collect();
    assert_eq!(
        kept_breaks.len(),
        1,
        "only take_bad should break: {kept_breaks:#?}"
    );

    // Unthrottled push and head-throttled eviction hold; unguarded throttled push breaks cleanly.
    let meets_rows = all_still_meets(&design);
    assert!(
        !meets_rows.is_empty(),
        "expected StillMeets goals for queue"
    );
    assert!(
        meets_rows
            .iter()
            .all(|d| d.decision() != Decision::Undecided),
        "expected no undecided StillMeets goals: {meets_rows:#?}"
    );
    let meets_breaks: Vec<_> = meets_rows
        .iter()
        .filter(|d| d.decision() == Decision::Breaks)
        .collect();
    assert_eq!(
        meets_breaks.len(),
        1,
        "only push_bad should break cmd_queue cap: {meets_breaks:#?}"
    );
}

/// Every `StillMeets` verdict across all steps of `design`, including record-level
/// `where` refinements whose diagnostic node points to the record declaration.
fn all_still_meets(design: &Design) -> Vec<Decided<'_>> {
    let checked = design.checked();
    let mut found = Vec::new();
    for (step, _) in steps(design.modelled()) {
        for refinement in step.refinements() {
            let want = Goal::from(fair_prove::StillMeets { refinement });
            for decided in decided_of(&checked.ledger, &want) {
                found.push(decided.clone());
            }
        }
    }
    found
}

#[test]
fn broken_pure_functions_and_bad_arguments_never_falsely_prove_caller_steps() {
    // 1. A broken pure function (`fn bad_pos → Pos = -1`) must NOT prove a step writing `Pos`.
    let broken_fn = "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
fn bad_pos → Pos = -1
record box { stage: stage, n: Pos }
effect set_bad writes n
  rule r_set must then n' := bad_pos + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_bad
";
    let design = Design::load(broken_fn);
    let meets_rows = all_still_meets(&design);
    assert!(
        meets_rows.iter().any(|d| d.decision() == Decision::Breaks),
        "broken pure function must not falsely prove StillMeets: {meets_rows:#?}"
    );

    // 2. Passing an invalid argument (`-1`) to a verified pure function (`id_pos(x: Pos) → Pos = x`)
    // must NOT falsely prove `n': Pos` because parameter refinements guard the return assumption.
    let bad_arg = "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
fn id_pos(x: Pos) → Pos = x
record box { stage: stage, n: Pos }
effect set_bad_arg writes n
  rule r_set must then n' := id_pos(-1) + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_bad_arg
";
    let design = Design::load(bad_arg);
    let meets_rows = all_still_meets(&design);
    assert!(
        meets_rows.iter().any(|d| d.decision() == Decision::Breaks),
        "verified pure function called with invalid argument must break StillMeets: {meets_rows:#?}"
    );
}

#[test]
fn transitive_broken_callees_consts_defaults_and_recursive_wrappers_never_prove_still_meets() {
    let cases = [
        (
            "wrapper over broken callee",
            "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
fn bad → Pos = -1
fn wrap → Pos = bad
record box { stage: stage, n: Pos }
effect set_wrap writes n
  rule r_set must then n' := wrap + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_wrap
",
        ),
        (
            "wrapper over broken const",
            "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
const bad_c: Pos = -1
fn wrap → Pos = bad_c
record box { stage: stage, n: Pos }
effect set_wrap writes n
  rule r_set must then n' := wrap + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_wrap
",
        ),
        (
            "wrapper over broken field default",
            "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
record inner { x: Pos = -1 }
fn wrap(k: int) → inner = inner {}
record box { stage: stage, w: inner }
effect set_wrap writes w
  rule r_set must then w'.x := wrap(0).x + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_wrap
",
        ),
        (
            "wrapper over broken recursive callee",
            "\
type Pos = int where self > 0
enum stage = idle | busy
enum ev = go
fn bad_rec(k: int) → Pos = (match k ≤ 0 | true → -1 | false → bad_rec(k - 1))
fn wrap(k: int) → Pos = bad_rec(k)
record box { stage: stage, n: Pos }
effect set_wrap writes n
  rule r_set must then n' := wrap(0) + 1
machine m over box.stage on ev initial idle otherwise stay
  idle on go → busy do set_wrap
",
        ),
    ];
    for (label, text) in cases {
        let design = Design::load(text);
        let meets_rows = all_still_meets(&design);
        assert!(
            meets_rows.iter().any(|d| d.decision() == Decision::Breaks),
            "{label} must break StillMeets, got: {meets_rows:#?}"
        );
    }
}

#[test]
fn verified_return_does_not_assume_unchecked_via_unique() {
    let text = "\
enum stage = idle | busy
enum ev = go
record item { id: int via unique, v: int }
fn dup → list[item] = [item { id = 1, v = 10 }, item { id = 1, v = 20 }]
component c
  var st: stage
  var items: list[item]
  effect go_e writes items
    rule r_go must then items' := dup
  machine m over st on ev initial idle otherwise stay
    idle on go → busy do go_e
  rule r_impossible for m must when st = stage.busy then length(items) = 0
";
    let design = Design::load(text);
    let kept_rows = kept(&design);
    assert!(
        kept_rows
            .iter()
            .any(|(_, d)| d.decision() == Decision::Breaks),
        "duplicate via-unique list must not become inconsistent and prove impossible rule: {kept_rows:#?}"
    );
}

#[test]
fn count_predicate_reading_written_variable_breaks_still_meets_for_list_and_set() {
    let list_text = "\
enum stage = idle | busy
enum ev = go
record state { xs: list[int], limit: int } where (count p ∈ xs · p > limit) ≤ 0
component c
  var st: stage
  var box: state
  effect lower_limit writes box.limit
    rule r_lower must then box.limit' := box.limit - 1
  machine m over st on ev initial idle otherwise stay
    idle on go → busy do lower_limit
";
    let list_design = Design::load(list_text);
    let list_meets = all_still_meets(&list_design);
    assert!(
        list_meets.iter().any(|d| d.decision() == Decision::Breaks),
        "list count predicate reading written limit must break StillMeets: {list_meets:#?}"
    );

    let set_text = "\
enum stage = idle | busy
enum ev = go
record state { ys: set[int], limit: int } where (count p ∈ ys · p > limit) ≤ 0
component c
  var st: stage
  var box: state
  effect lower_limit writes box.limit
    rule r_lower must then box.limit' := box.limit - 1
  machine m over st on ev initial idle otherwise stay
    idle on go → busy do lower_limit
";
    let set_design = Design::load(set_text);
    let set_meets = all_still_meets(&set_design);
    assert!(
        set_meets.iter().any(|d| d.decision() == Decision::Breaks),
        "set count predicate reading written limit must break StillMeets: {set_meets:#?}"
    );
}

/// The words of each error the check finds in `text`.
fn errors(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    let found = (checked.findings()).filter(|shown| shown.severity() == Severity::Error);
    found
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect()
}

#[test]
fn a_name_several_events_of_a_transition_bind_is_the_value_of_the_one_taken() {
    for on in [
        "set { @v }, add { @v }, cut { @v }",
        "add { @v }, cut { @v }, set { @v }",
        "cut { @v }, set { @v }, add { @v }",
    ] {
        let found = errors(&format!(
            "enum phase = open | shut\n\
             enum tick = set {{ v: int }} | add {{ v: int, w: int }} | cut {{ v: int }}\n\
             record desk {{ state: phase, n: int }}\n\
             effect put(v: int) writes n\n  rule r_put must then n' := v\n\
             machine m over desk.state on tick initial open terminal shut\n\
             \x20 open on {on} when v > 0 → shut do put(v)\n\
             \x20 rule r_set must when set {{ @v }} then n' = v\n\
             \x20 rule r_add must when add {{ @w }} then n' = w\n\
             \x20 rule r_cut must when cut {{ @v }} then n' = v ∧ n' > 0\n"
        ));
        assert!(
            matches!(&found[..], [one] if one.contains("r_add")),
            "{on}: {found:#?}"
        );
    }
}

#[test]
fn a_name_an_op_and_an_event_of_a_transition_bind_is_the_input_or_the_field_of_the_one_taken() {
    let found = errors(
        "use std.observed\nenum phase = open | shut\nenum tick = go | set { n: int, key: int }\n\
         record order { key: int }\n\
         interface Desk\n  op Take(n: int)\n  op Give(n: int)\n  op Send(order)\n\
         component outside\n  via observed.outside\n\
         component post\n  var st: phase\n  var held: int\n\
         \x20 effect keep(v: int) writes held\n    rule r_keep must then held' := v\n\
         \x20 machine m over st on tick initial open terminal shut\n\
         \x20   open on Desk.Take, Desk.Give → stay do keep(n)\n\
         \x20   open on Desk.Send { @key }, set { @key } → stay do keep(key)\n\
         \x20   open on go → shut\n\
         \x20   rule r_set must when set { @key } then held' = key\n\
         \x20 rule r_take must when Desk.Take then held' = n\n\
         \x20 rule r_give must when Desk.Give then held' = n + 1\n\
         \x20 rule r_send must when Desk.Send then held' = input.key\n\
         flow outside → post { go, set, Desk.Take, Desk.Give, Desk.Send }\n",
    );
    assert!(
        matches!(&found[..], [one] if one.contains("r_give")),
        "{found:#?}"
    );
}

#[test]
fn a_recursive_function_that_reads_the_instance_is_a_value_of_its_own_at_each_moment() {
    let door = "enum st = open | shut\nenum ev = close\n\
         record door { state: st, full: bool, log: list[int] }\n\
         effect empty writes full\n  rule r_empty must then full' := false\n";
    let cases = [
        (
            "before a step and after it",
            "fn deep(xs: list[int]) → bool\n  | [] → full\n  | [_, ...@rest] → deep(rest)\n\
             machine life over door.state on ev initial open otherwise stay\n\
             \x20 open on close → shut\n\x20 shut on close → stay do empty\n\
             rule r_deep for life must when state = shut then deep(log)\n",
        ),
        (
            "after a call of the step and after the step",
            "fn left(xs: list[int]) → bool\n  | [] → full'\n  | [_, ...@rest] → left(rest)\n\
             effect fill writes full\n  rule r_fill must then left(log)\n\
             machine life over door.state on ev initial shut otherwise stay\n\
             \x20 shut on close → stay do fill, empty\n\
             rule r_left for life must when close then left(log)\n",
        ),
    ];
    for (label, text) in cases {
        let design = Design::load(&format!("{door}{text}"));
        let rows = kept(&design);
        let decisions: Vec<_> = (rows.iter())
            .map(|(_, verdict)| verdict.decision())
            .collect();
        assert!(!decisions.is_empty(), "{label}: the rule is asked");
        assert!(
            !decisions.contains(&Decision::Holds),
            "{label}: no step keeps the rule: {decisions:?}"
        );
    }
}

#[test]
fn a_step_that_breaks_a_rule_of_std_is_told_of_at_the_step() {
    let text = "\
use std.process
use std.store
via process.runs
store.dir kept_dir { path = \"~/kept\" }
store.dir swept_dir { path = \"~/swept\", removed = swept }
enum phase = idle | busy
enum tick = go | wipe | sweep
record task { state: phase }
machine m over task.state on tick initial idle otherwise stay
  idle on go → busy
  busy on wipe → idle do store.remove(kept_dir)
  busy on sweep → idle do store.remove(swept_dir)
";
    let design = Design::load(text);
    let source = format!("# fair\n{text}");
    let checked = design.checked();
    let broken: Vec<_> = (checked.findings())
        .filter(|shown| shown.severity() == Severity::Error)
        .map(|shown| {
            let start = usize::try_from(shown.span().start()).expect("a small file");
            let line = source[start..].lines().next().unwrap_or_default();
            (line, Plainly(&shown.message()).to_string())
        })
        .collect();
    assert!(
        !broken.is_empty()
            && broken.iter().all(|(line, said)| {
                line.contains("store.remove(kept_dir)")
                    && said.contains("std.store.s_never_removed")
            }),
        "{broken:#?}"
    );
}

/// The code of each error the check finds in `text`.
fn error_codes(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    let found = (checked.findings()).filter(|shown| shown.severity() == Severity::Error);
    found.map(|shown| shown.code().to_string()).collect()
}

/// Agents held as `held`, each of which adds `more` to its `field` in a step.
fn agents(id: &str, held: &str, (field, more): (&str, &str)) -> String {
    format!(
        "enum phase = open | done\nrecord agent {{ id: int{id}, phase: phase, n: int }}\n\
         enum tick = go | stop\nvar agents: {held}\n\
         machine run over agent.phase on tick initial open terminal done for a ∈ agents\n  \
           open on go → open do step\n  open on stop → done\n\
         effect step writes agent.{field}\n  \
           rule r_step must then agent.{field}' := agent.{field} + {more}\n"
    )
}

#[test]
fn a_step_of_one_member_is_asked_what_its_collection_says() {
    let apart = "(set[agent] where ∀ a, b ∈ self · a.id = b.id ⇒ a = b)";
    let low = "set[(agent where n ≤ 5)]";
    for (id, held, breaking, keeping) in [
        ("", apart, ("id", "1"), ("n", "1")),
        ("", low, ("n", "1"), ("n", "0")),
        (" via unique", "set[agent]", ("id", "1"), ("n", "1")),
        (" via unique", "list[agent]", ("id", "1"), ("n", "1")),
    ] {
        let of = |step| error_codes(&agents(id, held, step));
        assert_eq!(of(breaking), ["steps.breaks"], "{id} {held}");
        assert_eq!(of(keeping), Vec::<String>::new(), "{id} {held}");
    }
}

#[test]
fn a_step_is_asked_each_part_of_which_its_type_asks_the_same() {
    for (held, left, says) in [
        (
            "list[two]",
            "x' := [two { a = A, b = B }]",
            "x' ≠ [] ∧ (∀ p ∈ x' · p.a = A ∧ p.b = B)",
        ),
        (
            "list[(pos, pos)]",
            "x' := [(A, B)]",
            "x' ≠ [] ∧ (∀ p ∈ x' · p.0 = A ∧ p.1 = B)",
        ),
        (
            "map[pos, pos]",
            "x' := { A: B }",
            "sets.keys(x') = { A } ∧ lookup(x', A) = B",
        ),
    ] {
        let errors = |says: &str| {
            error_codes(&format!(
                "use std.sets\ntype pos = int where self > 0\nrecord two {{ a: pos, b: pos }}\n\
                 enum state = idle | ended\nenum tick = go\nvar at: state\nvar x: {held}\n\
                 machine m over at on tick initial idle terminal ended\n  \
                   idle on go → ended do one\n\
                 effect one writes x\n  rule r_one must then {says}\n"
            ))
        };
        let of = |says: &str, first: &str, second: &str| {
            errors(&says.replace('A', first).replace('B', second))
        };
        assert_eq!(of(left, "1", "2"), Vec::<String>::new(), "{held}");
        for (first, second) in [("0", "2"), ("1", "0")] {
            // It is an error where the value is written, or where the step leaves it, or both.
            let found = of(left, first, second);
            let is_of_value = |code: &String| code == "types.refinement" || code == "steps.breaks";
            assert!(
                !found.is_empty() && found.iter().all(is_of_value),
                "{held}: {found:?}"
            );
        }
        // Where a rule limits what `x` holds, that no rule says it is the finding.
        for (first, second) in [("1", "2"), ("0", "2"), ("1", "0")] {
            assert_eq!(of(says, first, second), ["steps.undecided"], "{held}");
        }
    }
}

#[test]
fn a_unique_field_is_a_condition_of_one_collection_that_each_value_is_asked() {
    let row = "record row { key: int via unique, n: int }\n";
    let of = |text: &str| error_codes(&format!("{row}{text}"));
    let alike = "· x.key = y.key ⇒ x.n = y.n\n  rule r must then result\n";
    for held in ["set[row]", "list[row]"] {
        let within = format!("fn f(a: {held}) → bool = ∀ x ∈ a · ∀ y ∈ a {alike}");
        assert_eq!(of(&within), Vec::<String>::new(), "{held}");
        let across = format!("fn f(a: {held}, b: {held}) → bool = ∀ x ∈ a · ∀ y ∈ b {alike}");
        assert_eq!(of(&across), ["steps.breaks"], "{held}");
        let kept = format!("fn f(a: {held}) → {held} = (each x ∈ a where x.n > 0 · x)\n");
        assert_eq!(of(&kept), Vec::<String>::new(), "{held}");
        let join = if held == "set[row]" { "∪" } else { "++" };
        let joined = format!("fn f(a: {held}, b: {held}) → {held} = a {join} b\n");
        assert_eq!(of(&joined), ["types.refinement"], "{held}");
    }
    let twice = "fn f(a: row) → list[row] = [a, a]\n";
    assert_eq!(of(twice), ["types.refinement"]);
    let added = "enum state = idle | ended\nenum tick = add { r: row } | stop\n\
        record task { state: state }\nvar rows: set[row]\n\
        machine m over task.state on tick initial idle terminal ended otherwise stay\n  \
          idle on add { @r } → idle do put(r)\n  idle on stop → ended\n\
        effect put(r: row) writes rows\n  rule r_put must then rows' := ";
    let any = of(&format!("{added}rows ∪ {{ r }}\n"));
    assert!(any.contains(&"steps.breaks".to_owned()), "{any:?}");
    let new = "(match (∃ x ∈ rows · x.key = r.key) | true → rows | false → rows ∪ { r })";
    assert_eq!(of(&format!("{added}{new}\n")), Vec::<String>::new());
}

#[test]
fn a_provider_must_keep_a_place_where_its_op_contract_states_nothing() {
    let base = "interface Store\n\
        \x20 op touch(ready: bool, v: int) writes v\n\
        rule r_touch must when Store.touch ∧ ready then v' := 1\n\
        record box { n: int }\n\
        \x20 provides Store\n\
        \x20   op touch writes v\n";
    let bad = format!(
        "{base}      rule r_set must when ready then v' := 1\n\
         \x20     rule r_bad must when ¬ ready then v' := 2\n"
    );
    let found = error_codes(&bad);
    assert!(
        found.iter().any(|c| c == "steps.breaks"),
        "expected provider writing unstated place to break: {found:?}"
    );
    let good = format!("{base}      rule r_good must when ready then v' := 1\n");
    assert_eq!(error_codes(&good), Vec::<String>::new());

    // A provider whose op has only a `may` contract rule must also keep the place
    // in states where the `may` rule does not state it.
    let may_bad = "interface StoreMay\n\
        \x20 op touch(ready: bool, v: int) writes v\n\
        rule r_touch may when StoreMay.touch ∧ ready then v' := 1\n\
        record box { n: int }\n\
        \x20 provides StoreMay\n\
        \x20   op touch writes v\n\
        \x20     rule r_bad must when ¬ ready then v' := 2\n";
    let found_may = error_codes(may_bad);
    assert!(
        found_may.iter().any(|c| c == "steps.breaks"),
        "expected provider breaking may-only op contract stay: {found_may:?}"
    );
}

#[test]
fn a_caller_of_an_interface_op_takes_stay_where_contract_states_nothing() {
    let text = "enum phase = idle | done\n\
        enum ev = go\n\
        interface Store\n\
        \x20 op touch(ready: bool, v: int) writes v\n\
        rule r_touch must when Store.touch ∧ ready then v' := 1\n\
        var s: Store\n\
        var note: int\n\
        var ready: bool\n\
        var at: phase\n\
        machine m over at on ev initial idle terminal done\n\
        \x20 idle on go → done do s.touch(ready, note)\n\
        rule r_keep must then note ≠ 2\n";
    assert_eq!(error_codes(text), Vec::<String>::new());
}

#[test]
fn call_outcomes_with_any_may_and_served_op_refusal_settle_from_rules() {
    let set_any = "enum phase = idle | done\nenum ev = go\nvar at: phase\nvar note: int\n\
        effect put writes note\n  rule r_any must then note' :∈ int\n\
        machine m over at on ev initial idle terminal done\n  idle on go → done do put\n\
        rule r must then note ≠ 2\n";
    assert_eq!(error_codes(set_any), ["steps.breaks"]);

    let set_may = "enum phase = idle | done\nenum ev = go\nvar at: phase\nvar note: int\n\
        effect put writes note\n  rule r_must must then note' ≠ 3\n  rule r_may may then note' := 1\n\
        machine m over at on ev initial idle terminal done\n  idle on go → done do put\n\
        rule r must then note ≠ 2\n";
    assert_eq!(error_codes(set_may), ["steps.breaks"]);

    let served_refuse = "use std.observed\n\
        interface Api\n  op Put(int) → bool\n\
        component caller\n  via observed.outside\n\
        component srv\n  var note: int\n\
        \x20 rule r_put must when Api.Put ∧ input = 1 then note' := 1 ∧ answer := true\n\
        \x20 rule r_ref must when Api.Put ∧ input ≠ 1 then answer := false\n\
        flow caller → srv { Api.Put }\n\
        rule r must then srv.note ≠ 2\n";
    assert_eq!(error_codes(served_refuse), Vec::<String>::new());
}

#[test]
fn bare_calls_supply_arbitrary_arguments_for_omitted_parameters() {
    // Bare `do give` where `give(v: int)` writes `v` breaks `note ≠ 2` for `v = 2`,
    // and keeps `note > 0` when `v` has a refined parameter type `int where self > 0`.
    let breaks = "enum phase = idle | done\nenum ev = go\nvar at: phase\nvar note: int\n\
        effect give(v: int) writes note\n  rule r_set must then note' := v\n\
        machine m over at on ev initial idle terminal done\n  idle on go → done do give\n\
        rule r must then note ≠ 2\n";
    assert_eq!(error_codes(breaks), ["steps.breaks"]);

    let holds = "enum phase = idle | done\nenum ev = go\nvar at: phase\nvar note: int\n\
        type pos = int where self > 0\n\
        effect give(v: pos) writes note\n  rule r_set must then note' := v\n\
        machine m over at on ev initial idle terminal done\n  idle on go → done do give\n\
        rule r must then note > 0\n";
    assert_eq!(error_codes(holds), Vec::<String>::new());

    // Bare call named inside a rule of another effect also gets an arbitrary argument.
    let named_breaks = "enum phase = idle | done\nenum ev = go\nvar at: phase\nvar note: int\n\
        effect give(v: int) writes note\n  rule r_set must then note' := v\n\
        effect run writes note\n  rule r_run must then give\n\
        machine m over at on ev initial idle terminal done\n  idle on go → done do run\n\
        rule r must then note ≠ 2\n";
    assert_eq!(error_codes(named_breaks), ["steps.breaks"]);
}

#[test]
fn an_unread_rule_does_not_force_a_place_to_stay() {
    // A `may` rule whose named-call chain exceeds MAX_NAMED_DEPTH (8) cannot be
    // read all the way down, so `note` must not be forced to stay as it was.
    let text = "enum phase = idle | done\n\
        enum ev = go\n\
        var at: phase\n\
        var flag: bool\n\
        var note: int\n\
        effect e10 writes note\n  rule r10 must then note' := 2\n\
        effect e9 writes note\n  rule r9 must then e10\n\
        effect e8 writes note\n  rule r8 must then e9\n\
        effect e7 writes note\n  rule r7 must then e8\n\
        effect e6 writes note\n  rule r6 must then e7\n\
        effect e5 writes note\n  rule r5 must then e6\n\
        effect e4 writes note\n  rule r4 must then e5\n\
        effect e3 writes note\n  rule r3 must then e4\n\
        effect e2 writes note\n  rule r2 must then e3\n\
        effect e1 writes note\n  rule r1 must then e2\n\
        effect put writes note\n\
        \x20 rule r_must must when ¬ flag then note' := 1\n\
        \x20 rule r_may may when flag then e1\n\
        machine m over at on ev initial idle terminal done\n\
        \x20 idle on go → done do put\n\
        \x20 rule r must when go ∧ note ≠ 2 then note' ≠ 2\n";
    let results = found(text);
    assert!(
        results
            .iter()
            .any(|(code, node)| code.to_string() == "steps.breaks" && node == "r"),
        "expected unread deep may-call chain not to force note' = note: {results:?}"
    );
}

#[test]
fn reading_a_stream_op_input_or_answer_as_one_value_is_a_form_error() {
    let base = "use std.observed\n\
        component client\n  via observed.outside\n";
    let read_answer = format!(
        "{base}interface Svc\n  op Feed(int) → stream int\n\
         component server\n  rule r must when Svc.Feed then answer := input\n\
         flow client → server {{ Svc.Feed }}\n"
    );
    assert!(
        error_codes(&read_answer).contains(&"types.form".to_owned()),
        "{:?}",
        error_codes(&read_answer)
    );
    let read_unnamed_input = format!(
        "{base}interface Svc\n  op Send(stream int) → int\n\
         component server\n  rule r must when Svc.Send then answer := input\n\
         flow client → server {{ Svc.Send }}\n"
    );
    assert!(
        error_codes(&read_unnamed_input).contains(&"types.form".to_owned()),
        "{:?}",
        error_codes(&read_unnamed_input)
    );
    let read_named_input = format!(
        "{base}interface Svc\n  op Send(rows: stream int) → int\n\
         component server\n  rule r must when Svc.Send then answer := rows\n\
         flow client → server {{ Svc.Send }}\n"
    );
    assert!(
        error_codes(&read_named_input).contains(&"types.form".to_owned()),
        "{:?}",
        error_codes(&read_named_input)
    );
    let read_call_answer = format!(
        "{base}interface Svc\n  op Feed(int) → stream int\n\
         component caller\n  var n: int\n  \
           effect go writes n\n    rule r must then Svc.Feed(1) ∧ n' := Svc.Feed(1).answer\n\
         flow caller → client {{ Svc.Feed }}\n"
    );
    assert!(
        error_codes(&read_call_answer).contains(&"types.form".to_owned()),
        "{:?}",
        error_codes(&read_call_answer)
    );
    let unread_stream = format!(
        "{base}interface Svc\n  op Pipe(rows: stream int) → stream int\n\
         component server\n  var seen: int\n  \
           rule r must when Svc.Pipe then seen' := seen + 1\n\
         flow client → server {{ Svc.Pipe }}\n"
    );
    assert_eq!(error_codes(&unread_stream), Vec::<String>::new());
}

#[test]
fn a_step_calling_an_op_over_a_flow_assumes_the_servers_serving_rules() {
    let base = |val: &str, rule: &str| {
        format!(
            "enum phase = idle | busy\n\
             enum event = go\n\
             var p: int\n\
             record job {{ state: phase }}\n\
             interface Ops\n  \
               op Put(int) → bool\n\
             component worker\n  \
               var work: job\n  \
               machine turning over work.state on event initial idle\n    \
                 idle on go → busy do Ops.Put(1)\n\
             component server\n  \
               rule r_serve must when Ops.Put then p' := {val} ∧ answer := true\n\
             flow worker → server {{ Ops.Put }}\n\
             {rule}\n"
        )
    };
    let on_event = "rule r must when go then p' = 1";
    assert_eq!(error_codes(&base("1", on_event)), Vec::<String>::new());
    assert!(
        error_codes(&base("2", on_event)).contains(&"steps.breaks".to_owned()),
        "expected steps.breaks for p' := 2"
    );
    let changes = "rule r must when p' ≠ p then p' = 1";
    assert_eq!(error_codes(&base("1", changes)), Vec::<String>::new());
    let guarded = "rule r must when go ∧ p = 0 then p' ≠ 2";
    assert_eq!(error_codes(&base("1", guarded)), Vec::<String>::new());
    assert!(
        error_codes(&base("2", guarded)).contains(&"steps.breaks".to_owned()),
        "expected steps.breaks for guarded p' := 2"
    );
}

#[test]
fn a_flow_op_carried_to_two_servers_joins_their_writes_without_assuming_rules() {
    let text = "\
enum phase = idle | busy
enum event = go
var p: int
record job { state: phase }
interface Ops
  op Put(int) → bool
component worker
  var work: job
  machine turning over work.state on event initial idle
    idle on go → busy do Ops.Put(1)
component server_a
  rule r_first must when Ops.Put then p' := 1 ∧ answer := true
component server_b
  rule r_second must when Ops.Put then p' := 2 ∧ answer := true
flow worker → server_a { Ops.Put }
flow worker → server_b { Ops.Put }
rule r must when go then p' = p
";
    let codes = error_codes(text);
    assert!(
        codes.contains(&"steps.undecided".to_owned()),
        "two servers writing p must not let p' = p pass: {codes:?}"
    );
}

#[test]
fn a_flow_op_taken_by_two_machine_transitions_joins_writes_of_both() {
    let text = "\
enum phase = idle | busy
enum lamp = lit | dark
enum event = go
var p: int
var q: int
record job { state: phase }
record beacon { state: lamp }
interface Ops
  op Put(int) → bool
component worker
  var work: job
  machine turning over work.state on event initial idle
    idle on go → busy do Ops.Put(1)
component peer
  var front: beacon
  effect set_p writes p
    rule r_p must then p' := 1
  effect set_q writes q
    rule r_q must then q' := 1
  machine serving over front.state initial lit
    lit on Ops.Put → dark do set_p gives true
    dark on Ops.Put → lit do set_q gives true
flow worker → peer { Ops.Put }
rule r must when go then q' = q
";
    let codes = error_codes(text);
    assert!(
        codes.contains(&"steps.undecided".to_owned()),
        "second transition writing q must not let q' = q pass: {codes:?}"
    );
}

#[test]
fn a_call_over_a_flow_keeps_a_place_only_where_its_server_leaves_it() {
    let text = |server: &str| {
        format!(
            "enum phase = idle | busy\n\
             enum lamp = lit | dark\n\
             enum event = go\n\
             var p: int\n\
             record job {{ state: phase }}\n\
             record beacon {{ state: lamp }}\n\
             interface Ops\n  \
               op Put(int) → bool\n\
             component worker\n  \
               var work: job\n  \
               machine turning over work.state on event initial idle\n    \
                 idle on go → busy do Ops.Put(1)\n\
             component server\n{server}\
             flow worker → server {{ Ops.Put }}\n\
             rule r must when go ∧ p = 7 then p' = 7\n"
        )
    };
    let rule = "rule r_serve must when Ops.Put then (input > 1 ⇒ p' := 1) ∧ answer := true\n";
    assert_eq!(
        error_codes(&text(&format!("  {rule}"))),
        Vec::<String>::new()
    );
    // A rule that may state it, and a call that the serving step makes, leave it open.
    let may = format!("  {rule}  rule r_may may when Ops.Put then p' := 2\n");
    let does = format!(
        "  var front: beacon\n  effect touch writes p\n  \
         machine serving over front.state initial lit\n    \
           lit on Ops.Put → dark do touch\n    \
           dark on Ops.Put → lit\n    {rule}"
    );
    for open in [may, does] {
        let codes = error_codes(&text(&open));
        assert!(codes.contains(&"steps.undecided".to_owned()), "{codes:?}");
    }
}

#[test]
fn a_write_refinement_is_checked_in_its_step_with_call_results_and_arguments() {
    let from_result = |val: &str| {
        format!(
            "enum phase = idle | busy\n\
             enum event = go\n\
             type few = int where self ≠ 2\n\
             var p: few\n\
             record job {{ state: phase }}\n\
             component worker\n  \
               var work: job\n  \
               effect pick → int\n    \
                 rule r_pick must then result := {val}\n  \
               effect put writes p do pick()\n    \
                 rule r_set must then p' := pick().result\n  \
               machine turning over work.state on event initial idle\n    \
                 idle on go → busy do put\n"
        )
    };
    assert_eq!(error_codes(&from_result("1")), Vec::<String>::new());
    assert_eq!(error_codes(&from_result("2")), ["steps.breaks"]);

    let via_param = |when_true: &str| {
        format!(
            "enum phase = idle | busy\n\
             enum event = go\n\
             type few = int where self ≠ 2\n\
             var p: few\n\
             record job {{ state: phase }}\n\
             component worker\n  \
               var work: job\n  \
               var flag: bool\n  \
               effect pick → int writes flag\n    \
                 rule r_flip must then flag' := (¬flag)\n    \
                 rule r_res must then result := (match flag | true → {when_true} | false → 1)\n  \
               effect put_v(v: int) writes p\n    \
                 rule r_set must then p' := v\n  \
               machine turning over work.state on event initial idle\n    \
                 idle on go → busy do pick, pick, put_v(pick().result)\n"
        )
    };
    assert_eq!(error_codes(&via_param("1")), Vec::<String>::new());
    assert_eq!(error_codes(&via_param("2")), ["steps.breaks"]);
}
