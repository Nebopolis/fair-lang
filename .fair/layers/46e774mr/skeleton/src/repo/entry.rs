//! A file or a folder of a repository.

use std::collections::BTreeSet;

use crate::{Files, Leaf, NamedPath, RepoDir, RepoPath, Unreadable, Variants};

/// A file or a folder of a repository: what a unit writes. Shown, saved and
/// sent as its payload's own text, a file's path or a folder's, which is empty
/// or ends in `/`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, Variants)]
#[variants(spelled(untagged, what = "file or folder"))]
pub enum RepoEntry {
    /// One file: one the files hold, or the place of one they do not.
    File(RepoPath),
    /// A folder, and every file under it.
    Dir(RepoDir),
}

impl RepoEntry {
    /// The file it is, when it is one.
    #[must_use]
    pub fn as_file(&self) -> Option<&RepoPath> {
        todo!()
    }

    /// Whether it is the file `path`, or a folder `path` lies under.
    #[must_use]
    pub fn covers(&self, path: &RepoPath) -> bool {
        todo!()
    }

    /// Whether `paths` holds a path this entry covers.
    #[must_use]
    pub fn covers_any(&self, paths: &BTreeSet<RepoPath>) -> bool {
        todo!()
    }

    /// Whether it lies in `folder`: a file in it, or the folder itself or
    /// one under it.
    #[must_use]
    pub fn lies_in(&self, folder: &RepoDir) -> bool {
        todo!()
    }

    /// The files of `files` it stands for: a folder's files, or the file itself when `files` hold it.
    ///
    /// # Errors
    /// The files do not read or list.
    pub fn files_in(&self, files: &dyn Files) -> Result<Vec<RepoPath>, Unreadable> {
        todo!()
    }

    /// Whether `files` hold it: a file there, or a folder there.
    ///
    /// # Errors
    /// The files do not read or list.
    pub fn held_in(&self, files: &dyn Files) -> Result<bool, Unreadable> {
        todo!()
    }
}

impl NamedPath {
    /// Whether it names `entry`: the same file, a folder above it, or a
    /// place in the folder or the folder itself.
    #[must_use]
    pub fn names(&self, entry: &RepoEntry) -> bool {
        todo!()
    }
}

/// An indexed set of [`RepoEntry`] values: files sit in a `BTreeSet` and
/// folders in a `BTreeSet`, so testing whether any entry covers a path avoids
/// scanning every file entry.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct EntrySet {
    files: BTreeSet<RepoPath>,
    dirs: BTreeSet<RepoDir>,
}

impl EntrySet {
    /// Adds `entry` to this set.
    pub fn insert(&mut self, entry: &RepoEntry) {
        todo!()
    }

    /// Whether any entry in this set covers `path`: `path` itself or a folder
    /// `path` lies under.
    #[must_use]
    pub fn covers(&self, path: &RepoPath) -> bool {
        todo!()
    }
}

impl<'a> Extend<&'a RepoEntry> for EntrySet {
    fn extend<I: IntoIterator<Item = &'a RepoEntry>>(&mut self, iter: I) {
        todo!()
    }
}
