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
        match self {
            PartKey::Section(key) => Some(*key),
            PartKey::Folder(_) => None,
        }
    }

    /// Whether it is a folder's own lines.
    #[must_use]
    pub const fn is_folder(&self) -> bool {
        matches!(self, PartKey::Folder(_))
    }

    /// Whether it is the section `node`'s part.
    #[must_use]
    pub fn in_section(&self, node: NodeKey) -> bool {
        matches!(self, PartKey::Section(key) if *key == node)
    }
}

/// Its saved word: a node's key, or a folder's repository directory (the design's own, or that of its folder `jobs`).
impl crate::Word for PartKey {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match self {
            PartKey::Section(key) => fmt::Display::fmt(&crate::Word::word(key), f),
            PartKey::Folder(folder) => {
                fmt::Display::fmt(&crate::Word::word(&RepoDir::from(folder)), f)
            }
        })
    }
}

/// The part `text` spells: a node key, or a design folder's repository directory.
impl FromStr for PartKey {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<PartKey, Unparsed> {
        if let Ok(key) = text.parse::<NodeKey>() {
            return Ok(PartKey::Section(key));
        }
        text.parse::<RepoDir>()
            .ok()
            .and_then(|dir| FolderPath::in_repo(&dir))
            .map(PartKey::Folder)
            .ok_or_else(|| Unparsed::new("part's key", text))
    }
}

/// Saved and sent as its word.
impl serde::Serialize for PartKey {
    fn serialize<S: serde::Serializer>(&self, into: S) -> Result<S::Ok, S::Error> {
        crate::__derived::write_word(self, into)
    }
}

/// Read from its word by its `FromStr`.
impl<'de> serde::Deserialize<'de> for PartKey {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<PartKey, D::Error> {
        crate::__derived::read_word(from)
    }
}

/// A person reads a section's part by its key, and a folder's by the folder.
impl fmt::Display for PartKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartKey::Section(key) => write!(f, "part {key}"),
            PartKey::Folder(folder) => write!(f, "folder `{}`", folder.shown()),
        }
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
