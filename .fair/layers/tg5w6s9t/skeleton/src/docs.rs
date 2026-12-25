//! Structured item-level and diagram views of a [`Design`] for documentation targets.
//!
//! Unlike [`Design::sections`], which groups nodes by raw `.fair` `section` declarations,
//! [`Design::covered_items`] exposes each covered `.fair` object or item independently so
//! documentation layers can plan reader-first organization, natural headings, opaque item
//! ties, and Mermaid diagram scaffolds ([`Design::doc_diagrams`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fair_base::{FolderPath, NodeKey, PartKey};
use fair_deliver::Covered;
use fair_edit::{NodeLabel, NodeName, Part};
use fair_syntax::PartKind;

use crate::{ConstStated, Design, Error, MachineSpec, Notes, OpenKind};

/// One constant declared on or under a covered design item, with its design-stated literals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocConst {
    /// The constant's node key.
    pub key: NodeKey,
    /// The constant's label.
    pub label: NodeLabel,
    /// The stated value forms from the design.
    pub stated: ConstStated,
}

/// One covered `.fair` object or item ready for documentation planning and drafting,
/// independent of `.fair` `section` grouping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocItem {
    /// Stable node key of this `.fair` object or item.
    pub key: NodeKey,
    /// Fully qualified design name.
    pub name: NodeName,
    /// Short label within its folder.
    pub label: NodeLabel,
    /// Design folder containing this item.
    pub folder: FolderPath,
    /// Syntactic kind (`record`, `enum`, `machine`, `fn`, `effect`, `rule`, `const`, etc.).
    pub kind: PartKind,
    /// Whether this item is exported (`pub`).
    pub exported: bool,
    /// This item's own key followed by all non-excluded descendant keys in file and line order.
    pub member_keys: Vec<NodeKey>,
    /// Full `.fair` text of this item and its nested children, with `#` comments stripped.
    pub written: String,
    /// External notes (such as code ties) attached to this item or its nested children.
    pub notes: Vec<String>,
    /// Constants on or nested under this item whose values docs must state accurately.
    pub consts: Vec<DocConst>,
    /// Other covered item keys directly referenced by this item or its nested children.
    pub refs: BTreeSet<NodeKey>,
    /// Advisory enclosing section or folder name (never required as a heading).
    pub group_hint: Option<String>,
}

/// One state machine in scope for diagram scaffolding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocMachine {
    /// The machine's own node key.
    pub key: NodeKey,
    /// Full state machine specification (states, initial, terminal, transitions, refusals, exits).
    pub spec: MachineSpec,
}

/// One record, enum, or interface in scope for structural diagram scaffolding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocTypeRelation {
    /// Node key of the record, enum, or interface.
    pub key: NodeKey,
    /// Display name of the type.
    pub name: String,
    /// Kind (`record`, `enum`, or `interface`).
    pub kind: PartKind,
    /// Compact head signature line of the declaration.
    pub head: String,
    /// Records this record spreads (`...Other`), by target key and display name.
    pub spreads: Vec<(NodeKey, String)>,
    /// Interfaces this type provides, by target key and display name.
    pub provides: Vec<(NodeKey, String)>,
    /// Other covered types referenced by this type's surface, by target key and display name.
    pub references: Vec<(NodeKey, String)>,
}

/// One directed interaction or dependency edge among covered design items.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocFlowEdge {
    /// Source item key and display name.
    pub from: (NodeKey, String),
    /// Target item key and display name.
    pub to: (NodeKey, String),
    /// Short relationship label (`refines`, `hosts`, `calls`, `uses`, `steps`).
    pub label: String,
}

/// Structured diagram facts extracted from a [`Design`] for a set of covered items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocDiagrams {
    /// State machines in scope (for `stateDiagram-v2` scaffolds).
    pub machines: Vec<DocMachine>,
    /// Records, enums, and interfaces with their structural edges (for `classDiagram` / `erDiagram`).
    pub types: Vec<DocTypeRelation>,
    /// Interaction and dependency edges among covered items (for `flowchart` / `sequenceDiagram`).
    pub flows: Vec<DocFlowEdge>,
}

impl Design {
    /// Every covered `.fair` object or item visible under `covered.reach` and not in `excluded`,
    /// in file and line order, decoupled from `.fair` `section` grouping.
    ///
    /// Deliverable declarations, check declarations, folder `via` lines, and `.fair` `section`
    /// headers are omitted as items; a section's name is carried only as an advisory
    /// [`DocItem::group_hint`]. Nested children (such as ops, rules, transitions, and cases)
    /// fold into their outermost covered ancestor item.
    ///
    /// # Errors
    /// Refuses when `covered` names a part the design does not hold.
    pub fn covered_items(
        &self,
        covered: Covered<'_>,
        excluded: &BTreeSet<PartKey>,
        notes: &Notes,
    ) -> Result<Vec<DocItem>, Error> {
        todo!()
    }

    /// What each member of `item` rests on that the design leaves open, as the
    /// reader of `covered` is shown it. Asking decides every goal of the
    /// design.
    #[must_use]
    pub fn provisional(&self, item: &DocItem, covered: Covered<'_>) -> Vec<String> {
        todo!()
    }

    /// Extracts structured state machine, type relation, and interaction flow facts for the
    /// covered node keys `covered_keys` (expanding to include nested descendants such as
    /// component-hosted machines).
    #[must_use]
    pub fn doc_diagrams(&self, covered_keys: &BTreeSet<NodeKey>) -> DocDiagrams {
        todo!()
    }

    fn is_excluded_doc_part(&self, part: &Part, excluded: &BTreeSet<PartKey>) -> bool {
        todo!()
    }

    fn collect_visible_doc_nodes(
        &self,
        covered: Covered<'_>,
        excluded: &BTreeSet<PartKey>,
    ) -> Vec<(NodeKey, Option<String>)> {
        todo!()
    }

    fn group_doc_members(
        &self,
        top_items: &[(NodeKey, Option<String>)],
        ordered_nodes: &[(NodeKey, Option<String>)],
    ) -> (BTreeMap<NodeKey, NodeKey>, BTreeMap<NodeKey, Vec<NodeKey>>) {
        todo!()
    }

    fn build_doc_item(
        &self,
        key: NodeKey,
        member_keys: Vec<NodeKey>,
        group_hint: Option<String>,
        notes: &Notes,
        owner_of: &BTreeMap<NodeKey, NodeKey>,
    ) -> Option<DocItem> {
        todo!()
    }

    fn doc_display_name(&self, key: NodeKey) -> String {
        todo!()
    }

    fn extract_type_relations(&self, expanded: &BTreeSet<NodeKey>) -> Vec<DocTypeRelation> {
        todo!()
    }

    fn extract_flow_edges(
        &self,
        expanded: &BTreeSet<NodeKey>,
        machines: &[DocMachine],
    ) -> Vec<DocFlowEdge> {
        todo!()
    }
}
