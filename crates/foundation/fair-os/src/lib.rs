//! What a crate asks of the operating system, and the one crate that reads,
//! runs or writes outside the process: the disk, standard input, the
//! environment and a program's pipes, each read into a form its owner
//! holds ([`Disk`], [`Stdin`], [`Env`], [`LinesOf`], [`Emitted`]),
//! a file streamed and read only here ([`FileStream`]), what is at a path
//! and a folder's entries ([`Facts`], [`Entry`]), this process's folders
//! ([`Places`]), a folder made for one use ([`Scratch`]), a socket only
//! this process's user speaks on ([`UserSocket`]), a program run to a bound in a
//! process group of its own, the processes of this machine, a file written
//! beside its path and moved into place, an exclusive lock on a file, and a
//! path held while its process lives, which a sweep removes once its
//! process ended ([`HeldPath`]). It also runs a caller's work on several
//! threads at once ([`side_by_side`]).
//!
//! Every program runs through a [`Runner`]: [`Processes`] starts it as a
//! process, and with the `fake` feature [`Scripted`] answers it in a test.
//! A run's [`End`] says who ended it, with what its program printed: its
//! program exited, it printed the line the run waited for, its [`Stop`]
//! killed it, or its bound did, naming each [`Process`] its group still ran.
//! An end shows in one way, its `Display`. A run ends with its process
//! group gone: its program, and every process it started that stayed in its
//! group, are killed as it ends, and its program is reaped. There are two
//! exceptions. A run built [`Run::leaving`] has a program that starts what
//! is meant to outlive it: its end leaves its group running, and only its
//! bound or its stop kills its program, alone. And the threads that end and
//! reap a run are this process's, so a run still under way when this
//! process ends or replaces itself with `exec` is neither killed nor reaped
//! by it: a caller stops its runs first.

#![forbid(unsafe_code)]
#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// Work done side by side on this process's threads.
mod beside;
/// What the disk holds at a path, and the moves, links and modes a caller makes there.
mod disk;
/// The reads of the outside world, each into a form: the disk, standard input, the environment and a program's pipes.
mod edge;
/// How a run ended, who ended it, and what its program printed.
mod end;
/// Why the operating system did not do what a caller asked.
mod error;
#[cfg(feature = "fake")]
/// A runner that starts nothing, for a caller's tests.
mod fake;
/// A file written beside its path and moved into place.
mod file;
/// A path held while its process lives, and the sweep of what ended holders left.
mod held;
/// An exclusive lock on a file.
mod lock;
/// A log of records, one JSON line each.
mod log;
/// The folders a process starts with, and a folder made for one use.
mod places;
/// The processes of this machine, and the kill of a process group.
mod process;
/// A program run to a bound, the runner that runs it, and the stop that ends it.
mod run;
/// A Unix socket that only this process's user speaks on.
mod socket;
/// A working tree on disk implementing the files read/write pathway.
mod tree;

pub use beside::{cores, on_each_core, side_by_side};
pub use disk::{Entry, Facts};
pub use edge::Chunk;
pub use edge::{Disk, Emitted, Env, FileStream, LinesOf, NextLine, Stdin, WakingLines};
pub use end::{By, End, Exit, NotWhole, Printed, PrintedExcerpt};
pub use error::{OsError, Program};
#[cfg(feature = "fake")]
pub use fake::{Handling, Scripted};
pub use file::WholeFile;
pub use held::{DirPrefix, HeldPath};
pub use lock::FileLock;
pub use log::LineLog;
pub use places::{Places, Scratch};
pub use process::{Pid, Process};
pub use run::{LineStart, Processes, Run, Runner, Stop};
pub use socket::{ShortPrefix, SocketAt, UserSocket, UserStream};
pub use tree::WorkingTree;
