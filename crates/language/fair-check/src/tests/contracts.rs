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
      rule r_tidy must then input'.fee := input.fee + 1 ∧ input'.bin := 3 ∧ send(ev.filed)
record lax { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_lax must then input'.fee := input.fee - 1 ∧ input'.bin := 0 ∧ send(ev.queued)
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
    let modelled = design.modelled();
    let checked = design.checked();
    let promised = (find::<kind::Answer>(modelled, answer).promises())
        .find(|one| one.rule().path().to_string().ends_with(rule))
        .expect("the op holds the rule");
    let decided = decided_of(&checked.ledger, &Goal::from(ForInputs::from(promised)));
    let [decided] = decided.as_slice() else {
        panic!("the rule is asked of the definition once, not {decided:?}");
    };
    (*decided).clone()
}

/// What was decided of each rule `rule` the machines of `design` keep, across
/// each step that keeps it.
fn kept_across<'d>(design: &'d Design, rule: &str) -> Vec<Decided<'d>> {
    let modelled = design.modelled();
    let checked = design.checked();
    let mut found = Vec::new();
    for machine in modelled.declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        for step in model.steps() {
            let held = step.held_rules();
            for held in held.filter(|held| held.rule().path().to_string().ends_with(rule)) {
                found.extend(decided_of(&checked.ledger, &Goal::from(Keeps { held })));
            }
        }
    }
    found.into_iter().cloned().collect()
}

#[test]
fn a_step_reads_a_writing_ops_rules_alone_and_each_definition_is_held_to_them() {
    let design = Design::load(DESK);
    let tidy = kept_by(&design, "tidy.Desk.Take", "r_take");
    assert_eq!(tidy.decision(), Decision::Holds, "{tidy:?}");
    let lax = kept_by(&design, "lax.Desk.Take", "r_take");
    let shown = lax.shown().unwrap_or_default();
    assert!(shown.contains("`a.lax.Desk.Take`"), "{shown}");
    let decisions = |rule| {
        (kept_across(&design, rule).iter())
            .map(Decided::decision)
            .collect::<Vec<_>>()
    };
    // The contract keeps the fee; only `tidy`'s body would set the bin to 3.
    assert!(
        decisions("r_fee_kept")
            .iter()
            .all(|one| *one == Decision::Holds),
        "{:?}",
        kept_across(&design, "r_fee_kept")
    );
    assert!(
        decisions("r_bin_three").contains(&Decision::Undecided),
        "{:?}",
        kept_across(&design, "r_bin_three")
    );
}

#[test]
fn a_step_whose_call_breaks_a_writing_ops_rules_names_the_ops_rule_and_no_bodys() {
    let text = DESK.replace(
        "rule r_take must when Desk.Take then input'.fee ≥ input.fee",
        "rule r_take must when Desk.Take then input.fee ≥ 0 ∧ input'.fee ≥ input.fee",
    );
    let text = text.replace("idle on go → busy", "idle on go when t.fee < 0 → busy");
    let design = Design::load(&text);
    let checked = design.checked();
    let mut shown = Vec::new();
    for machine in design.modelled().declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        for step in model.steps() {
            let step = Taken::Machine(step);
            let asked = decided_of(&checked.ledger, &Goal::from(CanTake { step }));
            shown.extend(asked.iter().filter_map(|decided| decided.shown()));
        }
    }
    let [shown] = shown.as_slice() else {
        panic!("one step's calls cannot hold, not {shown:?}");
    };
    assert!(shown.ends_with("cannot all hold: `a.r_take`"), "{shown}");
}

#[test]
fn a_definition_that_sends_two_events_its_contract_offers_as_a_choice_breaks_it() {
    let text = DESK.replace(
        "component outside",
        "record double { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_double must then input'.fee := input.fee ∧ input'.bin := 1 ∧ send(ev.filed) ∧ send(ev.queued)
component outside",
    );
    let design = Design::load(&text);
    let double = kept_by(&design, "double.Desk.Take", "r_take");
    assert_eq!(double.decision(), Decision::Breaks, "{double:?}");
    let tidy = kept_by(&design, "tidy.Desk.Take", "r_take");
    assert_eq!(tidy.decision(), Decision::Holds, "{tidy:?}");
}

/// What was decided of whether the rules of the calls of the definition
/// `answer` can all hold, asked of it once.
fn calls_of<'d>(design: &'d Design, answer: &str) -> Decided<'d> {
    let checked = design.checked();
    let modelled = design.modelled();
    let call = modelled.lone_call(find::<kind::Answer>(modelled, answer).id());
    let step = Taken::Lone(call.expect("a definition that writes"));
    let decided = decided_of(&checked.ledger, &Goal::from(CanTake { step }));
    let [decided] = decided.as_slice() else {
        panic!("the definition's calls are asked once, not {decided:?}");
    };
    (*decided).clone()
}

