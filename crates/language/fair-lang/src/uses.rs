//! What each keyed node of a design names. Every name written in the
//! design's own files that names a symbol is placed in the innermost keyed
//! node written over it, beside the keyed node that declares the symbol.
//! The views and the design tool's reads read names only here.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Located, Name, NodeKey, NodePath};
use fair_edit::Keyed;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::NodeRef;

/// One name as written.
#[derive(Clone, Debug)]
pub(crate) struct Use {
    /// The name as written.
    pub(crate) written: Name,
    /// Where it is written.
    pub(crate) at: Located,
    /// The innermost keyed node written over it.
    pub(crate) within: Option<NodeKey>,
    /// The name's own node.
    pub(crate) node: NodeRef,
    /// The node of the declaration it names.
    pub(crate) names: Option<NodeRef>,
    /// The keyed node that declares the symbol, or the nearest keyed node
    /// above a member that declares it.
    pub(crate) to: Option<NodeKey>,
    /// The path of what it names, where std declares that.
    pub(crate) std: Option<NodePath>,
    /// It is the name where the symbol is declared.
    pub(crate) declares: bool,
}

/// Every name the design's own files write, and the reads between keyed
/// nodes they make.
pub(crate) struct Uses {
    all: Vec<Use>,
    reads: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    readers: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    /// The node each keyed node is to the attributes: its declaration, or
    /// its line.
    holders: BTreeMap<NodeKey, NodeRef>,
    keyed: BTreeMap<NodeRef, NodeKey>,
}

impl Uses {
    /// The names of `keyed`'s own files, each placed in the innermost keyed
    /// node over it, with each symbol's keyed node, as `model` reads them.
    pub(crate) fn new(keyed: &Keyed, model: &Modelled) -> Uses {
        let key_at = |node| keyed.key_of(node);
        let decl_key = |named: Declared<'_, Any>| {
            let mut at = Some(named);
            while let Some(decl) = at.filter(|decl| decl.as_kind::<kind::Module>().is_none()) {
                if let Some(key) = decl.at().and_then(key_at) {
                    return Some(key);
                }
                at = decl.above();
            }
            None
        };
        let is_std = |named: Declared<'_, Any>| {
            std::iter::successors(Some(named), Declared::above)
                .find_map(|decl| decl.at())
                .is_some_and(|node| node.file.is_std())
        };
        let mut all: Vec<(fair_lang_base::Span, Use)> = (model.names_written())
            .filter_map(|(named, is)| {
                let (node, declares) = (is.node, is.declares);
                let span = model.span(node);
                let written = keyed.parsed().name_at(node)?;
                let one = Use {
                    written: written.clone(),
                    at: keyed.located(span)?,
                    within: keyed.keyed_around(span),
                    node,
                    names: named.at(),
                    to: decl_key(named),
                    std: is_std(named).then(|| named.path()),
                    declares,
                };
                Some((span, one))
            })
            .collect();
        all.sort_by_key(|(span, _)| (span.file(), span.start()));
        let all: Vec<Use> = all.into_iter().map(|(_, one)| one).collect();
        let mut reads: BTreeMap<NodeKey, BTreeSet<NodeKey>> = BTreeMap::new();
        let mut readers: BTreeMap<NodeKey, BTreeSet<NodeKey>> = BTreeMap::new();
        for one in all.iter().filter(|one| !one.declares) {
            if let (Some(from), Some(to)) = (one.within, one.to)
                && from != to
            {
                reads.entry(from).or_default().insert(to);
                readers.entry(to).or_default().insert(from);
            }
        }
        let unnamed = model.declared_by_design::<Any>().filter_map(|decl| {
            let node = decl.at()?;
            Some((key_at(node)?, node))
        });
        let decls = (all.iter())
            .filter(|one| one.declares)
            .filter_map(|one| Some((one.to?, one.names?)))
            .filter(|(key, node)| key_at(*node) == Some(*key));
        let lines = model
            .line_nodes()
            .filter_map(|node| Some((key_at(node)?, node)));
        let holders: BTreeMap<NodeKey, NodeRef> = unnamed.chain(decls).chain(lines).collect();
        let keyed = holders.iter().map(|(key, node)| (*node, *key)).collect();
        Uses {
            all,
            reads,
            readers,
            holders,
            keyed,
        }
    }

    /// The node of the declaration or line the keyed node `key` is.
    pub(crate) fn node(&self, key: NodeKey) -> Option<NodeRef> {
        self.holders.get(&key).copied()
    }

    /// The keyed node whose declaration or line is at `node`.
    pub(crate) fn keyed(&self, node: NodeRef) -> Option<NodeKey> {
        self.keyed.get(&node).copied()
    }

    /// Every name, in file order.
    pub(crate) fn all(&self) -> &[Use] {
        &self.all
    }

    /// Every name of the declaration at `node`, its declaration included.
    pub(crate) fn of(&self, node: NodeRef) -> impl Iterator<Item = &Use> {
        self.all.iter().filter(move |one| one.names == Some(node))
    }

    /// The names written in the node `key`'s own lines, the nodes under it
    /// left out.
    pub(crate) fn within(&self, key: NodeKey) -> impl Iterator<Item = &Use> {
        self.all.iter().filter(move |one| one.within == Some(key))
    }

    /// The keyed nodes `key`'s own lines name.
    pub(crate) fn reads(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        self.reads.get(&key).into_iter().flatten().copied()
    }

    /// The keyed nodes `key`'s own lines name inside any span in `spans`.
    pub(crate) fn reads_in_spans(
        &self,
        key: NodeKey,
        spans: &[fair_lang_base::Span],
        span_of: impl Fn(NodeRef) -> fair_lang_base::Span,
    ) -> BTreeSet<NodeKey> {
        let mut out = BTreeSet::new();
        for one in self.all.iter().filter(|one| !one.declares) {
            let (Some(from), Some(to)) = (one.within, one.to) else {
                continue;
            };
            if from != key || from == to {
                continue;
            }
            let at = span_of(one.node);
            if spans
                .iter()
                .any(|s| s.file() == at.file() && at.start() >= s.start() && at.end() <= s.end())
            {
                out.insert(to);
            }
        }
        out
    }

    /// The keyed nodes whose own lines name `key`.
    pub(crate) fn readers(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        self.readers.get(&key).into_iter().flatten().copied()
    }

    /// `from` and every node it reads, through any number of reads.
    pub(crate) fn reached(&self, from: impl IntoIterator<Item = NodeKey>) -> BTreeSet<NodeKey> {
        closure(from, |key| self.reads(key).collect())
    }

    /// `from` and every node that reads it, through any number of reads.
    pub(crate) fn reaching(&self, from: impl IntoIterator<Item = NodeKey>) -> BTreeSet<NodeKey> {
        closure(from, |key| self.readers(key).collect())
    }
}

/// `from` and every key `step` leads to from one, through any number of steps.
fn closure(
    from: impl IntoIterator<Item = NodeKey>,
    step: impl Fn(NodeKey) -> Vec<NodeKey>,
) -> BTreeSet<NodeKey> {
    let mut out: BTreeSet<NodeKey> = from.into_iter().collect();
    let mut todo: Vec<NodeKey> = out.iter().copied().collect();
    while let Some(key) = todo.pop() {
        for next in step(key) {
            if out.insert(next) {
                todo.push(next);
            }
        }
    }
    out
}
