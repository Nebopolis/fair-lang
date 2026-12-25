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
        todo!()
    }

    /// The file at `index` of one design's files.
    #[must_use]
    pub const fn of_design(index: u32) -> FileId {
        todo!()
    }

    /// Whether std's files numbered it.
    #[must_use]
    pub const fn is_std(self) -> bool {
        todo!()
    }

    /// The file after it in its set.
    #[must_use]
    pub const fn after(self) -> FileId {
        todo!()
    }
}

/// The place of one `T` in the [`Arena`] that owns it. Only
/// [`Arena::alloc`] makes one, and an id of another type is another type.
pub struct Id<T> {
    index: usize,
    of: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// The value's place in its arena, in the order of allocation. A table
    /// kept beside an arena is keyed by it.
    #[must_use]
    pub const fn index(self) -> usize {
        todo!()
    }
}

// Written out, because a derive would ask each of these of `T`.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Id<T> {
        todo!()
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, o: &Id<T>) -> bool {
        todo!()
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, o: &Id<T>) -> Option<Ordering> {
        todo!()
    }
}

impl<T> Ord for Id<T> {
    fn cmp(&self, o: &Id<T>) -> Ordering {
        todo!()
    }
}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        todo!()
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }

    /// An arena that goes on from another: its first id is the one after
    /// the `first` ids the other gave, so the two share one space of ids
    /// and no value is copied.
    #[must_use]
    pub const fn after(first: usize) -> Arena<T> {
        todo!()
    }

    /// The place the next value takes: the count of the values of this
    /// arena and of the ones it goes on from.
    #[must_use]
    pub const fn next(&self) -> usize {
        todo!()
    }

    /// Whether `id` names a value of this arena, and not one of an arena
    /// it goes on from.
    #[must_use]
    pub const fn holds(&self, id: Id<T>) -> bool {
        todo!()
    }

    /// Takes `item` and gives the id that reads it.
    ///
    /// # Panics
    /// The arena id space has reached `usize::MAX`.
    pub fn alloc(&mut self, item: T) -> Id<T> {
        todo!()
    }

    /// Drops every value at the place `next` or after it, so the next value
    /// takes the place `next` again.
    pub fn truncate(&mut self, next: usize) {
        todo!()
    }

    /// The value `id` names.
    ///
    /// # Panics
    /// `id` names no value of this arena: see [`Arena::holds`].
    #[must_use]
    pub fn get(&self, id: Id<T>) -> &T {
        todo!()
    }

    /// The value `id` names, to change it in place. Its id stays.
    ///
    /// # Panics
    /// `id` names no value of this arena: see [`Arena::holds`].
    pub fn get_mut(&mut self, id: Id<T>) -> &mut T {
        todo!()
    }

    /// The id of every value of this arena, in the order of allocation.
    pub fn ids(&self) -> impl Iterator<Item = Id<T>> + use<T> {
        todo!()
    }

    /// The id of every value of this arena at the place `from` or after
    /// it, in the order of allocation.
    pub fn ids_from(&self, from: usize) -> impl Iterator<Item = Id<T>> + use<T> {
        todo!()
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Arena<T> {
        todo!()
    }
}
