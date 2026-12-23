//! Whether names of events stand where a body is read, sealed.

/// Whether what is being read stands where an event of a machine does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Events {
    /// It does not.
    No,
    /// After `on`, where nothing but an event or an op stands.
    On,
    /// In a rule's `when`, where a condition stands too.
    When,
}

impl Events {
    /// Whether a written event name stands, decided for each.
    pub(crate) const fn named(self) -> bool {
        match self {
            Events::On | Events::When => true,
            Events::No => false,
        }
    }

    /// Whether names resolve as a `when`'s, decided for each.
    pub(crate) const fn is_when(self) -> bool {
        match self {
            Events::When => true,
            Events::On | Events::No => false,
        }
    }
}
