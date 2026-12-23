//! The words a reading of an edit is stated in, which a reader sends, the
//! engine checks and saves, and a land's message tells a person.

use std::fmt;

use crate::Variants;

/// How a file's edit is meant, read, saved and sent as its word:
/// `instructions`, `technical_change` or `rewording`.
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
#[variants(spelled(what = "edit's kind", phrased))]
pub enum EditKind {
    /// Text to act on, which the task that acts on it removes.
    Instructions,
    /// A change that means what it does.
    TechnicalChange,
    /// Prose held close to verbatim.
    Rewording,
}

/// A person reads a kind as plain words.
impl fmt::Display for EditKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EditKind::Instructions => "instructions",
            EditKind::TechnicalChange => "technical change",
            EditKind::Rewording => "rewording",
        })
    }
}

mod origin;

pub use origin::CommitOrigin;
