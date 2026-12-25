//! Why the lowering made no term, and so no verdict.

use fair_base::{Cited, CitedText, OutOfRange};
use fair_interp::interp::handles::{Unmeant, UnmeantKind};
use fair_interp::interp::session::OtherModel;
use fair_lang_base::Reported;
use fair_sema::model::declared::{Any, Declared};
use fair_sema::model::value::ModelNoValue;
use fair_sema::term::Opened;
use fair_solve::{Defect, Error, NotBuilt, Unanswered, Unknown, WrongSort};
use fair_value::NoValue;

use super::{Fault, Unlowered};
use crate::verdict::{Blocker, Loosely, Uncomputed, Verdict, What};

/// Why the lowering made no term: the goal is undecided, the checker
/// faulted, or the goal rests on an error of the design that shows itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum NoTerm<'m> {
    Undecided(Blocker<'m>),
    Faulted(Fault),
    Failed(Reported),
}

impl<'m> NoTerm<'m> {
    /// Evaluation did not confirm the solver's model.
    pub(crate) const UNCONFIRMED: NoTerm<'static> =
        NoTerm::Undecided(Blocker::Unconfirmed(Loosely::Goal));

    /// No tactic reads a goal of its form yet.
    pub(crate) const NO_TACTIC: NoTerm<'static> = NoTerm::Undecided(Blocker::NoTactic);

    /// Whether it is final as a pass with bodies held gives it: an error of
    /// the design the goal rests on. An undecided or faulted goal is not.
    pub(crate) const fn settles(&self) -> bool {
        todo!()
    }

    /// Why, in a reader's words.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The verdict the missing term comes to, or the error the goal rests on.
    pub(crate) fn verdict(self) -> Result<Verdict<'m>, Reported> {
        todo!()
    }

    /// The body `opened` gives of the declaration `of`, or why a goal
    /// cannot read it: it has none, or it holds an error.
    pub(crate) fn opened<'b, P: ?Sized>(
        opened: Result<Option<Opened<'b, P>>, &Reported>,
        of: Declared<'b, Any>,
    ) -> Result<Opened<'b, P>, NoTerm<'b>> {
        todo!()
    }

    /// Itself, unless it is only undecided: then `guard`, the reason a case
    /// of the goal may or may not be taken.
    pub(crate) fn unless_undecided(self, guard: NoTerm<'m>) -> NoTerm<'m> {
        todo!()
    }

    /// Where it is that evaluation did not confirm a model of the goal
    /// itself and a call was read only by its contract, that call's reason.
    /// Otherwise itself, as where it names the parts of a step's taking.
    /// That a guard or condition the goal's value stands under did not
    /// compute, for `why`.
    pub(crate) fn unreached(why: ModelNoValue<'m>) -> NoTerm<'m> {
        todo!()
    }

    /// This, where the solver was asked a goal whose guard did not compute,
    /// for `why`: where it settles nothing, that is why, unless evaluation
    /// only lacked the value of an input.
    pub(crate) fn or_unread(self, why: ModelNoValue<'m>) -> NoTerm<'m> {
        todo!()
    }

    pub(crate) fn unconfirmed_by(self, loose: bool) -> NoTerm<'m> {
        todo!()
    }
}

impl<'m> From<Unmeant<'m>> for NoTerm<'m> {
    /// The interpreter's reason a term has no meaning: an error the goal rests on,
    /// the checker's own fault, or why it is undecided, in its words.
    /// Where it rests on a value evaluation did not compute, evaluation's
    /// own reason.
    fn from(why: Unmeant<'m>) -> NoTerm<'m> {
        todo!()
    }
}

impl<'m> From<Blocker<'m>> for NoTerm<'m> {
    fn from(why: Blocker<'m>) -> NoTerm<'m> {
        todo!()
    }
}

impl<'m> From<Unlowered<'m>> for NoTerm<'m> {
    fn from(why: Unlowered<'m>) -> NoTerm<'m> {
        todo!()
    }
}

impl From<Fault> for NoTerm<'_> {
    fn from(why: Fault) -> Self {
        todo!()
    }
}

impl From<OtherModel> for NoTerm<'_> {
    fn from(_: OtherModel) -> Self {
        todo!()
    }
}

impl<'m> From<ModelNoValue<'m>> for NoTerm<'m> {
    /// Evaluation's reason, where an error it rests on is the goal's own
    /// and a fault of the checker's is its own.
    fn from(why: ModelNoValue<'m>) -> Self {
        todo!()
    }
}

impl<'m> From<Uncomputed<'m>> for NoTerm<'m> {
    fn from(why: Uncomputed<'m>) -> Self {
        todo!()
    }
}

impl From<Unknown> for NoTerm<'_> {
    fn from(why: Unknown) -> Self {
        todo!()
    }
}

impl From<Defect> for NoTerm<'_> {
    fn from(why: Defect) -> Self {
        todo!()
    }
}

impl From<Unanswered> for NoTerm<'_> {
    fn from(why: Unanswered) -> Self {
        todo!()
    }
}

impl From<OutOfRange> for NoTerm<'_> {
    fn from(why: OutOfRange) -> Self {
        todo!()
    }
}

impl From<Error> for NoTerm<'_> {
    fn from(why: Error) -> Self {
        todo!()
    }
}

impl From<WrongSort> for NoTerm<'_> {
    fn from(why: WrongSort) -> Self {
        todo!()
    }
}

impl From<NotBuilt> for NoTerm<'_> {
    fn from(why: NotBuilt) -> Self {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use fair_solve::{Engine, IntS, Sort as SolverSort, Sx, Term};

    use super::NoTerm;
    use crate::lower::{Encoding, Fault, Lowered};

    #[test]
    fn wrong_sort_from_builder_and_narrowing_yield_one_fault() {
        todo!()
    }

    #[test]
    fn conjunct_lowering_order_gives_identical_verdicts() {
        todo!()
    }
}
