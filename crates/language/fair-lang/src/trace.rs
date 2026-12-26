//! What the language knows of how a node is carried, which a trace starts
//! from: each rule on it, how each rule is shown, and what each rests on
//! that the design leaves open. The trace's later steps, its rows and their
//! code, are the ties'.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::{CitedText, NodeKey};
use fair_names::language::Discharge;
use fair_sema::model::declared::kind;

use super::views::Marked;
use super::{Design, FindingCites, NodeAt, NodeName, Notes, OpenKind};

/// What the language knows of how a node is carried.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Traced {
    /// The node.
    pub node: NodeAt,
    /// The node itself where it is a rule, else each rule that reads it or
    /// a node under it, and each rule under it.
    pub(crate) rules: Vec<TracedRule>,
    /// The design steps of the node's trace, worded by the language.
    pub steps: Vec<TracedStep>,
}

/// One step of what the language knows of how a node is carried: whether
/// it holds, the node it is about, and what the language found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TracedStep {
    /// The step holds.
    pub holds: bool,
    /// What it is about: the node's name.
    pub subject: NodeName,
    /// What the language found.
    pub what: CitedText<FindingCites>,
}

impl fmt::Display for TracedStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = if self.holds { "ok" } else { "break" };
        write!(
            f,
            "{shown} design {}: {}",
            self.subject.cited(),
            fair_base::Plainly(&self.what)
        )
    }
}

impl fmt::Display for Traced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.node)?;
        for step in &self.steps {
            write!(f, "\n{step}")?;
        }
        Ok(())
    }
}

/// A rule a trace passes through.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct TracedRule {
    /// The rule.
    pub(crate) rule: NodeAt,
    /// Its head line as written.
    pub(crate) head: String,
    /// How it is shown to hold.
    pub(crate) by: Discharge,
    /// What it rests on that the design leaves open.
    pub(crate) rests: Rests,
}

/// What a node rests on that the design leaves open: each node it reads
/// through that leaves something open, with the kinds it leaves. A node
/// that rests on nothing is not provisional.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Rests {
    /// Each node, with what it leaves open.
    pub(crate) on: Vec<(NodeAt, BTreeSet<OpenKind>)>,
}

/// `provisional: rests on jobs.quota (hole)`, or nothing where it rests on
/// nothing.
impl fmt::Display for Rests {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, (node, kinds)) in self.on.iter().enumerate() {
            f.write_str(if at == 0 {
                "provisional: rests on "
            } else {
                ", "
            })?;
            match &node.placed {
                Some(placed) => write!(f, "{}", placed.name)?,
                None => write!(f, "{}", node.key)?,
            }
            let kinds: Vec<String> = kinds.iter().map(ToString::to_string).collect();
            write!(f, " ({})", kinds.join(", "))?;
        }
        Ok(())
    }
}

impl Design {
    /// What the language knows of how the node `key` is carried.
    #[must_use]
    pub fn trace(&self, key: NodeKey, _notes: &Notes) -> Traced {
        let is_rule = |at: NodeKey| self.node(at).is_some_and(|node| node.kind.is_rule());
        let mut rules: BTreeSet<NodeKey> = BTreeSet::new();
        if is_rule(key) {
            rules.insert(key);
        } else {
            for node in self.under(key) {
                rules.extend(self.uses().readers(node).filter(|at| is_rule(*at)));
                if node != key && is_rule(node) {
                    rules.insert(node);
                }
            }
        }
        let shown = self.shown_by();
        let rules: Vec<TracedRule> = (rules.into_iter())
            .map(|rule| TracedRule {
                rule: self.node_at(rule),
                head: self.head(rule).unwrap_or_default().to_owned(),
                by: shown.get(&rule).copied().unwrap_or(Discharge::Check),
                rests: self.rests(rule, Marked::All),
            })
            .collect();
        let node = self.node_at(key);
        let subject = self.shown(key);
        let mut steps = Vec::new();
        let a_type = self.node(key).is_some_and(|node| node.kind.is_type());
        if rules.is_empty() {
            steps.push(TracedStep {
                holds: a_type,
                subject,
                what: CitedText::from("no rule reads it"),
            });
        }
        for rule in &rules {
            let rests = rule.rests.to_string();
            let what = if rests.is_empty() {
                format!("{}, {}", rule.head, rule.by)
            } else {
                format!("{}, {}; {rests}", rule.head, rule.by)
            };
            steps.push(TracedStep {
                holds: true,
                subject: self.shown(rule.rule.key),
                what: CitedText::from(&what),
            });
        }
        Traced { node, rules, steps }
    }

    /// How the keyed rule `key` is shown to hold, where its line reads.
    pub(crate) fn discharged(&self, key: NodeKey) -> Option<Discharge> {
        let rule = self.declared(key)?.as_kind::<kind::Rule>()?;
        rule.discharge()
    }

    /// How each keyed rule is shown to hold, where its line reads.
    fn shown_by(&self) -> BTreeMap<NodeKey, Discharge> {
        let model = self.modelled();
        let rules = model.declared::<kind::Rule>().filter_map(|rule| {
            let by = rule.discharge()?;
            let key = rule.at().and_then(|at| self.keyed().key_of(at))?;
            Some((key, by))
        });
        rules.collect()
    }
}
