//! A program run to a bound in a process group of its own, the runner that
//! runs it, and the stop another thread holds.

use std::collections::BTreeMap;
use std::fmt;
use std::io::Write as _;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{WaitId, WaitIdOptions, WaitIdStatus};

use fair_form::{Print, Printout};

use crate::edge::{Chunks, Pipe, Reads};
use crate::process::Group;
use crate::{By, Chunk, Emitted, End, Exit, OsError, Printed, Process};

/// Whether `bytes` is a valid awaited line start: non-empty, single-line (no `\n` or `\r`),
/// and without leading ASCII whitespace.
const fn is_line_start(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes[0].is_ascii_whitespace() {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b'\n' | b'\r') {
            return false;
        }
        at += 1;
    }
    true
}

/// Validated start token of a line a [`Run`] waits for: non-empty, single-line (no `\n` or `\r`),
/// and without leading ASCII whitespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineStart(pub(crate) &'static [u8]);

impl LineStart {
    /// A fixed line start built at compile time through [`fair_base::fixed!`].
    ///
    /// # Panics
    /// When `value` is empty, contains `\n` or `\r`, or starts with ASCII whitespace.
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(value: &'static [u8]) -> LineStart {
        assert!(
            is_line_start(value),
            "a line start is non-empty, single-line, and has no leading ASCII whitespace"
        );
        LineStart(value)
    }
}

impl fmt::Display for LineStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.0))
    }
}

/// How long output may still arrive after the program exits.
const TRAIL: Duration = Duration::from_millis(200);
/// The most bytes of a stream's start a run keeps.
const HEAD: usize = 4 << 20;
/// The most bytes of a stream's end a run keeps.
const TAIL: usize = 4 << 20;
/// The most bytes one read of a pipe takes, so partial lines arrive without waiting for a line break.
const PIECE: usize = 64 << 10;
/// The most bytes of one line a streamed run hands its reader.
const LINE: u64 = 4 << 20;
/// How many pieces may wait for the collector before a reader waits too.
const QUEUED: usize = 64;

/// A program to run in a process group of its own, to a bound, with stdin
/// closed or fed a printed value, which a test reads as it was built.
#[derive(Debug)]
pub struct Run {
    command: Command,
    bound: Duration,
    until: Option<LineStart>,
    stdin: Option<Printout>,
    stop: Option<Stop>,
    reach: Reach,
}

impl Run {
    /// `command`, killed with its process group if it still runs at `bound`.
    #[must_use]
    pub fn new(command: Command, bound: Duration) -> Run {
        Run {
            command,
            bound,
            until: None,
            stdin: None,
            stop: None,
            reach: Reach::Group,
        }
    }

    /// Feeds `input` printed to its stdin, then closes it.
    ///
    /// # Errors
    /// Returns an [`OsError`] with `Failure::PROCESS` when the value does not print, so the program cannot start.
    pub fn stdin(self, input: &dyn Print) -> Result<Run, OsError> {
        let printed = Printout::of(input)
            .map_err(|error| OsError::unstarted(Path::new(self.command.get_program()), &error))?;
        Ok(Run {
            stdin: Some(printed),
            ..self
        })
    }

    /// Ends the run at the first line on either stream that starts with `start` past its leading blanks, which its end gives back.
    #[must_use]
    pub fn until(self, start: LineStart) -> Run {
        Run {
            until: Some(start),
            ..self
        }
    }

    /// Ends it when `stop` says, and starts nothing once `stop` has stopped.
    #[must_use]
    pub fn stopped_by(self, stop: &Stop) -> Run {
        Run {
            stop: Some(stop.clone()),
            ..self
        }
    }

    /// Leaves what its program starts running when it ends, since that is meant to outlive it: its bound or its stop kills its program alone, and its line or its program's exit kills nothing.
    #[must_use]
    pub fn leaving(self) -> Run {
        Run {
            reach: Reach::Program,
            ..self
        }
    }

    /// The program, its arguments, its directory and its environment.
    #[must_use]
    pub fn command(&self) -> &Command {
        &self.command
    }

