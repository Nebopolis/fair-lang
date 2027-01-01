//! What is to be shown, sealed.

use fair_base::{Cited, CitedText, Is};
use fair_lang_base::Reported;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::Graded as _;

use super::{
    Answers, CanGive, CanTake, CaseTaken, Describes, Disjoint, EndWithin, Ends, ForInputs, Holds,
    KeepsAlone, KeepsEnd, LeftWithin, Meets, Narrows, OverDeclared, OverModel, PairCovered,
    ReachGoal, Starts, StepGoal, Taken,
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
    /// A rule holds across a step no machine takes.
    #[is(ty = "KeepsAlone<'m>", built(from))]
    KeepsAlone(KeepsAlone<'m>),
    /// A place a step no machine takes writes meets a refinement after it.
    #[is(ty = "LeftWithin<'m>", built(from))]
    LeftWithin(LeftWithin<'m>),
    /// A rule holds across an end step of a lifespan.
    #[is(ty = "KeepsEnd<'m>", built(from))]
    KeepsEnd(KeepsEnd<'m>),
    /// A place an end step of a lifespan writes meets a refinement after it.
    #[is(ty = "EndWithin<'m>", built(from))]
    EndWithin(EndWithin<'m>),
    /// The rules that say what a step does can all hold where it is taken.
    #[is(ty = "CanTake<'m>", built(from))]
    CanTake(CanTake<'m>),
    /// A rule no step is held to holds in any state.
    #[is(ty = "Holds<'m>", built(from))]
    Holds(Holds<'m>),
    /// A rule over the model holds, computed once.
    #[is(ty = "OverModel<'m>", built(from))]
    OverModel(OverModel<'m>),
    /// A rule over a record's declared values holds for each tuple of
    /// them whose latest-declared member is one value.
    #[is(ty = "OverDeclared<'m>", built(from))]
    OverDeclared(OverDeclared<'m>),
    /// An op's server answers each call within the op's limit.
    #[is(ty = "Answers<'m>", built(from))]
    Answers(Answers<'m>),
    /// Some value meets what is stated of a function with no body.
    #[is(ty = "CanGive<'m>", built(from))]
    CanGive(CanGive<'m>),
    /// Each run of a machine can go on to its end.
    #[is(ty = "Ends<'m>", built(from))]
    Ends(Ends<'m>),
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
        let GoalForms::Starts(asked) = &self.0 else {
            return None;
        };
        Some((CitedText::new().text("the start of ")).cite(asked.machine.path()))
    }

    /// The rule it asks of the states a run may start in.
    #[must_use]
    pub const fn rule_at_start(&self) -> Option<Declared<'m, kind::Rule>> {
        match &self.0 {
            GoalForms::Starts(asked) => Some(asked.rule),
            GoalForms::Holds(asked) => Some(asked.rule),
            _ => None,
        }
    }

    /// The law of the design it asks hold for every input, none for any
    /// other goal.
    #[must_use]
    pub(crate) fn law(&self) -> Option<Declared<'m, kind::Fn>> {
        match &self.0 {
            GoalForms::ForInputs(asked) => asked.law(),
            GoalForms::Meets(_)
            | GoalForms::KeepsAlone(_)
            | GoalForms::LeftWithin(_)
            | GoalForms::KeepsEnd(_)
            | GoalForms::EndWithin(_)
            | GoalForms::CanTake(_)
            | GoalForms::Narrows(_)
            | GoalForms::Describes(_)
            | GoalForms::Disjoint(_)
            | GoalForms::PairCovered(_)
            | GoalForms::CaseTaken(_)
            | GoalForms::Starts(_)
            | GoalForms::Holds(_)
            | GoalForms::OverModel(_)
            | GoalForms::OverDeclared(_)
            | GoalForms::Answers(_)
            | GoalForms::CanGive(_)
            | GoalForms::Ends(_)
            | GoalForms::Reach(_)
            | GoalForms::Step(_) => None,
        }
    }

    /// The error a part it reads holds, as the handle it is built from
    /// answers it, which a goal is shown by in place of a verdict.
    #[must_use]
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        match &self.0 {
            GoalForms::Meets(meets) => meets.obligation.failure(),
            GoalForms::ForInputs(inputs) => inputs.function().open().err(),
            GoalForms::KeepsAlone(asked) => asked.rule.step().failure(),
            GoalForms::LeftWithin(left) => left.refinement.step().failure(),
            GoalForms::KeepsEnd(asked) => asked.rule.step().failure(),
            GoalForms::EndWithin(left) => left.refinement.step().failure(),
            GoalForms::CanGive(asked) => asked.of.open().err(),
            GoalForms::CanTake(calls) => calls.failure(),
            GoalForms::Narrows(narrows) => narrows.narrowing.failure(),
            GoalForms::Disjoint(disjoint) => disjoint.overlap.failure(),
            GoalForms::PairCovered(covered) => covered.pair.failure(),
            GoalForms::OverDeclared(over) => over.at.failure(),
            GoalForms::Reach(reach) => reach.failure(),
            GoalForms::Step(step) => step.step().failure(),
            GoalForms::Describes(_)
            | GoalForms::CaseTaken(_)
            | GoalForms::Starts(_)
            | GoalForms::Holds(_)
            | GoalForms::OverModel(_)
            | GoalForms::Ends(_)
            | GoalForms::Answers(_) => None,
        }
    }

    /// Whether it asks whether a step keeps a limit that the step changes
    /// nothing of: no place the limit's guard reads, and not its machine's
    /// state. Such a step keeps it, whatever else of the step reads.
    #[must_use]
    pub(crate) fn unwritten(&self) -> bool {
        let GoalForms::Step(StepGoal::KeepsLimit(asked)) = &self.0 else {
            return false;
        };
        !asked.step.may_change_guard(asked.limit.step())
    }

    /// The word of its form.
    #[must_use]
    pub const fn form(&self) -> &'static str {
        match &self.0 {
            GoalForms::Meets(_) => "meets",
            GoalForms::ForInputs(_) => "for_inputs",
            GoalForms::Narrows(_) => "narrows",
            GoalForms::Describes(_) => "describes",
            GoalForms::Disjoint(_) => "disjoint",
            GoalForms::PairCovered(_) => "pair_covered",
            GoalForms::CaseTaken(_) => "case_taken",
            GoalForms::Starts(_) => "starts",
            GoalForms::KeepsAlone(_) => "keeps_alone",
            GoalForms::LeftWithin(_) => "left_within",
            GoalForms::KeepsEnd(_) => "keeps_end",
            GoalForms::EndWithin(_) => "end_within",
            GoalForms::CanTake(_) => "can_take",
            GoalForms::Holds(_) => "holds",
            GoalForms::OverModel(_) => "over_model",
            GoalForms::OverDeclared(_) => "over_declared",
            GoalForms::Answers(_) => "answers",
            GoalForms::CanGive(_) => "can_give",
            GoalForms::Ends(_) => "ends",
            GoalForms::Reach(ReachGoal::Reached(_)) => "reached",
            GoalForms::Reach(ReachGoal::Leaves(_)) => "leaves",
            GoalForms::Step(StepGoal::Keeps(_)) => "keeps",
            GoalForms::Step(StepGoal::Instances(_)) => "instances",
            GoalForms::Step(StepGoal::StillMeets(_)) => "still_meets",
            GoalForms::Step(StepGoal::KeepsLimit(_)) => "keeps_limit",
        }
    }

    /// Whether this goal is decided purely by concrete evaluation (`ByEval`),
    /// never invoking the SMT solver or timeline search.
    #[must_use]
    pub fn is_fast_eval(&self) -> bool {
        match &self.0 {
            GoalForms::Narrows(narrows) => !narrows.narrowing.is_condition(),
            GoalForms::Describes(_) | GoalForms::OverModel(_) | GoalForms::OverDeclared(_) => true,
            _ => false,
        }
    }

    /// The owning caller declaration if this goal is a [`CanTake`] check, used to
    /// locate call rules that `Row::about` in `fair-check` may redirect findings to.
    #[must_use]
    pub fn can_take_root(&self) -> Option<Declared<'m, Any>> {
        let GoalForms::CanTake(asked) = &self.0 else {
            return None;
        };
        Some(match asked.step {
            Taken::Machine(step) => step.machine().declared().any(),
            Taken::Lone(step) => step.declared(),
            Taken::End(step) => step.lifespan_declared(),
        })
    }

    /// Declarations directly carried by this goal's semantic handles.
    #[must_use]
    pub fn direct_decls(&self) -> [Option<Declared<'m, Any>>; 2] {
        match &self.0 {
            GoalForms::Meets(asked) => [
                Some(asked.obligation.owner()),
                Some(asked.obligation.stated_by()),
            ],
            GoalForms::ForInputs(asked) => [
                Some(asked.function().any()),
                asked.promised().map(|promised| promised.rule().any()),
            ],
            GoalForms::Narrows(asked) => [Some(asked.narrowing.field().any()), None],
            GoalForms::Describes(asked) => [Some(asked.record.any()), None],
            GoalForms::Disjoint(asked) => [
                Some(asked.overlap.branded(|m, _| m.machine().declared().any())),
                None,
            ],
            GoalForms::PairCovered(asked) => [
                Some(asked.pair.branded(|m, _| m.machine().declared().any())),
                None,
            ],
            GoalForms::CaseTaken(asked) => [Some(asked.step.machine().declared().any()), None],
            GoalForms::Starts(asked) => [Some(asked.machine.any()), Some(asked.rule.any())],
            GoalForms::KeepsAlone(asked) => [
                Some(asked.rule.step().declared()),
                Some(asked.rule.rule().any()),
            ],
            GoalForms::LeftWithin(asked) => [
                Some(asked.refinement.step().declared()),
                Some(asked.refinement.written().stated_by()),
            ],
            GoalForms::KeepsEnd(asked) => [
                Some(asked.rule.step().lifespan_declared()),
                Some(asked.rule.rule().any()),
            ],
            GoalForms::EndWithin(asked) => [
                Some(asked.refinement.step().lifespan_declared()),
                Some(asked.refinement.written().stated_by()),
            ],
            GoalForms::CanTake(asked) => [
                Some(match asked.step {
                    Taken::Machine(step) => step.machine().declared().any(),
                    Taken::Lone(step) => step.declared(),
                    Taken::End(step) => step.lifespan_declared(),
                }),
                None,
            ],
            GoalForms::Holds(asked) => [Some(asked.rule.any()), None],
            GoalForms::OverModel(asked) => [Some(asked.rule.any()), None],
            GoalForms::OverDeclared(_) => [None, None],
            GoalForms::Answers(asked) => [Some(asked.op.any()), None],
            GoalForms::CanGive(asked) => [Some(asked.of.any()), None],
            GoalForms::Ends(asked) => [Some(asked.machine.declared().any()), None],
            GoalForms::Reach(asked) => [Some(asked.state().machine().declared().any()), None],
            GoalForms::Step(asked) => {
                let second = match asked {
                    StepGoal::Keeps(k) => k.held.rule().any(),
                    StepGoal::Instances(i) => i.member.rule().any(),
                    StepGoal::StillMeets(sm) => sm.refinement.stated_by(),
                    StepGoal::KeepsLimit(kl) => kl.limit.step().machine().declared().any(),
                };
                [Some(asked.step().machine().declared().any()), Some(second)]
            }
        }
    }
}
