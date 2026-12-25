//! The one finder of cycles: a declaration that rests on itself through
//! the graph of what each declaration of one kind names, such as folders
//! that import each other, aliases or units that name each other, records
//! that take from each other, or subsets that hold each other. Each graph
//! says what a cycle of it is.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
use fair_lang_base::{ErrorCode, Reported, Span};

use crate::symbols::{Group, Symbols};

/// A graph over the ids of one kind.
pub trait Graph {
    /// The kind of id it is over.
    type Node: Group;

    /// What `node` names, in order, each with where it is written.
    fn next(&self, node: Self::Node) -> impl Iterator<Item = (Self::Node, Span)>;

    /// Every node `start` reaches, `start` first, each once.
    fn reach(&self, start: Self::Node) -> Vec<Self::Node> {
        todo!()
    }

    /// Every node `starts` reach, each once and after every node it
    /// names, except one that names it back on a cycle.
    fn after_named(&self, starts: impl IntoIterator<Item = Self::Node>) -> Vec<Self::Node> {
        todo!()
    }
}

/// A graph whose cycles are errors, each with what it says.
pub trait Cycles: Graph {
    /// The code of every cycle of the graph, the error a cycle is.
    const CODE: ErrorCode;

    /// What the cycle `cycle` is, its nodes in order from the one it was
    /// found from.
    fn says(&self, cycle: &[Self::Node]) -> CitedText<Cited>;

    /// The first cycle from `start` back to it, depth first in the order
    /// of what each node names, with its error, which stands where
    /// `start` names the next node on it.
    fn cycle(&self, start: Self::Node) -> Option<(Vec<Self::Node>, Reported)> {
        todo!()
    }

    /// Each cycle from one of `starts`, once, with its error.
    fn cycles(
        &self,
        starts: impl IntoIterator<Item = Self::Node>,
    ) -> Vec<(Vec<Self::Node>, Reported)> {
        todo!()
    }
}

/// A path from where a search started: its nodes, and where each names
/// the one after it.
struct CyclePath<N> {
    nodes: Vec<N>,
    edges: Vec<Span>,
    dead: BTreeSet<N>,
}

impl<N: Group> CyclePath<N> {
    /// Extends the path to a cycle back to `start`, and gives where its
    /// last node names `start`.
    fn back<G: Graph<Node = N> + ?Sized>(&mut self, graph: &G, start: N) -> Option<Span> {
        todo!()
    }
}

/// A cycle shown as each node in turn, back to the first, each cited by its path.
#[must_use]
pub fn said<N: Group>(cycle: &[N], symbols: &Symbols) -> CitedText<Cited> {
    todo!()
}
