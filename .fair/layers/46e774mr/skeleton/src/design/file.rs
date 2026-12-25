//! A file under a repository's design folder, and the file of the design's text
//! it may be.

use std::fmt;
use std::str::FromStr;

use crate::{DesignPath, FolderPath, Leaf, RepoDir, RepoPath, Unparsed};

/// The ids table's path under the design folder.
const IDS: &str = "meta/ids.tsv";
/// The ties table's path under the design folder.
const TIES: &str = "meta/ties.tsv";
/// The settings' path under the design folder.
const SETTINGS: &str = "meta/settings.toml";

/// A file of the design's text, which the language reads: a `.fair` file
/// or the ids table. It shows as its path under the design folder.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub enum TextFile {
    /// A `.fair` file.
    Fair(DesignPath),
    /// The ids table.
    Ids,
}

impl TextFile {
    /// The `.fair` file's path, none for the ids table.
    #[must_use]
    pub fn as_fair(&self) -> Option<&DesignPath> {
        todo!()
    }

    /// Whether it is the ids table.
    #[must_use]
    pub const fn is_ids(&self) -> bool {
        todo!()
    }

    /// Its path under the design folder.
    pub(crate) fn under_design(&self) -> RepoPath {
        todo!()
    }
}

/// Its path under the design folder.
impl crate::Word for TextFile {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

impl fmt::Display for TextFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A file under a repository's design folder: a file of the design's text, the
/// ties table, which is read on its own, or the tool's settings. It shows,
/// reads and saves as its path under the design folder.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, crate::SavedWord)]
pub enum DesignFile {
    /// A file of the design's text.
    Text(TextFile),
    /// The ties table.
    Ties,
    /// The tool's settings.
    Settings,
}

impl From<TextFile> for DesignFile {
    fn from(text: TextFile) -> DesignFile {
        todo!()
    }
}

impl DesignFile {
    /// The ids table.
    pub const IDS: DesignFile = DesignFile::Text(TextFile::Ids);

    /// The `.fair` file at `path`.
    #[must_use]
    pub fn fair(path: DesignPath) -> DesignFile {
        todo!()
    }

    /// The file of the design's text, none for the ties table or the settings.
    #[must_use]
    pub fn as_text(&self) -> Option<&TextFile> {
        todo!()
    }

    /// The file of the design's text it is, none for the ties table or the settings.
    #[must_use]
    pub fn into_text(self) -> Option<TextFile> {
        todo!()
    }

    /// The `.fair` file's path, none for a meta table.
    #[must_use]
    pub fn as_fair(&self) -> Option<&DesignPath> {
        todo!()
    }

    /// Whether it is the ties table.
    #[must_use]
    pub const fn is_ties(&self) -> bool {
        todo!()
    }

    /// The file at the repository path `path`, or `None` when it is no file
    /// under the design folder.
    #[must_use]
    pub fn in_repo(path: &RepoPath) -> Option<DesignFile> {
        todo!()
    }

    /// Whether `path` is a table whose rows two trees' changes meet in by
    /// the table's own rule, never by git's lines nor as a file either
    /// side writes whole: the ids table and the ties table.
    #[must_use]
    pub fn merges_as_rows(path: &RepoPath) -> bool {
        todo!()
    }

    /// Its path under the design folder.
    pub(crate) fn under_design(&self) -> RepoPath {
        todo!()
    }
}

impl crate::Word for DesignFile {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// The file its path under the design folder spells: a `.fair` file's path, or a
/// meta table's.
impl FromStr for DesignFile {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<DesignFile, Unparsed> {
        todo!()
    }
}
