//! Why a goal is not asked, sealed: the checks' own reasons, beside the
//! reason sema gives a rule the checker does not ask.

use fair_base::NodePath;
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
    /// A rule nothing is asked of, with the events and ops its `when` names,
    /// which no step takes.
    Nothing(Vec<NodePath>),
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
    Skipped::Nothing(named) if named.is_empty() => ["nothing is asked of this rule: no check reads it"],
    Skipped::Nothing(named) => [
        "nothing is asked of this rule: no step takes ",
        each(named, " or ", |one| [cite(one)]),
    ],
    Skipped::Unasked(why) => [then(why)],
});

impl Skip {
    /// A rule under a function with no body.
    pub(crate) const CONTRACT: Skip = Skip(Skipped::Contract);

    /// A rule that says what a call of an effect or an op does.
    pub(crate) const OF_CALL: Skip = Skip(Skipped::OfCall);

    /// A rule nothing is asked of, whose `when` names `named`.
    pub(crate) const fn nothing(named: Vec<NodePath>) -> Skip {
        Skip(Skipped::Nothing(named))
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
            | Skipped::Nothing(_)
            | Skipped::Unasked(_) => false,
        }
    }
}
