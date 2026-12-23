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
        let failed = |error: &std::io::Error| OsError::not_locked(path.to_path_buf(), error.kind());
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|error| failed(&error))?;
        let until = Instant::now().checked_add(wait);
        loop {
            match file.try_lock() {
                Ok(()) => {
                    return Ok(Some(FileLock {
                        file,
                        path: path.to_path_buf(),
                    }));
                }
                Err(TryLockError::WouldBlock)
                    if !wait.is_zero() && until.is_none_or(|u| Instant::now() < u) =>
                {
                    thread::sleep(RETRY);
                }
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(error)) => return Err(failed(&error)),
            }
        }
    }

    /// Writes `bytes` over what the file holds.
    fn write(&self, bytes: &[u8]) -> Result<(), OsError> {
        let failed = |error: std::io::Error| OsError::not_locked(self.path.clone(), error.kind());
        self.file.set_len(0).map_err(failed)?;
        self.file.write_all_at(bytes, 0).map_err(failed)
    }

    /// Writes `record` as its JSON over what the file holds, the record the lock keeps for its holders.
    ///
    /// # Errors
    /// The record has no JSON form, or the write fails, which can leave the file cut short.
    pub fn write_record<T: serde::Serialize>(&self, record: &T) -> Result<(), OsError> {
        let mut printed = Printout::of(&Json(record))
            .map_err(|error| OsError::not_locked(self.path.clone(), error.kind()))?;
        let mut text = Vec::new();
        printed
            .read_to_end(&mut text)
            .map_err(|error| OsError::not_locked(self.path.clone(), error.kind()))?;
        self.write(&text)
    }

    /// Empties the record, so a reader with no lock finds none, as a released claim leaves it.
    ///
    /// # Errors
    /// The write fails.
    pub fn clear_record(&self) -> Result<(), OsError> {
        self.write(b"")
    }

    /// The record [`FileLock::write_record`] wrote, none when the file holds none, as a lock just made holds.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the file cannot be read or its JSON is no such record.
    pub fn read_record<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, OsError> {
        crate::file::record_from_file(&self.file, &self.path)
    }

    /// Whether a live holder holds an exclusive lock on `path`. Returns `false` when the file is absent or unlocked, without creating it.
    #[must_use]
    pub fn is_held(path: &Path) -> bool {
        File::open(path).is_ok_and(|file| Self::is_file_held(&file))
    }

    /// Whether a live holder holds an exclusive lock on `file`, a handle of the caller's own.
    fn is_file_held(file: &File) -> bool {
        let held = matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock));
        // The lock taken to ask must not outlive the question in a forked child's copy, as in `drop`.
        let _ = file.unlock();
        held
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // A forked child holds a copy of the file until it execs, so closing ours alone can leave the lock held.
        let _ = self.file.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_holds_a_lock_until_it_drops_whatever_copy_a_child_keeps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("host.lock");
        assert!(!FileLock::is_held(&path));
        std::fs::write(&path, "999999999").unwrap();
        assert!(!FileLock::is_held(&path));
        let lock = FileLock::take(&path, Duration::ZERO).unwrap().unwrap();
        assert!(FileLock::is_held(&path));
        lock.write_record(&7u32).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"7");
        assert!(FileLock::take(&path, Duration::ZERO).unwrap().is_none());
        // The copy stands in for one a child process inherits until it execs.
        let copy = lock.file.try_clone().unwrap();
        drop(lock);
        assert!(!FileLock::is_held(&path));
        assert!(FileLock::take(&path, Duration::ZERO).unwrap().is_some());
        drop(copy);
    }

    #[test]
    fn asking_whether_a_lock_is_held_leaves_it_free_whatever_copy_a_child_keeps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("host.lock");
        std::fs::write(&path, "").unwrap();
        let asked = File::open(&path).unwrap();
        // The copy stands in for one a child process inherits until it execs.
        let copy = asked.try_clone().unwrap();
        assert!(!FileLock::is_file_held(&asked));
        drop(asked);
        assert!(FileLock::take(&path, Duration::ZERO).unwrap().is_some());
        drop(copy);
    }
}
