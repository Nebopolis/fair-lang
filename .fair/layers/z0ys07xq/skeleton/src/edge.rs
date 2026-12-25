use std::collections::VecDeque;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, BufRead as _, BufReader, Read as _};
#[cfg(feature = "fake")]
use std::num::NonZeroU64;
use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{ChildStderr, ChildStdout};
use std::time::Duration;

use fair_form::{FileOf, Format, Sink};
#[cfg(feature = "fake")]
use fair_form::{Print, Printout};

use crate::{LineStart, OsError};

/// The disk.
pub struct Disk;

impl Disk {
    /// The file at `path`, read as `F`: the one read of a form from disk.
    ///
    /// # Errors
    /// The file is there and does not read.
    pub fn read<F: Format>(path: &Path) -> io::Result<FileOf<F>> {
        todo!()
    }

    /// Hands the file at `path` to `into`, and says whether a file is there: what a holder of files on disk reads through.
    ///
    /// # Errors
    /// The file is there and does not read.
    pub(crate) fn open(path: &Path, into: &mut Sink<'_>) -> io::Result<bool> {
        todo!()
    }

    /// Makes the folder at `path` and each folder above it that is not there.
    ///
    /// # Errors
    /// A folder cannot be made.
    pub fn make_dir(path: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Removes the folder at `path` and all it holds; nothing when none is there.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    pub fn remove_dir(path: &Path) -> Result<(), OsError> {
        todo!()
    }

    /// Removes the folder at `path` only if it is empty; nothing when none is there.
    ///
    /// # Errors
    /// It is non-empty or cannot be removed.
    pub fn remove_empty_dir(path: &Path) -> Result<(), OsError> {
        todo!()
    }
}

/// A file opened as a stream whose bytes only fair-os reads: moved whole into a store, such as a person's file stored as a blob or a program's output kept whole, or read a line at a time.
pub struct FileStream(std::fs::File);

impl FileStream {
    /// The file at `path`, opened to be moved.
    ///
    /// # Errors
    /// The file does not open.
    pub fn open(path: &Path) -> io::Result<FileStream> {
        todo!()
    }

    /// The file at `path`, positioned at `offset`, or at `0` with `reset = true` when the file is shorter than `offset`.
    ///
    /// # Errors
    /// The file does not open or seek.
    pub(crate) fn open_from(path: &Path, offset: u64) -> io::Result<(FileStream, bool)> {
        todo!()
    }
}

/// A store reads a moved file as a stream.
impl io::Read for FileStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        todo!()
    }
}

/// The program's standard input.
pub struct Stdin;

impl Stdin {
    /// All of standard input, read as `F`: the one read of it, by the input's owner, as a hook's runtime reads what its hook was given.
    ///
    /// # Errors
    /// Standard input does not read.
    pub fn read<F: Format>() -> io::Result<Result<F, F::Fault>> {
        todo!()
    }

    /// Standard input a line at a time; where it is a socket, a wait of `every` with no whole line gives [`NextLine::Waited`], so its reader has an idle moment.
    #[must_use]
    pub fn lines_waking(every: Duration) -> WakingLines {
        todo!()
    }
}

/// Standard input read a line at a time, whose wait for a line wakes: the part of a line a wait left is kept for the next read.
pub struct WakingLines {
    stream: Box<dyn io::Read + Send>,
    part: Vec<u8>,
}

impl WakingLines {
    /// Lines a test's `stream` gives, read as standard input is: a read that would block, timed out or was interrupted is a wait that ran out.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn over(stream: impl io::Read + Send + 'static) -> WakingLines {
        todo!()
    }

    /// The next whole line read as `F`, a wait that ran out, or the input's end. A blank line is skipped, and so is a last line the input ends before its line break, which is torn.
    ///
    /// # Errors
    /// The input does not read.
    pub fn next_as<F: Format>(&mut self) -> io::Result<NextLine<F>> {
        todo!()
    }
}

/// What one read of a line that wakes gave.
#[derive(Debug)]
pub enum NextLine<F: Format> {
    /// A whole line, read as `F`.
    Line(Result<F, F::Fault>),
    /// The wait ran out; `mid_line` when part of a line came and its rest has not.
    Waited {
        /// Part of a line came, so the input is not idle.
        mid_line: bool,
    },
    /// The input ended.
    Ended,
}

/// A stream of records, one line each, read a line at a time as each arrives.
pub struct LinesOf<R> {
    reader: BufReader<R>,
    /// Bytes consumed by complete lines read so far, including their line breaks.
    bytes: u64,
}

impl<R: io::Read> LinesOf<R> {
    /// The lines of `stream`.
    pub fn over(stream: R) -> LinesOf<R> {
        todo!()
    }

    /// Bytes consumed by complete lines read from this stream so far, excluding any trailing torn line.
    #[must_use]
    pub fn bytes_read(&self) -> u64 {
        todo!()
    }

    /// The next whole line, read as `F`; none at the stream's end. A last line the stream ends before its line break is torn, and is skipped.
    ///
    /// # Errors
    /// The stream does not read.
    pub fn next_as<F: Format>(&mut self) -> io::Result<Option<Result<F, F::Fault>>> {
        todo!()
    }
}

impl LinesOf<FileStream> {
    /// The lines of the file at `path`; none when no file is there.
    ///
    /// # Errors
    /// The file is there and does not open.
    pub fn of_file(path: &Path) -> io::Result<Option<LinesOf<FileStream>>> {
        todo!()
    }

