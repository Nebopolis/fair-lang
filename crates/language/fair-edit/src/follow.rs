//! What following the ids table found, and what such a finding is about.

use fair_base::{DesignFile, Is, Located, NodeKey, Visit};

use crate::ids::{FollowedFacts, NodeFollowed, SharedId, StaleRow, UnreadRow};
use crate::keyed::Keyed;

#[derive(Debug, Clone, PartialEq, Eq, Is, Visit)]
#[is(on = Followed)]
#[visit(facts = FollowedFacts)]
enum FollowedCase {
    /// What following found about a node.
    Node(NodeFollowed),
    /// An id on more than one row: about the table.
    #[is(built = "pub(crate)")]
    SharedId(SharedId),
    /// A row whose node is gone, which fmt drops.
    #[is(built = "pub(crate)")]
    Stale(StaleRow),
    /// A line of the table that does not read.
    #[is(built = "pub(crate)")]
    Unread(UnreadRow),
}

/// What following the ids table found, typed as a finding: about a node,
/// or about the table. Each case states its facts through
/// [`FollowedFacts`], and the design's check places it.
#[derive(Debug, Clone)]
pub struct Followed(FollowedCase);

impl Followed {
    /// What following found about a node.
    pub(crate) fn of_node(found: NodeFollowed) -> Followed {
        Followed(FollowedCase::Node(found))
    }

    /// What it found about a node, none for a finding about the table.
    #[must_use]
    pub(crate) fn node(&self) -> Option<&NodeFollowed> {
        match &self.0 {
            FollowedCase::Node(found) => Some(found),
            FollowedCase::SharedId(_) | FollowedCase::Stale(_) | FollowedCase::Unread(_) => None,
        }
    }

    /// Where it is written in `keyed`: its node's first line, or the ids
    /// table, at the line that does not read.
    pub(crate) fn written_in(&self, keyed: &Keyed) -> Located {
        let table = Located::whole(DesignFile::IDS);
        match &self.0 {
            FollowedCase::Node(found) => (keyed.outline().node(found.at))
                .and_then(|node| keyed.located(node.span?))
                .unwrap_or(table),
            FollowedCase::SharedId(_) | FollowedCase::Stale(_) => table,
            FollowedCase::Unread(unread) => Located {
                file: DesignFile::IDS,
                line: Some(unread.line),
            },
        }
    }
}

/// What a finding of following is about within its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowedAbout {
    /// The node, or the table, as a whole.
    Whole,
    /// The node's row.
    Row,
    /// The node of this key.
    Node(NodeKey),
}
