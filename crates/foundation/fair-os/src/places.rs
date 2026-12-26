//! The folders a process starts with, and a folder made for one use.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use crate::OsError;

/// The working, home and temporary folders of this process.
pub struct Places;

/// The folder the variable `name` gives when it is an absolute path, else `under` the home folder; none when neither is known.
fn user_dir(name: &str, under: &str) -> Option<PathBuf> {
    let given = std::env::var_os(name).map(PathBuf::from);
    given
        .filter(|path| path.is_absolute())
        .or_else(|| Places::home().map(|home| home.join(under)))
}

impl Places {
    /// The folder this process works in.
    ///
    /// # Errors
    /// The folder is gone or does not read.
    pub fn working() -> Result<PathBuf, OsError> {
        std::env::current_dir().map_err(|error| OsError::not_seen(PathBuf::from("."), error.kind()))
    }

    /// The home folder of this process's user; none when the system names none.
    #[must_use]
    pub fn home() -> Option<PathBuf> {
        std::env::home_dir()
    }

    /// The state folder of this process's user: `XDG_STATE_HOME` when set to an absolute path, else `$HOME/.local/state`; none when neither is known.
    #[must_use]
    pub fn state_dir() -> Option<PathBuf> {
        user_dir("XDG_STATE_HOME", ".local/state")
    }

    /// The configuration folder of this process's user: `XDG_CONFIG_HOME` when set to an absolute path, else `$HOME/.config`; none when neither is known.
    #[must_use]
    pub fn config_dir() -> Option<PathBuf> {
        user_dir("XDG_CONFIG_HOME", ".config")
    }

    /// The cache folder of this process's user, whose files may be removed at any time: `XDG_CACHE_HOME` when set to an absolute path, else `$HOME/.cache`; none when neither is known.
    #[must_use]
    pub fn cache_dir() -> Option<PathBuf> {
        user_dir("XDG_CACHE_HOME", ".cache")
    }

    /// The folder the system keeps temporary files in.
    #[must_use]
    pub fn temp() -> PathBuf {
        std::env::temp_dir()
    }

    /// Returns a per-user `0o700` directory `<temp>/<name>-<uid>`, creating it if absent and
    /// verifying that it is a real directory owned by the current effective UID (not a symlink or
    /// owned by another user).
    ///
    /// # Errors
    /// Returns an [`OsError`] if `name` is not a plain ASCII filename component, if the directory
    /// cannot be created, or if an existing entry is a symlink or owned by another user.
    pub fn user_temp_dir(name: &str) -> Result<PathBuf, OsError> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(OsError::not_written(
                PathBuf::from(name),
                ErrorKind::InvalidInput,
            ));
        }
        let uid = rustix::process::geteuid().as_raw();
        let dir = Self::temp().join(format!("{name}-{uid}"));
        let unwritten = |error: std::io::Error| OsError::not_written(dir.clone(), error.kind());
        let made = match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
            Err(error) => return Err(unwritten(error)),
        };
        let meta = fs::symlink_metadata(&dir).map_err(unwritten)?;
        if !meta.is_dir() || meta.uid() != uid {
            if made {
                let _ = fs::remove_dir(&dir);
            }
            return Err(OsError::foreign_folder(dir, uid));
        }
        if meta.mode() & 0o077 != 0 {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(unwritten)?;
        }
        Ok(dir)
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
        tempfile::tempdir()
            .map(Scratch)
            .map_err(|error| OsError::not_written(Places::temp(), error.kind()))
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_temp_dir_creates_uid_scoped_0700_dir_and_rejects_bad_names() {
        assert!(Places::user_temp_dir("").is_err());
        assert!(Places::user_temp_dir("../escape").is_err());
        assert!(Places::user_temp_dir("a/b").is_err());

        let name = format!("fair-os-places-test-{}", std::process::id());
        let dir = Places::user_temp_dir(&name).unwrap();
        let meta = fs::symlink_metadata(&dir).unwrap();
        assert!(meta.is_dir());
        assert_eq!(meta.mode() & 0o777, 0o700);
        assert_eq!(meta.uid(), rustix::process::geteuid().as_raw());
        // Calling a second time reuses the existing directory.
        assert_eq!(Places::user_temp_dir(&name).unwrap(), dir);
        let _ = fs::remove_dir(&dir);
    }
}
