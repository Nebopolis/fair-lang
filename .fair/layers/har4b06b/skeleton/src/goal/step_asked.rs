//! What is asked across one step of a machine.

use fair_base::{Cited, CitedText};
use fair_sema::model::handles::{Graded as _, StepRef, Stepping as _};

use super::{Instances, Keeps, KeepsLimit, StillMeets};

/// What is asked across one step of a machine, each holding the handle
/// its session opens from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum StepGoal<'m> {
    /// A rule holds across it.
    Keeps(Keeps<'m>),
    /// A rule over the machine's collection holds across a step of one
    /// instance.
    Instances(Instances<'m>),
    /// A place it writes meets a refinement after it.
    StillMeets(StillMeets<'m>),
    /// A limit a guard states holds after it.
    KeepsLimit(KeepsLimit<'m>),
}

impl<'m> StepGoal<'m> {
    /// The step it is asked across, which the verdict's words name.
    pub(crate) fn step(&self) -> StepRef<'m> {
        todo!()
    }

    /// What it asks, in words an undecided finding names it by: the rule
    /// kept, the refinement met or the limit, and the step of its machine.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        todo!()
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        todo!()
    }
}
