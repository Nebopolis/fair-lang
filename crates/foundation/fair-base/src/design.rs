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
        // A name and the extension make one plain step.
        let file = RepoPath::held(format!("{stem}{}", DesignPath::EXTENSION));
        let path = (folder.names().iter())
            .fold(RepoDir::TOP, |dir, name| dir.below(&RepoDir::from(name)))
            .join(&file);
        DesignPath {
            path,
            folder: folder.clone(),
        }
    }

    /// The folder the file lies in.
    #[must_use]
    pub fn folder(&self) -> &FolderPath {
        &self.folder
    }

    /// Whether this path is the project root file, `project.fair`.
    #[must_use]
    pub fn is_project(&self) -> bool {
        self.path.as_str() == "project.fair"
    }

    /// The path under the design folder, as a repository path from there.
    pub(crate) fn under_design(&self) -> &RepoPath {
        &self.path
    }
}

/// The path `text` spells from the design folder: each folder a name, and a last
/// step [`crate::repo`]'s rule takes that ends in `.fair` after a stem.
impl FromStr for DesignPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<DesignPath, Unparsed> {
        let refused = || Unparsed::new("design file's path", text);
        let path: RepoPath = text.parse().map_err(|_| refused())?;
        let stem = path
            .file_name()
            .strip_suffix(DesignPath::EXTENSION)
            .ok_or_else(refused)?;
        let folders = text.rsplit_once('/').map(|(folders, _)| folders);
        let folder = folders.map_or_else(|| Ok(FolderPath::top()), str::parse);
        match (stem.is_empty(), folder) {
            (false, Ok(folder)) => Ok(DesignPath { path, folder }),
            (true, _) | (_, Err(_)) => Err(refused()),
        }
    }
}

/// Its path under the design folder.
impl crate::Word for DesignPath {
    fn word(&self) -> impl fmt::Display + '_ {
        crate::Word::word(&self.path)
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
        FolderPath(Box::new([]))
    }

    /// The folder of `names`, from the top one down.
    #[must_use]
    pub fn of(names: impl IntoIterator<Item = Name>) -> FolderPath {
        FolderPath(names.into_iter().collect())
    }

    /// Its folders' names, from the top one down.
    #[must_use]
    pub fn names(&self) -> &[Name] {
        &self.0
    }

    /// Whether it is `base` or lies under it: the one test of whether a folder holds another.
    #[must_use]
    pub fn lies_in(&self, base: &FolderPath) -> bool {
        self.0.starts_with(&base.0)
    }

    /// Its own name: its last folder's, or `design` for the top.
    #[must_use]
    pub fn name(&self) -> Name {
        self.0
            .last()
            .cloned()
            .unwrap_or(fair_base::fixed!(Name, DESIGN))
    }

    /// The design folder that the repository directory `dir` is, or `None`
    /// when `dir` is no folder under the design's top folder: the top folder itself or a
    /// directory under it whose every step is a name.
    #[must_use]
    pub(crate) fn in_repo(dir: &RepoDir) -> Option<FolderPath> {
        let mut steps = dir.steps();
        if steps.next()? != DESIGN {
            return None;
        }
        steps
            .map(|step| step.parse().ok())
            .collect::<Option<Box<[Name]>>>()
            .map(FolderPath)
    }
}

/// The folder `text` spells: its names parted by `/`, empty for the top.
impl FromStr for FolderPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<FolderPath, Unparsed> {
        if text.is_empty() {
            return Ok(FolderPath::top());
        }
        (text.split('/'))
            .map(str::parse)
            .collect::<Result<Box<[Name]>, Unparsed>>()
            .map(FolderPath)
            .map_err(|_| Unparsed::new("design folder", text))
    }
}

impl FolderPath {
    /// The folder as a person reads it in a finding, a read or a trace:
    /// its names parted by dots, and the top folder by its own name. It is
    /// the one way a folder is shown, and nothing reads it back.
    #[must_use]
    pub const fn shown(&self) -> ShownFolder<'_> {
        ShownFolder(self)
    }
}

/// A folder as a person reads it, from [`FolderPath::shown`].
#[derive(Clone, Copy, Debug)]
pub struct ShownFolder<'f>(&'f FolderPath);

/// `jobs.runs`, or `design` for the top folder.
impl fmt::Display for ShownFolder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.names() {
            [] => self.0.name().fmt(f),
            [first, rest @ ..] => {
                first.fmt(f)?;
                rest.iter().try_for_each(|name| write!(f, ".{name}"))
            }
        }
    }
}

/// The folder as `FromStr` reads it and the ids table's cell holds it:
/// `jobs/runs`, or nothing for the top folder.
impl crate::Word for FolderPath {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| {
            let mut names = self.names().iter();
            if let Some(first) = names.next() {
                fmt::Display::fmt(&crate::Word::word(first), f)?;
            }
            names.try_for_each(|name| write!(f, "/{}", crate::Word::word(name)))
        })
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
        (!steps.is_empty()).then(|| NodePath(steps.into()))
    }

    /// The path of `last` under the names `above`, from the top down.
    #[must_use]
    pub fn under(above: impl IntoIterator<Item = Name>, last: Name) -> NodePath {
        NodePath(above.into_iter().chain([last]).collect())
    }

    /// Its steps, from the top down.
    #[must_use]
    pub fn steps(&self) -> &[Name] {
        &self.0
    }

    /// Its last step, the node's own name.
    #[must_use]
    pub fn last(&self) -> &Name {
        // A path is built with at least one step.
        &self.0[self.0.len().saturating_sub(1)]
    }

    /// The scope `words` spell, as a person or a worker writes one: none for `.`, the design folder itself, else the path of a folder or a node. The one reader of `.` as the whole design.
    ///
    /// # Errors
    /// The words are neither `.` nor a path.
    pub fn scope(words: &str) -> Result<Option<NodePath>, Unparsed> {
        if words == "." {
            return Ok(None);
        }
        words
            .parse()
            .map(Some)
            .map_err(|_| Unparsed::new("design scope", words))
    }
}

/// The path `text` spells, its steps names parted by `.`.
impl FromStr for NodePath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<NodePath, Unparsed> {
        let steps: Option<Vec<Name>> = text.split('.').map(|step| step.parse().ok()).collect();
        steps
            .and_then(NodePath::of)
            .ok_or_else(|| Unparsed::new("node's path", text))
    }
}

/// Its steps' names parted by `.`.
impl crate::Word for NodePath {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| {
            let mut steps = self.0.iter();
            if let Some(first) = steps.next() {
                f.write_str(first.as_str())?;
            }
            steps.try_for_each(|step| write!(f, ".{}", step.as_str()))
        })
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
        Located { file, line: None }
    }

    /// The line `line` of the `.fair` file `file`.
    #[must_use]
    pub fn at(file: DesignPath, line: NonZeroU32) -> Located {
        Located {
            file: DesignFile::fair(file),
            line: Some(line),
        }
    }
}

impl fmt::Display for Located {
    /// Its file's path under the design folder, and `:` and the line where it is one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.file.fmt(f)?;
        match self.line {
            None => Ok(()),
            Some(line) => write!(f, ":{line}"),
        }
    }
}
