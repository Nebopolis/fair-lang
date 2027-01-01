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
use fair_sema::model::handles::{
    Kept, MachineRef, Refinement, StepGuard, StepRef, StepTaking, Stepping,
};
use fair_sema::model::lifespan::EndStep;
use fair_sema::model::machine::{Asked, Event, HeldWhen};
use fair_sema::model::place::Place;
use fair_sema::model::start::{GivenIn, Start};
use fair_sema::term::Contract;
use fair_terms::{CallRef, Callee, LocalRef, Passed, PlaceRef, ReadBy, StepMade, TermRef};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::{Common, Interim, NoValue};

use super::atom::{Atom, AtomOf, Run, Site};
use super::calls::interface_of;
use super::case::Case;
use super::gave::OfCall;
use super::handles::{DeferredAction, Entity, Given, GivenOf, HeldRule, Why};
use super::laws::Defined;
use super::machine::{guard_why, opened_rule};
use super::outcome::{Asks, Beside, Outcome, Typing};
use super::parts::{is_of_members, unread};
use super::plan::{Made, Planned, StepPlan};
use super::precondition::{CallCheck, CallIndex, CallRule};
use super::readback::ReadBack;
use super::session::{
    Across, BoundLocals, CallReading, Instance, Interpreting, Layer, LocalBound, MadeAt, Meaning,
    Meant, Opening, Opens, Session, Standing, StepGiven, Truthful, TypesAre,
};
use super::theory::{Readout, Theory, World};
use super::truths::{self, both, either, is_known, then};

mod end;
mod lone;
pub(crate) mod settle;

/// One event a step takes: that it is taken on it, and the rules of the
/// calls it makes. A call of an effect alone takes none.
pub(super) struct Taking<'m, W: Theory<'m>> {
    pub(super) event: Option<Event>,
    pub(super) holds: W::Truth,
    pub(super) calls: Vec<Called<'m, W>>,
}

/// The rule of an effect at one call: its parameters bound as the call's
/// frame binds them, between the moments of the call.
pub(super) struct Called<'m, W: Theory<'m>> {
    pub(super) rule: RuleId,
    /// What it is given to the domain as.
    pub(super) given: GivenOf,
    pub(super) run: Run,
    /// What each type parameter the rule reads stands for.
    pub(super) types: TypesAre<'m, W>,
    pub(super) bound: BoundLocals<'m, W>,
    pub(super) moments: (Moment, Moment),
    /// Which call each of its reads of what one gave is of.
    pub(super) gave_of: OfCall,
    /// Override for the frame's `instance`, set for calls inside receiver hops.
    pub(super) instance: Option<Place>,
}

impl<'m, W: Theory<'m>> Clone for Called<'m, W> {
    fn clone(&self) -> Self {
        Called {
            rule: self.rule,
            given: self.given,
            run: self.run.clone(),
            types: self.types.clone(),
            bound: self.bound.clone(),
            moments: self.moments,
            gave_of: self.gave_of.clone(),
            instance: self.instance.clone(),
        }
    }
}

/// What one argument of a call gives its parameter.
pub(super) struct Argued<'m, W: Theory<'m>> {
    pub(super) value: Meaning<'m, W>,
    pub(super) place: Option<Atom>,
    pub(super) omitted: Option<Atom>,
}

impl<'m, W: Theory<'m>> Clone for Argued<'m, W> {
    fn clone(&self) -> Self {
        Argued {
            value: self.value.clone(),
            place: self.place.clone(),
            omitted: self.omitted.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> Argued<'m, W> {
    pub(super) fn bound(&self) -> Result<LocalBound<'m, W>, Why> {
        match (&self.place, &self.omitted, &self.value) {
            (Some(atom), _, _) | (None, Some(atom), _) => Ok(LocalBound::Place(atom.clone())),
            (None, None, Ok(value)) => Ok(LocalBound::Value(value.clone())),
            (None, None, Err(why)) => Err(why.clone()),
        }
    }
}

/// A call after the target call in a precondition check, kept in case the
/// target call reads a step-wide call predicate.
struct LaterCall<'m, W: World<'m>> {
    callee: Callee,
    rules: Vec<RuleId>,
    argued: Vec<Argued<'m, W>>,
    arg_types: Vec<TyId>,
    site: Site,
    moments: (Moment, Moment),
    types: TypesAre<'m, W>,
}

fn count_nested_calls(nested: &[Made<'_>]) -> usize {
    nested
        .iter()
        .map(|one| 1 + count_nested_calls(&one.nested))
        .sum()
}

/// What the rules of the call asked about ask, or why they do not read.
type CallAsked<'m, W> = Result<Vec<Asks<<W as Theory<'m>>::Truth>>, Why>;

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
        extracted: CallAsked<'m, W>,
        later: Vec<LaterCall<'m, W>>,
    },
}

impl<'m, W: World<'m>> CallStop<'m, W> {
    /// Whether it stops before each call of the step.
    const fn is_before_all(&self) -> bool {
        matches!(
            self,
            CallStop::At {
                target: CallIndex::Before,
                ..
            }
        )
    }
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
    if let Some(local) = contract.result() {
        bound.push((local, LocalBound::Place(site.result())));
    }
}

