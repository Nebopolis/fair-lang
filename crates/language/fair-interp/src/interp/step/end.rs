//! What a session across an end step of a lifespan answers: a clean end between
//! steps, or a cut after a call of a step in the lifespan.

use fair_names::symbols::RuleId;
use fair_sema::model::lifespan::{EndRefinement, EndRule, EndStep};
use fair_sema::model::place::Place;
use fair_terms::{LocalRef, Passed};

use super::super::atom::Atom;
use super::super::gave::OfCall;
use super::super::handles::{Given, GivenOf, HeldRule, Why};
use super::super::machine::opened_rule;
use super::super::outcome::{Outcome, Typing};
use super::super::plan::StepPlan;
use super::super::precondition::CallIndex;
use super::super::session::{
    Across, BoundLocals, Interpreting, LocalBound, Opening, Opens, Session,
};
use super::super::theory::{Theory, World};
use super::super::truths::{self, then};
use super::{CallAsked, CallStop, Called, Parts, Taking, taken_op};
use crate::moment::Moment;

fn bound_given<'m, W: Theory<'m>>(
    given: &[(Passed, Place)],
    params: &[LocalRef<'m>],
) -> BoundLocals<'m, W> {
    (params.iter().zip(given.iter()))
        .map(|(local, (_, place))| {
            let at = Atom::held(place, Moment::Before);
            (*local, LocalBound::Place(at))
        })
        .collect()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives what `end`, an end step of a lifespan, says: for a cut, the prefix
    /// of calls before the cut (under its guard if it cuts a machine transition
    /// or served-op rule), followed by the lifespan ending (every machine in
    /// the lifespan lands in an initial state, and start-outcome rules set
    /// their targets from `before_end` to `Moment::After`).
    pub(super) fn take_end(
        &mut self,
        plan: &StepPlan<'m>,
        end: EndStep<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        let before_end = plan.before(Moment::After);
        if let Some((step, _)) = end.cut_case() {
            return self.take_end_cut_case(plan, end, step, before_end, cursor, w);
        }
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        let mut bound = Vec::new();
        if let Some((op, rule, _, _)) = end.cut_served() {
            match opened_rule(self.model, rule) {
                Ok(contract) => {
                    bound = taken_op(Some(op), contract);
                    if let Some(when) = contract.when() {
                        let head = self.head().over(Opens::Goal, (Moment::Before, None));
                        let holds = self.framed(head, bound.clone(), |s| s.truth_term(when, w));
                        parts.push((GivenOf::Step, holds));
                    }
                }
                Err(why) => parts.push((GivenOf::Step, Err(why))),
            }
        } else if let Some((doer, _, given, _)) = end.cut_lone() {
            let params = match self.model.bodies().open(doer) {
                Ok(Some(opened)) => opened.params(),
                Ok(None) | Err(_) => Box::new([]),
            };
            bound = bound_given(given, &params);
        }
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
            session.finish_end(end, before_end, (&mut parts, &mut calls), cursor, w);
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
            event: Some(fair_sema::model::machine::Event::Variant(
                end.cuts_event().unwrap_or_else(|| end.ends_event()),
            )),
            holds: w.truth_of(true),
            calls,
        };
        (vec![taking], asked)
    }

    /// Runs a cut of a machine transition case step, for each guard event of the case.
    fn take_end_cut_case(
        &mut self,
        plan: &StepPlan<'m>,
        end: EndStep<'m>,
        step: fair_sema::model::handles::StepRef<'m>,
        before_end: Moment,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        let events = match step.on_events() {
            Ok(events) => events,
            Err(why) => {
                let given = Given::new(GivenOf::Step, None, self.model);
                self.assume(Err(Why::Error(why.clone())), given, w);
                return (Vec::new(), Err(Why::Error(why.clone())));
            }
        };
        let mut each = Vec::with_capacity(events.len());
        let mut whole = Vec::with_capacity(events.len());
        let mut asked = Ok(Vec::new());
        let tags = self.event_tags(events.len(), step.at(), w);
        let read_before = self.innermost().atoms.len();
        let cut_event =
            fair_sema::model::machine::Event::Variant(end.cuts_event().unwrap_or_else(|| end.ends_event()));
        for (take, tag) in events.iter().zip(tags) {
            if let CallStop::At {
                next_direct, later, ..
            } = cursor
            {
                *next_direct = 0;
                later.clear();
                self.innermost_mut().atoms.truncate(read_before);
            }
            let left = self.state_left(step, Moment::Before, w);
            let mut parts: Parts<'m, W> = vec![(GivenOf::Step, left.clone())];
            let mut taken: Vec<Result<W::Truth, Why>> = vec![left];
            taken.extend(tag.clone().map(Ok));
            let mut calls = Vec::new();
            let goal = Opening {
                gave_of: OfCall::first(),
                ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
            };
            self.framed(goal, Vec::new(), |session| {
                let guard = session.step_guard(step, take.guard, w);
                taken.push(guard.clone());
                parts.push((GivenOf::Step, guard));
                let made = if cursor.is_before_all() {
                    &[]
                } else {
                    &plan.calls[..]
                };
                for made in made {
                    session.made_call(plan, made, (&mut parts, &mut calls), cursor, w);
                }
                session.finish_end(end, before_end, (&mut parts, &mut calls), cursor, w);
            });
            let taken: Vec<W::Truth> = taken.into_iter().filter_map(Result::ok).collect();
            let holds = truths::all(taken, w);
            if let CallStop::At { extracted, .. } = cursor {
                let of_event = std::mem::replace(extracted, Ok(Vec::new()));
                asked = asked.and_then(|mut asked| {
                    asked.extend(of_event?.into_iter().map(|one| super::super::outcome::Asks {
                        holds: then(holds.clone(), &one.holds, w),
                        ..one
                    }));
                    Ok(asked)
                });
            }
            each.push(Taking {
                event: Some(cut_event),
                holds,
                calls,
            });
            whole.push((tag, parts));
        }
        self.assume_events(whole, w);
        (each, asked)
    }

    fn finish_end(
        &mut self,
        end: EndStep<'m>,
        before_end: Moment,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) {
        let moments = (before_end, Moment::After);
        match cursor {
            CallStop::All => {
                // Every machine in the lifespan lands in an initial state at Moment::After.
                for machine in end.machines() {
                    let first = self.one_initial_at(machine, Moment::After, w);
                    parts.push((GivenOf::Step, first));
                    if machine.collection().is_some() {
                        let all = self.in_initial_at(machine, Moment::After, w);
                        parts.push((GivenOf::Step, all));
                    }
                }
                // Start-outcome rules (`:=` / `:∈`) set their targets from `before_end` to `After`.
                let named = self.named_len();
                for &rule in end.says() {
                    let given = GivenOf::Rule(rule, None);
                    let holds = opened_rule(self.model, rule).and_then(|contract| {
                        calls.push(Called {
                            rule,
                            given,
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: Vec::new(),
                            moments,
                            gave_of: OfCall::first(),
                        });
                        let frame = self
                            .head()
                            .over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.rule_in(contract, (frame, Vec::new()), w)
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
                        self.register_later_calls(std::mem::take(following), w);
                        return;
                    }
                    CallIndex::Own => None,
                    CallIndex::May(nth) => Some(*nth),
                };
                let was_recording = std::mem::replace(&mut self.recording, *recording);
                *extracted = self.end_asked(end, before_end, nth, w);
                self.recording = was_recording;
            }
        }
    }

    /// What the start-outcome rules of `end` ask (that the outcome stated by `:=` / `:∈` meets
    /// all rules of the start and every machine's initial state).
    fn end_asked(
        &mut self,
        end: EndStep<'m>,
        before_end: Moment,
        nth: Option<usize>,
        w: &mut W,
    ) -> CallAsked<'m, W> {
        let rule_of = |s: &Self, rule: RuleId| {
            let contract = opened_rule(s.model, rule)?;
            let moments = (before_end, Some(Moment::After));
            let frame = s.head().over(Opens::Callee, moments);
            Ok(s.rule_of_call((rule, contract), frame, Vec::new()))
        };
        let must = end
            .says()
            .iter()
            .map(|&rule| rule_of(self, rule))
            .collect::<Result<Vec<_>, Why>>()?;
        let may = end
            .allows()
            .iter()
            .map(|&rule| rule_of(self, rule))
            .collect::<Result<Vec<_>, Why>>()?;
        let mut otherwise = Vec::new();
        for machine in end.machines() {
            if let Some(state) = machine.initial_states().into_iter().next() {
                let is = self.fin(state.id(), machine.state_ty())?;
                let is = self.value(is, w)?;
                otherwise.push((Atom::held(machine.state(), Moment::After), is));
            }
        }
        let outcome = Outcome {
            to: Moment::After,
            otherwise,
            typing: Typing::WrittenAgain,
        };
        let mut beside = |s: &mut Self, w: &mut W| {
            end.machines()
                .map(|machine| s.one_initial_at(machine, Moment::After, w))
                .collect()
        };
        self.own_asked((must, may), nth, outcome, &mut beside, w)
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, EndRule<'m>>> {
    /// That the lifespan end step keeps the rule it was opened from: a rule of a state
    /// after it where that held before, and any other across it.
    pub fn keeps_end(&mut self, w: &mut W) -> W::Truth {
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
                return self.kept_of_any((any, contract), moments, None, w);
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

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, EndRefinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement after the lifespan end step.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        let step = self.over.of.step();
        let written = self.over.of.written();
        let (place, ask, ty) = (written.place().clone(), written.ask().clone(), written.ty());
        self.left_meets((&place, Some(ty)), &ask, step.at(), w)
    }
}
