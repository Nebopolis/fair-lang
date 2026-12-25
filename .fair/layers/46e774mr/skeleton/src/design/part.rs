//! A part of a design that work is keyed by.

use std::fmt;
use std::str::FromStr;

use crate::{FolderPath, Leaf, NodeKey, RepoDir, Unparsed};

/// A part of a design that work is keyed by: a keyed section node, or a
/// folder's own lines. A page's scope is a set of them. It is saved as its
/// word, the node's key or the folder's directory, `design/jobs/`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub enum PartKey {
    /// A section node, by its key.
    Section(NodeKey),
    /// A folder's own lines, by its folder path.
    Folder(FolderPath),
}

impl PartKey {
    /// The section node's key, none for a folder's own lines.
    #[must_use]
    pub const fn node(&self) -> Option<NodeKey> {
        todo!()
    }

    /// Whether it is a folder's own lines.
    #[must_use]
    pub const fn is_folder(&self) -> bool {
        todo!()
    }

    /// Whether it is the section `node`'s part.
    #[must_use]
    pub fn in_section(&self, node: NodeKey) -> bool {
        todo!()
    }
}

/// Its saved word: a node's key, or a folder's repository directory (the design's own, or that of its folder `jobs`).
impl crate::Word for PartKey {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// The part `text` spells: a node key, or a design folder's repository directory.
impl FromStr for PartKey {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<PartKey, Unparsed> {
        todo!()
    }
}

/// Saved and sent as its word.
impl serde::Serialize for PartKey {
    fn serialize<S: serde::Serializer>(&self, into: S) -> Result<S::Ok, S::Error> {
        todo!()
    }
}

/// Read from its word by its `FromStr`.
impl<'de> serde::Deserialize<'de> for PartKey {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<PartKey, D::Error> {
        todo!()
    }
}

/// A person reads a section's part by its key, and a folder's by the folder.
impl fmt::Display for PartKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The sections of one outline that state some of the parts asked, which a layer that keeps an outline gives the design tool.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outlined {
    /// The file the outline is of.
    pub of: crate::RepoPath,
    /// The sections, as the land writes them.
    pub sections: String,
    /// The parts asked that the sections state.
    pub states: std::collections::BTreeSet<PartKey>,
}
