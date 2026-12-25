//! A design's parts with the index of each by its key: what the facade
//! answers keys, names, parts and changed contents from.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignPath, NodeKey, PartKey};

use crate::changes::Change;
use crate::name::NodeName;
use crate::node::Part;
use crate::presence::Presence;

/// A design's parts in file order, with each one's place by its key.
#[derive(Debug, Default)]
pub struct DesignParts {
    parts: Vec<Part>,
    index: BTreeMap<PartKey, usize>,
    children: BTreeMap<NodeKey, Vec<usize>>,
}

impl DesignParts {
    /// `parts`, put in file order, those of one file in the order given.
    pub(crate) fn new(mut parts: Vec<Part>) -> DesignParts {
        todo!()
    }

    /// Every part.
    #[must_use]
    pub fn all(&self) -> &[Part] {
        todo!()
    }

    /// The part `key`.
    #[must_use]
    pub fn get(&self, key: &PartKey) -> Option<&Part> {
        todo!()
    }

    /// The keyed nodes directly under `key`, in file and line order.
    #[must_use]
    pub(crate) fn children(&self, key: NodeKey) -> Vec<&Part> {
        todo!()
    }

    /// The parts of the file `file`.
    #[must_use]
    pub fn of_file(&self, file: &DesignPath) -> &[Part] {
        todo!()
    }

    /// The key of the node `name` names, as [`NodeName::pick`] picks it
    /// among the keyed nodes: a key through the index. Provisions and their
    /// provided ops match by full path or key, never by bare short name, so
    /// they do not shadow the interface or op declarations they implement.
    #[must_use]
    pub(crate) fn key(&self, name: &NodeName) -> Option<NodeKey> {
        todo!()
    }

    /// Every key of this design or of `before`.
    pub(crate) fn keys<'p>(&'p self, before: &'p DesignParts) -> BTreeSet<&'p PartKey> {
        todo!()
    }

    /// The node `key`, or the nearest named node it stands under where it is
    /// a node with no name of its own, as a transition or a case is.
    #[must_use]
    pub fn nearest_named(&self, mut key: NodeKey) -> NodeKey {
        todo!()
    }

    /// The part `key` as it stands here and in `before`, if either has it.
    pub(crate) fn change(&self, before: &DesignParts, key: &PartKey) -> Option<Change> {
        todo!()
    }
}