    /// The start of the line that ends it, if any, for a test's scripted runner.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn awaited(&self) -> Option<&LineStart> {
        self.until.as_ref()
    }

    /// Whether its end leaves what its program starts running, for a test's scripted runner.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn leaves(&self) -> bool {
        self.reach != Reach::Group
    }

    /// The stop that ends it, if it was given one, which the fake runner reads as the real one does.
    #[cfg(feature = "fake")]
    pub(crate) fn stop(&self) -> Option<&Stop> {
        self.stop.as_ref()
    }

    /// Starts its program in a group of its own, unless its stop has stopped, with a thread that waits for its exit, one that reads each pipe and one that feeds its stdin.
    fn start(self, printing: Printing) -> Result<Option<Started>, OsError> {
        let Run {
            mut command,
            bound,
            until,
            stdin,
            stop,
            reach,
        } = self;
        let fed = match &stdin {
            Some(_) => Stdio::piped(),
            None => Stdio::null(),
        };
        command.process_group(0);
        command
            .stdin(fed)
            .stdout(printing.stdio())
            .stderr(printing.stdio());
        let started = match &stop {
            Some(stop) => stop.spawn(&mut command, reach)?,
            None => Some(spawn(&mut command)?),
        };
        let Some(mut child) = started else {
            return Ok(None);
        };
        let group = Group::led_by(&child);
        let deadline = Instant::now().checked_add(bound);
        let (send, seen) = mpsc::sync_channel(QUEUED);
        let mut open = 0;
        if let Some(out) = child.stdout.take() {
            read_pieces(out, Stream::Out, send.clone(), printing);
            open += 1;
        }
        if let Some(err) = child.stderr.take() {
            read_pieces(err, Stream::Err, send.clone(), printing);
            open += 1;
        }
        if let (Some(mut printed), Some(mut pipe)) = (stdin, child.stdin.take()) {
            // A program that never reads its stdin fails this write once it exits or its group is killed.
            thread::spawn(move || std::io::copy(&mut printed, &mut pipe));
        }
        let (reap, reaped) = mpsc::channel();
        thread::spawn(move || {
            let _ = send.send(Seen::Exited(exit_of(&child)));
            // Unreaped until the run has ended, so its group's id names no other group.
            let _ = reaped.recv();
            let _ = child.wait();
        });
        Ok(Some(Started {
            group,
            seen,
            heard: Heard::new(open, until),
            deadline,
            stop,
            reach,
            reap,
        }))
    }
}

/// Starts `command`'s program.
fn spawn(command: &mut Command) -> Result<Child, OsError> {
    command
        .spawn()
        .map_err(|error| OsError::unstarted(Path::new(command.get_program()), &error))
}

/// How `child` exited, read without reaping it.
fn exit_of(child: &Child) -> Exit {
    let pid = rustix::process::Pid::from_child(child);
    loop {
        match rustix::process::waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        ) {
            Ok(Some(status)) => return exit(&status),
            Err(Errno::INTR) => {}
            Ok(None) | Err(_) => return Exit::Unread,
        }
    }
}

/// How a program that `status` says has ended exited.
fn exit(status: &WaitIdStatus) -> Exit {
    match (status.exit_status(), status.terminating_signal()) {
        (Some(code), _) => Exit::Code(code),
        (None, Some(signal)) => Exit::Signal(signal),
        (None, None) => Exit::Unread,
    }
}

/// What runs a program: [`Processes`], or with the `fake` feature a scripted runner a test gives in its place.
pub trait Runner: Send + Sync {
    /// Runs `run`, and returns once it ends.
    ///
    /// # Errors
    /// Its program does not start.
    fn wait(&self, run: Run) -> Result<End, OsError>;

    /// Starts `run` with its output dropped, and returns; a thread of this process waits for its end, which no one hears. Its stdin, bound, stop and group rule hold as in [`Runner::wait`], and its `until` is ignored, since nothing reads its output.
    ///
    /// # Errors
    /// Its program does not start.
    fn detach(&self, run: Run) -> Result<(), OsError>;
}

/// The runner that starts each program as a process of this machine.
#[derive(Clone, Copy, Debug, Default)]
pub struct Processes;

