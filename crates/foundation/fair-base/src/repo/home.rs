//! Where a design's folder sits in its repository.

use crate::{FolderPath, RepoDir};

/// Where a design's folder sits in its repository: the directory its
/// deliverables' paths are read from and written from, which no
/// deliverable's path lies in, and under which a finding names its files.
/// It is the design folder, at the repository's top, unless the loader is told
/// otherwise.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DesignHome(RepoDir);

impl Default for DesignHome {
    fn default() -> DesignHome {
        DesignHome(RepoDir::from(&FolderPath::top()))
    }
}

impl DesignHome {
    /// The design folder at `dir`, from the repository's top.
    #[must_use]
    pub const fn at(dir: RepoDir) -> DesignHome {
        DesignHome(dir)
    }

    /// Its directory.
    #[must_use]
    pub const fn dir(&self) -> &RepoDir {
        &self.0
    }

    /// The directory a finding names its files under; none for the design folder,
    /// whose files are named from the folder itself.
    #[must_use]
    pub fn named_under(&self) -> Option<&RepoDir> {
        (*self != DesignHome::default()).then_some(&self.0)
    }
}