/// What `this`, the inputs and `answer` of the rule `contract` stand for across
/// a step that takes an op: what serves it, what the step takes, and what it
/// answers.
pub(super) fn taken_op<'m, W: Theory<'m>>(
    op: Option<OpId>,
    contract: Contract<'m>,
) -> BoundLocals<'m, W> {
    let Some(op) = op else {
        return Vec::new();
    };
    let ans = contract.answering();
    let mut bound: BoundLocals<'m, W> = ans
        .inputs
        .into_iter()
        .enumerate()
        .filter_map(|(index, local)| {
            Some((
                local?,
                LocalBound::Place(Atom::of(AtomOf::OpArg(op, index))),
            ))
        })
        .collect();
    // What serves the op is one value, the same in each rule of the step.
    if let Some(this) = ans.this {
        let serves = Atom::held(&Place::passed(Passed::Answering), Moment::Before);
        bound.push((this, LocalBound::Place(serves)));
    }
    if let Some(answer) = ans.answer {
        bound.push((answer, LocalBound::Place(Atom::of(AtomOf::Answer(op)))));
    }
    bound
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
        self.ensure_taking(w);
        self.taking_calls_ready(calls, w)
    }

    /// Reads the active event and recorded calls after the step has already
    /// been initialized (either full via `ensure_taking` or prefix via
    /// `call_precondition`).
    pub(super) fn taking_calls_ready(
        &self,
        calls: bool,
        w: &mut W,
    ) -> (W::Truth, Vec<Called<'m, W>>) {
        let taken = (self.given.takings().iter())
            .find(|one| matches!(w.answered_truth(&one.holds), Readout::Known(true)))
            .map(|one| {
                let called = one.calls.iter().filter(|_| calls).cloned().collect();
                (one.holds.clone(), called)
            });
        taken.unwrap_or_else(|| (w.truth_of(false), Vec::new()))
    }

    /// The truth of the rule of one call the run's taking makes.
    pub(super) fn called_truth(&mut self, called: Called<'m, W>, w: &mut W) -> W::Truth {
        let (now, next) = called.moments;
        let kept = opened_rule(self.model, called.rule).and_then(|contract| {
            let mut head = Opening {
                run: called.run,
                types: called.types,
                gave_of: called.gave_of,
                ..self.head().over(Opens::Callee, (now, Some(next)))
            };
            if let Some(instance) = called.instance {
                head.instance = instance.into();
            }
            self.rule_in(contract, (head, called.bound), w)
        });
        self.truth_or_failed(kept, w)
    }

    /// Gives the domain what the step says, on the first entry only.
    pub(super) fn ensure_taking(&mut self, w: &mut W) {
        if !matches!(self.given, StepGiven::Before) {
            return;
        }
        let mut cursor = CallStop::All;
        let _ = self.whole(w, |s, w| s.init_step(&mut cursor, w));
    }

    /// Initializes the step up to `check` (assuming held state invariants,
    /// step laws, step left/guard, and calls strictly before `check`), then
    /// gives what the rules `check` is of ask there.
    pub(super) fn call_asked(&mut self, check: &CallCheck<'m>, w: &mut W) -> CallAsked<'m, W> {
        let was_recording = self.recording;
        self.recording = false;
        let mut cursor = CallStop::At {
            target: check.index,
            next_direct: 0,
            recording: was_recording,
            extracted: Ok(Vec::new()),
            later: Vec::new(),
        };
        let asked = self.init_step(&mut cursor, w);
        self.recording = was_recording;
        asked
    }

    fn init_step(&mut self, cursor: &mut CallStop<'m, W>, w: &mut W) -> CallAsked<'m, W> {
        let Some(plan) = self.plan() else {
            return Ok(Vec::new());
        };
        self.given = StepGiven::Taking(Vec::new());
        let symbols = self.model.signed().names().symbols();
        let mut held: Vec<RuleId> = match &plan.of {
            Planned::Step(step) => step.machine().state_rules().collect(),
            Planned::Lone(lone) => lone.before().collect(),
            Planned::End(end) => end.before().collect(),
            Planned::Settle(settle) => {
                let mut rules = settle.root.before_rules();
                for hop in &settle.hops {
                    rules.extend(hop.receiver.state_rules());
                }
                rules.retain(|&id| id != settle.rule.id());
                rules
            }
        };
        held.retain(|&id| self.sees_rule(id));
        held.sort_by_key(|a| symbols.path(a.symbol()));
        held.dedup();
        self.pending_held = held.iter().map(|id| HeldRule::new(*id)).collect();
        let of_every = |id| Some(HeldRule::of_every(id, plan.given_of_every(id)?));
        self.pending_held
            .extend(held.into_iter().filter_map(of_every));
        self.pending_replaced = plan.replaces;
        let was_recording = self.recording;
        self.recording = false;
        // A run gives those that say something of what its steps read, once it
        // knows what that is.
        if !self.in_run() {
            self.assume_step_laws(|_, _| true, w);
        }
        self.recording = was_recording;
        let (taking, asked) = match &plan.of {
            Planned::Step(step) => self.take_step(&plan, *step, None, cursor, w),
            Planned::Lone(lone) => {
                let (taking, asked) = self.take_lone(&plan, *lone, None, cursor, w);
                (vec![taking], asked)
            }
            Planned::End(end) => self.take_end(&plan, *end, cursor, w),
            Planned::Settle(settle) => (self.take_settle(&plan, settle, w), Ok(Vec::new())),
        };
        // Each read of a call made that waited is tied to every call now.
        let waiting = match std::mem::replace(&mut self.given, StepGiven::Taken(taking)) {
            StepGiven::Taking(waiting) => waiting,
            StepGiven::Before | StepGiven::Taken(_) => Vec::new(),
        };
        for read in waiting {
            self.tie_made_read(&read, w);
        }
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.give_stays(w);
        self.recording = was_recording;
        asked
    }

    /// Gives each law of every step that reads a place something else reads,
    /// another such law included.
    pub(super) fn assume_step_laws_read(&mut self, w: &mut W) {
        loop {
            let had = self.atom_count();
            self.assume_step_laws(Self::is_read_beside, w);
            if self.atom_count() == had {
                return;
            }
        }
    }

    /// Whether something read so far reads a place that `law` does, or may.
    fn is_read_beside(&self, law: TermRef<'m>) -> bool {
        let reads = law.reads();
        if reads.all.is_some() || !reads.calls.is_empty() {
            return true;
        }
        let is_read = |place: &PlaceRef<'m>| {
            let of = self.place_at(place, Moment::Before);
            let of = of.and_then(|atom| Some(atom.held_at()?.0));
            of.is_none_or(|root| {
                let atoms = self.layers().flat_map(|layer| &layer.atoms);
                let mut roots = atoms.filter_map(|(atom, ..)| Some(atom.held_at()?.0));
                roots.any(|one| one == root)
            })
        };
        reads.places.iter().chain(&reads.after).any(is_read)
    }

    /// Gives each law std or the design states of every step, such as
    /// that time does not go back, that `picks` takes.
    fn assume_step_laws(&mut self, picks: fn(&Self, TermRef<'m>) -> bool, w: &mut W) {
        let layer: &'m Modelled = self.model;
        let within = self.within;
        for law in within.laws().steps() {
            let Some(callable) = layer.bodies().sound(*law) else {
                continue;
            };
            let root = callable.root();
            if !picks(self, root) {
                continue;
            }
            let head = self
                .head()
                .over(Opens::Goal, (Moment::Before, Some(Moment::After)));
            // A law the step does not read gives it nothing, and no goal rests on it.
            if let Ok(holds) = self.framed(head, Vec::new(), |session| session.truth_term(root, w))
            {
                let given = Given::new(GivenOf::Law(Defined::Stated(*law)), None, self.model);
                self.assume(Ok(holds), given, w);
            }
        }
    }

    /// How many calls the step has made.
    fn made_len(&self) -> usize {
        self.layers().map(|layer| layer.made.len()).sum()
    }

    /// The truths that say which of `count` events a step takes, each
    /// where it takes several: one whole number among them.
    fn event_tags(&mut self, count: usize, at: NodeRef, w: &mut W) -> Vec<Option<W::Truth>> {
        if count < 2 {
            return vec![None; count];
        }
        let sort = w.int_sort();
        let atom = Atom::of(AtomOf::Taken);
        let entity = Entity::new(atom.clone(), true, None, (at, None));
        let Ok(var) = self.once(
            |memo| &mut memo.fresh,
            atom,
            |_, w| Ok::<_, std::convert::Infallible>(w.fresh(&sort, entity)),
            w,
        );
        let mut tags = Vec::with_capacity(count);
        for nth in (0_i128..).take(count) {
            let nth = w.number(Rational::from(nth), &sort);
            tags.push(w.equal(var.clone(), nth, &sort));
        }
        let one = truths::any(tags.clone(), w);
        let given = Given::new(GivenOf::Step, None, self.model);
        w.assume(one, given);
        tags.into_iter().map(Some).collect()
    }

    /// Opens a serving rule `rule` for a mid-step cut, binds its locals via `bind`,
    /// and returns `(bound, guard)` where `guard` is the rule's `when` truth (if any).
    fn served_cut_binding(
        &mut self,
        rule: RuleId,
        bind: impl FnOnce(&Self, Contract<'m>) -> BoundLocals<'m, W>,
        w: &mut W,
    ) -> (BoundLocals<'m, W>, Option<Truthful<'m, W>>) {
        match opened_rule(self.model, rule) {
            Ok(contract) => {
                let bound = bind(self, contract);
                let guard = contract.when().map(|when| {
                    let head = self.head().over(Opens::Goal, (Moment::Before, None));
                    self.framed(head, bound.clone(), |s| s.truth_term(when, w))
                });
                (bound, guard)
            }
            Err(why) => (Vec::new(), Some(Err(why))),
        }
    }

    /// Gives what the machine's step says, for each event it takes: the
    /// state it leaves, its guard, the rules of each call it makes, and
    /// where it goes (or, when `end` is `Some`, the lifespan ending there).
    fn take_step(
        &mut self,
        plan: &StepPlan<'m>,
        step: StepRef<'m>,
        end: Option<EndStep<'m>>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        self.take_step_between(
            plan,
            &plan.calls,
            plan.served_rule,
            step,
            end,
            (Moment::Before, Moment::After),
            None,
            false,
            cursor,
            w,
        )
    }

    fn selected_events(
        &self,
        step: StepRef<'m>,
        only_event: Option<Event>,
        only_own: bool,
    ) -> Result<Vec<fair_sema::model::machine::StepTake>, Why> {
        let events = step.on_events().map_err(|why| Why::Error(why.clone()))?;
        let taken = self.case.as_ref().and_then(Case::event);
        Ok(if let Some(ev) = only_event {
            events.iter().filter(|t| t.taken == ev).copied().collect()
        } else if only_own {
            let own = step.own_events(self.within.waits());
            events
                .iter()
                .filter(|t| own.contains(&t.taken))
                .copied()
                .collect()
        } else if let Some(one) = taken.and_then(|nth| events.get(nth)) {
            vec![*one]
        } else {
            events.to_vec()
        })
    }

    /// Gives what `step` says between `start` and `end_at`, optionally restricted
    /// to `only_event` or non-sent-only events (`only_own`).
    #[expect(
        clippy::too_many_arguments,
        reason = "parameterizes take_step across arbitrary stage moments and event filters"
    )]
    fn take_step_between(
        &mut self,
        plan: &StepPlan<'m>,
        stage_calls: &[Made<'m>],
        served_rule: Option<RuleId>,
        step: StepRef<'m>,
        end: Option<EndStep<'m>>,
        (start, end_at): (Moment, Moment),
        only_event: Option<Event>,
        only_own: bool,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        let events = match self.selected_events(step, only_event, only_own) {
            Ok(events) => events,
            Err(why) => {
                let given = Given::new(GivenOf::Step, None, self.model);
                self.assume(Err(why.clone()), given, w);
                return (Vec::new(), Err(why));
            }
        };
        let mut each = Vec::with_capacity(events.len());
        let mut whole = Vec::with_capacity(events.len());
        let mut asked = Ok(Vec::new());
        let tags = self.event_tags(events.len(), step.at(), w);
        let read_before = self.innermost().atoms.len();
        for (take, tag) in events.iter().zip(tags) {
            if let CallStop::At {
                next_direct, later, ..
            } = cursor
            {
                *next_direct = 0;
                later.clear();
                self.innermost_mut().atoms.truncate(read_before);
            }
            let left = if self.in_run() && step.serves_op() {
                Ok(w.truth_of(true))
            } else {
                self.state_left(step, start, w)
            };
            let mut parts: Parts<'m, W> = vec![(GivenOf::Step, left.clone())];
            let mut taken: Vec<Truthful<'m, W>> = vec![left];
            taken.extend(tag.clone().map(Ok));
            let mut calls = Vec::new();
            let bound = match served_rule {
                Some(rule) => {
                    let (bound, guard) =
                        self.served_cut_binding(rule, |_, c| taken_op(step.event_op(), c), w);
                    if let Some(holds) = guard {
                        taken.push(holds.clone());
                        parts.push((GivenOf::Step, holds));
                    }
                    bound
                }
                None => Vec::new(),
            };
            let goal = Opening {
                gave_of: OfCall::first(),
                ..(self.head()).over(Opens::Goal, (start, Some(end_at)))
            };
            let first = self.made_len();
            self.framed(goal, bound, |session| {
                session.run_step_event_body(
                    plan,
                    stage_calls,
                    step,
                    end,
                    (take.guard, tag.clone()),
                    (start, end_at),
                    (&mut taken, &mut parts, &mut calls),
                    cursor,
                    w,
                );
            });
            if end.is_none() {
                self.close_step_event_at(
                    step,
                    events.len(),
                    first,
                    end_at,
                    &taken,
                    &mut parts,
                    cursor,
                    w,
                );
            }
            let holds = truths::all(taken.into_iter().filter_map(Result::ok).collect(), w);
            if let CallStop::At { extracted, .. } = cursor {
                let of_event = std::mem::replace(extracted, Ok(Vec::new()));
                asked = asked.and_then(|mut asked| {
                    asked.extend(of_event?.into_iter().map(|one| Asks {
                        holds: then(holds.clone(), &one.holds, w),
                        ..one
                    }));
                    Ok(asked)
                });
            }
            each.push(Taking {
                event: Some(end.map_or(take.taken, |end| end.event())),
                holds,
                calls,
            });
            whole.push((tag, parts));
        }
        self.assume_events(whole, w);
        (each, asked)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "runs the guard, calls, and finish phase for one event of a step"
    )]
    fn run_step_event_body(
        &mut self,
        plan: &StepPlan<'m>,
        stage_calls: &[Made<'m>],
        step: StepRef<'m>,
        end: Option<EndStep<'m>>,
        (guard_event, tag): (Event, Option<W::Truth>),
        (start, end_at): (Moment, Moment),
        (taken, parts, calls): (
            &mut Vec<Truthful<'m, W>>,
            &mut Parts<'m, W>,
            &mut Vec<Called<'m, W>>,
        ),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        let guard = self.step_guard_at(step, guard_event, start, w);
        taken.push(guard.clone());
        parts.push((GivenOf::Step, guard));
        let made = if cursor.is_before_all() {
            &[]
        } else {
            stage_calls
        };
        let mut run = |session: &mut Self, w: &mut W| {
            for made in made {
                session.made_call(plan, made, (&mut *parts, &mut *calls), cursor, w);
            }
            if let Some(end) = end {
                let moments = (plan.before(end_at), end_at);
                session.finish_end_between(end, moments, (parts, calls), cursor, w);
            } else {
                let moments = (start, end_at);
                session.finish_step_event_between(step, moments, (parts, calls), cursor, w);
            }
        };
        match tag {
            Some(tag) => self.reached_by(truths::Reach::Opening(tag), w, run),
            None => run(self, w),
        }
    }

    /// Closes one non-cut event of `step`: tags made calls with the event truth
    /// when `step` takes several events, and adds its target state transition.
    #[expect(
        clippy::too_many_arguments,
        reason = "closes one event of take_step with its guard truths, made-call offset, end moment, and cursor"
    )]
    fn close_step_event_at(
        &mut self,
        step: StepRef<'m>,
        event_count: usize,
        first_made: usize,
        end_at: Moment,
        taken: &[Truthful<'m, W>],
        parts: &mut Parts<'m, W>,
        cursor: &CallStop<'m, W>,
        w: &mut W,
    ) {
        if event_count > 1 {
            let on: Vec<W::Truth> = taken.iter().filter_map(|part| part.clone().ok()).collect();
            let on = truths::all(on, w);
            let made = self.layers_mut().flat_map(|layer| layer.made.iter_mut());
            for made in made.skip(first_made) {
                let both: Vec<W::Truth> =
                    made.taken.take().into_iter().chain([on.clone()]).collect();
                made.taken = Some(truths::all(both, w));
            }
        }
        if matches!(cursor, CallStop::All) {
            parts.push((GivenOf::Step, self.step_goes_at(step, end_at, w)));
        }
    }

    fn finish_step_event_between(
        &mut self,
        step: StepRef<'m>,
        moments: (Moment, Moment),
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        match cursor {
            CallStop::All => {
                // The rules that serve an op state what its step does, and
                // each call they name is made.
                let doer = step.machine().doer();
                if step.serves_op() {
                    let ever = self
                        .model
                        .stated_by_rules(&doer, step.serves().chain(step.allows()).map(|r| r.id()));
                    self.note_moment_stated(moments.1, &ever);
                    let here = self.reached_here(w);
                    self.note_open_writes(moments.1, step.writes().raw(), &ever, &here);
                }
                let named = self.named_len();
                for rule in step.serves() {
                    let rule = rule.id();
                    let holds = opened_rule(self.model, rule).and_then(|contract| {
                        let bound = taken_op(step.event_op(), contract);
                        calls.push(Called {
                            rule,
                            given: GivenOf::Serves(rule),
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: bound.clone(),
                            moments,
                            gave_of: OfCall::first(),
                            instance: None,
                        });
                        let frame = self
                            .head()
                            .over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.find_left((rule, contract), (&frame, &bound), w);
                        self.rule_in(contract, (frame, bound), w)
                    });
                    if holds.is_err() {
                        self.note_unread_rules(moments.1, &doer, [rule]);
                    }
                    parts.push((GivenOf::Serves(rule), holds));
                }
                for rule in step.allows() {
                    match opened_rule(self.model, rule.id()) {
                        Ok(contract) => {
                            let frame = self
                                .head()
                                .over(Opens::Callee, (moments.0, Some(moments.1)));
                            let bound = taken_op(step.event_op(), contract);
                            let call_rule = self.rule_of_call((rule.id(), contract), frame, bound);
                            self.collect_may_rule(&call_rule, w);
                        }
                        Err(_) => self.note_unread_rules(moments.1, &doer, [rule.id()]),
                    }
                }
                self.named_calls(named, parts, w);
                if step.serves_op() {
                    let here = self.reached_here(w);
                    if step.moves() {
                        self.note_stated_place(
                            Atom::held(step.machine().state(), moments.1),
                            here.clone(),
                        );
                    }
                    if step.writes_member()
                        && let Some(each) = step.machine().collection()
                    {
                        self.note_stated_place(Atom::held(each, moments.1), here);
                    }
                }
                self.settle_gaves((parts, calls), w);
                let answers = self.step_answers(step, w);
                parts.push((GivenOf::Step, answers));
            }
            CallStop::At {
                target,
                recording,
                extracted,
                later: following,
                ..
            } => {
                self.settle_gaves((parts, calls), w);
                let nth = match target {
                    CallIndex::Before | CallIndex::Direct(_) => {
                        self.register_later_calls(std::mem::take(following), w);
                        return;
                    }
                    CallIndex::Own => None,
                    CallIndex::May(nth) => Some(*nth),
                };
                let was_recording = std::mem::replace(&mut self.recording, *recording);
                *extracted = self.served_asked(step, nth, w);
                self.recording = was_recording;
            }
        }
    }

    /// What the rules that say what `step` does on its op ask, or those with the outcome
    /// that the `nth` graded `may` states.
    fn served_asked(
        &mut self,
        step: StepRef<'m>,
        nth: Option<usize>,
        w: &mut W,
    ) -> CallAsked<'m, W> {
        let rule_of = |s: &Self, rule: RuleId| {
            let contract = opened_rule(s.model, rule)?;
            let moments = (Moment::Before, Some(Moment::After));
            let frame = s.head().over(Opens::Callee, moments);
            let bound = taken_op(step.event_op(), contract);
            Ok(s.rule_of_call((rule, contract), frame, bound))
        };
        let must = step.serves().map(|rule| rule_of(self, rule.id()));
        let must = must.collect::<Result<Vec<_>, Why>>()?;
        let may = step.allows().map(|rule| rule_of(self, rule.id()));
        let may = may.collect::<Result<Vec<_>, Why>>()?;
        let ever_stated = self.model.stated_by_rules(
            &step.machine().doer(),
            step.serves().chain(step.allows()).map(|r| r.id()),
        );
        let outcome = Outcome {
            to: Moment::After,
            otherwise: self.goes_first(step, w)?,
            typing: Typing::WrittenAgain,
            ever_stated,
        };
        let mut beside =
            |s: &mut Self, w: &mut W| vec![s.step_goes(step, w), s.step_answers(step, w)];
        self.own_asked((must, may), nth, outcome, &mut beside, w)
    }

    /// What `step` leaves and answers where no rule says it: the first state it goes to, and
    /// the answer it states.
    fn goes_first(&mut self, step: StepRef<'m>, w: &mut W) -> Result<Vec<(Atom, W::Value)>, Why> {
        let mut first = Vec::new();
        let set = step
            .target_states()
            .map_err(|why| Why::Error(why.clone()))?;
        let machine = step.machine();
        let to = set.and_then(|set| machine.states().find(|state| set.contains(*state)));
        if let Some(state) = to {
            let is = self.fin(state.id(), machine.state_ty())?;
            let is = self.value(is, w)?;
            first.push((Atom::held(machine.state(), Moment::After), is));
        }
        if let (Some(op), Some(term)) = (step.event_op(), step.answer()) {
            let value = self.meant(term, w)?;
            let value = self.value(value, w)?;
            first.push((Atom::of(AtomOf::Answer(op)), value));
        }
        Ok(first)
    }

    /// What `must`, the rules that say what the step does, ask, of which each of `may`
    /// states an outcome; or what those ask of the outcome that the `nth` of `may` states.
    fn own_asked(
        &mut self,
        (must, mut may): (Vec<CallRule<'m, W>>, Vec<CallRule<'m, W>>),
        nth: Option<usize>,
        outcome: Outcome<'m, W>,
        beside: Beside<'_, 'm, W>,
        w: &mut W,
    ) -> CallAsked<'m, W> {
        let Some(nth) = nth else {
            return self.call_asks((must, &may), outcome, beside, w);
        };
        let stated = may.swap_remove(nth);
        let mut given: Vec<Truthful<'m, W>> = (self.asked_before(&must, w).into_iter())
            .map(|one| one.holds)
            .collect();
        given.extend(self.allowed_where(&stated, w).transpose());
        for holds in given {
            let given = Given::new(GivenOf::Step, None, self.model);
            self.assume(holds, given, w);
        }
        let rules = std::iter::once(stated).chain(must).collect();
        let outcome = Outcome {
            typing: Typing::Every,
            ..outcome
        };
        self.outcome_stands(rules, outcome, beside, w)
    }

    fn atom_count(&self) -> usize {
        self.layers().map(|layer| layer.atoms.len()).sum()
    }

    /// Records each of `later` as made, where a rule read whether some call of the step is.
    fn register_later_calls(&mut self, later: Vec<LaterCall<'m, W>>, w: &mut W) {
        if !matches!(&self.given, StepGiven::Taking(waiting) if !waiting.is_empty()) {
            return;
        }
        for call in later {
            let args = call.argued.iter().map(|one| one.value.clone()).collect();
            let gives_at = self.gives_at(call.callee, &call.types).types;
            self.innermost_mut().made.push(MadeAt {
                callee: call.callee,
                taken: None,
                args,
                types: call.arg_types,
                gives_at,
                site: call.site.clone(),
            });
            if let Ok(rules) = self.build_call_rules(
                ((call.callee, &call.site), &call.rules),
                (&call.argued, &call.types),
                call.moments,
                w,
            ) {
                self.register_deterministic_made_calls(&rules, w);
            }
        }
    }

    /// Takes each part of what the step says of each event as given, where
    /// the event's tag holds if the step takes several. A step of no event is
    /// never taken.
    fn assume_events(&mut self, whole: Vec<(Option<W::Truth>, Parts<'m, W>)>, w: &mut W) {
        if whole.is_empty() {
            let never = w.truth_of(false);
            let given = Given::new(GivenOf::Step, None, self.model);
            self.assume(Ok(never), given, w);
        }
        for (tag, parts) in whole {
            for (of, part) in parts {
                let part = part.map(|holds| match &tag {
                    Some(tag) => then(tag.clone(), &holds, w),
                    None => holds,
                });
                let given = Given::new(of, None, self.model);
                self.assume(part, given, w);
            }
        }
    }

    /// That the state after the step is one its target names.
    fn step_goes(&mut self, step: StepRef<'m>, w: &mut W) -> Truthful<'m, W> {
        self.step_goes_at(step, Moment::After, w)
    }

    /// That the state at `end_at` is one `step`'s target names.
    fn step_goes_at(&mut self, step: StepRef<'m>, end_at: Moment, w: &mut W) -> Truthful<'m, W> {
        let at = step.at();
        let set = match step.target_states() {
            Ok(Some(set)) => set,
            Ok(None) => return Ok(w.truth_of(true)),
            Err(why) => return Err(Why::Error(why.clone())),
        };
        let after = self.state_meant(step.machine(), end_at, w)?;
        let mut any = Vec::new();
        for state in step.machine().states() {
            let is = self.fin(state.id(), after.ty)?;
            let is = self.equal(after.clone(), is, at, w)?;
            let named = self.in_states(set, state, at, w)?;
            any.push(both(is, &named, w));
        }
        Ok(truths::any(any, w))
    }

    /// That the op's answer equals the step's `gives` expression, where one is stated.
    fn step_answers(&mut self, step: StepRef<'m>, w: &mut W) -> Truthful<'m, W> {
        let (Some(op), Some(term)) = (step.event_op(), step.answer()) else {
            return Ok(w.truth_of(true));
        };
        let mut head = self.head().clone();
        head.gave_of = OfCall::Before(head.site(step.at()));
        let value = self.reheaded(head, |session| session.meant(term, w))?;
        let expected_ty = self
            .model
            .signed()
            .sigs()
            .of(op)
            .ok()
            .and_then(|sig| sig.result.as_ref().map(|r| r.ty))
            .unwrap_or(value.ty);
        let answer = self.atom(&Atom::of(AtomOf::Answer(op)), expected_ty, step.at(), w)?;
        self.equal(answer, value, step.at(), w)
    }

    /// The guard of `step` on `event` at `at_moment` in the frame on top.
    fn step_guard_at(
        &mut self,
        step: StepRef<'m>,
        event: Event,
        at_moment: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let guard = step.step_guard().map_err(guard_why)?;
        match guard {
            StepGuard::Case(case) => self.guard(step, case, event, w),
            StepGuard::Untaken => self.untaken_by_at(step.machine(), event, at_moment, w),
            StepGuard::Always => Ok(w.truth_of(true)),
        }
    }

    /// That no case takes `event` from the state at `at_moment`.
    pub(super) fn untaken_by_at(
        &mut self,
        machine: MachineRef<'m>,
        event: Event,
        at_moment: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = machine.at();
        let before = self.state_meant(machine, at_moment, w)?;
        let mut all = Vec::new();
        for state in machine.states() {
            let mut takers = state.on(event).takers().peekable();
            if takers.peek().is_none() {
                continue;
            }
            let is = self.fin(state.id(), before.ty)?;
            let is = self.equal(before.clone(), is, at, w)?;
            for taker in takers {
                let (taken, _) = self.pair_taken(taker, w)?;
                let not = w.not(taken);
                all.push(then(is.clone(), &not, w));
            }
        }
        Ok(truths::all(all, w))
    }

    /// Fresh arbitrary arguments for parameters a bare call omitted, starting
    /// after `given` arguments already read, paired with their resolved types.
    pub(super) fn omitted_args(
        &mut self,
        (callee, site, at): (Callee, &Site, NodeRef),
        types: &TypesAre<'m, W>,
        given: usize,
        w: &mut W,
    ) -> Result<Vec<(Argued<'m, W>, TyId)>, Why> {
        let sigs = self.model.signed().sigs();
        let passes = callee.passes(sigs).map_err(|why| Why::Error(why.clone()))?;
        if given >= passes.len() {
            return Ok(Vec::new());
        }
        let takes = callee
            .sig(sigs)
            .map_err(|why| Why::Error(why.clone()))?
            .takes(sigs);
        let skip = usize::from(matches!(passes.first(), Some(Passed::Answering)));
        let head = Opening {
            types: types.clone(),
            ..self.head().clone()
        };
        self.reheaded(head, |session| {
            let mut out = Vec::with_capacity(passes.len() - given);
            for (nth, passed) in passes.iter().enumerate().skip(given) {
                let Some(raw_ty) = nth.checked_sub(skip).and_then(|i| takes.get(i).copied()) else {
                    break;
                };
                let ty = session.resolved(raw_ty);
                let atom = Atom::of(AtomOf::CallArg(site.clone(), *passed));
                // A run gives a value to what is read of it alone.
                let value = if session.in_run() {
                    Err(Why::from(NoValue::State))
                } else {
                    session.atom(&atom, ty, at, w)
                };
                out.push((
                    Argued {
                        value,
                        place: None,
                        omitted: Some(atom),
                    },
                    ty,
                ));
            }
            Ok(out)
        })
    }

    /// The meaning of each argument of `call`, a call of a `do` list, read at
    /// the moment it is made, with arbitrary values for omitted parameters.
    pub(super) fn made_args(
        &mut self,
        call: CallRef<'m>,
        types: &TypesAre<'m, W>,
        (from, to): (Moment, Moment),
        w: &mut W,
    ) -> Result<(Vec<Argued<'m, W>>, Vec<TyId>), Why> {
        let layer: &'m Modelled = self.model;
        let params: Result<usize, Why> = match call.callee.passes(layer.signed().sigs()) {
            Ok(passes) => Ok(passes.len()),
            Err(why) => Err(Why::Error(why.clone())),
        };
        // The arguments are read at the moment the call is made.
        let head = self.head();
        let site = head.site(call.term.at());
        let moment = Opening {
            gave_of: OfCall::Before(site.clone()),
            ..head.over(Opens::Moment, (from, Some(to)))
        };
        self.framed(
            moment,
            Vec::new(),
            |session| -> Result<(Vec<Argued<'m, W>>, Vec<TyId>), Why> {
                let params = params?;
                let args = call.args();
                let mut argued = Vec::with_capacity(params);
                let mut arg_types = Vec::with_capacity(params);
                for arg in args.take(params) {
                    let place = arg
                        .place()
                        .and_then(|path| session.place_at(&path, Moment::Before));
                    // A run gives a value to what is read of it alone.
                    let value = if session.in_run() && place.is_some() {
                        Err(Why::from(NoValue::State))
                    } else {
                        session.meant(arg, w)
                    };
                    argued.push(Argued {
                        value,
                        place,
                        omitted: None,
                    });
                    arg_types.push(arg.ty());
                }
                let omitted = session.omitted_args(
                    (call.callee, &site, call.term.at()),
                    types,
                    argued.len(),
                    w,
                )?;
                for (one, ty) in omitted {
                    argued.push(one);
                    arg_types.push(ty);
                }
                Ok((argued, arg_types))
            },
        )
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
        let (from, to) = (plan.moment(made.from), plan.moment(made.to));
        let call = made.call;
        let term = call.term;
        let callee = call.callee;
        let at = term.at();
        let site = self.head().site(at);
        // The body of a generic one is read at the types the call gives.
        let doer = callee.doer();
        let types = self.call_types(callee, term);
        let argued = self.made_args(call, &types, (from, to), w);
        let (argued_ok, arg_types, args) = match argued {
            Ok((argued, arg_types)) => {
                let args: Vec<_> = argued.iter().map(|one| one.value.clone()).collect();
                (argued, arg_types, args)
            }
            Err(why) => {
                let arg_types = call.args().map(TermRef::ty).collect();
                self.made_call_failed(
                    made,
                    vec![Err(why.clone())],
                    arg_types,
                    site,
                    why,
                    parts,
                    cursor,
                );
                return;
            }
        };
        if let Some(doer) = doer
            && !made.nested.is_empty()
        {
            self.made_nested_calls(
                plan,
                made,
                doer,
                &argued_ok,
                &types,
                (from, to),
                (parts, calls),
                cursor,
                w,
            );
        }
        // A crash stops the step within it, so it says nothing of what it leaves.
        if !made.ends {
            return;
        }
        if self.intercept_made_call(
            made,
            &argued_ok,
            &args,
            &arg_types,
            &site,
            (from, to),
            &types,
            cursor,
            w,
        ) {
            return;
        }
        let gives_at = self.gives_at(callee, &types).types;
        self.innermost_mut().made.push(MadeAt {
            callee,
            taken: None,
            args,
            types: arg_types,
            gives_at,
            site: site.clone(),
        });
        self.made_call_rules(
            made,
            (&argued_ok, &types, &site),
            (from, to),
            (parts, calls),
            w,
        );
    }

    /// Assumes the rules, op contracts, `may` outcomes, and `step_of` of one call `made`.
    fn made_call_rules(
        &mut self,
        made: &Made<'m>,
        (argued_ok, types, site): (&[Argued<'m, W>], &TypesAre<'m, W>, &Site),
        (from, to): (Moment, Moment),
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        w: &mut W,
    ) {
        let layer: &'m Modelled = self.model;
        let term = made.call.term;
        let callee = made.call.callee;
        let at = term.at();
        let given = |rule: &RuleId| GivenOf::Rule(*rule, Some(at));
        let places: Vec<Option<Atom>> = argued_ok.iter().map(|one| one.place.clone()).collect();
        let mut writes = self.carry_reach(callee, at, &places, layer.footprint(callee).writes());
        if let Some(served) = self.served_call(callee) {
            writes.join(served.writes);
        }
        let here = self.reached_here(w);
        self.note_call_ends(to, (callee, at, &places), &writes, &here);
        let named = self.named_len();
        for rule in &made.rules {
            let holds = opened_rule(self.model, *rule).and_then(|contract| {
                let (head, bound) =
                    self.call_rule_frame(callee, contract, (site, argued_ok, types), (from, to))?;
                calls.push(Called {
                    rule: *rule,
                    given: given(rule),
                    run: head.run.clone(),
                    types: types.clone(),
                    bound: bound.clone(),
                    moments: (from, to),
                    gave_of: OfCall::first(),
                    instance: None,
                });
                self.find_left((*rule, contract), (&head, &bound), w);
                self.rule_in(contract, (head, bound), w)
            });
            if holds.is_err() {
                self.note_unread_call_rules(to, (callee, at, &places), [*rule]);
            }
            parts.push((given(rule), holds));
        }
        let call = (callee, Some(term), site);
        self.answered(
            call,
            (argued_ok, types),
            (from, to),
            (&mut *parts, calls),
            w,
        );
        self.named_calls(named, parts, w);
        let op_ok = match callee.stepped_on_value(layer.signed().sigs()) {
            Some((op, None)) => self.is_stated_at(interface_of(layer, op), types).is_ok(),
            _ => true,
        };
        let may_ids = self.may_rule_ids(callee);
        if op_ok {
            match self.build_may_rules((callee, site), (argued_ok, types), (from, to), w) {
                Ok(may) => {
                    for rule in &may {
                        self.collect_may_rule(rule, w);
                    }
                }
                Err(_) => self.note_unread_call_rules(to, (callee, at, &places), may_ids),
            }
        } else {
            self.note_unread_call_rules(to, (callee, at, &places), may_ids);
        }
        // An effect marked `step_of` does what its machine's step does.
        if let Some(step) = layer.footprint(callee).step() {
            let stepped = self.stepped(step, argued_ok.first(), (from, to), at, w);
            parts.push((GivenOf::Step, stepped));
            if let Some(Ok(model)) = layer.machine(step.machine)
                && let Some(place) = argued_ok.first().and_then(|one| one.place.as_ref())
            {
                self.note_stated_place(place.under(model.state().path()).at(to), here);
            }
        }
    }

    /// Tells a run's case, where it finds what the step leaves, what `rule`, which
    /// `contract` opens, of a call the step makes says of it in the frame headed
    /// `head` that binds `bound`.
    pub(super) fn find_left(
        &mut self,
        (rule, contract): (RuleId, Contract<'m>),
        (head, bound): (&Opening<'m, W>, &BoundLocals<'m, W>),
        w: &mut W,
    ) {
        let Some(case) = self.case.clone().filter(Case::finds) else {
            return;
        };
        let rule = self.rule_alone((rule, contract), head.clone(), bound.clone());
        let said = self.left_said(&rule, w);
        case.leaves(said);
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
        if let CallStop::At {
            target,
            next_direct,
            extracted,
            ..
        } = cursor
        {
            *next_direct += count_nested_calls(&made.nested);
            let my_idx = *next_direct;
            *next_direct += 1;
            if matches!(*target, CallIndex::Direct(k) if my_idx == k) {
                *extracted = Err(why);
            }
            return;
        }
        let (callee, at) = (made.call.callee, made.call.term.at());
        let types = self.call_types(callee, made.call.term);
        let gives_at = self.gives_at(callee, &types).types;
        self.innermost_mut().made.push(MadeAt {
            callee,
            taken: None,
            args,
            types: arg_types,
            gives_at,
            site,
        });
        parts.extend(
            made.rules
                .iter()
                .map(|rule| (GivenOf::Rule(*rule, Some(at)), Err(why.clone()))),
        );
        if !made.nested.is_empty() {
            parts.push((GivenOf::Step, Err(why)));
        }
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
        let nested = match self.model.bodies().open(doer) {
            // An effect with no body of its own makes no call to read.
            Ok(None) => Ok(()),
            Err(why) => Err(Why::Error(why.clone())),
            Ok(Some(opened)) => {
                let site = self.head().site(made.call.term.at());
                let framed = self.callee_frame_of(&site, &opened.params(), argued_ok, (from, to));
                framed.and_then(|(mut head, bound)| {
                    head.types.clone_from(types);
                    self.framed(head, bound, |session| {
                        for one in &made.nested {
                            session.made_call(plan, one, (&mut *parts, &mut *calls), cursor, w);
                        }
                        Ok(())
                    })
                })
            }
        };
        if let Err(why) = nested {
            parts.push((GivenOf::Step, Err(why)));
        }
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
        let CallStop::At {
            target,
            next_direct,
            recording,
            extracted,
            later,
        } = cursor
        else {
            return false;
        };
        let my_idx = *next_direct;
        *next_direct += 1;
        let CallIndex::Direct(k) = *target else {
            return false;
        };
        let callee = made.call.callee;
        if my_idx == k {
            let gives_at = self.gives_at(callee, types).types;
            self.innermost_mut().made.push(MadeAt {
                callee,
                taken: None,
                args: args.to_vec(),
                types: arg_types.to_vec(),
                gives_at,
                site: site.clone(),
            });
            let was_recording = std::mem::replace(&mut self.recording, *recording);
            *extracted = self.made_asked(made, (site, argued_ok, types), (from, to), w);
            self.recording = was_recording;
            return true;
        }
        if my_idx > k {
            later.push(LaterCall {
                callee,
                rules: made.rules.clone(),
                argued: argued_ok.to_vec(),
                arg_types: arg_types.to_vec(),
                site: site.clone(),
                moments: (from, to),
                types: types.clone(),
            });
            return true;
        }
        false
    }

    /// What the rules of the call `made` ask where it is made, at `site` and given `argued`.
    fn made_asked(
        &mut self,
        made: &Made<'m>,
        (site, argued, types): (&Site, &[Argued<'m, W>], &TypesAre<'m, W>),
        (from, to): (Moment, Moment),
        w: &mut W,
    ) -> CallAsked<'m, W> {
        let callee = made.call.callee;
        let footprint = self.model.footprint(callee);
        let (given, moments) = ((argued, types), (from, to));
        let must = self.rules_under((site, &made.rules), given, moments)?;
        let may = self.rules_under((site, footprint.allows()), given, moments)?;
        let step = footprint.step();
        let places: Vec<Option<Atom>> = argued.iter().map(|one| one.place.clone()).collect();
        let ever_stated = self.carried_stated(callee, site.at, &places);
        let outcome = Outcome {
            to,
            otherwise: match step {
                Some(step) => self.steps_first(step, argued.first(), moments, site.at, w)?,
                None => Vec::new(),
            },
            typing: Typing::WrittenAgain,
            ever_stated,
        };
        let at = site.at;
        let mut beside = |s: &mut Self, w: &mut W| {
            let stepped = step.map(|step| s.stepped(step, argued.first(), moments, at, w));
            stepped.into_iter().collect()
        };
        self.call_asks((must, &may), outcome, &mut beside, w)
    }

    /// The state that the machine `step` names leaves the instance `argued` names in, where
    /// no rule says it: the first that a case on the event goes to from the state before.
    fn steps_first(
        &mut self,
        step: fair_sema::model::effects::StepOf,
        argued: Option<&Argued<'m, W>>,
        (from, to): (Moment, Moment),
        at: NodeRef,
        w: &mut W,
    ) -> Result<Vec<(Atom, W::Value)>, Why> {
        let model = match self.model.machine(step.machine) {
            Some(Ok(model)) => model,
            Some(Err(why)) => return Err(Why::Error(why.clone())),
            None => return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
        };
        let Some(place) = argued.and_then(|one| one.place.as_ref()) else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let place = place.under(model.state().path());
        let ty = self.resolved(model.state_ty());
        let before = self.atom(&place.at(from), ty, at, w)?;
        let mut cases = Vec::new();
        for state in model.states() {
            let taker = state.on(Event::Variant(step.on)).takers().next();
            let Some(taker) = taker else { continue };
            let set = taker.step().target_states();
            let set = set.map_err(|why| Why::Error(why.clone()))?;
            let Some(goes) = set.and_then(|set| model.states().find(|to| set.contains(*to))) else {
                continue;
            };
            let was = self.fin(state.id(), ty)?;
            let was = self.equal(before.clone(), was, at, w)?;
            let goes = self.fin(goes.id(), ty)?;
            cases.push((was, self.value(goes, w)?));
        }
        cases.push((w.truth_of(true), self.value(before, w)?));
        let sort = self.sort_of(ty, w)?;
        Ok(vec![(place.at(to), w.choose(&sort, cases, true))])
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
        let layer: &'m Modelled = self.model;
        let model = match layer.machine(step.machine) {
            Some(Ok(model)) => model,
            Some(Err(why)) => return Err(Why::Error(why.clone())),
            None => return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
        };
        let Some(Some(place)) = argued.map(|one| one.place.as_ref()) else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let path = model.state().path();
        let ty = self.resolved(model.state_ty());
        let before = self.atom(&place.at(from).under(path), ty, at, w)?;
        let after = self.atom(&place.at(to).under(path), ty, at, w)?;
        let event = Event::Variant(step.on);
        let mut all = Vec::new();
        for state in model.states() {
            let is = self.fin(state.id(), ty)?;
            let was = self.equal(before.clone(), is, at, w)?;
            let takers: Vec<StepRef<'m>> = (state.on(event).takers())
                .map(|taker| taker.step())
                .collect();
            let mut goes = Vec::new();
            for taken in &takers {
                let set = match taken.target_states() {
                    Ok(set) => set,
                    Err(why) => return Err(Why::Error(why.clone())),
                };
                let Some(set) = set else {
                    goes.push(self.equal(after.clone(), before.clone(), at, w)?);
                    continue;
                };
                for target in model.states() {
                    let named = self.in_states(set, target, at, w)?;
                    let value = self.fin(target.id(), ty)?;
                    let there = self.equal(after.clone(), value, at, w)?;
                    goes.push(both(named, &there, w));
                }
                // A guarded case may not be taken, and the instance then stays.
                if matches!(taken.taking(), StepTaking::Guarded) {
                    goes.push(self.equal(after.clone(), before.clone(), at, w)?);
                }
            }
            if takers.is_empty() {
                goes.push(self.equal(after.clone(), before.clone(), at, w)?);
            }
            let goes = truths::any(goes, w);
            all.push(then(was, &goes, w));
        }
        Ok(truths::all(all, w))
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
        let layer: &'m Modelled = self.model;
        let at = site.at;
        let Some((op, definition)) = callee.stepped_on_value(layer.signed().sigs()) else {
            return;
        };
        if let (Some(term), Some(answer)) = (term, definition)
            && let Some(defined) = layer.bodies().sound(Callable::Answer(answer))
        {
            let root = defined.root();
            let bound: Result<BoundLocals<'m, W>, Why> = (defined.params().iter().zip(argued))
                .map(|(local, one)| Ok((*local, LocalBound::Value(one.value.clone()?))))
                .collect();
            let of = Callable::Answer(answer).into();
            let holds = bound.and_then(|bound| {
                self.call_frame((of, term), None, bound, |session| {
                    let value = session.meant(root, w)?;
                    let answered = session.atom(&site.result(), root.ty(), at, w)?;
                    session.equal(answered, value, at, w)
                })
            });
            parts.push((GivenOf::Contract(ReadBy::Answer(answer), at), holds));
        }
        let places: Vec<Option<Atom>> = argued.iter().map(|one| one.place.clone()).collect();
        for (rule, _) in self.model.promised(ReadBy::Op(op)) {
            let holds = opened_rule(self.model, rule).and_then(|contract| {
                // Where the definition is known, the rule is asked of this very call too.
                if definition.is_none() {
                    self.is_stated_at(interface_of(layer, op), types)?;
                }
                let (head, bound) = self.op_rule_frame(
                    (contract, definition),
                    (site, argued, types),
                    (from, to),
                    w,
                )?;
                calls.push(Called {
                    rule,
                    given: GivenOf::Rule(rule, Some(at)),
                    run: head.run.clone(),
                    types: types.clone(),
                    bound: bound.clone(),
                    moments: (from, to),
                    gave_of: OfCall::first(),
                    instance: None,
                });
                self.rule_in(contract, (head, bound), w)
            });
            if holds.is_err() {
                self.note_unread_call_rules(to, (callee, at, &places), [rule]);
            }
            parts.push((GivenOf::Rule(rule, Some(at)), holds));
        }
        if definition.is_none() {
            self.left_typed((callee, op), (argued, types), (from, to), at, parts, w);
        }
    }

    /// A frame of a rule `contract` of a call `callee` at `site`, from `now`
    /// to `to`: either a rule serving an op called over a flow, or a rule of
    /// an effect or definition.
    pub(super) fn call_rule_frame(
        &self,
        callee: Callee,
        contract: Contract<'m>,
        (site, argued, types): (&Site, &[Argued<'m, W>], &TypesAre<'m, W>),
        (now, to): (Moment, Moment),
    ) -> Result<(Opening<'m, W>, BoundLocals<'m, W>), Why> {
        let (mut head, bound) = if matches!(callee, Callee::Made(StepMade::Op(_))) {
            let head = self.head().over(Opens::Callee, (now, Some(to)));
            let rests = (self.rests_here(true), self.reaches);
            let head = head.of_call(site.clone()).resting(rests);
            let ans = contract.answering();
            let mut bound: BoundLocals<'m, W> = Vec::new();
            for (local, one) in ans.inputs.into_iter().zip(argued) {
                let stands = one.bound()?;
                if let Some(local) = local {
                    bound.push((local, stands));
                }
            }
            if let Some(answer) = ans.answer {
                bound.push((answer, LocalBound::Place(site.result())));
            }
            (head, bound)
        } else {
            let (head, mut bound) =
                self.callee_frame_of(site, &contract.params(), argued, (now, to))?;
            bind_result(contract, site, &mut bound);
            (head, bound)
        };
        head.types.clone_from(types);
        Ok((head, bound))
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
        let head = self.head().over(Opens::Callee, (now, Some(to)));
        let rests = (self.rests_here(true), self.reaches);
        let mut head = head.of_call(site.clone()).resting(rests);
        head.types.clone_from(types);
        let ans = contract.answering();
        let mut bound: BoundLocals<'m, W> = Vec::new();
        for (local, one) in std::iter::once(ans.this).chain(ans.inputs).zip(argued) {
            let stands = one.bound()?;
            let Some(local) = local else {
                continue;
            };
            let stands = match definition {
                Some(answer) if Some(local) == ans.this => {
                    self.framed(head.clone(), Vec::new(), |session| {
                        session.as_interface(stands, (answer, local.ty()), w)
                    })?
                }
                Some(_) | None => stands,
            };
            bound.push((local, stands));
        }
        if let Some(answer) = ans.answer {
            bound.push((answer, LocalBound::Place(site.result())));
        }
        Ok((head, bound))
    }

    /// What `stands` for a value of the provider that states the definition
    /// `answer`, read as a value of its interface, of the type `to`.
    pub(super) fn as_interface(
        &mut self,
        stands: LocalBound<'m, W>,
        (answer, to): (AnswerId, TyId),
        w: &mut W,
    ) -> Result<LocalBound<'m, W>, Why> {
        let signed = self.model.signed();
        let provision = signed.names().symbols().owner(answer);
        let provider = signed.sigs().of(provision).ok().map(|sig| sig.provider);
        let (Some(from), Some(by)) = (provider, signed.answering(answer)) else {
            return Err(Why::Unprovided(answer.symbol()));
        };
        Ok(match stands {
            LocalBound::Place(at) => LocalBound::Provided(at, from, Rc::new(by)),
            LocalBound::Value(value) => {
                LocalBound::Value(self.provided_value(value, &by, (from, to), w)?)
            }
            read @ LocalBound::Provided(..) => read,
        })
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
        let layer: &'m Modelled = self.model;
        let Ok(passes) = callee.passes(layer.signed().sigs()) else {
            return;
        };
        let kept = self.is_stated_at(interface_of(layer, op), types);
        for written in layer.written_refinements(op) {
            let (place, ty, ask) = (written.place(), written.ty(), written.ask());
            // Each argument stands where the call passes it.
            let nth = passes
                .iter()
                .position(|one| Place::passed(*one).root() == place.root());
            let Some(Some(given)) = nth.and_then(|nth| argued.get(nth)).map(|one| &one.place)
            else {
                continue;
            };
            let left = given.under(place.path()).at(to);
            let mut head = self.head().over(Opens::Callee, (from, Some(to)));
            head.types.clone_from(types);
            self.framed(head, Vec::new(), |session| {
                if session.refining.contains(&ask.refine) {
                    return;
                }
                let nested = is_of_members(&ask.path);
                let value = kept.clone();
                let value = value.and_then(|()| session.atom(&left, ty, at, w));
                let holds = value.and_then(|left| {
                    if nested {
                        w.nested_ask(|w| session.asked_at(left, ty, &ask.path, ask.refine, at, w))
                    } else {
                        session.asked_at(left, ty, &ask.path, ask.refine, at, w)
                    }
                });
                parts.push((GivenOf::Asks(ask.refine, nested), holds));
            });
        }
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
        let each = locals
            .iter()
            .zip(argued)
            .map(|(&local, one)| Ok((local, one.bound()?)));
        let bound = each.collect::<Result<BoundLocals<'m, W>, Why>>()?;
        let head = self.head().over(Opens::Callee, (now, Some(to)));
        let rests = (self.rests_here(true), self.reaches);
        Ok((head.of_call(site.clone()).resting(rests), bound))
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Whether a call the step makes states anything: a rule of its
    /// effect, a rule that serves its op, or a call a rule of those names.
    pub(super) fn states_calls(&mut self, w: &mut W) -> bool {
        self.ensure_taking(w);
        let calls = (self.given.takings().iter()).any(|one| !one.calls.is_empty());
        calls || self.layers().any(|layer| !layer.named.is_empty())
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// Initializes the step up to `check` (assuming held state invariants,
    /// step laws, step left/guard, and calls strictly before `check`), then
    /// gives that what the rules `check` is of ask there holds.
    pub fn call_precondition(&mut self, check: &CallCheck<'m>, w: &mut W) -> W::Truth {
        let asked = self.session.call_asked(check, w);
        let asked = asked.map(|asked| {
            let each = asked.into_iter().map(|one| one.holds).collect();
            truths::all(each, w)
        });
        self.session.truth_or_failed(asked, w)
    }

    /// Whether a call the step makes states anything: a rule of its
    /// effect, a rule that serves its op, or a call a rule of those names.
    pub fn states_calls(&mut self, w: &mut W) -> bool {
        self.session.states_calls(w)
    }

    /// For each event the step takes, that it is taken on it: true where it
    /// takes one alone, on which the givens have it taken.
    pub fn taken_on_each(&mut self, w: &mut W) -> Vec<W::Truth> {
        self.session.ensure_taking(w);
        match self.session.given.takings() {
            [] | [_] => vec![w.truth_of(true)],
            each => each.iter().map(|one| one.holds.clone()).collect(),
        }
    }

    /// Each question about the rules of the calls of this step, and of the step itself.
    #[must_use]
    pub fn call_checks(&self) -> Vec<CallCheck<'m>> {
        self.session.call_checks()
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
        self.ensure_taking(w);
        let step = Stepping::step(&self.over.of);
        let takings = self.given.takings().iter();
        let events: Vec<Event> = takings.filter_map(|one| one.event).collect();
        let (mut on, mut asks) = (Vec::new(), Vec::new());
        for event in events {
            let said = self.occasion_on(contract, (step, event), now, w);
            match said {
                Ok(None) => {}
                Ok(Some((holds, asked))) => {
                    asks.push(then(holds.clone(), &asked, w));
                    on.push(holds);
                }
                Err(why) => {
                    let failed = self.truth_or_failed(Err(why), w);
                    asks.push(failed.clone());
                    on.push(failed);
                }
            }
        }
        (truths::any(on, w), truths::all(asks, w))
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
        let mut bound = taken_op(step.event_op(), contract);
        let carried = match contract.asked(step.machine(), event) {
            Asked::No => return Ok(None),
            Asked::Plain => w.truth_of(true),
            Asked::Matching(pat) => {
                let (carried, binds) = self.event_fields(step, (pat, event), w)?;
                bound.extend(binds);
                carried
            }
        };
        let head = self.head();
        let head = Opening {
            instance: self.standing_of(contract),
            ..head.over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        self.framed(head, bound, |session| {
            let when = match contract.when() {
                Some(when) => session.truth_term(when, w)?,
                None => w.truth_of(true),
            };
            let occurs = both(carried, &when, w);
            let reach = truths::Reach::Opening(occurs.clone());
            let all = session.reached_by(reach, w, |s, w| {
                let all = now.iter().map(|term| s.truth_term(*term, w)).collect();
                truths::all_truthful(all, w)
            })?;
            Ok(Some((occurs, all)))
        })
    }
}

impl<'m, W: World<'m>, H: Kept<'m>> Interpreting<'m, W, Across<'m, H>> {
    /// Where the rule it was opened from serves the op the step takes, so
    /// the step states it, the given it was given as; none where it serves
    /// none.
    pub fn serves(&mut self, w: &mut W) -> Option<Given<'m>> {
        // The rules that serve the step are given with what the step says.
        self.ensure_taking(w);
        let id = self.over.of.rule().id();
        let mut serving = self.over.of.step().serves();
        serving
            .any(|one| one.id() == id)
            .then(|| Given::new(GivenOf::Serves(id), None, self.model))
    }

    /// That the step keeps the rule it was opened from.
    pub fn keeps(&mut self, w: &mut W) -> W::Truth {
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        let id = self.over.of.rule().id();
        if matches!(
            self.over.of.step().machine().held_when(id),
            Some(HeldWhen::State)
        ) {
            self.activate_held(&[HeldRule::new(id)], w);
        }
        self.recording = was_recording;
        let asked = self.kept_after(w);
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.give_stays(w);
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }

    fn kept_after(&mut self, w: &mut W) -> Truthful<'m, W> {
        let step = self.over.of.step();
        let id = self.over.of.rule().id();
        let Some(scope) = step.machine().held_when(id) else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let contract = opened_rule(self.model, id)?;
        let moments = (Moment::Before, Some(Moment::After));
        let any = step.asked_of_any(id);
        match (scope, any) {
            (HeldWhen::State, Some(of)) => {
                let op = step.event_op();
                return self.kept_of_any((of, contract), (Moment::After, None), op, w);
            }
            (HeldWhen::State, None) => {
                let goal = self.head().over(Opens::Goal, (Moment::After, None));
                return self.rule_in(contract, (goal, taken_op(step.event_op(), contract)), w);
            }
            (HeldWhen::Across(_), Some(of)) => {
                return self.kept_of_any((of, contract), moments, step.event_op(), w);
            }
            (HeldWhen::Across(_), None) => {}
        }
        // A rule on some events is asked where the step takes one of them,
        // and where it matches an event's fields, with what its pattern binds.
        let takings: Vec<(Event, W::Truth)> = (self.given.takings().iter())
            .filter_map(|one| Some((one.event?, one.holds.clone())))
            .collect();
        let (mut unpatterned, mut asks) = (Vec::new(), Vec::new());
        for (event, holds) in takings {
            match contract.asked(step.machine(), event) {
                Asked::No => {}
                Asked::Plain => unpatterned.push(holds),
                Asked::Matching(pat) => {
                    let (carried, binds) = self.event_fields(step, (pat, event), w)?;
                    let mut bound = taken_op(step.event_op(), contract);
                    bound.extend(binds);
                    let goal = self.head().over(Opens::Goal, moments);
                    let asked = self.rule_in(contract, (goal, bound), w)?;
                    asks.push(then(both(holds, &carried, w), &asked, w));
                }
            }
        }
        if !unpatterned.is_empty() || asks.is_empty() {
            let goal = self.head().over(Opens::Goal, moments);
            let asked = self.rule_in(contract, (goal, taken_op(step.event_op(), contract)), w)?;
            asks.push(then(truths::any(unpatterned, w), &asked, w));
        }
        Ok(truths::all(asks, w))
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, StepRef<'m>>> {
    /// That the step keeps `limit` where it and each of `assumed` held
    /// before it. A limit that does not read is not assumed.
    pub fn keeps_limit(&mut self, limit: &Limit<'m>, assumed: &[Limit<'m>], w: &mut W) -> W::Truth {
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        for held in assumed.iter().chain([limit]) {
            if let Ok(before) = self.limit_at(held, Moment::Before, w) {
                let given = Given::new(GivenOf::Step, None, self.model);
                self.assume(Ok(before), given, w);
            }
        }
        self.recording = was_recording;
        let asked = self.limit_at(limit, Moment::After, w);
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.give_stays(w);
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That the rule `contract` holds, between `moments`, of any one of the many
    /// instances of the machine `of` there is once the step, which takes `op`, is
    /// taken.
    fn kept_of_any(
        &mut self,
        (of, contract): (MachineRef<'m>, Contract<'m>),
        moments: (Moment, Option<Moment>),
        op: Option<OpId>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let one = of.any_member();
        let was_recording = self.recording;
        self.recording = false;
        // A run asks the rules of the states it stood in where it matters.
        if !self.in_run() {
            for id in of.state_rules() {
                let held = opened_rule(self.model, id)
                    .and_then(|rule| self.at_of_any(of, Moment::Before, rule, w));
                // A rule with no truth is asked where it stands.
                if held.is_ok() {
                    let given = Given::new(GivenOf::Rule(id, None), None, self.model);
                    self.assume(held, given, w);
                }
            }
        }
        let is = self.is_member(of, (&one, Moment::After), w);
        self.recording = was_recording;
        let is = is?;
        let head = Opening {
            instance: one.into(),
            ..self.head().over(Opens::Goal, moments)
        };
        let bound = taken_op(op, contract);
        let asked = self.framed(head, bound, |session| session.implied(contract, w))?;
        Ok(then(is, &asked, w))
    }

    /// That `limit` holds before any step, none where it does not read.
    pub(crate) fn limit_held(&mut self, limit: &Limit<'m>, w: &mut W) -> Option<W::Truth> {
        self.limit_at(limit, Moment::Before, w).ok()
    }

    /// What the machine's state holds at `moment`.
    fn state_meant(
        &mut self,
        machine: MachineRef<'m>,
        moment: Moment,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let atom = Atom::held(machine.state(), moment);
        self.atom(&atom, machine.state_ty(), machine.at(), w)
    }

    /// That the machine's state at `moment` is one `step` leaves.
    fn state_left(&mut self, step: StepRef<'m>, moment: Moment, w: &mut W) -> Truthful<'m, W> {
        let at = step.at();
        let held = self.state_meant(step.machine(), moment, w)?;
        let mut any = Vec::new();
        for state in step.machine().states() {
            let is = self.fin(state.id(), held.ty)?;
            let is = self.equal(held.clone(), is, at, w)?;
            let leaves = self.leaves(step, state, at, w)?;
            any.push(both(is, &leaves, w));
        }
        Ok(truths::any(any, w))
    }

    /// That `limit` holds at `moment`, its guard's names read of its
    /// machine's instance: where each of its conditions holds, and its
    /// machine is in a state its step leaves where it holds only there, its
    /// count is at most its most.
    fn limit_at(&mut self, limit: &Limit<'m>, moment: Moment, w: &mut W) -> Truthful<'m, W> {
        let Some((term, op, [left, right])) = limit.bound() else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let machine = limit.step().machine().declared().id();
        let head = Opening {
            instance: self.model.machine_instance(machine).into(),
            ..self.head().over(Opens::Goal, (moment, None))
        };
        self.framed(head, Vec::new(), |session| {
            let mut when = Vec::new();
            if limit.left() {
                when.push(session.state_left(limit.step(), moment, w)?);
            }
            for condition in limit.when() {
                when.push(session.truth_term(*condition, w)?);
            }
            let when = truths::all(when, w);
            let reach = truths::Reach::Opening(when.clone());
            let bound = session.reached_by(reach, w, |s, w| {
                if limit.inclusive() {
                    s.ordered_past(op, left, right, w)
                } else {
                    s.ordered(term, op, left, right, w)?.into_truth(w)
                }
            })?;
            Ok(then(when, &bound, w))
        })
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Refinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as the step leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        let step = self.over.of.step();
        let (place, ask) = (self.over.of.place().clone(), self.over.of.ask().clone());
        let ty = step.machine().place_ty(&place);
        self.left_meets((&place, ty), &ask, step.at(), w)
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Each rule of the calls the step makes, as one of its call.
    fn called_rules(&self) -> Result<Vec<CallRule<'m, W>>, Why> {
        let calls = (self.given.takings().iter()).flat_map(|taking| &taking.calls);
        let each = calls.map(|called| {
            let contract = opened_rule(self.model, called.rule)?;
            let (now, next) = called.moments;
            let head = Opening {
                run: called.run.clone(),
                types: called.types.clone(),
                ..self.head().over(Opens::Callee, (now, Some(next)))
            };
            Ok(self.rule_of_call((called.rule, contract), head, called.bound.clone()))
        });
        each.collect()
    }

    /// That the part of `place`, of the type `ty`, that `ask` names meets its refinement as the
    /// step leaves it, where some rule says what that is.
    fn left_meets(
        &mut self,
        (place, ty): (&Place, Option<TyId>),
        ask: &Ask,
        at: NodeRef,
        w: &mut W,
    ) -> W::Truth {
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        let rules = self.called_rules();
        let said = self.said_where(place, rules, w);
        self.recording = was_recording;
        if is_known(&said, false, w) {
            return w.truth_of(true);
        }
        let asked = ty
            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))
            .and_then(|ty| {
                let value = self.atom(&Atom::held(place, Moment::After), ty, at, w)?;
                self.asked_at(value, ty, &ask.path, ask.refine, at, w)
            });
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.give_stays(w);
        self.recording = was_recording;
        self.truth_or_failed(asked.map(|holds| then(said, &holds, w)), w)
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
        if self.pending_held.is_empty() {
            return Ok(false);
        }
        let pending = self.pending_held.clone();
        let mut violated = Vec::new();
        let mut unknown = Vec::new();
        read_model(self, w, &mut |read| {
            for &rule in &pending {
                match read.held_rule(rule) {
                    Ok(true) => {}
                    Ok(false) => violated.push(rule),
                    Err(_) => unknown.push(rule),
                }
            }
        })?;
        if !violated.is_empty() {
            // One the instance asked of breaks says more than that some one does.
            if violated.iter().any(|rule| rule.every().is_none()) {
                violated.retain(|rule| rule.every().is_none());
            }
            self.activate_held(&violated, w);
            return Ok(true);
        }
        if unknown.is_empty() {
            return Ok(false);
        }
        prepare_probe(w);
        let (lowered, reads_collection) = self.probe_pending_held(&unknown, w);
        match finish_probe(self, w, lowered)? {
            DeferredAction::Satisfied => Ok(false),
            DeferredAction::Activate(rules) => {
                self.activate_held(&rules, w);
                Ok(true)
            }
            DeferredAction::ActivateWithReplaced(rules) => {
                self.activate_held(&rules, w);
                if reads_collection {
                    self.activate_replaced(w);
                }
                Ok(true)
            }
            DeferredAction::ActivateReplacedOrAll => {
                if reads_collection && self.pending_replaced {
                    self.activate_replaced(w);
                } else {
                    self.activate_held(&unknown, w);
                }
                Ok(true)
            }
            DeferredAction::ActivateAll => {
                self.activate_held(&unknown, w);
                if reads_collection {
                    self.activate_replaced(w);
                }
                Ok(true)
            }
        }
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The instance the bare names of the rule `contract` opens read: that
    /// of the machine it stands under, and else the frame's.
    pub(super) fn standing_of(&self, contract: Contract<'_>) -> Instance<'m, W> {
        if let Some(machine) = self.model.rule_machine(contract) {
            return self.model.machine_instance(machine).into();
        }
        self.head().instance.clone()
    }

    /// The rule `contract` opens in the frame headed `head` that binds
    /// `bound`: its `when` implies its `then`.
    pub(super) fn rule_in(
        &mut self,
        contract: Contract<'m>,
        (head, bound): (Opening<'m, W>, BoundLocals<'m, W>),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let instance = self.standing_of(contract);
        let mut head = Opening { instance, ..head };
        if let Some(doer) = contract.doer().filter(|doer| self.model.lists_calls(*doer)) {
            head.reading = CallReading::Listed(doer);
        }
        self.framed(head, bound, |session| session.implied(contract, w))
    }

    /// Gives the domain every state rule of the step's machine held back
    /// until a model needs it: what a domain that seeks no model reads.
    pub fn give_deferred(&mut self, w: &mut W) {
        let held = self.pending_held.clone();
        self.activate_held(&held, w);
    }

    /// The truth of a deferred state rule at the moment before the step.
    pub(super) fn held_rule_truth(&mut self, rule: HeldRule<'m>, w: &mut W) -> W::Truth {
        let holds = self.rule_before(rule, w);
        self.truth_or_failed(holds, w)
    }

    /// That the rule of a state `rule` holds at `moment`: of any one of the
    /// many instances of its machine, where none of them takes the step.
    pub(super) fn held_rule_at(
        &mut self,
        rule: HeldRule<'m>,
        moment: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let contract = opened_rule(self.model, rule.id())?;
        if let Some(of) = rule.every() {
            return self.at_of_every(of, moment, contract, w);
        }
        let plan = self.plan();
        if let Some(of) = plan.and_then(|plan| plan.given_of_any(rule.id())) {
            return self.at_of_any(of, moment, contract, w);
        }
        let goal = self.head().over(Opens::Goal, (moment, None));
        self.rule_in(contract, (goal, Vec::new()), w)
    }

    /// That the rule of a state `rule` holds before any step.
    fn rule_before(&mut self, rule: HeldRule<'m>, w: &mut W) -> Truthful<'m, W> {
        self.held_rule_at(rule, Moment::Before, w)
    }

    /// That the rule of a state `contract` holds, at `moment`, of any one
    /// of the many instances of the machine `of` there is.
    fn at_of_any(
        &mut self,
        of: MachineRef<'m>,
        moment: Moment,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let one = of.any_member();
        let was = self.is_member(of, (&one, moment), w)?;
        let head = Opening {
            instance: one.into(),
            ..self.head().over(Opens::Goal, (moment, None))
        };
        let holds = self.framed(head, Vec::new(), |session| session.implied(contract, w))?;
        Ok(then(was, &holds, w))
    }

    /// That the rule of a state `contract` holds, at `moment`, of each of
    /// the many instances of the machine `of` there is.
    fn at_of_every(
        &mut self,
        of: MachineRef<'m>,
        moment: Moment,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let holds_of = |s: &mut Self, one: Meant<'m, W>, w: &mut W| {
            let instance = Instance {
                place: of.any_member(),
                value: Some(one),
            };
            let head = Opening {
                instance,
                ..s.head().over(Opens::Callee, (moment, None))
            };
            s.framed(head, Vec::new(), |session| session.implied(contract, w))
        };
        self.of_each_instance_at(of, moment, holds_of, w)
    }

    /// That `holds_of` says so, at `moment`, of each of the many instances
    /// of the machine `of` there is.
    fn of_each_instance_at(
        &mut self,
        of: MachineRef<'m>,
        moment: Moment,
        holds_of: impl Fn(&mut Self, Meant<'m, W>, &mut W) -> Truthful<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = of.at();
        let (Some(each), Some(member)) = (of.collection(), of.instance_ty()) else {
            return Ok(w.truth_of(true));
        };
        let Some(ty) = of.place_ty(each) else {
            return Ok(w.truth_of(true));
        };
        let member = self.resolved(member);
        let collection = self.atom(&Atom::held(each, moment), ty, at, w)?;
        if let Some(known) = collection.known_members() {
            let mut all = Vec::with_capacity(known.len());
            for one in known {
                let one = Meant::known(Interim::from(one.clone()), member);
                all.push(holds_of(self, one, w)?);
            }
            return Ok(truths::all(all, w));
        }
        let over = self.over_whole(&collection, w)?;
        let scope = self.plain_scope(at);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, &[], w, |s, w| {
                let one = members
                    .first()
                    .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                let one = Meant::answer(one.clone(), member, w)?;
                holds_of(s, one, w)
            })
        };
        Ok(w.every(over, 1, &mut each))
    }

    /// Gives the domain that each machine `start` says is in an initial state
    /// before any step, as is each instance of one that runs many, and the
    /// instances it has there. Then that its rules hold, the last at once.
    pub fn starts(&mut self, start: &Start<'m>, w: &mut W) {
        let model = self.model;
        for machine in &start.there {
            let there = self.is_member(*machine, (&machine.doer(), Moment::Before), w);
            let first = self.one_initial(*machine, w);
            for given in [there, first] {
                self.assume(given, Given::new(GivenOf::Step, None, model), w);
            }
        }
        for machine in &start.first {
            let first = self.in_initial(*machine, w);
            self.assume(first, Given::new(GivenOf::Step, None, model), w);
        }
        let rules = HeldRule::at_start(start);
        self.pending_held.extend_from_slice(&rules);
        if let Some(asked) = rules.last() {
            self.activate_held(&[*asked], w);
        }
    }

    /// Holds the rules of `given` back until a model needs one, and states that
    /// one of its steps leaves the state, since a rule may hold in some states
    /// alone.
    pub(super) fn hold_where_given(&mut self, given: &GivenIn<'m>, w: &mut W) {
        self.pending_held = HeldRule::of_each(&given.rules, |of| given.machine == Some(of));
        if self.pending_held.is_empty() || given.steps.is_empty() {
            return;
        }
        let mut left = Vec::with_capacity(given.steps.len());
        for step in &given.steps {
            match self.state_left(*step, Moment::Before, w) {
                Ok(is_left) => left.push(is_left),
                // One whose states did not read is a finding of its own.
                Err(_) => return,
            }
        }
        let any = Ok(truths::any(left, w));
        self.assume(any, Given::new(GivenOf::Step, None, self.model), w);
    }

    /// That `machine` is in an initial state at `moment`, as is each
    /// instance of one that runs many.
    pub(super) fn in_initial_at(
        &mut self,
        machine: MachineRef<'m>,
        moment: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        if machine.collection().is_none() {
            return self.one_initial_at(machine, moment, w);
        }
        let of_one = |s: &mut Self, one: Meant<'m, W>, w: &mut W| {
            let mut held = one;
            for field in machine.state().path() {
                let holder = held.ty;
                held = s.carried_field(held, *field, holder, w)?;
            }
            s.is_initial(machine, &held, w)
        };
        self.of_each_instance_at(machine, moment, of_one, w)
    }

    /// That `machine` is in an initial state before any step, as is each
    /// instance of one that runs many.
    fn in_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        self.in_initial_at(machine, Moment::Before, w)
    }

    /// That the one instance of `machine` is in an initial state at `moment`.
    pub(super) fn one_initial_at(
        &mut self,
        machine: MachineRef<'m>,
        moment: Moment,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let held = self.state_meant(machine, moment, w)?;
        self.is_initial(machine, &held, w)
    }

    /// That the one instance of `machine` a step is asked of is in an initial
    /// state before any step.
    fn one_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        self.one_initial_at(machine, Moment::Before, w)
    }

    /// Whether the state `held` is an initial one of `machine`.
    fn is_initial(
        &mut self,
        machine: MachineRef<'m>,
        held: &Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let first = machine.initial_states();
        // One whose initial state did not read is a finding of its own.
        if first.is_empty() {
            return Ok(w.truth_of(true));
        }
        let mut any = Vec::with_capacity(first.len());
        for state in first {
            let is = self.fin(state.id(), held.ty)?;
            any.push(self.equal(held.clone(), is, machine.at(), w)?);
        }
        Ok(truths::any(any, w))
    }

    /// Whether the rule `rule` of a state holds before any step, as what is
    /// stated of the calls it reads allows.
    pub(super) fn state_rule(&mut self, rule: RuleId, w: &mut W) -> W::Truth {
        let holds = self.held_rule_truth(HeldRule::new(rule), w);
        self.give_laws(w);
        holds
    }

    /// Whether `term` of the rule `contract` holds before any step, as what is
    /// stated of the calls it reads allows.
    pub(super) fn state_term(
        &mut self,
        contract: Contract<'m>,
        term: TermRef<'m>,
        w: &mut W,
    ) -> W::Truth {
        let head = Opening {
            instance: self.standing_of(contract),
            ..self.head().over(Opens::Goal, (Moment::Before, None))
        };
        let holds = self.framed(head, Vec::new(), |session| session.truth_term(term, w));
        let holds = self.truth_or_failed(holds, w);
        self.give_laws(w);
        holds
    }

    /// Assumes the deferred state rules `rules` before the step and drops them
    /// from the pending list.
    pub(super) fn activate_held(&mut self, rules: &[HeldRule<'m>], w: &mut W) {
        let mut activated = false;
        for &rule in rules {
            let Some(pos) = self.pending_held.iter().position(|one| *one == rule) else {
                continue;
            };
            self.pending_held.remove(pos);
            let holds = self.rule_before(rule, w);
            let given = Given::new(GivenOf::Rule(rule.id(), None), None, self.model);
            self.assume(holds, given, w);
            activated = true;
        }
        if activated {
            self.assume_replaced_if_read(w);
        }
    }

    /// Emits the collection-replacement axiom now if the step deferred it.
    pub(super) fn activate_replaced(&mut self, w: &mut W) {
        if !self.pending_replaced {
            return;
        }
        let Some(machine) = self.plan().and_then(|plan| plan.machine()) else {
            return;
        };
        self.pending_replaced = false;
        let replaced = self.step_replaced(machine, w);
        let given = Given::new(GivenOf::Step, None, self.model);
        self.assume(replaced, given, w);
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
        let fresh_before: std::collections::HashSet<Atom> =
            self.memo.fresh.keys().cloned().collect();
        let consts_before: std::collections::HashSet<fair_names::symbols::ConstId> =
            self.memo.consts.keys().copied().collect();
        let declared_before: std::collections::HashSet<fair_names::symbols::ValueId> =
            self.memo.declared.keys().copied().collect();
        let laws_before = self.memo.laws.clone();
        let (applied_before, met_before) = (self.memo.applied.clone(), self.memo.met.clone());
        let defines_before = self.memo.defines.len();
        self.inner.push(Layer::new(true));
        let mut lowered = Vec::with_capacity(rules.len());
        for &rule in rules {
            let holds = self.rule_before(rule, w);
            lowered.push((rule, self.truth_or_failed(holds, w)));
        }
        let machine = self.plan().and_then(|plan| plan.machine());
        let reads_collection = machine.is_some_and(|machine| {
            machine.collection().is_some_and(|each| {
                self.inner.last().is_some_and(|layer| {
                    layer
                        .atoms
                        .iter()
                        .any(|(atom, ..)| atom.overlaps_place(each))
                })
            })
        });
        if reads_collection
            && self.pending_replaced
            && let Some(machine) = machine
        {
            let before = self.step_replaced_before(machine, w);
            let given = Given::new(GivenOf::Step, None, self.model);
            self.assume(before, given, w);
        }
        self.give_laws(w);
        self.inner.pop();
        self.memo
            .fresh
            .retain(|atom, _| fresh_before.contains(atom));
        self.memo.consts.retain(|id, _| consts_before.contains(id));
        self.memo
            .declared
            .retain(|id, _| declared_before.contains(id));
        self.memo.laws = laws_before;
        (self.memo.applied, self.memo.met) = (applied_before, met_before);
        self.memo.defines.truncate(defines_before);
        (lowered, reads_collection)
    }

    /// Emits `step_replaced` once any active atom reads the machine's
    /// collection.
    fn assume_replaced_if_read(&mut self, w: &mut W) {
        if !self.pending_replaced {
            return;
        }
        let Some(machine) = self.plan().and_then(|plan| plan.machine()) else {
            return;
        };
        let Some(each) = machine.collection() else {
            self.pending_replaced = false;
            return;
        };
        let read = self.layers().any(|layer| {
            layer
                .atoms
                .iter()
                .any(|(atom, ..)| atom.overlaps_place(each))
        });
        if read {
            self.activate_replaced(w);
        }
    }

    /// That the stepping instance belongs to the machine's collection before
    /// the step, used when probing deferred state rules over the collection.
    fn step_replaced_before(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        // A run takes the instance from the collection.
        if self.in_run() {
            return Ok(w.truth_of(true));
        }
        self.is_member(machine, (&machine.doer(), Moment::Before), w)
    }

    /// That the collection `machine` runs over holds, at `moment`, what the
    /// place `one` holds at `one_at`.
    fn is_member_at(
        &mut self,
        machine: MachineRef<'m>,
        (one, one_at, moment): (&Place, Moment, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = machine.at();
        let (Some(each), Some(member)) = (machine.collection(), machine.instance_ty()) else {
            return Ok(w.truth_of(true));
        };
        let Some(ty) = machine.place_ty(each) else {
            return Ok(w.truth_of(true));
        };
        let collection = self.atom(&Atom::held(each, moment), ty, at, w)?;
        let one = self.atom(&Atom::held(one, one_at), member, at, w)?;
        self.in_collection(one, collection, &Common::At(member), at, w)
    }

    /// That the collection `machine` runs over holds, at `moment`, what the
    /// place `one` holds before the step.
    fn is_member(
        &mut self,
        machine: MachineRef<'m>,
        (one, moment): (&Place, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        self.is_member_at(machine, (one, Moment::Before, moment), w)
    }

    /// That the collection `machine` runs over, `each` of the type `ty`, holds
    /// the instance at `start`, and at `end_at` holds what the calls left at
    /// `called` without the instance.
    fn step_removed_between(
        &mut self,
        machine: MachineRef<'m>,
        (each, ty): (&Place, TyId),
        (start, called, end_at): (Moment, Moment, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = machine.at();
        let (doer, shape) = (machine.doer(), self.shape(ty)?);
        let there = self.is_member_at(machine, (&doer, start, start), w)?;
        let left = self.is_member_at(machine, (&doer, start, called), w)?;
        let member = machine.instance_ty().unwrap_or(ty);
        let was = self.atom(&Atom::held(&doer, start), member, at, w)?;
        let was = self.value(was, w)?;
        let mut sets = Vec::with_capacity(2);
        for moment in [called, end_at] {
            let collection = self.atom(&Atom::held(each, moment), ty, at, w)?;
            sets.push(self.value(collection, w)?);
        }
        let (sort, int) = (self.sort_of(ty, w)?, w.int_sort());
        let [old, new] = &sets[..] else {
            return Ok(there);
        };
        let mut all = vec![there];
        if matches!(&*shape, super::sorts::Shape::List(_)) {
            for (from, to) in [(old, new), (new, old)] {
                let ranges = w.over_collection(from.clone(), &sort);
                let sort_of_one = self.sort_of(member, w)?;
                all.push(w.every(ranges, 1, &mut |w, one| {
                    let Some(one) = one.first() else {
                        return w.truth_of(true);
                    };
                    let mine = w.equal(one.clone(), was.clone(), &sort_of_one);
                    let there = w.member(one.clone(), to.clone(), &sort);
                    either(mine, &there, w)
                }));
            }
            let same = w.equal(old.clone(), new.clone(), &sort);
            all.push(either(left.clone(), &same, w));
            let element = shape.element().unwrap_or(member);
            let taken = self.changed_at_a_place((old, &was), (new, None), (ty, element), w)?;
            all.push(then(left.clone(), &taken, w));
        } else {
            let mine = w.set(&sort, vec![was]);
            let rest = w.without(old.clone(), mine, &sort);
            all.push(w.equal(new.clone(), rest, &sort));
        }
        if let (Some(old), Some(new)) = (w.length(old.clone(), &int), w.length(new.clone(), &int)) {
            let one = w.number(Rational::from(1), &int);
            let more = w.add(new, one, &int);
            let fewer = w.equal(old, more, &int);
            all.push(then(left, &fewer, w));
        }
        Ok(truths::all(all, w))
    }

    /// That the collection the machine runs over holds the instance before
    /// the step and once its calls are made, and after it holds the instance as
    /// the step leaves it in its place, with every other member as the calls
    /// left it.
    fn step_replaced(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        let exits = (self.plan().and_then(|plan| plan.step())).is_some_and(|step| step.exits());
        self.step_replaced_between(machine, exits, (Moment::Before, Moment::After), w)
    }

    /// Same as [`Self::step_replaced`], between `start` and `end_at`.
    pub(super) fn step_replaced_between(
        &mut self,
        machine: MachineRef<'m>,
        exits: bool,
        (start, end_at): (Moment, Moment),
        w: &mut W,
    ) -> Truthful<'m, W> {
        // A run makes the collection after the step of the one before it.
        if self.in_run() {
            return Ok(w.truth_of(true));
        }
        let at = machine.at();
        let (Some(each), Some(member)) = (machine.collection(), machine.instance_ty()) else {
            return Ok(w.truth_of(true));
        };
        let Some(ty) = machine.place_ty(each) else {
            return Ok(w.truth_of(true));
        };
        let shape = self.shape(ty)?;
        let element = shape
            .element()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let sort = self.sort_of(ty, w)?;
        let member_sort = self.sort_of(member, w)?;
        let element_sort = self.sort_of(element, w)?;
        let doer = machine.doer();
        let called = (self.plan()).map_or(start, |plan| plan.before(end_at));
        if exits {
            return self.step_removed_between(machine, (each, ty), (start, called, end_at), w);
        }
        let mut all = Vec::new();
        let mut sets = Vec::new();
        for (moment, stood) in [(start, start), (called, start), (end_at, end_at)] {
            let collection = self.atom(&Atom::held(each, moment), ty, at, w)?;
            let collection = self.value(collection, w)?;
            let one = self.atom(&Atom::held(&doer, stood), member, at, w)?;
            let one = self.value(one, w)?;
            all.push(w.member(one.clone(), collection.clone(), &sort));
            sets.push((collection, one));
        }
        let [_, (old, was), (new, is)] = &sets[..] else {
            return Ok(w.truth_of(true));
        };
        if matches!(&*shape, super::sorts::Shape::List(_)) {
            let changed = self.changed_at_a_place((old, was), (new, Some(is)), (ty, element), w)?;
            all.push(changed);
        }
        for (from, to, own) in [(old, new, was), (new, old, is)] {
            let ranges = w.over_collection(from.clone(), &sort);
            let kept = w.every(ranges, 1, &mut |w, one| {
                let Some(one) = one.first() else {
                    return w.truth_of(true);
                };
                let mine = w.equal(one.clone(), own.clone(), &element_sort);
                let there = w.member(one.clone(), to.clone(), &sort);
                either(mine, &there, w)
            });
            all.push(kept);
        }
        // A set holds a value once, so the instance as it was stays only
        // where the step left it as it was.
        if matches!(&*shape, super::sorts::Shape::Set(_)) {
            let stays = w.member(was.clone(), new.clone(), &sort);
            let gone = w.not(stays);
            let same = w.equal(was.clone(), is.clone(), &member_sort);
            all.push(either(gone, &same, w));
        }
        Ok(truths::all(all, w))
    }

    /// That the list `old`, of the type `ty`, holds `was` at some place, and
    /// that `new` is the same list but for that place: there it holds `is`,
    /// or where that is none, it has no such place.
    fn changed_at_a_place(
        &mut self,
        (old, was): (&W::Value, &W::Value),
        (new, is): (&W::Value, Option<&W::Value>),
        (ty, element): (TyId, TyId),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let (sort, int) = (self.sort_of(ty, w)?, w.int_sort());
        let element_sort = self.sort_of(element, w)?;
        let [zero, one] = [0, 1].map(|n| w.number(Rational::from(n), &int));
        let length = unread(w.length(old.clone(), &int), ty)?;
        let last = w.sub(length, one.clone(), &int);
        let places = w.over_range((zero, last), None, &int);
        let mut changed = |w: &mut W, place: &[W::Value]| -> W::Truth {
            let holds = place.first().map_or_else(
                || Err(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
                |place| {
                    let held = self.list_element(old.clone(), place.clone(), element, w)?;
                    let held = w.equal(held, was.clone(), &element_sort);
                    let made = if let Some(is) = is {
                        unread(
                            w.replace_at(old.clone(), place.clone(), is.clone(), &sort),
                            ty,
                        )?
                    } else {
                        let next = w.add(place.clone(), one.clone(), &int);
                        let before = unread(w.take(old.clone(), place.clone(), &sort), ty)?;
                        let after = unread(w.drop(old.clone(), next, &sort), ty)?;
                        w.concat(before, after, &sort)
                    };
                    let made = w.equal(new.clone(), made, &sort);
                    Ok(w.and(held, made))
                },
            );
            self.truth_or_failed(holds, w)
        };
        Ok(w.some(places, 1, &mut changed))
    }
}
