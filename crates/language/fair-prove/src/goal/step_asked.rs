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
        match self {
            StepGoal::Keeps(asked) => asked.held.step(),
            StepGoal::Instances(asked) => asked.member.step(),
            StepGoal::StillMeets(asked) => asked.refinement.step(),
            StepGoal::KeepsLimit(asked) => asked.step,
        }
    }

    /// What it asks, in words an undecided finding names it by: the rule
    /// kept, the refinement met or the limit, and the step of its machine.
    pub(crate) fn asked(&self) -> CitedText<Cited> {
        let step = self.step();
        let of = CitedText::<Cited>::new();
        match self {
            StepGoal::Keeps(asked) => of
                .then(&step.said_of_machine())
                .text(" keeps ")
                .cite(asked.held.rule().path()),
            StepGoal::Instances(asked) => of
                .text("step ")
                .then(&step.said())
                .text(" of one instance of ")
                .cite(step.machine().declared().path())
                .text(" keeps ")
                .cite(asked.member.rule().path())
                .text(" across two instances"),
            StepGoal::StillMeets(asked) => of
                .then(&step.said_of_machine())
                .text(" leaves a place it writes within the refinement ")
                .cite(asked.refinement.stated_by().path())
                .text(" states"),
            StepGoal::KeepsLimit(_) => of.then(&step.said_of_machine()).text(" keeps the limit"),
        }
    }

    /// Its break in one sentence, around `shown`, what shows it breaks.
    pub(crate) fn broken(&self, shown: &CitedText<Cited>) -> CitedText<Cited> {
        let step = self.step();
        let of = CitedText::<Cited>::new();
        match self {
            StepGoal::Keeps(asked) => {
                let said = (of.then(&step.said_of_machine()))
                    .text(" breaks ")
                    .cite(asked.held.rule().path())
                    .then(shown);
                let mut set = asked.held.reads_of_a_start().peekable();
                if set.peek().is_none() {
                    return said;
                }
                let mut said = said.text("; a start of the process sets ");
                for (nth, place) in set.enumerate() {
                    let apart = if nth > 0 { said.text(", ") } else { said };
                    said = apart.then(&place.said());
                }
                said.text(", since it leaves only what `store.kept` marks")
            }
            StepGoal::Instances(asked) => of
                .text("step ")
                .then(&step.said())
                .text(" of one instance of ")
                .cite(step.machine().declared().path())
                .text(" breaks ")
                .cite(asked.member.rule().path())
                .text(" across two instances")
                .then(shown),
            StepGoal::StillMeets(asked) => {
                let stated = asked.refinement.stated_by();
                of.then(&step.said_of_machine())
                    .text(" leaves ")
                    .then(shown)
                    .text(" outside the refinement ")
                    .cite(stated.path())
                    .text(" states")
            }
            StepGoal::KeepsLimit(_) => of
                .then(&step.said_of_machine())
                .text(" breaks the limit")
                .then(shown),
        }
    }
}
