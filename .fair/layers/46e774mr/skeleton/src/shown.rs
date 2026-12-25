//! What the language says of a keyed node that the ties table records: its fingerprint, and the keyed node it sits under.

use crate::{NodeKey, ShortHash};

/// A node with a row in the ids table, as a tie sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TiedNode {
    /// Its fingerprint, as the ids table holds it.
    pub fingerprint: ShortHash,
    /// The keyed node it sits directly under, none for a node under no other.
    pub within: Option<NodeKey>,
}
