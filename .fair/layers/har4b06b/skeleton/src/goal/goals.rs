//! What is to be shown, sealed.

use fair_base::{Cited, CitedText, Is};
use fair_lang_base::Reported;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::Graded as _;

use super::{
    Answers, CanTake, CaseTaken, Describes, Disjoint, ForInputs, Holds, LeftWithin, Meets, Narrows,
    OverDeclared, OverModel, PairCovered, ReachGoal, Starts, StepGoal, Taken,
};

#[derive(Clone, PartialEq, Eq, Debug, Is)]
#[is(on = Goal)]
pub(crate) enum GoalForms<'m> {
    /// A value meets a refinement.
    #[is(ty = "Meets<'m>", built(from))]
    Meets(Meets<'m>),
    /// A rule holds for a function's inputs.
    #[is(ty = "ForInputs<'m>", built(from))]
    ForInputs(ForInputs<'m>),
    /// An attribute narrows the one it inherits.
    #[is(ty = "Narrows<'m>", built(from))]
    Narrows(Narrows<'m>),
    /// What an attribute type's `via attr` says computes.
    #[is(ty = "Describes<'m>", built(from))]
    Describes(Describes<'m>),
    /// Two steps that take one pair are not both taken.
    #[is(ty = "Disjoint<'m>", built(from))]
    Disjoint(Disjoint<'m>),
    /// A pair a step can take is always taken.
    #[is(ty = "PairCovered<'m>", built(from))]
    PairCovered(PairCovered<'m>),
    /// A case below others takes some value they do not.
    #[is(ty = "CaseTaken<'m>", built(from))]
    CaseTaken(CaseTaken<'m>),
    /// A rule of a state leaves its machine a state to start in.
    #[is(ty = "Starts<'m>", built(from))]
    Starts(Starts<'m>),
    /// A place a call of a writing definition writes meets a refinement
    /// after it.
    #[is(ty = "LeftWithin<'m>", built(from))]
    LeftWithin(LeftWithin<'m>),
    /// The rules of the calls of a step of a machine, or of a call of a
    /// writing definition, can all hold where it is taken.
    #[is(ty = "CanTake<'m>", built(from))]
    CanTake(CanTake<'m>),
    /// A rule no step is held to holds in any state.
    #[is(ty = "Holds<'m>", built(from))]
    Holds(Holds<'m>),
    /// A rule over the model holds, computed once.
    #[is(ty = "OverModel<'m>", built(from))]
    OverModel(OverModel<'m>),
    /// A rule over a std record's declared values holds for each tuple of
    /// them whose latest-declared member is one value.
    #[is(ty = "OverDeclared<'m>", built(from))]
    OverDeclared(OverDeclared<'m>),
    /// An op's server answers each call within the op's limit.
    #[is(ty = "Answers<'m>", built(from))]
    Answers(Answers<'m>),
    /// A goal of the reach of a machine's states.
    #[is(ty = "ReachGoal<'m>")]
    Reach(ReachGoal<'m>),
    /// A goal across one step of a machine.
    #[is(ty = "StepGoal<'m>")]
    Step(StepGoal<'m>),
}

/// What is to be shown: one goal form, built by `From` its form.
#[derive(Clone, Debug)]
pub struct Goal<'m>(pub(crate) GoalForms<'m>);

impl<'m> Goal<'m> {
    /// The start it is asked of, in words, where it is of the states a machine
    /// starts in.
    #[must_use]
    pub fn start(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// The rule it asks of the states a run may start in.
    #[must_use]
    pub const fn rule_at_start(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The law of the design it asks hold for every input, none for any
    /// other goal.
    #[must_use]
    pub(crate) fn law(&self) -> Option<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// The error a part it reads holds, as the handle it is built from
    /// answers it, which a goal is shown by in place of a verdict.
    #[must_use]
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// Whether it asks whether a step keeps a limit that the step changes
    /// nothing of: no place the limit's guard reads, and not its machine's
    /// state. Such a step keeps it, whatever else of the step reads.
    #[must_use]
    pub(crate) fn unwritten(&self) -> bool {
        todo!()
    }

    /// The word of its form.
    #[must_use]
    pub const fn form(&self) -> &'static str {
        todo!()
    }

    /// Whether this goal is decided purely by concrete evaluation (`ByEval`),
    /// never invoking the SMT solver or timeline search.
    #[must_use]
    pub const fn is_fast_eval(&self) -> bool {
        todo!()
    }

    /// The owning caller declaration if this goal is a [`CanTake`] check, used to
    /// locate call rules that `Row::about` in `fair-check` may redirect findings to.
    #[must_use]
    pub fn can_take_root(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// Declarations directly carried by this goal's semantic handles.
    #[must_use]
    pub fn direct_decls(&self) -> [Option<Declared<'m, Any>>; 2] {
        todo!()
    }
}
