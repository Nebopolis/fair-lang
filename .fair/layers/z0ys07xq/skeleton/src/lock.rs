//! An exclusive lock on a file, which the system releases when its holder
//! drops it or ends.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Read as _;
use std::os::unix::fs::FileExt as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use fair_form::{Json, Printout};

use crate::OsError;

/// How long a lock that waits sleeps between its tries.
const RETRY: Duration = Duration::from_millis(10);

/// An exclusive lock on a file, held until it drops or its process ends, so a holder that crashed leaves nothing stale.
#[derive(Debug)]
pub struct FileLock {
    file: File,
    path: PathBuf,
}

impl FileLock {
    /// Locks the file at `path`, creating it, and waits up to `wait` while another holder has it; `None` when it still does.
    ///
    /// # Errors
    /// The file cannot be made, opened or locked.
    pub fn take(path: &Path, wait: Duration) -> Result<Option<FileLock>, OsError> {
        todo!()
    }

    /// Writes `bytes` over what the file holds.
    fn write(&self, bytes: &[u8]) -> Result<(), OsError> {
        todo!()
    }

    /// Writes `record` as its JSON over what the file holds, the record the lock keeps for its holders.
    ///
    /// # Errors
    /// The record has no JSON form, or the write fails, which can leave the file cut short.
    pub fn write_record<T: serde::Serialize>(&self, record: &T) -> Result<(), OsError> {
        todo!()
    }

    /// Empties the record, so a reader with no lock finds none, as a released claim leaves it.
    ///
    /// # Errors
    /// The write fails.
    pub fn clear_record(&self) -> Result<(), OsError> {
        todo!()
    }

    /// The record [`FileLock::write_record`] wrote, none when the file holds none, as a lock just made holds.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the file cannot be read or its JSON is no such record.
    pub fn read_record<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, OsError> {
        todo!()
    }

    /// Whether a live holder holds an exclusive lock on `path`. Returns `false` when the file is absent or unlocked, without creating it.
    #[must_use]
    pub fn is_held(path: &Path) -> bool {
        todo!()
    }

    /// Whether a live holder holds an exclusive lock on `file`, a handle of the caller's own.
    fn is_file_held(file: &File) -> bool {
        todo!()
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_holds_a_lock_until_it_drops_whatever_copy_a_child_keeps() {
        todo!()
    }

    #[test]
    fn asking_whether_a_lock_is_held_leaves_it_free_whatever_copy_a_child_keeps() {
        todo!()
    }
}
