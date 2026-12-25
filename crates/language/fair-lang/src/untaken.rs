//! Why the language takes none of the design text a writer wrote, sealed.

use fair_base::{DesignFile, DesignPath, NodeKey, RepoPath};

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Is)]
#[is(on = Untaken)]
pub(crate) enum Untake {
    /// These design files, by repository path, do not read.
    Unread(Vec<RepoPath>),
    /// Its ids table keys a node by these keys, which the design it was
    /// written over lacks, on nodes that design already keys.
    Unminted(Vec<NodeKey>),
}

/// Why the language takes none of the design text a writer wrote: design
/// files that do not read, or an ids table that keys a node the design
/// keys already by a key it lacks.
#[derive(Clone, Debug)]
pub struct Untaken(pub(crate) Untake);

impl Untaken {
    /// That the design files `paths` do not read.
    pub(crate) fn of_unread(paths: Vec<DesignPath>) -> Untaken {
        Untaken(Untake::Unread(
            (paths.into_iter())
                .map(|path| RepoPath::from(&DesignFile::fair(path)))
                .collect(),
        ))
    }

    /// That the ids table, as written or as the writer had it, does not read.
    pub(crate) fn of_unread_ids() -> Untaken {
        Untaken(Untake::Unread(vec![RepoPath::from(&DesignFile::IDS)]))
    }

    /// That the ids table keys nodes by `keys`, which the design lacks.
    pub(crate) const fn of_unminted(keys: Vec<NodeKey>) -> Untaken {
        Untaken(Untake::Unminted(keys))
    }

    /// The repository paths of the design files it names: those that do
    /// not read, or the ids table.
    #[must_use]
    pub fn paths(&self) -> Vec<RepoPath> {
        match &self.0 {
            Untake::Unread(paths) => paths.clone(),
            Untake::Unminted(_) => vec![RepoPath::from(&DesignFile::IDS)],
        }
    }
}

// Its words, each file and key cited.
fair_base::words!(Untaken(Untake): fair_base::Cited {
    Untake::Unread(paths) => [
        "the language takes no design file while one does not read: ",
        each(paths, ", ", |path| [cite(path)]),
    ],
    Untake::Unminted(keys) => [
        "the ids table keys a node the design keys already by a key it lacks: ",
        each(keys, ", ", |key| [cite(key)]),
    ],
});
