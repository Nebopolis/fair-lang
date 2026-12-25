//! One question a design would ask of each theory, with its answer, and the
//! behaviours every answer rests on.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::Hash;
use std::num::NonZeroU32;

use crate::{
    Answer, Asks, BoolS, Computes, Data, Engine, Error, FnSym, IntS, Model, NotBuilt, Number, RatS,
    SeqS, SetS, Sort, Sorted, Stated, Sx, Term, TimeS, Unanswered, Unfolds, Unknown, Value,
};
use fair_base::OutOfRange;
use fair_lang_base::Rational;

use crate::build::Caller;
use crate::engine::tests::{FIRST, SEARCHES, Searched};
use crate::model::Owing;
use crate::store::sort::{AnySort, CharS, FinSort, SortForm, held};
use crate::store::term::Store;
use crate::theory::DEFAULT_BUDGET;

/// What a variable of these questions stands for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    State,
    Jobs,
    Held,
    Queued,
    Most,
    Owner(u8),
    Pool,
    Pools,
    Job(u8),
}

/// What ends a test: a refusal of what it built, or a halt of the solver.
#[derive(Debug)]
#[expect(dead_code, reason = "a failed test shows them through Debug")]
enum Failed {
    Refused(Error),
    Unanswered(Unanswered),
}

impl From<Error> for Failed {
    fn from(why: Error) -> Failed {
        todo!()
    }
}

impl From<Unanswered> for Failed {
    fn from(why: Unanswered) -> Failed {
        todo!()
    }
}

impl From<Unknown> for Failed {
    fn from(why: Unknown) -> Failed {
        todo!()
    }
}

impl From<OutOfRange> for Failed {
    fn from(why: OutOfRange) -> Failed {
        todo!()
    }
}

impl From<NotBuilt> for Failed {
    fn from(why: NotBuilt) -> Failed {
        todo!()
    }
}

type Tested = Result<(), Failed>;

/// The question of the truths, each made closed: whether `goal` holds
/// wherever `given` holds.
fn ask<'s, K: Clone + Eq + Hash>(
    e: &mut Engine<'s, K>,
    asks: &Asks<'s>,
    given: &[Sx<'s, BoolS>],
    goal: Sx<'s, BoolS>,
    computes: &mut dyn Computes<'s>,
) -> Result<Answer<Model<'s>>, Error> {
    todo!()
}

/// The sorts a test names by key, in every scope.
impl<'s> Engine<'s, Key> {
    /// The one finite sort with the key.
    fn finite_sort_of(&mut self, key: Key, size: NonZeroU32) -> Result<FinSort<'s>, Error> {
        todo!()
    }

    /// The one opaque sort with the key.
    fn opaque_sort_of(&mut self, key: Key) -> Result<AnySort<'s>, Error> {
        todo!()
    }
}

fn int(n: i128) -> Value {
    todo!()
}

