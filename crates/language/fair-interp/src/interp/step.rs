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
use fair_sema::model::rests::GoalOf;
use fair_sema::model::start::{GivenIn, Start};
use fair_sema::term::Contract;
use fair_terms::{CallRef, Callee, LocalRef, Logic, Passed, PlaceRef, ReadBy, TermRef};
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
use super::parts::{is_of_members, unread};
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
    /// What it is given to the domain as.
    pub(super) given: GivenOf,
    pub(super) run: Run,
    /// What each type parameter the rule reads stands for.
    pub(super) types: TypesAre<'m, W>,
    pub(super) bound: BoundLocals<'m, W>,
    pub(super) moments: (Moment, Moment),
    /// Which call each of its reads of what one gave is of.
    pub(super) gave_of: OfCall,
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
        }
    }
}

/// What one argument of a call gives its parameter.
pub(super) struct Argued<'m, W: Theory<'m>> {
    pub(super) value: Meaning<'m, W>,
    pub(super) place: Option<Atom>,
}

impl<'m, W: Theory<'m>> Clone for Argued<'m, W> {
    fn clone(&self) -> Self {
        Argued {
            value: self.value.clone(),
            place: self.place.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> Argued<'m, W> {
    pub(super) fn bound(&self) -> Result<LocalBound<'m, W>, Why> {
        match (&self.place, &self.value) {
            (Some(place), _) => Ok(LocalBound::Place(place.clone())),
            (None, Ok(value)) => Ok(LocalBound::Value(value.clone())),
            (None, Err(why)) => Err(why.clone()),
        }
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
    nested
        .iter()
        .map(|one| 1 + count_nested_calls(&one.nested))
        .sum()
}

fn passed_locals<'m, W: Theory<'m>>(
    given_at: &[Passed],
    op: OpId,
    locals: &[LocalRef<'m>],
    answered: Option<LocalRef<'m>>,
) -> BoundLocals<'m, W> {
    let mut bound: BoundLocals<'m, W> = (locals.iter().zip(given_at))
        .map(|(local, one)| {
            let at = Atom::held(&Place::passed(*one), Moment::Before);
            (*local, LocalBound::Place(at))
        })
        .collect();
    bound.extend(answered.map(|local| (local, LocalBound::Place(Atom::of(AtomOf::Answer(op))))));
    bound
}

fn combine_event_asks<'m, W: World<'m>>(
    mut event_asks: Vec<(W::Truth, Option<Truthful<'m, W>>)>,
    w: &mut W,
) -> Option<Truthful<'m, W>> {
    if event_asks.len() == 1 {
        return event_asks.remove(0).1;
    }
    let mut guarded = Vec::new();
    for (holds, maybe_asked) in event_asks {
        if let Some(asked) = maybe_asked {
            guarded.push(asked.map(|truth| then(holds, &truth, w)));
        }
    }
    (!guarded.is_empty()).then(|| truths::all_truthful(guarded, w))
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
    if let Some(local) = contract.result() {
        bound.push((local, LocalBound::Place(site.result())));
    }
}

/// What the inputs and `answer` of the rule `contract` stand for across a
/// step that takes an op: what the step takes, and what it answers.
pub(super) fn taken_op<'m, W: Theory<'m>>(
    step: StepRef<'m>,
    contract: Contract<'m>,
) -> BoundLocals<'m, W> {
    let Some(op) = step.event_op() else {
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
            let head = Opening {
                run: called.run,
                types: called.types,
                gave_of: called.gave_of,
                ..self.head().over(Opens::Callee, (now, Some(next)))
            };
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
        let _ = self.init_step(&mut cursor, w);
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
        let was_recording = self.recording;
        self.recording = false;
        let mut cursor = CallStop::At {
            target: check.index,
            next_direct: 0,
            recording: was_recording,
            target_from: None,
            extracted: None,
            later: Vec::new(),
        };
        let asked = self.init_step(&mut cursor, w);
        self.recording = was_recording;
        asked.map(|truthful| self.truth_or_failed(truthful, w))
    }

    fn init_step(&mut self, cursor: &mut CallStop<'m, W>, w: &mut W) -> Option<Truthful<'m, W>> {
        let plan = self.plan()?;
        self.given = StepGiven::Taking(Vec::new());
        let symbols = self.model.signed().names().symbols();
        let mut held: Vec<RuleId> = (plan.step().into_iter())
            .flat_map(|step| step.machine().state_rules())
            .collect();
        held.sort_by_key(|a| symbols.path(a.symbol()));
        self.pending_held = held.iter().map(|id| HeldRule::new(*id)).collect();
        if let Some(step) = plan.step() {
            let of_every = |id| Some(HeldRule::of_every(id, step.given_of_every(id)?));
            self.pending_held
                .extend(held.into_iter().filter_map(of_every));
        }
        self.pending_replaced = plan.replaces;
        let was_recording = self.recording;
        self.recording = false;
        // A run gives those that say something of what its steps read, once it
        // knows what that is.
        if !self.in_run() {
            self.assume_step_laws(|_, _| true, w);
        }
        self.recording = was_recording;
        let (taking, asked) = self.take(&plan, cursor, w);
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

    /// Gives what the plan says: a machine's step's, for each event it
    /// takes, or a definition's call's.
    fn take(
        &mut self,
        plan: &StepPlan<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, Option<Truthful<'m, W>>) {
        match plan.of {
            Planned::Step(step) => self.take_step(plan, step, cursor, w),
            Planned::Definition(answer, op) => {
                let (taking, asked) = self.take_definition(plan, answer, op, cursor, w);
                (vec![taking], asked)
            }
        }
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
        let layer: &'m Modelled = self.model;
        let doer = Doer::Answer(answer.id());
        let callee = Callee::from(doer);
        let given_at: Vec<Passed> = match callee.passes(layer.signed().sigs()) {
            Ok(each) => each.to_vec(),
            Err(why) => {
                let given = Given::new(GivenOf::Step, None, self.model);
                self.assume(Err(Why::Error(why.clone())), given, w);
                return (
                    Taking {
                        event: Event::Op(op),
                        holds: w.truth_of(true),
                        calls: Vec::new(),
                    },
                    None,
                );
            }
        };
        let params = match layer.bodies().open(doer) {
            Ok(Some(opened)) => opened.params(),
            Ok(None) | Err(_) => Box::new([]),
        };
        let goal = Opening {
            gave_of: OfCall::first(),
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        let init_bound = passed_locals(&given_at, op, &params, None);
        self.framed(goal, init_bound, |session| {
            for made in &plan.calls {
                session.made_call(plan, made, (&mut parts, &mut calls), cursor, w);
            }
            session.finish_definition(callee, &given_at, op, (&mut parts, &mut calls), cursor, w);
        });
        for (of, part) in parts {
            let given = Given::new(of, None, self.model);
            self.assume(part, given, w);
        }
        let asked = match cursor {
            CallStop::All => None,
            CallStop::At { extracted, .. } => extracted.take().and_then(Result::transpose),
        };
        (
            Taking {
                event: Event::Op(op),
                holds: w.truth_of(true),
                calls,
            },
            asked,
        )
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
        let moments = (Moment::Before, Moment::After);
        let rules = self.model.footprint(callee).rules();
        match cursor {
            CallStop::All => {
                let named = self.named_len();
                for rule in rules {
                    let holds = opened_rule(self.model, *rule).and_then(|contract| {
                        let bound =
                            passed_locals(given_at, op, &contract.params(), contract.result());
                        calls.push(Called {
                            rule: *rule,
                            given: GivenOf::Rule(*rule, None),
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: bound.clone(),
                            moments,
                            gave_of: OfCall::first(),
                        });
                        let frame = (self.head()).over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.rule_in(contract, (frame, bound), w)
                    });
                    parts.push((GivenOf::Rule(*rule, None), holds));
                }
                self.named_calls(named, parts, w);
                self.settle_gaves((parts, calls), w);
            }
            CallStop::At {
                target: CallIndex::Definition,
                recording,
                extracted,
                ..
            } => {
                self.settle_gaves((parts, calls), w);
                let (def_rules, err) = self.definition_call_rules(rules, given_at, op, moments);
                let prev_recording = self.recording;
                self.recording = *recording;
                *extracted = Some(match err {
                    Some(why) => Err(why),
                    None => self.call_asks(def_rules, moments.1, w),
                });
                self.recording = prev_recording;
            }
            CallStop::At {
                target: CallIndex::Direct(_),
                target_from,
                extracted,
                later: following,
                ..
            } => {
                self.settle_gaves((parts, calls), w);
                if self.has_waiting_made_reads() {
                    let following = std::mem::take(following);
                    let mut touched_post = self.register_later_calls(following, *target_from, w);
                    let (def_rules, _) = self.definition_call_rules(rules, given_at, op, moments);
                    let before_atoms = self.atom_count();
                    self.register_deterministic_made_calls(&def_rules, w);
                    if let Some(from) = *target_from
                        && self.has_unkept_atoms_since(before_atoms, from)
                    {
                        touched_post = true;
                    }
                    if touched_post {
                        *extracted = Some(Ok(None));
                    }
                }
            }
        }
    }

    fn definition_call_rules(
        &self,
        rules: &[RuleId],
        given_at: &[Passed],
        op: OpId,
        moments: (Moment, Moment),
    ) -> (Vec<CallRule<'m, W>>, Option<Why>) {
        let mut def_rules = Vec::new();
        let mut err = None;
        for rule in rules {
            match opened_rule(self.model, *rule) {
                Ok(contract) => {
                    let bound = passed_locals(given_at, op, &contract.params(), contract.result());
                    let frame = (self.head()).over(Opens::Callee, (moments.0, Some(moments.1)));
                    let post = post_of(self.model, contract);
                    def_rules.push(CallRule {
                        contract,
                        frame,
                        bound,
                        post,
                    });
                }
                Err(why) => {
                    err = err.or(Some(why));
                }
            }
        }
        (def_rules, err)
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
        let events = match step.on_events() {
            Ok(events) => events,
            Err(why) => {
                let given = Given::new(GivenOf::Step, None, self.model);
                self.assume(Err(Why::Error(why.clone())), given, w);
                return (Vec::new(), None);
            }
        };
        // A run takes the step on one event.
        let taken = self.case.as_ref().and_then(Case::event);
        let events = match taken.and_then(|nth| events.get(nth..=nth)) {
            Some(one) => one,
            None => events,
        };
        let mut each = Vec::with_capacity(events.len());
        let mut whole = Vec::with_capacity(events.len());
        let mut event_asks: Vec<(W::Truth, Option<Truthful<'m, W>>)> =
            Vec::with_capacity(events.len());
        // A step that takes several events takes one of them.
        let tags = self.event_tags(events.len(), step.at(), w);
        for (take, tag) in events.iter().zip(tags) {
            if let CallStop::At {
                next_direct,
                target_from,
                extracted,
                later,
                ..
            } = cursor
            {
                *next_direct = 0;
                *target_from = None;
                *extracted = None;
                later.clear();
            }
            // One that serves an op leaves each state, and may be of no instance.
            let left = if self.in_run() && step.serves_op() {
                Ok(w.truth_of(true))
            } else {
                self.state_left(step, Moment::Before, w)
            };
            let mut parts: Parts<'m, W> = vec![(GivenOf::Step, left.clone())];
            let mut taken: Vec<Truthful<'m, W>> = vec![left];
            taken.extend(tag.clone().map(Ok));
            let mut calls = Vec::new();
            let goal = Opening {
                gave_of: OfCall::first(),
                ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
            };
            let first = self.made_len();
            self.framed(goal, Vec::new(), |session| {
                let guard = session.step_guard(step, take.guard, w);
                taken.push(guard.clone());
                parts.push((GivenOf::Step, guard));
                for made in &plan.calls {
                    session.made_call(plan, made, (&mut parts, &mut calls), cursor, w);
                }
                session.finish_step_event(step, (&mut parts, &mut calls), cursor, w);
            });
            // A call is made where its own truth and its event hold, when the
            // step takes several.
            if events.len() > 1 {
                let on: Vec<W::Truth> = taken.iter().filter_map(|part| part.clone().ok()).collect();
                let on = truths::all(on, w);
                let made = self.layers_mut().flat_map(|layer| layer.made.iter_mut());
                for made in made.skip(first) {
                    let both: Vec<W::Truth> =
                        made.taken.take().into_iter().chain([on.clone()]).collect();
                    made.taken = Some(truths::all(both, w));
                }
            }
            if matches!(cursor, CallStop::All) {
                let goes = self.step_goes(step, w);
                parts.push((GivenOf::Step, goes));
            }
            let taken: Vec<W::Truth> = taken.into_iter().filter_map(Result::ok).collect();
            let holds = truths::all(taken, w);
            if let CallStop::At { extracted, .. } = cursor {
                let event_asked = extracted.take().and_then(Result::transpose);
                event_asks.push((holds.clone(), event_asked));
            }
            each.push(Taking {
                event: take.taken,
                holds,
                calls,
            });
            whole.push((tag, parts));
        }
        self.assume_events(whole, w);
        let asked = combine_event_asks(event_asks, w);
        (each, asked)
    }

    fn finish_step_event(
        &mut self,
        step: StepRef<'m>,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        match cursor {
            CallStop::All => {
                // The rules that serve an op state what its step does, and
                // each call they name is made.
                let named = self.named_len();
                for rule in step.serves() {
                    let rule = rule.id();
                    let moments = (Moment::Before, Moment::After);
                    let holds = opened_rule(self.model, rule).and_then(|contract| {
                        let bound = taken_op(step, contract);
                        calls.push(Called {
                            rule,
                            given: GivenOf::Serves(rule),
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: bound.clone(),
                            moments,
                            gave_of: OfCall::first(),
                        });
                        let frame = self
                            .head()
                            .over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.find_left(contract, (&frame, &bound), w);
                        self.rule_in(contract, (frame, bound), w)
                    });
                    parts.push((GivenOf::Serves(rule), holds));
                }
                self.named_calls(named, parts, w);
                self.settle_gaves((parts, calls), w);
                let answers = self.step_answers(step, w);
                parts.push((GivenOf::Step, answers));
            }
            CallStop::At {
                target_from,
                extracted,
                later: following,
                ..
            } => {
                self.settle_gaves((parts, calls), w);
                if self.has_waiting_made_reads() {
                    let following = std::mem::take(following);
                    if self.register_later_calls(following, *target_from, w) {
                        *extracted = Some(Ok(None));
                    }
                }
            }
        }
    }

    fn has_waiting_made_reads(&self) -> bool {
        matches!(&self.given, StepGiven::Taking(waiting) if !waiting.is_empty())
    }

    fn atom_count(&self) -> usize {
        self.layers().map(|layer| layer.atoms.len()).sum()
    }

    fn has_unkept_atoms_since(&self, before_atoms: usize, target_from: Moment) -> bool {
        self.layers()
            .flat_map(|layer| layer.atoms.iter())
            .skip(before_atoms)
            .any(|(atom, ..)| {
                atom.held_at().is_some_and(|(root, moment)| {
                    let place = Place::at(root, &atom.fields);
                    !self.kept_between(target_from, moment, &place)
                })
            })
    }

    fn register_later_calls(
        &mut self,
        later: Vec<LaterCall<'m, W>>,
        target_from: Option<Moment>,
        w: &mut W,
    ) -> bool {
        let mut touched_post = false;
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
                ((call.callee, &call.site), call.rules),
                (&call.argued, &call.types),
                call.moments,
                w,
            ) {
                let before_atoms = self.atom_count();
                self.register_deterministic_made_calls(&rules, w);
                if let Some(from) = target_from
                    && self.has_unkept_atoms_since(before_atoms, from)
                {
                    touched_post = true;
                }
            }
        }
        touched_post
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
        let at = step.at();
        let set = match step.target_states() {
            Ok(Some(set)) => set,
            Ok(None) => return Ok(w.truth_of(true)),
            Err(why) => return Err(Why::Error(why.clone())),
        };
        let after = self.state_meant(step.machine(), Moment::After, w)?;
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

    /// The guard of `step` on `event` in the frame on top. A step no case
    /// takes is taken where no case is: that is not said, so the goal is
    /// asked of more states, never fewer.
    fn step_guard(&mut self, step: StepRef<'m>, event: Event, w: &mut W) -> Truthful<'m, W> {
        let guard = step.step_guard().map_err(guard_why)?;
        match guard {
            StepGuard::Case(case) => self.guard(step, case, event, w),
            StepGuard::Untaken => self.untaken_by(step.machine(), event, w),
            StepGuard::Always => Ok(w.truth_of(true)),
        }
    }

    /// That no case takes `event` from the state before the step.
    fn untaken_by(&mut self, machine: MachineRef<'m>, event: Event, w: &mut W) -> Truthful<'m, W> {
        let at = machine.at();
        let before = self.state_meant(machine, Moment::Before, w)?;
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

    /// The meaning of each argument of `call`, a call of a `do` list, read at
    /// the moment it is made.
    pub(super) fn made_args(
        &mut self,
        call: CallRef<'m>,
        (from, to): (Moment, Moment),
        w: &mut W,
    ) -> Result<Vec<Argued<'m, W>>, Why> {
        let layer: &'m Modelled = self.model;
        let params: Result<usize, Why> = match call.callee.passes(layer.signed().sigs()) {
            Ok(passes) => Ok(passes.len()),
            Err(why) => Err(Why::Error(why.clone())),
        };
        // The arguments are read at the moment the call is made.
        let head = self.head();
        let moment = Opening {
            gave_of: OfCall::Before(head.site(call.term.at())),
            ..head.over(Opens::Moment, (from, Some(to)))
        };
        self.framed(
            moment,
            Vec::new(),
            |session| -> Result<Vec<Argued<'m, W>>, Why> {
                let params = params?;
                let args = call.args();
                let mut argued = Vec::with_capacity(args.len());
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
                    argued.push(Argued { value, place });
                }
                Ok(argued)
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
        let layer: &'m Modelled = self.model;
        let (from, to) = (plan.moment(made.from), plan.moment(made.to));
        let call = made.call;
        let term = call.term;
        let callee = call.callee;
        let at = term.at();
        let argued = self.made_args(call, (from, to), w);
        let given = |rule: &RuleId| GivenOf::Rule(*rule, Some(at));
        let site = self.head().site(at);
        // The body of a generic one is read at the types the call gives.
        let doer = callee.doer();
        let types = self.call_types(callee, term);
        let arg_types: Vec<TyId> = call.args().map(TermRef::ty).collect();
        let args = match &argued {
            Ok(argued) => argued.iter().map(|one| one.value.clone()).collect(),
            Err(why) => vec![Err(why.clone())],
        };
        let argued_ok = match argued {
            Ok(argued) => argued,
            Err(why) => {
                self.made_call_failed(made, args, arg_types, site, why, parts, cursor);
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
        let named = self.named_len();
        for rule in made.rules {
            let holds = opened_rule(self.model, *rule).and_then(|contract| {
                let (mut head, mut bound) =
                    self.callee_frame_of(&site, &contract.params(), &argued_ok, (from, to))?;
                head.types.clone_from(&types);
                bind_result(contract, &site, &mut bound);
                calls.push(Called {
                    rule: *rule,
                    given: given(rule),
                    run: head.run.clone(),
                    types: types.clone(),
                    bound: bound.clone(),
                    moments: (from, to),
                    gave_of: OfCall::first(),
                });
                self.find_left(contract, (&head, &bound), w);
                self.rule_in(contract, (head, bound), w)
            });
            parts.push((given(rule), holds));
        }
        let call = (callee, Some(term), &site);
        let given = (&*argued_ok, &types);
        self.answered(call, given, (from, to), (&mut *parts, calls), w);
        self.named_calls(named, parts, w);
        // An effect marked `step_of` does what its machine's step does.
        if let Some(step) = layer.footprint(callee).step() {
            let stepped = self.stepped(step, argued_ok.first(), (from, to), at, w);
            parts.push((GivenOf::Step, stepped));
        }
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
        let Some(case) = self.case.clone().filter(Case::finds) else {
            return;
        };
        let head = Opening {
            instance: self.standing_of(contract),
            ..head.clone()
        };
        let said = self.framed(head, bound.clone(), |session| {
            session.left_said(contract, w)
        });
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
                *extracted = Some(Err(why));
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
            target_from,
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
            *target_from = Some(from);
            let gives_at = self.gives_at(callee, types).types;
            self.innermost_mut().made.push(MadeAt {
                callee,
                taken: None,
                args: args.to_vec(),
                types: arg_types.to_vec(),
                gives_at,
                site: site.clone(),
            });
            let prev_recording = self.recording;
            self.recording = *recording;
            let precond = self
                .build_call_rules(
                    ((callee, site), made.rules),
                    (argued_ok, types),
                    (from, to),
                    w,
                )
                .and_then(|rules| self.call_asks(rules, to, w));
            self.recording = prev_recording;
            *extracted = Some(precond);
            return true;
        }
        if my_idx > k {
            later.push(LaterCall {
                callee,
                rules: made.rules,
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
                });
                self.rule_in(contract, (head, bound), w)
            });
            parts.push((GivenOf::Rule(rule, Some(at)), holds));
        }
        if definition.is_none() {
            self.left_typed((callee, op), (argued, types), (from, to), at, parts, w);
        }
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
    fn as_interface(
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
    /// extracts and returns `check`'s pre-state obligation, or `None` when
    /// `check`'s rules impose no non-trivial precondition.
    pub fn call_precondition(&mut self, check: &CallCheck<'m>, w: &mut W) -> Option<W::Truth> {
        self.session.call_precondition(check, w)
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

    /// Every call site of this step whose rules may impose a precondition.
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
        let events: Vec<Event> = (self.given.takings().iter()).map(|one| one.event).collect();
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
        let mut bound = taken_op(step, contract);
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
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }

    /// That the rule `contract` holds, between `moments`, of any one of the many
    /// instances of the machine `of` there is once the step is taken.
    fn kept_of_any(
        &mut self,
        (of, contract): (MachineRef<'m>, Contract<'m>),
        moments: (Moment, Option<Moment>),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let step = self.over.of.step();
        let one = of.any_member();
        let was_recording = self.recording;
        self.recording = false;
        // A run asks the rules of the states it stood in where it matters.
        if !self.in_run() {
            for id in of.state_rules() {
                let held =
                    opened_rule(self.model, id).and_then(|rule| self.before_of_any(of, rule, w));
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
        let bound = taken_op(step, contract);
        let asked = self.framed(head, bound, |session| session.implied(contract, w))?;
        Ok(then(is, &asked, w))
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
                return self.kept_of_any((of, contract), (Moment::After, None), w);
            }
            (HeldWhen::State, None) => {
                let goal = self.head().over(Opens::Goal, (Moment::After, None));
                return self.rule_in(contract, (goal, taken_op(step, contract)), w);
            }
            (HeldWhen::Across(_), Some(of)) => {
                return self.kept_of_any((of, contract), moments, w);
            }
            (HeldWhen::Across(_), None) => {}
        }
        // A rule on some events is asked where the step takes one of them,
        // and where it matches an event's fields, with what its pattern binds.
        let takings: Vec<(Event, W::Truth)> = (self.given.takings().iter())
            .map(|one| (one.event, one.holds.clone()))
            .collect();
        let (mut unpatterned, mut asks) = (Vec::new(), Vec::new());
        for (event, holds) in takings {
            match contract.asked(step.machine(), event) {
                Asked::No => {}
                Asked::Plain => unpatterned.push(holds),
                Asked::Matching(pat) => {
                    let (carried, binds) = self.event_fields(step, (pat, event), w)?;
                    let mut bound = taken_op(step, contract);
                    bound.extend(binds);
                    let goal = self.head().over(Opens::Goal, moments);
                    let asked = self.rule_in(contract, (goal, bound), w)?;
                    asks.push(then(both(holds, &carried, w), &asked, w));
                }
            }
        }
        if !unpatterned.is_empty() || asks.is_empty() {
            let goal = self.head().over(Opens::Goal, moments);
            let asked = self.rule_in(contract, (goal, taken_op(step, contract)), w)?;
            asks.push(then(truths::any(unpatterned, w), &asked, w));
        }
        Ok(truths::all(asks, w))
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Promised<'m>>> {
    /// That the call of the definition keeps the rule of its op the session
    /// was opened from, with `this` and its input what the call is given and
    /// `answer` what it answers.
    pub fn keeps_op(&mut self, w: &mut W) -> W::Truth {
        self.shows = Some(GoalOf::Promise(self.over.of.answer().sym()));
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        self.recording = was_recording;
        let asked = self.op_rule_after(w);
        self.truth_or_failed(asked, w)
    }

    fn op_rule_after(&mut self, w: &mut W) -> Truthful<'m, W> {
        let Planned::Definition(answer, op) = self.over.plan.of else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let contract = opened_rule(self.model, self.over.of.rule().id())?;
        let ans = contract.answering();
        let inputs = (ans.inputs.into_iter().enumerate())
            .filter_map(|(at, one)| Some((one?, Passed::Input(at))));
        let mut bound: BoundLocals<'m, W> = inputs
            .map(|(local, passed)| {
                let at = Atom::held(&Place::passed(passed), Moment::Before);
                (local, LocalBound::Place(at))
            })
            .collect();
        if let Some(this) = ans.this {
            let at = Atom::held(&Place::passed(Passed::Answering), Moment::Before);
            let read = (answer.id(), this.ty());
            bound.push((this, self.as_interface(LocalBound::Place(at), read, w)?));
        }
        if let Some(answer) = ans.answer {
            bound.push((answer, LocalBound::Place(Atom::of(AtomOf::Answer(op)))));
        }
        let goal = Opening {
            instance: self.standing_of(contract),
            types: self.interface_types(answer.id(), &[]),
            // The definition has to show what the rule on its op says.
            mentions: true,
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        // The rule's `then` reads a disjunction of calls as a caller makes it.
        self.framed(goal, bound, |session| {
            let then = contract.then();
            let chosen = |session: &mut Session<'m, W>, w: &mut W| {
                let mut head = session.head().clone();
                head.reading = CallReading::Chosen;
                session.reheaded(head, |session| session.meant(then, w))
            };
            let Some(when) = contract.when() else {
                return chosen(session, w)?.into_truth(w);
            };
            let ty = session.truth_ty()?;
            let when = session.meant(when, w);
            (session.joined(Logic::Implies, when, chosen, ty, w)?).into_truth(w)
        })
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
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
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

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, DefinitionRefinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as one call of the definition leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        self.shows = Some(GoalOf::Types(self.over.of.answer().sym()));
        let of = &self.over.of;
        let written = of.written();
        let (place, ask, ty) = (written.place().clone(), written.ask().clone(), written.ty());
        let Some(at) = of.answer().at() else {
            let failed = Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
            return self.truth_or_failed(failed, w);
        };
        self.left_meets((&place, Some(ty)), &ask, at, w)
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
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        self.recording = was_recording;
        let asked = ty
            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))
            .and_then(|ty| {
                let value = self.atom(&Atom::held(place, Moment::After), ty, at, w)?;
                self.asked_at(value, ty, &ask.path, ask.refine, at, w)
            });
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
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

    /// That the rule of a state `rule` holds before any step: of any one of the
    /// many instances of its machine, where none of them takes the step.
    fn rule_before(&mut self, rule: HeldRule<'m>, w: &mut W) -> Truthful<'m, W> {
        let contract = opened_rule(self.model, rule.id())?;
        if let Some(of) = rule.every() {
            return self.before_of_every(of, contract, w);
        }
        let step = self.plan().and_then(|plan| plan.step());
        if let Some(of) = step.and_then(|step| step.given_of_any(rule.id())) {
            return self.before_of_any(of, contract, w);
        }
        let goal = self.head().over(Opens::Goal, (Moment::Before, None));
        self.rule_in(contract, (goal, Vec::new()), w)
    }

    /// That the rule of a state `contract` holds, before any step, of any one
    /// of the many instances of the machine `of` there is.
    fn before_of_any(
        &mut self,
        of: MachineRef<'m>,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let one = of.any_member();
        let was = self.is_member(of, (&one, Moment::Before), w)?;
        let head = Opening {
            instance: one.into(),
            ..self.head().over(Opens::Goal, (Moment::Before, None))
        };
        let holds = self.framed(head, Vec::new(), |session| session.implied(contract, w))?;
        Ok(then(was, &holds, w))
    }

    /// That the rule of a state `contract` holds, before any step, of each of
    /// the many instances of the machine `of` there is.
    fn before_of_every(
        &mut self,
        of: MachineRef<'m>,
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
                ..s.head().over(Opens::Callee, (Moment::Before, None))
            };
            s.framed(head, Vec::new(), |session| session.implied(contract, w))
        };
        self.of_each_instance(of, holds_of, w)
    }

    /// That `holds_of` says so, before any step, of each of the many instances
    /// of the machine `of` there is.
    fn of_each_instance(
        &mut self,
        of: MachineRef<'m>,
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
        let collection = self.atom(&Atom::held(each, Moment::Before), ty, at, w)?;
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

    /// That `machine` is in an initial state before any step, as is each
    /// instance of one that runs many.
    fn in_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        if machine.collection().is_none() {
            return self.one_initial(machine, w);
        }
        let of_one = |s: &mut Self, one: Meant<'m, W>, w: &mut W| {
            let mut held = one;
            for field in machine.state().path() {
                let holder = held.ty;
                held = s.carried_field(held, *field, holder, w)?;
            }
            s.is_initial(machine, &held, w)
        };
        self.of_each_instance(machine, of_one, w)
    }

    /// That the one instance of `machine` a step is asked of is in an initial
    /// state before any step.
    fn one_initial(&mut self, machine: MachineRef<'m>, w: &mut W) -> Truthful<'m, W> {
        let held = self.state_meant(machine, Moment::Before, w)?;
        self.is_initial(machine, &held, w)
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
        let Some(step) = self.plan().and_then(|plan| plan.step()) else {
            return;
        };
        self.pending_replaced = false;
        let replaced = self.step_replaced(step.machine(), w);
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
        let step = self.plan().and_then(|plan| plan.step());
        let reads_collection = step.is_some_and(|step| {
            step.machine().collection().is_some_and(|each| {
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
            && let Some(step) = step
        {
            let before = self.step_replaced_before(step.machine(), w);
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
        let Some(step) = self.plan().and_then(|plan| plan.step()) else {
            return;
        };
        let Some(each) = step.machine().collection() else {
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
    /// place `one` holds before the step.
    fn is_member(
        &mut self,
        machine: MachineRef<'m>,
        (one, moment): (&Place, Moment),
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
        let one = self.atom(&Atom::held(one, Moment::Before), member, at, w)?;
        self.in_collection(one, collection, &Common::At(member), at, w)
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
        let at = machine.at();
        let (doer, shape) = (machine.doer(), self.shape(ty)?);
        let there = self.is_member(machine, (&doer, Moment::Before), w)?;
        let left = self.is_member(machine, (&doer, called), w)?;
        let member = machine.instance_ty().unwrap_or(ty);
        let was = self.atom(&Atom::held(&doer, Moment::Before), member, at, w)?;
        let was = self.value(was, w)?;
        let mut sets = Vec::with_capacity(2);
        for moment in [called, Moment::After] {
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
        let called = (self.plan()).map_or(Moment::Before, |plan| plan.before(Moment::After));
        if (self.plan().and_then(|plan| plan.step())).is_some_and(|step| step.exits()) {
            return self.step_removed(machine, (each, ty), called, w);
        }
        let mut all = Vec::new();
        let mut sets = Vec::new();
        for (moment, stood) in [
            (Moment::Before, Moment::Before),
            (called, Moment::Before),
            (Moment::After, Moment::After),
        ] {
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
