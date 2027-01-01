//! Coverage for C6 and C6b paths: misnamed states, three-valued joins, lazy
//! match arms, goal order, doer-ruled op definitions, doer-ordered frame and
//! primed-place checks, and clean `breaks_kept` / `Disjoint` decisions.

use super::{Decision, Design, Goal, Outcome, decided_of, find};
use crate::codes::{OpenCode, ShapesCode, StepsCode};
use fair_base::Plainly;
use fair_prove::{Disjoint, ForInputs};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::StepRef;
use fair_types::codes::TypesCode;

#[test]
fn misnamed_states_report_shape_and_drop_from_overlaps() {
    let overlap_text = "\
enum state = idle | busy | outside
  subset active = idle | busy
enum event = go | stop
record task { state: state.active, n: int }
machine m over task.state on event initial idle terminal outside otherwise stay
  outside on go when n > 0 → busy
  outside on go when n > 5 → idle
  idle on go → busy
  idle on stop → outside
";
    let design = Design::load(overlap_text);
    let model = find::<kind::Machine>(design.modelled(), "m")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let machine_misnamed: Vec<_> = model.misnamed().map(|v| v.name().as_str()).collect();
    assert_eq!(machine_misnamed, ["outside"]);
    let step_misnamed: Vec<_> = model
        .steps()
        .filter(StepRef::is_case)
        .flat_map(|step| step.misnamed().map(|v| v.name().as_str()))
        .collect();
    assert_eq!(step_misnamed, ["outside", "outside", "outside"]);
    assert_eq!(
        model.overlaps().count(),
        0,
        "misnamed state is dropped from overlaps"
    );

    let checked = design.checked();
    let codes: Vec<String> = checked
        .findings()
        .map(|shown| shown.code().to_string())
        .collect();
    let shape_count = checked
        .findings()
        .filter(|shown| shown.code() == MachinesCode::Shape.declared())
        .count();
    assert_eq!(shape_count, 4, "1 on machine + 3 on transitions: {codes:?}");
    assert!(
        !checked
            .findings()
            .any(|shown| shown.code() == MachinesCode::Overlap.declared()),
        "misnamed pair raises no overlap: {codes:?}"
    );
    assert!(
        !codes.iter().any(|code| code == "checker.fault"),
        "no checker fault: {codes:?}"
    );
}

#[test]
fn misnamed_states_drop_from_otherwise_and_cross_machine_steps() {
    // 1. Misnamed state dropped from `otherwise` ("no case takes this event"):
    // `outside on stop → busy` is ignored when `otherwise stay` checks `stop`.
    let otherwise_text = "\
enum status = idle | busy | outside
  subset active = idle | busy
enum event = go | stop
record task { state: status.active }
machine m over task.state on event initial idle terminal busy otherwise stay
  idle on go → busy
  outside on stop → busy
rule r_stop_stays for m must when stop then state' = state
";
    let design = Design::load(otherwise_text);
    let checked = design.checked();
    let codes: Vec<String> = checked
        .findings()
        .map(|shown| shown.code().to_string())
        .collect();
    assert!(
        !codes.iter().any(|code| code == "parse.syntax"),
        "otherwise design parses cleanly: {codes:?}"
    );
    assert!(
        checked
            .findings()
            .any(|shown| shown.code() == MachinesCode::Shape.declared()),
        "misnamed state reports shape: {codes:?}"
    );
    assert!(
        !checked
            .findings()
            .any(|shown| shown.code() == StepsCode::Breaks.declared()),
        "otherwise stay keeps state' = state on stop: {codes:?}"
    );
    assert!(
        !codes.iter().any(|code| code == "checker.fault"),
        "no checker fault: {codes:?}"
    );

    // 2. Misnamed state dropped from cross-machine `step_of`:
    // `inner` has `outside on tick → idle`, which `stepped` drops cleanly.
    let cross_text = "\
enum status = idle | busy | outside
  subset active = idle | busy
enum inner_ev = tick
record inner_task { state: status.active }
machine inner over inner_task.state on inner_ev initial idle terminal busy
  idle on tick → busy
  outside on tick → idle
effect advance(x: inner_task) writes x
  via step_of { machine = inner, on = inner_ev.tick }
enum outer_state = ready | done
enum outer_ev = run
record outer_task { state: outer_state, sub: inner_task }
machine outer over outer_task.state on outer_ev initial ready terminal done
  ready on run → done do advance(sub)
rule r_outer_advances for outer must when run ∧ sub.state = status.idle then sub.state' = status.busy
";
    let design = Design::load(cross_text);
    let checked = design.checked();
    let codes: Vec<String> = checked
        .findings()
        .map(|shown| shown.code().to_string())
        .collect();
    assert!(
        !codes.iter().any(|code| code == "parse.syntax"),
        "cross-machine design parses cleanly: {codes:?}"
    );
    assert!(
        checked
            .findings()
            .any(|shown| shown.code() == MachinesCode::Shape.declared()),
        "inner misnamed state reports shape: {codes:?}"
    );
    assert!(
        !checked
            .findings()
            .any(|shown| shown.code() == StepsCode::Breaks.declared()),
        "cross-machine step advances idle to busy cleanly: {codes:?}"
    );
    assert!(
        !codes.iter().any(|code| code == "checker.fault"),
        "no checker fault: {codes:?}"
    );
}

