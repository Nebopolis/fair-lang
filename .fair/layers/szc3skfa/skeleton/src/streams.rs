//! Whether an op carries one value or a stream of them, sealed.

use fair_lang_base::Diagnosed;

/// Whether an op carries one value or a stream of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum Flow {
    /// One value.
    One,
    /// `stream`: values one after another.
    Stream,
}

impl Flow {
    /// A stream where `streams` says so, else one value.
    #[must_use]
    pub(crate) const fn of(streams: bool) -> Flow {
        todo!()
    }

    /// Whether it streams, decided for each.
    #[must_use]
    pub(crate) const fn streams(self) -> bool {
        todo!()
    }
}