/// The member of a set of ints, as an int.
fn an_int(member: Term<'_>) -> Result<Sx<'_, IntS>, Error> {
    todo!()
}

#[test]
fn a_state_among_three_values_under_a_guard() -> Tested {
    todo!()
}

#[test]
fn two_opaque_values_equal_through_a_third() -> Tested {
    todo!()
}

#[test]
fn a_bound_on_a_sum() -> Tested {
    todo!()
}

#[test]
fn an_int_and_a_rational_meet_as_numbers() -> Tested {
    todo!()
}

#[test]
fn a_choice_takes_the_case_its_condition_picks() -> Tested {
    todo!()
}

#[test]
fn a_member_of_a_named_set() -> Tested {
    todo!()
}

#[test]
fn a_body_that_fails_gives_its_failure_and_leaves_the_engine_whole() -> Tested {
    todo!()
}

#[test]
fn a_term_of_a_binder_read_outside_it_is_refused_where_made_closed() -> Tested {
    todo!()
}

#[test]
fn set_questions_that_once_had_no_answer() -> Tested {
    todo!()
}

#[test]
fn a_size_against_members_no_term_names() -> Tested {
    todo!()
}

#[test]
fn a_question_no_theory_decides_is_unknown_and_stays_alone() -> Tested {
    todo!()
}

#[test]
fn givens_that_only_a_stated_fact_shows_absurd_prove() -> Tested {
    todo!()
}

#[test]
fn bounds_over_many_counters_and_ints_that_only_rationals_meet() -> Tested {
    todo!()
}

#[test]
fn a_model_gives_one_function_one_value_at_equal_arguments() -> Tested {
    todo!()
}

#[test]
fn two_records_whose_fields_agree_are_one() -> Tested {
    todo!()
}

#[test]
fn a_set_with_a_record_unlike_every_other_is_unlike_the_set_without_it() -> Tested {
    todo!()
}

#[test]
fn a_row_read_at_a_choice_between_records_takes_the_fields_read_after_it() -> Tested {
    todo!()
}

#[test]
fn a_finite_term_takes_one_value_and_two_values_differ() -> Tested {
    todo!()
}

#[test]
fn lists_by_length_and_place() -> Tested {
    todo!()
}

#[test]
fn texts_join_and_compare() -> Tested {
    todo!()
}

#[test]
fn sets_made_of_others() -> Tested {
    todo!()
}

#[test]
fn maps_by_keys_and_values() -> Tested {
    todo!()
}

#[test]
fn a_set_of_maps_holds_each_member_with_the_keys_it_has() -> Tested {
    todo!()
}

#[test]
fn a_law_over_an_optional_of_any_sort_holds_at_each_sort() -> Tested {
    todo!()
}

#[test]
fn a_chain_of_waits_keeps_within_its_bound() -> Tested {
    todo!()
}

#[test]
fn a_fractional_bound_is_scaled_to_whole_units_by_the_engine() -> Tested {
    todo!()
}

#[test]
fn a_bound_the_unit_does_not_fit_is_out_of_range() -> Tested {
    todo!()
}

#[test]
fn two_points_each_waiting_on_the_other_are_a_cycle_that_cannot_be_met() -> Tested {
    todo!()
}

/// Two tasks of 3 units each, started from `zero` and finished by `end`,
/// one after the other in either order.
fn two_tasks_in<'s>(
    e: &mut Engine<'s, Key>,
    [zero, x, y]: [Sx<'s, TimeS>; 3],
    end: i128,
) -> Result<Vec<Sx<'s, BoolS>>, Failed> {
    todo!()
}

#[test]
fn two_tasks_on_one_resource_go_before_or_after_each_other() -> Tested {
    todo!()
}

#[test]
fn equal_time_points_give_a_function_one_result() -> Tested {
    todo!()
}

#[test]
fn a_diagram_of_time_points_states_the_gaps_between_their_values() -> Tested {
    todo!()
}

#[test]
fn a_time_point_no_gap_reads_still_has_a_value() -> Tested {
    todo!()
}

#[test]
fn a_law_over_a_time_point_holds_of_the_point_it_is_stated_at() -> Tested {
    todo!()
}

/// The condition of the instance is of no term the goal reads, so a model
/// that leaves it open keeps no fact of the law.
#[test]
fn a_model_keeps_each_instance_of_a_law_whose_condition_the_goal_does_not_read() -> Tested {
    todo!()
}

/// A value of a sum one with a value made at an arm reads that arm's
/// value, though the two views of the arm's int are tied lazily.
#[test]
fn a_sum_made_at_an_arm_reads_its_value_there() -> Tested {
    todo!()
}

/// Doubles an int.
struct Doubles;

impl Computes<'_> for Doubles {
    fn compute(&mut self, _: FnSym<'_>, args: &[Value]) -> Option<Value> {
        todo!()
    }
}

#[test]
fn a_computed_function_holds_the_value_computed_at_its_arguments() -> Tested {
    todo!()
}

/// Adds one to an int.
struct AddsOne;

impl Computes<'_> for AddsOne {
    fn compute(&mut self, _: FnSym<'_>, args: &[Value]) -> Option<Value> {
        todo!()
    }
}

#[test]
fn a_held_definition_enters_a_question_only_where_its_goal_rests_on_it() -> Tested {
    todo!()
}

fn path_parent<'s>(e: &mut Engine<'s, Key>, p: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Failed> {
    todo!()
}

