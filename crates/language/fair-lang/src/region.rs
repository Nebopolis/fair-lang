//! What a read of the design tool is asked over, sealed.

use fair_base::{FolderPath, NodeKey};

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Leaf)]
pub(crate) enum Regions {
    /// A folder of the design.
    Folder(FolderPath),
    /// A node of the design.
    Node(NodeKey),
}

/// What a read of the design tool is asked over: a folder, or a node with
/// the nodes under it. [`Design::region`](crate::Design::region) reads it
/// once from the words that name it.
#[derive(Clone, Debug, fair_base::Leaf)]
pub struct Region(pub(crate) Regions);

impl Region {
    /// Whether it is the whole design: the top folder, which a dot names.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        match &self.0 {
            Regions::Folder(folder) => folder.names().is_empty(),
            Regions::Node(_) => false,
        }
    }
}
