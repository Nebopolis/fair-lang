//! What a session across a step answers: the rules a step keeps, a place
//! still meeting what its type asks after the step, and whether the
//! step's calls state anything. What the step says is given the domain on
//! the first of these: the rules the machine is held to before it, the
//! laws of every step, and for each event it takes the state it leaves,
//! its guard, the rules of the calls it makes and where it goes.

use std::rc::Rc;

use fair_lang_base::Rational;
use fair_syntax::NodeRef;

use crate::limit::Limit;
use crate::moment::Moment;
use fair_names::symbols::{AnswerId, Callable, Doer, Group as _, OpId, RuleId};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, Promised, kind};
use fair_sema::model::handles::{
    DefinitionRefinement, Graded as _, Kept, MachineRef, Refinement, StepGuard, StepRef,
    StepTaking, Stepping,
};
use fair_sema::model::machine::{Asked, Event, HeldWhen};
use fair_sema::model::place::Place;
use fair_sema::model::start::Start;
use fair_sema::term::Contract;
use fair_terms::{CallRef, Callee, LocalRef, Logic, Passed, PlaceRef, ReadBy, TermRef};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::{Common, Interim, NoValue};

use super::atom::{Atom, AtomOf, Run, Site};
use super::case::Case;
use super::handles::{DeferredAction, Entity, Given, GivenOf, HeldRule, Why};
use super::laws::Defined;
use super::machine::{guard_why, opened_rule};
use super::parts::is_of_members;
use super::plan::{Made, Planned, StepPlan};
use super::precondition::{CallCheck, CallIndex, CallRule, post_of};
use super::readback::ReadBack;
use super::session::{
    Across, BoundLocals, CallReading, Instance, Interpreting, Layer, LocalBound, MadeAt, Meaning,
    Meant, Opening, Opens, Session, Standing, StepGiven, Truthful, TypesAre,
};
use super::theory::{Readout, Theory, World};
use super::truths::{self, both, either, then};

/// One event a step takes: that it is taken on it, and the rules of the
/// calls it makes.
pub(super) struct Taking<'m, W: Theory<'m>> {
    pub(super) event: Event,
    pub(super) holds: W::Truth,
    pub(super) calls: Vec<Called<'m, W>>,
}

/// The rule of an effect at one call: its parameters bound as the call's
/// frame binds them, between the moments of the call.
pub(super) struct Called<'m, W: Theory<'m>> {
    pub(super) rule: RuleId,
    pub(super) run: Run,
    /// What each type parameter the rule reads stands for.
    types: TypesAre<'m, W>,
    pub(super) bound: BoundLocals<'m, W>,
    pub(super) moments: (Moment, Moment),
}

/// What one argument of a call gives its parameter.
pub(super) struct Argued<'m, W: Theory<'m>> {
    pub(super) value: Meaning<'m, W>,
    pub(super) place: Option<Atom>,
}

impl<'m, W: Theory<'m>> Clone for Argued<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> Argued<'m, W> {
    pub(super) fn bound(&self) -> Result<LocalBound<'m, W>, Why> {
        todo!()
    }
}

/// A call after the target call in a precondition check, kept in case the
/// target call reads a step-wide call predicate.
struct LaterCall<'m, W: World<'m>> {
    callee: Callee,
    rules: &'m [RuleId],
    argued: Vec<Argued<'m, W>>,
    arg_types: Vec<TyId>,
    site: Site,
    moments: (Moment, Moment),
    types: TypesAre<'m, W>,
}

fn count_nested_calls(nested: &[Made<'_>]) -> usize {
    todo!()
}

fn passed_locals<'m, W: Theory<'m>>(
    given_at: &[Passed],
    op: OpId,
    locals: &[LocalRef<'m>],
    answered: Option<LocalRef<'m>>,
) -> BoundLocals<'m, W> {
    todo!()
}

fn combine_event_asks<'m, W: World<'m>>(
    mut event_asks: Vec<(W::Truth, Option<Truthful<'m, W>>)>,
    w: &mut W,
) -> Option<Truthful<'m, W>> {
    todo!()
}

/// Controls whether step taking assumes every call or stops to extract one
/// call's precondition without assuming that call's rules.
enum CallStop<'m, W: World<'m>> {
    /// Assume every call's rules across the step.
    All,
    /// Assume calls strictly before `target`, extract `target`'s precondition,
    /// and record calls after `target` only for step-wide made-call reads.
    At {
        target: CallIndex,
        next_direct: usize,
        recording: bool,
        target_from: Option<Moment>,
        extracted: Option<Result<Option<W::Truth>, Why>>,
        later: Vec<LaterCall<'m, W>>,
    },
}

/// What each part a step says is given as, with its truth.
pub(super) type Parts<'m, W> = Vec<(GivenOf, Truthful<'m, W>)>;

