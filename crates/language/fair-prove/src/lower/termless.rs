//! Why the lowering made no term, and so no verdict.

use fair_base::{Cited, CitedText, OutOfRange};
use fair_interp::interp::handles::{Unmeant, UnmeantKind};
use fair_interp::interp::readback::Unconfirmed;
use fair_interp::interp::session::OtherModel;
use fair_lang_base::Reported;
use fair_sema::model::declared::{Any, Declared};
use fair_sema::model::value::ModelNoValue;
use fair_sema::term::Opened;
use fair_solve::{Defect, Error, NotBuilt, Unanswered, Unknown, WrongSort};
use fair_value::NoValue;

use super::{Fault, Unlowered};
use crate::verdict::{Blocker, Loosely, ModelReads, Uncomputed, Verdict, What};

/// Why the lowering made no term: the goal is undecided, the checker
/// faulted, or the goal rests on an error of the design that shows itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum NoTerm<'m> {
    Undecided(Blocker<'m>),
    Faulted(Fault),
    Failed(Reported),
}

impl<'m> NoTerm<'m> {
    /// Evaluation with the solver's model shows that the goal holds.
    pub(crate) const UNCONFIRMED: NoTerm<'static> = NoTerm::Undecided(Blocker::Unconfirmed(
        Loosely::Goal(Unconfirmed::Holds, Vec::new()),
    ));

    /// The solver's model does not give what evaluation reads.
    pub(crate) const UNREAD: NoTerm<'static> = NoTerm::Undecided(Blocker::Unconfirmed(
        Loosely::Goal(Unconfirmed::Uncomputed, Vec::new()),
    ));

    /// The solver's model gives a value that is not of its type.
    pub(crate) const NOT_OF_TYPE: NoTerm<'static> = NoTerm::Undecided(Blocker::Unconfirmed(
        Loosely::Goal(Unconfirmed::NotOfType, Vec::new()),
    ));

    /// The solver was asked less than the design states.
    pub(crate) const LESS_STATED: NoTerm<'static> =
        NoTerm::Undecided(Blocker::Unconfirmed(Loosely::Asked));

    /// The solver was asked at a few values what the design states of every value of a type.
    pub(crate) const EVERY_VALUE: NoTerm<'static> =
        NoTerm::Undecided(Blocker::Unconfirmed(Loosely::EveryValue));

    /// This, with the values of the model that evaluation did not confirm.
    pub(crate) fn at(mut self, reads: impl FnOnce() -> ModelReads<'m>) -> NoTerm<'m> {
        if let NoTerm::Undecided(Blocker::Unconfirmed(Loosely::Goal(_, held))) = &mut self
            && held.is_empty()
        {
            *held = reads();
        }
        self
    }

    /// No tactic reads a goal of its form yet.
    pub(crate) const NO_TACTIC: NoTerm<'static> = NoTerm::Undecided(Blocker::NoTactic);

    /// Whether it is final as a pass with bodies held gives it: an error of
    /// the design the goal rests on. An undecided or faulted goal is not.
    pub(crate) const fn settles(&self) -> bool {
        matches!(self, NoTerm::Failed(_))
    }

    /// Why, in a reader's words.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        match self {
            NoTerm::Undecided(why) => why.reason(),
            NoTerm::Faulted(fault) => CitedText::new().then(fault),
            NoTerm::Failed(_) => CitedText::new().text("it rests on an error of the design"),
        }
    }

    /// The verdict the missing term comes to, or the error the goal rests on.
    pub(crate) fn verdict(self) -> Result<Verdict<'m>, Reported> {
        match self {
            NoTerm::Undecided(why) => Ok(Verdict::Undecided(why)),
            NoTerm::Faulted(fault) => Ok(Verdict::Faulted(fault)),
            NoTerm::Failed(why) => Err(why),
        }
    }

    /// Evaluation's reason a model goal did not compute, with the active
    /// bindings where evaluation stopped.
    pub(crate) fn from_bindings(
        why: ModelNoValue<'m>,
        bindings: Box<[(fair_base::Name, fair_sema::model::value::ModelValue<'m>)]>,
    ) -> NoTerm<'m> {
        match Uncomputed::of_bindings(why, What::Goal, bindings) {
            Ok(why) => NoTerm::Undecided(Blocker::Uncomputed(why)),
            Err(other) => other,
        }
    }

    /// The body `opened` gives of the declaration `of`, or why a goal
    /// cannot read it: it has none, or it holds an error.
    pub(crate) fn opened<'b, P: ?Sized>(
        opened: Result<Option<Opened<'b, P>>, &Reported>,
        of: Declared<'b, Any>,
    ) -> Result<Opened<'b, P>, NoTerm<'b>> {
        match opened {
            Ok(Some(opened)) => Ok(opened),
            Ok(None) => Err(Unlowered::NoBody(of).into()),
            Err(why) => Err(NoTerm::Failed(why.clone())),
        }
    }

    /// Itself, unless it is only undecided: then `guard`, the reason a case
    /// of the goal may or may not be taken.
    pub(crate) fn unless_undecided(self, guard: NoTerm<'m>) -> NoTerm<'m> {
        match self {
            NoTerm::Undecided(_) => guard,
            own @ (NoTerm::Faulted(_) | NoTerm::Failed(_)) => own,
        }
    }

    /// Where it is that evaluation did not confirm a model of the goal
    /// itself and a call was read only by its contract, that call's reason.
    /// Otherwise itself, as where it names the parts of a step's taking.
    /// That a guard or condition the goal's value stands under did not
    /// compute, for `why`.
    pub(crate) fn unreached(why: ModelNoValue<'m>) -> NoTerm<'m> {
        match Uncomputed::of(why, What::Guard) {
            Ok(why) => why.into(),
            Err(no) => no,
        }
    }

    /// This, where the solver was asked a goal whose guard did not compute,
    /// for `why`: where it settles nothing, that is why, unless evaluation
    /// only lacked the value of an input.
    pub(crate) fn or_unread(self, why: ModelNoValue<'m>) -> NoTerm<'m> {
        match self {
            NoTerm::Undecided(_) if !matches!(why.raw(), NoValue::Unbound(_)) => {
                NoTerm::unreached(why)
            }
            NoTerm::Undecided(_) | NoTerm::Faulted(_) | NoTerm::Failed(_) => self,
        }
    }

    pub(crate) fn unconfirmed_by(self, loose: bool) -> NoTerm<'m> {
        let of_goal = match &self {
            NoTerm::Undecided(Blocker::Unconfirmed(of)) => of.is_of_goal(),
            NoTerm::Undecided(_) | NoTerm::Faulted(_) | NoTerm::Failed(_) => false,
        };
        if loose && of_goal {
            NoTerm::from(Unlowered::Nested)
        } else {
            self
        }
    }
}

impl<'m> From<Unmeant<'m>> for NoTerm<'m> {
    /// The interpreter's reason a term has no meaning: an error the goal rests on,
    /// the checker's own fault, or why it is undecided, in its words.
    /// Where it rests on a value evaluation did not compute, evaluation's
    /// own reason.
    fn from(why: Unmeant<'m>) -> NoTerm<'m> {
        match why.into_kind() {
            UnmeantKind::Uncomputed(value) => value.into(),
            UnmeantKind::Erred(error) => NoTerm::Failed(error),
            UnmeantKind::CheckerFault(words) => Fault::Unmeant(words).into(),
            UnmeantKind::Unlowered(words) => Blocker::Unmeant(words).into(),
            UnmeantKind::Unsaid(words) => Blocker::Unsaid(words).into(),
            UnmeantKind::LeftOut(by, words) => Blocker::LeftOut(by, words).into(),
            UnmeantKind::Spent => Unknown::OUT_OF_WORK.into(),
        }
    }
}

impl<'m> From<Blocker<'m>> for NoTerm<'m> {
    fn from(why: Blocker<'m>) -> NoTerm<'m> {
        NoTerm::Undecided(why)
    }
}

impl<'m> From<Unlowered<'m>> for NoTerm<'m> {
    fn from(why: Unlowered<'m>) -> NoTerm<'m> {
        NoTerm::Undecided(Blocker::Unlowered(why))
    }
}

impl From<Fault> for NoTerm<'_> {
    fn from(why: Fault) -> Self {
        NoTerm::Faulted(why)
    }
}