impl Runner for Processes {
    fn wait(&self, run: Run) -> Result<End, OsError> {
        Ok(run
            .start(Printing::Read)?
            .map_or_else(End::unstarted, |started| started.finish(None)))
    }

    fn detach(&self, run: Run) -> Result<(), OsError> {
        if let Some(started) = run.start(Printing::Dropped)? {
            thread::spawn(move || started.finish(None));
        }
        Ok(())
    }
}

impl Processes {
    /// Runs `run` until it ends. Each line of its stdout, up to 4 MiB, goes to `took`; a line `took` declines goes to this process's stderr, and its stderr goes there as it comes. The end keeps the stdout `took` declined and the stderr, each cut to its head and tail.
    ///
    /// # Errors
    /// Its program does not start.
    pub fn stream(&self, run: Run, took: &mut dyn FnMut(&Chunk) -> bool) -> Result<End, OsError> {
        Ok(run
            .start(Printing::Streamed)?
            .map_or_else(End::unstarted, |started| started.finish(Some(took))))
    }

    /// Replaces this process with `command`'s program, which keeps its pid, standard input and standard output; returns only when the exec fails, as why.
    #[must_use]
    pub fn exec(&self, mut command: Command) -> OsError {
        let error = command.exec();
        OsError::unstarted(Path::new(command.get_program()), &error)
    }
}

/// What a run does with what its program prints.
#[derive(Clone, Copy, Debug)]
enum Printing {
    /// Kept for its end.
    Read,
    /// Handed to a reader a line at a time as it comes, and what the reader declines kept.
    Streamed,
    /// Dropped.
    Dropped,
}

impl Printing {
    fn stdio(self) -> Stdio {
        match self {
            Printing::Read | Printing::Streamed => Stdio::piped(),
            Printing::Dropped => Stdio::null(),
        }
    }
}

/// What a run's end and its stop kill: its process group, or for a run that leaves what it starts, its program alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Group,
    Program,
}

impl Reach {
    /// Kills a run under way whose program is `group`'s first process.
    fn kill(self, group: Group) {
        match self {
            Reach::Group => group.kill(),
            Reach::Program => group.kill_leader(),
        }
    }

    /// Kills what a run whose program leads `group` leaves behind at its end `by`.
    fn end(self, group: Group, by: &By) {
        if by.cut_short() || self == Reach::Group {
            self.kill(group);
        }
    }
}

/// A run under way: its group, what its threads see, and the stop that answers for it.
struct Started {
    group: Group,
    seen: Receiver<Seen>,
    heard: Heard,
    deadline: Option<Instant>,
    stop: Option<Stop>,
    reach: Reach,
    /// Dropped once the run has ended, which lets the waiter reap its program.
    reap: Sender<()>,
}

/// Ensures a started run is unregistered from `Stop`, killed, and reaped even if a streaming callback panics.
struct FinishGuard {
    group: Group,
    stop: Option<Stop>,
    reach: Reach,
    reap: Option<Sender<()>>,
}

impl FinishGuard {
    fn complete(mut self, over: Over) -> (By, bool) {
        let by = if self.stop.take().is_some_and(|stop| stop.ended(self.group)) {
            By::Stop
        } else {
            match over {
                Over::Exit(exit) => By::Exit(exit),
                Over::Line(line) => By::Line(line),
                Over::Bound => By::Bound {
                    running: Group::running(&[self.group]),
                },
            }
        };
        let killed = by.cut_short() || self.reach == Reach::Group;
        self.reach.end(self.group, &by);
        drop(self.reap.take());
        (by, killed)
    }
}

impl Drop for FinishGuard {
    fn drop(&mut self) {
        if let Some(reap) = self.reap.take() {
            if let Some(stop) = self.stop.take() {
                let _ = stop.ended(self.group);
            }
            self.reach.kill(self.group);
            drop(reap);
        }
    }
}

