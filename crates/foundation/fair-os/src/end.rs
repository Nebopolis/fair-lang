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
        End { by, printed }
    }

    /// Who ended it.
    #[must_use]
    pub fn by(&self) -> &By {
        &self.by
    }

    /// What its program printed until then, stream by stream.
    #[must_use]
    pub fn printed(&self) -> &Printed {
        &self.printed
    }

    /// Whether its program exited by itself with code 0.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.by.verdict().passed()
    }

    /// Its whole stdout when its program exited with code 0 and stdout was not cut.
    ///
    /// # Errors
    /// [`NotWhole::Failed`] when its program did not exit with code 0, or [`NotWhole::Cut`] when stdout was cut.
    pub fn whole_stdout(&self) -> Result<&Emitted, NotWhole> {
        if !self.succeeded() {
            return Err(NotWhole::Failed);
        }
        let left = self.printed.out.left_out();
        if left > 0 {
            return Err(NotWhole::Cut(left));
        }
        Ok(&self.printed.out)
    }

    /// The end of a run whose stop was called before it could start.
    pub(crate) fn unstarted() -> End {
        End {
            by: By::Stop,
            printed: Printed {
                out: Emitted::keeping(0, 0),
                err: Emitted::keeping(0, 0),
            },
        }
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
        match self {
            By::Exit(Exit::Code(0)) => CheckEnd::Passed,
            By::Exit(Exit::Code(_) | Exit::Signal(_) | Exit::Unread) => CheckEnd::Failed,
            By::Line(_) => CheckEnd::NoVerdict(NoVerdict::Unheard),
            By::Stop => CheckEnd::NoVerdict(NoVerdict::Stopped),
            By::Bound { .. } => CheckEnd::NoVerdict(NoVerdict::TimedOut),
        }
    }

    /// Whether the run was cut short, by its stop or its bound.
    #[must_use]
    pub(crate) fn cut_short(&self) -> bool {
        match self {
            By::Stop | By::Bound { .. } => true,
            By::Exit(_) | By::Line(_) => false,
        }
    }

    /// Whether its program exited with a status code.
    #[must_use]
    pub fn exited_with_code(&self) -> bool {
        matches!(self, By::Exit(Exit::Code(_)))
    }

    /// Whether it still ran at its bound.
    #[must_use]
    pub fn at_bound(&self) -> bool {
        matches!(self, By::Bound { .. })
    }

    /// Whether its program exited, by code, signal, or an unread exit status.
    #[must_use]
    pub fn exited(&self) -> bool {
        matches!(self, By::Exit(_))
    }

    /// The line its program printed that the run waited for, when it was ended by one.
    #[must_use]
    pub fn line(&self) -> Option<&Chunk> {
        match self {
            By::Line(line) => Some(line),
            By::Exit(_) | By::Stop | By::Bound { .. } => None,
        }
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
        Printed { out, err }
    }

    /// Its stdout.
    #[must_use]
    pub fn out(&self) -> &Emitted {
        &self.out
    }

    /// Its stderr.
    #[must_use]
    pub fn err(&self) -> &Emitted {
        &self.err
    }

    /// What was printed, stdout then stderr, trimmed and cut to at most `head` bytes from the start
    /// and `tail` bytes from the end (whole when nothing was left out and it fits within
    /// `head + tail + 64` bytes), with one `[N bytes left out]` line counting both what the run
    /// left out and what this cut left out.
    #[must_use]
    pub fn excerpt(&self, head: usize, tail: usize) -> PrintedExcerpt<'_> {
        PrintedExcerpt {
            printed: self,
            head,
            tail,
        }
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
    if first.is_empty() {
        return then.to_owned();
    }
    if then.is_empty() {
        return first.to_owned();
    }
    if first.ends_with('\n') {
        format!("{first}{then}")
    } else {
        format!("{first}\n{then}")
    }
}

/// Writes `head`, then `[left bytes left out]`, then `tail` when non-empty.
fn write_cut(f: &mut fmt::Formatter<'_>, head: &str, left: u64, tail: &str) -> fmt::Result {
    let gap = if head.is_empty() || head.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    write!(f, "{head}{gap}[{left} bytes left out]")?;
    if !tail.is_empty() {
        write!(f, "\n{tail}")?;
    }
    Ok(())
}

