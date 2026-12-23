//! Where a commit came from.

use crate::Variants;

/// Where a commit came from, as a reading judges it, read, saved and sent as
/// its word, `upstream` or `here`, which a person reads too.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Variants,
    strum::VariantArray,
    strum::EnumMessage,
    crate::WordSchema,
)]
#[variants(spelled(what = "commit's origin"))]
pub enum CommitOrigin {
    /// Reviewed elsewhere.
    Upstream,
    /// Proposed in this job.
    Here,
}

impl CommitOrigin {
    /// Whether its edits stand as written: an upstream commit's do.
    #[must_use]
    pub const fn stands(&self) -> bool {
        matches!(self, CommitOrigin::Upstream)
    }

    /// Whether a person on the job made it.
    #[must_use]
    pub const fn is_persons(&self) -> bool {
        matches!(self, CommitOrigin::Here)
    }
}
