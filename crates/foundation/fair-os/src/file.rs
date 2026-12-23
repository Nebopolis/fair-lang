//! A file written beside its path and moved into place, at once or later.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::unix::fs::FileExt as _;
use std::path::{Path, PathBuf};

use fair_form::{Format as _, Json, Print, Printout};
use tempfile::NamedTempFile;

use crate::OsError;

/// A file a reader at any moment finds whole: the old one or the new one.
pub trait WholeFile {
    /// Writes `value` printed to a part file beside it and moves that over it at once. Refuses to write through a symbolic link at the target path.
    ///
    /// # Errors
    /// The value does not print, or a write, a sync or the move fails, and the file is as it was.
    fn write_whole(&self, value: &dyn Print) -> Result<(), OsError>;

    /// Writes what `from` streams to a part file beside it and moves that over it at once, as a copy of a file the program never reads or a blob a filter writes out.
    ///
    /// # Errors
    /// A read, a write, a sync or the move fails.
    fn copy_whole(&self, from: &mut dyn io::Read) -> Result<(), OsError>;

    /// Writes an empty file whole, a marker whose presence is the fact it notes.
    ///
    /// # Errors
    /// A write, a sync or the move fails.
    fn mark(&self) -> Result<(), OsError> {
        self.write_whole(&Written(Vec::new()))
    }

    /// Sets the time of its file to now, as a build that judges by time reads it, when there is a file. Its bytes stay as they are.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the file cannot be opened or its time set.
    fn touch(&self) -> Result<(), OsError>;

    /// Writes `record` as its JSON, whole. A record with no JSON form, as one that holds a path that is no UTF-8, is not written.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the record has no JSON form, and as [`WholeFile::write_whole`] says.
    fn write_record<T: serde::Serialize + ?Sized>(&self, record: &T) -> Result<(), OsError>;

    /// The record [`WholeFile::write_record`] or [`crate::FileLock::write_record`] wrote, none when there is no file or it is empty.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the file cannot be read or its JSON is no such record.
    fn read_record<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, OsError>;
}

impl WholeFile for Path {
    fn write_record<T: serde::Serialize + ?Sized>(&self, record: &T) -> Result<(), OsError> {
        self.write_whole(&Json(record))
    }

    fn read_record<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, OsError> {
        record(self)
    }

    fn write_whole(&self, value: &dyn Print) -> Result<(), OsError> {
        PartFile::write(self, value)?.put()
    }

    fn copy_whole(&self, from: &mut dyn io::Read) -> Result<(), OsError> {
        part_with(self, |file| io::copy(from, file).map(drop))?.put()
    }

    fn touch(&self) -> Result<(), OsError> {
        let unwritten = |error: io::Error| OsError::not_written(self.to_path_buf(), error.kind());
        let file = match File::options().write(true).open(self) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(unwritten(error)),
        };
        file.set_modified(std::time::SystemTime::now())
            .map_err(unwritten)
    }
}

/// Bytes this crate made of what it writes, such as a log's lines, printed as they are.
pub(crate) struct Written(pub(crate) Vec<u8>);

impl Print for Written {
    fn print(&self, out: &mut fair_form::Printer<'_>) -> io::Result<()> {
        io::Write::write_all(out, &self.0)
    }
}

/// A part file beside `target`, which `write` writes, synced. Refuses to write through a symbolic link at `target`.
fn part_with(
    target: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<PartFile, OsError> {
    let unwritten =
        |error: &std::io::Error| OsError::not_written(target.to_path_buf(), error.kind());
    let old_mode = match fs::symlink_metadata(target) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(OsError::not_written(
                target.to_path_buf(),
                ErrorKind::InvalidInput,
            ));
        }
        Ok(meta) if meta.is_file() => Some(meta.permissions()),
        Ok(_) => None,
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(unwritten(&error)),
    };
    let path = target.to_path_buf();
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    // Made with the owner's mode alone, and removed if it is dropped before the move.
    let mut file = NamedTempFile::new_in(&dir).map_err(|error| unwritten(&error))?;
    if let Some(permissions) = old_mode {
        file.as_file()
            .set_permissions(permissions)
            .map_err(|error| unwritten(&error))?;
    }
    write(file.as_file_mut()).map_err(|error| unwritten(&error))?;
    file.as_file()
        .sync_all()
        .map_err(|error| unwritten(&error))?;
    Ok(PartFile { file, path, dir })
}

