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
        PartIs(IsPart::Node(Box::new(node)))
    }

    /// The own lines of `folder`.
    pub(crate) const fn folder(folder: FolderPath) -> PartIs {
        PartIs(IsPart::Folder(folder))
    }

    /// The node it is, none for a folder.
    #[must_use]
    pub(crate) fn as_node(&self) -> Option<&NodePart> {
        match &self.0 {
            IsPart::Node(node) => Some(node),
            IsPart::Folder(_) => None,
        }
    }

    /// The folder it is, none for a node.
    #[must_use]
    pub(crate) fn as_folder(&self) -> Option<&FolderPath> {
        match &self.0 {
            IsPart::Folder(folder) => Some(folder),
            IsPart::Node(_) => None,
        }
    }

    /// Its key: a node's section key, or the folder's.
    pub(crate) fn key(&self) -> PartKey {
        match &self.0 {
            IsPart::Folder(folder) => PartKey::Folder(folder.clone()),
            IsPart::Node(node) => PartKey::Section(node.key),
        }
    }

    /// Where it is written in `file`: a node at its first line, or a
    /// folder's file as a whole.
    pub(crate) fn at(&self, file: &DesignPath) -> Located {
        match &self.0 {
            IsPart::Node(node) => Located::at(file.clone(), node.line),
            IsPart::Folder(_) => Located::whole(DesignFile::fair(file.clone())),
        }
    }

    /// A node's first line, none for a folder.
    pub(crate) fn line(&self) -> Option<NonZeroU32> {
        self.as_node().map(|node| node.line)
    }
}

/// A part as a change line names it: a node's kind and label, or a folder.
impl fmt::Display for PartIs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            IsPart::Node(node) => write!(f, "{} {}", node.kind.name(), node.label),
            IsPart::Folder(folder) => write!(f, "folder {}", folder.shown()),
        }
    }
}
