//! A design as one value for a program that shows it: its files with what
//! each name in them stands for, its nodes with where each claim stands, its
//! machines, what is wrong, what is open, and what it delivers.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use fair_base::{DesignPath, Name, NodeKey, NodePath, PartKey, Plainly, RepoEntry};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Any, Declared};
use serde::Serialize;

use crate::{Checked, Design, Finding, LedgerRow, MachineSpec, ObligationStatus, OpenItem};

/// The name of the value a map is written as.
const FORMAT: &str = "fair-map";

/// Which writing of that value this is. A reader of an earlier one reads this
/// one too where the number is the same.
const VERSION: u32 = 1;

/// A design as data. Its JSON is one object. A place in a text is a span of
/// bytes of the file's text, which the map holds.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct DesignMap {
    format: &'static str,
    version: u32,
    /// Whether the claims were asked. Where they were not, no node has a
    /// standing and only the holes are open.
    asked: bool,
    files: Vec<MapFile>,
    nodes: Vec<MapNode>,
    machines: Vec<MapMachine>,
    findings: Vec<MapFinding>,
    open: Vec<MapOpen>,
    deliverables: Vec<MapDeliverable>,
}

/// One design file.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapFile {
    path: DesignPath,
    text: String,
    names: Vec<MapName>,
}

/// A name written in a file.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapName {
    start: u32,
    end: u32,
    /// The node that declares what it names, or the nearest node above that.
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<NodeKey>,
    /// The path of what it names, where std declares that.
    #[serde(skip_serializing_if = "Option::is_none")]
    std: Option<NodePath>,
    /// It is the name where that is declared.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    declares: bool,
}

/// One keyed node.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapNode {
    key: NodeKey,
    /// Its path, or its key where it has none.
    name: String,
    kind: &'static str,
    file: DesignPath,
    /// Its first line.
    line: NonZeroU32,
    /// Its text with the nodes under it, in its file.
    start: u32,
    end: u32,
    /// The node it sits under.
    parent: Option<NodeKey>,
    /// The section that holds it.
    section: Option<NodeKey>,
    /// Another folder may name it.
    exported: bool,
    /// A rule of the grade `must`.
    must: bool,
    /// It leaves a value or a definition of its own as a hole.
    hole: bool,
    /// The nodes its own lines name.
    reads: Vec<NodeKey>,
    /// What its author read, where it is a fact of the outside world.
    #[serde(skip_serializing_if = "Option::is_none")]
    fact: Option<MapFact>,
    /// Where a rule stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    standing: Option<&'static str>,
    /// The facts and laws of the design that the proofs of its goals used.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    by: Vec<NodeKey>,
    /// What became of each goal of it that is not shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unshown: Vec<String>,
}

/// What a fact of the outside world says of itself.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapFact {
    /// Where its author read it.
    source: Option<String>,
    /// Since which version it holds.
    since: Option<String>,
}

/// One state machine.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapMachine {
    node: NodeKey,
    states: Vec<String>,
    initial: Vec<String>,
    terminal: Vec<String>,
    steps: Vec<MapStep>,
}

/// One step of a machine.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapStep {
    from: String,
    on: String,
    to: String,
    /// It is taken only where its guard holds.
    guarded: bool,
    calls: Vec<String>,
}

/// One thing that is wrong or worth a look.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapFinding {
    severity: String,
    code: String,
    file: Option<String>,
    line: Option<NonZeroU32>,
    node: Option<NodeKey>,
    text: String,
}

/// One thing the design does not know.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapOpen {
    kind: String,
    at: String,
    node: Option<NodeKey>,
    text: String,
    /// How many nodes rest on it, and how many of them are `must` rules.
    nodes: usize,
    must_rules: usize,
}

/// One thing the design delivers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
struct MapDeliverable {
    node: NodeKey,
    kind: String,
    /// The file or folder it writes.
    path: RepoEntry,
    /// The parts of the design it is written from.
    covers: BTreeSet<PartKey>,
    /// The word that each field holds that takes one of a few, such as the kind of a page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    choices: BTreeMap<Name, Name>,
    /// The text that each field holds that takes one, such as what a page is about.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    texts: BTreeMap<Name, String>,
}

/// What the check says of one node's goals.
#[derive(Default)]
struct Goals {
    by: BTreeSet<NodeKey>,
    unshown: Vec<String>,
}

impl ObligationStatus {
    /// Its word in a map.
    const fn in_map(self) -> &'static str {
        match self {
            ObligationStatus::Discharged => "proven",
            ObligationStatus::Failed => "broken",
            ObligationStatus::Open => "undecided",
            ObligationStatus::OfCall => "given",
            ObligationStatus::Assumption => "outside",
        }
    }
}