/// Each finding on `text` as `(code, declaration name on its line)`.
fn found_at(text: &str) -> Vec<(&'static fair_base::DeclaredCode, String)> {
    let source = format!("# fair\n{text}");
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .map(|shown| {
            let start = usize::try_from(shown.span().start()).expect("a small file");
            let line = source[..start].rfind('\n').map_or(0, |end| end + 1);
            let node = source[line..].split(' ').nth(1).expect("a named node");
            (shown.code(), node.to_owned())
        })
        .collect()
}

#[test]
fn join_with_failing_side_fails_when_unsettled_and_settles_when_other_side_decides() {
    let text = "\
const zero: int = 0
rule r_left_fail_unsettled must then (6 / zero > 0) ∧ true
rule r_right_fail_unsettled must then true ∧ (6 / zero > 0)
rule r_or_fail_unsettled must then (6 / zero > 0) ∨ false
rule r_left_fail_right_settles must then (6 / zero > 0) ∨ true
rule r_left_settles_right_fail must then false ∧ (6 / zero > 0)
";
    let found: Vec<_> = found_at(text)
        .into_iter()
        .filter(|(code, _)| *code != ShapesCode::Tautology.declared())
        .collect();
    let undecided = StepsCode::Undecided.declared();
    let breaks = StepsCode::Breaks.declared();
    assert_eq!(
        found,
        vec![
            (breaks, "r_left_settles_right_fail".to_owned()),
            (undecided, "r_left_fail_unsettled".to_owned()),
            (undecided, "r_right_fail_unsettled".to_owned()),
            (undecided, "r_or_fail_unsettled".to_owned()),
        ]
    );
}

#[test]
fn a_later_arm_that_errs_is_unread_after_a_known_true_arm() {
    let text = "\
const zero: int = 0
fn pick(x: int) → ratio = match x | 1 → 10 | _ → 6 / zero
rule r_first_arm must then pick(1) = 10
rule r_second_arm must then pick(2) = 10
";
    let found: Vec<_> = found_at(text)
        .into_iter()
        .filter(|(code, _)| *code != ShapesCode::LiteralRule.declared())
        .collect();
    let undecided = StepsCode::Undecided.declared();
    assert_eq!(found, vec![(undecided, "r_second_arm".to_owned())]);
}

#[test]
fn function_goals_are_asked_laws_first_then_function_rules_then_op_definitions() {
    let text = "\
fn f(x: int) → int = x + 1
  rule r_fn must then result > x
fn l_law(x: int) = x = x
  via law
interface Q
  op Get() → int
rule r_op must when Q.Get then answer > 0
record box { n: int }
  provides Q
    op Get = 1
";
    let design = Design::load(text);
    let checked = design.checked();
    let model = design.modelled();

    let law_goal = Goal::from(ForInputs::of_law(find::<kind::Fn>(model, "l_law")));
    let rule_goal = Goal::from(ForInputs::from(
        find::<kind::Rule>(model, "r_fn")
            .for_inputs()
            .expect("rule under function"),
    ));
    let answer = model
        .declared_by_design::<kind::Answer>()
        .next()
        .expect("one answer in design");
    let def_goal = Goal::from(ForInputs::from(
        answer.promises().next().expect("op promise on definition"),
    ));

    let asked: Vec<_> = checked
        .ledger
        .rows()
        .iter()
        .filter_map(|row| match row.outcome() {
            Outcome::Asked { decided, .. } => {
                let goal = decided.goal();
                if *goal == law_goal {
                    Some("law")
                } else if *goal == rule_goal {
                    Some("rule")
                } else if *goal == def_goal {
                    Some("def")
                } else {
                    None
                }
            }
            Outcome::Held { .. } | Outcome::NotAsked(_) => None,
        })
        .collect();
    assert_eq!(asked, ["law", "rule", "def"]);
}

