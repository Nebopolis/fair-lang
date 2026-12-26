//! A call of an op that writes, through its interface: a step reads the
//! op's rules alone and what the call leaves as a value of its type, and
//! each provider's definition is held to both as a step of its own.

use super::{Decided, Decision, Design, Goal, Read as _, decided_of, find};
use crate::codes::{FlowsCode, StepsCode};
use fair_base::{DeclaredCode, Plainly};
use fair_prove::{CanTake, ForInputs, Keeps, Taken};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::Graded as _;

/// A desk files a ticket and sends which bin it took. The contract says
/// the fee is no less than before and the bin is no less than 0, and one
/// of three events is sent; `tidy` keeps it and states more, `lax` lowers
/// the fee.
const DESK: &str = "\
use std.observed
enum ev = go | filed | queued | refused
enum st = idle | busy
record ticket { fee: int, bin: int, st: st }
interface Desk
  op Take(ticket) writes input.fee, input.bin
rule r_take must when Desk.Take then input'.fee ≥ input.fee ∧ input'.bin ≥ 0 ∧ (send(ev.filed) ∨ send(ev.queued) ∨ send(ev.refused))
record tidy { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_tidy must then input'.fee = input.fee + 1 ∧ input'.bin = 3 ∧ send(ev.filed)
record lax { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_lax must then input'.fee = input.fee - 1 ∧ input'.bin = 0 ∧ send(ev.queued)
component outside
  via observed.outside
component post
  var g: Desk
  var t: ticket
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do g.Take(t)
    busy on filed, queued, refused → idle
  rule r_fee_kept must when go then t'.fee ≥ t.fee
  rule r_bin_three must when t.st = idle ∧ t'.st = busy then t'.bin = 3
flow outside → post { go }
flow post → post { filed, queued, refused }
";

/// What was decided of the rule `rule` on the op the definition `answer`
/// defines, asked of the definition.
fn kept_by<'d>(design: &'d Design, answer: &str, rule: &str) -> Decided<'d> {
    todo!()
}

/// What was decided of each rule `rule` the machines of `design` keep, across
/// each step that keeps it.
fn kept_across<'d>(design: &'d Design, rule: &str) -> Vec<Decided<'d>> {
    todo!()
}

#[test]
fn a_step_reads_a_writing_ops_rules_alone_and_each_definition_is_held_to_them() {
    todo!()
}

#[test]
fn a_step_whose_call_breaks_a_writing_ops_rules_names_the_ops_rule_and_no_bodys() {
    todo!()
}

#[test]
fn a_definition_that_sends_two_events_its_contract_offers_as_a_choice_breaks_it() {
    todo!()
}

/// What was decided of whether the rules of the calls of the definition
/// `answer` can all hold, asked of it once.
fn calls_of<'d>(design: &'d Design, answer: &str) -> Decided<'d> {
    todo!()
}

#[test]
fn a_definition_whose_calls_cannot_all_hold_breaks_once_and_keeps_each_rule_of_its_op() {
    todo!()
}

#[test]
fn a_definitions_op_rule_is_decided_where_whether_its_calls_can_all_hold_is_not() {
    todo!()
}

#[test]
fn a_machines_step_that_makes_the_calls_of_two_disjuncts_keeps_their_disjunction() {
    todo!()
}

/// A counter takes a parcel by its kind: it weighs it on an outside scale
/// and files it in a bin, each kind by a rule of its own that matches the
/// scale's answer, and the machine reads only the contract: the fee is no
/// less than 0, the tries count up by one, the scale is called, and one of
/// three events is sent.
const COUNTER: &str = "\
use std.observed
enum ev = go | filed | queued | refused
enum st = idle | busy
enum kind = letter | parcel | crate
record ticket { kind: kind, weight: int, fee: int, bin: int, tries: int, st: st }
interface Scale
  op Weigh(int) → int
interface Desk
  op Take(ticket) writes input.fee, input.bin, input.tries
rule r_take must when Desk.Take then input'.fee ≥ 0 ∧ input'.tries = input.tries + 1 ∧ Scale.Weigh ∧ (send(ev.filed) ∨ send(ev.queued) ∨ send(ev.refused))
record counter { n: int }
  provides Desk
    op Take writes input.fee, input.bin, input.tries
      rule r_weighed must then Scale.Weigh(input.weight)
      rule r_letter must when input.kind = letter then input'.fee = (match Scale.Weigh(input.weight).answer | @w when w ≥ 0 → w | _ → 0) ∧ input'.bin = 1 ∧ input'.tries = input.tries + 1 ∧ send(ev.filed)
      rule r_parcel must when input.kind = parcel then input'.fee = (match Scale.Weigh(input.weight).answer | @w when w ≥ 0 → w + 2 | _ → 2) ∧ input'.bin = 2 ∧ input'.tries = input.tries + 1 ∧ send(ev.queued)
      rule r_crate must when input.kind = crate then input'.fee = 0 ∧ input'.bin = 0 ∧ input'.tries = input.tries + 1 ∧ send(ev.refused)
