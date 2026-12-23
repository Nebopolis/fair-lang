//! Why a goal has no term: the design's reasons, and the checker's faults.

use fair_base::{Cited, CitedText};
use fair_sema::model::declared::{Any, Declared};
use fair_solve::{Defect, Error};

/// A reason of the design that a term has no meaning for the solver.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Unlowered<'m> {
    /// A declaration the goal reads that has no body.
    NoBody(Declared<'m, Any>),
    /// A value left undecided inside a body the goal reads through.
    Nested,
}

impl Unlowered<'_> {
    /// The reason in words, each design name cited.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        match self {
            Unlowered::NoBody(of) => CitedText::new()
                .cite(of.path())
                .text(", which it reads, has no body"),
            Unlowered::Nested => CitedText::new().text("a value left undecided in a body it reads"),
        }
    }
}

/// A fault of the checker's own: what its lowering built or read
/// disagrees with the design's model or the solver's sorts, or the solver
/// faulted. No design change answers it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// A term it reads is not of the form or the type its kind states.
    Misformed,
    /// A state of no machine's sort.
    NoSort,
    /// A choice of state the solver's model gives no value.
    Unfixed,
    /// The solver refused the term built.
    Refused(Error),
    /// The goal names a pair, a step or a place its machine's model does
    /// not hold.
    Unmodelled,
    /// The solver's own fault.
    Solver(Defect),
    /// Evaluation faulted on a checker invariant, in its own words.
    Checker(CitedText<Cited>),
    /// A form the interpreter states no meaning of for the solver, in its words.
    Unmeant(CitedText<Cited>),
}

// What the checker met that it could not lower, in words.
fair_base::error!(Fault: fair_base::Cited {
    Fault::Misformed => ["a term it reads is not of the form or the type its kind states"],
    Fault::NoSort => ["it names a state of no machine's sort"],
    Fault::Unfixed => ["the solver's model gives a choice of state no value"],
    Fault::Refused(why) => ["the solver refused a term the lowering built: ", source(why)],
    Fault::Unmodelled => ["its machine's model does not hold what it names"],
    Fault::Solver(why) => [text(why)],
    Fault::Checker(why) => [then(why)],
    Fault::Unmeant(why) => [then(why)],
});
