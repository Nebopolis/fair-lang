//! Table and fixed/carried id parts, and the map that carries a versioned
//! language form to another version of its type. The derive `MapParts` writes
//! the map from the fields, each field through its own type's impl. The impls
//! here are for [`Id`]; the containers and leaves fields are built of take
//! every walk in `walk`, from one list.

use std::convert::Infallible;

use fair_base::{Leaf, Name, Parts, Text};

use crate::Id;

/// A table whose rows a value names by id: what such an id is to the walk
/// and the map of the value that holds it.
pub trait Table: Sized {
    /// [`Fixed`] where a row is the same in every version of a value, or
    /// [`Carried`] where a mapper carries it to the other version.
    type Ids;
}

/// The ids of a table whose rows are the same in every version of a value
/// that names them: no part of it, and kept as they are by every map.
pub enum Fixed {}

/// The ids of a table that a mapper carries from one version of a value
/// to another: each is a part of its own kind.
pub enum Carried {}

impl<P, T: Table<Ids = Fixed>> Parts<P> for Id<T> {
    fn parts(&self, _: &mut dyn FnMut(P)) {}
}

/// A mapper that carries a value of a type parameter itself, held bare
/// where its type's version is `V`, to one where it is `W`.
pub trait MapVar<V, W> {
    /// What a value that has none in the other version gives.
    type Err;

    /// What stands for `var` in the other version.
    ///
    /// # Errors
    /// `var` has no value in the other version.
    fn var(&mut self, var: &V) -> Result<W, Self::Err>;
}

/// A value that the mapper `M` carries to the version of its type at `W`,
/// stopping at the first error of a table it reaches. `E` takes the error
/// of each such table, so a value that reaches no table that fails maps
/// with `E = Infallible` and cannot fail.
pub trait MapParts<W, M: ?Sized, E> {
    /// The value's type at `W`.
    type Out;

    /// The value with each part carried by `by`.
    ///
    /// # Errors
    /// The first part that does not carry over.
    fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E>;
}

/// A value whose parts the mapper `M` carries with no table that fails.
pub trait MapAll<W, M: ?Sized>: MapParts<W, M, Infallible> {
    /// The value with each part carried by `by`.
    fn map_parts(&self, by: &mut M) -> Self::Out {
        match self.try_map_parts(by) {
            Ok(out) => out,
            Err(never) => match never {},
        }
    }
}

impl<W, M: ?Sized, T: MapParts<W, M, Infallible> + ?Sized> MapAll<W, M> for T {}

impl<W, M: ?Sized, E, T: Table<Ids = Fixed>> MapParts<W, M, E> for Id<T> {
    type Out = Id<T>;

    fn try_map_parts(&self, _: &mut M) -> Result<Self::Out, E> {
        Ok(*self)
    }
}

/// An id of a table whose rows are the same in every version holds no part.
impl<T: Table<Ids = Fixed>> Text for Id<T> {}
impl<T: Table<Ids = Fixed>> Leaf for Id<T> {}

/// A name written, as a syntax node of its own, is the same in every version.
impl Table for Name {
    type Ids = Fixed;
}