impl From<OtherModel> for NoTerm<'_> {
    fn from(_: OtherModel) -> Self {
        NoTerm::Faulted(Fault::Checker(fair_base::CitedText::from(
            "a handle is of another model than the interpretation",
        )))
    }
}

impl<'m> From<ModelNoValue<'m>> for NoTerm<'m> {
    /// Evaluation's reason, where an error it rests on is the goal's own
    /// and a fault of the checker's is its own.
    fn from(why: ModelNoValue<'m>) -> Self {
        match Uncomputed::of(why, What::Goal) {
            Ok(why) => why.into(),
            Err(no) => no,
        }
    }
}

impl<'m> From<Uncomputed<'m>> for NoTerm<'m> {
    fn from(why: Uncomputed<'m>) -> Self {
        NoTerm::Undecided(Blocker::Uncomputed(why))
    }
}

impl From<Unknown> for NoTerm<'_> {
    fn from(why: Unknown) -> Self {
        NoTerm::Undecided(Blocker::Solver(why, None))
    }
}

impl From<Defect> for NoTerm<'_> {
    fn from(why: Defect) -> Self {
        NoTerm::Faulted(Fault::Solver(why))
    }
}

impl From<Unanswered> for NoTerm<'_> {
    fn from(why: Unanswered) -> Self {
        match why {
            Unanswered::Withheld(why) => why.into(),
            Unanswered::Faulted(why) => why.into(),
        }
    }
}

