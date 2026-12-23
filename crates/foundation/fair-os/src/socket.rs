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
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_SHORT_PREFIX {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')) {
            return false;
        }
        at += 1;
    }
    true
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
        assert!(
            is_short_prefix(value),
            "a short socket prefix is 1..=65 ASCII letters, digits, `-` or `_`"
        );
        ShortPrefix(value)
    }
}

impl fmt::Display for ShortPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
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
        let owner = fs::metadata(owner_of).map_or_else(|_| me(), |meta| meta.uid());
        let short = PathBuf::from(format!("/tmp/{prefix}-{owner}"));
        let path = if wanted.as_os_str().len() <= SOCKET_PATH_MAX {
            wanted.to_path_buf()
        } else {
            // A digest reads any bytes, so the read does not fail.
            let digest = Digest::read_os(wanted.as_os_str()).unwrap_or_else(|_| Digest::of(&[]));
            short.join(format!("{digest}.sock"))
        };
        SocketAt {
            wanted: wanted.to_path_buf(),
            path,
            short,
            owner,
        }
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether its path is a short one, in the short folder.
    fn is_short(&self) -> bool {
        self.path != self.wanted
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
        if at.is_short() {
            ready_short_dir(&at.short, at.owner)?;
        }
        let path = at.path();
        let Some(held) = HeldPath::claim(path)? else {
            return Ok(None);
        };
        let unbound = |error: io::Error| OsError::socket(path.to_path_buf(), error.kind());
        let listener = match UnixListener::bind(path) {
            Err(error) if error.kind() == ErrorKind::AddrInUse => {
                fs::remove_file(path).map_err(unbound)?;
                UnixListener::bind(path).map_err(unbound)?
            }
            bound => bound.map_err(unbound)?,
        };
        Ok(Some(UserSocket {
            listener,
            user: me(),
            _held: held,
        }))
    }

    /// The next connection whose peer runs as this process's user; a process of another user is dropped unanswered.
    ///
    /// # Errors
    /// The accept fails.
    pub fn accept(&self) -> io::Result<UserStream> {
        loop {
            let (stream, _) = self.listener.accept()?;
            if peer_user(&stream).is_ok_and(|peer| peer == self.user) {
                return Ok(UserStream(stream));
            }
        }
    }

    /// Connects to the socket at `at`; none when nothing listens; refuses a listener of another user before anything is sent.
    ///
    /// # Errors
    /// The connect fails for a reason other than no listener, or another user's process serves the socket.
    pub fn connect(at: &SocketAt) -> Result<Option<UserStream>, OsError> {
        let path = at.path();
        let failed = |error: io::Error| OsError::socket(path.to_path_buf(), error.kind());
        let stream = match UnixStream::connect(path) {
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                return Ok(None);
            }
            connected => connected.map_err(failed)?,
        };
        let user = me();
        let peer = peer_user(&stream).map_err(failed)?;
        if peer != user {
            return Err(OsError::foreign_peer(path.to_path_buf(), peer, user));
        }
        Ok(Some(UserStream(stream)))
    }

    /// Removes what killed processes left in `at`'s folder, and in the short folder while it is its owner's and closed to others.
    pub fn sweep(at: &SocketAt) {
        if let Some(folder) = at.wanted.parent() {
            HeldPath::sweep(folder);
        }
        sweep_short(&at.short, at.owner);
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
        self.0.set_read_timeout(timeout)
    }
}

impl io::Read for UserStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}

impl io::Read for &UserStream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        (&self.0).read(into)
    }
}

impl io::Write for UserStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl io::Write for &UserStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        (&self.0).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&self.0).flush()
    }
}

/// The user this process runs as.
fn me() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// The user of the process at the other end of `stream`.
#[cfg(target_os = "linux")]
fn peer_user(stream: &UnixStream) -> io::Result<u32> {
    Ok(rustix::net::sockopt::socket_peercred(stream)?.uid.as_raw())
}

/// The user of the process at the other end of `stream`.
#[cfg(not(target_os = "linux"))]
fn peer_user(stream: &UnixStream) -> io::Result<u32> {
    let (uid, _gid) = nix::unistd::getpeereid(stream)?;
    Ok(uid.as_raw())
}

