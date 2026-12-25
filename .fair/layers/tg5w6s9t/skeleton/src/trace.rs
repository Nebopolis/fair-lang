//! What the language knows of how a node is carried, which a trace starts
//! from: each rule on it, how each rule is shown, and what each rests on
//! that the design leaves open. The trace's later steps, its rows and their
//! code, are the ties'.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::{CitedText, NodeKey};
use fair_names::language::Discharge;
use fair_sema::model::declared::kind;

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
        todo!()
    }
}

impl fmt::Display for Traced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }
}

impl Design {
    /// What the language knows of how the node `key` is carried.
    #[must_use]
    pub fn trace(&self, key: NodeKey, _notes: &Notes) -> Traced {
        todo!()
    }

    /// How the keyed rule `key` is shown to hold, where its line reads.
    pub(crate) fn discharged(&self, key: NodeKey) -> Option<Discharge> {
        todo!()
    }

    /// How each keyed rule is shown to hold, where its line reads.
    fn shown_by(&self) -> BTreeMap<NodeKey, Discharge> {
        todo!()
    }
}