impl From<OutOfRange> for NoTerm<'_> {
    fn from(why: OutOfRange) -> Self {
        NoTerm::from(Unknown::from(why))
    }
}

impl From<Error> for NoTerm<'_> {
    fn from(why: Error) -> Self {
        NoTerm::Faulted(Fault::Refused(why))
    }
}

impl From<WrongSort> for NoTerm<'_> {
    fn from(why: WrongSort) -> Self {
        NoTerm::Faulted(Fault::Refused(Error::from(why)))
    }
}

impl From<NotBuilt> for NoTerm<'_> {
    fn from(why: NotBuilt) -> Self {
        match why {
            NotBuilt::Refused(why) => why.into(),
            NotBuilt::Withheld(why) => why.into(),
        }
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
        let (from_same, from_fit, from_ite, from_narrow, from_count) =
            Engine::<u8>::with(|engine, _| {
                let n = engine.int(1);
                let s = engine.text("a");
                let cond = engine.truth(true);
                let Err(same_err) = engine.same(n, s) else {
                    panic!("same of int and text must fail");
                };
                let Err(fit_err) = engine.fit(Term::from(s), SolverSort::INT) else {
                    panic!("fit of text to int must fail");
                };
                let Err(ite_err) = engine.ite(cond, Term::from(n), Term::from(s)) else {
                    panic!("ite of int and text must fail");
                };
                let text = Lowered::of(s, &Rc::new(Encoding::Text));
                let Err(from_narrow) = text.narrow::<Sx<'_, IntS>>() else {
                    panic!("narrowing text to int must fail");
                };
                let family = engine.family();
                let unary = engine.function(family, &[SolverSort::INT], SolverSort::INT);
                let Err(count_err) = engine.apply(unary, &[]) else {
                    panic!("apply with wrong arg count must fail");
                };
                (
                    NoTerm::from(same_err),
                    NoTerm::from(fit_err),
                    NoTerm::from(ite_err),
                    from_narrow,
                    NoTerm::from(count_err),
                )
            });
        assert!(matches!(from_same, NoTerm::Faulted(Fault::Refused(_))));
        assert_eq!(from_same, from_narrow);
        assert_eq!(from_fit, from_narrow);
        assert_eq!(from_ite, from_narrow);
        assert_ne!(from_count, from_narrow);
        assert!(matches!(from_count, NoTerm::Faulted(Fault::Refused(_))));
    }

    #[test]
    fn conjunct_lowering_order_gives_identical_verdicts() {
        use fair_solve::{Answer, Engine, IntS, Sort as SolverSort, Term};

        fn prove_in_order(reverse: bool, valid: bool) -> (bool, bool) {
            Engine::<&str>::with(|engine, asks| {
                let ints = engine.seq_sort(SolverSort::INT);
                let xs = engine.var(ints, "xs");
                let x = engine.var(IntS, "x");
                let i = engine.var(IntS, "i");
                let zero = engine.int(0);
                let one = engine.int(1);
                let len_xs = engine.length(xs);
                let replaced = engine
                    .replace_at(xs, i, Term::from(x))
                    .expect("replace_at builds");
                let len_rep = engine.length(replaced);
                let c_len = engine.same(len_rep, len_xs).expect("same builds");
                let take_rep = engine.take(replaced, i);
                let take_xs = engine.take(xs, i);
                let c_take = engine.same(take_rep, take_xs).expect("same builds");
                let i_plus_1 = engine.add(i, one).expect("add builds");
                let drop_rep = engine.drop(replaced, i_plus_1);
                let drop_xs = engine.drop(xs, i_plus_1);
                let c_drop = engine.same(drop_rep, drop_xs).expect("same builds");
                let in_low = engine.le(zero, i).expect("le builds");
                let in_high = engine.lt(i, len_xs).expect("lt builds");
                let mut given = vec![in_low, in_high];
                let mut conjuncts = vec![c_len, c_take, c_drop];
                if !valid {
                    let bad = engine
                        .same(Term::from(replaced), Term::from(xs))
                        .expect("same builds");
                    conjuncts.push(bad);
                }
                if reverse {
                    given.reverse();
                    conjuncts.reverse();
                }
                let given: Vec<_> = given
                    .into_iter()
                    .map(|g| engine.closed(g).expect("given closes"))
                    .collect();
                let goal = engine.and(&conjuncts);
                let goal = engine.closed(goal).expect("goal closes");
                match engine.prove(&asks, &given, goal, &mut ()) {
                    Answer::Proved(_) => (true, false),
                    Answer::Refuted(_) => (false, true),
                    Answer::Unanswered(why) => panic!("expected decided answer, got {why:?}"),
                }
            })
        }

        assert_eq!(prove_in_order(false, true), (true, false));
        assert_eq!(prove_in_order(true, true), (true, false));
        assert_eq!(prove_in_order(false, false), (false, true));
        assert_eq!(prove_in_order(true, false), (false, true));
    }
}
