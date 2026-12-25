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
        todo!()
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
        todo!()
    }

    fn read_record<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, OsError> {
        todo!()
    }

    fn write_whole(&self, value: &dyn Print) -> Result<(), OsError> {
        todo!()
    }

    fn copy_whole(&self, from: &mut dyn io::Read) -> Result<(), OsError> {
        todo!()
    }

    fn touch(&self) -> Result<(), OsError> {
        todo!()
    }
}

/// Bytes this crate made of what it writes, such as a log's lines, printed as they are.
pub(crate) struct Written(pub(crate) Vec<u8>);

impl Print for Written {
    fn print(&self, out: &mut fair_form::Printer<'_>) -> io::Result<()> {
        todo!()
    }
}

/// A part file beside `target`, which `write` writes, synced. Refuses to write through a symbolic link at `target`.
fn part_with(
    target: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<PartFile, OsError> {
    todo!()
}

/// The record held in an already-open `file` (at `path` for error reporting) as its JSON; none when empty.
pub(crate) fn record_from_file<T: serde::de::DeserializeOwned>(
    file: &File,
    path: &Path,
) -> Result<Option<T>, OsError> {
    todo!()
}

/// The record the file at `path` holds as its JSON; none when there is no file or it is empty, as a lock just made or a claim released leaves it.
pub(crate) fn record<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, OsError> {
    todo!()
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
        todo!()
    }

    /// Moves it over its file, and syncs the directory that holds them.
    pub(crate) fn put(self) -> Result<(), OsError> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    #[test]
    fn a_whole_write_keeps_the_files_mode_and_gives_a_new_file_the_owners_alone() {
        todo!()
    }

    #[test]
    fn a_part_file_changes_nothing_until_it_is_put_and_refuses_a_link() {
        todo!()
    }
}
