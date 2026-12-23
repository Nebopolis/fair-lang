//! A job by its checkout, and the place of a checkout's runtime folder: the
//! values the protocol, the repository and the host all name, with no I/O.

use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::{Digest, RepoDir, SavedWord, ShortHash, Unparsed};
use fair_derive::Leaf;
use fair_form::Format as _;

/// A job's id: the digest of its checkout's root, spelled as eight hex digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Leaf, SavedWord)]
pub struct JobHash(ShortHash);

/// A path with each link and `..` resolved, as the disk named it when it was read. Only fair-os, which reads the disk, makes one, so a value of it was resolved.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Resolved(PathBuf);

impl Resolved {
    /// `path`, as the disk resolved it. The root `clippy.toml`'s readers block holds that only fair-os calls this.
    #[must_use]
    pub fn read_off_disk(path: PathBuf) -> Resolved {
        Resolved(path)
    }
}

impl std::ops::Deref for Resolved {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl JobHash {
    /// The job of the checkout at `root`.
    #[must_use]
    pub fn of(root: &Resolved) -> JobHash {
        // A digest reads any bytes, so the read does not fail.
        let digest = Digest::read_os(root.as_os_str()).unwrap_or(Digest::of(&[]));
        JobHash(ShortHash::spread(digest))
    }

    /// Its hash, which names the job's refs.
    #[must_use]
    pub fn hash(self) -> ShortHash {
        self.0
    }
}

/// The job eight hex digits spell.
impl FromStr for JobHash {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<JobHash, Unparsed> {
        (text.parse::<ShortHash>())
            .map(JobHash)
            .map_err(|_| Unparsed::new("job", text))
    }
}

impl crate::Word for JobHash {
    fn word(&self) -> impl fmt::Display + '_ {
        crate::Word::word(&self.0)
    }
}

/// The runtime folder of a checkout: this machine's state of a job, which git does not track. Only this value names the folder; the claim on the checkout makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeDir {
    dir: PathBuf,
}

impl RuntimeDir {
    /// The folder's name at a checkout's root.
    const NAME: &'static str = ".fairbanks";

    /// The runtime folder of the checkout at `root`, as it is.
    #[must_use]
    pub fn of(root: &Path) -> RuntimeDir {
        RuntimeDir {
            dir: root.join(Self::NAME),
        }
    }

    /// The folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// The folder as a path from a checkout's root, which a walk of a folder on disk never enters.
    #[must_use]
    pub fn at_root() -> RepoDir {
        fair_base::fixed!(RepoDir, RuntimeDir::NAME)
    }
}
