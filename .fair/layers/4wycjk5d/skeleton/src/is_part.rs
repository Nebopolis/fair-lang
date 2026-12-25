//! What a part is, sealed: a keyed node, or a folder's own lines.

use std::fmt;
use std::num::NonZeroU32;

use fair_base::{DesignFile, DesignPath, FolderPath, Is, Located, PartKey};

use crate::node::NodePart;

#[derive(Clone, PartialEq, Eq, Debug, Is)]
#[is(on = PartIs)]
enum IsPart {
    /// A folder's own lines.
    Folder(FolderPath),
    /// A keyed node.
    Node(Box<NodePart>),
}

/// What a part is: a keyed node, or a folder's own lines.
#[derive(Clone, Debug)]
pub(crate) struct PartIs(IsPart);

impl PartIs {
    /// The keyed node `node`.
    pub(crate) fn node(node: NodePart) -> PartIs {
        todo!()
    }

    /// The own lines of `folder`.
    pub(crate) const fn folder(folder: FolderPath) -> PartIs {
        todo!()
    }

    /// The node it is, none for a folder.
    #[must_use]
    pub(crate) fn as_node(&self) -> Option<&NodePart> {
        todo!()
    }

    /// The folder it is, none for a node.
    #[must_use]
    pub(crate) fn as_folder(&self) -> Option<&FolderPath> {
        todo!()
    }

    /// Its key: a node's section key, or the folder's.
    pub(crate) fn key(&self) -> PartKey {
        todo!()
    }

    /// Where it is written in `file`: a node at its first line, or a
    /// folder's file as a whole.
    pub(crate) fn at(&self, file: &DesignPath) -> Located {
        todo!()
    }

    /// A node's first line, none for a folder.
    pub(crate) fn line(&self) -> Option<NonZeroU32> {
        todo!()
    }
}

/// A part as a change line names it: a node's kind and label, or a folder.
impl fmt::Display for PartIs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
