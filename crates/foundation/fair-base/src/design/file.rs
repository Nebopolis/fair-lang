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
        match self {
            TextFile::Fair(path) => Some(path),
            TextFile::Ids => None,
        }
    }

    /// Whether it is the ids table.
    #[must_use]
    pub const fn is_ids(&self) -> bool {
        matches!(self, TextFile::Ids)
    }

    /// Its path under the design folder.
    pub(crate) fn under_design(&self) -> RepoPath {
        match self {
            TextFile::Fair(path) => path.under_design().clone(),
            TextFile::Ids => fair_base::fixed!(RepoPath, IDS),
        }
    }
}

/// Its path under the design folder.
impl crate::Word for TextFile {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match self {
            TextFile::Fair(path) => fmt::Display::fmt(&crate::Word::word(path), f),
            TextFile::Ids => f.write_str(IDS),
        })
    }
}

impl fmt::Display for TextFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&crate::Word::word(self), f)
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
        DesignFile::Text(text)
    }
}

impl DesignFile {
    /// The ids table.
    pub const IDS: DesignFile = DesignFile::Text(TextFile::Ids);

    /// The `.fair` file at `path`.
    #[must_use]
    pub fn fair(path: DesignPath) -> DesignFile {
        DesignFile::Text(TextFile::Fair(path))
    }

    /// The file of the design's text, none for the ties table or the settings.
    #[must_use]
    pub fn as_text(&self) -> Option<&TextFile> {
        match self {
            DesignFile::Text(text) => Some(text),
            DesignFile::Ties | DesignFile::Settings => None,
        }
    }

    /// The file of the design's text it is, none for the ties table or the settings.
    #[must_use]
    pub fn into_text(self) -> Option<TextFile> {
        match self {
            DesignFile::Text(text) => Some(text),
            DesignFile::Ties | DesignFile::Settings => None,
        }
    }

    /// The `.fair` file's path, none for a meta table.
    #[must_use]
    pub fn as_fair(&self) -> Option<&DesignPath> {
        match self {
            DesignFile::Text(text) => text.as_fair(),
            DesignFile::Ties | DesignFile::Settings => None,
        }
    }

    /// Whether it is the ties table.
    #[must_use]
    pub const fn is_ties(&self) -> bool {
        matches!(self, DesignFile::Ties)
    }

    /// The file at the repository path `path`, or `None` when it is no file
    /// under the design folder.
    #[must_use]
    pub fn in_repo(path: &RepoPath) -> Option<DesignFile> {
        RepoDir::from(&FolderPath::top())
            .holds(path)?
            .as_str()
            .parse()
            .ok()
    }

    /// Whether `path` is a table whose rows two trees' changes meet in by
    /// the table's own rule, never by git's lines nor as a file either
    /// side writes whole: the ids table and the ties table.
    #[must_use]
    pub fn merges_as_rows(path: &RepoPath) -> bool {
        DesignFile::in_repo(path).is_some_and(|file| match file {
            DesignFile::Text(TextFile::Ids) | DesignFile::Ties => true,
            DesignFile::Text(TextFile::Fair(_)) | DesignFile::Settings => false,
        })
    }

    /// Its path under the design folder.
    pub(crate) fn under_design(&self) -> RepoPath {
        match self {
            DesignFile::Text(text) => text.under_design(),
            DesignFile::Ties => fair_base::fixed!(RepoPath, TIES),
            DesignFile::Settings => fair_base::fixed!(RepoPath, SETTINGS),
        }
    }
}

impl crate::Word for DesignFile {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match self {
            DesignFile::Text(text) => fmt::Display::fmt(&crate::Word::word(text), f),
            DesignFile::Ties => f.write_str(TIES),
            DesignFile::Settings => f.write_str(SETTINGS),
        })
    }
}

/// The file its path under the design folder spells: a `.fair` file's path, or a
/// meta table's.
impl FromStr for DesignFile {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<DesignFile, Unparsed> {
        match text {
            IDS => Ok(DesignFile::IDS),
            TIES => Ok(DesignFile::Ties),
            SETTINGS => Ok(DesignFile::Settings),
            path => {
                (path.parse().map(DesignFile::fair)).map_err(|_| Unparsed::new("design file", text))
            }
        }
    }
}
