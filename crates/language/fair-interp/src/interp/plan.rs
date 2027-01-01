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
use fair_sema::model::{EffectCalls, Modelled};
use fair_terms::{CallRef, Callee, StepMade};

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
    /// What the stretch that ends at each moment after the first writes.
    stretches: Vec<Stretch>,
    /// The places it leaves with any value of their types.
    sets: Reach,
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
#[derive(Clone, Copy)]
pub(super) enum Planned<'m> {
    /// A step of a machine.
    Step(StepRef<'m>),
    /// A step no machine takes.
    Lone(Lone<'m>),
    /// An end step of a lifespan (clean end or mid-step cut).
    End(EndStep<'m>),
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
        let each = step.machine().collection();
        let mut plan = StepPlan {
            of: Planned::Step(step),
            calls: Vec::new(),
            stretches: Vec::new(),
            sets: Reach::NOTHING,
            stops: None,
            served_rule: None,
            replaces: step.writes_member(),
        };
        plan.plan_step_calls(layer, step);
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
        plan.stretches.push(Stretch::Writes(target));
        plan
    }

    /// The plan of `end`, an end step of a lifespan: the cut step's calls up to
    /// the cut point (if any), then the final stretch that resets `end.starts()`
    /// and advances the clock.
    pub(super) fn of_end(layer: &'m Modelled, end: EndStep<'m>, sets: Reach) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::End(end),
            calls: Vec::new(),
            stretches: Vec::new(),
            sets,
            stops: end.cut().map(|(_, stops)| stops),
            served_rule: None,
            replaces: false,
        };
        if let Some((cut, _)) = end.cut() {
            match cut {
                CutStep::Machine(step) => plan.plan_step_calls(layer, step),
                CutStep::Lone(lone) => {
                    plan.plan_lone_calls(layer, lone);
                }
            }
        }
        let mut target = end.starts().clone();
        target.join(layer.clock());
        plan.stretches.push(Stretch::Writes(target));
        plan
    }

    /// The plan of `lone`: where it is a call, the calls of the `do` list of
    /// what it calls in order, then what it writes that they leave alone.
    pub(super) fn of_lone(layer: &'m Modelled, lone: Lone<'m>) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::Lone(lone),
            calls: Vec::new(),
            stretches: Vec::new(),
            sets: Reach::NOTHING,
            stops: None,
            served_rule: None,
            replaces: lone.member().is_some(),
        };
        let mut all = lone.writes().clone();
        // Every step advances the clock. A call of an op is a part of one.
        if !lone.is_of_definition() && !lone.is_promised() {
            all.join(layer.clock());
        }
        // One that changes an instance leaves the collection with that member replaced.
        if let Some(each) = lone.member().and_then(|of| of.collection()) {
            all.join([each.clone()].into_iter().collect());
        }
        match plan.plan_lone_calls(layer, lone) {
            LonePlanned::Calls => {
                let calls = 0..plan.stretches.len();
                plan.stretches.push(Stretch::Rest { all, calls });
            }
            LonePlanned::Open => {}
            LonePlanned::None => plan.stretches.push(Stretch::Writes(all)),
        }
        plan
    }

    /// Plans the calls of a machine's `step`, stopping if `self.stops` is reached.
    fn plan_step_calls(&mut self, layer: &'m Modelled, step: StepRef<'m>) {
        if step.serves_op() {
            let doer = step.machine().doer();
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
                if let Some(made) = self.plan(layer, owner, call, None, &[]) {
                    self.calls.push(made);
                }
            }
        }
    }

    /// Plans the calls of a lone step, stopping if `self.stops` is reached.
    fn plan_lone_calls(&mut self, layer: &'m Modelled, lone: Lone<'m>) -> LonePlanned {
        let Some((doer, site)) = lone.doer().zip(lone.site()) else {
            self.plan_served_cut(layer, lone.says().iter().copied(), &Place::doer());
            return LonePlanned::None;
        };
        match layer.effect_calls(doer) {
            EffectCalls::Calls(inner) => {
                let within = [Callee::from(doer)];
                for one in inner {
                    if self.is_stopped() {
                        break;
                    }
                    let made = self.plan(layer, doer.symbol(), one, Some(&site), &within);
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
        if let Some(made) = self.plan(layer, Sym::from(rule), Ok((call.callee, call)), None, &[]) {
            self.calls.push(made);
        }
    }

    /// The component whose step this plan is of, if any.
    pub(super) fn caller_component(&self, layer: &'m Modelled) -> Option<ComponentId> {
        let symbols = layer.signed().names().symbols();
        match self.of {
            Planned::Step(step) => symbols.component_of(step.machine().declared().sym()),
            Planned::Lone(lone) => lone.component(),
            Planned::End(end) => end
                .cut_machine()
                .and_then(|m| symbols.component_of(m.declared().sym())),
        }
    }

    /// The step of a machine it is the plan of, none where no machine takes it.
    pub(super) const fn step(&self) -> Option<StepRef<'m>> {
        match self.of {
            Planned::Step(step) => Some(step),
            Planned::Lone(_) | Planned::End(_) => None,
        }
    }

    /// The machine whose instance the step changes, or may.
    pub(super) fn machine(&self) -> Option<MachineRef<'m>> {
        match self.of {
            Planned::Step(step) => Some(step.machine()),
            Planned::Lone(lone) => lone.member(),
            Planned::End(end) => end.cut_machine(),
        }
    }

    /// The machine of whose many instances the rule of a state `rule` is given
    /// before the step of every one.
    pub(super) fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match self.of {
            Planned::Step(step) => step.given_of_every(rule),
            Planned::Lone(lone) => lone.given_of_every(rule),
            Planned::End(end) => end.given_of_every(rule),
        }
    }

    /// The same, of any one, where none of them takes the step.
    pub(super) fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match self.of {
            Planned::Step(step) => step.given_of_any(rule),
            Planned::Lone(lone) => lone.given_of_any(rule),
            Planned::End(end) => end.given_of_any(rule),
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
        let doer = match (outer, self.of) {
            (None, Planned::Step(step)) => step.machine().doer(),
            (None, Planned::End(end)) => end.cut_machine().map_or_else(Place::doer, |m| m.doer()),
            (Some(_), _) | (None, Planned::Lone(_)) => Place::doer(),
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
            let (served_rules, mut served_writes) =
                layer.served_op_rules(self.caller_component(layer), op);
            served_writes.join(site.carry(signature.writes(), true));
            (served_writes, served_rules)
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
                    nested.extend(self.plan(layer, callee.symbol(), one, Some(&site), &within));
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
        let mut each: Vec<&Made<'_>> = self.calls.iter().collect();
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
        self.calls.first().map(|made| made.call.callee)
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
        match self.of {
            Planned::Step(step) => {
                let is_moved = step.moves() && meets(step.machine().state());
                step.writes().raw().touches(meets) && !is_moved
            }
            Planned::Lone(lone) => lone.writes().touches(meets),
            Planned::End(end) => end.writes_before().touches(meets) || end.stated().touches(meets),
        }
    }

    /// Whether what `place` holds at `moment` is any value of its type.
    pub(super) fn sets(&self, moment: Moment, place: &Place) -> bool {
        moment == Moment::After && self.sets.touches(|one| one.holds(place))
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
