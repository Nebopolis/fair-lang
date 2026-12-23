//! What is asked of the reach of a machine's states.

use fair_lang_base::Reported;
use fair_sema::model::handles::{Branded, Own, State};

use super::{Leaves, Reached};

/// What is asked of the reach of a machine's states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ReachGoal<'m> {
    /// A state is reached.
    Reached(Reached<'m>),
    /// A state reached is left.
    Leaves(Leaves<'m>),
}

/// Which question of a state's reach is asked, without its state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ReachKind {
    /// The state is reached.
    Reached,
    /// The state reached is left.
    Leaves,
}

/// A reach question paired with its own branded state. Only
/// [`ReachGoal::branded`] makes one, so the question cannot be paired with
/// a foreign state of the same machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ReachAsked<'m, 'b> {
    kind: ReachKind,
    state: Own<'b, State<'m>>,
}

impl<'m, 'b> ReachAsked<'m, 'b> {
    /// Which reach question is asked.
    pub(crate) const fn kind(self) -> ReachKind {
        self.kind
    }

    /// The branded state the question asks of.
    pub(crate) const fn state(self) -> Own<'b, State<'m>> {
        self.state
    }
}

impl<'m> ReachGoal<'m> {
    /// The error the state it asks of holds.
    pub(crate) fn failure(&self) -> Option<&'m Reported> {
        self.state().failure()
    }

    /// What `f` gives of this goal and its machine under a fresh brand,
    /// which `R` cannot name.
    pub(crate) fn branded<R>(
        self,
        f: impl for<'b> FnOnce(Branded<'m, 'b>, ReachAsked<'m, 'b>) -> R,
    ) -> R {
        let kind = match self {
            ReachGoal::Reached(_) => ReachKind::Reached,
            ReachGoal::Leaves(_) => ReachKind::Leaves,
        };
        self.state()
            .branded(|m, state| f(m, ReachAsked { kind, state }))
    }

    /// The state it asks of, of the machine it asks of.
    pub(crate) fn state(&self) -> State<'m> {
        match self {
            ReachGoal::Reached(reached) => reached.state,
            ReachGoal::Leaves(leaves) => leaves.state,
        }
    }
}
