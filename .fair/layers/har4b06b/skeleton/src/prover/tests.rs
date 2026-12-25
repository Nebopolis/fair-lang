//! What one prover asks of the solver across the goals a check asks of a
//! machine, and the passes it makes at one goal.

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;

use fair_deliver::fixture;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::Graded as _;

use crate::lower::tests::{ASKS, PASSES};
use crate::lower::{Holding, Pass};
use crate::{CanTake, CaseTaken, Decision, ForInputs, Goal, Holds, Leaves, Prover, Reached, Taken};

/// A task whose one step's call gives `n'` as `gives` says.
fn bumped(gives: &str) -> String {
    todo!()
}

/// The passes the prover made at `goal`, each with what it did with the
/// bodies it may hold, and what it decided.
fn passes_at<'m>(prover: &Prover<'m>, goal: Goal<'m>) -> (Vec<(Pass, Holding)>, Decision) {
    todo!()
}

/// Whether each step of `text`'s one machine can be taken, as the passes
/// the prover made at them and what it decided of each.
fn can_take(text: &str) -> (Vec<(Pass, Holding)>, Vec<Decision>) {
    todo!()
}

#[test]
fn a_goal_whose_ask_with_bodies_held_decides_is_asked_once() {
    todo!()
}

#[test]
fn a_goal_that_holds_no_body_is_asked_once() {
    todo!()
}

#[test]
fn a_goal_its_ask_with_bodies_held_leaves_undecided_is_asked_again_with_every_body_in_place() {
    todo!()
}

/// A desk whose definition of `Take` reads, under a binder over a form's
/// pages, whether `text_at` gives none of what `page` says of each page.
/// `text_at` and `next_of` are stated as `stated` says, and the op's rule
/// `r_count` breaks where `counted` gives 1.
fn desk(stated: &str, page: &str, counted: &str) -> String {
    todo!()
}

/// `text_at` and `next_of` as values the world gives.
const OBSERVED: &str = "\n  via observed.observed { by = filesystem }";

/// One page or more.
const ANY_PAGE: &str = "| [] → 0 | else → 1";

/// Three distinct pages or more.
const THREE_PAGES: &str = "| [@a, @b, @c, ...@rest] when a ≠ b ∧ a ≠ c ∧ b ≠ c → 1 | else → 0";

/// A desk whose definition of `Take` writes `total'` as `total` reads the
/// sizes of a form's pages, each a non-negative value the world gives:
/// the first of them, or their sum.
fn sized(total: &str) -> String {
    todo!()
}

/// The passes the prover made at the rule `r_count` of `text`'s one
/// definition, how many asks its questions took, and what it decided.
fn count_kept(text: &str) -> (Vec<(Pass, Holding)>, usize, Decision) {
    todo!()
}

/// The passes the prover made at the rule `rule` of `text`'s one
/// definition, how many asks its questions took, and what it decided.
fn kept_by(text: &str, rule: &str) -> (Vec<(Pass, Holding)>, usize, Decision) {
    todo!()
}

#[test]
fn an_observed_call_under_a_binder_is_stated_once_for_every_page_and_asked_again() {
    todo!()
}

#[test]
fn an_observed_call_of_another_observed_value_is_asked_once_more_for_each() {
    todo!()
}

#[test]
fn an_observed_call_under_a_binder_keeps_its_contract() {
    todo!()
}

#[test]
fn a_call_of_a_function_with_no_body_and_no_contract_stays_undecided() {
    todo!()
}

/// A kettle of four states, three of them left, and four guarded cases.
/// The second case of `cold on heat` stands below the first, so the check
/// asks that it is taken.
const KETTLE: &str = "# fair\nenum phase = cold | warming | boiling | done\n\
    enum signal = heat | stop\n\
    record kettle { phase: phase, temp: int }\n\
    machine k over kettle.phase on signal initial cold terminal done otherwise stay\n\
    \x20 cold on heat\n    | temp < 50 → warming\n    | temp < 70 → boiling\n\
    \x20 warming on heat when temp > 90 → boiling\n\
    \x20 boiling on stop when temp > 95 → done\n";

