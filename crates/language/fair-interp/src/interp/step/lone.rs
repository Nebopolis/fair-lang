//! What a session across a step no machine takes answers: a call of an effect,
//! an inherent op or a provider's definition, or an op served by the rules on
//! it alone.

use fair_names::symbols::{AnswerId, Doer, OpId, RuleId};
use fair_sema::model::declared::Promised;
use fair_sema::model::every::{AskedRefinement, AskedRule, Unmachined};
use fair_sema::model::handles::Graded as _;
use fair_sema::model::lifespan::EndStep;
use fair_sema::model::lone::Lone;
use fair_sema::model::machine::Event;
use fair_sema::model::place::Place;
use fair_sema::model::rests::GoalOf;
use fair_sema::term::Contract;
use fair_terms::{Callee, LocalRef, Logic, Passed, ReadBy};

use super::super::atom::{Atom, AtomOf};
use super::super::gave::OfCall;
use super::super::handles::{Given, GivenOf, HeldRule, Why};
use super::super::machine::opened_rule;
use super::super::outcome::{CallLeft, Outcome, Typing, op_written_places};
use super::super::plan::{Planned, StepPlan};
use super::super::precondition::{CallIndex, CallRule};
use super::super::session::{
    Across, BoundLocals, CallReading, Interpreting, LocalBound, MadeAt, Opening, Opens, Session,
    Truthful,
};
use super::super::theory::{Theory, World};
use super::super::truths;
use super::{CallAsked, CallStop, Called, Parts, Taking, taken_op};
use crate::moment::Moment;

