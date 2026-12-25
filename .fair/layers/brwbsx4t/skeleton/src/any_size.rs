//! Shows a goal holds for values of any size, by reading the questions it
//! asks as data.

use std::collections::BTreeSet;

use fair_compare::Answer;
use fair_core::question::Asked;
use fair_core::{Place, Recorder};
use fair_interp::interp::handles::Given;
use fair_interp::interp::interpreted::Interpreted;
use fair_prove::{Goal, Shows};

/// The reading of the goals of the design `within` interprets.
pub(crate) struct AnySize<'m> {
    within: &'m Interpreted,
}

impl<'m> AnySize<'m> {
    pub(crate) const fn over(within: &'m Interpreted) -> AnySize<'m> {
        todo!()
    }
}

impl<'m> Shows<'m> for AnySize<'m> {
    fn shows(&self, goal: &Goal<'m>, steps: u64) -> Option<Vec<Given<'m>>> {
        todo!()
    }
}
