//! Ids: of a source file, and of a value in the arena that owns it.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::{Diagnosed, Leaf};

/// The set of files that numbered a file: std's, or one design's. Std's
/// order first, as its layer lies under a design's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
enum FileSet {
    Std,
    Design,
}

/// One source file, by the set that numbered it and its place in that set.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct FileId {
    set: FileSet,
    index: u32,
}

impl FileId {
    /// The file at `index` of std's files.
    #[must_use]
    pub const fn of_std(index: u32) -> FileId {
        FileId {
            set: FileSet::Std,
            index,
        }
    }

    /// The file at `index` of one design's files.
    #[must_use]
    pub const fn of_design(index: u32) -> FileId {
        FileId {
            set: FileSet::Design,
            index,
        }
    }

    /// Whether std's files numbered it.
    #[must_use]
    pub const fn is_std(self) -> bool {
        matches!(self.set, FileSet::Std)
    }

    /// The file after it in its set.
    #[must_use]
    pub const fn after(self) -> FileId {
        FileId {
            set: self.set,
            index: self.index.saturating_add(1),
        }
    }
}

/// The first index of a noted value: half of the space, which no arena fills.
const NOTED: usize = usize::MAX / 2;

/// The place of one `T` in the [`Arena`] that owns it, or in the
/// [`Noted`](crate::Noted) values beside it. Only those two make one, and an
/// id of another type is another type.
pub struct Id<T> {
    index: usize,
    of: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// The value's place in its arena, in the order of allocation. A table
    /// kept beside an arena is keyed by it.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }

    /// The id of the value noted `nth` beside a table, past every id an
    /// arena gives.
    pub(crate) const fn of_noted(nth: usize) -> Id<T> {
        Id {
            index: NOTED + nth,
            of: PhantomData,
        }
    }

    /// The order it was noted in, where a [`Noted`](crate::Noted) gave it.
    pub(crate) const fn noted(self) -> Option<usize> {
        self.index.checked_sub(NOTED)
    }

    /// Whether a [`Noted`](crate::Noted) gave it, and no arena did.
    #[must_use]
    pub const fn is_noted(self) -> bool {
        self.noted().is_some()
    }
}

// Written out, because a derive would ask each of these of `T`.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Id<T> {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, o: &Id<T>) -> bool {
        self.index == o.index
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, o: &Id<T>) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl<T> Ord for Id<T> {
    fn cmp(&self, o: &Id<T>) -> Ordering {
        self.index.cmp(&o.index)
    }
}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.index)
    }
}

/// Values of one type, each named by the [`Id`] its allocation gave. A value
/// is never moved or removed, so an id reads the value at its place for as
/// long as the arena lives.
#[derive(Clone, Debug, Diagnosed)]
pub struct Arena<T> {
    /// The place of its first value: the count of the arena it goes on from.
    first: usize,
    items: Vec<T>,
}

impl<T> Arena<T> {
    /// An arena that owns nothing yet.
    #[must_use]
    pub const fn new() -> Arena<T> {
        Arena::after(0)
    }

    /// An arena that goes on from another: its first id is the one after
    /// the `first` ids the other gave, so the two share one space of ids
    /// and no value is copied.
    #[must_use]
    pub const fn after(first: usize) -> Arena<T> {
        Arena {
            first,
            items: Vec::new(),
        }
    }

    /// The place the next value takes: the count of the values of this
    /// arena and of the ones it goes on from.
    #[must_use]
    pub const fn next(&self) -> usize {
        self.first.saturating_add(self.items.len())
    }

    /// Whether `id` names a value of this arena, and not one of an arena
    /// it goes on from.
    #[must_use]
    pub const fn holds(&self, id: Id<T>) -> bool {
        self.first <= id.index && id.index < self.next()
    }

    /// Takes `item` and gives the id that reads it.
    ///
    /// # Panics
    /// The arena has filled its half of the id space.
    pub fn alloc(&mut self, item: T) -> Id<T> {
        let Some(index) = self.first.checked_add(self.items.len()) else {
            panic!("arena id space exhausted");
        };
        assert!(index < NOTED, "arena id space exhausted");
        self.items.push(item);
        Id {
            index,
            of: PhantomData,
        }
    }

    /// Drops every value at the place `next` or after it, so the next value
    /// takes the place `next` again.
    pub fn truncate(&mut self, next: usize) {
        self.items.truncate(next.saturating_sub(self.first));
    }

    /// The value `id` names.
    ///
    /// # Panics
    /// `id` names no value of this arena: see [`Arena::holds`].
    #[must_use]
    pub fn get(&self, id: Id<T>) -> &T {
        &self.items[id.index.wrapping_sub(self.first)]
    }

    /// The value `id` names, to change it in place. Its id stays.
    ///
    /// # Panics
    /// `id` names no value of this arena: see [`Arena::holds`].
    pub fn get_mut(&mut self, id: Id<T>) -> &mut T {
        &mut self.items[id.index.wrapping_sub(self.first)]
    }

    /// The id of every value of this arena, in the order of allocation.
    pub fn ids(&self) -> impl Iterator<Item = Id<T>> + use<T> {
        self.ids_from(self.first)
    }

    /// The id of every value of this arena at the place `from` or after
    /// it, in the order of allocation.
    pub fn ids_from(&self, from: usize) -> impl Iterator<Item = Id<T>> + use<T> {
        (self.first.max(from)..self.next()).map(|index| Id {
            index,
            of: PhantomData,
        })
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Arena<T> {
        Arena::new()
    }
}
