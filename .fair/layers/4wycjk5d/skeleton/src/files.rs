//! The files a design is read from, and what fmt writes back.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::{
    DesignFile, DesignHome, DesignPath, Digest, FileWrites, Files, FilesAs as _, KeyMint, NodeKey,
    PathChange, RepoDir, RepoPath, TextFile, Unreadable, Unwritten,
};
use fair_form::{Fault, Format, Print, Printer, Raw};
use fair_syntax::Change;

/// A design's `.fair` files and its ids table, and where its folder sits in its repository.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct DesignFiles {
    texts: BTreeMap<TextFile, DesignText>,
    home: DesignHome,
}

impl DesignFiles {
    pub(crate) fn new(
        home: DesignHome,
        fair: BTreeMap<DesignPath, DesignText>,
        ids: Option<DesignText>,
    ) -> DesignFiles {
        todo!()
    }

    /// These files as those of the design whose folder is `home`: what a loader says where it reads the folder by another path than the one it sits at.
    #[must_use]
    pub fn lying_at(self, home: DesignHome) -> DesignFiles {
        todo!()
    }

    /// Where the design's folder sits in its repository.
    #[must_use]
    pub const fn home(&self) -> &DesignHome {
        todo!()
    }

    /// Puts `text`, read from a revision, as the file `file`: a `.fair` file or the ids table.
    pub fn put(&mut self, file: &TextFile, text: DesignText) {
        todo!()
    }

    /// Removes `file` from this set of design files.
    fn remove(&mut self, file: &TextFile) {
        todo!()
    }

    /// Reads every `.fair` file and the ids table under `dir` from `files`, as the design whose folder sits at `dir`.
    ///
    /// # Errors
    /// A design file under `dir` does not read or is not UTF-8.
    pub fn read_from(
        files: &(impl Files + ?Sized),
        dir: &RepoDir,
    ) -> Result<DesignFiles, Unreadable> {
        todo!()
    }

    /// Updates these design files from `files` under `dir`, reading only paths
    /// reported in [`Files::changes`] when present. Returns `Ok(None)` when
    /// `files` carries changes and none touches a `.fair` file or `ids.tsv`
    /// under `dir`.
    ///
    /// # Errors
    /// A changed design file under `dir` does not read or is not UTF-8.
    pub fn reload(
        &self,
        files: &(impl Files + ?Sized),
        dir: &RepoDir,
    ) -> Result<Option<DesignFiles>, Unreadable> {
        todo!()
    }

    /// Each `.fair` file's path and text, in path order.
    pub(crate) fn fair_files(&self) -> impl Iterator<Item = (&DesignPath, &str)> + Clone {
        todo!()
    }

    /// These files with each of `changes`, which overlap nowhere, made in the
    /// `.fair` file at `path`. None where no such file holds the bytes of one.
    #[must_use]
    pub fn changed<'c>(
        &self,
        path: &DesignPath,
        changes: impl IntoIterator<Item = &'c Change>,
    ) -> Option<DesignFiles> {
        todo!()
    }

    /// The text of the `.fair` file at `path`, when held.
    pub(crate) fn fair_text(&self, path: &DesignPath) -> Option<&str> {
        todo!()
    }

    /// Puts `text` as the `.fair` file at `path`.
    pub(crate) fn put_fair(&mut self, path: DesignPath, text: String) {
        todo!()
    }

    /// Removes the `.fair` file at `path`.
    pub(crate) fn remove_fair(&mut self, path: &DesignPath) {
        todo!()
    }

    /// Puts `text` as the ids table.
    pub(crate) fn put_ids(&mut self, text: DesignText) {
        todo!()
    }

    /// The path of each `.fair` file, in order.
    pub fn paths(&self) -> impl Iterator<Item = &DesignPath> {
        todo!()
    }

    /// Whether it holds no `.fair` file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// The ids table `written`, written over the table `over`, as it reaches
    /// this design's table: each row it adds or changes since `over` written
    /// over this table's row of its key, and each key it removes since `over`
    /// taken away, so a key either table minted stays. Where `over` is this
    /// design's table, it is `written`'s rows, and no text where no row is left.
    /// None where a line of one of the three does not read, whose key would
    /// be lost.
    #[must_use]
    pub fn ids_onto(
        &self,
        over: Option<&DesignText>,
        written: Option<&DesignText>,
    ) -> Option<Option<DesignText>> {
        todo!()
    }
}

