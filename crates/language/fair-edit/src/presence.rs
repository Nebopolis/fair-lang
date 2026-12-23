//! In which of two designs a part is.

use fair_base::Digest;

/// In which of two designs a part is: new, gone, or in both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Presence {
    in_before: bool,
    in_after: bool,
}

impl Presence {
    /// Where a part with the digest `was` before and `now` after is, and
    /// whether its own content changed: none where it is in neither.
    pub(crate) fn of(was: Option<Digest>, now: Option<Digest>) -> Option<(Presence, bool)> {
        Some(match (was, now) {
            (None, Some(_)) => (
                Presence {
                    in_before: false,
                    in_after: true,
                },
                true,
            ),
            (Some(_), None) => (
                Presence {
                    in_before: true,
                    in_after: false,
                },
                true,
            ),
            (Some(was), Some(now)) => (
                Presence {
                    in_before: true,
                    in_after: true,
                },
                was != now,
            ),
            (None, None) => return None,
        })
    }

    /// Whether the change adds it.
    #[must_use]
    pub const fn is_added(self) -> bool {
        !self.in_before && self.in_after
    }

    /// Whether the change removes it.
    #[must_use]
    pub const fn is_removed(self) -> bool {
        self.in_before && !self.in_after
    }
}
