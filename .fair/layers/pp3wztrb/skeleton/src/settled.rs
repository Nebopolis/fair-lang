//! The facts a stage settles once per layer at each written position, over a
//! lower layer's open fact only; any other second settle stores what
//! [`Settles::twice`] gives.

use std::collections::BTreeMap;

use fair_lang_base::{Diagnosed, Span};
use fair_syntax::NodeRef;

use crate::{Layered, NoIds, TableBase};

/// A fact a stage settles once per written position, with its own explicit
/// rule for a second settle.
///
/// ```compile_fail
/// use fair_core_ids::Settles;
///
/// struct Fact;
///
/// // `twice` has no default, so omitting a conflict policy fails to compile.
/// impl Settles for Fact {}
/// ```
pub trait Settles: Sized {
    /// Whether a layer above may settle this node again: names' occurrence
    /// that declaring left for a later stage. Closed by default.
    fn open(&self) -> bool {
        todo!()
    }

    /// What a node that holds this fact stores when it is settled again
    /// with `later`, written at `at`.
    #[must_use]
    fn twice(&self, later: Self, at: Span) -> Self;
}

/// One layer's own facts of a [`Settled`] table, by written node.
#[derive(Clone, Debug, Diagnosed)]
struct SettledLayer<V> {
    map: BTreeMap<NodeRef, V>,
}

/// The facts of one kind a stage settles, one per written node, in layers
/// over the stage below and over std's last layer.
#[derive(Clone, Debug, Diagnosed)]
pub struct Settled<V>(Layered<SettledLayer<V>>);

impl<V> Settled<V> {
    /// The first settled table of a value that stands on `base`: an empty
    /// layer over the table `at` finds in `base`, or the first layer over
    /// the ground.
    #[must_use]
    pub fn start<R>(base: &TableBase<R>, at: fn(&R) -> &Self) -> Self
    where
        R: ?Sized + Send + Sync + 'static,
        V: 'static,
    {
        todo!()
    }

    /// A new layer over this table, which it keeps.
    #[must_use]
    pub fn on(self) -> Self {
        todo!()
    }

    /// The nearest layer's fact at `node`.
    #[must_use]
    pub fn get(&self, node: NodeRef) -> Option<&V> {
        todo!()
    }

    /// Every node the first kept layer holds, with its nearest fact: the
    /// first stage settles every node of its files, so this is each of them.
    pub fn iter(&self) -> impl Iterator<Item = (NodeRef, &V)> {
        todo!()
    }

    /// Settles `node`, written at `at`, in the own layer. A node no layer
    /// holds, or whose nearest lower fact is open and the own layer does not
    /// hold, takes `value`. Any other settle stores what the fact it meets
    /// gives by [`Settles::twice`].
    pub fn settle(&mut self, node: NodeRef, value: V, at: Span)
    where
        V: Settles,
    {
        todo!()
    }
}

impl<V> Default for SettledLayer<V> {
    fn default() -> Self {
        todo!()
    }
}

impl<V> NoIds for SettledLayer<V> {}

impl<V> Default for Settled<V> {
    fn default() -> Self {
        todo!()
    }
}
