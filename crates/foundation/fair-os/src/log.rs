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
        let unwritten = |error: &std::io::Error| OsError::unwritten(self, error);
        let mut line = line_of(self, record)?;
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(self)
            .map_err(|error| unwritten(&error))?;
        let end = file
            .seek(SeekFrom::End(0))
            .map_err(|error| unwritten(&error))?;
        if end > 0 {
            let mut last = [0u8];
            (file
                .seek(SeekFrom::End(-1))
                .and_then(|_| file.read_exact(&mut last)))
            .map_err(|error| unwritten(&error))?;
            if last != *b"\n" {
                line.insert(0, b'\n');
            }
        }
        file.write_all(&line).map_err(|error| unwritten(&error))?;
        Ok(line.len())
    }

    fn replace_lines<T: serde::Serialize>(&self, records: &[T]) -> Result<usize, OsError> {
        let mut text = Vec::new();
        for record in records {
            text.extend(line_of(self, record)?);
        }
        let wrote = text.len();
        self.write_whole(&Written(text))?;
        Ok(wrote)
    }

    fn read_lines<T: serde::de::DeserializeOwned>(&self) -> Result<Vec<T>, OsError> {
        let unread = |error: std::io::Error| OsError::not_read(self.to_path_buf(), error.kind());
        let Some(mut lines) = LinesOf::of_file(self).map_err(unread)? else {
            return Ok(Vec::new());
        };
        let mut records = Vec::new();
        let mut at = 0;
        while let Some(line) = lines.next_as::<LogLine<T>>().map_err(unread)? {
            at += 1;
            match line {
                Ok(LogLine::Record(record)) => records.push(record),
                Ok(LogLine::Torn) => {}
                Err(fault) => {
                    return Err(OsError::line_not_read(self.to_path_buf(), at, fault));
                }
            }
        }
        Ok(records)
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
        match Json::<IgnoredAny>::read_bytes(raw.bytes()) {
            Err(fault) if fault.torn() => Ok(LogLine::Torn),
            Err(fault) => Err(fault),
            Ok(_) => Json::read_bytes(raw.bytes()).map(|Json(record)| LogLine::Record(record)),
        }
    }
}

/// The line of `record` in the log at `path`, ended.
fn line_of<T: serde::Serialize + ?Sized>(path: &Path, record: &T) -> Result<Vec<u8>, OsError> {
    let mut printed = Printout::of(&JsonLine(record))
        .map_err(|error| OsError::not_written(path.to_path_buf(), error.kind()))?;
    let mut line = Vec::new();
    printed
        .read_to_end(&mut line)
        .map_err(|error| OsError::not_written(path.to_path_buf(), error.kind()))?;
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_torn_line_is_ended_by_the_next_append_and_skipped_by_a_read() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("events.jsonl");
        log.append_line(&1u32).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(b"[1, 2")
            .unwrap();
        log.append_line(&2u32).unwrap();
        assert_eq!(log.read_lines::<u32>().unwrap(), [1, 2]);
    }
}