#[test]
fn a_definition_whose_calls_cannot_all_hold_breaks_once_and_keeps_each_rule_of_its_op() {
    let text = DESK.replace(
        "component outside",
        "record torn { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_one must then input'.bin := 1
      rule r_two must then input'.bin := 2
component outside",
    );
    let design = Design::load(&text);
    let calls = calls_of(&design, "torn.Desk.Take");
    assert_eq!(calls.decision(), Decision::Breaks, "{calls:?}");
    let shown = calls.shown().unwrap_or_default();
    assert!(
        shown.contains(".r_one`") && shown.contains(".r_two`"),
        "{shown}"
    );
    let torn = kept_by(&design, "torn.Desk.Take", "r_take");
    assert_eq!(torn.decision(), Decision::Holds, "{torn:?}");
}

#[test]
fn a_definitions_op_rule_is_decided_where_whether_its_calls_can_all_hold_is_not() {
    let text = DESK.replace(
        "component outside",
        "fn stamp(n: int) → int
record vague { n: int }
  provides Desk
    op Take writes input.fee, input.bin
      rule r_vague must then input'.fee := input.fee + 1 ∧ input'.bin := 3 ∧ send(ev.filed) ∧ stamp(input.fee) = 0
component outside",
    );
    let design = Design::load(&text);
    let calls = calls_of(&design, "vague.Desk.Take");
    assert_eq!(calls.decision(), Decision::Undecided, "{calls:?}");
    let vague = kept_by(&design, "vague.Desk.Take", "r_take");
    assert_eq!(vague.decision(), Decision::Holds, "{vague:?}");
}

#[test]
fn a_machines_step_that_makes_the_calls_of_two_disjuncts_keeps_their_disjunction() {
    let text = "\
use std.observed
enum ev = go | a | b
enum st = idle | busy
record job { st: st }
component outside
  via observed.outside
component c
  var j: job
  machine m over j.st on ev initial idle otherwise stay
    idle on go → busy do send(ev.a), send(ev.b)
  rule r_either must when go ∧ j.st = idle then send(ev.a) ∨ send(ev.b)
  rule r_neither must when go ∧ j.st = idle then ¬(send(ev.a) ∨ send(ev.b))
flow outside → c { go }
flow c → c { a, b }
";
    let design = Design::load(text);
    let decisions = |rule| {
        (kept_across(&design, rule).iter())
            .map(Decided::decision)
            .collect::<Vec<_>>()
    };
    let either = decisions("r_either");
    assert!(
        !either.is_empty() && either.iter().all(|one| *one == Decision::Holds),
        "{either:?}"
    );
    let neither = decisions("r_neither");
    assert!(neither.contains(&Decision::Breaks), "{neither:?}");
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
rule r_take must when Desk.Take then input'.fee ≥ 0 ∧ input'.tries := input.tries + 1 ∧ Scale.Weigh ∧ (send(ev.filed) ∨ send(ev.queued) ∨ send(ev.refused))
record counter { n: int }
  provides Desk
    op Take writes input.fee, input.bin, input.tries
      rule r_weighed must then Scale.Weigh(input.weight)
      rule r_letter must when input.kind = letter then input'.fee := (match Scale.Weigh(input.weight).answer | @w when w ≥ 0 → w | _ → 0) ∧ input'.bin := 1 ∧ input'.tries := input.tries + 1 ∧ send(ev.filed)
      rule r_parcel must when input.kind = parcel then input'.fee := (match Scale.Weigh(input.weight).answer | @w when w ≥ 0 → w + 2 | _ → 2) ∧ input'.bin := 2 ∧ input'.tries := input.tries + 1 ∧ send(ev.queued)
      rule r_crate must when input.kind = crate then input'.fee := 0 ∧ input'.bin := 0 ∧ input'.tries := input.tries + 1 ∧ send(ev.refused)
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
    let checked = design.checked();
    let found = checked.findings();
    found
        .map(|shown| (shown.code(), Plainly(&shown.message()).to_string()))
        .collect()
}

