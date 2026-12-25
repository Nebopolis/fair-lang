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
    todo!()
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
        todo!()
    }
}

impl fmt::Display for LineStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }

    /// Feeds `input` printed to its stdin, then closes it.
    ///
    /// # Errors
    /// Returns an [`OsError`] with `Failure::PROCESS` when the value does not print, so the program cannot start.
    pub fn stdin(self, input: &dyn Print) -> Result<Run, OsError> {
        todo!()
    }

    /// Ends the run at the first line on either stream that starts with `start` past its leading blanks, which its end gives back.
    #[must_use]
    pub fn until(self, start: LineStart) -> Run {
        todo!()
    }

    /// Ends it when `stop` says, and starts nothing once `stop` has stopped.
    #[must_use]
    pub fn stopped_by(self, stop: &Stop) -> Run {
        todo!()
    }

    /// Leaves what its program starts running when it ends, since that is meant to outlive it: its bound or its stop kills its program alone, and its line or its program's exit kills nothing.
    #[must_use]
    pub fn leaving(self) -> Run {
        todo!()
    }

    /// The program, its arguments, its directory and its environment.
    #[must_use]
    pub fn command(&self) -> &Command {
        todo!()
    }

    /// The start of the line that ends it, if any, for a test's scripted runner.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn awaited(&self) -> Option<&LineStart> {
        todo!()
    }

    /// Whether its end leaves what its program starts running, for a test's scripted runner.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn leaves(&self) -> bool {
        todo!()
    }

    /// The stop that ends it, if it was given one, which the fake runner reads as the real one does.
    #[cfg(feature = "fake")]
    pub(crate) fn stop(&self) -> Option<&Stop> {
        todo!()
    }

    /// Starts its program in a group of its own, unless its stop has stopped, with a thread that waits for its exit, one that reads each pipe and one that feeds its stdin.
    fn start(self, printing: Printing) -> Result<Option<Started>, OsError> {
        todo!()
    }
}

/// Starts `command`'s program.
fn spawn(command: &mut Command) -> Result<Child, OsError> {
    todo!()
}

/// How `child` exited, read without reaping it.
fn exit_of(child: &Child) -> Exit {
    todo!()
}

/// How a program that `status` says has ended exited.
fn exit(status: &WaitIdStatus) -> Exit {
    todo!()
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
        todo!()
    }

    fn detach(&self, run: Run) -> Result<(), OsError> {
        todo!()
    }
}

impl Processes {
    /// Runs `run` until it ends. Each line of its stdout, up to 4 MiB, goes to `took`; a line `took` declines goes to this process's stderr, and its stderr goes there as it comes. The end keeps the stdout `took` declined and the stderr, each cut to its head and tail.
    ///
    /// # Errors
    /// Its program does not start.
    pub fn stream(&self, run: Run, took: &mut dyn FnMut(&Chunk) -> bool) -> Result<End, OsError> {
        todo!()
    }

    /// Replaces this process with `command`'s program, which keeps its pid, standard input and standard output; returns only when the exec fails, as why.
    #[must_use]
    pub fn exec(&self, mut command: Command) -> OsError {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Kills what a run whose program leads `group` leaves behind at its end `by`.
    fn end(self, group: Group, by: &By) {
        todo!()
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
        todo!()
    }
}

impl Drop for FinishGuard {
    fn drop(&mut self) {
        todo!()
    }
}

impl Started {
    /// Waits until the run is over, kills what its end kills, and lets its program be reaped. With `took`, each piece of stdout goes to it first, and one it declines, with each piece of stderr, goes to this process's stderr before the end keeps it.
    fn finish(self, mut took: Option<&mut dyn FnMut(&Chunk) -> bool>) -> End {
        todo!()
    }
}

/// Reads `pipe` to its end in pieces, sending raw reads immediately for [`Printing::Read`]
/// and complete lines for [`Printing::Streamed`]. Once the collector has gone it reads on,
/// so a daemon that inherited the pipe never sees it close.
fn read_pieces(pipe: impl Pipe, stream: Stream, send: SyncSender<Seen>, printing: Printing) {
    todo!()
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
        todo!()
    }

    /// Flushes any trailing partial line at EOF, returning it when it starts with `start` past its leading blanks.
    fn flush(&mut self, start: &LineStart) -> Option<Chunk> {
        todo!()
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
        todo!()
    }

    /// Appends `piece` to `stream`'s emitted output without checking for an awaited line.
    fn push_piece(&mut self, stream: Stream, piece: &Chunk) {
        todo!()
    }

    /// Records one pipe closing.
    fn close(&mut self) {
        todo!()
    }

    /// Takes in `seen`, seen at `now`, and says why the wait is over once it is.
    fn hear(&mut self, seen: Seen, now: Instant) -> Option<Over> {
        todo!()
    }

    /// How long to wait at `now` for what is seen next, or `None` once the wait is due: at `deadline`, or when the output trailing the exit stops counting.
    fn wait_left(&self, deadline: Option<Instant>, now: Instant) -> Option<Duration> {
        todo!()
    }

    /// Why the wait is over once due: the program exited, or it still runs at the bound.
    fn due(&self) -> Over {
        todo!()
    }

    /// What the program printed, stream by stream.
    fn printed(self) -> Printed {
        todo!()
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
        todo!()
    }

    /// Whether [`Stop::stop`] was called.
    #[must_use]
    pub fn stopped(&self) -> bool {
        todo!()
    }

    /// What the runs under way run now.
    #[must_use]
    pub fn running(&self) -> Vec<Process> {
        todo!()
    }

    /// Starts `command`'s program under this stop, which kills it by `reach`, or nothing once the stop has stopped. The spawn holds the stop's lock, so a stop that comes during it finds the run to kill.
    fn spawn(&self, command: &mut Command, reach: Reach) -> Result<Option<Child>, OsError> {
        todo!()
    }

    /// Takes the run whose program leads `group` out once it has ended, and says whether this stop killed it.
    fn ended(&self, group: Group) -> bool {
        todo!()
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        todo!()
    }
}

impl Slot {
    /// Kills each run under way, and marks it killed.
    fn kill(&mut self) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NotWhole;

    fn piece(stream: Stream, text: &'static str) -> Seen {
        todo!()
    }

    fn sh(script: &str) -> Command {
        todo!()
    }

    #[test]
    fn a_wait_ends_at_its_line_or_once_the_exit_and_both_pipes_are_heard() {
        todo!()
    }

    #[test]
    fn a_wait_is_due_at_its_bound_or_when_the_output_trailing_its_exit_stops_counting() {
        todo!()
    }

    #[test]
    fn partial_last_line_is_kept_when_a_run_ends_at_its_bound() {
        todo!()
    }

    #[test]
    fn partial_last_line_is_kept_when_a_run_ends_at_its_awaited_line() {
        todo!()
    }

    #[test]
    fn signal_and_unread_exit_give_a_failed_verdict() {
        todo!()
    }

    #[test]
    fn whole_stdout_returns_whole_output_on_success_and_refuses_cut_or_failed_runs() {
        todo!()
    }

    #[test]
    fn line_start_rejects_empty_multiline_and_leading_whitespace() {
        todo!()
    }
}
