//! What a check asks the prover. The check states the code a break of
//! each goal is reported under where it asks it, fair-prove owns the goal
//! forms and their words, and the ledger reads every goal: a check
//! supplies no proof of its own.

use std::collections::BTreeSet;

use crate::codes::GoalCode;
use fair_base::{DeclaredCode, KindCode};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::range::RangeAt;
use fair_lang_base::Reported;
pub(crate) use fair_prove::{
    Answers, CanTake, CaseTaken, Describes, Disjoint, ForInputs, Goal, Holds, Instances, Keeps,
    Leaves, LeftWithin, Meets, Narrows, OverDeclared, OverModel, PairCovered, Reached, Starts,
    StillMeets, Taken,
};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{Graded, StepRef};
use fair_sema::route::{DeclaredRange, NotAsked};
use fair_syntax::{GradeWeight, NodeRef};

use crate::layer::Cx;
use crate::skipped::Skip;
use crate::within::Subject;

/// What a goal or a finding is about: a node, and what within it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct About {
    /// The node.
    pub node: NodeRef,
    /// What within the node.
    pub subject: Subject,
}

/// What a break of a goal is reported as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Breaks {
    /// The code of its finding.
    pub code: &'static DeclaredCode,
    /// The grade of the rule the goal is of, where it is a graded rule's.
    pub grade: Option<GradeWeight>,
}

impl Breaks {
    /// A break reported under `code`, weighed as `grade` binds where a
    /// rule's grade does.
    fn of(code: impl KindCode, grade: Option<GradeWeight>) -> Breaks {
        todo!()
    }
}

/// A handle the checker asks a rule's goal of, with how much a break of
/// it matters. Only [`Asked::rule`] makes one, and [`Ruled::at_each`] splits
/// one; asking its goal or leaving it to its calls takes one by value, so
/// each grade read writes its rows.
#[derive(Debug)]
#[must_use = "a rule asked has a row only once its goal is asked or left to its calls"]
pub(crate) struct Ruled<H> {
    of: H,
    binds: GradeWeight,
}

impl<'m> Ruled<DeclaredRange<'m>> {
    /// The ranged rule's grade, read once, owed by each of the tuples the
    /// model check asks it of, each with the line its latest-declared value
    /// is written on, none for the tuples of values no line declares.
    pub(crate) fn at_each(
        self,
        within: &'m Interpreted,
    ) -> impl Iterator<Item = (Option<NodeRef>, Ruled<RangeAt<'m>>)> + use<'m> {
        todo!()
    }
}

/// What one ledger entry is about: the node and subject, the step where it is
/// a step goal, and the undecided code of the check that wrote it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct GoalMeta<'m> {
    pub(crate) about: About,
    pub(crate) step: Option<StepRef<'m>>,
    pub(crate) undecided: &'static DeclaredCode,
}

/// One goal a check wrote: asked of the prover, or not asked with why.
/// Its code where it is not decided is the asking check's kind's.
#[derive(Clone, Debug)]
pub(crate) struct Entry<'m> {
    pub(crate) meta: GoalMeta<'m>,
    pub(crate) asked: Result<Obliged<'m>, Skip>,
}

/// A goal asked, with what a break of it is reported with.
#[derive(Clone, Debug)]
pub(crate) struct Obliged<'m> {
    pub(crate) goal: Goal<'m>,
    pub(crate) breaks: Breaks,
}

/// What the checks ask, in the order asked. The prover consumes it, and
/// only [`Asked`] writes to it.
#[derive(Clone, Debug, Default)]
pub(crate) struct GoalDraft<'m> {
    pub(crate) entries: Vec<Entry<'m>>,
}

/// The sink a check that proves is handed. It takes goals and nothing
/// else: no finding and no verdict.
#[derive(Debug)]
pub(crate) struct Asked<'a, 'm> {
    draft: &'a mut GoalDraft<'m>,
    undecided: &'static DeclaredCode,
}

impl<'a, 'm> Asked<'a, 'm> {
    /// The sink for goals of the kind `C`, a goal not decided reported
    /// under `C::UNDECIDED`.
    pub(crate) fn new<C: GoalCode>(draft: &'a mut GoalDraft<'m>) -> Asked<'a, 'm> {
        todo!()
    }
}

impl<'m> Asked<'_, 'm> {
    /// Asks that `goal` hold, of what `about` names, a break reported
    /// under `breaks`.
    pub(crate) fn oblige(
        &mut self,
        about: About,
        goal: impl Into<Goal<'m>>,
        breaks: impl KindCode,
    ) {
        todo!()
    }

    /// Asks that `goal` hold across `step`, of what `about` names, a break
    /// reported under `breaks`.
    pub(crate) fn oblige_step(
        &mut self,
        about: About,
        step: StepRef<'m>,
        goal: impl Into<Goal<'m>>,
        breaks: impl KindCode,
    ) {
        todo!()
    }

    /// Whether the rule of `of` is asked, as sema grades it: the one
    /// statement of it. Where it is not asked, the ledger records why
    /// about `about`, and none is given. Where the rule has no route,
    /// nothing is recorded and none is given.
    pub(crate) fn rule<H: Graded<'m>>(&mut self, about: About, of: H) -> Option<Ruled<H>> {
        todo!()
    }

    /// As [`Self::rule`], recording `step` when the rule is asked across a step.
    pub(crate) fn rule_step<H: Graded<'m>>(
        &mut self,
        about: About,
        step: StepRef<'m>,
        of: H,
    ) -> Option<Ruled<H>> {
        todo!()
    }

    fn rule_with<H: Graded<'m>>(
        &mut self,
        about: About,
        step: Option<StepRef<'m>>,
        of: H,
    ) -> Option<Ruled<H>> {
        todo!()
    }

    /// Asks the goal `goal` makes of the handle `ruled` graded, of what
    /// `about` names: a break is reported under `breaks` and weighs as
    /// the rule's grade binds.
    pub(crate) fn oblige_rule<H, G: Into<Goal<'m>>>(
        &mut self,
        ruled: Ruled<H>,
        about: About,
        breaks: impl KindCode,
        goal: impl FnOnce(H) -> G,
    ) {
        todo!()
    }

    /// As [`Self::oblige_rule`], recording `step` for a goal asked across a step.
    pub(crate) fn oblige_step_rule<H, G: Into<Goal<'m>>>(
        &mut self,
        ruled: Ruled<H>,
        about: About,
        step: StepRef<'m>,
        breaks: impl KindCode,
        goal: impl FnOnce(H) -> G,
    ) {
        todo!()
    }

    /// Records `goal` as asked: the prover decides it, or returns the error it rests on.
    fn ask(&mut self, about: About, step: Option<StepRef<'m>>, goal: Goal<'m>, breaks: Breaks) {
        todo!()
    }

    /// Records that a goal about `about` is not asked: the machine it is
    /// of has no model, for the error `why`.
    pub(crate) fn no_model(&mut self, about: About, why: &Reported) {
        todo!()
    }

    fn push(&mut self, about: About, step: Option<StepRef<'m>>, asked: Result<Obliged<'m>, Skip>) {
        todo!()
    }

    /// Records why no goal is asked of each rule of `cx` that no entry is
    /// about yet. One that rests on an error, which is shown as itself, has
    /// none.
    pub(crate) fn rest(&mut self, cx: &Cx<'m>) {
        todo!()
    }

    /// Records that the rule `ruled`, under a function with no body, is a
    /// contract each call of the function assumes, asked where it is made.
    pub(crate) fn contract<H>(&mut self, _: Ruled<H>, about: About) {
        todo!()
    }
}
