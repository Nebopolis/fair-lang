//! What the tables of a value stand on.

use std::fmt;
use std::sync::Arc;

use fair_lang_base::{Diagnosed, Diags};

/// What the tables of a value stand on: nothing, for the first value, or
/// the tables of `R`, a value shared by handle, which every table of this
/// one goes on from.
enum Base<R: ?Sized> {
    /// Nothing: the value's tables are the first layers.
    Ground,
    /// The value `R`, whose tables are read and never copied.
    Over(Arc<R>),
}

/// What the tables of a value stand on: the ground, or a value shared by handle.
pub struct TableBase<R: ?Sized>(Base<R>);

impl<R: ?Sized> TableBase<R> {
    /// Nothing: the value's tables are the first layers.
    #[must_use]
    pub const fn ground() -> TableBase<R> {
        todo!()
    }

    /// The value `root`, whose tables are read and never copied.
    #[must_use]
    pub fn of(root: Arc<R>) -> TableBase<R> {
        todo!()
    }

    /// The value it stands over, none for the ground.
    #[must_use]
    pub(crate) const fn over(&self) -> Option<&Arc<R>> {
        todo!()
    }
}

impl<R: ?Sized> Clone for TableBase<R> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<R: ?Sized> fmt::Debug for TableBase<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

// The value stood on folds its diagnostics where it is held, not in each value over it.
impl<R: ?Sized> Diagnosed for TableBase<R> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}
