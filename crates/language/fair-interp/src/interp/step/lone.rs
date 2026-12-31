//! What a session across a step no machine takes answers: a call of an effect,
//! an inherent op or a provider's definition, or an op served by the rules on
//! it alone.

use fair_names::symbols::{Doer, Group as _};
use fair_sema::model::declared::Promised;
use fair_sema::model::handles::Graded as _;
use fair_sema::model::lone::{Lone, LoneRefinement, LoneRule};
use fair_sema::model::machine::Event;
use fair_sema::model::place::Place;
use fair_sema::model::rests::GoalOf;
use fair_sema::term::Contract;
use fair_terms::{Callee, LocalRef, Logic, Passed};

use super::super::atom::{Atom, AtomOf};
use super::super::handles::{Given, GivenOf, HeldRule, Why};
use super::super::machine::opened_rule;
use super::super::plan::{Planned, StepPlan};
use super::super::precondition::{CallIndex, CallRule, post_of};
use super::super::session::{
    Across, BoundLocals, CallReading, Interpreting, LocalBound, MadeAt, Opening, Opens, Session,
    Truthful,
};
use super::super::theory::{Theory, World};
use super::{CallStop, Called, Parts, Taking, taken_op};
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
            return taken_op(lone.op(), contract);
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
    /// those that say what it does, and the rules of each call those name.
    pub(super) fn take_lone(
        &mut self,
        plan: &StepPlan<'m>,
        lone: Lone<'m>,
        cursor: &mut CallStop<'m, W>,
        w: &mut W,
    ) -> (Taking<'m, W>, Option<Truthful<'m, W>>) {
        let opened = lone.doer().map(|doer| self.model.bodies().open(doer));
        let params = match opened {
            Some(Ok(Some(opened))) => opened.params(),
            Some(Ok(None) | Err(_)) | None => Box::new([]),
        };
        let goal = (self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)));
        let mut parts: Parts<'m, W> = Vec::new();
        let mut calls = Vec::new();
        self.framed(goal, passed_locals(lone, &params), |session| {
            for made in &plan.calls {
                session.made_call(plan, made, (&mut parts, &mut calls), cursor, w);
            }
            session.makes_lone(lone, &params, w);
            session.finish_lone(lone, (&mut parts, &mut calls), cursor, w);
        });
        for (of, part) in parts {
            let given = Given::new(of, None, self.model);
            self.assume(part, given, w);
        }
        let asked = match cursor {
            CallStop::All => None,
            CallStop::At { extracted, .. } => extracted.take().and_then(Result::transpose),
        };
        let taking = Taking {
            event: lone.op().map(Event::Op),
            holds: w.truth_of(true),
            calls,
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
                let named = self.named_len();
                for rule in lone.says() {
                    let holds = opened_rule(self.model, *rule).and_then(|contract| {
                        let bound = self.lone_locals(lone, contract);
                        calls.push(Called {
                            rule: *rule,
                            run: self.head().run.clone(),
                            types: Vec::new(),
                            bound: bound.clone(),
                            moments,
                        });
                        let frame = (self.head()).over(Opens::Callee, (moments.0, Some(moments.1)));
                        self.rule_in(contract, (frame, bound), w)
                    });
                    let of = match lone.doer() {
                        Some(_) => GivenOf::Rule(*rule, None),
                        None => GivenOf::Serves(*rule),
                    };
                    parts.push((of, holds));
                }
                self.named_calls(named, parts, w);
                self.tie_gaves(w);
            }
            CallStop::At {
                target: CallIndex::Own,
                recording,
                extracted,
                ..
            } => {
                self.tie_gaves(w);
                let (rules, err) = self.lone_call_rules(lone, moments);
                let prev_recording = self.recording;
                self.recording = *recording;
                *extracted = Some(match err {
                    Some(why) => Err(why),
                    None => self.call_asks(rules, moments.1, w),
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
                self.tie_gaves(w);
                // Whoever calls an effect meets what its rules ask of the state before.
                if lone.asks_its_caller() {
                    let (rules, _) = self.lone_call_rules(lone, moments);
                    if let Ok(Some(met)) = self.call_asks(rules, moments.1, w) {
                        parts.push((GivenOf::Step, Ok(met)));
                    }
                }
                if self.has_waiting_made_reads() {
                    let following = std::mem::take(following);
                    let mut touched_post = self.register_later_calls(following, *target_from, w);
                    let (rules, _) = self.lone_call_rules(lone, moments);
                    let before_atoms = self.atom_count();
                    self.register_deterministic_made_calls(&rules, w);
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

    /// The rules that say what `lone` does, as those of one call between
    /// `moments`, with why the first that does not read does not.
    fn lone_call_rules(
        &self,
        lone: Lone<'m>,
        moments: (Moment, Moment),
    ) -> (Vec<CallRule<'m, W>>, Option<Why>) {
        let mut rules = Vec::new();
        let mut err = None;
        for rule in lone.says() {
            match opened_rule(self.model, *rule) {
                Ok(contract) => rules.push(CallRule {
                    contract,
                    frame: (self.head()).over(Opens::Callee, (moments.0, Some(moments.1))),
                    bound: self.lone_locals(lone, contract),
                    post: post_of(self.model, contract),
                }),
                Err(why) => err = err.or(Some(why)),
            }
        }
        (rules, err)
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
            Planned::Step(_) => None,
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

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, LoneRule<'m>>> {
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

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, LoneRefinement<'m>>> {
    /// That the part of the place the refinement it was opened from names
    /// meets the refinement as the step leaves it.
    pub fn still_meets(&mut self, w: &mut W) -> W::Truth {
        let step = self.over.of.step();
        self.shows = (step.doer().filter(|_| step.is_of_definition()))
            .map(|of: Doer| GoalOf::Types(of.symbol()));
        let written = self.over.of.written();
        let (place, ask, ty) = (written.place().clone(), written.ask().clone(), written.ty());
        self.left_meets((&place, Some(ty)), &ask, step.at(), w)
    }
}
