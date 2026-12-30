//! Shows a goal holds for values of any size, by reading the questions it
//! asks as data.

use std::collections::BTreeSet;

use fair_compare::Answer;
use fair_core::question::Asked;
use fair_core::{Place, Recorder};
use fair_interp::interp::handles::Given;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::session::Bodies;
use fair_prove::{Posed, Shows};

/// The reading of the goals of the design `within` interprets.
pub(crate) struct AnySize<'m> {
    within: &'m Interpreted,
}

impl<'m> AnySize<'m> {
    pub(crate) const fn over(within: &'m Interpreted) -> AnySize<'m> {
        AnySize { within }
    }
}

impl<'m> Shows<'m> for AnySize<'m> {
    fn shows(
        &self,
        posed: Posed<'_, 'm>,
        bodies: Option<&Bodies<'m>>,
        steps: u64,
    ) -> Option<Vec<Given<'m>>> {
        let mut recorder = Recorder::over(self.within);
        recorder.goal_by(posed, bodies, Place::default());
        let sources = recorder.sources().clone();
        let questions = recorder.recorded();
        let Asked::Questions { each } = &questions.goals.first()?.asked else {
            return None;
        };
        // One name may not stand for two things.
        if !questions.clashes.is_empty() {
            return None;
        }
        let steps = usize::try_from(steps).unwrap_or(usize::MAX);
        let mut used = BTreeSet::new();
        for question in each {
            match fair_compare::read(&questions, question, steps) {
                Answer::Holds(from) => used.extend(from),
                Answer::Open | Answer::Spent => return None,
            }
        }
        let used = used.iter().filter_map(|from| sources.get(from).cloned());
        (!each.is_empty()).then(|| used.collect())
    }
}
