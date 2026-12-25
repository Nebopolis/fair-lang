//! A Unix socket that only this process's user speaks on: where it is
//! bound, its bind, its connections and the sweep of what killed holders
//! left.

use std::fmt;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use fair_base::Digest;
use fair_form::Format as _;

use crate::{HeldPath, OsError};

/// The longest path a Unix socket address holds on every supported Unix (`sun_path` is 104 bytes on macOS/BSD and 108 on Linux), without its closing NUL.
const SOCKET_PATH_MAX: usize = 103;
/// Maximum byte length of a [`ShortPrefix`] so `/tmp/<prefix>-<u32::MAX>/<16-hex>.sock` fits [`SOCKET_PATH_MAX`].
const MAX_SHORT_PREFIX: usize = SOCKET_PATH_MAX - "/tmp/-4294967295/0123456789abcdef.sock".len();

/// Whether `text` is a valid short-socket folder prefix: non-empty ASCII alphanumeric, `-` or `_`,
/// within [`MAX_SHORT_PREFIX`] bytes.
const fn is_short_prefix(text: &str) -> bool {
    todo!()
}

/// Validated prefix for a short Unix socket directory under `/tmp/<prefix>-<uid>`: a single ASCII
/// filename component bounded so `/tmp/<prefix>-<max_uid>/<digest>.sock` fits [`SOCKET_PATH_MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortPrefix(&'static str);

impl ShortPrefix {
    /// A fixed prefix built at compile time through [`fair_base::fixed!`].
    ///
    /// # Panics
    /// When `value` is not 1..=65 ASCII letters, digits, `-`, or `_`.
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(value: &'static str) -> ShortPrefix {
        todo!()
    }
}

impl fmt::Display for ShortPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Where a socket for `wanted` is bound: `wanted` when it fits a socket address, else a short path named by a hash of it in the folder `/tmp/<prefix>-<uid>` of the owner of `wanted`'s checkout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocketAt {
    wanted: PathBuf,
    path: PathBuf,
    /// The short folder and its owner, whether or not the path is in it, which a sweep reads.
    short: PathBuf,
    owner: u32,
}

impl SocketAt {
    /// Where the socket `wanted` is bound, its short folder named by `prefix` and owned by the owner of `owner_of` (falling back to this process's user when `owner_of` cannot be read). The short path depends on nothing in the environment.
    #[must_use]
    pub fn of(wanted: &Path, owner_of: &Path, prefix: &ShortPrefix) -> SocketAt {
        todo!()
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        todo!()
    }

    /// Whether its path is a short one, in the short folder.
    fn is_short(&self) -> bool {
        todo!()
    }
}

/// A Unix socket bound at a path its process holds while it lives ([`HeldPath`]), which takes only peers that run as this process's user.
#[derive(Debug)]
pub struct UserSocket {
    listener: UnixListener,
    user: u32,
    /// Dropped after the listener, which removes the socket file.
    _held: HeldPath,
}

impl UserSocket {
    /// Binds at `at`; none while another live process holds it. Makes the short folder at mode 0o700, refuses one another user owns or that this call cannot make its own, closes one open to others, and replaces a stale socket file.
    ///
    /// # Errors
    /// The folder or the socket cannot be made, the short folder is another user's, or another process keeps the folder's lock.
    pub fn bind(at: &SocketAt) -> Result<Option<UserSocket>, OsError> {
        todo!()
    }

    /// The next connection whose peer runs as this process's user; a process of another user is dropped unanswered.
    ///
    /// # Errors
    /// The accept fails.
    pub fn accept(&self) -> io::Result<UserStream> {
        todo!()
    }

    /// Connects to the socket at `at`; none when nothing listens; refuses a listener of another user before anything is sent.
    ///
    /// # Errors
    /// The connect fails for a reason other than no listener, or another user's process serves the socket.
    pub fn connect(at: &SocketAt) -> Result<Option<UserStream>, OsError> {
        todo!()
    }

    /// Removes what killed processes left in `at`'s folder, and in the short folder while it is its owner's and closed to others.
    pub fn sweep(at: &SocketAt) {
        todo!()
    }
}

/// One connection of a [`UserSocket`]; it reads and writes, also through `&UserStream`.
#[derive(Debug)]
pub struct UserStream(UnixStream);

impl UserStream {
    /// Bounds how long a read waits; none waits for ever.
    ///
    /// # Errors
    /// The system refuses the bound.
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        todo!()
    }
}

impl io::Read for UserStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        todo!()
    }
}

impl io::Read for &UserStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        todo!()
    }
}

impl io::Write for UserStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        todo!()
    }

    fn flush(&mut self) -> io::Result<()> {
        todo!()
    }
}

impl io::Write for &UserStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        todo!()
    }

    fn flush(&mut self) -> io::Result<()> {
        todo!()
    }
}

/// The user this process runs as.
fn me() -> u32 {
    todo!()
}

/// The user of the process at the other end of `stream`.
#[cfg(target_os = "linux")]
fn peer_user(stream: &UnixStream) -> io::Result<u32> {
    todo!()
}

/// The user of the process at the other end of `stream`.
#[cfg(not(target_os = "linux"))]
fn peer_user(stream: &UnixStream) -> io::Result<u32> {
    todo!()
}

/// Makes `dir` ready to hold the short socket paths of user `owner`, closed to other users.
///
/// # Errors
/// When `dir` is not a directory that `owner` owns.
fn ready_short_dir(dir: &Path, owner: u32) -> Result<(), OsError> {
    todo!()
}

fn open_to_others(meta: &fs::Metadata) -> bool {
    todo!()
}

/// Sweeps `dir`, which holds the short socket paths of user `owner`, while it is a directory that `owner` owns and that is closed to other users.
fn sweep_short(dir: &Path, owner: u32) {
    todo!()
}

#[cfg(test)]
mod tests {
    use crate::{Scratch, WholeFile as _};

    use super::*;

    #[test]
    fn a_path_too_deep_for_a_socket_address_gets_a_short_one() {
        todo!()
    }

    #[test]
    fn short_prefix_enforces_single_component_and_socket_path_bound() {
        todo!()
    }

    #[test]
    fn a_short_socket_directory_serves_only_closed_and_owned_by_its_owner() {
        todo!()
    }

    #[test]
    fn a_sweep_leaves_a_short_socket_directory_alone_while_it_is_open_to_others() {
        todo!()
    }
}
