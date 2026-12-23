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
        false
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
        Settled(Layered::start(base, at, |table: &Self| &table.0))
    }

    /// A new layer over this table, which it keeps.
    #[must_use]
    pub fn on(self) -> Self {
        Settled(self.0.on())
    }

    /// The nearest layer's fact at `node`.
    #[must_use]
    pub fn get(&self, node: NodeRef) -> Option<&V> {
        self.0.layers().find_map(|layer| layer.map.get(&node))
    }

    /// Every node the first kept layer holds, with its nearest fact: the
    /// first stage settles every node of its files, so this is each of them.
    pub fn iter(&self) -> impl Iterator<Item = (NodeRef, &V)> {
        let first = self.0.kept().last().into_iter();
        let nodes = first.flat_map(|layer| layer.map.keys().copied());
        nodes.filter_map(move |node| Some((node, self.get(node)?)))
    }

    /// Settles `node`, written at `at`, in the own layer. A node no layer
    /// holds, or whose nearest lower fact is open and the own layer does not
    /// hold, takes `value`. Any other settle stores what the fact it meets
    /// gives by [`Settles::twice`].
    pub fn settle(&mut self, node: NodeRef, value: V, at: Span)
    where
        V: Settles,
    {
        let stored = {
            let mut layers = self.0.layers();
            if let Some(met) = layers.next().and_then(|layer| layer.map.get(&node)) {
                met.twice(value, at)
            } else if let Some(met) = layers.find_map(|layer| layer.map.get(&node))
                && !met.open()
            {
                met.twice(value, at)
            } else {
                value
            }
        };
        self.0.own_mut().map.insert(node, stored);
    }
}

impl<V> Default for SettledLayer<V> {
    fn default() -> Self {
        SettledLayer {
            map: BTreeMap::new(),
        }
    }
}

impl<V> NoIds for SettledLayer<V> {}

impl<V> Default for Settled<V> {
    fn default() -> Self {
        Settled(Layered::default())
    }
}