impl Design {
    /// The design as data, with where each claim stands in `checked`, a check
    /// of it. With none, no goal is asked: it holds what the text alone says,
    /// so a large design shows at once.
    #[must_use]
    pub fn map(&self, checked: Option<&Checked>) -> DesignMap {
        let standings = checked.map(|checked| self.standings(checked));
        let goals = checked.map(|_| self.goals_by_node());
        let (findings, open) = match checked {
            Some(checked) => (checked.findings().to_vec(), checked.open().to_vec()),
            None => (self.errors(), self.holes()),
        };
        let nodes = (self.parts().iter())
            .filter_map(|part| self.map_node(part, standings.as_ref(), goals.as_ref()));
        let machines = self.keyed_machines().into_iter();
        DesignMap {
            format: FORMAT,
            version: VERSION,
            asked: checked.is_some(),
            files: self.map_files(),
            nodes: nodes.collect(),
            machines: machines
                .map(|(node, spec)| map_machine(node, spec))
                .collect(),
            findings: findings.iter().map(map_finding).collect(),
            open: open.iter().map(map_open).collect(),
            deliverables: (self.deliverables().iter())
                .map(|one| MapDeliverable {
                    node: one.key,
                    kind: one.kind.to_string(),
                    path: one.entry(),
                    covers: one
                        .covered()
                        .map_or_default(|covered| covered.parts().clone()),
                    choices: one.choices(),
                    texts: one.text_by_field(),
                })
                .collect(),
        }
    }

    /// Where each rule with a key stands.
    fn standings(&self, checked: &Checked) -> BTreeMap<NodeKey, ObligationStatus> {
        (self.keyed_obligations(checked).into_iter())
            .filter_map(|(key, rule)| Some((key?, rule.status)))
            .collect()
    }

    fn goals_by_node(&self) -> BTreeMap<NodeKey, Goals> {
        let mut goals: BTreeMap<NodeKey, Goals> = BTreeMap::new();
        for row in self.ledger().rows() {
            let Some(key) = row.node() else {
                continue;
            };
            let of = goals.entry(key).or_default();
            let used = (row.laws.iter()).chain(row.assumed()).chain(&row.stated);
            of.by
                .extend(used.filter_map(|path| Some(self.selected(path)?.0)));
            if is_owed(row) {
                of.unshown.push(row.said());
            }
        }
        goals
    }

    fn map_files(&self) -> Vec<MapFile> {
        let mut names: BTreeMap<DesignPath, Vec<MapName>> = BTreeMap::new();
        for one in self.uses().all() {
            let Some(path) = one.at.file.as_fair() else {
                continue;
            };
            let span = self.modelled().span(one.node);
            if one.to.is_some() || one.std.is_some() {
                names.entry(path.clone()).or_default().push(MapName {
                    start: span.start(),
                    end: span.end(),
                    node: one.to,
                    std: one.std.clone(),
                    declares: one.declares,
                });
            }
        }
        (self.sheets())
            .map(|sheet| MapFile {
                path: sheet.path.clone(),
                text: sheet.text().to_owned(),
                names: names.remove(sheet.path).unwrap_or_default(),
            })
            .collect()
    }

    fn map_node(
        &self,
        part: &crate::Part,
        standings: Option<&BTreeMap<NodeKey, ObligationStatus>>,
        goals: Option<&BTreeMap<NodeKey, Goals>>,
    ) -> Option<MapNode> {
        let node = part.as_node()?;
        let key = node.key;
        let whole = self.keyed().whole_span(key)?;
        let goals = goals.and_then(|goals| goals.get(&key));
        Some(MapNode {
            key,
            name: node.name().cited().to_string(),
            kind: node.kind.name(),
            file: part.file.clone(),
            line: part.at().line?,
            start: whole.start(),
            end: whole.end(),
            parent: node.parent,
            section: self.keyed().section_of(key),
            exported: self.keyed().is_top_exported(key),
            must: node.must,
            hole: node.leaves_hole(),
            reads: self.uses().reads(key).collect(),
            fact: self.declared(key).and_then(|decl| self.map_fact(decl)),
            standing: standings
                .and_then(|standings| standings.get(&key))
                .map(|status| status.in_map()),
            by: goals.map_or_default(|goals| goals.by.iter().copied().collect()),
            unshown: goals.map_or_default(|goals| goals.unshown.clone()),
        })
    }

    /// What `decl` says of itself as a fact of the outside world, none where
    /// it is not one.
    fn map_fact(&self, decl: Declared<'_, Any>) -> Option<MapFact> {
        let record = self.modelled().fact_mark()?;
        let attr = decl.attrs().find(|attr| attr.record() == record)?;
        let mut eval = Eval::over(self.bare_interpreted());
        let mut text = |name: &str| {
            let field = record.members().find(|one| one.name().as_str() == name)?;
            let value = eval.given(attr, field.as_kind()?).ok()?;
            value.raw().optional_text()?.map(str::to_owned)
        };
        Some(MapFact {
            source: text("source"),
            since: text("since"),
        })
    }
}

