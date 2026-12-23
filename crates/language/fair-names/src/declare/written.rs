//! The paths one type is written with, sealed.

use super::TypePath;

/// The paths one type is written with.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum TypePaths {
    /// The type is this one path, with or without type arguments.
    One(TypePath),
    /// The type is no one path: these are the paths under its `?`, `∪`
    /// and `where`.
    Many(Vec<TypePath>),
}

impl TypePaths {
    /// The paths of a type that is the one path `one`, or else of a type
    /// written with each of `paths`.
    pub(crate) fn of(one: Option<TypePath>, paths: Vec<TypePath>) -> TypePaths {
        one.map_or(TypePaths::Many(paths), TypePaths::One)
    }

    /// The one path, none where it writes several.
    pub(crate) const fn one(&self) -> Option<&TypePath> {
        match self {
            TypePaths::One(one) => Some(one),
            TypePaths::Many(_) => None,
        }
    }

    /// Each path the type is written with, outside its type arguments.
    pub(crate) fn each(&self) -> &[TypePath] {
        match self {
            TypePaths::One(one) => std::slice::from_ref(one),
            TypePaths::Many(many) => many,
        }
    }
}
