//! The steps check: rules and refinements across a machine's steps, and
//! the calls a step makes.

use super::{Decided, Decision, Design, Goal, Outcome, Read, decided_of};
use crate::codes::StepsCode;
use fair_prove::{CanTake, Keeps, Taken};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{MachineRef, StepRef};
use fair_syntax::NodeRef;

/// Each step of each machine of the design, with the node it is written at.
fn steps(modelled: &Modelled) -> Vec<(StepRef<'_>, NodeRef)> {
    todo!()
}

/// The machine and the verdict on each rule a machine keeps across a
/// step, for `design`.
fn kept(design: &Design) -> Vec<(MachineRef<'_>, Decided<'_>)> {
    todo!()
}

/// The verdict on each refinement of a place a step writes
/// in `design`: what is asked at a step's own node but the calls it makes.
fn still_meets(design: &Design) -> Vec<Decided<'_>> {
    todo!()
}

const MACHINE: &str = "enum state = idle | busy\nenum event = go\n\
    record task { state: state, n: (int where self ≤ 3), m: int }\n\
    machine m over task.state on event initial idle otherwise stay\n";

#[test]
fn a_step_that_writes_a_field_past_its_refinement_breaks_with_the_value() {
    todo!()
}

#[test]
fn a_step_that_writes_a_field_no_rule_gives_keeps_its_type() {
    todo!()
}

/// A lit lamp is wired. `on` is the step that lights one.
fn lamp(on: &str) -> String {
    todo!()
}

#[test]
fn a_step_that_moves_its_state_is_held_to_each_record_that_reads_it() {
    todo!()
}

#[test]
fn a_rule_a_step_keeps_holds() {
    todo!()
}

#[test]
fn a_rule_one_machine_keeps_is_not_proved_of_another_machine() {
    todo!()
}

#[test]
fn a_named_subset_decides_as_the_set_of_its_variants_written() {
    todo!()
}

#[test]
fn a_held_rules_goal_stays_at_the_rule_while_the_goal_of_a_steps_calls_moves_to_the_call_rule_that_blocked_it()
 {
     todo!()
 }

/// The words and the node of each `steps.undecided` finding of `text`.
fn undecided_words_and_nodes(text: &str) -> Vec<(String, NodeRef)> {
    todo!()
}

#[test]
fn an_undecided_goal_of_a_steps_calls_names_the_one_call_rule_and_two_open_rules_leave_it_at_the_step()
 {
     todo!()
 }

#[test]
fn two_calls_whose_rules_contradict_cannot_be_taken() {
    todo!()
}

#[test]
fn an_every_step_rule_across_a_step_with_unreadable_event_is_not_proved_vacuously() {
    todo!()
}

#[test]
fn per_instance_machine_decides_identically_with_4_or_24_invariants_and_rotated_rules() {
    todo!()
}

#[test]
fn path_parent_inversion_with_distinct_enum_paths_decides() {
    todo!()
}

#[test]
#[ignore = "ML-6575: undecided, at the limit on rounds of ties between theories"]
fn step_refinement_with_count_and_alternating_quantifiers_decides() {
    todo!()
}

#[test]
fn per_instance_counterexample_prints_stepped_instance_and_read_members_under_1kb() {
    todo!()
}

#[test]
fn top_level_rule_over_per_instance_collection_breaks_on_step() {
    todo!()
}

#[test]
fn top_level_rule_over_two_components_per_instance_collections_is_asked_on_both() {
    todo!()
}

/// A desk whose parcel's refinement calls `refusal_of`, a match over
/// `forms` variants whose arms each call small helpers, while no step's
/// call reads the parcel's form.
fn desk(forms: usize) -> String {
    todo!()
}

#[test]
fn a_steps_questions_decide_where_its_records_refinement_calls_a_large_function_no_call_reads() {
    todo!()
}

/// Every broken `CanTake` finding's plain words across `text`, verifying the
/// design itself has no parse, name, or type errors.
fn can_take_breaks(text: &str) -> Vec<String> {
    todo!()
}

#[test]
fn an_effects_unprimed_precondition_breaks_unguarded_callers_and_holds_when_guarded_or_by_invariant()
 {
     todo!()
 }

#[test]
fn an_effects_implied_preconditions_through_primed_equalities_bounds_and_disjunctions() {
    todo!()
}

#[test]
fn a_chained_second_call_sees_the_state_left_by_the_first_call() {
    todo!()
}

#[test]
fn a_rule_named_calls_precondition_is_enforced_under_its_guard() {
    todo!()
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
  rule r_mark must then result ⇔ s = left
effect put(s: slot) writes ok
  rule r_put must then ok' = (s = left)
fn marks(s: slot) → bool = mark(s)
fn marks_where(s: slot, when_ready: bool) → bool = when_ready ∧ mark(s)
effect one(s: slot) writes ok
  rule r_one must then mark(s) ∧ ok' = mark(s).result
effect save writes was
  rule r_save must then was' = ok
effect every writes ok
  rule r_every must then (∀ s ∈ slot · mark(s)) ∧ ok' = (mark(left).result ∧ ¬ mark(right).result)
effect written writes ok
  rule r_written must then (∀ s ∈ { at, right } · mark(s)) ∧ ok' = mark(right).result
effect some writes ok
  rule r_some must then ∃ s ∈ slot · put(s)
effect through writes ok
  rule r_through must then marks(left) ∧ marks(right) ∧ ok' = mark(right).result
effect spread writes ok
  rule r_spread must then ∀ s ∈ slot · put(s)
effect need writes ok
  rule r_need must then (∀ s ∈ slot · marks_where(s, ready)) ∧ ok' = mark(left).result
";

#[test]
fn each_call_a_rule_names_is_made_and_answers_for_itself() {
    todo!()
}

#[test]
fn a_rule_over_two_calls_of_one_effect_reads_what_each_gave() {
    todo!()
}

#[test]
fn a_later_gated_call_reading_a_target_written_field_does_not_false_positive() {
    todo!()
}

#[test]
fn a_writing_op_definition_enforces_its_called_effects_preconditions() {
    todo!()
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
    rule r_proc must then here.uncommitted' = cur.wrote'

  effect push_unthrottled writes queue
    rule r_push_ok must then ¬ cur.throttled ⇒ queue' = cmd_queue { commands = queue.commands ++ [cur] }

  effect evict_and_push writes queue
    rule r_evict must then (
      length(queue.commands) ≥ 1 ∧ queue.commands[0].throttled
      ⇒ queue' = cmd_queue { commands = drop(queue.commands, 1) ++ [cur] }
    )

  effect push_unguarded writes queue
    rule r_push_bad must then queue' = cmd_queue { commands = queue.commands ++ [cur] }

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
    todo!()
}

/// Every `StillMeets` verdict across all steps of `design`, including record-level
/// `where` refinements whose diagnostic node points to the record declaration.
fn all_still_meets(design: &Design) -> Vec<Decided<'_>> {
    todo!()
}

#[test]
fn broken_pure_functions_and_bad_arguments_never_falsely_prove_caller_steps() {
    todo!()
}

#[test]
fn transitive_broken_callees_consts_defaults_and_recursive_wrappers_never_prove_still_meets() {
    todo!()
}

#[test]
fn verified_return_does_not_assume_unchecked_via_unique() {
    todo!()
}

#[test]
fn count_predicate_reading_written_variable_breaks_still_meets_for_list_and_set() {
    todo!()
}

#[test]
fn a_recursive_function_that_reads_the_instance_is_a_value_of_its_own_at_each_moment() {
    todo!()
}
