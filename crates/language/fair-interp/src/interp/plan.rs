//! The plan of a step a goal is asked across. The step's calls, at any
//! depth, are made in order, each from the moment the last left to a
//! moment of its own, and the target moves the state last. What the
//! stretch of the step that ends at a moment does not write holds there
//! what it held at the moment before.

use std::ops::Range;

use crate::moment::Moment;
use fair_names::symbols::{ComponentId, Group as _, RuleId, Sym};
use fair_sema::model::effects::Site;
use fair_sema::model::handles::{MachineRef, StepRef};
use fair_sema::model::lifespan::{CutStep, EndStep};
use fair_sema::model::lone::Lone;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, Reach, ReachesAll};
use fair_sema::model::steps::DesignStep;
use fair_sema::model::{EffectCalls, Modelled};
use fair_terms::{CallRef, Callee, StepMade};

use super::step::settle::{Settle, SkipHop};

/// One stage of a multi-stage [`Settle`] plan.
pub(super) struct StagePlan<'m> {
    /// Stretch index where this stage begins (`0` for stage 0).
    pub(super) start: usize,
    /// Stretch index where this stage ends.
    pub(super) end: usize,
    /// Calls planned for this stage.
    pub(super) calls: Vec<Made<'m>>,
    /// Whether this stage replaces a collection member of its machine.
    pub(super) replaces: bool,
    /// For a cut inside a rule serving an op, that serving rule.
    pub(super) served_rule: Option<RuleId>,
    /// Whether non-root writes were opened right before `start`.
    pub(super) has_between: bool,
}

/// A step a goal is asked across: its calls in the order made, and what
/// each stretch between two moments writes. Moment 0 is before the step,
/// and the last is after it.
#[expect(
    unnameable_types,
    reason = "returned by sealed Standing::plan while plan stays private to interp"
)]
pub struct StepPlan<'m> {
    pub(super) of: Planned<'m>,
    pub(super) calls: Vec<Made<'m>>,
    /// Per-stage plans for a multi-stage [`Settle`] plan; empty for single-stage plans.
    pub(super) stages: Vec<StagePlan<'m>>,
    /// What the stretch that ends at each moment after the first writes.
    stretches: Vec<Stretch>,
    /// The places left with any value of their types at specific stretch indices.
    sets_at: Vec<(usize, Reach)>,
    /// How many calls end before a crash stops the step, none for one that
    /// makes each.
    stops: Option<usize>,
    /// For a cut inside a rule serving an op, the serving rule whose call is cut.
    pub(super) served_rule: Option<RuleId>,
    /// Whether it leaves the collection its machine runs over with one member
    /// replaced.
    pub(super) replaces: bool,
}

