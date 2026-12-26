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

use crate::views::Marked;
use crate::{ConstStated, Design, Error, MachineSpec, Notes};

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
    /// Its states and transitions.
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
        if let Some(missing) = (covered.parts().iter()).find(|part| self.part(part).is_none()) {
            return Err(Error(crate::error::Failed::NoPart(missing.clone())));
        }

        let ordered_nodes = self.collect_visible_doc_nodes(covered, excluded);
        let ordered_set: BTreeSet<NodeKey> = ordered_nodes.iter().map(|(k, _)| *k).collect();

        // Keep only outermost covered items; nested children fold into their covered ancestor.
        let mut top_items: Vec<(NodeKey, Option<String>)> = Vec::new();
        let mut top_set: BTreeSet<NodeKey> = BTreeSet::new();
        for (key, hint) in &ordered_nodes {
            let has_covered_ancestor = self
                .keyed()
                .ancestors(*key)
                .any(|up| ordered_set.contains(&up));
            if !has_covered_ancestor {
                top_items.push((*key, hint.clone()));
                top_set.insert(*key);
            }
        }

        let (owner_of, mut members_by_top) = self.group_doc_members(&top_items, &ordered_nodes);
        let mut items = Vec::with_capacity(top_items.len());
        for (key, group_hint) in top_items {
            let member_keys = members_by_top.remove(&key).unwrap_or_else(|| vec![key]);
            if let Some(item) = self.build_doc_item(key, member_keys, group_hint, notes, &owner_of)
            {
                items.push(item);
            }
        }
        Ok(items)
    }

    /// What each member of `item` rests on that the design leaves open, as the
    /// reader of `covered` is shown it. For a reader of internals, asking
    /// decides every goal of the design.
    #[must_use]
    pub fn provisional(&self, item: &DocItem, covered: Covered<'_>) -> Vec<String> {
        self.marks_on(item, Marked::to(covered))
    }

    /// The holes each member of `item` rests on, as [`Design::provisional`]
    /// shows them. The design's text alone says them, so asking decides no
    /// goal.
    #[must_use]
    pub fn holes_under(&self, item: &DocItem) -> Vec<String> {
        self.marks_on(item, Marked::Holes)
    }

    fn marks_on(&self, item: &DocItem, marked: Marked) -> Vec<String> {
        (item.member_keys.iter())
            .filter_map(|&member| {
                let mark = self.mark(member, marked)?;
                Some(format!("`{}`: {mark}", self.shown(member).cited()))
            })
            .collect()
    }

    /// Extracts structured state machine, type relation, and interaction flow facts for the
    /// covered node keys `covered_keys` (expanding to include nested descendants such as
    /// component-hosted machines).
    #[must_use]
    pub fn doc_diagrams(&self, covered_keys: &BTreeSet<NodeKey>) -> DocDiagrams {
        let mut expanded: BTreeSet<NodeKey> = BTreeSet::new();
        for &key in covered_keys {
            expanded.insert(key);
            expanded.extend(self.under(key));
        }

        let machines: Vec<DocMachine> = self
            .keyed_machines()
            .into_iter()
            .filter(|(key, _)| expanded.contains(key))
            .map(|(key, spec)| DocMachine { key, spec })
            .collect();
        let types = self.extract_type_relations(&expanded);
        let flows = self.extract_flow_edges(&expanded, &machines);

        DocDiagrams {
            machines,
            types,
            flows,
        }
    }

    fn is_excluded_doc_part(&self, part: &Part, excluded: &BTreeSet<PartKey>) -> bool {
        if excluded.is_empty() {
            return false;
        }
        if excluded.contains(&PartKey::Folder(part.file.folder().clone())) {
            return true;
        }
        let Some(node) = part.as_node() else {
            return false;
        };
        if excluded.contains(&PartKey::Section(node.key))
            || excluded.iter().any(|ex| node.in_group(ex))
        {
            return true;
        }
        self.above(node.key)
            .iter()
            .any(|up| excluded.contains(&PartKey::Section(*up)))
    }

    fn collect_visible_doc_nodes(
        &self,
        covered: Covered<'_>,
        excluded: &BTreeSet<PartKey>,
    ) -> Vec<(NodeKey, Option<String>)> {
        let parts = self.parts();
        let is_covered = |part: &&Part| covered.parts().contains(&part.key());
        let mut seen = BTreeSet::new();
        let mut ordered = Vec::new();
        for cover in parts.iter().filter(is_covered) {
            for run in self.runs(parts, cover) {
                let hint = if run.lead.is_folder() {
                    let name = run.name.cited().to_string();
                    (!name.is_empty()).then_some(name)
                } else {
                    Some(run.name.cited().to_string())
                };
                for part in run.members {
                    if self.is_excluded_doc_part(part, excluded) {
                        continue;
                    }
                    let Some(node) = part.as_node() else {
                        continue;
                    };
                    if node.kind.is_section()
                        || matches!(node.kind, PartKind::Via)
                        || self.deliverables().declares(&node.key)
                    {
                        continue;
                    }
                    if !covered.sees(part.file.folder(), self.keyed().is_top_exported(node.key)) {
                        continue;
                    }
                    if seen.insert(node.key) {
                        ordered.push((node.key, hint.clone()));
                    }
                }
            }
        }
        ordered
    }

    fn group_doc_members(
        &self,
        top_items: &[(NodeKey, Option<String>)],
        ordered_nodes: &[(NodeKey, Option<String>)],
    ) -> (BTreeMap<NodeKey, NodeKey>, BTreeMap<NodeKey, Vec<NodeKey>>) {
        let mut owner_of = BTreeMap::new();
        let mut members_by_top = BTreeMap::new();
        let mut top_set = BTreeSet::new();
        for (top_key, _) in top_items {
            top_set.insert(*top_key);
            owner_of.insert(*top_key, *top_key);
            members_by_top.insert(*top_key, vec![*top_key]);
        }
        for (key, _) in ordered_nodes {
            if top_set.contains(key) {
                continue;
            }
            if let Some(owner) = self.keyed().ancestors(*key).find(|up| top_set.contains(up)) {
                owner_of.insert(*key, owner);
                if let Some(list) = members_by_top.get_mut(&owner) {
                    list.push(*key);
                }
            }
        }
        (owner_of, members_by_top)
    }

    fn build_doc_item(
        &self,
        key: NodeKey,
        member_keys: Vec<NodeKey>,
        group_hint: Option<String>,
        notes: &Notes,
        owner_of: &BTreeMap<NodeKey, NodeKey>,
    ) -> Option<DocItem> {
        let part = self.part(&PartKey::Section(key))?;
        let node = part.as_node()?;

        let mut written = String::new();
        let mut item_notes = Vec::new();
        let mut consts = Vec::new();
        let mut refs = BTreeSet::new();

        for &member in &member_keys {
            let depth = self
                .keyed()
                .ancestors(member)
                .take_while(|up| member_keys.contains(up))
                .count();
            let raw = self.written(member).unwrap_or_default();
            for line in crate::views::strip_fair_comments(raw) {
                let _ = writeln!(written, "{}{line}", "  ".repeat(depth));
            }
            for note in notes.under(member) {
                item_notes.push(fair_base::Plainly(note).to_string());
            }
            if let Some((const_node, stated)) = self.node(member).zip(self.const_stated(member)) {
                consts.push(DocConst {
                    key: member,
                    label: const_node.label.clone(),
                    stated,
                });
            }
            for one in self.uses().within(member).filter(|u| !u.declares) {
                if let Some(to) = one.to
                    && let Some(&target_top) = owner_of.get(&to)
                    && target_top != key
                {
                    refs.insert(target_top);
                }
            }
        }

        Some(DocItem {
            key,
            name: self.shown(key),
            label: node.label.clone(),
            folder: part.file.folder().clone(),
            kind: node.kind,
            exported: self.keyed().is_top_exported(key),
            member_keys,
            written,
            notes: item_notes,
            consts,
            refs,
            group_hint,
        })
    }

    fn doc_display_name(&self, key: NodeKey) -> String {
        self.label(key)
            .map_or_else(|| self.shown(key).cited().to_string(), ToString::to_string)
    }

    fn extract_type_relations(&self, expanded: &BTreeSet<NodeKey>) -> Vec<DocTypeRelation> {
        let mut types = Vec::new();
        for part in self.parts() {
            let Some(node) = part.as_node() else {
                continue;
            };
            if !expanded.contains(&node.key)
                || !matches!(
                    node.kind,
                    PartKind::Record | PartKind::Enum | PartKind::Interface
                )
            {
                continue;
            }
            let head = self
                .head(node.key)
                .map_or_else(String::new, |h| h.trim().to_owned());
            let spread_keys: Vec<NodeKey> = self
                .spreads(node.key)
                .into_iter()
                .filter(|target| expanded.contains(target))
                .collect();
            let spreads = spread_keys
                .iter()
                .map(|&target| (target, self.doc_display_name(target)))
                .collect();

            let mut provides_seen = BTreeSet::new();
            let mut provides = Vec::new();
            for child in self.children(node.key) {
                let Some(child_node) = child.as_node() else {
                    continue;
                };
                if child_node.kind != PartKind::Provision {
                    continue;
                }
                for one in self.uses().within(child_node.key).filter(|u| !u.declares) {
                    if let Some(to) = one.to
                        && expanded.contains(&to)
                        && self.node(to).is_some_and(|n| n.kind == PartKind::Interface)
                        && provides_seen.insert(to)
                    {
                        provides.push((to, self.doc_display_name(to)));
                    }
                }
            }

            let references = self
                .surface_type_uses(node.key)
                .into_iter()
                .filter(|target| {
                    *target != node.key
                        && expanded.contains(target)
                        && !spread_keys.contains(target)
                        && !provides_seen.contains(target)
                        && self.node(*target).is_some_and(|n| {
                            matches!(
                                n.kind,
                                PartKind::Record | PartKind::Enum | PartKind::Interface
                            )
                        })
                })
                .map(|target| (target, self.doc_display_name(target)))
                .collect();

            types.push(DocTypeRelation {
                key: node.key,
                name: self.doc_display_name(node.key),
                kind: node.kind,
                head,
                spreads,
                provides,
                references,
            });
        }
        types
    }

    fn extract_flow_edges(
        &self,
        expanded: &BTreeSet<NodeKey>,
        machines: &[DocMachine],
    ) -> Vec<DocFlowEdge> {
        let mut flow_set: BTreeSet<DocFlowEdge> = BTreeSet::new();
        let actor_keys: BTreeSet<NodeKey> = expanded
            .iter()
            .copied()
            .filter(|&key| {
                self.node(key).is_some_and(|n| {
                    matches!(
                        n.kind,
                        PartKind::Component
                            | PartKind::Machine
                            | PartKind::Effect
                            | PartKind::Fn
                            | PartKind::Flow
                            | PartKind::Interface
                    )
                })
            })
            .collect();

        for doc_machine in machines {
            if let Some(parent) = self.node(doc_machine.key).and_then(|n| n.parent)
                && actor_keys.contains(&parent)
            {
                flow_set.insert(DocFlowEdge {
                    from: (parent, self.doc_display_name(parent)),
                    to: (doc_machine.key, self.doc_display_name(doc_machine.key)),
                    label: "hosts".to_owned(),
                });
            }
            if let Some(refines_path) = &doc_machine.spec.refines
                && let Ok(target) = self.resolve(&NodeName::from(refines_path.clone()))
                && actor_keys.contains(&target)
            {
                flow_set.insert(DocFlowEdge {
                    from: (doc_machine.key, self.doc_display_name(doc_machine.key)),
                    to: (target, self.doc_display_name(target)),
                    label: "refines".to_owned(),
                });
            }
        }

        for &from_key in &actor_keys {
            let from_kind = self.node(from_key).map(|n| n.kind);
            let subtree: BTreeSet<NodeKey> = std::iter::once(from_key)
                .chain(self.under(from_key))
                .collect();
            for member in &subtree {
                for one in self.uses().within(*member).filter(|u| !u.declares) {
                    let Some(to_key) = one.to else {
                        continue;
                    };
                    if to_key == from_key
                        || !actor_keys.contains(&to_key)
                        || subtree.contains(&to_key)
                        || self.above(from_key).contains(&to_key)
                    {
                        continue;
                    }
                    let label = match from_kind {
                        Some(PartKind::Flow) => "steps",
                        Some(PartKind::Component) => "uses",
                        _ => "calls",
                    };
                    flow_set.insert(DocFlowEdge {
                        from: (from_key, self.doc_display_name(from_key)),
                        to: (to_key, self.doc_display_name(to_key)),
                        label: label.to_owned(),
                    });
                }
            }
        }
        flow_set.into_iter().collect()
    }
}
