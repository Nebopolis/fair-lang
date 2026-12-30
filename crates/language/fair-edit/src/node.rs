//! The nodes and parts of a design as a caller reads them: a node's key and
//! path, how a person names a node, and each part with its digest.

use std::num::NonZeroU32;

use fair_base::{DesignPath, Digest, FolderPath, Located, NodeKey, PartKey};

use crate::is_part::PartIs;
use crate::label::NodeLabel;
use crate::name::NodeName;
use fair_syntax::PartKind;

/// One part of a design: a keyed node, or a folder's own lines, with what
/// every part has.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Part {
    /// The digest of its own content, the digest a layer records it by.
    pub digest: Digest,
    /// The file it is in. A folder's is its `pub.fair`, which need not exist.
    pub file: DesignPath,
    /// Its own content's size in lines, at least 1.
    pub(crate) lines: NonZeroU32,
    /// A folder or a node.
    pub(crate) is: PartIs,
}

impl Part {
    /// Its key.
    #[must_use]
    pub fn key(&self) -> PartKey {
        self.is.key()
    }

    /// Where it is written: a node's file at its first line, or a folder's
    /// file as a whole.
    #[must_use]
    pub fn at(&self) -> Located {
        self.is.at(&self.file)
    }

    /// Whether this node part's own lines in `file` cover `line`.
    #[must_use]
    pub fn covers_line(&self, file: &DesignPath, line: NonZeroU32) -> bool {
        self.file == *file
            && self.is.line().is_some_and(|from| {
                line.get() >= from.get() && line.get() < from.get().saturating_add(self.lines.get())
            })
    }

    /// The node it is, where it is a keyed node.
    #[must_use]
    pub fn as_node(&self) -> Option<&NodePart> {
        self.is.as_node()
    }

    /// The folder it is, where it is a folder's own lines.
    #[must_use]
    pub fn as_folder(&self) -> Option<&FolderPath> {
        self.is.as_folder()
    }
}

/// Whether a node's head line carries `pub`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ExportMark {
    /// Marked `pub`.
    Exported,
    /// Not marked `pub`.
    Internal,
}

/// A keyed node as a part.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct NodePart {
    /// Its key.
    pub key: NodeKey,
    /// Its kind.
    pub kind: PartKind,
    /// How it is shown.
    pub label: NodeLabel,
    /// The part of the section it sits in, else of its folder.
    pub(crate) group: PartKey,
    /// The node it sits under.
    pub parent: Option<NodeKey>,
    /// Its first line, from 1, which [`Part::at`] places.
    pub(crate) line: NonZeroU32,
    /// It leaves a value or definition of its own as a hole.
    pub(crate) hole: bool,
    /// A rule of the grade `must`.
    pub must: bool,
    /// Whether its line is marked `pub`.
    pub(crate) exported: ExportMark,
    /// Whether it states itself in prose alone.
    pub(crate) in_prose: bool,
}

impl NodePart {
    /// Whether the node is stated in prose.
    #[must_use]
    pub const fn in_prose(&self) -> bool {
        self.in_prose
    }

    /// Whether it leaves a value or definition of its own as a hole.
    #[must_use]
    pub const fn leaves_hole(&self) -> bool {
        self.hole
    }

    /// Whether the node sits directly in `group` (its section or folder).
    #[must_use]
    pub fn in_group(&self, group: &PartKey) -> bool {
        self.group == *group
    }

    /// The node's name: its path where it has one, else its key. Write
    /// [`NodeName::cited`] where a person reads it; [`NodeName`]'s `Display`
    /// is the form the language's reader reads back.
    #[must_use]
    pub fn name(&self) -> NodeName {
        self.label
            .path()
            .map_or_else(|| NodeName::from(self.key), |path| path.clone().into())
    }

    /// Whether it stands at the top of its file: it has no parent and is no section.
    pub(crate) fn top_level(&self) -> bool {
        self.parent.is_none() && !self.kind.is_section()
    }
}
