//! What each keyed node of a design names. Every name written in the
//! design's own files that names a symbol is placed in the innermost keyed
//! node written over it, beside the keyed node that declares the symbol.
//! The views and the design tool's reads read names only here.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Located, Name, NodeKey};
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
        todo!()
    }

    /// The node of the declaration or line the keyed node `key` is.
    pub(crate) fn node(&self, key: NodeKey) -> Option<NodeRef> {
        todo!()
    }

    /// The keyed node whose declaration or line is at `node`.
    pub(crate) fn keyed(&self, node: NodeRef) -> Option<NodeKey> {
        todo!()
    }

    /// Every name, in file order.
    pub(crate) fn all(&self) -> &[Use] {
        todo!()
    }

    /// Every name of the declaration at `node`, its declaration included.
    pub(crate) fn of(&self, node: NodeRef) -> impl Iterator<Item = &Use> {
        todo!()
    }

    /// The names written in the node `key`'s own lines, the nodes under it
    /// left out.
    pub(crate) fn within(&self, key: NodeKey) -> impl Iterator<Item = &Use> {
        todo!()
    }

    /// The keyed nodes `key`'s own lines name.
    pub(crate) fn reads(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        todo!()
    }

    /// The keyed nodes `key`'s own lines name inside any span in `spans`.
    pub(crate) fn reads_in_spans(
        &self,
        key: NodeKey,
        spans: &[fair_lang_base::Span],
        span_of: impl Fn(NodeRef) -> fair_lang_base::Span,
    ) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// The keyed nodes whose own lines name `key`.
    pub(crate) fn readers(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        todo!()
    }

    /// `from` and every node it reads, through any number of reads.
    pub(crate) fn reached(&self, from: impl IntoIterator<Item = NodeKey>) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// `from` and every node that reads it, through any number of reads.
    pub(crate) fn reaching(&self, from: impl IntoIterator<Item = NodeKey>) -> BTreeSet<NodeKey> {
        todo!()
    }
}

/// `from` and every key `step` leads to from one, through any number of steps.
fn closure(
    from: impl IntoIterator<Item = NodeKey>,
    step: impl Fn(NodeKey) -> Vec<NodeKey>,
) -> BTreeSet<NodeKey> {
    todo!()
}