#[test]
fn ask_definition_asks_a_definition_that_has_only_a_doers_rules() {
    let text = "\
interface Counter
  op Bump(int) → int writes this
rule r_pos must when Counter.Bump then answer > 0
record good { n: int }
  provides Counter
    op Bump
      rule r_good must then answer := 1
record bad { n: int }
  provides Counter
    op Bump
      rule r_bad must then answer := -1
record quiet { n: int }
  provides Counter
    op Bump
";
    let design = Design::load(text);
    let checked = design.checked();
    let model = design.modelled();

    let answers: Vec<_> = model.declared_by_design::<kind::Answer>().collect();
    let [good_answer, bad_answer, quiet_answer] = answers.as_slice() else {
        panic!("expected three answers, got {}", answers.len());
    };

    for answer in [*good_answer, *bad_answer] {
        assert!(
            Declared::<kind::CallableDecl>::from(answer)
                .view()
                .is_none(),
            "{} has no value body",
            answer.path()
        );
        assert!(
            Declared::<kind::DoerDecl>::from(answer).view().is_none(),
            "{} has no frame",
            answer.path()
        );
        assert!(
            Declared::<kind::RoutineDecl>::from(answer).ruled(),
            "{} is ruled through its doer rule",
            answer.path()
        );
        assert_eq!(
            Declared::<kind::DoerDecl>::from(answer).rules().count(),
            1,
            "{} has one doer rule",
            answer.path()
        );
    }

    let good_promise = good_answer
        .promises()
        .next()
        .expect("good Bump promises r_pos");
    let good_decided = decided_of(&checked.ledger, &Goal::from(ForInputs::from(good_promise)));
    assert_eq!(
        good_decided.len(),
        1,
        "ask_definition asks r_pos on good's doer-ruled definition"
    );

    let bad_promise = bad_answer
        .promises()
        .next()
        .expect("bad Bump promises r_pos");
    let bad_decided = decided_of(&checked.ledger, &Goal::from(ForInputs::from(bad_promise)));
    assert_eq!(
        bad_decided.len(),
        1,
        "ask_definition asks r_pos on bad's doer-ruled definition"
    );

    let quiet_promise = quiet_answer
        .promises()
        .next()
        .expect("quiet Bump has op promise");
    assert!(
        decided_of(&checked.ledger, &Goal::from(ForInputs::from(quiet_promise))).is_empty(),
        "silent definition is skipped by ask_definition"
    );

    let codes: Vec<_> = checked.findings().map(|shown| shown.code()).collect();
    assert!(codes.contains(&OpenCode::Silent.declared()), "{codes:?}");
}

#[test]
fn frames_and_primed_places_checks_emit_findings_ordered_by_doer() {
    let text = "\
var a_var: int
var b_var: int
effect touch_a writes a_var
effect touch_b writes b_var
effect first_doer do touch_a
  rule r_first_prime must then b_var' := b_var + 1
effect second_doer do touch_b
  rule r_second_prime must then a_var' := a_var + 1
";
    let design = Design::load(text);
    let checked = design.checked();
    let writes_msgs: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == TypesCode::Writes.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    // `frames` runs before `primed_places`, and each iterates doers in declared order.
    assert_eq!(
        writes_msgs.len(),
        4,
        "frame + primed findings: {writes_msgs:?}"
    );
    assert!(writes_msgs[0].contains("a.touch_a"), "{writes_msgs:?}");
    assert!(writes_msgs[1].contains("a.touch_b"), "{writes_msgs:?}");
    assert!(writes_msgs[2].contains("a.b_var"), "{writes_msgs:?}");
    assert!(writes_msgs[3].contains("a.a_var"), "{writes_msgs:?}");
}

