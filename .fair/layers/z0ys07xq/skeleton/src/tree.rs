//! A working tree on disk on the [`Files`] and [`FilesWrite`] pathway.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use fair_base::{
    DirName, Fails as _, Failure, FileChanges, FileWrites, Files, FilesWrite, OwnWords as _,
    PathChange, RepoDir, RepoPath, Sink, Spelt, Unreadable, Unwritten,
};

use crate::file::PartFile;
use crate::{Disk, OsError};

/// A working tree on disk that reads files through [`Files`] and applies
/// whole-file writes through [`FilesWrite`], carrying [`FileChanges`] across
/// writes.
#[derive(Clone, Debug)]
pub struct WorkingTree {
    root: Option<PathBuf>,
    mount: Option<(RepoDir, PathBuf)>,
    skip_dirs: Vec<RepoDir>,
    skip_names: Vec<DirName>,
    changes: Option<FileChanges>,
}

impl WorkingTree {
    /// A working tree rooted at `root` on disk.
    #[must_use]
    pub fn at(root: PathBuf) -> WorkingTree {
        todo!()
    }

    /// A working tree where paths under `prefix` map to `dir` on disk and
    /// paths outside `prefix` map to `root` when present.
    #[must_use]
    pub fn mounted(root: Option<PathBuf>, prefix: RepoDir, dir: PathBuf) -> WorkingTree {
        todo!()
    }

    /// Leaves `dirs` out when listing paths outside a mount.
    #[must_use]
    pub fn skip_dirs(mut self, dirs: impl IntoIterator<Item = RepoDir>) -> WorkingTree {
        todo!()
    }

    /// Leaves directories with any name in `names` out when listing paths
    /// outside a mount.
    #[must_use]
    pub fn skip_names(mut self, names: impl IntoIterator<Item = DirName>) -> WorkingTree {
        todo!()
    }

    /// Where `path` lives on disk along with its containing root or mount folder; none when it
    /// lies outside the mount and there is no root folder.
    fn on_disk_rooted(&self, path: &RepoPath) -> Option<(&Path, PathBuf)> {
        todo!()
    }

    /// Whether walking outside the mount leaves `dir` out.
    fn skips(&self, dir: &RepoDir) -> bool {
        todo!()
    }

    /// Lists paths under `dir` outside the mount.
    fn outside(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        todo!()
    }

    /// Whether a file lies under `dir` outside the mount.
    fn has_outside(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        todo!()
    }
}

/// Walks `dir` on disk as `at`, recording each file's repository path in `out`
/// and entering no folder `skips` names.
fn walk(
    dir: &Path,
    at: &RepoDir,
    skips: &dyn Fn(&Path, &RepoDir) -> bool,
    out: &mut BTreeSet<RepoPath>,
) -> Result<(), OsError> {
    todo!()
}

/// Whether `dir` on disk as `at` holds a file with a valid repository path, stopping at the first found.
fn has_under(
    dir: &Path,
    at: &RepoDir,
    skips: &dyn Fn(&Path, &RepoDir) -> bool,
) -> Result<bool, OsError> {
    todo!()
}

/// Why the disk did not read or write a file at a path the error cites.
struct DiskIo(ErrorKind);

fair_base::words!(DiskIo: fair_base::Cited {
    DiskIo(kind) => [text(kind)],
});

/// A path had no backing directory in a mounted tree without a root.
struct NoRoot;

fair_base::words!(NoRoot: fair_base::Cited {
    NoRoot => ["no backing folder"],
});

impl Files for WorkingTree {
    fn open(&self, path: &RepoPath, into: &mut Sink<'_>) -> Result<bool, Unreadable> {
        todo!()
    }

    fn paths(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        todo!()
    }

    fn is_file(&self, path: &RepoPath) -> Result<bool, Unreadable> {
        todo!()
    }

    fn is_dir(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        todo!()
    }

    fn changes(&self) -> Option<&FileChanges> {
        todo!()
    }
}

/// Directories created while staging a batch of writes, removed innermost-first
/// if staging fails before commit.
#[derive(Default)]
struct NewDirs(Vec<PathBuf>);

impl NewDirs {
    /// Creates `dir` and any missing ancestors, recording newly created
    /// directories for rollback on drop unless [`NewDirs::keep`] is called.
    fn make(&mut self, dir: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Commits the created directories so drop leaves them in place.
    fn keep(&mut self) {
        todo!()
    }
}

impl Drop for NewDirs {
    fn drop(&mut self) {
        todo!()
    }
}

impl FilesWrite for WorkingTree {
    type Next = WorkingTree;

    fn write_files(&self, writes: &FileWrites) -> Result<WorkingTree, Unwritten> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_base::FilesAs as _;
    use fair_form::{Format, Print, Printer, Raw};

    use super::*;
    use crate::file::WholeFile as _;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Text(String);

    impl Format for Text {
        type Fault = fair_form::Fault;

        fn read(raw: Raw<'_>) -> Result<Text, fair_form::Fault> {
            todo!()
        }
    }

    impl Print for Text {
        fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
            todo!()
        }
    }

    #[test]
    fn write_files_reports_added_changed_and_removed_and_reads_back() {
        todo!()
    }

    #[test]
    fn mounted_tree_remaps_prefix_and_skips_configured_outside_dirs() {
        todo!()
    }
}