component outside
  via observed.outside
component post
  var g: Desk
  var t: ticket
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do g.Take(t)
    busy on filed, queued, refused → idle
  rule r_fee must then t.fee ≥ 0
flow post → outside { Scale.Weigh }
flow outside → post { go }
flow post → post { filed, queued, refused }
";

/// The code of each finding of `design`, with its words.
fn findings(design: &Design) -> Vec<(&'static DeclaredCode, String)> {
    todo!()
}

#[test]
fn a_definition_by_kind_that_calls_an_outside_op_keeps_its_contract_and_the_machine_reads_it() {
    todo!()
}

/// A desk files a ticket and leaves its last trouble: none, or an answer
/// whose slip's code the slip's type bounds. The contract gives no code, and
/// a ticket with a negative fee has no trouble by its type alone.
const SLIP: &str = "\
use std.observed
enum ev = go | filed | queued
enum st = idle | busy
record slip { code: (int where self ∈ 400 .. 599), note: text?, more: text? } where (
  note ≠ none ∨ more ≠ none
)
enum trouble = lost | answered { slip: slip }
record ticket { fee: int, last: trouble? = none, st: st } where (
  fee < 0 ⇒ last = none
)
interface Desk
  op Take(ticket) writes input.fee, input.last
fn gone(f: trouble?) = (match f | answered { @slip } → slip.code = 404 | else → false)
rule r_take must when Desk.Take then input'.fee = input.fee + 1 ∧ ((input'.last = none ∧ send(ev.filed)) ∨ (input'.last ≠ none ∧ ¬ gone(input'.last) ∧ send(ev.queued)))
record tidy { n: int }
  provides Desk
    op Take writes input.fee, input.last
      rule r_tidy must then input'.fee = input.fee + 1 ∧ input'.last = none ∧ send(ev.filed)
component outside
  via observed.outside
component post
  var g: Desk
  var t: ticket
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do g.Take(t)
    busy on filed, queued → idle
  rule r_code must when go ∧ t.st = idle then (match t'.last | answered { @slip } → slip.code ≤ 599 | else → true)
flow outside → post { go }
flow post → post { filed, queued }
";

#[test]
fn what_a_writing_call_through_the_interface_leaves_meets_every_refinement_of_its_type() {
    todo!()
}

#[test]
fn a_definition_that_leaves_a_written_place_outside_its_types_refinement_breaks_it() {
    todo!()
}

#[test]
fn a_writing_call_through_the_interface_leaves_true_no_refinement_of_a_place_it_does_not_write() {
    todo!()
}

#[test]
fn a_definition_that_writes_what_an_op_it_calls_answers_leaves_a_value_of_its_type() {
    todo!()
}

#[test]
fn a_send_or_call_a_definition_makes_that_its_ops_rules_do_not_name_is_found_at_the_call() {
    todo!()
}

/// A desk fetches the item a ticket names. The rule of `fetch` matches on
/// what the shelf answered, which reads the call and does not make it, so
/// the desk's definition makes no call of the shelf.
const SHELF: &str = "\
use std.observed
enum ev = go | done
enum st = idle | busy
record slip { code: int }
enum trouble = noted { slip: slip }
record ref { id: int }
record item { id: int, name: text }
interface Shelf
  op Get(ref) → item | refused { slip: slip }
record ticket { st: st, id: int?, trouble: trouble?, kept: item? }
interface Desk
  op Take(ticket) writes input.trouble, input.kept
rule r_fetches must when Desk.Take then (input.id ≠ none ⇒ Shelf.Get)
effect fetch(i: ticket) writes i.trouble, i.kept
  rule f_by_id must when i.id is @id ∈ int then (
    match Shelf.Get(ref { id = id }).answer
    | @v ∈ item → i.kept' = v ∧ i.trouble' = none
    | refused { @slip } → i.trouble' = noted { slip = slip }
  )
  rule f_none must when i.id = none then i.trouble' = none ∧ i.kept' = none
record desk { n: int }
  provides Desk
    op Take writes input.trouble, input.kept do fetch(input), send(ev.done)
component outside
  via observed.outside
component post
  var g: Desk
  var t: ticket
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do g.Take(t)
    busy on done → idle
flow outside → post { go }
flow post → post { done }
flow post → outside { Shelf.Get }
";

/// The steps findings of `text`, with their words.
fn steps_found(text: &str) -> Vec<(&'static DeclaredCode, String)> {
    todo!()
}

#[test]
fn a_rule_of_a_call_reads_an_unmade_calls_answer_as_any_value_and_a_break_says_so() {
    todo!()
}

#[test]
fn a_rule_over_the_step_that_reads_an_unmade_calls_answer_is_undecided_and_names_the_call() {
    todo!()
}

#[test]
fn a_rule_of_a_call_that_names_the_call_makes_it() {
    todo!()
}