#[test]
fn a_definition_by_kind_that_calls_an_outside_op_keeps_its_contract_and_the_machine_reads_it() {
    let design = Design::load(COUNTER);
    let kept = kept_by(&design, "counter.Desk.Take", "r_take");
    assert_eq!(kept.decision(), Decision::Holds, "{kept:?}");
    let fee = kept_across(&design, "r_fee");
    assert!(
        !fee.is_empty() && fee.iter().all(|one| one.decision() == Decision::Holds),
        "{fee:?}"
    );
    assert_eq!(findings(&design), Vec::new());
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
rule r_take must when Desk.Take then input'.fee := input.fee + 1 ∧ ((input'.last = none ∧ send(ev.filed)) ∨ (input'.last ≠ none ∧ ¬ gone(input'.last) ∧ send(ev.queued)))
record tidy { n: int }
  provides Desk
    op Take writes input.fee, input.last
      rule r_tidy must then input'.fee := input.fee + 1 ∧ input'.last := none ∧ send(ev.filed)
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
    let design = Design::load(SLIP);
    assert_eq!(findings(&design), Vec::new());
    let code = kept_across(&design, "r_code");
    assert!(
        !code.is_empty() && code.iter().all(|one| one.decision() == Decision::Holds),
        "{code:?}"
    );
}

