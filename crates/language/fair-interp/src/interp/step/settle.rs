//! Multi-stage settlement chains for `◇ P`: a root [`DesignStep`] followed by
//! receiver steps for each item sent, in delivery order.

use std::ops::Range;

use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{MachineRef, StepRef};
use fair_sema::model::machine::Event;
use fair_sema::model::place::{Place, Reach};
use fair_sema::model::rests::GoalOf;
use fair_sema::model::steps::DesignStep;
use fair_syntax::NodeRef;
use fair_terms::TermRef;
use fair_value::NoValue;

use crate::moment::Moment;

use super::super::atom::Run;
use super::super::handles::{Given, GivenOf, HeldRule, Why};
use super::super::plan::StepPlan;
use super::super::session::{
    Across, Interpreting, Meaning, Meant, Opening, Opens, OverDesign, Session, Truthful,
};
use super::super::theory::{Theory, World};
use super::super::truths::{self, both, then};
use super::{CallStop, Called, Taking};

/// One recorded `send` call's guard condition and argument value.
type SentRow<'m, W> = (Option<<W as Theory<'m>>::Truth>, Option<Meaning<'m, W>>);

/// Why a receiver hop in a settle chain takes no receiver step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkipHop {
    /// The sending call's condition did not hold, so nothing was sent.
    Unsent,
    /// The item arrived, but no transition of the receiver took it from its
    /// state at that moment (unhandled state or false guards).
    Untaken,
    /// The flow carries no delivery promise, so the item may never arrive.
    Dropped,
}

/// One receiver hop after stage 0 in a settle chain.
#[derive(Clone, Copy, Debug)]
pub struct SettleHop<'m> {
    /// Which earlier stage (`0` for root, or `1..`) made the `send` call.
    pub from_stage: usize,
    /// The AST node of the `send(...)` call in `from_stage`.
    pub send_at: NodeRef,
    /// The receiver machine taking the item.
    pub receiver: MachineRef<'m>,
    /// The event delivered to `receiver`.
    pub event: Event,
    /// The transition `receiver` takes on `event`, or `None` when skipped.
    pub step: Option<StepRef<'m>>,
    /// Why this hop takes no step, when `step` is `None`.
    pub skip: Option<SkipHop>,
}