/// Binds the `result` of the rule `contract` of the call `site` to what the
/// call gives.
pub(super) fn bind_result<'m, W: Theory<'m>>(
    contract: Contract<'m>,
    site: &Site,
    bound: &mut BoundLocals<'m, W>,
) {
    todo!()
}

/// What the inputs and `answer` of the rule `contract` stand for across a
/// step that takes an op: what the step takes, and what it answers.
pub(super) fn taken_op<'m, W: Theory<'m>>(
    step: StepRef<'m>,
    contract: Contract<'m>,
) -> BoundLocals<'m, W> {
    todo!()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The run's taking of the step: the truth of its event by its guard,
    /// and, where `calls`, the rule of each call it makes, as the call
    /// binds it, each a part whose truth [`Self::called_truth`] gives. The
    /// run takes the first event known to hold; where none is, the event
    /// is false and the only part.
    pub(super) fn taking_calls(
        &mut self,
        calls: bool,
        w: &mut W,
    ) -> (W::Truth, Vec<Called<'m, W>>) {
        todo!()
    }

    /// Reads the active event and recorded calls after the step has already
    /// been initialized (either full via `ensure_taking` or prefix via
    /// `call_precondition`).
    pub(super) fn taking_calls_ready(
        &self,
        calls: bool,
        w: &mut W,
    ) -> (W::Truth, Vec<Called<'m, W>>) {
        todo!()
    }

    /// The truth of the rule of one call the run's taking makes.
    pub(super) fn called_truth(&mut self, called: Called<'m, W>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// Gives the domain what the step says, on the first entry only.
    pub(super) fn ensure_taking(&mut self, w: &mut W) {
        todo!()
    }

    /// Initializes the step up to `check` (assuming held state invariants,
    /// step laws, step left/guard, and calls strictly before `check`), then
    /// extracts and returns `check`'s pre-state obligation, or `None` when
    /// `check`'s rules impose no non-trivial precondition.
    pub(super) fn call_precondition(
        &mut self,
        check: &CallCheck<'m>,
        w: &mut W,
    ) -> Option<W::Truth> {
        todo!()
    }

    fn init_step(&mut self, cursor: &mut CallStop<'m, W>, w: &mut W) -> Option<Truthful<'m, W>> {
        todo!()
    }

    /// Gives each law of every step that reads a place something else reads,
    /// another such law included.
    pub(super) fn assume_step_laws_read(&mut self, w: &mut W) {
        todo!()
    }

    /// Whether something read so far reads a place that `law` does, or may.
    fn is_read_beside(&self, law: TermRef<'m>) -> bool {
        todo!()
    }

    /// Gives each law std or the design states of every step, such as
    /// that time does not go back, that `picks` takes.
    fn assume_step_laws(&mut self, picks: fn(&Self, TermRef<'m>) -> bool, w: &mut W) {
        todo!()
    }

    /// How many calls the step has made.
    fn made_len(&self) -> usize {
        todo!()
    }

    /// The truths that say which of `count` events a step takes, each
    /// where it takes several: one whole number among them.
    fn event_tags(&mut self, count: usize, at: NodeRef, w: &mut W) -> Vec<Option<W::Truth>> {
        todo!()
    }

    /// Gives what the plan says: a machine's step's, for each event it
    /// takes, or a definition's call's.
    fn take(
        &mut self,
        plan: &StepPlan<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, Option<Truthful<'m, W>>) {
        todo!()
    }

    /// Gives what one call of the writing definition `answer` of `op` says,
    /// as the step of its op: the rules of each call of its `do` list, its
    /// own rules across the call, and the rules of each call those name,
    /// with what a call passes in place of its parameters and `answer` what
    /// it answers.
    fn take_definition(
        &mut self,
        plan: &StepPlan<'m>,
        answer: Declared<'m, kind::Answer>,
        op: OpId,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Taking<'m, W>, Option<Truthful<'m, W>>) {
        todo!()
    }

    fn finish_definition(
        &mut self,
        callee: Callee,
        given_at: &[Passed],
        op: OpId,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    fn definition_call_rules(
        &self,
        rules: &[RuleId],
        given_at: &[Passed],
        op: OpId,
        moments: (Moment, Moment),
    ) -> (Vec<CallRule<'m, W>>, Option<Why>) {
        todo!()
    }

    /// Gives what the machine's step says, for each event it takes: the
    /// state it leaves, its guard, the rules of each call it makes, and
    /// where it goes.
    fn take_step(
        &mut self,
        plan: &StepPlan<'m>,
        step: StepRef<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, Option<Truthful<'m, W>>) {
        todo!()
    }

    fn finish_step_event(
        &mut self,
        step: StepRef<'m>,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    fn has_waiting_made_reads(&self) -> bool {
        todo!()
    }

    fn atom_count(&self) -> usize {
        todo!()
    }

    fn has_unkept_atoms_since(&self, before_atoms: usize, target_from: Moment) -> bool {
        todo!()
    }

    fn register_later_calls(
        &mut self,
        later: Vec<LaterCall<'m, W>>,
        target_from: Option<Moment>,
        w: &mut W,
    ) -> bool {
        todo!()
    }

    /// Takes what the step says of each event as given: the parts of the
    /// one event, or that some event's parts hold.
    fn assume_events(&mut self, mut whole: Vec<Parts<'m, W>>, w: &mut W) {
        todo!()
    }

    /// That the state after the step is one its target names.
    fn step_goes(&mut self, step: StepRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That the op's answer equals the step's `gives` expression, where one is stated.
    fn step_answers(&mut self, step: StepRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// The guard of `step` on `event` in the frame on top. A step no case
    /// takes is taken where no case is: that is not said, so the goal is
    /// asked of more states, never fewer.
    fn step_guard(&mut self, step: StepRef<'m>, event: Event, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That no case takes `event` from the state before the step.
    fn untaken_by(&mut self, machine: MachineRef<'m>, event: Event, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// The meaning of each argument of `call`, a call of a `do` list, read at
    /// the moment it is made.
    pub(super) fn made_args(
        &mut self,
        call: CallRef<'m>,
        (from, to): (Moment, Moment),
        w: &mut W,
    ) -> Result<Vec<Argued<'m, W>>, Why> {
        todo!()
    }

    /// Adds what the call `made` says to `parts`: what each call of its
    /// `do` list says, then its effect's rules, each relating the moment it
    /// is made at to the moment it leaves.
    fn made_call(
        &mut self,
        plan: &StepPlan<'m>,
        made: &Made<'m>,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    /// Tells a run's case, where it finds what the step leaves, what the rule
    /// `contract` of a call the step makes says of it in the frame headed
    /// `head` that binds `bound`.
    pub(super) fn find_left(
        &mut self,
        contract: Contract<'m>,
        (head, bound): (&Opening<'m, W>, &BoundLocals<'m, W>),
        w: &mut W,
    ) {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "recording a failed call forwards the call metadata, error, parts, and cursor"
    )]
    fn made_call_failed(
        &mut self,
        made: &Made<'m>,
        args: Vec<Meaning<'m, W>>,
        arg_types: Vec<TyId>,
        site: Site,
        why: Why,
        parts: &mut Parts<'m, W>,
        cursor: &mut CallStop<'m, W>,
    ) {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "descending into a callee's nested do calls forwards the caller frame, plan, and cursor"
    )]
    fn made_nested_calls(
        &mut self,
        plan: &StepPlan<'m>,
        made: &Made<'m>,
        doer: Doer,
        argued_ok: &[Argued<'m, W>],
        types: &TypesAre<'m, W>,
        (from, to): (Moment, Moment),
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "intercepting a call for precondition extraction needs the call details and cursor"
    )]
    fn intercept_made_call(
        &mut self,
        made: &Made<'m>,
        argued_ok: &[Argued<'m, W>],
        args: &[Meaning<'m, W>],
        arg_types: &[TyId],
        site: &Site,
        (from, to): (Moment, Moment),
        types: &TypesAre<'m, W>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> bool {
        todo!()
    }

    /// That the machine `step` names moves the instance `argued` names
    /// from `from` to `to` as its cases on the event do: each state goes to
    /// a target of a case that takes it, and stays where none does.
    fn stepped(
        &mut self,
        step: fair_sema::model::effects::StepOf,
        argued: Option<&Argued<'m, W>>,
        (from, to): (Moment, Moment),
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives what the op a call on a value reads holds of the call, where a
    /// step makes it: each rule of the op's contract, with `this` and
    /// `input` what the call is given, read before and after it, and
    /// `answer` its result, each a rule of the call in `calls`; the
    /// provider's definition where one gives a value and the call `term` is
    /// read; and, through the interface, each refinement the call leaves
    /// true of a place it writes.
    pub(super) fn answered(
        &mut self,
        (callee, term, site): (Callee, Option<TermRef<'_>>, &Site),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        (from, to): (Moment, Moment),
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        w: &mut W,
    ) {
        todo!()
    }

    /// A frame of the rule `contract` of the op the call `site` makes on a
    /// value, from `now` to `to`: `this` and its inputs are what the call is
    /// given, and `answer` is what it gives. A call that names `definition`
    /// is given a value of the provider.
    pub(super) fn op_rule_frame(
        &mut self,
        (contract, definition): (Contract<'m>, Option<AnswerId>),
        (site, argued, types): (&Site, &[Argued<'m, W>], &TypesAre<'m, W>),
        (now, to): (Moment, Moment),
        w: &mut W,
    ) -> Result<(Opening<'m, W>, BoundLocals<'m, W>), Why> {
        todo!()
    }

    /// What `stands` for a value of the provider that states the definition
    /// `answer`, read as a value of its interface, of the type `to`.
    fn as_interface(
        &mut self,
        stands: LocalBound<'m, W>,
        (answer, to): (AnswerId, TyId),
        w: &mut W,
    ) -> Result<LocalBound<'m, W>, Why> {
        todo!()
    }

    /// Gives each refinement a call of the writing op `op` through its
    /// interface leaves true of a place it writes, as the call leaves it,
    /// which each definition of the op is asked to leave true.
    fn left_typed(
        &mut self,
        (callee, op): (Callee, OpId),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        (from, to): (Moment, Moment),
        at: NodeRef,
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    /// A frame of a body the call `site` reads, from `now` to `to`, with
    /// each of its parameter `locals` bound to its argument: to the place it
    /// names where it names one, else its value.
    pub(super) fn callee_frame_of(
        &self,
        site: &Site,
        locals: &[LocalRef<'m>],
        argued: &[Argued<'m, W>],
        (now, to): (Moment, Moment),
    ) -> Result<(Opening<'m, W>, BoundLocals<'m, W>), Why> {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Whether a call the step makes states anything: a rule of its
    /// effect, a rule that serves its op, or a call a rule of those names.
    pub(super) fn states_calls(&mut self, w: &mut W) -> bool {
        todo!()
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// Initializes the step up to `check` (assuming held state invariants,
    /// step laws, step left/guard, and calls strictly before `check`), then
    /// extracts and returns `check`'s pre-state obligation, or `None` when
    /// `check`'s rules impose no non-trivial precondition.
    pub fn call_precondition(&mut self, check: &CallCheck<'m>, w: &mut W) -> Option<W::Truth> {
        todo!()
    }

    /// Whether a call the step makes states anything: a rule of its
    /// effect, a rule that serves its op, or a call a rule of those names.
    pub fn states_calls(&mut self, w: &mut W) -> bool {
        todo!()
    }

    /// Every call site of this step whose rules may impose a precondition.
    #[must_use]
    pub fn call_checks(&self) -> Vec<CallCheck<'m>> {
        todo!()
    }
}

/// Whether an event takes an occasion, with whether what a rule states holds
/// then: none where the occasion does not name the event.
type Occurs<T> = Option<(T, T)>;

impl<'m, W: World<'m>, H: Stepping<'m>> Interpreting<'m, W, Across<'m, H>> {
    /// Whether the step takes the occasion of `contract`, which names steps,
    /// and whether each of `now`, terms the rule states, holds across it then.
    pub(super) fn occasion(
        &mut self,
        contract: Contract<'m>,
        now: &[TermRef<'m>],
        w: &mut W,
    ) -> (W::Truth, W::Truth) {
        todo!()
    }

    /// Whether `step`, taken on `event`, takes the occasion of `contract`,
    /// with whether each of `now` holds across it: none where the occasion
    /// does not name the event.
    fn occasion_on(
        &mut self,
        contract: Contract<'m>,
        (step, event): (StepRef<'m>, Event),
        now: &[TermRef<'m>],
        w: &mut W,
    ) -> Result<Occurs<W::Truth>, Why> {
        todo!()
    }
}

impl<'m, W: World<'m>, H: Kept<'m>> Interpreting<'m, W, Across<'m, H>> {
    /// Where the rule it was opened from serves the op the step takes, so
    /// the step states it, the given it was given as; none where it serves
    /// none.
    pub fn serves(&mut self, w: &mut W) -> Option<Given<'m>> {
        todo!()
    }

    /// That the step keeps the rule it was opened from.
    pub fn keeps(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }

    /// That the rule `contract` holds, between `moments`, of any one of the many
    /// instances of the machine `of` there is once the step is taken.
    fn kept_of_any(
        &mut self,
        (of, contract): (MachineRef<'m>, Contract<'m>),
        moments: (Moment, Option<Moment>),
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    fn kept_after(&mut self, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Promised<'m>>> {
    /// That the call of the definition keeps the rule of its op the session
    /// was opened from, with `this` and its input what the call is given and
    /// `answer` what it answers.
    pub fn keeps_op(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }

    fn op_rule_after(&mut self, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, StepRef<'m>>> {
    /// That the step keeps `limit` where it and each of `assumed` held
    /// before it. A limit that does not read is not assumed.
    pub fn keeps_limit(&mut self, limit: &Limit<'m>, assumed: &[Limit<'m>], w: &mut W) -> W::Truth {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That `limit` holds before any step, none where it does not read.
    pub(crate) fn limit_held(&mut self, limit: &Limit<'m>, w: &mut W) -> Option<W::Truth> {
        todo!()
    }

    /// What the machine's state holds at `moment`.
    fn state_meant(
        &mut self,
        machine: MachineRef<'m>,
        moment: Moment,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That the machine's state at `moment` is one `step` leaves.
    fn state_left(&mut self, step: StepRef<'m>, moment: Moment, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That `limit` holds at `moment`, its guard's names read of its
    /// machine's instance: where each of its conditions holds, and its
    /// machine is in a state its step leaves where it holds only there, its
    /// count is at most its most.
    fn limit_at(&mut self, limit: &Limit<'m>, moment: Moment, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Refinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as the step leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, DefinitionRefinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as one call of the definition leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That the part of `place`, of the type `ty`, that `ask` names meets
    /// its refinement as the step leaves it.
    fn left_meets(
        &mut self,
        (place, ty): (&Place, Option<TyId>),
        ask: &Ask,
        at: NodeRef,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }
}

impl<'m, W: World<'m>, Over: Standing<'m> + Clone> Interpreting<'m, W, Over> {
    /// Checks whether all deferred state rules of the step's machine can hold
    /// alongside a candidate model, activating violated or conflicting rules
    /// (and the deferred collection-replacement axiom when needed). Returns
    /// `Ok(true)` when rules were activated and the domain should re-solve, or
    /// `Ok(false)` when every deferred rule is satisfied.
    ///
    /// # Errors
    /// Propagates any error from reading the candidate model or probing unknown rules.
    pub fn refine_deferred<E>(
        &mut self,
        w: &mut W,
        read_model: impl FnOnce(
            &Self,
            &W,
            &mut dyn FnMut(&mut ReadBack<'_, 'm, W, Over>),
        ) -> Result<(), E>,
        prepare_probe: impl FnOnce(&mut W),
        finish_probe: impl FnOnce(
            &Self,
            &mut W,
            Vec<(HeldRule<'m>, W::Truth)>,
        ) -> Result<DeferredAction<'m>, E>,
    ) -> Result<bool, E> {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The instance the bare names of the rule `contract` opens read: that
    /// of the machine it stands under, and else the frame's.
    pub(super) fn standing_of(&self, contract: Contract<'_>) -> Instance<'m, W> {
        todo!()
    }

    /// The rule `contract` opens in the frame headed `head` that binds
    /// `bound`: its `when` implies its `then`.
    pub(super) fn rule_in(
        &mut self,
        contract: Contract<'m>,
        (head, bound): (Opening<'m, W>, BoundLocals<'m, W>),
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives the domain every state rule of the step's machine held back
    /// until a model needs it: what a domain that seeks no model reads.
    pub fn give_deferred(&mut self, w: &mut W) {
        todo!()
    }

    /// The truth of a deferred state rule at the moment before the step.
    pub(super) fn held_rule_truth(&mut self, rule: HeldRule<'m>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// That the rule of a state `rule` holds before any step: of any one of the
    /// many instances of its machine, where none of them takes the step.
    fn rule_before(&mut self, rule: HeldRule<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That the rule of a state `contract` holds, before any step, of any one
    /// of the many instances of the machine `of` there is.
    fn before_of_any(
        &mut self,
        of: MachineRef<'m>,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the rule of a state `contract` holds, before any step, of each of
    /// the many instances of the machine `of` there is.
    fn before_of_every(
        &mut self,
        of: MachineRef<'m>,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That `holds_of` says so, before any step, of each of the many instances
    /// of the machine `of` there is.
    fn of_each_instance(
        &mut self,
        of: MachineRef<'m>,
        holds_of: impl Fn(&mut Self, Meant<'m, W>, &mut W) -> Truthful<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives the domain that each machine `start` says is in an initial state
    /// before any step, as is each instance of one that runs many, and the
    /// instances it has there. Then that its rules hold, the last at once.
    pub fn starts(&mut self, start: &Start<'m>, w: &mut W) {
        todo!()
    }

    /// That `machine` is in an initial state before any step, as is each
    /// instance of one that runs many.
    fn in_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That the one instance of `machine` a step is asked of is in an initial
    /// state before any step.
    fn one_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// Whether the state `held` is an initial one of `machine`.
    fn is_initial(
        &mut self,
        machine: MachineRef<'m>,
        held: &Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Whether the rule `rule` of a state holds before any step, as what is
    /// stated of the calls it reads allows.
    pub(super) fn state_rule(&mut self, rule: RuleId, w: &mut W) -> W::Truth {
        todo!()
    }

    /// Whether `term` of the rule `contract` holds before any step, as what is
    /// stated of the calls it reads allows.
    pub(super) fn state_term(
        &mut self,
        contract: Contract<'m>,
        term: TermRef<'m>,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    /// Assumes the deferred state rules `rules` before the step and drops them
    /// from the pending list.
    pub(super) fn activate_held(&mut self, rules: &[HeldRule<'m>], w: &mut W) {
        todo!()
    }

    /// Emits the collection-replacement axiom now if the step deferred it.
    pub(super) fn activate_replaced(&mut self, w: &mut W) {
        todo!()
    }

    /// Lowers the deferred state rules `rules` in a temporary scope without
    /// modifying the active session's atoms, fresh-variable cache, or law set.
    /// Returns each lowered rule and whether any rule read the machine's
    /// collection (in which case membership of the stepping instance before the
    /// step is assumed into the caller's temporary domain scope).
    pub(super) fn probe_pending_held(
        &mut self,
        rules: &[HeldRule<'m>],
        w: &mut W,
    ) -> (Vec<(HeldRule<'m>, W::Truth)>, bool) {
        todo!()
    }

    /// Emits `step_replaced` once any active atom reads the machine's
    /// collection.
    fn assume_replaced_if_read(&mut self, w: &mut W) {
        todo!()
    }

    /// That the stepping instance belongs to the machine's collection before
    /// the step, used when probing deferred state rules over the collection.
    fn step_replaced_before(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// That the collection `machine` runs over holds, at `moment`, what the
    /// place `one` holds before the step.
    fn is_member(
        &mut self,
        machine: MachineRef<'m>,
        (one, moment): (&Place, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the collection `machine` runs over, `each` of the type `ty`, holds
    /// the instance before the step, and after it holds what the calls left at
    /// `called` without the instance.
    fn step_removed(
        &mut self,
        machine: MachineRef<'m>,
        (each, ty): (&Place, TyId),
        called: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the collection the machine runs over holds the instance before
    /// the step and once its calls are made, and after it holds the instance as
    /// the step leaves it in its place, with every other member as the calls
    /// left it.
    fn step_replaced(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }
}