#[test]
fn each_guarded_case_is_asked_once_however_many_goals_read_it() {
    todo!()
}

#[test]
fn a_bounded_progress_rule_reports_every_stalling_state() {
    todo!()
}

#[test]
fn a_bounded_progress_rule_reports_downstream_stalls_loops_and_overruns_once_per_state() {
    todo!()
}

#[test]
fn a_bounded_progress_rule_caps_listed_states_and_counts_omitted_ones() {
    todo!()
}

#[test]
fn a_reply_walk_reuses_a_memoized_reply_step_before_treating_its_target_as_a_loop() {
    todo!()
}

/// Builds a progress-rule design whose `heavy_a` state exceeds `MOST_POINTS` (2048)
/// timeline points across two hops without invoking the solver, and returns the
/// rendered verdict words for its breaking rule.
fn budget_break_words(
    extra_states: &str,
    extra_events: &str,
    extra_fields: &str,
    starts_and_stalls: &str,
) -> String {
    todo!()
}

#[test]
fn a_bounded_progress_rule_reports_when_the_timeline_budget_stops_checking_early() {
    todo!()
}

#[test]
fn prover_proves_and_refutes_rules_over_non_empty_map_literals() {
    todo!()
}

#[test]
fn empty_map_in_sum_still_enforces_map_arm_refinement_obligation() {
    todo!()
}

#[test]
fn holds_inside_does_not_falsely_prove_broken_stated_refinement() {
    todo!()
}

/// A machine whose step guards read a flattened list and a filtered one.
const REFUSALS: &str = "# fair\nuse std.observed\n\
    enum ev = start | failed\nenum st = reading | usage | going\nenum reason = twice | bad_schedule\n\
    record secret { from_stdin: bool }\nrecord spec { schedule: text?, secrets: list[secret] }\n\
    enum command = create { spec: spec } | show { id: int }\n\
    fn secrets_named(c: command) → list[secret] = match c | create { @spec } → spec.secrets | else → []\n\
    fn piped_count(c: command) → int = length(each r ∈ secrets_named(c) where r.from_stdin · r)\n\
    fn first_of(l: list[reason?]) → reason? = first(flatten(each r ∈ l · match r | none → [] | @v → [v]))\n\
    fn when_refused(refused: bool, r: reason) → reason? = match refused | true → r | false → none\n\
    fn schedule_refusal(s: text?) → reason? = match s | none → none | @v → when_refused(v = \"\", reason.bad_schedule)\n\
    fn refusal_of(c: command) → reason? = first_of([\n\
    \x20 when_refused(piped_count(c) > 1, reason.twice),\n\
    \x20 match c | create { @spec } → schedule_refusal(spec.schedule) | else → none\n])\n\
    record call { st: st, chosen: command } where st = going ⇒ refusal_of(chosen) = none\n\
    component outside\n  via observed.outside\ncomponent cli\n  var inv: call\n\
    \x20 machine m over inv.st on ev initial reading terminal usage, going otherwise stay\n\
    \x20   reading on failed → usage\n    reading on start\n\
    \x20     | refusal_of(inv.chosen) ≠ none → usage\n      | else → going\n\
    flow outside → cli { start, failed }\n";

#[test]
fn flattened_and_filtered_step_guards_decide_cleanly() {
    todo!()
}

#[test]
fn sort_universe_never_causes_false_holds_in_can_take_or_still_meets() {
    todo!()
}

#[test]
fn a_rule_over_what_a_folder_states_of_its_own_function_is_given_to_no_other_folders_step() {
    todo!()
}

#[test]
fn listed_collection_in_extremum_and_wide_quantifier_does_not_fault() {
    todo!()
}

#[test]
fn decided_reports_evidence_and_blocker_kinds() {
    todo!()
}