/// What a plan is of.
#[derive(Clone)]
pub(super) enum Planned<'m> {
    /// A step of a machine.
    Step(StepRef<'m>),
    /// A step no machine takes.
    Lone(Lone<'m>),
    /// An end step of a lifespan (clean end or mid-step cut).
    End(EndStep<'m>),
    /// A multi-stage settle chain for `◇ P`.
    Settle(Settle<'m>),
}

/// One call a step makes, at any depth.
pub(super) struct Made<'m> {
    /// The call term in its body.
    pub(super) call: CallRef<'m>,
    /// The rules of the effect or rule-served op called.
    pub(super) rules: Vec<RuleId>,
    /// The moment it is made at and the moment it leaves.
    pub(super) from: usize,
    pub(super) to: usize,
    /// The calls of the effect's `do` list.
    pub(super) nested: Vec<Made<'m>>,
    /// Whether it ends: a crash may stop the step before.
    pub(super) ends: bool,
}

/// What one stretch of a step writes.
enum Stretch {
    /// What a call writes, or the target.
    Writes(Reach),
    /// What an effect writes, where the calls of its `do` list, which end
    /// the stretches in the range, write none of it.
    Rest { all: Reach, calls: Range<usize> },
}

/// Outcome of planning a lone step's `do` list.
enum LonePlanned {
    Calls,
    Open,
    None,
}

impl<'m> StepPlan<'m> {
    /// The plan of `step`, whose calls `layer`'s signatures say.
    pub(super) fn of(layer: &'m Modelled, step: StepRef<'m>) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::Step(step),
            calls: Vec::new(),
            stages: Vec::new(),
            stretches: Vec::new(),
            sets_at: Vec::new(),
            stops: None,
            served_rule: None,
            replaces: step.writes_member(),
        };
        plan.plan_machine_stage(layer, step);
        plan
    }

    /// The plan of `end`, an end step of a lifespan: the cut step's calls up to
    /// the cut point (if any), then the final stretch that resets `end.starts()`
    /// and advances the clock.
    pub(super) fn of_end(layer: &'m Modelled, end: EndStep<'m>, sets: Reach) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::End(end),
            calls: Vec::new(),
            stages: Vec::new(),
            stretches: Vec::new(),
            sets_at: Vec::new(),
            stops: end.cut().map(|(_, stops)| stops),
            served_rule: None,
            replaces: false,
        };
        plan.plan_end_stage(layer, end);
        plan.sets_at.push((plan.stretches.len(), sets));
        plan
    }

    /// The plan of `lone`: where it is a call, the calls of the `do` list of
    /// what it calls in order, then what it writes that they leave alone.
    pub(super) fn of_lone(layer: &'m Modelled, lone: Lone<'m>) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::Lone(lone),
            calls: Vec::new(),
            stages: Vec::new(),
            stretches: Vec::new(),
            sets_at: Vec::new(),
            stops: None,
            served_rule: None,
            replaces: lone.member().is_some(),
        };
        plan.plan_lone_stage(layer, lone);
        plan
    }

    /// The multi-stage plan of `settle`: stage 0 is `settle.root`, followed by
    /// one stage per hop in `settle.hops`.
    pub(super) fn of_settle(layer: &'m Modelled, settle: &Settle<'m>) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::Settle(settle.clone()),
            calls: Vec::new(),
            stages: Vec::with_capacity(1 + settle.hops.len()),
            stretches: Vec::new(),
            sets_at: Vec::new(),
            stops: match settle.root {
                DesignStep::End(end) => end.cut().map(|(_, stops)| stops),
                DesignStep::Machine(_) | DesignStep::Lone(_) => None,
            },
            served_rule: None,
            replaces: false,
        };
        let start0 = 0;
        let replaces0 = match settle.root {
            DesignStep::Machine(step) => {
                plan.plan_machine_stage(layer, step);
                step.writes_member()
            }
            DesignStep::Lone(lone) => {
                plan.plan_lone_stage(layer, lone);
                lone.member().is_some()
            }
            DesignStep::End(end) => {
                plan.plan_end_stage(layer, end);
                plan.sets_at
                    .push((plan.stretches.len(), settle.root.unset_starts()));
                false
            }
        };
        let calls0 = std::mem::take(&mut plan.calls);
        let served0 = plan.served_rule.take();
        plan.stops = None;
        plan.stages.push(StagePlan {
            start: start0,
            end: plan.stretches.len(),
            calls: calls0,
            replaces: replaces0,
            served_rule: served0,
            has_between: false,
        });

        let has_between = settle.between.places().is_none_or(|p| !p.is_empty());
        for hop in &settle.hops {
            let opened_between =
                has_between && !matches!(hop.skip, Some(SkipHop::Dropped | SkipHop::Unsent));
            if opened_between {
                plan.stretches.push(Stretch::Writes(settle.between.clone()));
                plan.sets_at
                    .push((plan.stretches.len(), settle.between.clone()));
            }
            let start = plan.stretches.len();
            let replaces = if let Some(recv_step) = hop.step {
                plan.plan_machine_stage(layer, recv_step);
                recv_step.writes_member()
            } else {
                false
            };
            let calls = std::mem::take(&mut plan.calls);
            let served_rule = plan.served_rule.take();
            plan.stages.push(StagePlan {
                start,
                end: plan.stretches.len(),
                calls,
                replaces,
                served_rule,
                has_between: opened_between,
            });
        }
        plan
    }

    fn plan_machine_stage(&mut self, layer: &'m Modelled, step: StepRef<'m>) {
        let each = step.machine().collection();
        self.plan_step_calls(layer, step);
        let mut target = if step.moves() {
            [step.machine().state().clone()].into_iter().collect()
        } else {
            Reach::NOTHING
        };
        // A step that serves an op writes what its rules state.
        if step.serves_op() {
            target.join(step.writes().raw().clone());
        }
        // Every step advances the clock, as std's laws of a step say.
        target.join(layer.clock());
        // A step of one instance leaves the collection with that member replaced.
        if let (Some(each), true) = (each, step.writes_member()) {
            target.join([each.clone()].into_iter().collect());
        }
        self.stretches.push(Stretch::Writes(target));
    }

    fn plan_end_stage(&mut self, layer: &'m Modelled, end: EndStep<'m>) {
        if let Some((cut, _)) = end.cut() {
            match cut {
                CutStep::Machine(step) => self.plan_step_calls(layer, step),
                CutStep::Lone(lone) => {
                    self.plan_lone_calls(layer, lone);
                }
            }
        }
        let mut target = end.starts().clone();
        target.join(Reach::from_iter(
            end.kept_collections().iter().map(|col| col.place.clone()),
        ));
        target.join(layer.clock());
        self.stretches.push(Stretch::Writes(target));
    }

    fn plan_lone_stage(&mut self, layer: &'m Modelled, lone: Lone<'m>) {
        let mut all = lone.writes().clone();
        // Every step advances the clock. A call of an op is a part of one.
        if !lone.is_of_definition() && !lone.is_promised() {
            all.join(layer.clock());
        }
        // One that changes an instance leaves the collection with that member replaced.
        if let Some(each) = lone.member().and_then(|of| of.collection()) {
            all.join([each.clone()].into_iter().collect());
        }
        let first_stretch = self.stretches.len();
        match self.plan_lone_calls(layer, lone) {
            LonePlanned::Calls => {
                let calls = first_stretch..self.stretches.len();
                self.stretches.push(Stretch::Rest { all, calls });
            }
            LonePlanned::Open => {}
            LonePlanned::None => self.stretches.push(Stretch::Writes(all)),
        }
    }

    /// Plans the calls of a machine's `step`, stopping if `self.stops` is reached.
    fn plan_step_calls(&mut self, layer: &'m Modelled, step: StepRef<'m>) {
        let doer = step.machine().doer();
        if step.serves_op() {
            self.plan_served_cut(layer, step.serves().map(|r| r.id()), &doer);
            return;
        }
        // A call of a transition that holds an error is planned as it is written.
        if let Some(calls) = step.planned_calls() {
            let owner = step.machine().declared().sym();
            for call in calls {
                if self.is_stopped() {
                    break;
                }
                if let Some(made) = self.plan(layer, owner, &doer, call, None, &[]) {
                    self.calls.push(made);
                }
            }
        }
    }

    /// Plans the calls of a lone step, stopping if `self.stops` is reached.
    fn plan_lone_calls(&mut self, layer: &'m Modelled, lone: Lone<'m>) -> LonePlanned {
        let doer_place = Place::doer();
        let Some((doer, site)) = lone.doer().zip(lone.site()) else {
            self.plan_served_cut(layer, lone.says().iter().copied(), &doer_place);
            return LonePlanned::None;
        };
        match layer.effect_calls(doer) {
            EffectCalls::Calls(inner) => {
                let within = [Callee::from(doer)];
                for one in inner {
                    if self.is_stopped() {
                        break;
                    }
                    let made =
                        self.plan(layer, doer.symbol(), &doer_place, one, Some(&site), &within);
                    self.calls.extend(made);
                }
                LonePlanned::Calls
            }
            EffectCalls::Open(why) => {
                self.open(why);
                LonePlanned::Open
            }
            EffectCalls::None => LonePlanned::None,
        }
    }

    /// Plans the cut call named in the rules serving an op when `self.stops` is set.
    fn plan_served_cut(
        &mut self,
        layer: &'m Modelled,
        rules: impl IntoIterator<Item = RuleId>,
        doer: &Place,
    ) {
        let Some(target) = self.stops else {
            return;
        };
        let Some((rule, call, local_stops)) = layer.served_cut_call(rules, doer, target - 1) else {
            return;
        };
        self.served_rule = Some(rule);
        self.stops = Some(local_stops);
        if let Some(made) = self.plan(
            layer,
            Sym::from(rule),
            doer,
            Ok((call.callee, call)),
            None,
            &[],
        ) {
            self.calls.push(made);
        }
    }

    /// The component whose step this plan is of, if it is one component's.
    pub(super) fn caller_component(&self, layer: &'m Modelled) -> Option<ComponentId> {
        let symbols = layer.signed().names().symbols();
        match &self.of {
            Planned::Step(step) => symbols.component_of(step.machine().declared().sym()),
            Planned::Lone(lone) => lone.component(),
            Planned::End(end) => end
                .cut_machine()
                .and_then(|m| symbols.component_of(m.declared().sym())),
            Planned::Settle(_) => None,
        }
    }

    /// The step of a machine it is the plan of, none where no machine takes it.
    pub(super) const fn step(&self) -> Option<StepRef<'m>> {
        match &self.of {
            Planned::Step(step) => Some(*step),
            Planned::Lone(_) | Planned::End(_) | Planned::Settle(_) => None,
        }
    }

    /// The lifespan end step it is the plan of, none for other steps.
    pub(super) const fn end(&self) -> Option<EndStep<'m>> {
        match &self.of {
            Planned::End(end) => Some(*end),
            Planned::Step(_) | Planned::Lone(_) | Planned::Settle(_) => None,
        }
    }

    /// Whether a non-stepping member of a per-instance machine stays the same
    /// across this plan (`Step` or `Lone`, or a `Settle` rooted at neither end).
    /// Across a lifespan end, members may change or start anew, so `any_member`
    /// cannot collapse `After` to `Before`.
    pub(super) fn keeps_any_member(&self) -> bool {
        match &self.of {
            Planned::Step(_) | Planned::Lone(_) => true,
            Planned::End(_) => false,
            Planned::Settle(settle) => !matches!(settle.root, DesignStep::End(_)),
        }
    }

    /// The machine whose instance the step changes, or may.
    pub(super) fn machine(&self) -> Option<MachineRef<'m>> {
        match &self.of {
            Planned::Step(step) => Some(step.machine()),
            Planned::Lone(lone) => lone.member(),
            Planned::End(end) => end.cut_machine(),
            Planned::Settle(settle) => settle.root.machine(),
        }
    }

    /// The machine of whose many instances the rule of a state `rule` is given
    /// before the step of every one.
    pub(super) fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match &self.of {
            Planned::Step(step) => step.given_of_every(rule),
            Planned::Lone(lone) => lone.given_of_every(rule),
            Planned::End(end) => end.given_of_every(rule),
            Planned::Settle(settle) => settle.root.given_of_every(rule).or_else(|| {
                settle
                    .hops
                    .iter()
                    .find_map(|hop| hop.step.and_then(|s| s.given_of_every(rule)))
            }),
        }
    }

    /// The same, of any one, where none of them takes the step.
    pub(super) fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match &self.of {
            Planned::Step(step) => step.given_of_any(rule),
            Planned::Lone(lone) => lone.given_of_any(rule),
            Planned::End(end) => end.given_of_any(rule),
            Planned::Settle(settle) => settle.root.given_of_any(rule),
        }
    }

    /// Whether a crash stops the step where the calls planned so far have ended.
    fn is_stopped(&self) -> bool {
        self.stops
            .is_some_and(|after| self.stretches.len() >= after)
    }

    /// Plans the call `site` of `owner`, made where its parameters are
    /// `outer`'s arguments.
    fn plan(
        &mut self,
        layer: &'m Modelled,
        owner: Sym,
        stage_doer: &Place,
        site: Result<(Callee, CallRef<'m>), ReachesAll>,
        outer: Option<&Site>,
        within: &[Callee],
    ) -> Option<Made<'m>> {
        let (callee, call) = match site {
            Ok((callee, call)) => (callee, call),
            Err(why) => {
                self.open(why);
                return None;
            }
        };
        // A call within another is written in the body of what that calls.
        let doer = match outer {
            None => stage_doer.clone(),
            Some(_) => Place::doer(),
        };
        let Some(here) = Site::of(layer, (owner, &doer), call) else {
            self.open(ReachesAll::failed(owner));
            return None;
        };
        let site = match outer {
            Some(outer) => here.through(outer),
            None => here,
        };
        let signature = layer.footprint(callee);
        let from = self.stretches.len();
        let mut nested = Vec::new();
        let doer = callee.doer();
        let inner = doer.map_or(EffectCalls::None, |doer| layer.effect_calls(doer));
        let (all, rules) = if let Callee::Made(StepMade::Op(op)) = callee {
            let mut served = layer.served_call(self.caller_component(layer), op);
            served.writes.join(site.carry(signature.writes(), true));
            (served.writes, served.rules)
        } else {
            let all = site.carry(signature.writes(), true);
            let rules = match doer {
                Some(_) => signature.rules().to_vec(),
                None => Vec::new(),
            };
            (all, rules)
        };
        match inner {
            // Effects that call each other are an error of their own.
            EffectCalls::Calls(_) if within.contains(&callee) => {
                self.open(ReachesAll::failed(callee.symbol()));
            }
            EffectCalls::Calls(inner) => {
                let first = self.stretches.len();
                let within: Vec<Callee> = within.iter().copied().chain([callee]).collect();
                for one in inner {
                    if self.is_stopped() {
                        break;
                    }
                    nested.extend(self.plan(
                        layer,
                        callee.symbol(),
                        stage_doer,
                        one,
                        Some(&site),
                        &within,
                    ));
                }
                // What it says of its end, and writes there, a crash before leaves out.
                if self.is_stopped() {
                    return Some(Made {
                        call,
                        rules: Vec::new(),
                        from,
                        to: self.stretches.len(),
                        nested,
                        ends: false,
                    });
                }
                let calls = first..self.stretches.len();
                self.stretches.push(Stretch::Rest { all, calls });
            }
            EffectCalls::Open(why) => self.open(why),
            EffectCalls::None => self.stretches.push(Stretch::Writes(all)),
        }
        Some(Made {
            call,
            rules,
            from,
            to: self.stretches.len(),
            nested,
            ends: true,
        })
    }

    /// A stretch that may write every place, for `why`.
    fn open(&mut self, why: ReachesAll) {
        self.stretches.push(Stretch::Writes(Reach::all(why)));
    }

    /// What the call whose stretch ends at `moment` calls.
    pub(super) fn writer(&self, moment: Moment) -> Option<Callee> {
        let at = moment.index(self.stretches.len())?;
        let mut each: Vec<&Made<'_>> = self
            .calls
            .iter()
            .chain(self.stages.iter().flat_map(|stage| stage.calls.iter()))
            .collect();
        while let Some(made) = each.pop() {
            if made.to == at {
                return Some(made.call.callee);
            }
            each.extend(&made.nested);
        }
        None
    }

    /// What the step's first call calls, where it makes one.
    pub(super) fn first_callee(&self) -> Option<Callee> {
        self.calls
            .first()
            .or_else(|| self.stages.iter().find_map(|stage| stage.calls.first()))
            .map(|made| made.call.callee)
    }

    /// The moment at `at` of the step's moments.
    pub(super) fn moment(&self, at: usize) -> Moment {
        Moment::at(at, self.stretches.len())
    }

    /// The place among the plan's stretches of the one that ends at `moment`.
    fn ends_at(&self, moment: Moment) -> Option<usize> {
        moment.index(self.stretches.len())?.checked_sub(1)
    }

    /// The moment before `moment`.
    pub(super) fn before(&self, moment: Moment) -> Moment {
        self.moment(self.ends_at(moment).unwrap_or(0))
    }

    /// Whether the calls of the step alone say what it leaves in `place`: one writes it, or a
    /// part of it, and the step's target does not.
    pub(super) fn is_of_calls(&self, place: &Place) -> bool {
        let meets = |one: &Place| one.meets(place);
        match &self.of {
            Planned::Step(step) => {
                let is_moved = step.moves() && meets(step.machine().state());
                step.writes().raw().touches(meets) && !is_moved
            }
            Planned::Lone(lone) => lone.writes().touches(meets),
            Planned::End(end) => end.writes_before().touches(meets) || end.stated().touches(meets),
            Planned::Settle(_) => false,
        }
    }

    /// Whether what `place` holds at `moment` is any value of its type.
    pub(super) fn sets(&self, moment: Moment, place: &Place) -> bool {
        let Some(idx) = moment.index(self.stretches.len()) else {
            return false;
        };
        self.sets_at
            .iter()
            .any(|(at, reach)| *at == idx && reach.touches(|one| one.holds(place)))
    }

    /// What the stretch that ends at `moment` does to `place`.
    pub(super) fn frame(&self, moment: Moment, place: &Place) -> Frame {
        let stretch = self.ends_at(moment).and_then(|at| self.stretches.get(at));
        stretch.map_or(Frame::Kept, |stretch| self.stretch(stretch, place))
    }

    fn stretch(&self, stretch: &Stretch, place: &Place) -> Frame {
        let (all, calls) = match stretch {
            Stretch::Writes(reach) => return reach.changes(place),
            Stretch::Rest { all, calls } => (all, calls),
        };
        let is_left = |one: &Place| one.meets(place) && !self.inner_writes(calls, one);
        if self.inner_writes(calls, place) || !all.touches(is_left) {
            return Frame::Kept;
        }
        all.changes(place)
    }

    /// Whether a call of an effect's `do` list, whose stretches are
    /// `calls`, writes the whole of `place`.
    fn inner_writes(&self, calls: &Range<usize>, place: &Place) -> bool {
        let inner = self.stretches.get(calls.clone()).unwrap_or_default();
        inner.iter().any(|one| {
            let (Stretch::Writes(all) | Stretch::Rest { all, .. }) = one;
            all.touches(|one| one.holds(place))
        })
    }

    /// Whether the stretch that ends at `moment` writes only places
    /// strictly below `place`, and neither it nor a place that holds it.
    pub(super) fn below(&self, moment: Moment, place: &Place) -> bool {
        let stretch = self.ends_at(moment).and_then(|at| self.stretches.get(at));
        stretch.is_some_and(|stretch| self.only_below(stretch, place))
    }

    fn only_below(&self, stretch: &Stretch, place: &Place) -> bool {
        let reach = match stretch {
            Stretch::Writes(reach) => reach,
            Stretch::Rest { calls, .. } if self.inner_writes(calls, place) => return false,
            Stretch::Rest { all, .. } => all,
        };
        !reach.touches(|one| one.holds(place))
    }
}
