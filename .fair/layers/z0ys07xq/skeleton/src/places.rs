//! The folders a process starts with, and a folder made for one use.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use crate::OsError;

/// The working, home and temporary folders of this process.
pub struct Places;

impl Places {
    /// The folder this process works in.
    ///
    /// # Errors
    /// The folder is gone or does not read.
    pub fn working() -> Result<PathBuf, OsError> {
        todo!()
    }

    /// The home folder of this process's user; none when the system names none.
    #[must_use]
    pub fn home() -> Option<PathBuf> {
        todo!()
    }

    /// The state folder of this process's user: `XDG_STATE_HOME` when set to an absolute path, else `$HOME/.local/state`; none when neither is known.
    #[must_use]
    pub fn state_dir() -> Option<PathBuf> {
        todo!()
    }

    /// The configuration folder of this process's user: `XDG_CONFIG_HOME` when set to an absolute path, else `$HOME/.config`; none when neither is known.
    #[must_use]
    pub fn config_dir() -> Option<PathBuf> {
        todo!()
    }

    /// The folder the system keeps temporary files in.
    #[must_use]
    pub fn temp() -> PathBuf {
        todo!()
    }

    /// Returns a per-user `0o700` directory `<temp>/<name>-<uid>`, creating it if absent and
    /// verifying that it is a real directory owned by the current effective UID (not a symlink or
    /// owned by another user).
    ///
    /// # Errors
    /// Returns an [`OsError`] if `name` is not a plain ASCII filename component, if the directory
    /// cannot be created, or if an existing entry is a symlink or owned by another user.
    pub fn user_temp_dir(name: &str) -> Result<PathBuf, OsError> {
        todo!()
    }
}

/// A folder made for one use in the temporary folder, removed with all it holds when dropped.
#[derive(Debug)]
pub struct Scratch(tempfile::TempDir);

impl Scratch {
    /// A new, empty scratch folder.
    ///
    /// # Errors
    /// The folder cannot be made.
    pub fn new() -> Result<Scratch, OsError> {
        todo!()
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_temp_dir_creates_uid_scoped_0700_dir_and_rejects_bad_names() {
        todo!()
    }
}