#[test]
fn guarded_timer_transitions_that_may_not_leave_do_not_count_as_progress() {
    todo!()
}

#[test]
fn exhaustive_guarded_timer_arms_still_count_as_progress() {
    todo!()
}

#[test]
fn step_wait_entering_target_state_reports_step_instead_of_target_state() {
    todo!()
}

#[test]
fn work_limit_override_traces_halted_search_and_decides_when_raised() {
    todo!()
}

#[test]
fn timeline_limit_override_traces_point_budget_and_decides_when_raised() {
    todo!()
}

const VERIFIED_RETURN_FIXTURE: &str = "\
# fair
enum role = searching | mastering
enum source = internal | www
enum cmd_state = ready | done
enum ev = open_cmd

record req {
  source: source,
  priority: int?,
  throttled: bool,
  slave_ok: bool,
  calls_out: bool,
  needs_file: bool
}

record command {
  state: cmd_state,
  priority: (int where self ∈ 0 .. 1000),
  source: source,
  due: time,
  slave_ok: bool,
  calls_out: bool,
  opened_on_master: bool,
  needs_local_file: bool,
  throttled: bool,
  f10: int,
  f11: int,
  f12: int,
  f13: bool,
  f14: bool,
  f15: bool
} where (calls_out ∧ slave_ok ⇒ opened_on_master) ∧ (needs_local_file ⇒ calls_out)

record command_queue {
  commands: list[command],
  throttled_count: (int where self ≥ 0 ∧ self ≤ 100)
} where length(commands) ≥ throttled_count

fn pick_priority(r: req) → (int where self ∈ 0 .. 1000) = (
  match r.priority
    | @p when p ≠ none ∧ p ≥ 0 ∧ p ≤ 1000 → p
    | _ → (match r.throttled | true → 900 | false → 750)
)

fn eff_slave_ok(r: req, is_master: bool) → bool = (
  match r.calls_out ∧ ¬ is_master | true → false | false → r.slave_ok
)

fn eff_needs_file(r: req) → bool = r.needs_file ∧ r.calls_out

fn open_command(r: req, at: time, is_master: bool) → command = command {
  state = cmd_state.ready,
  priority = pick_priority(r),
  source = r.source,
  due = at,
  slave_ok = eff_slave_ok(r, is_master),
  calls_out = r.calls_out,
  opened_on_master = is_master,
  needs_local_file = eff_needs_file(r),
  throttled = r.throttled,
  f10 = pick_priority(r),
  f11 = 0,
  f12 = 1,
  f13 = r.throttled,
  f14 = is_master,
  f15 = r.calls_out
}

fn appended(q: command_queue, c: command) → command_queue = (
  match c.throttled
    | true → (
      match q.throttled_count < 100
        | true → command_queue {
          commands = q.commands ++ [c],
          throttled_count = q.throttled_count + 1
        }
        | false → q
    )
    | false → command_queue {
      commands = q.commands ++ [c],
      throttled_count = q.throttled_count
    }
)

component node
  var role_now: role
  var queue: command_queue
  var cur_req: req
  var stage: cmd_state

  effect enqueue writes queue
    rule r_enq must then queue' = appended(queue, open_command(cur_req, now, role_now = role.mastering))

  machine m over stage on ev initial ready terminal done otherwise stay
    ready on open_cmd → stay do enqueue
";

#[test]
fn verified_pure_function_return_refinements_prove_still_meets_without_waking_bodies() {
    todo!()
}

#[test]
fn stated_law_search_limit_reports_undecided_and_respects_single_goal_budget() {
    todo!()
}

#[test]
fn a_stated_law_whose_one_witness_breaks_a_contract_fits_up_to_a_size_alone() {
    todo!()
}

#[test]
fn inconsistent_sibling_law_never_enters_said_by_even_under_tight_budget() {
    todo!()
}

#[test]
fn a_size_whose_values_pass_the_work_limit_is_not_taken_as_checked() {
    todo!()
}
