//! The places of a design: a design file's path, a folder's, a node's path,
//! a part, and where something is written.
//!
//! Every place is built of [`Name`]s and of steps read by the repository's
//! one rule of a step, and its fields are private to this module, so a
//! file's place converts into a [`RepoPath`] and a folder's into a
//! [`RepoDir`] that hold that rule with no check. The
//! design folder's name is written once, as [`FolderPath::top`]'s.

use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use crate::{Leaf, Name, RepoDir, RepoPath, SavedWord, Unparsed};

mod file;
mod part;

pub use file::{DesignFile, TextFile};
pub use part::{Outlined, PartKey};

/// The name of the folder a design lives in, at the repository's top.
pub(crate) const DESIGN: &str = "design";

/// The path of a `.fair` file from the design folder: its folder, then one plain
/// step, its file, that ends in `.fair` after a stem. Its order is its
/// text's.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct DesignPath {
    /// The path under the design folder, which orders it.
    path: RepoPath,
    /// The folder it lies in, read once from `path`.
    folder: FolderPath,
}

impl DesignPath {
    /// What a design file's name ends with, after a stem.
    pub const EXTENSION: &'static str = ".fair";

    /// The file of the stem `stem` in the folder `folder`.
    #[must_use]
    pub fn of(folder: &FolderPath, stem: &Name) -> DesignPath {
        todo!()
    }

    /// The folder the file lies in.
    #[must_use]
    pub fn folder(&self) -> &FolderPath {
        todo!()
    }

    /// Whether this path is the project root file, `project.fair`.
    #[must_use]
    pub fn is_project(&self) -> bool {
        todo!()
    }

    /// The path under the design folder, as a repository path from there.
    pub(crate) fn under_design(&self) -> &RepoPath {
        todo!()
    }
}

/// The path `text` spells from the design folder: each folder a name, and a last
/// step [`crate::repo`]'s rule takes that ends in `.fair` after a stem.
impl FromStr for DesignPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<DesignPath, Unparsed> {
        todo!()
    }
}

/// Its path under the design folder.
impl crate::Word for DesignPath {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A folder of the design, by its path in it: its folders' names from the top one
/// down, none for the top folder, the whole design.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct FolderPath(Box<[Name]>);

impl FolderPath {
    /// The design's top folder, which holds all the others.
    #[must_use]
    pub fn top() -> FolderPath {
        todo!()
    }

    /// The folder of `names`, from the top one down.
    #[must_use]
    pub fn of(names: impl IntoIterator<Item = Name>) -> FolderPath {
        todo!()
    }

    /// Its folders' names, from the top one down.
    #[must_use]
    pub fn names(&self) -> &[Name] {
        todo!()
    }

    /// Whether it is `base` or lies under it: the one test of whether a folder holds another.
    #[must_use]
    pub fn lies_in(&self, base: &FolderPath) -> bool {
        todo!()
    }

    /// Its own name: its last folder's, or `design` for the top.
    #[must_use]
    pub fn name(&self) -> Name {
        todo!()
    }

    /// The design folder that the repository directory `dir` is, or `None`
    /// when `dir` is no folder under the design's top folder: the top folder itself or a
    /// directory under it whose every step is a name.
    #[must_use]
    pub(crate) fn in_repo(dir: &RepoDir) -> Option<FolderPath> {
        todo!()
    }
}

/// The folder `text` spells: its names parted by `/`, empty for the top.
impl FromStr for FolderPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<FolderPath, Unparsed> {
        todo!()
    }
}

impl FolderPath {
    /// The folder as a person reads it in a finding, a read or a trace:
    /// its names parted by dots, and the top folder by its own name. It is
    /// the one way a folder is shown, and nothing reads it back.
    #[must_use]
    pub const fn shown(&self) -> ShownFolder<'_> {
        todo!()
    }
}

/// A folder as a person reads it, from [`FolderPath::shown`].
#[derive(Clone, Copy, Debug)]
pub struct ShownFolder<'f>(&'f FolderPath);

/// `jobs.runs`, or `design` for the top folder.
impl fmt::Display for ShownFolder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The folder as `FromStr` reads it and the ids table's cell holds it:
/// `jobs/runs`, or nothing for the top folder.
impl crate::Word for FolderPath {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A node's path from the design folder: its folders, then the names of the nodes
/// from the top-level one down, `jobs.runners.job.key`. Every step is a
/// name, and there is at least one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct NodePath(Box<[Name]>);

impl NodePath {
    /// The path of `steps`, where there is at least one.
    #[must_use]
    pub fn of(steps: Vec<Name>) -> Option<NodePath> {
        todo!()
    }

    /// The path of `last` under the names `above`, from the top down.
    #[must_use]
    pub fn under(above: impl IntoIterator<Item = Name>, last: Name) -> NodePath {
        todo!()
    }

    /// Its steps, from the top down.
    #[must_use]
    pub fn steps(&self) -> &[Name] {
        todo!()
    }

    /// Its last step, the node's own name.
    #[must_use]
    pub fn last(&self) -> &Name {
        todo!()
    }

    /// The scope `words` spell, as a person or a worker writes one: none for `.`, the design folder itself, else the path of a folder or a node. The one reader of `.` as the whole design.
    ///
    /// # Errors
    /// The words are neither `.` nor a path.
    pub fn scope(words: &str) -> Result<Option<NodePath>, Unparsed> {
        todo!()
    }
}

/// The path `text` spells, its steps names parted by `.`.
impl FromStr for NodePath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<NodePath, Unparsed> {
        todo!()
    }
}

/// Its steps' names parted by `.`.
impl crate::Word for NodePath {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// The name a caller gives the whole design check, which no declared check takes: one name for the project that reserves it and the calls that name it.
pub const DESIGN_CHECK: &str = "design";

/// Where something is written in a design: a file, and a line of it or,
/// with none, the file as a whole.
#[derive(
    Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, serde::Serialize, serde::Deserialize,
)]
pub struct Located {
    /// Its file.
    pub file: DesignFile,
    /// Its line, from 1, or none for the file as a whole.
    pub line: Option<NonZeroU32>,
}

impl Located {
    /// The file `file` as a whole.
    #[must_use]
    pub const fn whole(file: DesignFile) -> Located {
        todo!()
    }

    /// The line `line` of the `.fair` file `file`.
    #[must_use]
    pub fn at(file: DesignPath, line: NonZeroU32) -> Located {
        todo!()
    }
}

impl fmt::Display for Located {
    /// Its file's path under the design folder, and `:` and the line where it is one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
