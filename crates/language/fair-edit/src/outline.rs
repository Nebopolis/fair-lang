//! The one index of where each node of a design's outline is written:
//! every node, keyed or not, with its span, what it stands under and its
//! place beside its kin, and the innermost node over a span. The names a
//! design writes and the facade's places both read it.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::num::NonZeroU32;

use fair_base::DesignPath;
use fair_lang_base::{FileId, Span};

use crate::keys::{KeyedRef, OutlinedNode, Sheet};
use fair_syntax::PartKind;

/// An index of spans by file that answers the innermost entry written over the
/// first byte of a span. When two entries start at the same byte, the narrower
/// entry is innermost; when two share both ends, the later-added entry wins.
#[derive(Clone, Debug)]
pub struct SpanIndex<T> {
    by_file: BTreeMap<FileId, Vec<(u32, u32, T)>>,
}

impl<T> Default for SpanIndex<T> {
    fn default() -> SpanIndex<T> {
        SpanIndex {
            by_file: BTreeMap::new(),
        }
    }
}

impl<T> SpanIndex<T> {
    /// Builds an index from `(span, item)` pairs.
    #[must_use]
    pub fn build(items: impl IntoIterator<Item = (Span, T)>) -> SpanIndex<T> {
        let mut by_file: BTreeMap<FileId, Vec<(u32, u32, T)>> = BTreeMap::new();
        for (span, item) in items {
            by_file
                .entry(span.file())
                .or_default()
                .push((span.start(), span.end(), item));
        }
        for list in by_file.values_mut() {
            list.sort_by_key(|(start, end, _)| (*start, Reverse(*end)));
        }
        SpanIndex { by_file }
    }

    /// The innermost entry written over the first byte of `span`, with the
    /// bytes it is written over.
    #[must_use]
    pub fn innermost(&self, span: Span) -> Option<(&T, Span)> {
        let list = self.by_file.get(&span.file())?;
        let at = span.start();
        let before = list.partition_point(|(start, ..)| *start <= at);
        let (start, end, item) = list[..before].iter().rev().find(|(_, end, _)| at < *end)?;
        Some((item, Span::between(span.file(), *start, *end)))
    }
}

/// A node of a design's outline as the index holds it.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct OutlineNode {
    /// Its kind.
    pub kind: PartKind,
    /// The bytes it is written over, the nodes under it included, where it
    /// was read.
    pub(crate) span: Option<Span>,
    /// Contiguous spans covering this node's own lines without crossing child
    /// outline nodes.
    pub(crate) own_spans: Box<[Span]>,
    /// The node it stands under, none at the top of its file.
    pub(crate) above: Option<KeyedRef>,
    /// Its place among the nodes of its kind that stand beside it.
    pub position: NonZeroU32,
}

/// Every node of a design's outline, keyed or not, built once from the
/// outline of each file.
#[derive(Clone, Debug, Default)]
pub struct NodeSpans {
    nodes: BTreeMap<KeyedRef, OutlineNode>,
    /// Each file's outline nodes in file order.
    by_file: BTreeMap<FileId, Vec<KeyedRef>>,
    /// Each file's nodes that were read, indexed for innermost lookup.
    spans: SpanIndex<KeyedRef>,
    /// The path of each file whose nodes it holds.
    paths: BTreeMap<FileId, DesignPath>,
}

/// A node the outline holds, with its file's path: only [`NodeSpans`]
/// gives one, so what it reads of the outline is there.
#[derive(Clone, Copy, Debug)]
pub struct OutlineAt<'o> {
    at: KeyedRef,
    node: &'o OutlineNode,
    file: &'o DesignPath,
    spans: &'o NodeSpans,
}

impl<'o> OutlineAt<'o> {
    /// The node.
    #[must_use]
    pub const fn at(self) -> KeyedRef {
        self.at
    }

    /// The node as the index holds it.
    #[must_use]
    pub const fn node(self) -> &'o OutlineNode {
        self.node
    }

    /// The path of its file.
    #[must_use]
    pub const fn file(self) -> &'o DesignPath {
        self.file
    }

    /// The bytes it spans in its file, where it parsed with a span.
    #[must_use]
    pub const fn span(self) -> Option<Span> {
        self.node.span
    }

    /// Contiguous spans covering this node's own lines without crossing child
    /// outline nodes.
    #[must_use]
    pub fn own_spans(self) -> &'o [Span] {
        &self.node.own_spans
    }

    /// The node it stands under, none at the top of its file.
    #[must_use]
    pub fn above(self) -> Option<OutlineAt<'o>> {
        self.spans.get(self.node.above?)
    }
}

impl NodeSpans {
    /// The index of the nodes of `sheets`.
    pub(crate) fn new<'s>(sheets: impl IntoIterator<Item = Sheet<'s>>) -> NodeSpans {
        let mut out = NodeSpans::default();
        let mut spanned = Vec::new();
        for sheet in sheets {
            out.paths.insert(sheet.id(), sheet.path.clone());
            out.level(&sheet.tops(), None, &mut spanned);
        }
        out.spans = SpanIndex::build(spanned);
        out
    }

    /// Puts `nodes`, which stand side by side under `above`, and the nodes
    /// under each.
    fn level(
        &mut self,
        nodes: &[OutlinedNode<'_>],
        above: Option<KeyedRef>,
        spanned: &mut Vec<(Span, KeyedRef)>,
    ) {
        let mut counts: BTreeMap<PartKind, NonZeroU32> = BTreeMap::new();
        for node in nodes {
            let kind = node.kind();
            let position = *counts
                .entry(kind)
                .and_modify(|count| *count = count.saturating_add(1))
                .or_insert(NonZeroU32::MIN);
            let span = node.extent();
            let own_spans = node.own_spans();
            let at = node.at();
            self.by_file.entry(at.file).or_default().push(at);
            self.nodes.insert(
                at,
                OutlineNode {
                    kind,
                    span,
                    own_spans,
                    above,
                    position,
                },
            );
            if let Some(span) = span {
                spanned.push((span, at));
            }
            self.level(&node.children(), Some(at), spanned);
        }
    }

    /// The node `node`, where the outline holds it.
    #[must_use]
    pub(crate) fn node(&self, node: KeyedRef) -> Option<&OutlineNode> {
        self.nodes.get(&node)
    }

    /// Every node held by the outline in `file`, in file order.
    pub(crate) fn in_file(&self, file: FileId) -> impl Iterator<Item = OutlineAt<'_>> {
        let refs = self.by_file.get(&file).map_or(&[][..], Vec::as_slice);
        refs.iter().filter_map(|&at| self.get(at))
    }

    /// The node `node` with its file, where the outline holds it.
    #[must_use]
    pub fn get(&self, node: KeyedRef) -> Option<OutlineAt<'_>> {
        Some(OutlineAt {
            at: node,
            node: self.nodes.get(&node)?,
            file: self.paths.get(&node.file)?,
            spans: self,
        })
    }

    /// The innermost node of the outline written over the first byte of
    /// `span`, with the bytes it is written over.
    #[must_use]
    pub fn innermost(&self, span: Span) -> Option<(OutlineAt<'_>, Span)> {
        let (node, over) = self.spans.innermost(span)?;
        Some((self.get(*node)?, over))
    }

    /// `node` and each node it stands under, the innermost first.
    pub(crate) fn up(&self, node: KeyedRef) -> impl Iterator<Item = KeyedRef> + '_ {
        std::iter::successors(Some(node), |at| self.nodes.get(at)?.above)
    }
}
