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
        parts.sort_by(|a, b| a.file.cmp(&b.file));
        let index = (parts.iter().enumerate())
            .map(|(i, part)| (part.key(), i))
            .collect();
        let mut children: BTreeMap<NodeKey, Vec<usize>> = BTreeMap::new();
        for (i, part) in parts.iter().enumerate() {
            if let Some(parent) = part.as_node().and_then(|node| node.parent) {
                children.entry(parent).or_default().push(i);
            }
        }
        for group in children.values_mut() {
            group.sort_by(|&a, &b| {
                let key = |idx: usize| {
                    parts
                        .get(idx)
                        .map(|part| (&part.file, part.as_node().map(|node| node.line)))
                };
                key(a).cmp(&key(b))
            });
        }
        DesignParts {
            parts,
            index,
            children,
        }
    }

    /// Every part.
    #[must_use]
    pub fn all(&self) -> &[Part] {
        &self.parts
    }

    /// The part `key`.
    #[must_use]
    pub fn get(&self, key: &PartKey) -> Option<&Part> {
        self.parts.get(*self.index.get(key)?)
    }

    /// The keyed nodes directly under `key`, in file and line order.
    #[must_use]
    pub(crate) fn children(&self, key: NodeKey) -> Vec<&Part> {
        (self.children.get(&key).into_iter().flatten())
            .filter_map(|&i| self.parts.get(i))
            .collect()
    }

    /// The parts of the file `file`.
    #[must_use]
    pub fn of_file(&self, file: &DesignPath) -> &[Part] {
        let start = self.parts.partition_point(|part| part.file < *file);
        let end = self.parts.partition_point(|part| part.file <= *file);
        self.parts.get(start..end).unwrap_or_default()
    }

    /// The key of the node `name` names, as [`NodeName::pick`] picks it
    /// among the keyed nodes: a key through the index. Provisions and their
    /// provided ops match by full path or key, never by bare short name, so
    /// they do not shadow the interface or op declarations they implement.
    #[must_use]
    pub(crate) fn key(&self, name: &NodeName) -> Option<NodeKey> {
        let keyed = |key: NodeKey| {
            self.index
                .contains_key(&PartKey::Section(key))
                .then_some(key)
        };
        let path_only = name.as_path().is_some();
        let nodes = (self.parts.iter())
            .filter_map(Part::as_node)
            .filter(|node| {
                path_only
                    || !matches!(
                        node.kind,
                        fair_syntax::PartKind::Provision | fair_syntax::PartKind::Provided
                    )
            })
            .filter_map(|node| Some((node.label.path()?, node.key)));
        name.pick(keyed, &nodes)
    }

    /// Every key of this design or of `before`.
    pub(crate) fn keys<'p>(&'p self, before: &'p DesignParts) -> BTreeSet<&'p PartKey> {
        before.index.keys().chain(self.index.keys()).collect()
    }

    /// The node `key`, or the nearest named node it stands under where it is
    /// a node with no name of its own, as a transition or a case is.
    #[must_use]
    pub fn nearest_named(&self, mut key: NodeKey) -> NodeKey {
        while let Some(node) = self.get(&PartKey::Section(key)).and_then(Part::as_node) {
            match node.parent {
                Some(parent) if node.label.path().is_none() => key = parent,
                _ => break,
            }
        }
        key
    }

    /// The part `key` as it stands here and in `before`, if either has it.
    pub(crate) fn change(&self, before: &DesignParts, key: &PartKey) -> Option<Change> {
        let (was, now) = (before.get(key), self.get(key));
        let (presence, content_changed) =
            Presence::of(was.map(|was| was.digest), now.map(|now| now.digest))?;
        let part = now.or(was)?.clone();
        Some(Change {
            part,
            presence,
            content_changed,
        })
    }
}
