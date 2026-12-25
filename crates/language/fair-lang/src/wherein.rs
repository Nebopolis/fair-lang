//! Where a reader finds what a check says, sealed.

use std::fmt;

use fair_base::{DesignHome, Is, Located, NodePath, Word as _};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Is)]
#[is(on = Whereabouts)]
pub(crate) enum Where {
    /// A line of a design file, or the file as a whole, of the design at this home.
    #[is(built = "pub(crate)")]
    Design(Located, DesignHome),
    /// An item of std, by its path, which starts at std's own folder.
    #[is(built = "pub(crate)")]
    Std(NodePath),
}

/// Where a reader finds what a check says: a line of a design file, or an
/// item of std by its path.
#[derive(Clone, PartialOrd, Ord, Hash, Debug)]
pub struct Whereabouts(pub(crate) Where);

impl Whereabouts {
    /// Its line of a design file, none for std's item.
    #[must_use]
    pub(crate) fn as_design(&self) -> Option<&Located> {
        match &self.0 {
            Where::Design(at, _) => Some(at),
            Where::Std(_) => None,
        }
    }
}

impl fmt::Display for Whereabouts {
    /// A design file's line as [`Located`] shows it, under the design's folder
    /// where that is not the design folder, or the path of std's item.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Where::Design(at, home) => {
                if let Some(dir) = home.named_under() {
                    write!(f, "{}", dir.word())?;
                }
                at.fmt(f)
            }
            Where::Std(path) => path.fmt(f),
        }
    }
}
