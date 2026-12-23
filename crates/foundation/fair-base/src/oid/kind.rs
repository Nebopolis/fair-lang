//! The kind of a git object, sealed: a reader of objects states its own
//! facts of each kind as a row on [`object_kind`]'s types.

use std::fmt;

use crate::Is;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Is)]
#[is(on = ObjectKind, has)]
pub(crate) enum GitObject {
    /// A commit.
    #[is(built = "pub(crate)")]
    Commit,
    /// A tree.
    #[is(built = "pub(crate)")]
    Tree,
    /// A blob.
    #[is(built = "pub(crate)")]
    Blob,
}

/// The kind of a git object, as a value a reader of objects compares.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Hash)]
pub struct ObjectKind(pub(crate) GitObject);

/// The kind as git names it.
impl fmt::Display for ObjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            GitObject::Commit => "commit",
            GitObject::Tree => "tree",
            GitObject::Blob => "blob",
        })
    }
}