/// What the locals `params` of a body of what `lone` calls stand for: each the
/// place the call is given.
fn passed_locals<'m, W: Theory<'m>>(lone: Lone<'m>, params: &[LocalRef<'m>]) -> BoundLocals<'m, W> {
    (params.iter().zip(lone.given()))
        .map(|(local, (_, place))| {
            let at = Atom::held(place, Moment::Before);
            (*local, LocalBound::Place(at))
        })
        .collect()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// What the locals of `contract`, a rule that says what `lone` does, stand
    /// for: what it is given and what it answers.
    fn lone_locals(&self, lone: Lone<'m>, contract: Contract<'m>) -> BoundLocals<'m, W> {
        if lone.doer().is_none() {
            let mut bound = taken_op(lone.op(), contract);
            let inputs = contract.answering().inputs;
            for (passed, place) in lone.given() {
                let Passed::Input(at) = passed else { continue };
                // The call may write what it is given.
                for (local, stands) in &mut bound {
                    if inputs.get(at) == Some(&Some(*local)) {
                        *stands = LocalBound::Place(Atom::held(place, Moment::Before));
                    }
                }
            }
            return bound;
        }
        let mut bound = passed_locals(lone, &contract.params());
        let answer = match lone.op() {
            Some(op) => Atom::of(AtomOf::Answer(op)),
            None => self.head().site(lone.at()).result(),
        };
        bound.extend((contract.result()).map(|local| (local, LocalBound::Place(answer))));
        bound
    }

    /// Gives what `lone` says: the rules of each call it makes, in order, then
    /// those that say what it does (or, when `end` is `Some`, the lifespan ending there).
    pub(super) fn take_lone(
        &mut self,
        plan: &StepPlan<'m>,
        lone: Lone<'m>,
        end: Option<EndStep<'m>>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Taking<'m, W>, CallAsked<'m, W>) {
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        let params: Box<[LocalRef<'m>]>;
        let bound = if let Some(rule) = plan.served_rule {
            params = Box::new([]);
            let (bound, guard) = self.served_cut_binding(rule, |s, c| s.lone_locals(lone, c), w);
            if let Some(holds) = guard {
                parts.push((GivenOf::Step, holds));
            }
            bound
        } else {
            let opened = lone.doer().map(|doer| self.model.bodies().open(doer));
            params = match opened {
                Some(Ok(Some(opened))) => opened.params(),
                Some(Ok(None) | Err(_)) | None => Box::new([]),
            };
            passed_locals(lone, &params)
        };
        let goal = Opening {
            gave_of: OfCall::first(),
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        self.framed(goal, bound, |session| {
            let made = if cursor.is_before_all() {
                &[]
            } else {
                &plan.calls[..]
            };
            for made in made {
                session.made_call(plan, made, (&mut parts, &mut calls), cursor, w);
            }
            if let Some(end) = end {
                let before_end = plan.before(Moment::After);
                session.finish_end(end, before_end, (&mut parts, &mut calls), cursor, w);
            } else {
                session.makes_lone(lone, &params, w);
                session.finish_lone(lone, (&mut parts, &mut calls), cursor, w);
            }
        });
        for (of, part) in parts {
            let given = Given::new(of, None, self.model);
            self.assume(part, given, w);
        }
        let asked = match cursor {
            CallStop::All => Ok(Vec::new()),
            CallStop::At { extracted, .. } => std::mem::replace(extracted, Ok(Vec::new())),
        };
        let taking = Taking {
            event: end
                .map(|end| end.event())
                .or_else(|| lone.op().map(Event::Op)),
            holds: w.truth_of(true),
            calls,
            stays: Vec::new(),
        };
        (taking, asked)
    }

    /// Notes the call that `lone` is, of what takes `params`, as one the step
    /// makes, which a rule of every step may name.
    fn makes_lone(&mut self, lone: Lone<'m>, params: &[LocalRef<'m>], w: &mut W) {
        let Some(doer) = lone.doer().filter(|_| !lone.is_of_definition()) else {
            return;
        };
        let callee = Callee::from(doer);
        let args = params.iter().zip(lone.given()).map(|(local, (_, place))| {
            let at = Atom::held(place, Moment::Before);
            self.atom(&at, local.ty(), lone.at(), w)
        });
        let made = MadeAt {
            callee,
            taken: None,
            args: args.collect(),
            types: params.iter().map(|local| local.ty()).collect(),
            gives_at: self.gives_at(callee, &[]).types,
            site: self.head().site(lone.at()),
        };
        self.innermost_mut().made.push(made);
    }

    fn finish_lone(
        &mut self,
        lone: Lone<'m>,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        let moments = (Moment::Before, Moment::After);
        match cursor {
            CallStop::All => {
                if let (Ok(must), Ok(may)) = (
                    self.lone_rules(lone, lone.says()),
                    self.lone_rules(lone, lone.allows()),
                ) {
                    let mut excluded = Vec::new();
                    if self.plan().is_some_and(|plan| plan.replaces)
                        && let Some(each) = lone.member().and_then(|of| of.collection())
                    {
                        excluded.push(Atom::held(each, Moment::After));
                    }
                    self.left_at.push(CallLeft {
                        to: Moment::After,
                        tag: self.event_tag.clone(),
                        must: must.into(),
                        may: may.into(),
                        excluded,
                    });
                }
                let named = self.named_len();
                for rule in lone.says() {
                    let given = match lone.doer() {
                        Some(_) => GivenOf::Rule(*rule, None),
                        None => GivenOf::Serves(*rule),
                    };
                    let holds = opened_rule(self.model, *rule).and_then(|contract| {
                        let bound = self.lone_locals(lone, contract);
                        calls.push(Called {
                            rule: *rule,
                            given,
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: bound.clone(),
                            moments,
                            gave_of: OfCall::first(),
                        });
                        let frame = (self.head()).over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.rule_in(contract, (frame, bound), w)
                    });
                    parts.push((given, holds));
                }
                self.named_calls(named, parts, w);
                self.settle_gaves((parts, calls), w);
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
                        self.met_by_caller(lone, parts, w);
                        self.register_later_calls(std::mem::take(following), w);
                        return;
                    }
                    CallIndex::Own => None,
                    CallIndex::May(nth) => Some(*nth),
                };
                let was_recording = std::mem::replace(&mut self.recording, *recording);
                *extracted = self.lone_asked(lone, nth, w);
                self.recording = was_recording;
            }
        }
    }

    /// Gives what the rules of `lone` ask of the state before it, where it is a call that
    /// whoever makes it meets that.
    fn met_by_caller(&mut self, lone: Lone<'m>, parts: &mut Parts<'m, W>, w: &mut W) {
        if !lone.asks_its_caller() {
            return;
        }
        match self.lone_rules(lone, lone.says()) {
            Ok(rules) => {
                let met = self.asked_before(&rules, w).into_iter();
                parts.extend(met.map(|one| (one.of.given(), one.holds)));
            }
            Err(why) => parts.push((GivenOf::Step, Err(why))),
        }
    }

    /// What the rules that say what `lone` does ask, or those with the outcome that the
    /// `nth` graded `may` states. What an effect asks of the state before is its caller's to
    /// meet.
    fn lone_asked(&mut self, lone: Lone<'m>, nth: Option<usize>, w: &mut W) -> CallAsked<'m, W> {
        let must = self.lone_rules(lone, lone.says())?;
        let may = self.lone_rules(lone, lone.allows())?;
        let mut met = Vec::new();
        self.met_by_caller(lone, &mut met, w);
        for (of, met) in met {
            self.assume(met, Given::new(of, None, self.model), w);
        }
        let outcome = Outcome {
            to: Moment::After,
            otherwise: Vec::new(),
            // Nothing else asks what an op's contract alone leaves to be of its type.
            typing: if lone.is_promised() {
                Typing::Every
            } else {
                Typing::WrittenAgain
            },
        };
        let op_may_only = (nth.is_none() && lone.is_of_definition())
            .then(|| {
                let op = lone.op()?;
                let Doer::Answer(answer) = lone.doer()? else {
                    return None;
                };
                let no_must = self.model.promised(ReadBy::Op(op)).next().is_none();
                let has_may = !self.model.allowed_on_op(op).is_empty();
                (no_must && has_may).then_some((op, answer))
            })
            .flatten();
        let mut beside = |s: &mut Self, w: &mut W| -> Vec<Truthful<'m, W>> {
            let Some((op, answer)) = op_may_only else {
                return Vec::new();
            };
            match s.op_contract_stays(op, answer, lone.at(), w) {
                Ok(stays) => stays.into_iter().map(Ok).collect(),
                Err(why) => vec![Err(why)],
            }
        };
        self.own_asked((must, may), nth, outcome, &mut beside, w)
    }

    /// The rules `rules`, which say what `lone` does, as those of one call.
    fn lone_rules(&self, lone: Lone<'m>, rules: &[RuleId]) -> Result<Vec<CallRule<'m, W>>, Why> {
        let each = rules.iter().map(|rule| {
            let contract = opened_rule(self.model, *rule)?;
            let moments = (Moment::Before, Some(Moment::After));
            let frame = self.head().over(Opens::Callee, moments);
            let bound = self.lone_locals(lone, contract);
            Ok(self.rule_of_call((*rule, contract), frame, bound))
        });
        each.collect()
    }
    /// Builds a `CallRule` for a rule of `op`'s interface contract, evaluated against
    /// provider definition `answer`.
    fn op_contract_rule(
        &mut self,
        op: OpId,
        answer: AnswerId,
        rule: RuleId,
        w: &mut W,
    ) -> Result<CallRule<'m, W>, Why> {
        let contract = opened_rule(self.model, rule)?;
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
            let read = (answer, this.ty());
            bound.push((this, self.as_interface(LocalBound::Place(at), read, w)?));
        }
        if let Some(answer_local) = ans.answer {
            bound.push((answer_local, LocalBound::Place(Atom::of(AtomOf::Answer(op)))));
        }
        let frame = Opening {
            instance: self.standing_of(contract),
            types: self.interface_types(answer, &[]),
            mentions: true,
            ..(self.head()).over(Opens::Callee, (Moment::Before, Some(Moment::After)))
        };
        Ok(self.rule_of_call((rule, contract), frame, bound))
    }

    /// Stay obligations that `op`'s contract places on provider definition `answer`:
    /// wherever the contract states a place in some state and states nothing in the
    /// current state, the provider must leave that place unchanged.
    pub(super) fn op_contract_stays(
        &mut self,
        op: OpId,
        answer: AnswerId,
        at: fair_syntax::NodeRef,
        w: &mut W,
    ) -> Result<Vec<W::Truth>, Why> {
        let must: Vec<CallRule<'m, W>> = self
            .model
            .promised(ReadBy::Op(op))
            .map(|(rule, _)| self.op_contract_rule(op, answer, rule, w))
            .collect::<Result<_, _>>()?;
        let may: Vec<CallRule<'m, W>> = self
            .model
            .allowed_on_op(op)
            .iter()
            .map(|&rule| self.op_contract_rule(op, answer, rule, w))
            .collect::<Result<_, _>>()?;
        if must.is_empty() && may.is_empty() {
            return Ok(Vec::new());
        }
        let signed = self.model.signed();
        let provision = signed.names().symbols().owner(answer);
        let provider_ty = signed.sigs().of(provision).ok().map(|sig| sig.provider);
        let frame = Opening {
            types: self.interface_types(answer, &[]),
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        self.framed(frame, Vec::new(), |s| {
            let places = op_written_places(s, op, provider_ty)?;
            s.contract_stays(&must, &may, &places, at, w)
        })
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
        let answer = self.over.of.answer();
        let op = match self.over.plan.of {
            Planned::Lone(lone) => lone.op(),
            Planned::Step(_) | Planned::End(_) => None,
        };
        let op = op.ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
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
        let rule_holds = self.framed(goal, bound, |session| {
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
        })?;
        let stays = self.op_contract_stays(op, answer.id(), contract.then().at(), w)?;
        if stays.is_empty() {
            return Ok(rule_holds);
        }
        let all = std::iter::once(rule_holds).chain(stays).collect();
        Ok(truths::all(all, w))
    }
}