impl fmt::Display for PrintedExcerpt<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let printed = self.printed;
        let head_limit = self.head;
        let tail_limit = self.tail;
        let out_left = printed.out.left_out();
        let err_left = printed.err.left_out();
        if out_left == 0 && err_left == 0 {
            let out_whole = printed.out.to_string();
            let err_whole = printed.err.to_string();
            let joined = join_lines(&out_whole, &err_whole);
            let whole = joined.trim();
            let budget = head_limit.saturating_add(tail_limit).saturating_add(64);
            if whole.len() <= budget {
                return f.write_str(whole);
            }
            let h = whole.floor_char_boundary(head_limit.min(whole.len()));
            let t = whole.ceil_char_boundary(whole.len().saturating_sub(tail_limit).max(h));
            let between = u64::try_from(t - h).unwrap_or(u64::MAX);
            return write_cut(f, &whole[..h], between, &whole[t..]);
        }
        let (out_head, out_tail) = printed.out.parts_text();
        let (err_head, err_tail) = printed.err.parts_text();
        let (front_raw, mid_bytes, back_raw) = if out_left > 0 && err_left > 0 {
            let mid = out_tail.len().saturating_add(err_head.len());
            (out_head, mid, err_tail)
        } else if out_left > 0 {
            let err_whole = format!("{err_head}{err_tail}");
            (out_head, 0, join_lines(&out_tail, &err_whole))
        } else {
            let out_whole = format!("{out_head}{out_tail}");
            (join_lines(&out_whole, &err_head), 0, err_tail)
        };
        let front = front_raw.trim_start();
        let back = back_raw.trim_end();
        let h = front.floor_char_boundary(head_limit.min(front.len()));
        let t = back.ceil_char_boundary(back.len().saturating_sub(tail_limit));
        let dropped_front = u64::try_from(front.len() - h).unwrap_or(u64::MAX);
        let dropped_mid = u64::try_from(mid_bytes).unwrap_or(u64::MAX);
        let dropped_back = u64::try_from(t).unwrap_or(u64::MAX);
        let total_left = out_left
            .saturating_add(err_left)
            .saturating_add(dropped_front)
            .saturating_add(dropped_mid)
            .saturating_add(dropped_back);
        write_cut(f, &front[..h], total_left, &back[t..])
    }
}

/// `first` then `then`, with a line break between them when `first` does not end a line.
fn lines(f: &mut fmt::Formatter<'_>, first: &str, then: &str) -> fmt::Result {
    let gap = if first.is_empty() || then.is_empty() || first.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    write!(f, "{first}{gap}{then}")
}

impl fmt::Display for End {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let printed = self.printed.to_string();
        if printed.trim().is_empty() {
            write!(f, "{}", self.by)
        } else {
            write!(f, "{}, and printed:\n{}", self.by, printed.trim_end())
        }
    }
}

impl fmt::Display for By {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            By::Exit(exit) => write!(f, "{exit}"),
            By::Line(line) => write!(f, "printed the line it waited for, `{line}`"),
            By::Stop => f.write_str("was stopped"),
            By::Bound { running } if running.is_empty() => {
                f.write_str("still ran at its bound, so it was killed")
            }
            By::Bound { running } => {
                f.write_str("still ran at its bound, so it was killed, with its group running")?;
                running
                    .iter()
                    .try_for_each(|process| write!(f, "\n  {process}"))
            }
        }
    }
}

impl fmt::Display for Exit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Exit::Code(code) => write!(f, "exited with code {code}"),
            Exit::Signal(signal) => write!(f, "was killed by signal {signal}"),
            Exit::Unread => f.write_str("exited, and how could not be read"),
        }
    }
}

impl fmt::Display for Printed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        lines(f, &self.out.to_string(), &self.err.to_string())
    }
}

// A program's words and its lines, as a person reads them.
fair_base::typed_text!(Emitted, Chunk);

#[cfg(test)]
mod tests {
    use super::*;

    fn emitted_with(head: &str, left_out: u64, tail: &str) -> Emitted {
        let mut out = Emitted::keeping(head.len(), tail.len());
        out.push(&Chunk::of(head));
        if left_out > 0 {
            out.push(&Chunk::of(vec![b'x'; usize::try_from(left_out).unwrap()]));
        }
        out.push(&Chunk::of(tail));
        assert_eq!(out.left_out(), left_out);
        out
    }

    #[test]
    fn by_exited_with_code_distinguishes_exit_codes_from_signals_and_other_ends() {
        assert!(By::Exit(Exit::Code(0)).exited_with_code());
        assert!(By::Exit(Exit::Code(1)).exited_with_code());
        assert!(!By::Exit(Exit::Signal(9)).exited_with_code());
        assert!(!By::Exit(Exit::Unread).exited_with_code());
        assert!(!By::Stop.exited_with_code());
        assert!(!By::Line(Chunk::of("ready")).exited_with_code());
        assert!(!By::Bound { running: vec![] }.exited_with_code());
    }

    #[test]
    fn printed_excerpt_keeps_short_whole_and_counts_all_bytes_left_out() {
        let short = Printed {
            out: emitted_with("hello", 0, ""),
            err: emitted_with("world", 0, ""),
        };
        assert_eq!(short.excerpt(16, 16).to_string(), "hello\nworld");

        let long_out = emitted_with(&"a".repeat(200), 0, "");
        let long = Printed {
            out: long_out,
            err: Emitted::keeping(0, 0),
        };
        assert_eq!(
            long.excerpt(10, 10).to_string(),
            format!(
                "{}\n[180 bytes left out]\n{}",
                "a".repeat(10),
                "a".repeat(10)
            )
        );

        let cut = Printed {
            out: emitted_with("head-extra", 50, "tail"),
            err: emitted_with("err", 0, ""),
        };
        assert_eq!(
            cut.excerpt(4, 16).to_string(),
            "head\n[56 bytes left out]\ntail\nerr"
        );

        let both_cut = Printed {
            out: emitted_with("h123", 10, "mid1"),
            err: emitted_with("mid2", 20, "t123"),
        };
        assert_eq!(
            both_cut.excerpt(2, 2).to_string(),
            "h1\n[42 bytes left out]\n23"
        );
    }
}