impl Started {
    /// Waits until the run is over, kills what its end kills, and lets its program be reaped. With `took`, each piece of stdout goes to it first, and one it declines, with each piece of stderr, goes to this process's stderr before the end keeps it.
    fn finish(self, mut took: Option<&mut dyn FnMut(&Chunk) -> bool>) -> End {
        let Started {
            group,
            seen,
            mut heard,
            deadline,
            stop,
            reach,
            reap,
        } = self;
        let guard = FinishGuard {
            group,
            stop,
            reach,
            reap: Some(reap),
        };
        let over = loop {
            let Some(left) = heard.wait_left(deadline, Instant::now()) else {
                break heard.due();
            };
            match seen.recv_timeout(left) {
                Ok(Seen::Piece(stream, piece)) if took.is_some() => {
                    let taken = stream == Stream::Out && took.as_mut().is_some_and(|t| t(&piece));
                    if !taken {
                        let _ = std::io::stderr().write_all(piece.bytes());
                        if let Some(over) = heard.hear(Seen::Piece(stream, piece), Instant::now()) {
                            break over;
                        }
                    }
                }
                Ok(next) => {
                    if let Some(over) = heard.hear(next, Instant::now()) {
                        break over;
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    break heard.due();
                }
            }
        };
        let (by, killed) = guard.complete(over);
        // Drain any partial lines still in the pipes or reader threads once the run ended.
        let drain_until = Instant::now() + TRAIL;
        loop {
            if heard.open == 0 {
                break;
            }
            let next = if killed {
                let Some(left) = drain_until.checked_duration_since(Instant::now()) else {
                    break;
                };
                if left.is_zero() {
                    break;
                }
                match seen.recv_timeout(left) {
                    Ok(next) => next,
                    Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match seen.try_recv() {
                    Ok(next) => next,
                    Err(_) => break,
                }
            };
            match next {
                Seen::Piece(stream, piece) => {
                    if let Some(t) = took.as_mut() {
                        let taken = stream == Stream::Out && t(&piece);
                        if !taken {
                            let _ = std::io::stderr().write_all(piece.bytes());
                            heard.push_piece(stream, &piece);
                        }
                    } else {
                        heard.push_piece(stream, &piece);
                    }
                }
                Seen::Closed(_) => heard.close(),
                Seen::Exited(_) => {}
            }
        }
        End {
            by,
            printed: heard.printed(),
        }
    }
}

/// Reads `pipe` to its end in pieces, sending raw reads immediately for [`Printing::Read`]
/// and complete lines for [`Printing::Streamed`]. Once the collector has gone it reads on,
/// so a daemon that inherited the pipe never sees it close.
fn read_pieces(pipe: impl Pipe, stream: Stream, send: SyncSender<Seen>, printing: Printing) {
    thread::spawn(move || {
        let mut listening = true;
        match printing {
            Printing::Streamed => {
                for piece in Chunks::of(pipe, LINE) {
                    if listening {
                        listening = send.send(Seen::Piece(stream, piece)).is_ok();
                    }
                }
            }
            Printing::Read | Printing::Dropped => {
                for piece in Reads::of(pipe, PIECE) {
                    if listening {
                        listening = send.send(Seen::Piece(stream, piece)).is_ok();
                    }
                }
            }
        }
        let _ = send.send(Seen::Closed(stream));
    });
}

/// Which of a program's output streams a piece came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Out,
    Err,
}

/// One thing the reader and waiter threads saw.
#[derive(Debug)]
enum Seen {
    /// Bytes a stream printed: a line, or a piece of a longer one.
    Piece(Stream, Chunk),
    /// A pipe closed.
    Closed(Stream),
    /// The program exited.
    Exited(Exit),
}

/// Why a wait is over, before its stop's part is read.
#[derive(Debug, PartialEq, Eq)]
enum Over {
    /// The program exited, and its pipes closed or stopped counting.
    Exit(Exit),
    /// The program printed the line the run waited for.
    Line(Chunk),
    /// The program still ran at the bound.
    Bound,
}

/// Pending partial line of one stream while matching an awaited line start.
#[derive(Debug, Default)]
struct LineBuf {
    bytes: Vec<u8>,
}

impl LineBuf {
    /// Feeds `bytes` into the pending line, returning the first whole line that starts with `start` past its leading blanks.
    fn feed(&mut self, bytes: &[u8], start: &LineStart) -> Option<Chunk> {
        for part in bytes.split_inclusive(|byte| *byte == b'\n') {
            if self.bytes.len() < PIECE {
                let take = part.len().min(PIECE - self.bytes.len());
                self.bytes.extend_from_slice(&part[..take]);
            }
            if part.ends_with(b"\n") {
                let chunk = Chunk::of(std::mem::take(&mut self.bytes));
                if chunk.starts_with(start) {
                    return Some(chunk);
                }
            }
        }
        None
    }