#[test]
fn breaks_kept_and_disjoint_do_not_fire_removed_defensive_faults() {
    let text = "\
enum status = idle | busy | outside
  subset active = idle | busy
enum event = go | stop
record task { state: status.active, n: int }
machine m1 over task.state on event initial idle terminal busy otherwise stay
  idle on go when n > 0 → busy
  idle on go when n ≤ 0 → stay
  outside on go when n > 0 → busy
  outside on go when n > 5 → idle
rule r_held for m1 must then state = status.idle
record other { state: status.active, k: int }
machine m2 over other.state on event initial idle terminal busy otherwise stay
  idle on go → busy
rule r_other for m2 must then k ≥ 0
";
    let design = Design::load(text);
    let checked = design.checked();
    let model = design.modelled();

    let m1 = find::<kind::Machine>(model, "m1")
        .model()
        .expect("m1 is modelled")
        .expect("m1 has a model");
    let overlaps: Vec<_> = m1.overlaps().collect();
    assert_eq!(
        overlaps.len(),
        1,
        "only the valid idle pair produces an overlap"
    );
    let disjoint = decided_of(
        &checked.ledger,
        &Goal::from(Disjoint {
            overlap: overlaps[0],
        }),
    );
    let [disjoint] = disjoint.as_slice() else {
        panic!("one Disjoint decision, got {disjoint:?}");
    };
    assert_eq!(disjoint.decision(), Decision::Holds);

    let found: Vec<_> = checked
        .findings()
        .map(|shown| (shown.code(), Plainly(&shown.message()).to_string()))
        .collect();
    assert!(
        !found
            .iter()
            .any(|(code, _)| code.to_string() == "checker.fault"),
        "no checker fault fires: {found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(code, msg)| *code == StepsCode::Breaks.declared() && msg.contains("r_held")),
        "m1 breaks its held rule r_held cleanly: {found:?}"
    );
    assert!(
        !found.iter().any(|(_, msg)| msg.contains("r_other")),
        "m2's rule r_other is not broken or faulted: {found:?}"
    );
}

#[test]
fn callee_writing_above_doer_frame_errors_while_below_is_clean() {
    let text = "\
record box { n: int, m: int } where n + m ≥ 0
var d: box
effect whole writes d
effect part writes d.n
effect caller_above writes d.n do whole
effect caller_below writes d do part
effect rule_above writes d.n
  rule r_above must then d' := d
effect rule_below writes d
  rule r_below must then d.n' := d.n + 1
";
    let design = Design::load(text);
    let checked = design.checked();
    let writes_msgs: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == TypesCode::Writes.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        writes_msgs.len(),
        2,
        "expected one unframed call above frame and one prime above frame: {writes_msgs:?}"
    );
    assert!(
        writes_msgs[0].contains("a.whole") && writes_msgs[0].contains("`a.d`"),
        "expected caller_above -> whole writing d: {writes_msgs:?}"
    );
    assert!(
        writes_msgs[1].contains("`a.d`"),
        "expected rule_above priming d: {writes_msgs:?}"
    );
}

#[test]
fn exists_over_int_range_frames_check_and_prover_agree() {
    let text = "\
enum state = idle | busy
enum event = go
record task { state: state, n: int }
machine m over task.state on event initial idle
  idle on go → busy do caller_range
  busy on go → stay
effect bump(k: int) writes n
  rule r_bump must then k > 5 ∧ n' := n + k
effect caller_range
  rule r_some must then ∃ k ∈ 1..3 · bump(k)
effect caller_wide
  rule r_wide must then ∃ k ∈ 1..100 · bump(k)
";
    let design = Design::load(text);
    let checked = design.checked();
    let findings: Vec<_> = checked
        .findings()
        .map(|shown| (shown.code(), Plainly(&shown.message()).to_string()))
        .collect();
    let writes: Vec<_> = findings
        .iter()
        .filter(|(code, _)| *code == TypesCode::Writes.declared())
        .collect();
    assert_eq!(
        writes.len(),
        1,
        "only the bounded 1..3 range makes bump and triggers types.writes: {findings:?}"
    );
    assert!(
        writes[0].1.contains("a.bump"),
        "frames check flags bump inside ∃ over 1..3: {writes:?}"
    );
    assert!(
        findings
            .iter()
            .any(|(code, _)| *code == StepsCode::Breaks.declared()),
        "prover agrees and makes bump inside ∃ over 1..3, breaking the step: {findings:?}"
    );
}

