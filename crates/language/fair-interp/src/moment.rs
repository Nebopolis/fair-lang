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
    /// After the step.
    After,
}

impl Moment {
    /// The moment at `at` among a step's moments, which `calls` calls part:
    /// before it at the first, after it from the last on.
    #[must_use]
    pub(crate) fn at(at: usize, calls: usize) -> Moment {
        if at == 0 {
            Moment::Before
        } else if at >= calls {
            Moment::After
        } else {
            Moment::Between(u16::try_from(at).unwrap_or(u16::MAX))
        }
    }

    /// Whether it is before the step, decided for each.
    #[must_use]
    pub(crate) const fn is_before(self) -> bool {
        match self {
            Moment::Before => true,
            Moment::Between(_) | Moment::After => false,
        }
    }

    /// The calls it follows, none before or after the step.
    #[must_use]
    pub(crate) const fn between(self) -> Option<u16> {
        match self {
            Moment::Between(calls) => Some(calls),
            Moment::Before | Moment::After => None,
        }
    }

    /// Its index among a step's moments, which `calls` calls part.
    #[must_use]
    pub(crate) fn index(self, calls: usize) -> usize {
        match self {
            Moment::Before => 0,
            Moment::Between(at) => usize::from(at),
            Moment::After => calls,
        }
    }
}

/// The mark a place read at it takes after its name: none before the
/// step, a prime after it, and the calls it follows between them.
impl std::fmt::Display for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Moment::Before => Ok(()),
            Moment::Between(calls) => write!(f, " after call {calls}"),
            Moment::After => f.write_str("'"),
        }
    }
}