/// Makes `dir` ready to hold the short socket paths of user `owner`, closed to other users.
///
/// # Errors
/// When `dir` is not a directory that `owner` owns.
fn ready_short_dir(dir: &Path, owner: u32) -> Result<(), OsError> {
    let unwritten = |error: io::Error| OsError::not_written(dir.to_path_buf(), error.kind());
    let made = match fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
        Err(error) => return Err(unwritten(error)),
    };
    let meta = fs::symlink_metadata(dir).map_err(unwritten)?;
    if !meta.is_dir() || meta.uid() != owner {
        // A process that is not the owner leaves no directory the owner cannot use.
        if made {
            let _ = fs::remove_dir(dir);
        }
        return Err(OsError::foreign_folder(dir.to_path_buf(), owner));
    }
    if open_to_others(&meta) {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(unwritten)?;
    }
    Ok(())
}

fn open_to_others(meta: &fs::Metadata) -> bool {
    meta.mode() & 0o077 != 0
}

/// Sweeps `dir`, which holds the short socket paths of user `owner`, while it is a directory that `owner` owns and that is closed to other users.
fn sweep_short(dir: &Path, owner: u32) {
    let closed = fs::symlink_metadata(dir)
        .is_ok_and(|meta| meta.is_dir() && meta.uid() == owner && !open_to_others(&meta));
    if closed {
        HeldPath::sweep(dir);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Scratch, WholeFile as _};

    use super::*;

    #[test]
    fn a_path_too_deep_for_a_socket_address_gets_a_short_one() {
        let base = Scratch::new().unwrap();
        let deep = base.path().join("d".repeat(60)).join("e".repeat(60));
        let prefix = fair_base::fixed!(ShortPrefix, "fair-os-test");
        let at = SocketAt::of(&deep.join("host.sock"), base.path(), &prefix);
        let owner = fs::metadata(base.path()).unwrap().uid();
        assert!(at.path().starts_with(format!("/tmp/fair-os-test-{owner}")));
        assert!(at.path().as_os_str().len() <= SOCKET_PATH_MAX);
        let near = base.path().join("host.sock");
        assert_eq!(SocketAt::of(&near, base.path(), &prefix).path(), near);
    }

    #[test]
    fn short_prefix_enforces_single_component_and_socket_path_bound() {
        assert_eq!(
            fair_base::fixed!(ShortPrefix, "fair-lang").to_string(),
            "fair-lang"
        );
        assert!(is_short_prefix("fair-lang"));
        assert!(!is_short_prefix(""));
        assert!(!is_short_prefix("a/b"));
        assert!(!is_short_prefix(".."));
        assert!(is_short_prefix(&"a".repeat(MAX_SHORT_PREFIX)));
        assert!(!is_short_prefix(&"a".repeat(MAX_SHORT_PREFIX + 1)));
    }

    #[test]
    fn a_short_socket_directory_serves_only_closed_and_owned_by_its_owner() {
        let base = Scratch::new().unwrap();
        let me = fs::metadata(base.path()).unwrap().uid();
        let dir = base.path().join("short");
        let mode = || fs::metadata(&dir).unwrap().mode() & 0o777;
        ready_short_dir(&dir, me).unwrap();
        assert_eq!(mode(), 0o700);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        ready_short_dir(&dir, me).unwrap();
        assert_eq!(mode(), 0o700);
        // Another user's directory, or a link in its place, is refused.
        assert_eq!(
            ready_short_dir(&dir, me + 1).map_err(|error| error.io_kind()),
            Err(ErrorKind::PermissionDenied)
        );
        let link = base.path().join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(ready_short_dir(&link, me).is_err());
    }

    #[test]
    fn a_sweep_leaves_a_short_socket_directory_alone_while_it_is_open_to_others() {
        let base = Scratch::new().unwrap();
        let me = fs::metadata(base.path()).unwrap().uid();
        let dir = base.path().join("short");
        ready_short_dir(&dir, me).unwrap();
        // A killed holder leaves its socket and a lock file no one holds.
        let killed = dir.join("0a1b2c3d4e5f6a7b.sock");
        killed.mark().unwrap();
        (dir.join("0a1b2c3d4e5f6a7b.sock.held")).mark().unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        sweep_short(&dir, me);
        assert!(killed.exists());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        sweep_short(&dir, me + 1);
        assert!(killed.exists());
        sweep_short(&dir, me);
        assert!(!killed.exists());
    }
}