    /// The lines of the file at `path` starting at byte `offset`, with whether the file was shorter than `offset` and restarted from `0`; none when no file is there.
    ///
    /// # Errors
    /// The file is there and does not open or seek.
    pub fn of_file_from(
        path: &Path,
        offset: u64,
    ) -> io::Result<Option<(LinesOf<FileStream>, bool)>> {
        todo!()
    }
}

/// The program's environment.
pub struct Env;

impl Env {
    /// The value of the variable `name`, read as `F`.
    #[must_use]
    pub fn read<F: Format>(name: &str) -> FileOf<F> {
        todo!()
    }

    /// This process's arguments after its program, as the system gave them, for a program it starts.
    #[must_use]
    pub fn args() -> Vec<OsString> {
        todo!()
    }
}

/// A pipe a program a run started prints on: its stdout or its stderr.
pub(crate) trait Pipe: io::Read + Send + 'static {}
impl Pipe for ChildStdout {}
impl Pipe for ChildStderr {}

/// What a program a run started printed in one read of its pipe: a line, or a part of a longer one.
#[derive(Clone, PartialEq, Eq)]
pub struct Chunk(Vec<u8>);

/// Renders `printed` into bytes for a test's scripted output.
#[cfg(feature = "fake")]
fn printed_bytes(printed: &dyn Print) -> Vec<u8> {
    todo!()
}

impl Chunk {
    /// A chunk whose bytes are `bytes`.
    #[must_use]
    pub(crate) fn of(bytes: impl Into<Vec<u8>>) -> Chunk {
        todo!()
    }

    /// A chunk whose bytes are `printed`, for a test's scripted output.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn fake(printed: &dyn Print) -> Chunk {
        todo!()
    }

    /// Whether it starts with `start` past its leading blanks.
    #[must_use]
    pub(crate) fn starts_with(&self, start: &LineStart) -> bool {
        todo!()
    }

    /// Its bytes as the program printed them.
    pub(crate) fn bytes(&self) -> &[u8] {
        todo!()
    }

    /// Its line, with no line ending, read as `F`.
    ///
    /// # Errors
    /// The line is not of the form.
    pub fn read<F: Format>(&self) -> Result<F, F::Fault> {
        todo!()
    }

    fn line(&self) -> &[u8] {
        todo!()
    }
}

/// The program's words, with no line ending.
impl fmt::Display for Chunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Debug for Chunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A pipe read to its end in pieces of at most a bound each.
pub(crate) struct Chunks<P> {
    pipe: BufReader<P>,
    most: u64,
}

impl<P: Pipe> Chunks<P> {
    /// The pieces of `pipe`, each a line or at most `most` bytes of one.
    pub(crate) fn of(pipe: P, most: u64) -> Chunks<P> {
        todo!()
    }
}

impl<P: Pipe> Iterator for Chunks<P> {
    type Item = Chunk;

    fn next(&mut self) -> Option<Chunk> {
        todo!()
    }
}

/// A pipe read to its end as raw reads of at most a bound each, never waiting for a line break.
pub(crate) struct Reads<P> {
    pipe: P,
    buf: Vec<u8>,
}

impl<P: Pipe> Reads<P> {
    /// Raw reads of `pipe`, each up to `most` bytes.
    pub(crate) fn of(pipe: P, most: usize) -> Reads<P> {
        todo!()
    }
}

impl<P: Pipe> Iterator for Reads<P> {
    type Item = Chunk;

    fn next(&mut self) -> Option<Chunk> {
        todo!()
    }
}

/// What a program printed on one stream, kept whole or cut to its head and tail, read only as a form or shown as the program's words.
#[derive(Clone, PartialEq, Eq)]
pub struct Emitted {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    left_out: u64,
    keep_head: usize,
    keep_tail: usize,
}

impl Emitted {
    /// Nothing yet, keeping up to `head` bytes of its start and `tail` of its end.
    pub(crate) fn keeping(head: usize, tail: usize) -> Emitted {
        todo!()
    }

    /// Empty output, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn empty() -> Emitted {
        todo!()
    }

    /// Whole output whose bytes are `printed`, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn whole(printed: &dyn Print) -> Emitted {
        todo!()
    }

    /// Cut output with `head` and `tail` and `left_out` bytes left out between them, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn cut(head: &dyn Print, left_out: NonZeroU64, tail: &dyn Print) -> Emitted {
        todo!()
    }

    /// Takes in `piece`, after what it holds.
    pub(crate) fn push(&mut self, piece: &Chunk) {
        todo!()
    }

    /// How many bytes were left out between its head and its tail.
    #[must_use]
    pub(crate) fn left_out(&self) -> u64 {
        todo!()
    }

    /// Its kept head and tail as lossy UTF-8 strings, for excerpt formatting.
    pub(crate) fn parts_text(&self) -> (String, String) {
        todo!()
    }

    /// The output read as `F`; none where it was cut, so it is not whole.
    #[must_use]
    pub fn read<F: Format>(&self) -> Option<Result<F, F::Fault>> {
        todo!()
    }
}

/// The program's words, as a person reads them, with what was cut named.
impl fmt::Display for Emitted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Debug for Emitted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str) -> Chunk {
        todo!()
    }

    #[test]
    fn a_long_stream_keeps_its_head_and_tail_and_says_it_was_cut() {
        todo!()
    }
}
