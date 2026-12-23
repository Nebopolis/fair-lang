//! The write half of the files pathway, and what changed since the previous revision.

use std::collections::BTreeMap;
use std::sync::Arc;

use fair_form::{Print, Printout, Sink};

use crate::{CrateWords, Failure, Files, RepoDir, RepoPath, Unreadable};

/// How one path changed since the previous revision.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PathChange {
    /// The path was not in the previous revision and is in this one.
    Added,
    /// The path was in the previous revision and holds new bytes in this one.
    Changed,
    /// The path was in the previous revision and is not in this one.
    Removed,
}

/// The paths that changed since the previous revision, each with how it changed.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct FileChanges(BTreeMap<RepoPath, PathChange>);

impl FileChanges {
    /// No changed paths.
    #[must_use]
    pub fn new() -> FileChanges {
        FileChanges(BTreeMap::new())
    }

    /// Records `change` at `path`.
    pub fn record(&mut self, path: RepoPath, change: PathChange) {
        self.0.insert(path, change);
    }

    /// Whether no path changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many paths changed.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// How `path` changed; none where it did not change.
    #[must_use]
    pub fn get(&self, path: &RepoPath) -> Option<PathChange> {
        self.0.get(path).copied()
    }

    /// Whether `path` changed.
    #[must_use]
    pub fn contains(&self, path: &RepoPath) -> bool {
        self.0.contains_key(path)
    }

    /// Each changed path and how it changed, in path order.
    pub fn iter(&self) -> impl Iterator<Item = (&RepoPath, PathChange)> {
        self.0.iter().map(|(path, change)| (path, *change))
    }

    /// Each changed path, in path order.
    pub fn paths(&self) -> impl Iterator<Item = &RepoPath> {
        self.0.keys()
    }

    /// Each path added since the previous revision, in path order.
    pub fn added(&self) -> impl Iterator<Item = &RepoPath> {
        self.0
            .iter()
            .filter_map(|(path, change)| (*change == PathChange::Added).then_some(path))
    }

    /// Each path changed since the previous revision, in path order.
    pub fn changed(&self) -> impl Iterator<Item = &RepoPath> {
        self.0
            .iter()
            .filter_map(|(path, change)| (*change == PathChange::Changed).then_some(path))
    }

    /// Each path removed since the previous revision, in path order.
    pub fn removed(&self) -> impl Iterator<Item = &RepoPath> {
        self.0
            .iter()
            .filter_map(|(path, change)| (*change == PathChange::Removed).then_some(path))
    }

    /// The changes under `dir`, keeping each path from the repository's top.
    #[must_use]
    pub fn within(&self, dir: &RepoDir) -> FileChanges {
        FileChanges(
            dir.within(&self.0)
                .map(|(path, change)| (path.clone(), *change))
                .collect(),
        )
    }
}

impl FromIterator<(RepoPath, PathChange)> for FileChanges {
    fn from_iter<I: IntoIterator<Item = (RepoPath, PathChange)>>(iter: I) -> FileChanges {
        FileChanges(iter.into_iter().collect())
    }
}

/// Whole-file writes and removals to apply on the [`FilesWrite`] pathway.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct FileWrites(BTreeMap<RepoPath, Option<Printout>>);

/// Why a value failed to print, as an [`std::io::ErrorKind`].
struct PrintFault(std::io::ErrorKind);

crate::words!(PrintFault: crate::Cited {
    PrintFault(kind) => [text(kind)],
});

impl FileWrites {
    /// No writes.
    #[must_use]
    pub fn new() -> FileWrites {
        FileWrites(BTreeMap::new())
    }

    /// Prints `value` whole for `path`.
    ///
    /// # Errors
    /// [`Unwritten`] when `value` does not print.
    pub fn write(
        &mut self,
        path: RepoPath,
        value: &(impl Print + ?Sized),
    ) -> Result<(), Unwritten> {
        let printed = Printout::of(value).map_err(|err| {
            Unwritten::unprintable(&path, crate::OwnWords::words(&PrintFault(err.kind())))
        })?;
        self.0.insert(path, Some(printed));
        Ok(())
    }

    /// Puts an already printed `value` whole at `path`.
    pub fn put(&mut self, path: RepoPath, value: Printout) {
        self.0.insert(path, Some(value));
    }

    /// Marks `path` for removal.
    pub fn remove(&mut self, path: RepoPath) {
        self.0.insert(path, None);
    }

    /// Whether no file is written or removed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many paths are written or removed.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Each path written or removed, in path order.
    pub fn paths(&self) -> impl Iterator<Item = &RepoPath> {
        self.0.keys()
    }

    /// Each path with its printed file, or none for a removal, in path order.
    pub fn entries(&self) -> impl Iterator<Item = (&RepoPath, Option<&Printout>)> {
        self.0.iter().map(|(path, file)| (path, file.as_ref()))
    }
}

/// The write half of the files pathway: applies whole-file writes and
/// removals and returns the next revision, whose [`Files::changes`] holds
/// what changed from this one.
pub trait FilesWrite: Files {
    /// The revision a write produces, which reads what was written and
    /// carries the changes since this one.
    type Next: Files;

    /// Writes each file in `writes` whole and removes each absent entry,
    /// returning the next revision with its [`FileChanges`].
    ///
    /// # Errors
    /// A file could not be printed, written or removed, or the revision
    /// could not be committed.
    fn write_files(&self, writes: &FileWrites) -> Result<Self::Next, Unwritten>;
}

/// A file that did not print, write or remove, or a write batch that did not
/// commit, with whose failure it is and the words of the crate that failed.
#[derive(Clone, Debug)]
pub struct Unwritten {
    at: Unwrite,
    source: Arc<CrateWords>,
}

