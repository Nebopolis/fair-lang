//! What earlier checks showed, kept in the user's cache folder and matched by
//! the text they read, so a design in a new folder starts from what another
//! copy of it showed. Removing the folder costs time and nothing else.
//!
//! [`KeptChecks`] is what `fair check` reads and adds to. A program that
//! checks designs hands it to its `Std` with `Std::keeping_checks`.

#![forbid(unsafe_code, clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use std::path::PathBuf;
use std::time::SystemTime;

use fair_base::Digest;
use fair_lang::{Design, KeepsChecks, Shown, TextSums};
use fair_os::{Disk, OsError, Places, Program, WholeFile as _};
use serde::{Deserialize, Serialize};

/// The most checks kept, each with the text of a design.
const MOST: usize = 16;

/// The file of a check's folder that says what it read. A folder without it is
/// not whole.
const READ: &str = "read.json";

/// The file of a check's folder that says what it showed.
const SHOWN: &str = "shown.json";

/// Which checker answered.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Checker {
    /// One program, as the disk tells its file from another.
    Program { len: u64, modified: SystemTime },
    /// Each program built from this source of the checker.
    Source(String),
}

impl Checker {
    /// The program that runs.
    fn this() -> Result<Option<Checker>, OsError> {
        let program = Disk::real(Program::this()?.path());
        Ok(Disk::facts(&program)?.map(|facts| Checker::Program {
            len: facts.len(),
            modified: facts.modified(),
        }))
    }
}

/// What a kept check read, and what read it.
#[derive(PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Read {
    checker: Checker,
    sums: TextSums,
}

/// The checks kept for this user, as this checker reads them.
#[derive(Clone, Debug)]
pub struct KeptChecks {
    dir: PathBuf,
    checker: Checker,
}

/// A folder that does not read, or cannot be written, gives and keeps nothing.
impl KeepsChecks for KeptChecks {
    fn nearest(&self, design: &Design) -> Option<Shown> {
        KeptChecks::nearest(self, design).ok().flatten()
    }

    fn keep(&self, design: &Design, shown: &Shown) {
        let _ = KeptChecks::keep(self, design, shown);
    }
}

impl KeptChecks {
    /// None where the system names no folder to keep them in.
    ///
    /// # Errors
    /// The file of this program does not read.
    pub fn of_user() -> Result<Option<KeptChecks>, OsError> {
        match Places::cache_dir() {
            Some(dir) => KeptChecks::in_dir(dir.join("fair/checks")),
            None => Ok(None),
        }
    }

    /// Those in `dir` that this program made.
    ///
    /// # Errors
    /// The file of this program does not read.
    pub fn in_dir(dir: PathBuf) -> Result<Option<KeptChecks>, OsError> {
        Ok(Checker::this()?.map(|checker| KeptChecks { dir, checker }))
    }

    /// Those in `dir` made by any program whose checker is built from
    /// `source`, such as the commit of this repository that a program is
    /// built with. Two sources that check differently have two names.
    #[must_use]
    pub fn of_source(dir: PathBuf, source: &str) -> KeptChecks {
        KeptChecks {
            dir,
            checker: Checker::Source(source.to_owned()),
        }
    }

    /// What the check that read the text nearest to that of `design` showed,
    /// the last of those as near. One whose record does not read may be another
    /// checker's, and is passed over.
    ///
    /// # Errors
    /// The folder, or what that check showed, does not read. What does not read
    /// is dropped, so the next check does not meet it.
    pub fn nearest(&self, design: &Design) -> Result<Option<Shown>, OsError> {
        let sums = TextSums::of(design);
        let mut nearest: Option<(usize, PathBuf)> = None;
        for folder in self.oldest_first()? {
            let Ok(Some(read)) = folder.join(READ).read_record::<Read>() else {
                continue;
            };
            let alike = read.sums.alike(&sums);
            let is_nearer = nearest.as_ref().is_none_or(|(most, _)| alike >= *most);
            if read.checker == self.checker && alike > 0 && is_nearer {
                nearest = Some((alike, folder));
            }
        }
        let Some((_, folder)) = nearest else {
            return Ok(None);
        };
        let shown = folder.join(SHOWN).read_record();
        if !matches!(shown, Ok(Some(_))) {
            Disk::remove_dir(&folder)?;
        }
        shown
    }

    /// Keeps `shown`, what a check of `design` showed, and drops the oldest
    /// past the most there are kept.
    ///
    /// # Errors
    /// The folder or a file of it cannot be written.
    pub fn keep(&self, design: &Design, shown: &Shown) -> Result<(), OsError> {
        let read = Read {
            checker: self.checker.clone(),
            sums: TextSums::of(design),
        };
        let name = Digest::of(format!("{read:?}").as_bytes());
        let folder = self.dir.join(name.to_string());
        Disk::make_dir(&folder)?;
        folder.join(SHOWN).write_record(shown)?;
        folder.join(READ).write_record(&read)?;
        let each = self.oldest_first()?;
        let past = each.len().saturating_sub(MOST);
        for folder in each.into_iter().take(past) {
            Disk::remove_dir(&folder)?;
        }
        Ok(())
    }

    /// The folder of each check, one that is not whole before the rest.
    fn oldest_first(&self) -> Result<Vec<PathBuf>, OsError> {
        let mut each: Vec<(Option<SystemTime>, PathBuf)> = Vec::new();
        for entry in Disk::list(&self.dir)?.unwrap_or_default() {
            let folder = entry.path().to_path_buf();
            if Disk::is_folder(&folder) {
                let read = Disk::facts(&folder.join(READ))?;
                each.push((read.map(|facts| facts.modified()), folder));
            }
        }
        each.sort();
        Ok(each.into_iter().map(|(_, folder)| folder).collect())
    }
}
