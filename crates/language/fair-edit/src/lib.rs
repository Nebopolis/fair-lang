//! Identity and change in a `.fair` design. [`Keyed`] is a design's files
//! read into trees, with the ids table followed to the key of each
//! node, so a node keeps its key across a rename, a move and an edit. What
//! following found is [`Followed`], each a finding typed with its code. It
//! reads its parts once, when first
//! asked. Each keyed node and each folder is a [`Part`] with a digest of
//! its own content, and [`Described`] says what changed between two designs,
//! part by part. [`Keyed::edit`] makes a request of the design tool whole,
//! as edits of the trees, and [`Keyed::fmt`] writes each file in its one
//! spelling with the ids table followed to it.

#![forbid(clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod bring;
mod changes;
mod edit;
mod files;
mod follow;
mod ids;
mod is_part;
mod keyed;
mod keys;
mod label;
mod merge;
mod name;
mod node;
mod outline;
mod parts;
mod presence;
mod refused;
mod walk;

pub use bring::{Bring, Rebound, Unbrought, Went};
pub use changes::{ChangeLine, Described};
pub use edit::EditRequest;
pub use files::{DesignFiles, DesignText, DesignTexts, Formatted, TextOfDesign};
pub use follow::{Followed, FollowedAbout};
pub use ids::FollowedFacts;
pub use keyed::Keyed;
pub use keys::Sheet;
pub use label::NodeLabel;
pub use merge::{IdsMeeting, IdsMerged, IdsMet, IdsTable, IdsUnread};
pub use name::{DoubtedTarget, NodeName};
pub use node::{NodePart, Part};
pub use outline::{NodeSpans, OutlineAt, OutlineNode, SpanIndex};
pub use parts::DesignParts;
pub use presence::Presence;
pub use refused::{Error, Labelled};