/// Whether a goal was asked, or should have been, and is not shown.
fn is_owed(row: &LedgerRow) -> bool {
    use crate::RowOutcome;
    match row.outcome() {
        RowOutcome::Breaks | RowOutcome::Undecided(_) | RowOutcome::Faulted => true,
        RowOutcome::Holds(_) | RowOutcome::Assumed | RowOutcome::OfCall | RowOutcome::NotAsked => {
            false
        }
    }
}

fn map_machine(node: NodeKey, spec: MachineSpec) -> MapMachine {
    let steps = spec.transitions.into_iter().map(|step| MapStep {
        from: step.from,
        on: step.event,
        to: step.to,
        guarded: step.guarded,
        calls: step.calls,
    });
    MapMachine {
        node,
        states: spec.states,
        initial: spec.initial,
        terminal: spec.terminal,
        steps: steps.collect(),
    }
}

fn map_finding(found: &Finding) -> MapFinding {
    MapFinding {
        severity: found.severity().to_string(),
        code: found.key().code.to_string(),
        file: found.design_file().map(ToString::to_string),
        line: found.line(),
        node: found.node(),
        text: Plainly(found.text()).to_string(),
    }
}

fn map_open(item: &OpenItem) -> MapOpen {
    MapOpen {
        kind: item.kind.to_string(),
        at: item.at.to_string(),
        node: item.place.node(),
        text: Plainly(item.text()).to_string(),
        nodes: item.nodes,
        must_rules: item.must_rules,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obligations::tests::keyed_design;

    const SEEKS: &str = "\
# fair
use std.observed { fact, outside }
component disk
  via outside
fn seeks(n: int) → int
rule r_a_read_takes_a_seek must then ∀ n ∈ int · seeks(n) ≥ 1
  via fact { of = disk, source = \"man 2 read\" }
rule r_two_reads_take_two_seeks must then ∀ n ∈ int · seeks(n) + seeks(n + 1) ≥ 2
fn doubled(n: int) → int = n + n
rule r_doubling_adds must then ∀ n ∈ int · n > 0 ⇒ doubled(n) > n
rule r_doubling_shrinks must then ∀ n ∈ int · doubled(n) < n
const LIMIT: int = ?
";

    fn node<'m>(map: &'m DesignMap, name: &str) -> &'m MapNode {
        let named = |node: &&MapNode| node.name.rsplit('.').next() == Some(name);
        map.nodes.iter().find(named).expect("a node of that name")
    }

    #[test]
    fn a_map_says_where_each_rule_stands_and_what_a_fact_was_read_in() {
        let design = keyed_design(SEEKS);
        let map = design.map(Some(&design.check(Vec::new())));
        assert!(map.asked);
        let standing = |name| node(&map, name).standing;
        assert_eq!(standing("r_doubling_adds"), Some("proven"));
        assert_eq!(standing("r_doubling_shrinks"), Some("broken"));
        assert_eq!(standing("r_a_read_takes_a_seek"), Some("outside"));
        assert_eq!(standing("doubled"), None);
        assert_eq!(node(&map, "r_doubling_shrinks").unshown.len(), 1);
        let fact = node(&map, "r_a_read_takes_a_seek").fact.as_ref();
        let source = fact.and_then(|fact| fact.source.as_deref());
        assert_eq!(source, Some("man 2 read"));
        let hole = node(&map, "LIMIT");
        assert!(hole.hole && map.open.iter().any(|one| one.node == Some(hole.key)));
    }

    #[test]
    fn a_map_that_asks_nothing_has_no_standing_and_still_shows_the_holes() {
        let map = keyed_design(SEEKS).map(None);
        assert!(!map.asked && map.nodes.iter().all(|node| node.standing.is_none()));
        assert_eq!(map.open.len(), 1);
    }

    #[test]
    fn a_span_of_a_map_is_the_text_it_stands_for() {
        let map = keyed_design(SEEKS).map(None);
        let file = &map.files[0];
        let text = |start: u32, end: u32| &file.text[start as usize..end as usize];
        let doubled = node(&map, "doubled");
        assert_eq!(
            text(doubled.start, doubled.end),
            "fn doubled(n: int) → int = n + n"
        );
        let named = |name: &str, declares: bool| {
            (file.names.iter())
                .filter(|one| one.declares == declares && text(one.start, one.end) == name)
                .collect::<Vec<_>>()
        };
        assert_eq!(named("doubled", true)[0].node, Some(doubled.key));
        assert_eq!(named("doubled", false).len(), 2);
        let fact = named("fact", false)[0].std.as_ref();
        assert_eq!(
            fact.map(ToString::to_string).as_deref(),
            Some("std.observed.fact")
        );
        let reads = &node(&map, "r_doubling_adds").reads;
        assert_eq!(reads.as_slice(), [doubled.key]);
    }
}
