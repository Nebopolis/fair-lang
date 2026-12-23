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
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_DIR_PREFIX {
        return false;
    }
    if matches!(bytes, [b'.'] | [b'.', b'.']) {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if !byte.is_ascii_graphic() || byte == b'/' {
            return false;
        }
        at += 1;
    }
    true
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
        assert!(
            is_dir_prefix(value),
            "a held directory prefix is 1..=240 ASCII filename characters without `/`"
        );
        DirPrefix(value)
    }
}

impl fmt::Display for DirPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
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
        match self {
            Holds::File => "held",
            Holds::Dir => "held-dir",
        }
    }

    /// What the path beside a lock file of extension `extension` is, when it is a lock file.
    fn of(extension: &OsStr) -> Option<Holds> {
        [Holds::File, Holds::Dir]
            .into_iter()
            .find(|holds| extension == holds.extension())
    }

    /// The lock file of `path`.
    fn lock(self, path: &Path) -> PathBuf {
        let mut lock = path.as_os_str().to_owned();
        lock.push(".");
        lock.push(self.extension());
        PathBuf::from(lock)
    }

    /// Removes `path` as what it is; one that does not go is left for a later sweep.
    fn remove(self, path: &Path) {
        let _ = match self {
            Holds::File => fs::remove_file(path),
            Holds::Dir => fs::remove_dir_all(path),
        };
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
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

/// Makes `folder` and takes its lock for a hold of `path`, waiting up to `wait`.
///
/// # Errors
/// The folder or its lock cannot be made, or another process keeps the lock past the wait, a refusal.
fn lock_folder(folder: &Path, path: &Path, wait: Duration) -> Result<FileLock, OsError> {
    fs::create_dir_all(folder)
        .map_err(|err| OsError::not_written(folder.to_path_buf(), err.kind()))?;
    let lock = folder.join(FOLDER_LOCK);
    match FileLock::take(&lock, wait)? {
        Some(taken) => Ok(taken),
        None => Err(OsError::busy(lock, path.to_path_buf())),
    }
}

impl HeldPath {
    /// How long a claim, a make or a drop waits for its folder's lock.
    pub(crate) const WAIT: Duration = Duration::from_secs(10);

    /// Claims the file `path` for this process, taking over a path whose holder ended; the caller makes the file. None while another live process holds it.
    ///
    /// # Errors
    /// The folder or a lock file cannot be made or locked, or another process kept the folder's lock past ten seconds, which [`OsError::failure`] gives as a refusal.
    pub fn claim(path: &Path) -> Result<Option<HeldPath>, OsError> {
        HeldPath::claim_within(path, HeldPath::WAIT)
    }

    fn claim_within(path: &Path, wait: Duration) -> Result<Option<HeldPath>, OsError> {
        let normalized: PathBuf = path.components().collect();
        let _folder = lock_folder(folder_of(&normalized), &normalized, wait)?;
        HeldPath::hold(normalized, Holds::File)
    }

    /// A new directory in `folder`, its name `prefix` and a part no other path there has, held by this process.
    ///
    /// # Errors
    /// The folder, the directory or its lock file cannot be made or locked, or another process kept the folder's lock past ten seconds, a refusal.
    pub fn make_dir(folder: &Path, prefix: &DirPrefix) -> Result<HeldPath, OsError> {
        let _folder = lock_folder(folder, folder, HeldPath::WAIT)?;
        let made = (tempfile::Builder::new().prefix(prefix.0).tempdir_in(folder))
            .map_err(|err| OsError::not_written(folder.to_path_buf(), err.kind()))?;
        let dir = made.path().to_path_buf();
        let lock = Holds::Dir.lock(&dir);
        let held = HeldPath::hold(dir, Holds::Dir)?
            .ok_or_else(|| OsError::not_locked(lock, std::io::ErrorKind::WouldBlock))?;
        let _ = made.keep();
        Ok(held)
    }

    /// Takes the lock file of `path`, holding what it is, and writes this process's pid in it; none while another process holds it. The caller holds the folder's lock.
    fn hold(path: PathBuf, holds: Holds) -> Result<Option<HeldPath>, OsError> {
        let Some(lock) = FileLock::take(&holds.lock(&path), Duration::ZERO)? else {
            return Ok(None);
        };
        lock.write_record(&Pid::this())?;
        Ok(Some(HeldPath {
            path,
            holds,
            lock: Some(lock),
        }))
    }

    /// Removes each path in `folder` whose holder ended, with its lock file. While another process holds the folder's lock it removes nothing and does not wait.
    pub fn sweep(folder: &Path) {
        let Ok(Some(_folder)) = FileLock::take(&folder.join(FOLDER_LOCK), Duration::ZERO) else {
            return;
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for lock in entries.filter_map(|entry| Some(entry.ok()?.path())) {
            let Some(holds) = lock.extension().and_then(Holds::of) else {
                continue;
            };
            if let Ok(Some(ended)) = FileLock::take(&lock, Duration::ZERO) {
                holds.remove(&lock.with_extension(""));
                let _ = fs::remove_file(&lock);
                drop(ended);
            }
        }
    }

    /// The path it holds.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for HeldPath {
    fn drop(&mut self) {
        let folder = FileLock::take(&folder_of(&self.path).join(FOLDER_LOCK), HeldPath::WAIT);
        // When another process keeps the folder's lock past the wait, or locking fails, the path stays for a later sweep, since removing it unserialized could undo another process's claim.
        if matches!(folder, Ok(Some(_))) {
            self.holds.remove(&self.path);
            let _ = fs::remove_file(self.holds.lock(&self.path));
        }
        drop(self.lock.take());
    }
}

#[cfg(test)]
mod tests {
    use fair_base::Fails as _;

    use super::*;

    /// A held file is claimed once, refused while its folder is busy, swept once its holder ends, and removed when it drops; a held directory likewise.
    #[test]
    fn a_held_path_stands_while_its_holder_lives_and_is_swept_after() {
        let folder = tempfile::tempdir().unwrap();
        let live = folder.path().join("supervisor-a.json");
        let owner = HeldPath::claim(&live)
            .unwrap()
            .expect("a free path is claimed");
        fs::write(&live, "[]").unwrap();
        assert!(HeldPath::claim(&live).unwrap().is_none());
        // A holder that ended leaves its file, its directory and lock files no one holds.
        let ended = folder.path().join("0a1b2c3d4e5f6a7b.sock");
        fs::write(&ended, "").unwrap();
        fs::write(Holds::File.lock(&ended), "1").unwrap();
        let ended_dir = folder.path().join("open-ended");
        fs::create_dir(&ended_dir).unwrap();
        fs::write(Holds::Dir.lock(&ended_dir), "1").unwrap();
        let made =
            HeldPath::make_dir(folder.path(), &fair_base::fixed!(DirPrefix, "open-")).unwrap();
        // A folder's lock someone else holds makes a sweep skip, not wait, and a claim busy once its wait runs out.
        let other = FileLock::take(&folder.path().join(FOLDER_LOCK), Duration::ZERO).unwrap();
        HeldPath::sweep(folder.path());
        assert!(ended.exists() && ended_dir.exists());
        let next = folder.path().join("supervisor-b.json");
        let busy = HeldPath::claim_within(&next, Duration::ZERO).unwrap_err();
        assert!(busy.failure() == fair_base::Failure::REFUSED && busy.path() == next);
        drop(other);
        HeldPath::sweep(folder.path());
        assert!(!ended.exists() && !ended_dir.exists());
        assert!(live.exists() && made.path().is_dir());
        let dir = made.path().to_path_buf();
        drop((owner, made));
        assert!(!live.exists() && !dir.exists());
    }

    /// `DirPrefix` rejects empty, traversal, slash, and overlong prefixes that would exceed `NAME_MAX` with `.held-dir`.
    #[test]
    fn dir_prefix_rejects_invalid_and_overlong_prefixes() {
        assert_eq!(fair_base::fixed!(DirPrefix, "open-").to_string(), "open-");
        assert!(is_dir_prefix("open-"));
        assert!(!is_dir_prefix(""));
        assert!(!is_dir_prefix("."));
        assert!(!is_dir_prefix(".."));
        assert!(!is_dir_prefix("a/b"));
        assert!(is_dir_prefix(&"a".repeat(MAX_DIR_PREFIX)));
        assert!(!is_dir_prefix(&"a".repeat(MAX_DIR_PREFIX + 1)));
    }
}
