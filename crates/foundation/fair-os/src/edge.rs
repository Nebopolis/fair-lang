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
        F::read_by(|into| Disk::open(path, into))
    }

    /// Hands the file at `path` to `into`, and says whether a file is there: what a holder of files on disk reads through.
    ///
    /// # Errors
    /// The file is there and does not read.
    pub(crate) fn open(path: &Path, into: &mut Sink<'_>) -> io::Result<bool> {
        match std::fs::read(path) {
            Ok(bytes) => {
                into.take(&bytes);
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Makes the folder at `path` and each folder above it that is not there.
    ///
    /// # Errors
    /// A folder cannot be made.
    pub fn make_dir(path: &Path) -> Result<(), OsError> {
        std::fs::create_dir_all(path)
            .map_err(|error| OsError::not_written(path.to_path_buf(), error.kind()))
    }

    /// Removes the folder at `path` and all it holds; nothing when none is there.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    pub fn remove_dir(path: &Path) -> Result<(), OsError> {
        match std::fs::remove_dir_all(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(OsError::not_written(path.to_path_buf(), error.kind()))
            }
            _ => Ok(()),
        }
    }

    /// Removes the folder at `path` only if it is empty; nothing when none is there.
    ///
    /// # Errors
    /// It is non-empty or cannot be removed.
    pub fn remove_empty_dir(path: &Path) -> Result<(), OsError> {
        match std::fs::remove_dir(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(OsError::not_written(path.to_path_buf(), error.kind()))
            }
            _ => Ok(()),
        }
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
        std::fs::File::open(path).map(FileStream)
    }

    /// The file at `path`, positioned at `offset`, or at `0` with `reset = true` when the file is shorter than `offset`.
    ///
    /// # Errors
    /// The file does not open or seek.
    pub(crate) fn open_from(path: &Path, offset: u64) -> io::Result<(FileStream, bool)> {
        use std::io::{Seek as _, SeekFrom};
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        let reset = offset > len;
        if !reset && offset > 0 {
            file.seek(SeekFrom::Start(offset))?;
        }
        Ok((FileStream(file), reset))
    }
}

/// A store reads a moved file as a stream.
impl io::Read for FileStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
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
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes)?;
        Ok(F::read_bytes(&bytes))
    }

    /// Standard input a line at a time; where it is a socket, a wait of `every` with no whole line gives [`NextLine::Waited`], so its reader has an idle moment.
    #[must_use]
    pub fn lines_waking(every: Duration) -> WakingLines {
        let stream: Box<dyn io::Read + Send> = match io::stdin().as_fd().try_clone_to_owned() {
            Ok(fd) => {
                let socket = UnixStream::from(fd);
                if socket.set_read_timeout(Some(every)).is_ok() {
                    Box::new(socket)
                } else {
                    Box::new(io::stdin())
                }
            }
            Err(_) => Box::new(io::stdin()),
        };
        WakingLines {
            stream,
            part: Vec::new(),
        }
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
        WakingLines {
            stream: Box::new(stream),
            part: Vec::new(),
        }
    }

    /// The next whole line read as `F`, a wait that ran out, or the input's end. A blank line is skipped, and so is a last line the input ends before its line break, which is torn.
    ///
    /// # Errors
    /// The input does not read.
    pub fn next_as<F: Format>(&mut self) -> io::Result<NextLine<F>> {
        loop {
            while let Some(end) = self.part.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.part.drain(..=end).collect();
                let line = line.trim_ascii();
                if !line.is_empty() {
                    return Ok(NextLine::Line(F::read_bytes(line)));
                }
            }
            let mut piece = [0; 8192];
            match self.stream.read(&mut piece) {
                Ok(0) => {
                    self.part.clear();
                    return Ok(NextLine::Ended);
                }
                Ok(n) => self.part.extend_from_slice(&piece[..n]),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    return Ok(NextLine::Waited {
                        mid_line: !self.part.is_empty(),
                    });
                }
                Err(error) => return Err(error),
            }
        }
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
        LinesOf {
            reader: BufReader::new(stream),
            bytes: 0,
        }
    }

    /// Bytes consumed by complete lines read from this stream so far, excluding any trailing torn line.
    #[must_use]
    pub fn bytes_read(&self) -> u64 {
        self.bytes
    }

    /// The next whole line, read as `F`; none at the stream's end. A last line the stream ends before its line break is torn, and is skipped.
    ///
    /// # Errors
    /// The stream does not read.
    pub fn next_as<F: Format>(&mut self) -> io::Result<Option<Result<F, F::Fault>>> {
        let mut line = Vec::new();
        self.reader.read_until(b'\n', &mut line)?;
        if line.last() != Some(&b'\n') {
            return Ok(None);
        }
        self.bytes = self
            .bytes
            .saturating_add(u64::try_from(line.len()).unwrap_or(u64::MAX));
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Ok(Some(F::read_bytes(&line)))
    }
}

