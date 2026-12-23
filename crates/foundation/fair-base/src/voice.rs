//! Who a session with a person's tools speaks as, which the engine records
//! of a run, the protocol of a choice and an answer, and a feed reads to
//! pick the events it prints.

use std::fmt;

use crate::Variants;

/// Who a session with a person's tools speaks as: a person, or the session
/// a job launched as its supervisor. It is read, saved and sent as its word:
/// `person` or `supervisor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Variants, strum::VariantArray, strum::EnumMessage)]
#[variants(spelled(what = "speaker", phrased))]
pub enum Speaker {
    /// A person, in any session that is no job's supervisor.
    Person,
    /// The session a job launched as its supervisor.
    Supervisor,
}

impl Speaker {
    /// Whether it is the supervisor.
    #[must_use]
    pub const fn is_supervisor(&self) -> bool {
        matches!(self, Speaker::Supervisor)
    }
}

/// A person reads who spoke as plain words.
impl fmt::Display for Speaker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Speaker::Person => "a person",
            Speaker::Supervisor => "the job's supervisor",
        })
    }
}
