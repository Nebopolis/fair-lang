//! A log of records, one JSON line each, appended to and read in order.

use std::fs::OpenOptions;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;

use fair_form::{Fault, Format, Json, JsonLine, Printout, Raw};
use serde::de::IgnoredAny;

use crate::file::Written;
use crate::{LinesOf, OsError, WholeFile as _};

/// A file of records, one JSON line each, oldest first. A torn last line, which a write cut short left, is ended by the next append, so it takes no whole line with it, and a read skips it.
pub trait LineLog {
    /// Appends `record` as one line, and gives the bytes it wrote.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the record has no JSON form or the file cannot be opened or written.
    fn append_line<T: serde::Serialize + ?Sized>(&self, record: &T) -> Result<usize, OsError>;

    /// Writes the file whole as the lines of `records`, and gives the bytes it wrote.
    ///
    /// # Errors
    /// As [`crate::WholeFile::write_whole`] says, and when a record has no JSON form.
    fn replace_lines<T: serde::Serialize>(&self, records: &[T]) -> Result<usize, OsError>;

    /// Each whole line's record, oldest first; none when there is no file.
    ///
    /// # Errors
    /// Returns an [`OsError`] when the file cannot be read or when a whole line is no such record.
    fn read_lines<T: serde::de::DeserializeOwned>(&self) -> Result<Vec<T>, OsError>;
}

impl LineLog for Path {
    fn append_line<T: serde::Serialize + ?Sized>(&self, record: &T) -> Result<usize, OsError> {
        todo!()
    }

    fn replace_lines<T: serde::Serialize>(&self, records: &[T]) -> Result<usize, OsError> {
        todo!()
    }

    fn read_lines<T: serde::de::DeserializeOwned>(&self) -> Result<Vec<T>, OsError> {
        todo!()
    }
}

/// A whole line of a log: a record, or a line a write cut short, which a later append ended.
enum LogLine<T> {
    Record(T),
    Torn,
}

impl<T: serde::de::DeserializeOwned> Format for LogLine<T> {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<LogLine<T>, Fault> {
        todo!()
    }
}

/// The line of `record` in the log at `path`, ended.
fn line_of<T: serde::Serialize + ?Sized>(path: &Path, record: &T) -> Result<Vec<u8>, OsError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_torn_line_is_ended_by_the_next_append_and_skipped_by_a_read() {
        todo!()
    }
}