#[test]
fn destructured_pattern_payloads_passed_to_callees_do_not_fault() {
    let text = "\
enum Step = same | canonical { resolved: text } | io { kind: text }
fn wrap(v: text) → text = v
fn resolve(fallback: text, step: Step) → text
  | @fb, Step.same → fb
  | _, Step.canonical { resolved = @r } → wrap(r)
  | _, Step.io { kind = @k } → wrap(k)
fn is_io_ok(s: Step) → bool = s is Step.io { kind = @k } ∧ wrap(k) = \"ok\"
fn unwrap_opt(x: text?, fb: text) → text
  | none, @f → f
  | @v, _ when v ≠ none → wrap(v)
  | _, @f → f
fn head_or(xs: list[text], fb: text) → text
  | [], @f → f
  | [@h, ...@rest], _ → wrap(h)
rule r_same_known must then ∀ p ∈ text · resolve(p, Step.same) = p
rule r_canon_known must then ∀ p ∈ text · ∀ r ∈ text · resolve(p, Step.canonical { resolved = r }) = r
rule r_all_steps must then (
  ∀ s ∈ Step
  · ∀ p ∈ text
    · match s
      | Step.same → resolve(p, s) = p
      | Step.canonical { resolved = @r } → resolve(p, s) = r
      | Step.io { kind = @k } → resolve(p, s) = k
)
rule r_io_guard must then ∀ s ∈ Step · is_io_ok(s) ⇒ s is Step.io { etc }
rule r_opt_none must then ∀ f ∈ text · unwrap_opt(none, f) = f
rule r_opt_some must then ∀ v ∈ text · ∀ f ∈ text · unwrap_opt(v, f) = v
rule r_list_empty must then ∀ f ∈ text · head_or([], f) = f
rule r_list_head must then ∀ f ∈ text · head_or([\"a\"], f) = \"a\"
";
    let found = found_at(text);
    assert!(
        found.is_empty(),
        "expected all destructured payload rules to hold with zero checker.fault, got: {found:?}"
    );
}

#[test]
fn multi_parameter_ops_work_across_provisions_rules_writes_and_machines() {
    let text = "\
use std.observed
record Claim { marked: bool }

interface Scorer
  op score(base: int, bonus: int) → int
  op double(n: int) → int
  op inc(int) → int
  op zero() → int
rule r_score_sum must when Scorer.score then answer := base + bonus
rule r_double_val must when Scorer.double then answer := n + n
rule r_inc_val must when Scorer.inc then answer := input + 1
rule r_zero_val must when Scorer.zero then answer := 0

record Calc { offset: int }
  provides Scorer
    op score = base + bonus
    op double = n + n
    op inc = input + 1
    op zero = 0

record CaseCalc { tag: int }
  provides Scorer
    op score
      | @b, @k → b + k
    op double
      | @n → n + n
    op inc
      | @x → x + 1
    op zero = 0

fn via_calc(c: Calc, a: int, b: int) → int = c.score(a, b)
  rule r_via_calc must then result = a + b
fn via_case_calc(c: CaseCalc, a: int, b: int) → int = c.score(a, b)
  rule r_via_case must then result = a + b
fn via_iface(s: Scorer, a: int, b: int) → int = s.score(a, b)
  rule r_via_iface must then result = a + b
fn via_double(s: Scorer, n: int) → int = s.double(n)
  rule r_via_double must then result = n + n
fn via_inc(s: Scorer, n: int) → int = s.inc(n)
  rule r_via_inc must then result = n + 1

rule r_op_node_inputs must then (
  ∀ o ∈ ops_of(Scorer)
  · (o = Scorer.score ⇒ o.input = none ∧ length(o.inputs) = 2)
    ∧ (o = Scorer.inc ⇒ o.input ≠ none ∧ length(o.inputs) = 1)
    ∧ (o = Scorer.zero ⇒ o.input = none ∧ length(o.inputs) = 0)
)

interface Claims
  op mark(claim: Claim, restarting: bool) → bool writes claim.marked

record Store { label: text }
  provides Claims
    op mark reads this, claim writes claim.marked
      rule r_store_mark must then claim.marked' := true ∧ (restarting ⇒ answer := true)

var current_claim: Claim
var current_store: Store
effect mark_restarting writes current_claim.marked do current_store.mark(current_claim, true)
  rule r_mr must then current_claim.marked' := true

enum State = idle | active | queued
enum Ev = tick

interface Jobs
  op submit(id: int, urgent: bool) → bool

component client
  via observed.outside
component worker
  var state: State
  machine m of worker over state on Ev initial idle
    idle on Jobs.submit
      | urgent → active do mark_restarting gives true
      | else → queued gives false
    idle on tick → stay
    active on tick → idle
    active on Jobs.submit → stay gives false
    queued on tick → idle
    queued on Jobs.submit → stay gives false
  rule r_urgent_active for m must when Jobs.submit ∧ urgent ∧ state = idle then state' := active ∧ current_claim.marked' := true
  rule r_normal_queued for m must when Jobs.submit ∧ ¬urgent ∧ state = idle then state' := queued

flow client → worker { Jobs.submit, Ev.tick }
";
    let design = Design::load(text);
    let checked = design.checked();
    let findings: Vec<_> = checked
        .findings()
        .map(|shown| (shown.code(), Plainly(&shown.message()).to_string()))
        .collect();
    assert!(
        findings.is_empty(),
        "expected multi-parameter ops to prove cleanly across provisions, rules, writes, and machines, got: {findings:?}"
    );
}

#[test]
fn multi_parameter_op_validation_rejects_unnamed_duplicates_and_bad_arity() {
    let text = "\
interface Bad
  op unnamed(int, bool) → int
  op dup(x: int, x: bool) → int
  op reserved(this: int) → int
  op ok(a: int, b: bool) → int
fn call_wrong(b: Bad) → int = b.ok(1)
";
    let design = Design::load(text);
    let checked = design.checked();
    let findings: Vec<_> = checked
        .findings()
        .map(|shown| (shown.code(), Plainly(&shown.message()).to_string()))
        .collect();
    assert!(
        findings
            .iter()
            .any(|(c, m)| *c == TypesCode::Form.declared() && m.contains("more than one value")),
        "expected unnamed multi-param error, got: {findings:?}"
    );
    assert!(
        findings.iter().any(|(c, m)| *c == TypesCode::Form.declared() && m.contains("already has a parameter")),
        "expected duplicate param error, got: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|(c, m)| *c == TypesCode::Form.declared() && m.contains("`this` is the word for")),
        "expected reserved name error, got: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|(c, m)| *c == TypesCode::Arity.declared() && m.contains("2 values")),
        "expected 2-value arity error, got: {findings:?}"
    );
}

#[test]
fn empty_interface_reports_open_silent() {
    let text = "\
interface Hollow
interface HasOp
  op ping() → bool
interface IncludesOp
  ...HasOp
interface Round
  ...Back
interface Back
  ...Round
";
    let design = Design::load(text);
    let checked = design.checked();
    let silent: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == OpenCode::Silent.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        silent.len(),
        1,
        "expected only Hollow to be silent: {silent:?}"
    );
    assert!(
        silent[0].contains("Hollow") && silent[0].contains("declares no ops"),
        "unexpected silent finding: {silent:?}"
    );
}

#[test]
fn unconstrained_free_fn_reports_open_silent() {
    let text = "\
use std.observed { observed }
fn hollow(x: int) → int ∈ int
fn constrained(x: int) → int ∈ int where self > x
fn refined(x: int) → (int where self > 0) ∈ (int where self > 0)
fn world_obs(x: int) → int ∈ int
  via observed { by = filesystem }
";
    let design = Design::load(text);
    let checked = design.checked();
    let silent: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == OpenCode::Silent.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        silent.len(),
        1,
        "expected only hollow to be silent: {silent:?}"
    );
    assert!(
        silent[0].contains("hollow"),
        "unexpected silent finding: {silent:?}"
    );
}

