//! How much a finding or diagnostic matters, and the one tally by weight.

use serde::{Deserialize, Serialize};

use crate::{Leaf, Variants};

/// How much a finding or diagnostic matters, saved as its name in snake case.
/// Its `Ord` puts failing severities before non-failing ones (`Error < Warning < Note < Expected < Gap`) for both map keys and finding display order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, Variants)]
#[variants(spelled(what = "severity"))]
pub enum Severity {
    /// The design is wrong until it changes. `#[codes(severity = Error)]` names it.
    Error,
    /// A finding to triage.
    Warning,
    /// Information.
    Note,
    /// A finding the design states it gives, by an `expect` line or a
    /// tolerance such as `cost.tolerate`.
    Expected,
    /// What nothing checks, as its finding's words say why: what the tool
    /// could not check or decide, what the design names no check of, or
    /// what the design's layout or ties leave no check able to reach.
    /// Shown and counted, it fails nothing.
    Gap,
}

impl Severity {
    /// The error severity, named by `#[derive(Codes)]`.
    #[doc(hidden)]
    pub const ERROR: Severity = Severity::Error;
    /// The warning severity, named by `#[derive(Codes)]`.
    #[doc(hidden)]
    pub const WARNING: Severity = Severity::Warning;
    /// The note severity, named by `#[derive(Codes)]`.
    #[doc(hidden)]
    pub const NOTE: Severity = Severity::Note;
    /// The gap severity, named by `#[derive(Codes)]`.
    #[doc(hidden)]
    pub const GAP: Severity = Severity::Gap;

    /// Whether a finding of this weight fails a check: an error or a
    /// warning, never a note, an expected finding or a gap. The one rule of what
    /// fails, which CI uses.
    #[must_use]
    pub const fn fails(self) -> bool {
        matches!(self, Severity::Error | Severity::Warning)
    }

    /// Whether it is an error.
    #[must_use]
    pub const fn is_error(self) -> bool {
        matches!(self, Severity::Error)
    }

    /// Whether it is a gap: what nothing checks.
    #[must_use]
    pub const fn is_gap(self) -> bool {
        matches!(self, Severity::Gap)
    }

    /// Whether a person is shown it: an error, a warning, an expected
    /// finding or a gap, not a note.
    #[must_use]
    pub const fn shown(self) -> bool {
        matches!(
            self,
            Severity::Error | Severity::Warning | Severity::Expected | Severity::Gap
        )
    }
}

/// A count for each severity, saved as its counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BySeverity {
    error: u32,
    warning: u32,
    note: u32,
    expected: u32,
    #[serde(default)]
    gap: u32,
}

impl BySeverity {
    /// Counts one finding of `severity`: the one match of a weight to its count.
    pub fn add(&mut self, severity: Severity) {
        let count = match severity {
            Severity::Error => &mut self.error,
            Severity::Warning => &mut self.warning,
            Severity::Note => &mut self.note,
            Severity::Expected => &mut self.expected,
            Severity::Gap => &mut self.gap,
        };
        *count = count.saturating_add(1);
    }

    /// The errors.
    #[must_use]
    pub fn errors(self) -> u32 {
        self.error
    }

    /// The warnings.
    #[must_use]
    pub fn warnings(self) -> u32 {
        self.warning
    }

    /// The gaps.
    #[must_use]
    pub fn gaps(self) -> u32 {
        self.gap
    }
}
