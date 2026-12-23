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
        let head = path.head();
        let at = head.at();
        let tail = path
            .members()
            .map(|member| (member.at().slot, member.name().clone()))
            .collect();
        PathAt {
            file: at.file,
            head: (at.slot, head.name().clone()),
            tail,
        }
    }

    /// The path the names `steps` spell, each with its node. A path read
    /// from a file names one at least.
    #[must_use]
    pub fn steps(steps: Steps<'_>) -> PathAt {
        let (file, (head_at, head_name), tail) = steps.into_parts();
        PathAt {
            file,
            head: (head_at.slot, head_name.clone()),
            tail: tail
                .into_iter()
                .map(|(at, name)| (at.slot, name.clone()))
                .collect(),
        }
    }

    /// The path of the one name `name`.
    #[must_use]
    pub fn named(name: Node<'_, Name>) -> PathAt {
        let at = name.at();
        PathAt {
            file: at.file,
            head: (at.slot, name.name().clone()),
            tail: Vec::new(),
        }
    }

    /// The path before its last name, and its last name with its node,
    /// where it has more than one name.
    #[must_use]
    pub fn split_last(&self) -> Option<(PathAt, (Slot, &Name))> {
        let ((slot, name), above) = self.tail.split_last()?;
        let above = PathAt {
            file: self.file,
            head: self.head.clone(),
            tail: above.to_vec(),
        };
        Some((above, (*slot, name)))
    }

    /// The file it is written in.
    #[must_use]
    pub const fn file(&self) -> FileId {
        self.file
    }

    /// Its first name, which a scope resolves, with its node.
    #[must_use]
    pub const fn head(&self) -> (Slot, &Name) {
        (self.head.0, &self.head.1)
    }

    /// Its first name's node, in its file.
    #[must_use]
    pub(crate) const fn head_at(&self) -> NodeRef {
        NodeId {
            file: self.file,
            slot: self.head.0,
        }
    }

    /// Each name after the head, with its node.
    #[must_use]
    pub fn members(&self) -> &[(Slot, Name)] {
        &self.tail
    }

    /// The node of each of its names, the head first.
    pub fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        std::iter::once(self.head.0).chain(self.tail.iter().map(|(slot, _)| *slot))
    }

    /// Each of its names, the head first.
    pub fn names(&self) -> impl Iterator<Item = &Name> + '_ {
        std::iter::once(&self.head.1).chain(self.tail.iter().map(|(_, name)| name))
    }

    /// Each of its names with its node, the head first.
    pub fn each(&self) -> impl Iterator<Item = (Slot, &Name)> + '_ {
        std::iter::once((self.head.0, &self.head.1))
            .chain(self.tail.iter().map(|(slot, name)| (*slot, name)))
    }

    /// The node of its last name, which says what the whole path names.
    #[must_use]
    pub fn last(&self) -> Slot {
        self.tail.last().map_or(self.head.0, |(slot, _)| *slot)
    }

    /// Its last name's node, in its file.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        NodeId {
            file: self.file,
            slot: self.last(),
        }
    }

    /// Its one name with its node, where it is one name.
    #[must_use]
    pub const fn alone(&self) -> Option<(Slot, &Name)> {
        if self.tail.is_empty() {
            Some((self.head.0, &self.head.1))
        } else {
            None
        }
    }
}

/// The path as a design file writes it.
impl fmt::Display for PathAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<Name> = self.names().cloned().collect();
        SpelledPath(&names).fmt(f)
    }
}