impl LinesOf<FileStream> {
    /// The lines of the file at `path`; none when no file is there.
    ///
    /// # Errors
    /// The file is there and does not open.
    pub fn of_file(path: &Path) -> io::Result<Option<LinesOf<FileStream>>> {
        match FileStream::open(path) {
            Ok(file) => Ok(Some(LinesOf::over(file))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The lines of the file at `path` starting at byte `offset`, with whether the file was shorter than `offset` and restarted from `0`; none when no file is there.
    ///
    /// # Errors
    /// The file is there and does not open or seek.
    pub fn of_file_from(
        path: &Path,
        offset: u64,
    ) -> io::Result<Option<(LinesOf<FileStream>, bool)>> {
        match FileStream::open_from(path, offset) {
            Ok((file, reset)) => Ok(Some((LinesOf::over(file), reset))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// The program's environment.
pub struct Env;

impl Env {
    /// The value of the variable `name`, read as `F`.
    #[must_use]
    pub fn read<F: Format>(name: &str) -> FileOf<F> {
        match std::env::var_os(name) {
            None => FileOf::Absent,
            Some(value) => FileOf::from(F::read_os(&value)),
        }
    }

    /// This process's arguments after its program, as the system gave them, for a program it starts.
    #[must_use]
    pub fn args() -> Vec<OsString> {
        std::env::args_os().skip(1).collect()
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
    let mut bytes = Vec::new();
    if let Ok(mut out) = Printout::of(printed) {
        let _ = out.read_to_end(&mut bytes);
    }
    bytes
}

impl Chunk {
    /// A chunk whose bytes are `bytes`.
    #[must_use]
    pub(crate) fn of(bytes: impl Into<Vec<u8>>) -> Chunk {
        Chunk(bytes.into())
    }

    /// A chunk whose bytes are `printed`, for a test's scripted output.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn fake(printed: &dyn Print) -> Chunk {
        Chunk(printed_bytes(printed))
    }

    /// Whether it starts with `start` past its leading blanks.
    #[must_use]
    pub(crate) fn starts_with(&self, start: &LineStart) -> bool {
        self.0.trim_ascii_start().starts_with(start.0)
    }

    /// Its bytes as the program printed them.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Its line, with no line ending, read as `F`.
    ///
    /// # Errors
    /// The line is not of the form.
    pub fn read<F: Format>(&self) -> Result<F, F::Fault> {
        F::read_bytes(self.line())
    }

    fn line(&self) -> &[u8] {
        let mut line = self.0.as_slice();
        while let [rest @ .., b'\n' | b'\r'] = line {
            line = rest;
        }
        line
    }
}

/// The program's words, with no line ending.
impl fmt::Display for Chunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.line()))
    }
}

impl fmt::Debug for Chunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Chunk({self})")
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
        Chunks {
            pipe: BufReader::new(pipe),
            most,
        }
    }
}

impl<P: Pipe> Iterator for Chunks<P> {
    type Item = Chunk;

    fn next(&mut self) -> Option<Chunk> {
        let mut piece = Vec::new();
        match (self.pipe.by_ref().take(self.most)).read_until(b'\n', &mut piece) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(Chunk(piece)),
        }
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
        Reads {
            pipe,
            buf: vec![0; most],
        }
    }
}

impl<P: Pipe> Iterator for Reads<P> {
    type Item = Chunk;

