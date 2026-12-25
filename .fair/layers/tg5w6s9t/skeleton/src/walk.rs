//! A design read from its entrypoints down, one layer at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::NodeKey;
use fair_edit::NodePart;
use fair_syntax::{PartKind, SaysBy};

use crate::region::Regions;
use crate::{Design, NodeAt, Region};

/// What a design says without computing or showing it, so that a reader has to
/// trust it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Trust {
    /// A rule by assumption.
    Assumed,
    /// A function, an op or a const whose value the design bounds or only
    /// names.
    Stated,
    /// An op each provider of its interface gives.
    Provided,
    /// A value the design leaves open.
    Open,
}

impl fmt::Display for Trust {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A node with its first line, and why it is to be trusted where it is.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Headed {
    at: NodeAt,
    head: String,
    trust: Option<Trust>,
}

impl fmt::Display for Headed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// One step of a walk through a design.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Walk(Walked);

#[derive(Clone, PartialEq, Eq, Debug)]
enum Walked {
    Layers(Layers),
    Layer(Box<Layer>),
}

/// The nodes of a folder or a section by how far they are from an entrypoint.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Layers {
    /// The entrypoints first: each node, with how many rules hold it.
    layers: Vec<Vec<(Headed, usize)>>,
    /// The rules in it that hold none of these.
    rules: Vec<Headed>,
}

/// What nodes read of one another, each way.
#[derive(Default)]
struct Reads {
    down: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    up: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
}

impl Reads {
    fn add(&mut self, reader: NodeKey, read: NodeKey) {
        todo!()
    }

    /// The nodes that reach `from`, or a node that reaches it, and that no
    /// others reach: one node, or several that read one another.
    fn above(&self, from: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }
}

/// The nodes `from`, and each one there is a way to from them.
fn reached(
    ways: &BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    from: impl IntoIterator<Item = NodeKey>,
) -> BTreeSet<NodeKey> {
    todo!()
}

/// One node, and what a reader opens from it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Layer {
    at: NodeAt,
    /// Its lines, without the ops under it.
    text: String,
    /// The rules on it that stand elsewhere.
    held: Vec<Headed>,
    /// What it reads that a reader trusts.
    trusts: Vec<Headed>,
    /// What those it reads trust in turn.
    below: Vec<Headed>,
    /// The machines and effects that read it.
    movers: Vec<Headed>,
    /// What it reads that says more.
    opens: Vec<Headed>,
}

impl Design {
    /// One step of a walk: the layers of a folder with those in it, or of the
    /// whole design where no region is given, or one node with what to open
    /// from it.
    #[must_use]
    pub fn walk_from(&self, region: Option<&Region>) -> Walk {
        todo!()
    }

    /// The node `key` with the nodes a reader reads with it: all under it, but
    /// for a type its own lines alone, since each op of it is opened by itself.
    fn read_with(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// What a reader of `key` opens from it.
    fn read_from(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    fn layer(&self, key: NodeKey) -> Layer {
        todo!()
    }

    /// The layers of the nodes `within` takes, of those that stand under no
    /// node but a section.
    fn layers(&self, within: impl Fn(&NodePart) -> bool) -> Layers {
        todo!()
    }

    fn headed(&self, nodes: impl IntoIterator<Item = NodeKey>) -> Vec<Headed> {
        todo!()
    }

    fn is_kind(&self, key: NodeKey, is: impl Fn(PartKind) -> bool) -> bool {
        todo!()
    }

    /// The node a reader opens to read `key`: itself, or what a case or a
    /// transition is of.
    fn opened(&self, key: NodeKey) -> NodeKey {
        todo!()
    }

    /// The node of a file or a section that `key` is or stands under.
    fn top_of(&self, key: NodeKey) -> NodeKey {
        todo!()
    }

    fn trust(&self, key: NodeKey) -> Option<Trust> {
        todo!()
    }
}

fn listed(f: &mut fmt::Formatter<'_>, what: &str, nodes: &[Headed]) -> fmt::Result {
    todo!()
}

impl fmt::Display for Walk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
