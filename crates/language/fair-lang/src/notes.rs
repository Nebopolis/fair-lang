//! What a caller adds to a view of a design from what it knows beside it,
//! such as the rows that tie a node to code, and the sections a view of a
//! covering deliverable gives.

use std::collections::BTreeMap;

use fair_base::{CitedText, NodeKey, PartKey};

use crate::{FindingCites, NodeName};

/// What a caller adds to a view or a check of a design: lines under each node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    /// The lines shown under each node, such as the rows that tie it and
    /// what their code states, each shown as given.
    under: BTreeMap<NodeKey, Vec<CitedText<FindingCites>>>,
}

impl Notes {
    /// Adds a note line shown under `key`.
    pub fn add_under(&mut self, key: NodeKey, line: CitedText<FindingCites>) {
        self.under.entry(key).or_default().push(line);
    }

    /// The lines shown under the node `key`, such as the rows that tie it
    /// and what their code states, each shown as given.
    #[must_use]
    pub(crate) fn under(&self, key: NodeKey) -> &[CitedText<FindingCites>] {
        self.under.get(&key).map_or(&[], Vec::as_slice)
    }
}

/// One section of a view of the parts a covering deliverable covers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Section {
    /// What it covers.
    pub lead: PartKey,
    /// The name its lead is known by, which a heading is made from when a
    /// caller names none.
    pub name: NodeName,
    /// The nodes it states, in file and line order.
    pub keys: Vec<NodeKey>,
    /// Its body: the design facts, then the notes of its nodes.
    pub body: String,
}

impl Section {
    /// The parts it reads, in order: a folder's own lines where it covers a folder, then each node it states.
    #[must_use]
    pub fn parts(&self) -> Vec<PartKey> {
        let own = self.lead.is_folder().then(|| self.lead.clone());
        (own.into_iter())
            .chain(self.keys.iter().map(|key| PartKey::Section(*key)))
            .collect()
    }
}
