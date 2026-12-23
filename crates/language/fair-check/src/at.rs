//! Where a finding is, and how a reader places it.

use fair_lang_base::Span;
use fair_sema::model::Modelled;
use fair_syntax::NodeRef;

use crate::oblige::About;
use crate::within::Subject;

/// Where a finding is: a node and what within it, or the bytes a stage's
/// diagnostic points at, for a stage that names no node in its
/// diagnostics yet. Diagnostics of one code at the same bytes are one
/// finding that says what each says.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum FoundAt {
    /// A node, and what within it.
    Node(About),
    /// The bytes a stage's diagnostic points at.
    Staged(Span),
}

/// How a reader places what the checks found: the nodes of the model as
/// it places each, and the bytes a stage's diagnostic points at as `Q`.
pub trait PlacesOf<Q> {
    /// The place of the node `node`.
    fn node(&mut self, node: NodeRef) -> Q;
    /// The place of the bytes `span`.
    fn bytes(&mut self, span: Span) -> Q;
}

impl FoundAt {
    /// The bytes it is at in `model`, the model it was found in.
    pub(crate) fn span(&self, model: &Modelled) -> Span {
        match self {
            FoundAt::Node(about) => model.span(about.node),
            FoundAt::Staged(span) => *span,
        }
    }

    /// Its place, and what within it, as `places` places them.
    pub(crate) fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> (Q, Subject<Q>) {
        match self {
            FoundAt::Node(about) => (places.node(about.node), about.subject.placed(places)),
            FoundAt::Staged(span) => (places.bytes(*span), Subject::WHOLE),
        }
    }
}
