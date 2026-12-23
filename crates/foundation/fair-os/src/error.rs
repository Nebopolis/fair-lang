//! Why the operating system did not do what a caller asked, and its words,
//! sealed with its facts.

use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use fair_base::Failure;
use serde::{Deserialize, Serialize};

/// A program as a command names it: a name the search path finds, or a
/// path. It shows, and is saved, as the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Program(PathBuf);

impl Program {
    /// The program `path` names, for a test's scripted error.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn at(path: &Path) -> Program {
        Program(path.to_path_buf())
    }

    /// The file this process runs, as the kernel names it.
    ///
    /// # Errors
    /// The kernel's link to it does not read.
    pub fn this() -> Result<Program, OsError> {
        std::env::current_exe()
            .map(Program)
            .map_err(|error| OsError::not_read(PathBuf::from("/proc/self/exe"), error.kind()))
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Failed {
    /// A program did not start.
    Spawn {
        /// The program.
        program: Program,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// A file was not written, and is as it was.
    Unwritten {
        /// The file.
        path: PathBuf,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// A file was moved into place, and the sync of its directory failed, so a crash may lose it.
    Unsynced {
        /// The file.
        path: PathBuf,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// A lock file was not opened, locked, or written while held.
    Unlocked {
        /// The lock file.
        path: PathBuf,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// A record file was not read, or holds no such record.
    Unread {
        /// The file.
        path: PathBuf,
        /// Why, as the operating system's kind of error (`InvalidData` or `UnexpectedEof` for a record that does not decode).
        kind: ErrorKind,
    },
    /// A whole line of a log holds no such record.
    UnreadLine {
        /// The log.
        path: PathBuf,
        /// The line, from 1.
        line: usize,
        /// Why, the decoder's fault.
        why: fair_base::Foreign,
    },
    /// What is at a path, or a folder's entries, did not read.
    Unseen {
        /// The path.
        path: PathBuf,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// A socket was not bound, connected or read.
    Socket {
        /// The socket.
        path: PathBuf,
        /// Why, as the operating system's kind of error.
        kind: ErrorKind,
    },
    /// The folder of a socket's short path is not a folder its owner owns.
    ForeignFolder {
        /// The folder.
        dir: PathBuf,
        /// The user who must own it.
        owner: u32,
    },
    /// Another process kept a folder's lock past the wait, so no path in it was claimed.
    Busy {
        /// The folder's lock.
        lock: PathBuf,
        /// The path that was not claimed.
        path: PathBuf,
    },
    /// Another user serves a socket.
    ForeignPeer {
        /// The socket.
        path: PathBuf,
        /// The user that serves it.
        peer: u32,
        /// The user this process runs as.
        user: u32,
    },
}

/// Why the operating system did not do what a caller asked: a program did not start, a file was not written or locked, or a record was not read. Only this crate makes one, so its words are the system's as this crate reports them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsError(Failed);

impl OsError {
    /// The program at `program` did not start, or did not become this process, for `err`.
    #[must_use]
    pub(crate) fn unstarted(program: &Path, err: &std::io::Error) -> OsError {
        OsError(Failed::Spawn {
            program: Program(program.to_path_buf()),
            kind: err.kind(),
        })
    }

    /// The program `program` did not start, of `kind`, for a test's scripted error.
    #[cfg(feature = "fake")]
    #[must_use]
    pub fn not_started(program: Program, kind: ErrorKind) -> OsError {
        OsError(Failed::Spawn { program, kind })
    }

    /// The file at `path` was not written, for `err`.
    #[must_use]
    pub(crate) fn unwritten(path: &Path, err: &std::io::Error) -> OsError {
        OsError::not_written(path.to_path_buf(), err.kind())
    }

    /// The file `path` was not written, of `kind`.
    pub(crate) fn not_written(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Unwritten { path, kind })
    }

    /// The file `path` was moved into place, and its directory did not sync, of `kind`.
    pub(crate) fn not_synced(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Unsynced { path, kind })
    }

    /// The lock file `path` was not opened, locked or written, of `kind`.
    pub(crate) fn not_locked(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Unlocked { path, kind })
    }

    /// The record file `path` was not read, of `kind`.
    pub(crate) fn not_read(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Unread { path, kind })
    }

    /// The line `line` of the log `path` holds no such record, as `why` says.
    pub(crate) fn line_not_read(path: PathBuf, line: usize, why: fair_form::Fault) -> OsError {
        let why = fair_base::Foreign::new(why);
        OsError(Failed::UnreadLine { path, line, why })
    }

    /// What is at `path` did not read, of `kind`.
    pub(crate) fn not_seen(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Unseen { path, kind })
    }

    /// The socket `path` was not bound, connected or read, of `kind`.
    pub(crate) fn socket(path: PathBuf, kind: ErrorKind) -> OsError {
        OsError(Failed::Socket { path, kind })
    }

    /// The folder `dir` of a socket's short path is not one that `owner` owns.
    pub(crate) fn foreign_folder(dir: PathBuf, owner: u32) -> OsError {
        OsError(Failed::ForeignFolder { dir, owner })
    }

    /// Another process kept the folder's lock `lock` past the wait, so `path` was not claimed.
    pub(crate) fn busy(lock: PathBuf, path: PathBuf) -> OsError {
        OsError(Failed::Busy { lock, path })
    }

    /// User `peer` serves the socket `path`, not `user`.
    pub(crate) fn foreign_peer(path: PathBuf, peer: u32, user: u32) -> OsError {
        OsError(Failed::ForeignPeer { path, peer, user })
    }

    /// What failed: the file, the folder, the socket, or the program that did not start.
    #[must_use]
    pub fn path(&self) -> &Path {
        match &self.0 {
            Failed::Spawn { program, .. } => &program.0,
            Failed::Unwritten { path, .. }
            | Failed::Unsynced { path, .. }
            | Failed::Unlocked { path, .. }
            | Failed::Unread { path, .. }
            | Failed::UnreadLine { path, .. }
            | Failed::Unseen { path, .. }
            | Failed::Socket { path, .. }
            | Failed::ForeignPeer { path, .. }
            | Failed::Busy { path, .. } => path,
            Failed::ForeignFolder { dir, .. } => dir,
        }
    }

    /// The operating system's kind of the failure, `InvalidData` for a line of a log that holds no such record, `PermissionDenied` for a socket or short-path folder of another user's, and `WouldBlock` when a folder lock is busy.
    #[must_use]
    pub fn io_kind(&self) -> ErrorKind {
        match &self.0 {
            Failed::Spawn { kind, .. }
            | Failed::Unwritten { kind, .. }
            | Failed::Unsynced { kind, .. }
            | Failed::Unlocked { kind, .. }
            | Failed::Unread { kind, .. }
            | Failed::Unseen { kind, .. }
            | Failed::Socket { kind, .. } => *kind,
            Failed::UnreadLine { .. } => ErrorKind::InvalidData,
            Failed::ForeignFolder { .. } | Failed::ForeignPeer { .. } => {
                ErrorKind::PermissionDenied
            }
            Failed::Busy { .. } => ErrorKind::WouldBlock,
        }
    }
}

/// A program that did not start is a process's failure, a busy folder lock or a socket/folder of another user's is refused, and a file or socket that failed is the disk's.
impl fair_base::Fails for OsError {
    fn failure(&self) -> Failure {
        match &self.0 {
            Failed::Spawn { .. } => Failure::PROCESS,
            Failed::ForeignFolder { .. } | Failed::ForeignPeer { .. } | Failed::Busy { .. } => {
                Failure::REFUSED
            }
            Failed::Unwritten { .. }
            | Failed::Unsynced { .. }
            | Failed::Unlocked { .. }
            | Failed::Unread { .. }
            | Failed::UnreadLine { .. }
            | Failed::Unseen { .. }
            | Failed::Socket { .. } => Failure::IO,
        }
    }
}

// The words of each case of `Failed`, as the system reports them.
fair_base::error!(OsError(Failed): fair_base::Cited {
    Failed::Spawn { program, kind } => ["`", text(program), "` did not start: ", text(kind)],
    Failed::Unwritten { path, kind } => [text(path.display()), " was not written: ", text(kind)],
    Failed::Unsynced { path, kind } => [text(path.display()), " was written, and its directory did not sync: ", text(kind)],
    Failed::Unlocked { path, kind } => ["the lock ", text(path.display()), " was not taken or written: ", text(kind)],
    Failed::Unread { path, kind } => ["the record ", text(path.display()), " was not read: ", text(kind)],
    Failed::UnreadLine { path, line, why } => ["line ", text(line), " of ", text(path.display()), " was not read: ", source(why)],
    Failed::Unseen { path, kind } => [text(path.display()), " was not read: ", text(kind)],
    Failed::Socket { path, kind } => ["the socket ", text(path.display()), " failed: ", text(kind)],
    Failed::Busy { lock, path } => ["another process has held ", text(lock.display()), " for over ", text(crate::HeldPath::WAIT.as_secs()), " seconds, so ", text(path.display()), " cannot be claimed. It may be a process of another user that opened the file before its directory closed. End that process, or remove ", text(lock.display())],
    Failed::ForeignFolder { dir, owner } => ["the socket's folder ", text(dir.display()), " is not a directory that user ", text(owner), " owns. Have its owner or root remove it, or move the project to a shorter path"],
    Failed::ForeignPeer { path, peer, user } => ["the socket ", text(path.display()), " is served by user ", text(peer), ", not by user ", text(user), " that this process runs as, so nothing is sent to it. Have user ", text(peer), " or root stop that process"],
});
