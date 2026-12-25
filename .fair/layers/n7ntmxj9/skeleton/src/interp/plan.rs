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
}

/// What one stretch of a step writes.
enum Stretch {
    /// What a call writes, or the target.
    Writes(Reach),
    /// What an effect writes, where the calls of its `do` list, which end
    /// the stretches in the range, write none of it, or the calls its rules
    /// name, made after them, write it again.
    Rest {
        all: Reach,
        calls: Range<usize>,
        named: Reach,
    },
}

impl<'m> StepPlan<'m> {
    /// The plan of `step`, whose calls `layer`'s signatures say.
    pub(super) fn of(layer: &'m Modelled, step: StepRef<'m>) -> StepPlan<'m> {
        todo!()
    }

    /// The plan of one call of `answer`, the writing definition of `op`:
    /// the calls of its `do` list in order, then what it writes that they
    /// leave alone.
    pub(super) fn of_definition(
        layer: &'m Modelled,
        answer: Declared<'m, kind::Answer>,
        op: OpId,
    ) -> StepPlan<'m> {
        todo!()
    }

    /// The step of a machine it is the plan of, none for a definition's call.
    pub(super) const fn step(&self) -> Option<StepRef<'m>> {
        todo!()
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
        todo!()
    }

    /// A stretch that may write every place, for `why`.
    fn open(&mut self, why: ReachesAll) {
        todo!()
    }

    /// What the call whose stretch ends at `moment` calls.
    pub(super) fn writer(&self, moment: Moment) -> Option<Callee> {
        todo!()
    }

    /// What the step's first call calls, where it makes one.
    pub(super) fn first_callee(&self) -> Option<Callee> {
        todo!()
    }

    /// The moment at `at` of the step's moments.
    pub(super) fn moment(&self, at: usize) -> Moment {
        todo!()
    }

    /// The place among the plan's stretches of the one that ends at `moment`.
    fn ends_at(&self, moment: Moment) -> Option<usize> {
        todo!()
    }

    /// The moment before `moment`.
    pub(super) fn before(&self, moment: Moment) -> Moment {
        todo!()
    }

    /// What the stretch that ends at `moment` does to `place`.
    pub(super) fn frame(&self, moment: Moment, place: &Place) -> Frame {
        todo!()
    }

    /// What the calls of a body whose own stretch ends at `moment` write
    /// before the calls its rules name are made.
    pub(super) fn done(&self, moment: Moment) -> Reach {
        todo!()
    }

    /// The places the `do` list of the body whose own stretch ends at `moment`
    /// writes that a call its rules name may write again.
    pub(super) fn written_again(&self, moment: Moment) -> Vec<Place> {
        todo!()
    }

    fn stretch(&self, stretch: &Stretch, place: &Place) -> Frame {
        todo!()
    }

    /// Whether a call of an effect's `do` list, whose stretches are
    /// `calls`, writes the whole of `place`.
    fn inner_writes(&self, calls: &Range<usize>, place: &Place) -> bool {
        todo!()
    }

    /// Whether the stretch that ends at `moment` writes only places
    /// strictly below `place`, and neither it nor a place that holds it.
    pub(super) fn below(&self, moment: Moment, place: &Place) -> bool {
        todo!()
    }

    fn only_below(&self, stretch: &Stretch, place: &Place) -> bool {
        todo!()
    }
}