impl<'m, W: World<'m>, S: Unmachined<'m>> Interpreting<'m, W, Across<'m, AskedRule<'m, S>>> {
    /// That the step keeps the rule it was opened from: a rule of a state after
    /// it where that held before, and any other across it.
    pub fn keeps_rule(&mut self, w: &mut W) -> W::Truth {
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        let of = self.over.of;
        let id = of.rule().id();
        if of.is_state() {
            self.activate_held(&[HeldRule::new(id)], w);
        }
        self.recording = was_recording;
        let asked = opened_rule(self.model, id).and_then(|contract| {
            let moments = if of.is_state() {
                (Moment::After, None)
            } else {
                (Moment::Before, Some(Moment::After))
            };
            if let Some(any) = of.any() {
                return self.kept_of_any((any, contract), moments, of.step().op(), w);
            }
            let goal = self.head().over(Opens::Goal, moments);
            self.rule_in(contract, (goal, Vec::new()), w)
        });
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }
}

impl<'m, W: World<'m>, S: Unmachined<'m>> Interpreting<'m, W, Across<'m, AskedRefinement<'m, S>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as the step leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        let step = self.over.of.step();
        self.shows = step.shows_types();
        let written = self.over.of.written();
        let (place, ask, ty) = (written.place().clone(), written.ask().clone(), written.ty());
        self.left_meets((&place, Some(ty)), &ask, step.at(), w)
    }
}
