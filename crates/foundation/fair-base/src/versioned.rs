//! A value kept in parts, each behind its own `Arc` with the version of its
//! last move, counted by one clock: a copy of the whole shares every part, a
//! part's one mutable accessor counts the move, and a save writes only the
//! parts whose version moved since it last wrote them.

use std::ops::Deref;
use std::sync::Arc;

/// A count of moves of one value kept in parts: each part holds the version of its last move, and the value is at the latest of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartVersion(u64);

/// The one count of moves of a value kept in parts, which only a part's moves move.
#[derive(Clone, Debug, Default)]
pub struct Clock(PartVersion);

impl Clock {
    /// The version now.
    #[must_use]
    pub fn now(&self) -> PartVersion {
        self.0
    }

    /// One more move.
    pub(crate) fn tick(&mut self) -> PartVersion {
        self.0 = PartVersion(self.0.0.wrapping_add(1));
        self.0
    }
}

/// One part: its value, shared by every copy of the whole, and the version of its last move, which only its mutable accessor moves.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Versioned<T> {
    at: PartVersion,
    value: Arc<T>,
}

impl<T> Clone for Versioned<T> {
    fn clone(&self) -> Versioned<T> {
        Versioned {
            at: self.at,
            value: Arc::clone(&self.value),
        }
    }
}

impl<T> Versioned<T> {
    /// `value` as a new part, made by a move of `clock`.
    pub fn new(value: T, clock: &mut Clock) -> Versioned<T> {
        Versioned {
            at: clock.tick(),
            value: Arc::new(value),
        }
    }

    /// `value` as a save held it, at the first version.
    pub fn restored(value: T) -> Versioned<T> {
        Versioned {
            at: PartVersion::default(),
            value: Arc::new(value),
        }
    }

    /// The version of its last move.
    #[must_use]
    pub fn at(&self) -> PartVersion {
        self.at
    }

    /// Moves the value to `value`, counted by `clock`, unless it holds it already.
    pub fn set(&mut self, value: T, clock: &mut Clock)
    where
        T: PartialEq,
    {
        if *self.value != value {
            self.at = clock.tick();
            if let Some(slot) = Arc::get_mut(&mut self.value) {
                *slot = value;
            } else {
                self.value = Arc::new(value);
            }
        }
    }
}

impl<T: Clone> Versioned<T> {
    /// The value to move, the move counted by `clock`; a copy that shares it keeps the value it had.
    pub fn edit<'p>(&'p mut self, clock: &mut Clock) -> &'p mut T {
        self.at = clock.tick();
        Arc::make_mut(&mut self.value)
    }
}

impl<T> Deref for Versioned<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}