#[test]
fn tautology_rules_and_reflexive_eq_are_flagged_and_do_not_silence_effects() {
    let text = "\
effect hollow_eff
  rule r_triv must then true
fn dummy_anchor(x: int) → bool = x = x
fn real_cmp(x: int, y: int) → bool = x = y
";
    let design = Design::load(text);
    let checked = design.checked();
    let silent: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == OpenCode::Silent.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        silent.len(),
        1,
        "tautology rule must not silence hollow_eff: {silent:?}"
    );
    assert!(silent[0].contains("hollow_eff"), "{silent:?}");

    let tautologies: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == ShapesCode::Tautology.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        tautologies.len(),
        2,
        "expected r_triv and dummy_anchor tautologies: {tautologies:?}"
    );
    assert!(
        tautologies.iter().any(|m| m.contains("r_triv")),
        "{tautologies:?}"
    );
    assert!(
        tautologies.iter().any(|m| m.contains("dummy_anchor")),
        "{tautologies:?}"
    );
}

#[test]
fn internal_open_record_reports_shapes_open_record() {
    let text = "\
use std.wire { wire }
record InternalOpen { x: int, etc }
record EmptyOpen { etc }
record WireOpen { x: int, etc }
  via wire { case = camel }
record Closed { x: int }
";
    let design = Design::load(text);
    let checked = design.checked();
    let open: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == ShapesCode::OpenRecord.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        open.len(),
        2,
        "expected only InternalOpen and EmptyOpen: {open:?}"
    );
    assert!(open.iter().any(|m| m.contains("InternalOpen")), "{open:?}");
    assert!(open.iter().any(|m| m.contains("EmptyOpen")), "{open:?}");
}

