//! When in a step a place is read: before it, after some of its calls, or
//! after it.

use fair_lang_base::Diagnosed;

/// When in a step a place is read: before it, after some of its calls,
/// or after it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) enum Moment {
    /// Before the step: what a state-free goal reads.
    Before,
    /// After this many of the step's calls, counted at any depth, and
    /// before the next.
    Between(u16),
    /// After this one, from 0, of the calls the session made in turn: those of
    /// the `do` list of a call that a rule names.
    Turn(u32),
    /// After the step.
    After,
}

impl Moment {
    /// The moment at `at` among a step's moments, which `calls` calls part:
    /// before it at the first, after it from the last on.
    #[must_use]
    pub(crate) fn at(at: usize, calls: usize) -> Moment {
        todo!()
    }

    /// Whether it is before the step, decided for each.
    #[must_use]
    pub(crate) const fn is_before(self) -> bool {
        todo!()
    }

    /// Its index among a step's moments, which `calls` calls part: none after
    /// a call of the `do` list of one a rule names.
    #[must_use]
    pub(crate) fn index(self, calls: usize) -> Option<usize> {
        todo!()
    }
}

/// The mark a place read at it takes after its name: none before the
/// step, a prime after it, and the calls it follows between them.
impl std::fmt::Display for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}
