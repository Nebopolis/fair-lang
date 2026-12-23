//! The tier a task asks of a model, sealed: each runtime states its model of
//! each tier as a row of its own.

use crate::{Is, Unparsed, Variants};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Is, Variants)]
#[is(on = Tier, has, forward(Word, FromStr(err = Unparsed)))]
#[variants(spelled(what = "model's tier"))]
pub(crate) enum Level {
    /// Short, closely briefed work.
    #[is(built)]
    Light,
    /// Longer work that needs the runtime's stronger model.
    #[is(built)]
    Standard,
    /// Difficult work escalated past the standard tier.
    #[is(built)]
    Strong,
}

/// How much a task asks of its model. Each runtime states its model of each
/// tier as a row on [`tier`]'s types, so a tier added fails each runtime
/// until it answers. Read, shown and saved as its name in snake case.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Hash)]
pub struct Tier(pub(crate) Level);

impl Tier {
    /// The next stronger tier above `self`, or `None` at the strongest tier.
    #[must_use]
    pub const fn next(self) -> Option<Tier> {
        match self.0 {
            Level::Light => Some(Tier::STANDARD),
            Level::Standard => Some(Tier::STRONG),
            Level::Strong => None,
        }
    }
}
