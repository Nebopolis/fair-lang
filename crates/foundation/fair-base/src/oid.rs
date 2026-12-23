//! Git's object ids as values: one type per object kind, so a commit cannot
//! stand where a tree belongs, held as the id's bytes, and read, shown and
//! saved as their hex digits. The ids themselves are named at the crate's
//! root; this module names the kinds.

pub(crate) mod id;
mod kind;

pub use kind::{ObjectKind, object_kind};

use id::IdKind;

/// A commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Commit {}

/// A tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tree {}

/// A blob.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Blob {}

/// An object of any kind, as a ref that holds it from gc names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Object {}

impl IdKind for Commit {
    const KIND: Option<ObjectKind> = Some(ObjectKind::COMMIT);
}

impl IdKind for Tree {
    const KIND: Option<ObjectKind> = Some(ObjectKind::TREE);
}

impl IdKind for Blob {
    const KIND: Option<ObjectKind> = Some(ObjectKind::BLOB);
}

impl IdKind for Object {
    const KIND: Option<ObjectKind> = None;
}

/// The bytes of a SHA-1 digest, the one object hash a repository this tool reads uses.
pub const DIGEST: usize = 20;
