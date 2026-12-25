//! What an open item waits on.

use std::fmt;

/// What an open item waits on: a decision the prover did not reach,
/// or a law of the design not proved itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Awaits {
    /// A decision the prover did not reach.
    Decision,
    /// A law of the design that is not proved itself.
    Law,
}

impl fmt::Display for Awaits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Awaits {
    /// Whether it waits on a decision the prover did not reach.
    pub(crate) const fn is_decision(self) -> bool {
        todo!()
    }
}