#[test]
fn a_definition_that_leaves_a_written_place_outside_its_types_refinement_breaks_it() {
    let text = SLIP.replace(
        "component outside",
        "record wild { n: int }
  provides Desk
    op Take writes input.fee, input.last
      rule r_wild must then input'.fee := input.fee + 1 ∧ input'.last := answered { slip = slip { code = 500, note = \"x\", more = none } } ∧ send(ev.queued)
component outside",
    );
    // From a fee below -1 the fee it leaves is negative beside a trouble.
    let design = Design::load(&text);
    let wild = kept_by(&design, "wild.Desk.Take", "r_take");
    assert_eq!(wild.decision(), Decision::Holds, "{wild:?}");
    let found = findings(&design);
    let breaks: Vec<&String> = (found.iter())
        .filter(|(code, _)| *code == StepsCode::Breaks.declared())
        .map(|(_, said)| said)
        .collect();
    let [said] = breaks.as_slice() else {
        panic!("one break, the definition's, not {found:?}");
    };
    assert!(
        said.starts_with("the definition of `a.wild.Desk.Take`"),
        "{said}"
    );
    assert!(
        said.ends_with("outside the refinement `a.ticket` states"),
        "{said}"
    );
}

/// Where the set is empty the call may leave any level, so what is refused is told
/// from what is kept only by whether the set holds a value nothing names.
#[test]
fn a_call_that_breaks_a_type_where_a_set_of_opaque_values_holds_one_is_found() {
    let text = "type mark\nenum degree = low | top\ntype level = degree where self ≠ degree.top\n\
        enum phase = up | off\nenum ev = touched | closed\n\
        record kept { state: phase, own: set[mark], at: level }\n\
        effect touch writes at\n  rule r_top must then own ≠ {} ⇒ at' := degree.top\n\
        machine m over kept.state on ev initial up terminal off otherwise stay\n  \
        up on touched → stay do touch\n  up on closed → off\n";
    let found = findings(&Design::load(text));
    let codes: Vec<_> = found.iter().map(|(code, _)| *code).collect();
    assert!(codes.contains(&StepsCode::Breaks.declared()), "{found:?}");
}

#[test]
fn a_writing_call_through_the_interface_leaves_true_no_refinement_of_a_place_it_does_not_write() {
    let text = SLIP.replace(
        "record ticket { fee: int, last: trouble? = none, st: st }",
        "record ticket { fee: int, last: trouble? = none, tries: (int where self ≥ 0), st: st }",
    );
    let text = text.replace(
        "component outside",
        "effect spoil(k: ticket) writes k.tries
  rule r_spoil must then k'.tries := -1
component outside",
    );
    let text = text.replace("do g.Take(t)", "do spoil(t), g.Take(t)");
    let found = findings(&Design::load(&text));
    let breaks: Vec<&String> = (found.iter())
        .filter(|(code, _)| *code == StepsCode::Breaks.declared())
        .map(|(_, said)| said)
        .collect();
    let [said] = breaks.as_slice() else {
        panic!("one break, the step's, not {found:?}");
    };
    assert!(said.starts_with("step "), "{said}");
    assert!(said.contains("leaves -1 "), "{said}");
    assert!(
        said.ends_with("outside the refinement `a.ticket.tries` states"),
        "{said}"
    );
}

#[test]
fn a_definition_that_writes_what_an_op_it_calls_answers_leaves_a_value_of_its_type() {
    let text = "\
use std.observed
enum ev = go | filed
enum st = idle | busy
record slip { code: (int where self ∈ 400 .. 599), note: text?, more: text? } where (
  note ≠ none ∨ more ≠ none
)
enum trouble = lost | answered { slip: slip }
record ticket { fee: int, last: trouble? = none, st: st } where (
  fee < 0 ⇒ last = none
)
interface Scale
  op Read(int) → slip
interface Desk
  op Take(ticket) writes input.fee, input.last
rule r_take must when Desk.Take then input'.fee := input.fee + 1 ∧ Scale.Read ∧ send(ev.filed)
record reader { n: int }
  provides Desk
    op Take writes input.fee, input.last do Scale.Read(input.fee), send(ev.filed)
      rule r_read must when input.fee ≥ -1 then input'.fee := input.fee + 1 ∧ input'.last := answered { slip = Scale.Read(input.fee).answer } ∧ send(ev.filed)
      rule r_low must when input.fee < -1 then input'.fee := input.fee + 1 ∧ input'.last := none ∧ send(ev.filed)
component outside
  via observed.outside
component post
  var g: Desk
  var t: ticket
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do g.Take(t)
    busy on filed → idle
flow post → outside { Scale.Read }
flow outside → post { go }
flow post → post { filed }
";
    let design = Design::load(text);
    let kept = kept_by(&design, "reader.Desk.Take", "r_take");
    assert_eq!(kept.decision(), Decision::Holds, "{kept:?}");
    assert_eq!(findings(&design), Vec::new());
}

#[test]
fn a_send_or_call_a_definition_makes_that_its_ops_rules_do_not_name_is_found_at_the_call() {
    let text = COUNTER.replace(" ∧ Scale.Weigh ∧ (send(ev.filed)", " ∧ (send(ev.filed)");
    let text = text.replace(" ∨ send(ev.refused))", ")");
    let found = findings(&Design::load(&text));
    let unnamed: Vec<&String> = (found.iter())
        .filter(|(code, _)| *code == FlowsCode::Unnamed.declared())
        .map(|(_, said)| said)
        .collect();
    // The call of the scale, and the crate's send of `refused`.
    assert_eq!(unnamed.len(), 2, "{found:?}");
    assert!(
        unnamed
            .iter()
            .all(|said| said.starts_with("`a.counter.Desk.Take` makes this")),
        "{unnamed:?}"
    );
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
    | @v ∈ item → i.kept' := v ∧ i.trouble' := none
    | refused { @slip } → i.trouble' := noted { slip = slip }
  )
  rule f_none must when i.id = none then i.trouble' := none ∧ i.kept' := none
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
    let steps = [
        StepsCode::Breaks.declared(),
        StepsCode::Undecided.declared(),
    ];
    (findings(&Design::load(text)).into_iter())
        .filter(|(code, _)| steps.contains(code))
        .collect()
}

/// Why a rule that reads the answer of a call that its body does not make is not decided.
const UNMADE: &str =
    "it reads what a call of `a.Shelf.Get` gave, and the step does not make that call";

/// The one finding of `text` about `r_fetches`, beside those that say of `fetch` and of each
/// definition that calls it that its rule reads a call that `fetch` does not make.
fn of_the_step(text: &str) -> (&'static DeclaredCode, String) {
    let (unmade, mut found): (Vec<_>, Vec<_>) = (steps_found(text).into_iter())
        .partition(|(_, said)| said.contains(" can all hold where it is called: "));
    // Both turn on one rule of `fetch`, so they are one finding there.
    let [(code, said)] = unmade.as_slice() else {
        panic!("one finding at the rule that reads the call, not {unmade:#?}");
    };
    assert_eq!(*code, StepsCode::Undecided.declared(), "{said}");
    assert_eq!(said.matches(UNMADE).count(), 2, "{said}");
    assert_eq!(found.len(), 1, "{found:#?}");
    found.remove(0)
}

#[test]
fn a_rule_of_a_call_reads_an_unmade_calls_answer_as_any_value_and_a_break_says_so() {
    let (code, said) = of_the_step(SHELF);
    assert_eq!(code, StepsCode::Breaks.declared(), "{said}");
    let any = format!("the rule `a.fetch.f_by_id` of a call holds for any value: {UNMADE}");
    assert!(said.ends_with(&any), "{said}");
}

#[test]
fn a_rule_over_the_step_that_reads_an_unmade_calls_answer_is_undecided_and_names_the_call() {
    let text = SHELF.replace(
        "then (input.id ≠ none ⇒ Shelf.Get)",
        "then (input.id = none ∨ Shelf.Get(ref { id = 7 }).answer is refused)",
    );
    let (code, said) = of_the_step(&text);
    assert_eq!(code, StepsCode::Undecided.declared(), "{said}");
    assert!(said.ends_with(UNMADE), "{said}");
}

#[test]
fn a_rule_of_a_call_that_names_the_call_makes_it() {
    let text = SHELF.replace(
        "then (\n    match Shelf.Get",
        "then Shelf.Get(ref { id = id }) ∧ (\n    match Shelf.Get",
    );
    assert_ne!(text, SHELF);
    assert_eq!(steps_found(&text), Vec::new());
}
