//! The one finder of cycles: a declaration that rests on itself through
//! the graph of what each declaration of one kind names, such as folders
//! that import each other, aliases or units that name each other, records
//! that take from each other, or subsets that hold each other. Each graph
//! says what a cycle of it is.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
use fair_lang_base::{ErrorCode, Reported, Span};

use crate::symbols::{Sym, Symbols};

/// A graph over the nodes of one kind.
pub trait Graph {
    /// The kind of node it is over, each cited by the symbol it is read as.
    type Node: Copy + Ord + Into<Sym>;

    /// What `node` names, in order, each with where it is written.
    fn next(&self, node: Self::Node) -> impl Iterator<Item = (Self::Node, Span)>;

    /// Every node `start` reaches, `start` first, each once.
    fn reach(&self, start: Self::Node) -> Vec<Self::Node> {
        let mut reached = vec![start];
        let mut open = vec![start];
        while let Some(at) = open.pop() {
            for (next, _) in self.next(at) {
                if !reached.contains(&next) {
                    reached.push(next);
                    open.push(next);
                }
            }
        }
        reached
    }

    /// Every node `starts` reach, each once and after every node it
    /// names, except one that names it back on a cycle.
    fn after_named(&self, starts: impl IntoIterator<Item = Self::Node>) -> Vec<Self::Node> {
        // What a node names still to visit, the first last.
        let named = |node: Self::Node| -> Vec<Self::Node> {
            let mut named: Vec<Self::Node> = self.next(node).map(|(next, _)| next).collect();
            named.reverse();
            named
        };
        let mut done = Vec::new();
        let mut seen = BTreeSet::new();
        for start in starts {
            if !seen.insert(start) {
                continue;
            }
            let mut open = vec![(start, named(start))];
            while let Some((node, left)) = open.last_mut() {
                let node = *node;
                match left.pop() {
                    Some(next) if seen.insert(next) => open.push((next, named(next))),
                    Some(_) => {}
                    None => {
                        done.push(node);
                        open.pop();
                    }
                }
            }
        }
        done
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
        let mut path = CyclePath {
            nodes: vec![start],
            edges: Vec::new(),
            dead: BTreeSet::new(),
        };
        let at = path.back(self, start)?;
        let at = path.edges.first().copied().unwrap_or(at);
        let what = self.says(&path.nodes);
        Some((path.nodes, Reported::new(Self::CODE, at, what.into())))
    }

    /// Each cycle from one of `starts`, once, with its error.
    fn cycles(
        &self,
        starts: impl IntoIterator<Item = Self::Node>,
    ) -> Vec<(Vec<Self::Node>, Reported)> {
        let mut seen = BTreeSet::new();
        let found = starts.into_iter().filter_map(|start| self.cycle(start));
        found
            .filter(|(nodes, _)| seen.insert(nodes.iter().copied().collect::<BTreeSet<_>>()))
            .collect()
    }
}

/// A path from where a search started: its nodes, and where each names
/// the one after it.
struct CyclePath<N> {
    nodes: Vec<N>,
    edges: Vec<Span>,
    dead: BTreeSet<N>,
}

impl<N: Copy + Ord + Into<Sym>> CyclePath<N> {
    /// Extends the path to a cycle back to `start`, and gives where its
    /// last node names `start`.
    fn back<G: Graph<Node = N> + ?Sized>(&mut self, graph: &G, start: N) -> Option<Span> {
        let last = *self.nodes.last()?;
        for (next, at) in graph.next(last) {
            if next == start {
                return Some(at);
            }
            if self.nodes.contains(&next) || self.dead.contains(&next) {
                continue;
            }
            self.nodes.push(next);
            self.edges.push(at);
            if let Some(closed) = self.back(graph, start) {
                return Some(closed);
            }
            self.nodes.pop();
            self.edges.pop();
        }
        self.dead.insert(last);
        None
    }
}

/// A cycle shown as each node in turn, back to the first, each cited by its path.
#[must_use]
pub fn said<N: Copy + Into<Sym>>(cycle: &[N], symbols: &Symbols) -> CitedText<Cited> {
    let mut out = CitedText::new();
    for (at, node) in cycle.iter().chain(cycle.first()).enumerate() {
        if at > 0 {
            out = out.text(" → ");
        }
        out = out.cite(symbols.path((*node).into()));
    }
    out
}