/// The language's own reach into the text of its files, which `fair-lang` does not re-export, so no crate outside the language workspace reads a design file's text.
pub trait DesignTexts {
    /// Each design file's text, by its file.
    fn texts(&self) -> &BTreeMap<TextFile, DesignText>;

    /// The ids table's text, when the design has one.
    fn ids(&self) -> Option<&DesignText>;
}

impl DesignTexts for DesignFiles {
    fn texts(&self) -> &BTreeMap<TextFile, DesignText> {
        todo!()
    }

    fn ids(&self) -> Option<&DesignText> {
        todo!()
    }
}

/// The language's own read of a design file's text, which `fair-lang` does not re-export.
pub trait TextOfDesign {
    /// Its text.
    fn text(&self) -> &str;
}

impl TextOfDesign for DesignText {
    fn text(&self) -> &str {
        todo!()
    }
}

/// The design files of `files`, each a text file with its text, of a design at the repository's top.
impl FromIterator<(TextFile, DesignText)> for DesignFiles {
    fn from_iter<I: IntoIterator<Item = (TextFile, DesignText)>>(files: I) -> DesignFiles {
        todo!()
    }
}

/// The design files of `files`, each a design file with its text, as
/// [`DesignFiles::put`] puts each. A design file of another kind, the ties
/// table or the settings, is no part of the design's text and is left out.
impl FromIterator<(DesignFile, DesignText)> for DesignFiles {
    fn from_iter<I: IntoIterator<Item = (DesignFile, DesignText)>>(files: I) -> DesignFiles {
        todo!()
    }
}

/// The text of a design file as a revision holds it: the language's one read of a `.fair` file or the ids table, which its parse reads in turn, and the one print of one the language wrote. No crate outside the language reads its text.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DesignText(pub(crate) String);

impl DesignText {
    /// Wraps text written by the language's own printer or ids writer.
    pub(crate) const fn from_written(text: String) -> DesignText {
        todo!()
    }

    /// Adds this text to `writes` at `path`.
    ///
    /// # Errors
    /// [`Unwritten`] when the text does not print.
    pub fn write_into(&self, path: RepoPath, writes: &mut FileWrites) -> Result<(), Unwritten> {
        todo!()
    }
}

/// The design text file `path` names under `dir`; none for files outside `dir`
/// or for tables the language does not read (`ties.tsv`, `settings.toml`).
fn design_text_file(dir: &RepoDir, path: &RepoPath) -> Option<TextFile> {
    todo!()
}

/// Reads the design text at `path` from `files`; none when absent.
fn read_design_text(
    files: &(impl Files + ?Sized),
    path: &RepoPath,
) -> Result<Option<DesignText>, Unreadable> {
    todo!()
}

impl Format for DesignText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<DesignText, Fault> {
        todo!()
    }
}

impl Print for DesignText {
    fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
        todo!()
    }
}

impl fmt::Debug for DesignText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What fmt mints node keys from: the digest of the files it keys, so one
/// design keys a new node alike wherever it is keyed, and two designs that
/// differ mint apart. The one seed rule; nothing outside the crate makes one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Seed(Digest);

impl Seed {
    /// The seed of `files`: each file's path and text, and the ids table's.
    pub(crate) fn of(files: &DesignFiles) -> Seed {
        todo!()
    }

    /// The mint of keys from it, which mints none of `taken`.
    #[expect(
        clippy::disallowed_methods,
        reason = "the language's one mint of a key, fed only by the seed of the files it keys"
    )]
    pub(crate) fn mint(self, taken: BTreeSet<NodeKey>) -> KeyMint {
        todo!()
    }
}

/// What fmt writes: each file whose stored spelling differs, and the ids
/// table when a row was minted, followed or removed.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Formatted {
    /// Each `.fair` file's new text, by its path.
    pub files: BTreeMap<DesignPath, DesignText>,
    /// The ids table's new text.
    pub ids: Option<DesignText>,
}

/// Why fmt writes nothing: the files that do not read, so a line fmt cannot
/// read is never lost.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unformattable {
    /// Each file with a line that does not read.
    pub(crate) files: BTreeSet<DesignFile>,
}

// Its words, each file cited.
fair_base::error!(Unformattable: fair_base::Cited {
    Unformattable { files } => [
        "fmt writes nothing while a file does not read: ",
        each(files, ", ", |file| [cite(&fair_base::RepoPath::from(file))]),
    ],
});