#[test]
fn unused_hole_reports_shapes_unused_hole() {
    let text = "\
enum st = open | parked | shut
enum ev = park
record door { state: st }
const h_unused: bool = ? ∈ { true, false } interim false
const h_taut: bool = ? ∈ { true, false } interim false
const h_used: bool = ? ∈ { true, false } interim true
const h_target: st = ? ∈ { open, parked } interim open
const h_pat: st = ? ∈ { open, parked } interim open
fn anchor_only(ok: bool) → bool = ok ∧ h_taut = h_taut
fn real_user(ok: bool) → bool = ok ∧ h_used
fn pat_user(s: st) → int
  | h_pat → 1
  | _ → 2
machine m over door.state on ev initial open
  open on park → h_target
  parked, shut on park → stay
";
    let design = Design::load(text);
    let checked = design.checked();
    let unused: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == ShapesCode::UnusedHole.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        unused.len(),
        2,
        "expected only h_unused and h_taut to be flagged: {unused:?}"
    );
    assert!(unused.iter().any(|m| m.contains("h_unused")), "{unused:?}");
    assert!(unused.iter().any(|m| m.contains("h_taut")), "{unused:?}");
}

#[test]
fn degenerate_fn_reports_shapes_degenerate_fn() {
    let text = "\
fn const_true(x: bool) → bool = true
fn const_false → bool = false
fn ident(x: bool) → bool = x
fn neg(x: bool) → bool = ¬ x
fn ignores_second(a: bool, b: bool) → bool = a
fn real_decision(a: bool, b: bool) → bool = a ∧ ¬ b
fn real_match(a: bool, b: bool) → int
  | true, _ → 1
  | false, true → 2
  | false, false → 3
";
    let design = Design::load(text);
    let checked = design.checked();
    let degen: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == ShapesCode::DegenerateFn.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        degen.len(),
        5,
        "expected exactly the 5 degenerate wrappers: {degen:?}"
    );
    for expected in [
        "const_true",
        "const_false",
        "ident",
        "neg",
        "ignores_second",
    ] {
        assert!(
            degen.iter().any(|m| m.contains(expected)),
            "missing {expected} in {degen:?}"
        );
    }
}

#[test]
fn prose_comments_outside_header_report_shapes_prose_comment_error() {
    let text = "\
# leading spec prose
const tag: text = \"# not a comment\"
fn real_cmp(x: int, y: int) → bool = x = y # trailing prose
";
    let design = Design::load(text);
    let checked = design.checked();
    let comments: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == ShapesCode::ProseComment.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        comments.len(),
        2,
        "expected exactly 2 prose_comment errors (not the string literal or header): {comments:?}"
    );
}

