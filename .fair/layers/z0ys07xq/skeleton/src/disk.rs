//! What the disk holds at a path, and the moves, links and modes a caller
//! makes there.
//!
//! Links: the questions [`Disk::exists`], [`Disk::is_file`] and
//! [`Disk::is_folder`] follow a last link, as a reader of the path meets
//! it, so a link to a folder is a folder and a link to nothing is nothing.
//! [`Disk::list`] opens the folder at `path` (following a link at `path`
//! itself, returning each entry unfollowed). [`Disk::facts`] and
//! [`Disk::files_under`] read a path itself and follow no link: a link is a
//! link, and a walk never enters one.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use fair_base::Resolved;
use fair_form::{Format, Print};
use serde::{Deserialize, Serialize};

use crate::{Disk, OsError, Processes, Run, Runner as _, WholeFile as _};

/// One entry of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    path: PathBuf,
}

impl Entry {
    /// Its path: the folder's path joined with its name.
    #[must_use]
    pub fn path(&self) -> &Path {
        todo!()
    }

    /// Its name in the folder.
    #[must_use]
    pub fn name(&self) -> &OsStr {
        todo!()
    }
}

/// What the disk says of a path itself, read once, a last link not followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts {
    len: u64,
    mode: u32,
    modified: SystemTime,
    identity: (u64, u64),
    target: Option<PathBuf>,
}

impl Facts {
    /// Its length in bytes.
    #[must_use]
    pub fn len(&self) -> u64 {
        todo!()
    }

    /// Whether it holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Its permission bits.
    #[must_use]
    pub fn mode(&self) -> u32 {
        todo!()
    }

    /// When its bytes last changed.
    #[must_use]
    pub fn modified(&self) -> SystemTime {
        todo!()
    }

    /// Its device and inode, which tell two files at one path apart.
    #[must_use]
    pub fn identity(&self) -> (u64, u64) {
        todo!()
    }

    /// The path a link holds; none for anything but a link.
    #[must_use]
    pub fn target(&self) -> Option<&Path> {
        todo!()
    }
}

/// `result`, none where nothing is at `path`, else an error naming `path`.
fn there<T>(path: &Path, result: io::Result<T>) -> Result<Option<T>, OsError> {
    todo!()
}

impl Disk {
    /// Whether anything is at `path`, a last link followed. A path that does not read is not there.
    #[must_use]
    pub fn exists(path: &Path) -> bool {
        todo!()
    }

    /// Whether a file is at `path`, a last link followed. A path that does not read holds no file.
    #[must_use]
    pub fn is_file(path: &Path) -> bool {
        todo!()
    }

    /// Whether a file is at `path`, a last link followed, propagating non-`NotFound` OS errors such as permission denial.
    pub(crate) fn is_file_checked(path: &Path) -> Result<bool, OsError> {
        todo!()
    }

    /// Whether a folder is at `path`, a last link followed. A path that does not read holds no folder.
    #[must_use]
    pub fn is_folder(path: &Path) -> bool {
        todo!()
    }

    /// The entries of the folder at `path`; none when no folder is there.
    ///
    /// # Errors
    /// The folder is there and does not list.
    pub fn list(path: &Path) -> Result<Option<Vec<Entry>>, OsError> {
        todo!()
    }

    /// Each regular file under the folder at `root`, in order, entering no folder `skip` names and skipping symbolic links; none when nothing is at `root`.
    ///
    /// # Errors
    /// A folder under it does not list, as one removed during the walk.
    pub fn files_under(root: &Path, skip: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>, OsError> {
        todo!()
    }

    /// Whether a regular file lies under the folder at `root` whose path passes `keep`, stopping at the first found and entering no folder `skip` names and skipping symbolic links.
    ///
    /// # Errors
    /// A folder under it does not list, as one removed during the walk.
    pub(crate) fn has_file_under(
        root: &Path,
        skip: impl Fn(&Path) -> bool,
        keep: impl Fn(&Path) -> bool,
    ) -> Result<bool, OsError> {
        todo!()
    }

    /// Verifies that `target` lies inside `root` (with no `..` traversal) and that no existing
    /// path component strictly below `root` up to and including `target` is a symbolic link.
    ///
    /// # Errors
    /// Returns [`ErrorKind::InvalidInput`] if `target` escapes `root` or crosses a symbolic link,
    /// or the underlying I/O error if a component cannot be inspected.
    pub fn ensure_no_symlink_components(root: &Path, target: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// What is at `path` itself, a last link not followed; none when nothing is there.
    ///
    /// # Errors
    /// Something is there and does not read.
    pub fn facts(path: &Path) -> Result<Option<Facts>, OsError> {
        todo!()
    }

    /// `path` with each link and `..` resolved; none when nothing is there.
    ///
    /// # Errors
    /// A part of it does not read.
    pub fn resolved(path: &Path) -> Result<Option<Resolved>, OsError> {
        todo!()
    }

    /// `path` with each link and `..` resolved where it resolves, else as given.
    #[must_use]
    pub fn real(path: &Path) -> PathBuf {
        todo!()
    }

    /// Removes the file or link at `path`; nothing when none is there.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    pub fn remove_file(path: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Moves `from` to `to`, replacing a file there.
    ///
    /// # Errors
    /// The move fails.
    pub fn rename(from: &Path, to: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Makes `at` a symbolic link to `to`.
    ///
    /// # Errors
    /// The link cannot be made, as when something is at `at`.
    pub fn link(at: &Path, to: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Sets the permission bits of `path`.
    ///
    /// # Errors
    /// The bits cannot be set.
    pub fn set_mode(path: &Path, mode: u32) -> Result<(), OsError> {
        todo!()
    }

    /// Ensures a regular file at `path` has execute bits matching its read bits (falling back to
    /// `0o755` if no read bits are set). Does nothing for missing paths, symlinks, non-regular
    /// files, or files that already have any execute bit set.
    ///
    /// # Errors
    /// The file metadata cannot be read or permissions cannot be updated.
    pub fn ensure_executable(path: &Path) -> Result<bool, OsError> {
        todo!()
    }

    /// Calls `set_permissions` on the open descriptor when `path` is a non-executable regular file
    /// starting with `#!`.
    ///
    /// # Errors
    /// Metadata or bytes cannot be read or permissions cannot be updated.
    pub fn mark_shebang_executable(path: &Path) -> Result<bool, OsError> {
        todo!()
    }

    /// Formats Rust source text through `rustfmt --edition <edition> --emit stdout` via stdin/stdout.
    /// Returns `None` if `rustfmt` is unavailable, times out, or fails to parse/format.
    #[must_use]
    pub fn format_rust_source(source: &str, edition: &str) -> Option<String> {
        todo!()
    }

    fn format_rust_source_in(dir: Option<&Path>, source: &str, edition: &str) -> Option<String> {
        todo!()
    }

    /// Formats a single `.rs` file through `rustfmt`'s stdin/stdout mode so `rustfmt` never follows
    /// `mod child;` declarations to rewrite sibling files outside a task's write grant.
    pub fn format_rust_file(dir: &Path, abs: &Path) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::Disk;
    use crate::{Scratch, WholeFile as _};
    use fair_form::Whole;

    #[test]
    fn ensure_and_shebang_executable_set_bits_matching_read_bits() {
        todo!()
    }
}
