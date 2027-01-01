//! Why a goal is not asked, sealed: the checks' own reasons, beside the
//! reason sema gives a rule the checker does not ask.

use fair_base::{Cited, CitedText, NodePath};
use fair_lang_base::Reported;
use fair_sema::route::NotAsked;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Skipped {
    /// The body it reads holds this error, which is shown as itself.
    Failed(Reported),
    /// The machine it is of has no model, for this error, which is shown
    /// as itself: none of the machine's goals is asked.
    NoModel(Reported),
    /// A rule under a function with no body: a contract each call of the
    /// function assumes, asked where the call is made.
    Contract,
    /// A rule that says what a call of an effect or an op does: each goal over
    /// the call takes it as given, and the code alone can show it.
    OfCall,
    /// A rule nothing is asked of, with the machine or the component whose steps
    /// it is of, where it is of one's, and the events and ops its `when` names,
    /// which none of those takes.
    Untaken(Option<NodePath>, Vec<NodePath>),
    /// A rule of what steps leave that no machine is held to.
    NoStep,
    /// A rule naming a lifespan's end or cut event when no lifespan in the design has that event.
    NoLifespan(Vec<NodePath>),
    /// A rule of what steps leave of an instance, each of which exits.
    OfExits,
    /// A step rule reading an exiting instance primed across one exit step.
    ExitsStep(NodePath, CitedText<Cited>),
    /// A rule the checker does not ask, for this reason.
    Unasked(NotAsked),
}

/// Why a goal is not asked: an error shown as itself, a machine with no
/// model, a contract, a rule of a call, a rule nothing is asked of, or why
/// the checker does not ask a rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Skip(pub(crate) Skipped);

fair_base::words!(Skip(Skipped): fair_base::Cited {
    Skipped::Failed(_) => ["body failed"],
    Skipped::NoModel(_) => ["no model"],
    Skipped::Contract => ["contract"],
    Skipped::OfCall => ["says what a call does"],
    Skipped::Untaken(None, named) => [
        "nothing is asked of this rule: no step takes ",
        each(named, " or ", |one| [cite(one)]),
    ],
    Skipped::Untaken(Some(of), named) => [
        "nothing is asked of this rule: no step of ", cite(of), " takes ",
        each(named, " or ", |one| [cite(one)]),
    ],
    Skipped::NoStep => [
        "nothing is asked of this rule: the design states no step it is of. Write `for` and the \
         machine whose steps it is of, or put it under the effect or the op whose call it is of",
    ],
    Skipped::NoLifespan(named) => [
        "nothing gives ",
        each(named, " or ", |one| [cite(one)]),
        " a step: none of what this rule reads lives in a lifespan with that event; give a component or folder a `via` lifespan attribute",
    ],
    Skipped::OfExits => [
        "nothing is asked of this rule: each step it is of exits, and leaves no instance to read \
         primed. Read the instance unprimed",
    ],
    Skipped::ExitsStep(rule, step) => [
        "nothing is asked of ", cite(rule), " across ", then(step),
        ": it exits and leaves no instance to read primed. Read the instance unprimed, or narrow \
         `when` to non-exit events",
    ],
    Skipped::Unasked(why) => [then(why)],
});

impl Skip {
    /// A rule under a function with no body.
    pub(crate) const CONTRACT: Skip = Skip(Skipped::Contract);

    /// A rule that says what a call of an effect or an op does.
    pub(crate) const OF_CALL: Skip = Skip(Skipped::OfCall);

    /// A rule of what steps leave that no machine is held to.
    pub(crate) const NO_STEP: Skip = Skip(Skipped::NoStep);

    /// A rule naming a lifespan's end or cut event when no lifespan in the design has that event.
    pub(crate) const fn no_lifespan(named: Vec<NodePath>) -> Skip {
        Skip(Skipped::NoLifespan(named))
    }

    /// A rule of what steps leave of an instance, each of which exits.
    pub(crate) const OF_EXITS: Skip = Skip(Skipped::OfExits);

    /// A step rule reading an exiting instance primed across `step`.
    pub(crate) const fn exits_step(rule: NodePath, step: CitedText<Cited>) -> Skip {
        Skip(Skipped::ExitsStep(rule, step))
    }

    /// A rule nothing is asked of, of the steps of `of` where it is of one's,
    /// whose `when` names `named`.
    pub(crate) const fn untaken(of: Option<NodePath>, named: Vec<NodePath>) -> Skip {
        Skip(Skipped::Untaken(of, named))
    }

    /// A goal that rests on a part that holds `why`.
    pub(crate) const fn failed(why: Reported) -> Skip {
        Skip(Skipped::Failed(why))
    }

    /// A goal of a machine that has no model, for `why`.
    pub(crate) const fn no_model(why: Reported) -> Skip {
        Skip(Skipped::NoModel(why))
    }

    /// A rule the checker does not ask, for `why`.
    pub(crate) const fn unasked(why: NotAsked) -> Skip {
        Skip(Skipped::Unasked(why))
    }
}

#[cfg(test)]
impl Skip {
    /// Whether it is for the error of a machine with no model.
    pub(crate) const fn is_no_model(&self) -> bool {
        match self.0 {
            Skipped::NoModel(_) => true,
            Skipped::Failed(_)
            | Skipped::Contract
            | Skipped::OfCall
            | Skipped::Untaken(..)
            | Skipped::NoStep
            | Skipped::NoLifespan(_)
            | Skipped::OfExits
            | Skipped::ExitsStep(..)
            | Skipped::Unasked(_) => false,
        }
    }
}
