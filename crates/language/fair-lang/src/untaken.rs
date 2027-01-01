//! Why the language takes none of the design text a writer wrote, sealed.

use fair_base::{DesignFile, DesignPath, RepoPath};

/// Why the language takes none of the design text a writer wrote: these
/// design files, by repository path, do not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untaken(Vec<RepoPath>);

impl Untaken {
    /// That the design files `paths` do not read.
    pub(crate) fn of_unread(paths: Vec<DesignPath>) -> Untaken {
        Untaken(
            (paths.into_iter())
                .map(|path| RepoPath::from(&DesignFile::fair(path)))
                .collect(),
        )
    }

    /// That the ids table, as written or as the writer had it, does not read.
    pub(crate) fn of_unread_ids() -> Untaken {
        Untaken(vec![RepoPath::from(&DesignFile::IDS)])
    }

    /// The repository paths of the design files it names.
    #[must_use]
    pub fn paths(&self) -> Vec<RepoPath> {
        self.0.clone()
    }
}

// Its words, each file cited.
fair_base::words!(Untaken: fair_base::Cited { Untaken(paths) => [
    "the language takes no design file while one does not read: ",
    each(paths, ", ", |path| [cite(path)]),
] });
