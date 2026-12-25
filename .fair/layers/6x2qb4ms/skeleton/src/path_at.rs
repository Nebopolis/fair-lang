//! A path a line names, as sema keeps it past the walk that read it: each
//! name written with its node, in the file it is written in.

use std::fmt;

use fair_base::Name;
use fair_lang_base::{Diagnosed, FileId};
use fair_syntax::{InStore, Node, NodeId, NodeRef, Path, Slot, SpelledPath, Steps};

/// A path written: its file, and each of its names with its node, the
/// head first. It is never empty.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct PathAt {
    file: FileId,
    head: (Slot, Name),
    tail: Vec<(Slot, Name)>,
}

impl PathAt {
    /// The path `path` as written.
    #[must_use]
    pub fn of(path: InStore<'_, Path>) -> PathAt {
        todo!()
    }

    /// The path the names `steps` spell, each with its node. A path read
    /// from a file names one at least.
    #[must_use]
    pub fn steps(steps: Steps<'_>) -> PathAt {
        todo!()
    }

    /// The path of the one name `name`.
    #[must_use]
    pub fn named(name: Node<'_, Name>) -> PathAt {
        todo!()
    }

    /// The path before its last name, and its last name with its node,
    /// where it has more than one name.
    #[must_use]
    pub fn split_last(&self) -> Option<(PathAt, (Slot, &Name))> {
        todo!()
    }

    /// The file it is written in.
    #[must_use]
    pub const fn file(&self) -> FileId {
        todo!()
    }

    /// Its first name, which a scope resolves, with its node.
    #[must_use]
    pub const fn head(&self) -> (Slot, &Name) {
        todo!()
    }

    /// Its first name's node, in its file.
    #[must_use]
    pub(crate) const fn head_at(&self) -> NodeRef {
        todo!()
    }

    /// Each name after the head, with its node.
    #[must_use]
    pub fn members(&self) -> &[(Slot, Name)] {
        todo!()
    }

    /// The node of each of its names, the head first.
    pub fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        todo!()
    }

    /// Each of its names, the head first.
    pub fn names(&self) -> impl Iterator<Item = &Name> + '_ {
        todo!()
    }

    /// Each of its names with its node, the head first.
    pub fn each(&self) -> impl Iterator<Item = (Slot, &Name)> + '_ {
        todo!()
    }

    /// The node of its last name, which says what the whole path names.
    #[must_use]
    pub fn last(&self) -> Slot {
        todo!()
    }

    /// Its last name's node, in its file.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        todo!()
    }

    /// Its one name with its node, where it is one name.
    #[must_use]
    pub const fn alone(&self) -> Option<(Slot, &Name)> {
        todo!()
    }
}

/// The path as a design file writes it.
impl fmt::Display for PathAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