    /// Flushes any trailing partial line at EOF, returning it when it starts with `start` past its leading blanks.
    fn flush(&mut self, start: &LineStart) -> Option<Chunk> {
        if self.bytes.is_empty() {
            return None;
        }
        let chunk = Chunk::of(std::mem::take(&mut self.bytes));
        chunk.starts_with(start).then_some(chunk)
    }
}

/// What one wait has heard of its run, and when it is due.
#[derive(Debug)]
struct Heard {
    out: Emitted,
    err: Emitted,
    /// Pending partial lines while waiting for `until`.
    out_line: LineBuf,
    err_line: LineBuf,
    /// The pipes not yet closed.
    open: usize,
    /// How the program exited, and when the output trailing its exit stops counting.
    exited: Option<(Exit, Instant)>,
    /// The start of the line that ends the wait.
    until: Option<LineStart>,
}

impl Heard {
    fn new(open: usize, until: Option<LineStart>) -> Heard {
        Heard {
            out: Emitted::keeping(HEAD, TAIL),
            err: Emitted::keeping(HEAD, TAIL),
            out_line: LineBuf::default(),
            err_line: LineBuf::default(),
            open,
            exited: None,
            until,
        }
    }

    /// Appends `piece` to `stream`'s emitted output without checking for an awaited line.
    fn push_piece(&mut self, stream: Stream, piece: &Chunk) {
        match stream {
            Stream::Out => self.out.push(piece),
            Stream::Err => self.err.push(piece),
        }
    }

    /// Records one pipe closing.
    fn close(&mut self) {
        self.open = self.open.saturating_sub(1);
    }

    /// Takes in `seen`, seen at `now`, and says why the wait is over once it is.
    fn hear(&mut self, seen: Seen, now: Instant) -> Option<Over> {
        match seen {
            Seen::Piece(stream, piece) => {
                self.push_piece(stream, &piece);
                if let Some(start) = &self.until {
                    let line = match stream {
                        Stream::Out => &mut self.out_line,
                        Stream::Err => &mut self.err_line,
                    };
                    if let Some(matched) = line.feed(piece.bytes(), start) {
                        return Some(Over::Line(matched));
                    }
                }
            }
            Seen::Closed(stream) => {
                self.close();
                if let Some(start) = &self.until {
                    let line = match stream {
                        Stream::Out => &mut self.out_line,
                        Stream::Err => &mut self.err_line,
                    };
                    if let Some(matched) = line.flush(start) {
                        return Some(Over::Line(matched));
                    }
                }
            }
            Seen::Exited(exit) => self.exited = Some((exit, now + TRAIL)),
        }
        match self.exited {
            Some((exit, _)) if self.open == 0 => Some(Over::Exit(exit)),
            _ => None,
        }
    }

    /// How long to wait at `now` for what is seen next, or `None` once the wait is due: at `deadline`, or when the output trailing the exit stops counting.
    fn wait_left(&self, deadline: Option<Instant>, now: Instant) -> Option<Duration> {
        let due = match (self.exited, deadline) {
            (Some((_, trail)), Some(d)) => Some(trail.min(d)),
            (Some((_, trail)), None) => Some(trail),
            (None, Some(d)) => Some(d),
            (None, None) => None,
        };
        match due {
            Some(due) => due
                .checked_duration_since(now)
                .filter(|left| !left.is_zero()),
            None => Some(Duration::from_secs(3600)),
        }
    }

    /// Why the wait is over once due: the program exited, or it still runs at the bound.
    fn due(&self) -> Over {
        self.exited
            .map_or(Over::Bound, |(exit, _)| Over::Exit(exit))
    }

