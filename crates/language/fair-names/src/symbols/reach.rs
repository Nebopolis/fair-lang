//! Whether another folder may name a symbol, sealed.

use fair_lang_base::Diagnosed;

/// Whether another folder may name a symbol.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum Vis {
    /// Only its own folder names it.
    Private,
    /// It is marked `pub`, or is a member of a node that is, or is std's.
    Exported,
}

impl Vis {
    /// Whether another folder may name it, decided for each.
    #[must_use]
    pub(crate) const fn is_exported(self) -> bool {
        match self {
            Vis::Exported => true,
            Vis::Private => false,
        }
    }
}