/// A multi-stage chain for deciding `◇ P`: stage 0 is `root`, followed by
/// receiver `hops` in delivery order.
#[derive(Clone, Debug)]
pub struct Settle<'m> {
    /// The `◇ P` rule being checked.
    pub rule: Declared<'m, kind::Rule>,
    /// The predicate `P` inside `◇ P`.
    pub target: TermRef<'m>,
    /// Stage 0: the step that changes what `P` reads or starts a send chain.
    pub root: DesignStep<'m>,
    /// Receiver hops in delivery order.
    pub hops: Vec<SettleHop<'m>>,
    /// Whether `P` is assumed at `Moment::Before` (true for ordered/local chains;
    /// false under `DeliveryMode::Newest`, where `P` must hold after the newest
    /// item alone regardless of what the receiver held).
    pub assume_before: bool,
    /// Places written by non-root steps that may run between a send and its take;
    /// reopened before each hop with state rules given there.
    pub between: Reach,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Runs every stage of `settle` in order, threading each sent value into
    /// its receiver hop via `Opening::brought`.
    pub(super) fn take_settle(
        &mut self,
        plan: &StepPlan<'m>,
        settle: &Settle<'m>,
        w: &mut W,
    ) -> Vec<Taking<'m, W>> {
        let mut stage_made: Vec<Range<usize>> = Vec::with_capacity(1 + settle.hops.len());
        let stage0 = &plan.stages[0];
        let moments0 = (plan.moment(stage0.start), plan.moment(stage0.end));
        let made_start0 = self.outer.made.len();
        let mut cursor = CallStop::All;
        let stage0_takings = match settle.root {
            DesignStep::Machine(step) => {
                let only_own = settle.root.has_sent_event(self.within.waits());
                let (takings, _) = self.take_step_between(
                    plan,
                    &stage0.calls,
                    stage0.served_rule,
                    step,
                    None,
                    moments0,
                    None,
                    only_own,
                    &mut cursor,
                    w,
                );
                if stage0.replaces {
                    let replaced =
                        self.step_replaced_between(step.machine(), step.exits(), moments0, w);
                    let given = Given::new(GivenOf::Step, None, self.model);
                    self.assume(replaced, given, w);
                }
                takings
            }
            DesignStep::Lone(lone) => {
                let (taking, _) = self.take_lone_between(
                    plan,
                    &stage0.calls,
                    stage0.served_rule,
                    lone,
                    None,
                    moments0,
                    &mut cursor,
                    w,
                );
                if stage0.replaces
                    && let Some(machine) = lone.member()
                {
                    let replaced = self.step_replaced_between(machine, false, moments0, w);
                    let given = Given::new(GivenOf::Step, None, self.model);
                    self.assume(replaced, given, w);
                }
                vec![taking]
            }
            DesignStep::End(end) => {
                self.take_end_between(
                    plan,
                    &stage0.calls,
                    stage0.served_rule,
                    end,
                    moments0,
                    &mut cursor,
                    w,
                )
                .0
            }
        };
        stage_made.push(made_start0..self.outer.made.len());

        let between_rules = self.between_rules(settle);
        let mut hop_holds: Vec<W::Truth> = Vec::new();
        let mut hop_calls: Vec<Called<'m, W>> = Vec::new();
        for (idx, hop) in settle.hops.iter().enumerate() {
            let stage_idx = idx + 1;
            let stage = &plan.stages[stage_idx];
            let moments = (plan.moment(stage.start), plan.moment(stage.end));
            if stage.has_between {
                self.assume_between_rules(&between_rules, moments.0, w);
            }
            let made_start = self.outer.made.len();
            self.run_settle_hop(
                plan,
                stage,
                stage_idx,
                hop,
                &stage_made[hop.from_stage],
                moments,
                (&mut hop_holds, &mut hop_calls),
                w,
            );
            stage_made.push(made_start..self.outer.made.len());
        }

        if hop_holds.is_empty() && hop_calls.is_empty() {
            return stage0_takings;
        }
        let extra_holds = truths::all(hop_holds, w);
        stage0_takings
            .into_iter()
            .map(|mut taking| {
                taking.holds = both(taking.holds, &extra_holds, w);
                taking.calls.extend(hop_calls.iter().cloned());
                taking
            })
            .collect()
    }

    fn between_rules(&self, settle: &Settle<'m>) -> Vec<HeldRule<'m>> {
        if settle.hops.is_empty()
            || settle
                .between
                .places()
                .is_some_and(std::collections::BTreeSet::is_empty)
        {
            return Vec::new();
        }
        self.model
            .state_rules_for(&settle.between)
            .into_iter()
            .filter(|(id, _)| *id != settle.rule.id() && self.sees_rule(*id))
            .map(|(id, many)| match many {
                Some(machine) => HeldRule::of_every(id, machine),
                None => HeldRule::new(id),
            })
            .collect()
    }

    fn assume_between_rules(&mut self, rules: &[HeldRule<'m>], moment: Moment, w: &mut W) {
        for &held in rules {
            let holds = self.held_rule_at(held, moment, w);
            let given = Given::new(GivenOf::Rule(held.id(), None), None, self.model);
            self.assume(holds, given, w);
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "running one receiver hop needs the plan, stage metadata, prior send range, moments, and accumulators"
    )]
    fn run_settle_hop(
        &mut self,
        plan: &StepPlan<'m>,
        stage: &super::super::plan::StagePlan<'m>,
        stage_idx: usize,
        hop: &SettleHop<'m>,
        from_made: &Range<usize>,
        moments: (Moment, Moment),
        (hop_holds, hop_calls): (&mut Vec<W::Truth>, &mut Vec<Called<'m, W>>),
        w: &mut W,
    ) {
        if matches!(hop.skip, Some(SkipHop::Dropped)) {
            return;
        }
        let given = || Given::new(GivenOf::Step, None, self.model);
        let Some(brought) = self.hop_brought(from_made, hop, hop_holds, w) else {
            return;
        };

        let run = Run::Stage(u16::try_from(stage_idx).unwrap_or(u16::MAX));
        let hop_head = Opening {
            instance: hop.receiver.doer().into(),
            run,
            brought: Some(brought),
            ..self.head().over(Opens::Goal, (moments.0, Some(moments.1)))
        };

        if matches!(hop.skip, Some(SkipHop::Untaken)) {
            let untaken = self.framed(hop_head, Vec::new(), |session| {
                session.untaken_by_at(hop.receiver, hop.event, moments.0, w)
            });
            if let Ok(ref truth) = untaken {
                hop_holds.push(truth.clone());
            }
            self.assume(untaken, given(), w);
            return;
        }

        let Some(recv_step) = hop.step else {
            return;
        };
        let mut cursor = CallStop::All;
        let takings = self.framed(hop_head, Vec::new(), |session| {
            let (takings, _) = session.take_step_between(
                plan,
                &stage.calls,
                stage.served_rule,
                recv_step,
                None,
                moments,
                Some(hop.event),
                false,
                &mut cursor,
                w,
            );
            if stage.replaces {
                let replaced = session.step_replaced_between(
                    recv_step.machine(),
                    recv_step.exits(),
                    moments,
                    w,
                );
                let given = Given::new(GivenOf::Step, None, session.model);
                session.assume(replaced, given, w);
            }
            takings
        });
        let recv_place = hop.receiver.doer();
        for taking in takings {
            hop_holds.push(taking.holds);
            for mut call in taking.calls {
                if call.instance.is_none() {
                    call.instance = Some(recv_place.clone());
                }
                hop_calls.push(call);
            }
        }
    }

    /// Resolves the value brought to `hop` from `from_made` and assumes its
    /// send condition and variant match. Returns `None` when `hop` is `Unsent`
    /// or the sent value cannot be delivered.
    fn hop_brought(
        &mut self,
        from_made: &Range<usize>,
        hop: &SettleHop<'m>,
        hop_holds: &mut Vec<W::Truth>,
        w: &mut W,
    ) -> Option<Meant<'m, W>> {
        let (sent_cond, sent_val) = self.sent_from_stage(from_made, hop.send_at, w);
        let given = || Given::new(GivenOf::Step, None, self.model);
        if matches!(hop.skip, Some(SkipHop::Unsent)) {
            let not_sent = match sent_cond {
                Some(cond) => w.not(cond),
                None => w.truth_of(false),
            };
            self.assume(Ok(not_sent.clone()), given(), w);
            hop_holds.push(not_sent);
            return None;
        }
        if let Some(cond) = sent_cond {
            self.assume(Ok(cond.clone()), given(), w);
            hop_holds.push(cond);
        }
        let brought = match sent_val {
            Some(Ok(val)) => val,
            Some(Err(why)) => {
                self.assume(Err(why), given(), w);
                return None;
            }
            None => {
                let never = w.truth_of(false);
                self.assume(Ok(never.clone()), given(), w);
                hop_holds.push(never);
                return None;
            }
        };
        // Sending a collection sends each member, which cannot be unrolled
        // into a fixed chain when its size is symbolic.
        if self
            .shape(brought.ty)
            .is_ok_and(|shape| shape.element().is_some())
        {
            self.assume(Err(Why::from(NoValue::Undecided(hop.send_at))), given(), w);
            return None;
        }
        // When the sent value's type has multiple variants, this hop only runs
        // when the sent value is `hop.event`'s variant.
        if let Event::Variant(variant) = hop.event {
            let matches_variant = self
                .is_variant(brought.clone(), variant, brought.ty, w)
                .and_then(|is| is.into_truth(w));
            if let Ok(ref truth) = matches_variant {
                hop_holds.push(truth.clone());
            }
            self.assume(matches_variant, given(), w);
        }
        Some(brought)
    }

    fn sent_from_stage(
        &mut self,
        from_made: &Range<usize>,
        send_at: NodeRef,
        w: &mut W,
    ) -> SentRow<'m, W> {
        let matches: Vec<SentRow<'m, W>> = self.outer.made[from_made.clone()]
            .iter()
            .filter(|made| self.model.vocab().is_send(made.callee) && made.site.at == send_at)
            .map(|made| (made.taken.clone(), made.args.first().cloned()))
            .collect();
        match matches.as_slice() {
            [] => (Some(w.truth_of(false)), None),
            [(cond, val)] => (cond.clone(), val.clone()),
            many => {
                let any_taken = truths::any(
                    many.iter()
                        .map(|(cond, _)| cond.clone().unwrap_or_else(|| w.truth_of(true)))
                        .collect(),
                    w,
                );
                let mut first_ty = None;
                let mut cases = Vec::new();
                for (cond, val) in many {
                    let Some(val) = val else { continue };
                    let Ok(meant) = val else {
                        return (Some(any_taken), Some(val.clone()));
                    };
                    let _ = first_ty.get_or_insert(meant.ty);
                    match self.value(meant.clone(), w) {
                        Ok(value) => {
                            let guard = cond.clone().unwrap_or_else(|| w.truth_of(true));
                            cases.push((guard, value));
                        }
                        Err(why) => return (Some(any_taken), Some(Err(why))),
                    }
                }
                let Some(ty) = first_ty else {
                    return (Some(any_taken), None);
                };
                let chosen = self
                    .sort_of(ty, w)
                    .and_then(|sort| Meant::answer(w.choose(&sort, cases, true), ty, w));
                (Some(any_taken), Some(chosen))
            }
        }
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, OverDesign> {
    /// That `target` (the predicate of a `◇ P` rule) holds in a starting state,
    /// given initial machine states and the state rules touching `reads`.
    pub fn settles_at_start(
        &mut self,
        rule: Declared<'m, kind::Rule>,
        target: TermRef<'m>,
        reads: &Reach,
        w: &mut W,
    ) -> W::Truth {
        self.shows = Some(GoalOf::Claim(rule.sym()));
        let model = self.model;
        for machine in model.modelled_machines() {
            let state = machine.state();
            if reads.touches(|p| p.meets(state)) {
                let first = self.in_initial(machine, w);
                self.assume(first, Given::new(GivenOf::Step, None, model), w);
            }
        }
        let held: Vec<HeldRule<'m>> = model
            .state_rules_for(reads)
            .into_iter()
            .filter(|(id, _)| *id != rule.id() && self.sees_rule(*id))
            .map(|(id, many)| match many {
                Some(machine) => HeldRule::of_every(id, machine),
                None => HeldRule::new(id),
            })
            .collect();
        self.pending_held.extend_from_slice(&held);
        self.settled_target_before(rule, target, w)
    }

    /// Evaluates `target` of `rule` at `Moment::Before` in the rule's scope.
    pub(crate) fn settled_target_before(
        &mut self,
        rule: Declared<'m, kind::Rule>,
        target: TermRef<'m>,
        w: &mut W,
    ) -> W::Truth {
        let doer = rule
            .machine()
            .and_then(|m| m.model()?.ok())
            .map_or_else(Place::doer, |m| m.doer());
        let head = Opening {
            instance: doer.into(),
            ..self.head().over(Opens::Goal, (Moment::Before, None))
        };
        let holds = self.framed(head, Vec::new(), |s| s.truth_term(target, w));
        self.clear_goal();
        self.truth_or_failed(holds, w)
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Settle<'m>>> {
    /// That the settle chain leaves `P` true at `Moment::After` (given `P` at
    /// `Moment::Before` when `assume_before` holds, or unconditionally after
    /// the newest item otherwise).
    pub fn keeps_settled(&mut self, w: &mut W) -> W::Truth {
        let was_recording = self.recording;
        self.recording = false;
        self.ensure_taking(w);
        self.recording = was_recording;
        let settle = self.over.of.clone();
        let asked = self.settled_after(&settle, w);
        self.recording = false;
        self.assume_replaced_if_read(w);
        self.recording = was_recording;
        self.truth_or_failed(asked, w)
    }

    fn settled_after(&mut self, settle: &Settle<'m>, w: &mut W) -> Truthful<'m, W> {
        let target = settle.target;
        if settle.assume_before {
            let before_head = self.head().over(Opens::Goal, (Moment::Before, None));
            let before = self.framed(before_head, Vec::new(), |s| s.truth_term(target, w))?;
            let reach = truths::Reach::Opening(before.clone());
            let after = self.reached_by(reach, w, |s, w| {
                let after_head = s.head().over(Opens::Goal, (Moment::After, None));
                s.framed(after_head, Vec::new(), |s| s.truth_term(target, w))
            })?;
            Ok(then(before, &after, w))
        } else {
            let after_head = self.head().over(Opens::Goal, (Moment::After, None));
            self.framed(after_head, Vec::new(), |s| s.truth_term(target, w))
        }
    }
}
