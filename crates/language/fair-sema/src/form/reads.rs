//! What a rule's conditions read, sealed.

use fair_lang_base::{Diagnosed, Leaf};

use crate::route::AskingCheck;

/// What a rule's conditions read: the model, a record's declared values, or
/// values only.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub(crate) enum RuleReads {
    /// The design's own nodes, through what std gives: it is decided
    /// once over the model.
    Model,
    /// The values the design declares of a record type, which its `then`
    /// ranges over at its head: it is decided for each of them.
    Declared,
    /// Values only.
    Values,
}

impl RuleReads {
    /// The check it routes to, none where it reads values alone.
    pub(crate) const fn asked(self) -> Option<AskingCheck> {
        match self {
            RuleReads::Model => Some(AskingCheck::Model),
            RuleReads::Declared => Some(AskingCheck::Declared),
            RuleReads::Values => None,
        }
    }
}