/// The record held in an already-open `file` (at `path` for error reporting) as its JSON; none when empty.
pub(crate) fn record_from_file<T: serde::de::DeserializeOwned>(
    file: &File,
    path: &Path,
) -> Result<Option<T>, OsError> {
    let unread = |kind| OsError::not_read(path.to_path_buf(), kind);
    let mut text = Vec::new();
    let mut buf = [0u8; 4096];
    let mut offset = 0u64;
    loop {
        let n = file
            .read_at(&mut buf, offset)
            .map_err(|error| unread(error.kind()))?;
        if n == 0 {
            break;
        }
        text.extend_from_slice(&buf[..n]);
        offset = offset.saturating_add(n as u64);
    }
    if text.is_empty() {
        return Ok(None);
    }
    (Json::read_bytes(&text))
        .map(|Json(record)| Some(record))
        .map_err(|fault| unread(fault.io_kind()))
}

/// The record the file at `path` holds as its JSON; none when there is no file or it is empty, as a lock just made or a claim released leaves it.
pub(crate) fn record<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, OsError> {
    let unread = |kind| OsError::not_read(path.to_path_buf(), kind);
    let text = match fs::read(path) {
        Ok(text) if text.is_empty() => return Ok(None),
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unread(error.kind())),
    };
    (Json::read_bytes(&text))
        .map(|Json(record)| Some(record))
        .map_err(|fault| unread(fault.io_kind()))
}

/// A file's new bytes, written whole beside it, which [`PartFile::put`] moves over it; dropped unput, it is removed.
#[derive(Debug)]
pub(crate) struct PartFile {
    file: NamedTempFile,
    path: PathBuf,
    dir: PathBuf,
}

impl PartFile {
    /// Writes `value` printed to a part file beside `target`, synced, with its mode, or for a new file the owner's alone, to be moved over it later. Refuses a symbolic link at `target`.
    pub(crate) fn write(target: &Path, value: &dyn Print) -> Result<PartFile, OsError> {
        let unwritten =
            |error: &std::io::Error| OsError::not_written(target.to_path_buf(), error.kind());
        let mut printed = Printout::of(value).map_err(|error| unwritten(&error))?;
        part_with(target, |file| io::copy(&mut printed, file).map(drop))
    }

    /// Moves it over its file, and syncs the directory that holds them.
    pub(crate) fn put(self) -> Result<(), OsError> {
        let PartFile { file, path, dir } = self;
        if let Err(error) = file.persist(&path) {
            return Err(OsError::not_written(path, error.error.kind()));
        }
        let synced = File::open(dir).and_then(|dir| dir.sync_all());
        synced.map_err(|error| OsError::not_synced(path, error.kind()))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    #[test]
    fn a_whole_write_keeps_the_files_mode_and_gives_a_new_file_the_owners_alone() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept");
        fs::write(&kept, "old").unwrap();
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o644)).unwrap();
        kept.write_whole(&Written(b"new".to_vec())).unwrap();
        let new = dir.path().join("new");
        new.write_whole(&Written(b"first".to_vec())).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            (fs::read(&kept).unwrap(), mode(&kept)),
            (b"new".to_vec(), 0o644)
        );
        assert_eq!(
            (fs::read(&new).unwrap(), mode(&new)),
            (b"first".to_vec(), 0o600)
        );
        // No part file is left beside them.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_part_file_changes_nothing_until_it_is_put_and_refuses_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, "old").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();

        let err = PartFile::write(&link, &Written(b"new".to_vec())).unwrap_err();
        assert_eq!(err.io_kind(), ErrorKind::InvalidInput);
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&file).unwrap(), b"old");

        let dropped = PartFile::write(&file, &Written(b"dropped".to_vec())).unwrap();
        let part = PartFile::write(&file, &Written(b"new".to_vec())).unwrap();
        drop(dropped);
        assert_eq!(fs::read(&file).unwrap(), b"old");
        part.put().unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        // Only the file and its link are left.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