    /// What the program printed, stream by stream.
    fn printed(self) -> Printed {
        Printed {
            out: self.out,
            err: self.err,
        }
    }
}

/// Ends every run it is given, from another thread, and keeps later ones from starting once stopped.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<Mutex<Slot>>);

/// What a [`Stop`] answers for.
#[derive(Debug, Default)]
struct Slot {
    /// [`Stop::stop`] was called.
    stopped: bool,
    /// Each run under way, by the group its program leads.
    runs: BTreeMap<Group, Under>,
}

/// A run a [`Stop`] answers for, while it is under way.
#[derive(Clone, Copy, Debug)]
struct Under {
    reach: Reach,
    /// The stop killed it.
    killed: bool,
}

impl Stop {
    /// Kills each run under way, which ends by its stop, and keeps later runs from starting.
    pub fn stop(&self) {
        let mut slot = self.lock();
        slot.kill();
        slot.stopped = true;
    }

    /// Whether [`Stop::stop`] was called.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.lock().stopped
    }

    /// What the runs under way run now.
    #[must_use]
    pub fn running(&self) -> Vec<Process> {
        // The scan runs off the lock, so a spawn under this stop does not wait on it.
        let groups: Vec<Group> = self.lock().runs.keys().copied().collect();
        Group::running(&groups)
    }

    /// Starts `command`'s program under this stop, which kills it by `reach`, or nothing once the stop has stopped. The spawn holds the stop's lock, so a stop that comes during it finds the run to kill.
    fn spawn(&self, command: &mut Command, reach: Reach) -> Result<Option<Child>, OsError> {
        let mut slot = self.lock();
        if slot.stopped {
            return Ok(None);
        }
        let child = spawn(command)?;
        let under = Under {
            reach,
            killed: false,
        };
        slot.runs.insert(Group::led_by(&child), under);
        Ok(Some(child))
    }

