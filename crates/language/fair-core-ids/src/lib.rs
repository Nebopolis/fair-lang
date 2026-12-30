//! The language core's identity space: the ids the core's stages share
//! (`StageId`, minted only by their container), the tables keyed by them,
//! the facts settled once per layer at each written position (over a lower
//! layer's open fact only; any other second settle goes through
//! [`Settles::twice`]), and the ground a design's tables continue.
//!
//! A table in layers: each layer holds its own entries over the table it
//! continues, a lookup reads the layers nearest first, and the ids a layer
//! gives go on from the ids of the layers under it.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod ground;
mod settled;
mod stage_id;
mod stands_on;
#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;

use fair_lang_base::{Diagnosed, Diags};

pub use ground::Ground;
pub use settled::{Settled, Settles};
pub use stage_id::{MapStageId, MapStageIds, Mints, StageId, StagePart};
pub use stands_on::TableBase;

/// One layer's own entries of a table. A new layer over another continues
/// every space of ids the other gives ids in, so no two layers give one id.
/// A table that mints no ids implements [`NoIds`] instead of writing
/// [`after`](LayerEntries::after).
///
/// ```compile_fail
/// use fair_core_ids::LayerEntries;
///
/// #[derive(Default)]
/// struct MintsIds;
///
/// // Neither `after` nor `NoIds` is given, so this fails to compile.
/// impl LayerEntries for MintsIds {}
/// ```
pub trait LayerEntries: Default {
    /// The empty layer that goes on from `below`.
    #[must_use]
    fn after(below: &Self) -> Self;
}

/// A layer table whose own entries mint no ids, so a new layer over another
/// is the empty layer itself.
pub trait NoIds: Default {}

impl<T: NoIds> LayerEntries for T {
    fn after(_below: &Self) -> Self {
        Self::default()
    }
}

/// A layer whose entries are named by ids of `I`: it says which ids are
/// its own.
pub trait Owns<I> {
    /// Whether `id` names an entry of this layer, and not of one under it.
    fn holds(&self, id: I) -> bool;
}

/// A table that a value shared by handle holds: std's, which every design
/// laid over std holds a handle to.
trait SharedTable<T>: Send + Sync {
    /// The table.
    fn table(&self) -> &Layered<T>;
}

/// The table `inner` finds inside the value `at` finds in `root`.
struct At<R: ?Sized, S, T> {
    root: Arc<R>,
    select: fn(&R) -> &S,
    inner: fn(&S) -> &Layered<T>,
}

impl<R: ?Sized + Send + Sync, S, T: LayerEntries> SharedTable<T> for At<R, S, T> {
    fn table(&self) -> &Layered<T> {
        (self.inner)((self.select)(&self.root))
    }
}

/// What a layer stands on.
#[derive(Clone)]
enum Below<T> {
    /// Nothing: it is the first layer.
    Ground,
    /// The table of another value, read and never copied: std's, under a
    /// design. Its diagnostics are folded where it is held.
    Read(Arc<dyn SharedTable<T>>),
    /// The table of the stage before, which this one took and keeps. A
    /// clone shares it.
    Kept(Arc<Layered<T>>),
}

impl<T: fmt::Debug> fmt::Debug for Below<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Below::Ground => f.write_str("Ground"),
            Below::Read(_) => f.write_str("Read"),
            Below::Kept(below) => f.debug_tuple("Kept").field(below).finish(),
        }
    }
}

/// A table whose own layer stands over the layers it continues. A write
/// reaches the own layer only, and every lookup reads each layer once,
/// nearest first.
#[derive(Clone, Debug)]
pub struct Layered<T> {
    below: Below<T>,
    own: T,
}

impl<T: LayerEntries> Default for Layered<T> {
    fn default() -> Self {
        Layered {
            below: Below::Ground,
            own: T::default(),
        }
    }
}

impl<T: LayerEntries> Layered<T> {
    /// The first table of a value that stands on `base`: an empty layer
    /// over the table `inner` finds in the value `at` finds in `base`,
    /// which it holds a handle to and reads, or the first layer over the
    /// ground.
    #[must_use]
    pub fn start<R, S>(
        base: &TableBase<R>,
        at: fn(&R) -> &S,
        inner: fn(&S) -> &Layered<T>,
    ) -> Layered<T>
    where
        R: ?Sized + Send + Sync + 'static,
        S: 'static,
        T: 'static,
    {
        let Some(root) = base.over() else {
            return Layered::default();
        };
        let below = At {
            root: Arc::clone(root),
            select: at,
            inner,
        };
        let own = T::after(&below.table().own);
        Layered {
            below: Below::Read(Arc::new(below)),
            own,
        }
    }

    /// A new layer over this table, which it keeps.
    #[must_use]
    pub fn on(self) -> Layered<T> {
        Layered {
            own: T::after(&self.own),
            below: Below::Kept(Arc::new(self)),
        }
    }
}

impl<T> Layered<T> {
    /// The layer under this one.
    fn under(&self) -> Option<&Layered<T>> {
        match &self.below {
            Below::Ground => None,
            Below::Read(below) => Some(below.table()),
            Below::Kept(below) => Some(below),
        }
    }

    /// The own layer.
    #[must_use]
    pub const fn own(&self) -> &T {
        &self.own
    }

    /// The own layer, to add to it.
    pub const fn own_mut(&mut self) -> &mut T {
        &mut self.own
    }

    /// Every layer, nearest first.
    pub fn layers(&self) -> impl Iterator<Item = &T> {
        std::iter::successors(Some(self), |at| at.under()).map(|at| &at.own)
    }

    /// The layer under this one, where this value keeps it.
    fn kept_under(&self) -> Option<&Layered<T>> {
        match &self.below {
            Below::Kept(below) => Some(below),
            Below::Ground | Below::Read(_) => None,
        }
    }

    /// The layers this value holds, nearest first: its own and those of
    /// the stages it kept, and none it reads of another value.
    pub fn kept(&self) -> impl Iterator<Item = &T> {
        std::iter::successors(Some(self), |at| at.kept_under()).map(|at| &at.own)
    }

    /// The layer whose own entries `id` names: the first layer where none
    /// of the layers over it does.
    #[must_use]
    pub fn holding<I: Copy>(&self, id: I) -> &T
    where
        T: Owns<I>,
    {
        let mut at = self;
        while !at.own.holds(id) {
            match at.under() {
                Some(below) => at = below,
                None => break,
            }
        }
        &at.own
    }
}

impl<T: Diagnosed> Diagnosed for Layered<T> {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        self.kept().for_each(|layer| layer.diags(into));
    }
}
