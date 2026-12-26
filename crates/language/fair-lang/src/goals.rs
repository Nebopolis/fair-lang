//! What names a goal a design's check asks, the same in each change of the
//! design.

use std::collections::BTreeMap;

use fair_check::{AskedGoal, Asking};

use crate::Design;
use crate::checked::FindingPlace;

/// What goals may share: the node they are about or are written in, their form
/// and the step they are asked across.
pub(crate) type Alike = (FindingPlace, &'static str, Option<String>);

/// A goal: what it shares with those alike, and which of them it is.
pub(crate) type GoalName = (Alike, usize);

/// Each goal `asking` asks of `design`, by its name.
pub(crate) fn named<'a, 'd>(
    design: &'d Design,
    asking: &'a Asking<'d, Design>,
) -> impl Iterator<Item = (AskedGoal<'a, 'd>, GoalName)> {
    let mut count: BTreeMap<Alike, usize> = BTreeMap::new();
    asking.goals().map(move |asked| {
        let step = (asked.step.as_ref()).map(|step| fair_base::Plainly(step).to_string());
        let place = crate::found::place(design, asked.node).owner().clone();
        let alike = (place, asked.goal.form(), step);
        let nth = count.entry(alike.clone()).or_insert(0);
        let name = (alike, *nth);
        *nth += 1;
        (asked, name)
    })
}
