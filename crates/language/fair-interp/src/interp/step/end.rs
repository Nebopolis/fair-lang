//! What a session across an end step of a lifespan answers: a clean end between
//! steps, or a cut after a call of a step in the lifespan.

use fair_names::symbols::RuleId;
use fair_sema::model::lifespan::{CutStep, EndStep};

use super::super::atom::Atom;
use super::super::gave::OfCall;
use super::super::handles::{Given, GivenOf, Why};
use super::super::machine::opened_rule;
use super::super::outcome::{Outcome, Typing};
use super::super::plan::StepPlan;
use super::super::precondition::CallIndex;
use super::super::session::{Opening, Opens, Session};
use super::super::theory::World;
use super::{CallAsked, CallStop, Called, Parts, Taking};
use crate::moment::Moment;

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives what `end`, an end step of a lifespan, says: for a cut, the cut step
    /// stopped after its prefix of calls followed by the lifespan ending; for a
    /// clean end, the lifespan ending directly from `Moment::Before`.
    pub(super) fn take_end(
        &mut self,
        plan: &StepPlan<'m>,
        end: EndStep<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Vec<Taking<'m, W>>, CallAsked<'m, W>) {
        if let Some((cut, _)) = end.cut() {
            return match cut {
                CutStep::Machine(step) => self.take_step(plan, step, Some(end), cursor, w),
                CutStep::Lone(lone) => {
                    let (taking, asked) = self.take_lone(plan, lone, Some(end), cursor, w);
                    (vec![taking], asked)
                }
            };
        }
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        let goal = Opening {
            gave_of: OfCall::first(),
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        self.framed(goal, Vec::new(), |session| {
            session.finish_end(end, Moment::Before, (&mut parts, &mut calls), cursor, w);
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
            event: Some(end.event()),
            holds: w.truth_of(true),
            calls,
        };
        (vec![taking], asked)
    }

    /// Finishes an end step of a lifespan from `before_end` to `Moment::After`:
    /// every machine in the lifespan lands in an initial state, and start-outcome
    /// rules (`:=` / `:∈`) set their targets.
    pub(super) fn finish_end(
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
                for machine in end.machines() {
                    let first = self.one_initial_at(machine, Moment::After, w);
                    parts.push((GivenOf::Step, first));
                    if machine.collection().is_some() {
                        let all = self.in_initial_at(machine, Moment::After, w);
                        parts.push((GivenOf::Step, all));
                    }
                }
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
            ever_stated: self.model.stated_by_rules(
                &fair_sema::model::place::Place::doer(),
                end.says().iter().chain(end.allows()).copied(),
            ),
        };
        let mut beside = |s: &mut Self, w: &mut W| {
            end.machines()
                .map(|machine| s.one_initial_at(machine, Moment::After, w))
                .collect()
        };
        self.own_asked((must, may), nth, outcome, &mut beside, w)
    }
}
