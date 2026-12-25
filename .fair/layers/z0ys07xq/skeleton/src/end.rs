//! How a run ended, who ended it, and what its program printed, with the
//! one way each is shown.

use std::fmt;

use fair_base::{CheckEnd, NoVerdict};

use crate::{Chunk, Emitted, Process};

/// How a run ended: who ended it, and what its program printed until then. It shows as who ended it, then what was printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    /// Who ended it.
    pub(crate) by: By,
    /// What its program printed until then, stream by stream.
    pub(crate) printed: Printed,
}

/// Why [`End::whole_stdout`] refused a run's stdout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotWhole {
    /// Its program did not exit with code 0.
    Failed,
    /// Its program exited with code 0, and this many bytes of stdout were left out.
    Cut(u64),
}

impl End {
    /// A run's end for a test's scripted runner.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn fake(by: By, printed: Printed) -> End {
        todo!()
    }

    /// Who ended it.
    #[must_use]
    pub fn by(&self) -> &By {
        todo!()
    }

    /// What its program printed until then, stream by stream.
    #[must_use]
    pub fn printed(&self) -> &Printed {
        todo!()
    }

    /// Whether its program exited by itself with code 0.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        todo!()
    }

    /// Its whole stdout when its program exited with code 0 and stdout was not cut.
    ///
    /// # Errors
    /// [`NotWhole::Failed`] when its program did not exit with code 0, or [`NotWhole::Cut`] when stdout was cut.
    pub fn whole_stdout(&self) -> Result<&Emitted, NotWhole> {
        todo!()
    }

    /// The end of a run whose stop was called before it could start.
    pub(crate) fn unstarted() -> End {
        todo!()
    }
}

/// Who ended a run: its program's exit, the line the run waited for, its
/// stop, or its bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    /// Its program exited, by itself or by a signal from outside the run.
    Exit(Exit),
    /// Its program printed the line the run waited for.
    Line(Chunk),
    /// Its stop was called before its wait was over, whatever status its program exited with, or before it could start.
    Stop,
    /// It still ran at its bound, so it was killed.
    Bound {
        /// What its process group ran then, by pid.
        running: Vec<Process>,
    },
}

impl By {
    /// What the end says of its program's own verdict: code 0 passed and
    /// another code, a signal, or an unread exit failed; the line the run
    /// waited for gave none as unheard, a stop as stopped, and the bound as
    /// timed out.
    #[must_use]
    pub fn verdict(&self) -> CheckEnd {
        todo!()
    }

    /// Whether the run was cut short, by its stop or its bound.
    #[must_use]
    pub(crate) fn cut_short(&self) -> bool {
        todo!()
    }

    /// Whether its program exited with a status code.
    #[must_use]
    pub fn exited_with_code(&self) -> bool {
        todo!()
    }

    /// Whether it still ran at its bound.
    #[must_use]
    pub fn at_bound(&self) -> bool {
        todo!()
    }

    /// Whether its program exited, by code, signal, or an unread exit status.
    #[must_use]
    pub fn exited(&self) -> bool {
        todo!()
    }

    /// The line its program printed that the run waited for, when it was ended by one.
    #[must_use]
    pub fn line(&self) -> Option<&Chunk> {
        todo!()
    }
}

/// How a program exited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// With this code, which is 0 for success.
    Code(i32),
    /// Killed by this signal.
    Signal(i32),
    /// It exited, and how could not be read, as when this process ignores `SIGCHLD`.
    Unread,
}

/// What a program printed, stream by stream. It shows as its stdout, then its stderr from a line of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printed {
    /// Its stdout.
    pub(crate) out: Emitted,
    /// Its stderr.
    pub(crate) err: Emitted,
}

impl Printed {
    /// What a scripted run printed on its stdout and stderr, for a test.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn fake(out: Emitted, err: Emitted) -> Printed {
        todo!()
    }

    /// Its stdout.
    #[must_use]
    pub fn out(&self) -> &Emitted {
        todo!()
    }

    /// Its stderr.
    #[must_use]
    pub fn err(&self) -> &Emitted {
        todo!()
    }

    /// What was printed, stdout then stderr, trimmed and cut to at most `head` bytes from the start
    /// and `tail` bytes from the end (whole when nothing was left out and it fits within
    /// `head + tail + 64` bytes), with one `[N bytes left out]` line counting both what the run
    /// left out and what this cut left out.
    #[must_use]
    pub fn excerpt(&self, head: usize, tail: usize) -> PrintedExcerpt<'_> {
        todo!()
    }
}

/// Bounded display view of a [`Printed`] output produced by [`Printed::excerpt`].
#[derive(Clone, Copy, Debug)]
pub struct PrintedExcerpt<'a> {
    printed: &'a Printed,
    head: usize,
    tail: usize,
}

/// Joins `first` and `then` with a line break when both are non-empty and `first` does not end a line.
fn join_lines(first: &str, then: &str) -> String {
    todo!()
}

/// Writes `head`, then `[left bytes left out]`, then `tail` when non-empty.
fn write_cut(f: &mut fmt::Formatter<'_>, head: &str, left: u64, tail: &str) -> fmt::Result {
    todo!()
}

impl fmt::Display for PrintedExcerpt<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// `first` then `then`, with a line break between them when `first` does not end a line.
fn lines(f: &mut fmt::Formatter<'_>, first: &str, then: &str) -> fmt::Result {
    todo!()
}

impl fmt::Display for End {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for By {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for Exit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for Printed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

// A program's words and its lines, as a person reads them.
fair_base::typed_text!(Emitted, Chunk);

#[cfg(test)]
mod tests {
    use super::*;

    fn emitted_with(head: &str, left_out: u64, tail: &str) -> Emitted {
        todo!()
    }

    #[test]
    fn by_exited_with_code_distinguishes_exit_codes_from_signals_and_other_ends() {
        todo!()
    }

    #[test]
    fn printed_excerpt_keeps_short_whole_and_counts_all_bytes_left_out() {
        todo!()
    }
}
