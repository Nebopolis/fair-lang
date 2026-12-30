//! Whether a step of a machine may be one that something outside the design
//! recorded, decided as each goal across a step is, and what a record of a
//! step or a run the design allows would say.

use std::cell::Cell;

use fair_base::{Cited, CitedText};
use fair_interp::interp::case::Walked;
use fair_interp::interp::recorded::{Filled, LeftOut, Recorded};
use fair_interp::interp::session::{Interpreting, Trusted};
use fair_sema::model::handles::StepRef;

use super::{BySolver, Prover};
use crate::lower;
use crate::small;

/// Whether a step may be the one recorded.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MayBe {
    /// It may, with these values that it reads or leaves and the record does
    /// not say.
    Can(Vec<LeftOut>),
    /// No value of what the record leaves out lets it be.
    Never,
    /// That is not decided, for this reason.
    Undecided(CitedText<Cited>),
}

impl<'a> Prover<'a> {
    /// Whether the step `of` names may be the one it records.
    #[must_use]
    pub fn may_be(&self, of: &Recorded<'a>) -> MayBe {
        let budget = Cell::new(self.limits.work_budget());
        let is_it = BySolver::over(self, &budget, Trusted::All).solve(|w| {
            let mut s = Interpreting::across(self.within, of.step(), Trusted::All)?;
            lower::across::may_be(w, &mut s, of, |_| ())
        });
        match is_it {
            Ok(Some(())) => MayBe::Can(of.left_out()),
            Ok(None) => MayBe::Never,
            Err(why) => MayBe::Undecided(why.said()),
        }
    }

    /// All a record can say of the step `of` names where it is as `of` records
    /// it: none where it may not be, or that is not decided.
    #[must_use]
    pub fn filled(&self, of: &Recorded<'a>) -> Option<Filled> {
        let budget = Cell::new(self.limits.work_budget());
        let filled = BySolver::over(self, &budget, Trusted::All).solve(|w| {
            let mut s = Interpreting::across(self.within, of.step(), Trusted::All)?;
            s.reads_all(of, w.domain());
            lower::across::may_be(w, &mut s, of, |model| model.filled(of))
        });
        filled.ok()?
    }

    /// Each step of its machine that a run takes which ends by taking `step`,
    /// from a start: none where none is found over small values.
    #[must_use]
    pub fn run_taking(&self, step: StepRef<'a>) -> Option<Vec<Walked<'a>>> {
        let steps = self.limits.taken_steps();
        #[expect(
            clippy::redundant_closure_for_method_calls,
            reason = "the method by its path takes the cases of one lifetime alone"
        )]
        small::taking((step, None), self.within, steps, |cases| cases.walked())?
    }
}