#[test]
fn trim_end_and_last_index_decide_forward_and_inversion() -> Tested {
    todo!()
}

#[test]
fn constructed_data_rejects_merged_distinct_text_fields() -> Tested {
    todo!()
}

#[test]
fn at_membership_is_sound_out_of_bounds_and_terminates() -> Tested {
    todo!()
}

#[test]
fn unconstrained_set_size_avoids_members_limit() -> Tested {
    todo!()
}

#[test]
fn data_acyclicity_rejects_direct_seq_and_set_cycles_while_allowing_finite_trees() -> Tested {
    todo!()
}

#[test]
fn a_value_of_records_nested_ten_deep_is_whole() -> Tested {
    todo!()
}

#[test]
fn two_values_of_records_nested_ten_deep_whose_fields_agree_are_equal() -> Tested {
    todo!()
}

#[test]
fn a_value_whose_fields_reach_it_again_ends_in_a_finite_variant() -> Tested {
    todo!()
}

/// How many questions this thread searched again owing every term.
fn fell_back() -> usize {
    todo!()
}

#[test]
fn a_read_of_a_written_text_at_a_member_is_the_letter_written_there() -> Tested {
    todo!()
}

#[test]
fn a_line_a_witness_says_contains_a_text_holds_it() -> Tested {
    todo!()
}

#[test]
fn a_member_of_a_set_whose_members_are_each_listed_is_listed() -> Tested {
    todo!()
}

#[test]
fn a_family_at_new_sorts_made_after_a_mark_is_made_again_after_going_back() -> Result<(), Error> {
    todo!()
}

/// A question built in an engine: its givens and its goal.
type Question =
    for<'s> fn(&mut Engine<'s, Key>) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed>;

/// Two paths that differ and have one parent.
fn two_paths_of_one_parent<'s>(
    e: &mut Engine<'s, Key>,
) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed> {
    todo!()
}

/// An int whose double is 7.
fn an_odd_double<'s>(
    e: &mut Engine<'s, Key>,
) -> Result<(Vec<Sx<'s, BoolS>>, Sx<'s, BoolS>), Failed> {
    todo!()
}

/// Each search of the question, in an engine of its own, whose first
/// search takes the part `first` of the work, or which has none.
fn searches(
    question: Question,
    first: Option<u64>,
    computes: &mut dyn for<'s> Computes<'s>,
) -> Result<Vec<Searched>, Failed> {
    todo!()
}

#[test]
fn a_question_searched_again_is_searched_as_owing_every_term_alone() -> Tested {
    todo!()
}

#[test]
fn seq_count_is_congruent_algebraic_and_model_exact() -> Tested {
    todo!()
}

#[test]
fn large_record_lazy_fields_prove_read_field_and_confirm_all_fields_in_models() -> Tested {
    todo!()
}

#[test]
fn nested_large_record_constructed_in_forall_law_proves_inequality_on_unread_field() -> Tested {
    todo!()
}

#[test]
fn seq_count_and_set_filter_refuse_open_binder_boundary() -> Tested {
    todo!()
}

#[test]
fn maps_that_read_alike_under_each_key_are_one() -> Tested {
    todo!()
}

#[test]
fn a_map_may_differ_from_one_that_is_empty() -> Tested {
    todo!()
}

/// Facts, and the ints of the chain they state.
type Chain<'s> = (Vec<Sx<'s, BoolS>>, Vec<Sx<'s, IntS>>);

/// `x0 = 0` and each of the next variables one more than the one before,
/// with `aside` facts of other variables that no proof about these needs.
fn a_chain_among<'s>(e: &mut Engine<'s, Key>, long: u8, aside: u8) -> Result<Chain<'s>, Failed> {
    todo!()
}

/// A question asked of few of its givens is proved from the ones it needs,
/// named by their places among all of them.
#[test]
fn a_goal_is_proved_from_the_few_givens_it_rests_on() -> Tested {
    todo!()
}

/// A model of the few givens told answers only where it holds the others,
/// so a goal that fails is refuted by a model of every given.
#[test]
fn a_goal_that_fails_is_refuted_by_a_model_of_every_given() -> Tested {
    todo!()
}
