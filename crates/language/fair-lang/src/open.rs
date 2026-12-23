//! What kind of not-knowing an open item is, sealed.

use std::fmt;

use fair_base::Is;
use fair_check::Awaits;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Is)]
#[is(on = OpenKind)]
pub(crate) enum OpenAs {
    /// A value or a definition the design has not decided, `?`.
    #[is(built = "pub(crate)")]
    Hole,
    /// What an item of the checks waits on, held whole: a rule's debt is
    /// the item's place.
    #[is(built = "pub(crate)")]
    Awaits(Awaits),
}

/// What kind of not-knowing an open item is: a hole the design leaves, or
/// what an item of the checks waits on.
#[derive(Clone, PartialOrd, Ord, Hash, Debug)]
pub struct OpenKind(pub(crate) OpenAs);

impl fmt::Display for OpenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            OpenAs::Hole => f.write_str("hole"),
            OpenAs::Awaits(awaits) => write!(f, "{awaits}"),
        }
    }
}

impl OpenKind {
    /// Whether it is a hole.
    pub(crate) const fn is_hole(&self) -> bool {
        matches!(&self.0, OpenAs::Hole)
    }
}
