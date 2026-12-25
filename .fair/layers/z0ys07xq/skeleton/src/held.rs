//! A path this process holds while it lives, and the sweep of the paths a
//! holder that ended left.

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{FileLock, OsError, Pid};

/// Maximum byte length of a [`DirPrefix`] so `<prefix><6 random>.held-dir` fits Unix `NAME_MAX` (255).
const MAX_DIR_PREFIX: usize = 255 - 6 - ".held-dir".len();

/// Whether `text` is a valid held-directory prefix: non-empty ASCII printable filename component
/// (not `.` or `..`, no `/`, `\0`, or whitespace) within [`MAX_DIR_PREFIX`] bytes.
const fn is_dir_prefix(text: &str) -> bool {
    todo!()
}

/// Validated prefix for a held directory created by [`HeldPath::make_dir`]: a single ASCII
/// filename component bounded so `<prefix><random>.held-dir` fits Unix `NAME_MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DirPrefix(&'static str);

impl DirPrefix {
    /// A fixed directory prefix built at compile time through [`fair_base::fixed!`].
    ///
    /// # Panics
    /// When `value` is not 1..=240 ASCII filename characters without `/`.
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(value: &'static str) -> DirPrefix {
        todo!()
    }
}

impl fmt::Display for DirPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The lock in a folder that every claim, make, removal and sweep of a held path there takes, so a sweep never removes a lock file another process just claimed.
const FOLDER_LOCK: &str = "sweep.lock";

/// What a held path is, which its lock file's name carries, so a sweep and a drop remove it as what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    /// A file the holder makes at the path.
    File,
    /// A directory made for the holder.
    Dir,
}

impl Holds {
    /// The extension its lock file adds to the path.
    const fn extension(self) -> &'static str {
        todo!()
    }

    /// What the path beside a lock file of extension `extension` is, when it is a lock file.
    fn of(extension: &OsStr) -> Option<Holds> {
        todo!()
    }

    /// The lock file of `path`.
    fn lock(self, path: &Path) -> PathBuf {
        todo!()
    }

    /// Removes `path` as what it is; one that does not go is left for a later sweep.
    fn remove(self, path: &Path) {
        todo!()
    }
}

/// A path this process holds while it lives: a file the caller makes at it, or a directory made for it. Its lock file beside it, `<path>.held` for a file and `<path>.held-dir` for a directory, stays locked while the process lives, so a sweep tells the path of a holder that ended from a live one's. Dropping it removes the path and its lock file.
#[derive(Debug)]
pub struct HeldPath {
    path: PathBuf,
    holds: Holds,
    /// Let go after the path and its lock file are removed.
    lock: Option<FileLock>,
}

/// The folder that holds `path`.
fn folder_of(path: &Path) -> &Path {
    todo!()
}

/// Makes `folder` and takes its lock for a hold of `path`, waiting up to `wait`.
///
/// # Errors
/// The folder or its lock cannot be made, or another process keeps the lock past the wait, a refusal.
fn lock_folder(folder: &Path, path: &Path, wait: Duration) -> Result<FileLock, OsError> {
    todo!()
}

impl HeldPath {
    /// How long a claim, a make or a drop waits for its folder's lock.
    pub(crate) const WAIT: Duration = Duration::from_secs(10);

    /// Claims the file `path` for this process, taking over a path whose holder ended; the caller makes the file. None while another live process holds it.
    ///
    /// # Errors
    /// The folder or a lock file cannot be made or locked, or another process kept the folder's lock past ten seconds, which [`OsError::failure`] gives as a refusal.
    pub fn claim(path: &Path) -> Result<Option<HeldPath>, OsError> {
        todo!()
    }

    fn claim_within(path: &Path, wait: Duration) -> Result<Option<HeldPath>, OsError> {
        todo!()
    }

    /// A new directory in `folder`, its name `prefix` and a part no other path there has, held by this process.
    ///
    /// # Errors
    /// The folder, the directory or its lock file cannot be made or locked, or another process kept the folder's lock past ten seconds, a refusal.
    pub fn make_dir(folder: &Path, prefix: &DirPrefix) -> Result<HeldPath, OsError> {
        todo!()
    }

    /// Takes the lock file of `path`, holding what it is, and writes this process's pid in it; none while another process holds it. The caller holds the folder's lock.
    fn hold(path: PathBuf, holds: Holds) -> Result<Option<HeldPath>, OsError> {
        todo!()
    }

    /// Removes each path in `folder` whose holder ended, with its lock file. While another process holds the folder's lock it removes nothing and does not wait.
    pub fn sweep(folder: &Path) {
        todo!()
    }

    /// The path it holds.
    #[must_use]
    pub fn path(&self) -> &Path {
        todo!()
    }
}

impl Drop for HeldPath {
    fn drop(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_base::Fails as _;

    use super::*;

    /// A held file is claimed once, refused while its folder is busy, swept once its holder ends, and removed when it drops; a held directory likewise.
    #[test]
    fn a_held_path_stands_while_its_holder_lives_and_is_swept_after() {
        todo!()
    }

    /// `DirPrefix` rejects empty, traversal, slash, and overlong prefixes that would exceed `NAME_MAX` with `.held-dir`.
    #[test]
    fn dir_prefix_rejects_invalid_and_overlong_prefixes() {
        todo!()
    }
}
