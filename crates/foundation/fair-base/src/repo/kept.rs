//! The folders the host keeps, and the one rule of where a deliverable's
//! path may lie beside them.

use crate::{DesignHome, RepoDir, RepoPath};

/// The shared folder's name at a repository's top.
const SHARED: &str = ".fair";

/// What a deliverable places at a repository path, as [`KeptFolder::refuses`]
/// decides whether a kept folder refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliverablePlace<'a> {
    /// A code folder: its stages write its files into git, whether or not `ephemeral` is set.
    CodeFolder(&'a RepoDir),
    /// A single file (such as a page): its stages write the file into git, whether or not `ephemeral` is set.
    File(&'a RepoPath),
    /// A plain folder: stages write it into git unless `ephemeral` is set.
    PlainFolder(&'a RepoDir),
}

/// A folder of a repository the host keeps, which no task writes but where
/// its own kind's kept folder or the engine's files lie: the design folder,
/// or the shared folder beside it. A deliverable's path lies outside both,
/// except an ephemeral plain folder (not a code folder or a file) strictly
/// under the shared folder, which no stage writes into git.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptFolder {
    /// The design folder: the design's own files, which only the language's change of them writes.
    Design,
    /// The shared folder: the engine's record and rows, and each kind's kept folder.
    Shared,
}

impl KeptFolder {
    /// Every folder the host keeps, in order: the design folder, then the shared folder.
    pub const ALL: [KeptFolder; 2] = [KeptFolder::Design, KeptFolder::Shared];

    /// The kept folder `path` lies in; none where it lies in neither.
    #[must_use]
    pub fn of(path: &RepoPath) -> Option<KeptFolder> {
        KeptFolder::ALL
            .into_iter()
            .find(|kept| kept.dir().holds(path).is_some())
    }

    /// The kept folder `dir` lies in (including the kept folder itself); none where it lies in neither.
    #[must_use]
    pub fn of_dir(dir: &RepoDir) -> Option<KeptFolder> {
        KeptFolder::ALL
            .into_iter()
            .find(|kept| dir.lies_in(&kept.dir()))
    }

    /// Its directory.
    #[must_use]
    pub const fn dir(self) -> RepoDir {
        match self {
            KeptFolder::Design => crate::fixed!(RepoDir, crate::design::DESIGN),
            KeptFolder::Shared => crate::fixed!(RepoDir, SHARED),
        }
    }

    /// The folder that refuses a deliverable at `place` of the design at
    /// `home`, where `ephemeral` holds when the deliverable is declared
    /// `ephemeral`; none where the path may lie there. A deliverable's path
    /// lies outside the design folder, the shared folder and the folder the design has for itself, except
    /// an ephemeral plain folder (not a code folder or a file) strictly under
    /// the shared folder, which no stage writes into git.
    #[must_use]
    pub fn refuses(
        place: DeliverablePlace<'_>,
        ephemeral: bool,
        home: &DesignHome,
    ) -> Option<Refusing> {
        let kept = match place {
            DeliverablePlace::CodeFolder(dir) | DeliverablePlace::PlainFolder(dir) => {
                KeptFolder::of_dir(dir)
            }
            DeliverablePlace::File(file) => KeptFolder::of(file),
        };
        match kept {
            None => {
                let own = match place {
                    DeliverablePlace::CodeFolder(dir) | DeliverablePlace::PlainFolder(dir) => {
                        dir.lies_in(home.dir())
                    }
                    DeliverablePlace::File(file) => home.dir().holds(file).is_some(),
                };
                own.then_some(Refusing::OwnDesign)
            }
            Some(KeptFolder::Shared)
                if ephemeral
                    && matches!(
                        place,
                        DeliverablePlace::PlainFolder(dir) if *dir != KeptFolder::Shared.dir()
                    ) =>
            {
                None
            }
            Some(kept) => Some(Refusing::Kept(kept)),
        }
    }
}

/// Why [`KeptFolder::refuses`] refuses a deliverable's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusing {
    /// It lies in this folder the host keeps.
    Kept(KeptFolder),
    /// It lies in the folder of the design that declares it, where that is no folder the host keeps.
    OwnDesign,
}