    fn next(&mut self) -> Option<Chunk> {
        loop {
            match self.pipe.read(&mut self.buf) {
                Ok(0) => return None,
                Ok(n) => return Some(Chunk(self.buf[..n].to_vec())),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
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
        Emitted {
            head: Vec::new(),
            tail: VecDeque::new(),
            left_out: 0,
            keep_head: head,
            keep_tail: tail,
        }
    }

    /// Empty output, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn empty() -> Emitted {
        Emitted {
            head: Vec::new(),
            tail: VecDeque::new(),
            left_out: 0,
            keep_head: 0,
            keep_tail: 0,
        }
    }

    /// Whole output whose bytes are `printed`, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn whole(printed: &dyn Print) -> Emitted {
        let head = printed_bytes(printed);
        let len = head.len();
        Emitted {
            head,
            ..Emitted::keeping(len, 0)
        }
    }

    /// Cut output with `head` and `tail` and `left_out` bytes left out between them, for a test's scripted run.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn cut(head: &dyn Print, left_out: NonZeroU64, tail: &dyn Print) -> Emitted {
        let head = printed_bytes(head);
        let tail: VecDeque<u8> = printed_bytes(tail).into();
        let keep_head = head.len();
        let keep_tail = tail.len();
        Emitted {
            head,
            tail,
            left_out: left_out.get(),
            keep_head,
            keep_tail,
        }
    }

    /// Takes in `piece`, after what it holds.
    pub(crate) fn push(&mut self, piece: &Chunk) {
        let bytes = piece.0.as_slice();
        let room = self
            .keep_head
            .saturating_sub(self.head.len())
            .min(bytes.len());
        let (head, rest) = bytes.split_at(room);
        self.head.extend_from_slice(head);
        let over = (self.tail.len() + rest.len()).saturating_sub(self.keep_tail);
        let from_tail = over.min(self.tail.len());
        self.tail.drain(..from_tail);
        self.tail.extend(&rest[over - from_tail..]);
        let over = u64::try_from(over).unwrap_or(u64::MAX);
        self.left_out = self.left_out.saturating_add(over);
    }

    /// How many bytes were left out between its head and its tail.
    #[must_use]
    pub(crate) fn left_out(&self) -> u64 {
        self.left_out
    }

    /// Its kept head and tail as lossy UTF-8 strings, for excerpt formatting.
    pub(crate) fn parts_text(&self) -> (String, String) {
        let (front, back) = self.tail.as_slices();
        let tail = [front, back].concat();
        (
            String::from_utf8_lossy(&self.head).into_owned(),
            String::from_utf8_lossy(&tail).into_owned(),
        )
    }

    /// The output read as `F`; none where it was cut, so it is not whole.
    #[must_use]
    pub fn read<F: Format>(&self) -> Option<Result<F, F::Fault>> {
        if self.left_out > 0 {
            return None;
        }
        let whole: Vec<u8> = self.head.iter().chain(&self.tail).copied().collect();
        Some(F::read_bytes(&whole))
    }
}

/// The program's words, as a person reads them, with what was cut named.
impl fmt::Display for Emitted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (front, back) = self.tail.as_slices();
        let tail = [front, back].concat();
        let head = String::from_utf8_lossy(&self.head);
        if self.left_out == 0 {
            f.write_str(&head)?;
            return f.write_str(&String::from_utf8_lossy(&tail));
        }
        let gap = if head.is_empty() || head.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        writeln!(f, "{head}{gap}[{} bytes left out]", self.left_out)?;
        f.write_str(&String::from_utf8_lossy(&tail))
    }
}

impl fmt::Debug for Emitted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Emitted({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str) -> Chunk {
        Chunk(text.as_bytes().to_vec())
    }

    #[test]
    fn a_long_stream_keeps_its_head_and_tail_and_says_it_was_cut() {
        let mut short = Emitted::keeping(4, 4);
        short.push(&piece("ab\r\n"));
        short.push(&piece("cd"));
        assert_eq!(short.to_string(), "ab\r\ncd");

        let mut long = Emitted::keeping(4, 4);
        for bytes in ["head", "middle", "ta", "il"] {
            long.push(&piece(bytes));
        }
        assert_eq!(long.left_out(), 6);
        assert_eq!(long.to_string(), "head\n[6 bytes left out]\ntail");
    }
}
