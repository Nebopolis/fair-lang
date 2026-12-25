//! How a person or a worker names a node, sealed.

use std::fmt;
use std::num::NonZeroU32;

use fair_base::{Cited, DesignPath, Is, Name, NodeKey, NodePath};

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Leaf, Is)]
#[is(on = NodeName)]
enum Naming {
    /// By its key.
    Key(NodeKey),
    /// By its path from the design folder.
    Path(NodePath),
    /// By its own name, which only one node may end in.
    Last(Name),
    /// By eight letters that spell a key and a name both, which only the
    /// design's parts tell apart: the key where one holds it, else the name.
    KeyOrLast(NodeKey, Name),
}

/// How a person or a worker names a node. Words become one only through
/// the language's one reader, and a caller outside the crate makes one
/// only from a key or a path it holds typed.
#[derive(Clone, Debug, fair_base::Leaf, fair_base::SavedWord, fair_base::TextSchema)]
pub struct NodeName(Naming);

impl NodeName {
    /// How `path`, as a person wrote it, names a node: a path of one step by its own name, or by the key its eight letters spell where one holds it, and a longer path by the path. The one rule of the words that name a node, which `FromStr` reads through.
    #[must_use]
    pub fn written(path: &NodePath) -> NodeName {
        todo!()
    }

    /// How a person reads this name: a key bare, as [`Cited`] writes one, a path, or a name.
    #[must_use]
    pub fn cited(&self) -> Cited {
        todo!()
    }

    /// The path it names, none for a key or a name.
    #[must_use]
    pub(crate) fn as_path(&self) -> Option<&NodePath> {
        todo!()
    }

    /// The node it names: by its key through `keyed`, else among `nodes`,
    /// each given as its path where it has one and what the caller wants
    /// of it, by its path, or by its own name, the node whose path is that
    /// name alone, else the one path that ends in it. None where it names
    /// none or several. The one rule by which a name names a node.
    pub fn pick<'p, T>(
        &self,
        keyed: impl Fn(NodeKey) -> Option<T>,
        nodes: &(impl Iterator<Item = (&'p NodePath, T)> + Clone),
    ) -> Option<T> {
        todo!()
    }
}

/// Words a person or a worker writes for a node, read where they are given, before any design names them: a key behind [`NodeKey::MARK`], a key, a path, or a name.
impl std::str::FromStr for NodeName {
    type Err = fair_base::Unparsed;

    fn from_str(words: &str) -> Result<NodeName, Self::Err> {
        todo!()
    }
}

impl From<NodeKey> for NodeName {
    fn from(key: NodeKey) -> NodeName {
        todo!()
    }
}

impl From<NodePath> for NodeName {
    fn from(path: NodePath) -> NodeName {
        todo!()
    }
}

impl From<NodeName> for Cited {
    fn from(name: NodeName) -> Cited {
        todo!()
    }
}

/// The name as the language's reader reads it back: a key behind its mark,
/// eight letters as written, a path, or a name. Where a person reads it,
/// write [`NodeName::cited`] instead.
impl fair_base::Word for NodeName {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// How a person or a worker names a doubted node: `FILE:LINE` under the design folder,
/// or the path or name of a doubted named node.
#[derive(Clone, PartialEq, Eq, Debug, fair_base::SavedWord, fair_base::TextSchema)]
pub struct DoubtedTarget(pub(crate) DoubtedPick);

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum DoubtedPick {
    /// A file and first line under the design folder.
    At(DesignPath, NonZeroU32),
    /// A node name or path.
    Named(NodeName),
}

impl std::str::FromStr for DoubtedTarget {
    type Err = fair_base::Unparsed;

    fn from_str(words: &str) -> Result<DoubtedTarget, Self::Err> {
        todo!()
    }
}

impl fair_base::Word for DoubtedTarget {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_name_round_trips_and_rejects_invalid_text() {
        todo!()
    }
}
