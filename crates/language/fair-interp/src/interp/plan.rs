//! The plan of a step a goal is asked across. The step's calls, at any
//! depth, are made in order, each from the moment the last left to a
//! moment of its own, and the target moves the state last. What the
//! stretch of the step that ends at a moment does not write holds there
//! what it held at the moment before.

use std::ops::Range;

use crate::moment::Moment;
use fair_names::symbols::{Doer, Group as _, OpId, RuleId, Sym};
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::effects::Site;
use fair_sema::model::handles::StepRef;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, Reach, ReachesAll};
use fair_sema::model::{EffectCalls, Modelled};
use fair_terms::{CallRef, Callee};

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
    /// Whether it leaves the collection its machine runs over with one member
    /// replaced.
    pub(super) replaces: bool,
}

/// What a plan is of: a step of a machine, or one call of a provider's
/// definition of an op that writes, asked as a step of its own.
#[derive(Clone, Copy)]
pub(super) enum Planned<'m> {
    /// A step of a machine.
    Step(StepRef<'m>),
    /// A call of the definition of the op, whose parameters stand at the
    /// places a call passes.
    Definition(Declared<'m, kind::Answer>, OpId),
}

/// One call a step makes, at any depth.
pub(super) struct Made<'m> {
    /// The call term in its body.
    pub(super) call: CallRef<'m>,
    /// The rules of the effect called.
    pub(super) rules: &'m [RuleId],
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

impl<'m> StepPlan<'m> {
    /// The plan of `step`, whose calls `layer`'s signatures say, which leaves
    /// each of `sets` with any value of its type.
    pub(super) fn of(layer: &'m Modelled, step: StepRef<'m>, sets: Reach) -> StepPlan<'m> {
        let each = step.machine().collection();
        let is_set = each.is_some_and(|each| sets.touches(|one| one.holds(each)));
        let mut plan = StepPlan {
            of: Planned::Step(step),
            calls: Vec::new(),
            stretches: Vec::new(),
            sets: sets.clone(),
            stops: step.stops_after(),
            replaces: step.writes_member() && !is_set,
        };
        // A call of a transition that holds an error is planned as it is written.
        if let Some(calls) = step.planned_calls() {
            let owner = step.machine().declared().sym();
            for call in calls {
                if plan.is_stopped() {
                    break;
                }
                if let Some(made) = plan.plan(layer, owner, call, None, &[]) {
                    plan.calls.push(made);
                }
            }
        }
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
        target.join(sets);
        // A step of one instance leaves the collection with that member replaced.
        if let (Some(each), true) = (each, step.writes_member()) {
            target.join([each.clone()].into_iter().collect());
        }
        plan.stretches.push(Stretch::Writes(target));
        plan
    }

    /// The plan of one call of `answer`, the writing definition of `op`:
    /// the calls of its `do` list in order, then what it writes that they
    /// leave alone.
    pub(super) fn of_definition(
        layer: &'m Modelled,
        answer: Declared<'m, kind::Answer>,
        op: OpId,
    ) -> StepPlan<'m> {
        let mut plan = StepPlan {
            of: Planned::Definition(answer, op),
            calls: Vec::new(),
            stretches: Vec::new(),
            sets: Reach::NOTHING,
            stops: None,
            replaces: false,
        };
        let doer = Doer::Answer(answer.id());
        let callee = Callee::from(doer);
        let all = layer.footprint(callee).writes().clone();
        match layer.effect_calls(doer) {
            EffectCalls::Calls(inner) => {
                for one in inner {
                    if let Some(made) = plan.plan(layer, doer.symbol(), one, None, &[callee]) {
                        plan.calls.push(made);
                    }
                }
                let calls = 0..plan.stretches.len();
                plan.stretches.push(Stretch::Rest { all, calls });
            }
            EffectCalls::Open(why) => plan.open(why),
            EffectCalls::None => plan.stretches.push(Stretch::Writes(all)),
        }
        plan
    }

    /// The step of a machine it is the plan of, none for a definition's call.
    pub(super) const fn step(&self) -> Option<StepRef<'m>> {
        match self.of {
            Planned::Step(step) => Some(step),
            Planned::Definition(..) => None,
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
        // A call within another is written in an effect's body, as one a
        // definition makes is in the definition's.
        let doer = match (outer, self.of) {
            (None, Planned::Step(step)) => step.machine().doer(),
            (Some(_), _) | (None, Planned::Definition(..)) => Place::doer(),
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
        let all = site.carry(signature.writes(), true);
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
                        rules: &[],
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
        let rules = match doer {
            Some(_) => signature.rules(),
            None => &[],
        };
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

    /// Whether what `place` holds at `moment` is any value of its type.
    pub(super) fn sets(&self, moment: Moment, place: &Place) -> bool {
        moment == Moment::After && self.sets.touches(|one| one.holds(place))
    }

    /// What the stretch that ends at `moment` does to `place`.
    pub(super) fn frame(&self, moment: Moment, place: &Place) -> Frame {
        let stretch = self.ends_at(moment).and_then(|at| self.stretches.get(at));
        stretch.map_or(Frame::Kept, |stretch| self.stretch(stretch, place))
    }

    /// What the calls of the `do` list of the body whose own stretch ends at
    /// `moment` write.
    pub(super) fn done(&self, moment: Moment) -> Reach {
        let ends = self.ends_at(moment);
        let calls = match ends.and_then(|at| self.stretches.get(at)) {
            Some(Stretch::Rest { calls, .. }) => calls.clone(),
            // A step's own stretch is after every call it makes.
            Some(Stretch::Writes(_)) if moment == Moment::After => 0..ends.unwrap_or(0),
            Some(Stretch::Writes(_)) | None => 0..0,
        };
        let mut done = Reach::NOTHING;
        for one in self.stretches.get(calls).unwrap_or_default() {
            let (Stretch::Writes(all) | Stretch::Rest { all, .. }) = one;
            done.join(all.clone());
        }
        done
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
