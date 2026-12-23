//! How a node is shown to a reader, sealed.

use std::fmt;

use fair_base::{Is, NodePath};

#[derive(Clone, PartialEq, Eq, Debug, Is, serde::Serialize, serde::Deserialize)]
#[is(on = NodeLabel)]
#[serde(rename_all = "snake_case")]
enum Label {
    /// A node it and every node above it are named.
    Path(NodePath),
    /// A node it or a node above it has no name.
    Unnamed {
        /// The nearest named node above it, if any.
        anchor: Option<NodePath>,
        /// Its head line as written, which is shown and never read.
        head: Box<str>,
    },
}

/// How a node is shown to a reader: its path, or for a node that has no
/// name, such as a case, the nearest named node above it and its head line.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct NodeLabel(Label);

impl NodeLabel {
    /// A node shown by its path.
    pub(crate) const fn of_path(path: NodePath) -> NodeLabel {
        NodeLabel(Label::Path(path))
    }

    /// A node with no name of its own, under `anchor`, the nearest named
    /// node above it, shown by its head line `head`.
    pub(crate) const fn unnamed(anchor: Option<NodePath>, head: Box<str>) -> NodeLabel {
        NodeLabel(Label::Unnamed { anchor, head })
    }

    /// Its path, where it has one.
    #[must_use]
    pub fn path(&self) -> Option<&NodePath> {
        match &self.0 {
            Label::Path(path) => Some(path),
            Label::Unnamed { .. } => None,
        }
    }
}

impl fmt::Display for NodeLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Label::Path(path) => path.fmt(f),
            Label::Unnamed {
                anchor: Some(anchor),
                head,
            } => write!(f, "{anchor} ‹{head}›"),
            Label::Unnamed { anchor: None, head } => write!(f, "‹{head}›"),
        }
    }
}

// The design's words of a node, as a reader sees it.
fair_base::typed_text!(NodeLabel);