    /// Takes the run whose program leads `group` out once it has ended, and says whether this stop killed it.
    fn ended(&self, group: Group) -> bool {
        self.lock()
            .runs
            .remove(&group)
            .is_some_and(|under| under.killed)
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Slot {
    /// Kills each run under way, and marks it killed.
    fn kill(&mut self) {
        for (group, under) in &mut self.runs {
            under.reach.kill(*group);
            under.killed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NotWhole;

    fn piece(stream: Stream, text: &'static str) -> Seen {
        Seen::Piece(stream, Chunk::of(text))
    }

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_wait_ends_at_its_line_or_once_the_exit_and_both_pipes_are_heard() {
        let now = Instant::now();
        // The pipes stay open, as when a daemon inherits them.
        let mut launch = Heard::new(2, Some(fair_base::fixed!(LineStart, b"backgrounded")));
        let start = piece(Stream::Out, "Starting background service");
        assert_eq!(launch.hear(start, now), None);
        let line = piece(Stream::Err, "  backgrounded · f8f770b9 · fair-t1\r\n");
        let over = launch.hear(line, now);
        assert_eq!(
            over.map(|over| match over {
                Over::Line(line) => line.to_string(),
                other => format!("{other:?}"),
            }),
            Some("  backgrounded · f8f770b9 · fair-t1".to_owned())
        );
        // The line came on stderr after stdout ended with no newline, and each stream keeps its own.
        let printed = launch.printed();
        assert_eq!(printed.out().to_string(), "Starting background service");
        assert_eq!(
            printed.to_string(),
            "Starting background service\n  backgrounded · f8f770b9 · fair-t1\r\n"
        );

        // Matching the awaited line reads only whole line starts, even when split across pieces.
        let mut mid = Heard::new(2, Some(fair_base::fixed!(LineStart, b"ready")));
        assert_eq!(mid.hear(piece(Stream::Out, "not "), now), None);
        assert_eq!(mid.hear(piece(Stream::Out, "ready\n"), now), None);
        assert_eq!(mid.hear(piece(Stream::Out, "  rea"), now), None);
        assert_eq!(
            mid.hear(piece(Stream::Out, "dy now\n"), now),
            Some(Over::Line(Chunk::of("  ready now\n")))
        );

        let mut refused = Heard::new(2, None);
        for seen in [
            piece(Stream::Err, "refused\r\n"),
            piece(Stream::Out, "listing"),
            Seen::Closed(Stream::Err),
            Seen::Exited(Exit::Code(1)),
        ] {
            assert_eq!(refused.hear(seen, now), None);
        }
        assert_eq!(
            refused.hear(Seen::Closed(Stream::Out), now),
            Some(Over::Exit(Exit::Code(1)))
        );
    }

    #[test]
    fn a_wait_is_due_at_its_bound_or_when_the_output_trailing_its_exit_stops_counting() {
        let now = Instant::now();
        let deadline = now + Duration::from_secs(60);
        let mut endless = Heard::new(2, None);
        assert_eq!(endless.hear(piece(Stream::Out, "more\n"), now), None);
        assert_eq!(
            endless.wait_left(Some(deadline), now),
            Some(Duration::from_secs(60))
        );
        assert_eq!(endless.wait_left(Some(deadline), deadline), None);
        assert_eq!(endless.due(), Over::Bound);

        // A daemon holds the pipes of a program that a signal killed.
        let mut exited = Heard::new(2, None);
        assert_eq!(exited.hear(Seen::Exited(Exit::Signal(9)), now), None);
        assert_eq!(exited.wait_left(Some(deadline), now), Some(TRAIL));
        assert_eq!(exited.wait_left(Some(deadline), now + TRAIL), None);
        assert_eq!(exited.due(), Over::Exit(Exit::Signal(9)));
    }

    #[test]
    fn partial_last_line_is_kept_when_a_run_ends_at_its_bound() {
        let run = Run::new(sh("printf done; sleep 10"), Duration::from_millis(200));
        let end = Processes.wait(run).unwrap();
        assert!(
            matches!(end.by(), By::Bound { running } if !running.is_empty()),
            "{end:?}"
        );
        assert!(
            end.printed().out().to_string().ends_with("done"),
            "{:?}",
            end.printed()
        );
    }

    #[test]
    fn partial_last_line_is_kept_when_a_run_ends_at_its_awaited_line() {
        let run = Run::new(
            sh("printf partial; printf 'ready line\\n' >&2; sleep 10"),
            Duration::from_secs(5),
        )
        .until(fair_base::fixed!(LineStart, b"ready"));
        let end = Processes.wait(run).unwrap();
        assert_eq!(
            end.by().line().map(ToString::to_string),
            Some("ready line".to_owned())
        );
        assert_eq!(end.printed().out().to_string(), "partial");
    }

    #[test]
    fn signal_and_unread_exit_give_a_failed_verdict() {
        let run = Run::new(sh("kill -KILL $$"), Duration::from_secs(5));
        let end = Processes.wait(run).unwrap();
        assert!(matches!(end.by(), By::Exit(Exit::Signal(_))), "{end:?}");
        assert!(end.by().verdict().failed());
        assert!(By::Exit(Exit::Unread).verdict().failed());
    }

    #[test]
    fn whole_stdout_returns_whole_output_on_success_and_refuses_cut_or_failed_runs() {
        let ok = Processes
            .wait(Run::new(sh("printf 'hello'"), Duration::from_secs(5)))
            .unwrap();
        assert_eq!(ok.whole_stdout().unwrap().to_string(), "hello");

        let failed = Processes
            .wait(Run::new(
                sh("printf 'oops'; exit 1"),
                Duration::from_secs(5),
            ))
            .unwrap();
        assert_eq!(failed.whole_stdout(), Err(NotWhole::Failed));

        let over = (HEAD + TAIL) + 1024;
        let cut = Processes
            .wait(Run::new(
                sh(&format!("head -c {over} /dev/zero")),
                Duration::from_secs(10),
            ))
            .unwrap();
        assert!(cut.succeeded(), "{cut:?}");
        assert_eq!(cut.whole_stdout(), Err(NotWhole::Cut(1024)));
    }

    #[test]
    fn line_start_rejects_empty_multiline_and_leading_whitespace() {
        assert_eq!(
            fair_base::fixed!(LineStart, b"backgrounded").to_string(),
            "backgrounded"
        );
        assert!(is_line_start(b"backgrounded"));
        assert!(!is_line_start(b""));
        assert!(!is_line_start(b" ready"));
        assert!(!is_line_start(b"\tready"));
        assert!(!is_line_start(b"a\nb"));
        assert!(!is_line_start(b"a\rb"));
    }
}