#[test]
fn unstated_writes_report_open_silent_once_at_owner() {
    let text = "\
use std.observed { observed }
var a: int
var b: int
effect empty_eff
effect partial writes a, b
  rule r_a must then a' := a + 1
effect leaf_open writes b
effect calls_open writes a, b do leaf_open
  rule r_a must then a' := a + 1
interface Boxed
  op Put(int) writes this
record holder { x: int, y: int }
  provides Boxed
    op Put writes x, y
      rule r_x must then x' := input
record ext_holder { x: int }
  provides Boxed
    op Put writes x
      via observed { by = system }
";
    let design = Design::load(text);
    let checked = design.checked();
    let silent: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == OpenCode::Silent.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        silent.len(),
        4,
        "expected empty_eff, partial(b), leaf_open(b), holder.Put(y): {silent:#?}"
    );
    assert!(silent.iter().any(|m| m.contains("empty_eff")));
    assert!(
        silent
            .iter()
            .any(|m| m.contains("partial") && m.contains("`a.b`"))
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("leaf_open") && m.contains("`a.b`"))
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("holder") && m.contains("`a.holder.y`"))
    );
    assert!(
        !silent.iter().any(|m| m.contains("calls_open")),
        "callee write must not be re-asked at caller: {silent:#?}"
    );
    assert!(
        !silent.iter().any(|m| m.contains("ext_holder")),
        "observed provider definition must not be asked: {silent:#?}"
    );
}

#[test]
fn ungiven_op_result_arms_report_open_silent_only_when_servers_state_answers() {
    let text = "\
use std.observed
interface Svc
  op Missing(int) → bool | refused
  op Covered(int) → bool | refused
  op MatchBoth(int) → bool | refused
  op OpenFn(int) → bool | refused
  op AnySum(int) → bool | refused
  op Unserved(int) → bool | refused
  op External(int) → bool | refused
  op MixedExternal(int) → bool | refused
  op MachineBoth(int) → bool | refused
  op MachineOnlyBool(int) → bool | refused
  op SilentTransition(int) → bool
  op SilentRule(int) → int
fn decide(x: int) → bool | refused
  via observed.observed { by = observed.by.system }
enum st = idle | busy
record r { s: st }
component client
  via observed.outside
component ext
  via observed.outside
component rule_server
  var seen: int
  rule r_missing must when Svc.Missing then answer := (input > 0)
  rule r_mixed must when Svc.MixedExternal then answer := true
  rule r_cov_ok must when Svc.Covered ∧ input > 0 then answer := true
  rule r_cov_bad must when Svc.Covered ∧ input ≤ 0 then answer := refused
  rule r_match must when Svc.MatchBoth then answer := (match input > 0 | true → true | false → refused)
  rule r_open must when Svc.OpenFn then answer := decide(input)
  rule r_any must when Svc.AnySum then answer :∈ bool | refused
  rule r_silent must when Svc.SilentRule then seen' := input
component mach_server
  var m_state: r
  var m2_state: r
  var m3_state: r
  machine m1 over m_state.s initial idle otherwise refuse
    idle on Svc.MachineBoth → busy gives true
  machine m2 over m2_state.s initial idle
    idle on Svc.MachineOnlyBool → busy gives true
    busy on Svc.MachineOnlyBool → idle gives false
  machine m3 over m3_state.s initial idle terminal busy
    idle on Svc.SilentTransition → busy
flow client → rule_server {
  Svc.Missing, Svc.MixedExternal, Svc.Covered, Svc.MatchBoth, Svc.OpenFn, Svc.AnySum, Svc.SilentRule
}
flow client → mach_server { Svc.MachineBoth, Svc.MachineOnlyBool, Svc.SilentTransition }
flow client → ext { Svc.External, Svc.MixedExternal }
";
    let design = Design::load(text);
    let checked = design.checked();
    let silent: Vec<_> = checked
        .findings()
        .filter(|shown| shown.code() == OpenCode::Silent.declared())
        .map(|shown| Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        silent.len(),
        4,
        "expected Svc.Missing(refused), Svc.MachineOnlyBool(refused), Svc.SilentTransition, and Svc.SilentRule: {silent:#?}"
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("Svc.Missing") && m.contains("refused"))
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("Svc.MachineOnlyBool") && m.contains("refused"))
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("Svc.SilentTransition") && m.contains("states no answer"))
    );
    assert!(
        silent
            .iter()
            .any(|m| m.contains("Svc.SilentRule") && m.contains("states no answer"))
    );
}
