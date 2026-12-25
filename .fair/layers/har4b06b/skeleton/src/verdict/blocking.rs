//! Why a goal is not decided, sealed.

use std::fmt::Write as _;

use fair_base::{Cited, CitedText};
use fair_interp::interp::readback::TakingParts;
use fair_sema::model::declared::{Declared, kind};
use fair_solve::{SearchTrace, Unknown};

use super::{BlockerKind, Uncomputed, What};
use crate::lower::Unlowered;

/// Diagnostic trace attached when a solver search ends unanswered.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SolverTrace {
    /// Solver pass (`"held"`, `"whole"`, or `"timeline"`).
    pub(crate) pass: &'static str,
    /// What it asked, as [`AttemptProfile`](crate::AttemptProfile) names it.
    pub(crate) stage: &'static str,
    /// Halted search counters captured by `fair-solve`.
    pub(crate) trace: SearchTrace,
    /// Up to 5 largest given-source categories in the goal scope.
    pub(crate) top_givens: Vec<(String, usize)>,
}

impl SolverTrace {
    fn format_detail(&self, is_search_limit: bool) -> String {
        todo!()
    }
}

/// Diagnostic trace attached when a progress timeline exceeds its point budget.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TimelineTrace {
    /// Timeline points allocated before halting.
    pub(crate) points_used: usize,
    /// Per-start timeline point limit in effect.
    pub(crate) points_limit: usize,
}

/// Why a goal is not decided: the design's reasons and the budgets, never
/// a fault of the checker.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Blocker<'m> {
    /// The solver has no answer: a limit, not a fault.
    Solver(Unknown, Option<Box<SolverTrace>>),
    /// The goal, or something it was given, has no meaning for the solver,
    /// for a reason of the design. A model was found or the question not
    /// asked.
    Unlowered(Unlowered<'m>),
    /// The goal, or something it was given, has no meaning for the solver,
    /// for a reason of the design the interpreter gives in its words.
    Unmeant(CitedText<Cited>),
    /// What another function promises of one the goal reads was not given it,
    /// in the interpreter's words, and a model was found.
    LeftOut(CitedText<Cited>),
    /// No tactic reads a goal of its form yet.
    NoTactic,
    /// Evaluation does not compute what the goal reads, or the goal under a
    /// model the solver found that breaks it, for this reason.
    Uncomputed(Uncomputed<'m>),
    /// Evaluation under a model the solver found computes otherwise than
    /// the solver: the solver reads this part more loosely.
    Unconfirmed(Loosely<'m>),
    /// Each model the solver found that breaks it rests on a value the
    /// step's calls leave open, up to the limit on such models.
    Refinements(usize),
    /// Each model the solver found gave a function the checker computes a
    /// value other than the one it computes, up to the solver's limit.
    /// The function is named in the interpreter's words.
    Unsettled(CitedText<Cited>, Unknown, Option<Box<SolverTrace>>),
    /// The solver found a model that breaks it only where a call writes a
    /// place it may write whatever it does, for the reason the interpreter words.
    Open(CitedText<Cited>),
    /// The solver found a model that breaks it, and the model reads a place
    /// a call of the step writes with no rule that gives its value, as
    /// the interpreter words it.
    Unstated(CitedText<Cited>),
    /// A run's timeline passed its budget of time points.
    Timeline(TimelineTrace),
    /// The search for values where a law of ops with no body cannot hold
    /// tried it at this many values of its variables and settled none.
    Rounds(usize),
    /// The search held the ops with no body to values under which the law
    /// fails nowhere, but could not show those values meet what else is
    /// stated of the ops at every value of its variables.
    Unwitnessed,
    /// What else is stated of the ops with no body cannot hold at the
    /// law's calls even without the law.
    Clashing,
    /// It holds at each value of what it reads up to a size, and is not
    /// shown past it.
    UpTo {
        /// The size.
        size: usize,
        /// Whether `via upto` may state it.
        sizable: bool,
        /// Why it is not shown past it.
        why: CitedText<Cited>,
    },
    /// No run of up to this many steps over values up to this size breaks it,
    /// and longer ones may, for this reason: where it is asked of a step, from
    /// a state none of them reached.
    Runs {
        /// How many, and how large.
        size: usize,
        /// Whether it is asked of a step.
        of_step: bool,
        /// Why it is not shown past it.
        why: CitedText<Cited>,
    },
    /// Results of the ops with no body that meet all that is stated of them
    /// are found at each value up to this size, and are not shown past it for
    /// this reason.
    Fitting(usize, CitedText<Cited>),
    /// The small values of what it reads do not answer it, for the first
    /// reason, and it is not decided else, for the second.
    Unsized(CitedText<Cited>, CitedText<Cited>),
    /// No value meets all that these contracts, rules and types state, so it
    /// would hold whatever it says.
    Unmet(Vec<CitedText<Cited>>),
    /// It holds at each value of what it reads up to the first size, and the
    /// values up to the second, which it is stated to be checked to, are
    /// more than the check computes it at.
    Short(usize, usize),
}

/// The part of a goal the solver reads more loosely than evaluation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Loosely<'m> {
    /// The goal itself: the solver found values that break it, and
    /// evaluation with them shows it holds.
    Goal,
    /// The results of the calls no body gives: the solver found values that
    /// break it, and what else is stated of them rules those results out.
    Results,
    /// The parts of the step's taking the solver holds true, which
    /// evaluation with its values computes false.
    Taking(TakingParts<'m>),
}

impl<'m> Blocker<'m> {
    /// The kind of blocker that left the goal undecided.
    pub(crate) const fn kind(&self) -> BlockerKind {
        todo!()
    }

    /// The one rule of a call that blocked it, where one alone did.
    pub(crate) fn call(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The cause, as a finding and an open item both say it.
    pub(crate) fn reason(&self) -> CitedText<Cited> {
        todo!()
    }
}

/// That no run of up to `size` steps breaks a rule, and what to state then:
/// of a rule asked across a step, where `of_step`, one that rules out what
/// breaks it too.
fn no_run(size: usize, of_step: bool) -> CitedText<Cited> {
    todo!()
}

/// Why a goal that rests on what `by` state, which no value meets, is not
/// decided.
fn unmet(by: &[CitedText<Cited>]) -> CitedText<Cited> {
    todo!()
}