/// What did not write, and whose failure that is.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Unwrite {
    /// A value did not print: the value's own fault.
    Unprintable(RepoPath),
    /// Writing a file failed: the writer's fault.
    File(RepoPath, Failure),
    /// Removing a file failed: the writer's fault.
    Remove(RepoPath, Failure),
    /// Committing the batch failed: the writer's fault.
    Commit(Failure),
}

impl Unwritten {
    /// The value for `path` did not print, as `source` says: the value's own fault.
    #[must_use]
    pub fn unprintable(path: &RepoPath, source: CrateWords) -> Unwritten {
        Unwritten {
            at: Unwrite::Unprintable(path.clone()),
            source: Arc::new(source),
        }
    }

    /// Writing `path` failed, with `failure` and `source`: the writer's fault.
    #[must_use]
    pub fn write(path: &RepoPath, failure: Failure, source: CrateWords) -> Unwritten {
        Unwritten {
            at: Unwrite::File(path.clone(), failure),
            source: Arc::new(source),
        }
    }

    /// Removing `path` failed, with `failure` and `source`: the writer's fault.
    #[must_use]
    pub fn remove(path: &RepoPath, failure: Failure, source: CrateWords) -> Unwritten {
        Unwritten {
            at: Unwrite::Remove(path.clone(), failure),
            source: Arc::new(source),
        }
    }

    /// Committing the batch of writes failed, with `failure` and `source`: the writer's fault.
    #[must_use]
    pub fn commit(failure: Failure, source: CrateWords) -> Unwritten {
        Unwritten {
            at: Unwrite::Commit(failure),
            source: Arc::new(source),
        }
    }

    /// The file at fault, when the value itself did not print; none when the writer failed.
    #[must_use]
    pub fn file(&self) -> Option<&RepoPath> {
        match &self.at {
            Unwrite::Unprintable(path) => Some(path),
            Unwrite::File(_, _) | Unwrite::Remove(_, _) | Unwrite::Commit(_) => None,
        }
    }
}

/// Whose failure a write error is.
impl crate::Fails for Unwritten {
    fn failure(&self) -> Failure {
        match &self.at {
            Unwrite::Unprintable(_) => Failure::INVALID,
            Unwrite::File(_, failure) | Unwrite::Remove(_, failure) | Unwrite::Commit(failure) => {
                *failure
            }
        }
    }
}

/// Two writes fail alike when they fail at the same place with the same failure kind.
impl PartialEq for Unwritten {
    fn eq(&self, other: &Unwritten) -> bool {
        self.at == other.at
    }
}

impl Eq for Unwritten {}

crate::error!(Unwritten: crate::Cited {
    Unwritten { at: Unwrite::Unprintable(path) | Unwrite::File(path, _), source } => [
        cite(path), " does not write: ", then(source),
    ],
    Unwritten { at: Unwrite::Remove(path, _), source } => [
        cite(path), " does not remove: ", then(source),
    ],
    Unwritten { at: Unwrite::Commit(_), source } => [
        "writes do not commit: ", then(source),
    ],
});

/// An in-memory revision of files implementing both [`Files`] and [`FilesWrite`],
/// carrying [`FileChanges`] across writes with no I/O.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct MemoryFiles {
    files: BTreeMap<RepoPath, Printout>,
    changes: Option<FileChanges>,
}

impl MemoryFiles {
    /// An empty revision with no files and no prior revision.
    #[must_use]
    pub fn new() -> MemoryFiles {
        MemoryFiles {
            files: BTreeMap::new(),
            changes: None,
        }
    }

    /// A revision seeded from literal path/text pairs, for tests and fixtures.
    #[cfg(feature = "fixtures")]
    #[must_use]
    pub fn from_texts<T: AsRef<str>>(
        files: impl IntoIterator<Item = (RepoPath, T)>,
    ) -> MemoryFiles {
        let mut out = BTreeMap::new();
        for (path, text) in files {
            if let Ok(printed) = Printout::of(&fair_form::Whole(text.as_ref().to_owned())) {
                out.insert(path, printed);
            }
        }
        MemoryFiles {
            files: out,
            changes: None,
        }
    }
}

impl Files for MemoryFiles {
    fn open(&self, path: &RepoPath, into: &mut Sink<'_>) -> Result<bool, Unreadable> {
        let Some(file) = self.files.get(path) else {
            return Ok(false);
        };
        file.open(into);
        Ok(true)
    }

    fn paths(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        Ok(dir
            .within(&self.files)
            .map(|(path, _)| path.clone())
            .collect())
    }

    fn is_file(&self, path: &RepoPath) -> Result<bool, Unreadable> {
        Ok(self.files.contains_key(path))
    }

    fn is_dir(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        Ok(dir.within(&self.files).next().is_some())
    }

    fn changes(&self) -> Option<&FileChanges> {
        self.changes.as_ref()
    }
}

impl FilesWrite for MemoryFiles {
    type Next = MemoryFiles;

    fn write_files(&self, writes: &FileWrites) -> Result<MemoryFiles, Unwritten> {
        let mut files = self.files.clone();
        let mut changes = FileChanges::new();
        for (path, file) in writes.entries() {
            match file {
                Some(printed) => {
                    let change = match files.get(path) {
                        None => Some(PathChange::Added),
                        Some(old) if old != printed => Some(PathChange::Changed),
                        Some(_) => None,
                    };
                    files.insert(path.clone(), printed.clone());
                    if let Some(change) = change {
                        changes.record(path.clone(), change);
                    }
                }
                None => {
                    if files.remove(path).is_some() {
                        changes.record(path.clone(), PathChange::Removed);
                    }
                }
            }
        }
        Ok(MemoryFiles {
            files,
            changes: Some(changes),
        })
    }
}
