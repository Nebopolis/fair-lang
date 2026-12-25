//! A repository's paths and its files at one revision: the path of a file,
//! of a directory, and of a place named before it is known to be either,
//! the files a reader is given, a file that does not read, and a file git
//! found renamed. Every path here is a repository path, or a path under a
//! directory of one.
//!
//! A step's rule is [`RepoStep::of`], and it is the only one: every path type
//! of the crate, a design's among them, is built from steps it read or from
//! paths that hold it. Only this module builds a path from text, and each
//! way it does joins or cuts paths that hold the rule already.

use std::borrow::{Borrow, Cow};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Bound;
use std::str::FromStr;
use std::sync::Arc;

use crate::{
    DesignFile, DesignPath, FolderPath, Leaf, Name, NodeKey, SavedWord, TextFile, Unparsed,
};

use crate::design::DESIGN;
use fair_form::{FileOf, Format, Raw, Sink};

mod entry;
mod home;
mod kept;
mod step;
mod write;

pub use entry::{EntrySet, RepoEntry};
pub use home::DesignHome;
pub use kept::{DeliverablePlace, KeptFolder, Refusing};
use step::Misstep;
pub(crate) use step::RepoStep;
pub use step::{DirName, is_plain_step};
pub use write::{FileChanges, FileWrites, FilesWrite, MemoryFiles, PathChange, Unwritten};

/// Whether every step of `text`, parted by `/`, is plain by [`RepoStep::of`]:
/// the rule of a path, which a constant can ask.
const fn is_path(text: &str) -> bool {
    todo!()
}

/// The text of a relative path whose steps are each plain by [`RepoStep::of`], with
/// no word on what it names: what a file's, a folder's and a named path's
/// types each hold, private to this module, so each says what its own
/// values name. Its order is its text's, so the paths under one sit together.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
struct Steps(#[parts(text)] Cow<'static, str>);

impl Steps {
    /// The steps of the literal `text`, checked in a constant.
    const fn fixed(text: &'static str) -> Steps {
        todo!()
    }

    /// The steps of `text`, which this module has joined or cut from steps
    /// and names that hold the rule.
    fn held(text: String) -> Steps {
        todo!()
    }

    /// The steps of `text`, where it holds the rule.
    fn read(text: &str) -> Option<Steps> {
        todo!()
    }

    /// The text, steps parted by `/`.
    fn as_str(&self) -> &str {
        todo!()
    }

    /// Its last step.
    fn last(&self) -> &str {
        todo!()
    }

    /// Each step, in order.
    fn each(&self) -> impl Iterator<Item = &str> {
        todo!()
    }

    /// Its steps but the last, `None` where it is one step.
    fn parent(&self) -> Option<Steps> {
        todo!()
    }

    /// `under`'s steps after its own.
    fn join(&self, under: &Steps) -> Steps {
        todo!()
    }

    /// The text of `other`'s steps after its own, when `other` lies under it.
    fn strip_from<'p>(&self, other: &'p Steps) -> Option<&'p str> {
        todo!()
    }

    /// Whether it is `at` or lies under it.
    fn lies_in(&self, at: &Steps) -> bool {
        todo!()
    }
}

/// A relative path whose steps are each plain by [`RepoStep::of`], which names a
/// file: a file's path in the repository, or under one of its directories.
/// Its order is its text's, so the files under a directory sit together.
#[derive(
    Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord, crate::TextSchema,
)]
pub struct RepoPath(Steps);

impl RepoPath {
    /// A path the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> RepoPath {
        todo!()
    }

    /// The path of `text`, which this crate has joined or cut from paths
    /// and names that hold the rule.
    pub(crate) fn held(text: String) -> RepoPath {
        todo!()
    }

    /// Its last step.
    #[must_use]
    pub fn file_name(&self) -> &str {
        todo!()
    }

    /// Its last step's extension, after the last dot.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        todo!()
    }

    /// The directory that holds it.
    #[must_use]
    pub fn dir(&self) -> RepoDir {
        todo!()
    }

    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        todo!()
    }

    /// Its steps, in order.
    pub fn steps(&self) -> impl Iterator<Item = &str> {
        todo!()
    }

    /// Each place its leading steps spell, the nearest first: where a folder
    /// that holds it stands, or a file that would stand in that folder's way.
    pub fn above(&self) -> impl Iterator<Item = NamedPath> + '_ {
        todo!()
    }
}

/// The path of a file that is none of the design's files, which a tree's writer takes by its blob. Only its `TryFrom<RepoPath>` makes one, so no design text, table or settings is written as a plain file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlainPath(RepoPath);

/// A file's path names a plain file unless it names one of the design's
/// files, which a tree takes only as its form, and which is the error.
impl TryFrom<RepoPath> for PlainPath {
    type Error = DesignFile;

    fn try_from(path: RepoPath) -> Result<PlainPath, DesignFile> {
        todo!()
    }
}

impl PlainPath {
    /// Its path.
    #[must_use]
    pub fn path(&self) -> &RepoPath {
        todo!()
    }
}

/// The text of a path a person, a worker or another program writes, which may start with `./`, where the path's own text has no such start.
fn from_outside(text: &str) -> &str {
    todo!()
}

impl RepoPath {
    /// The path a person, a worker or another program writes, which may start with `./`: the one reading of a path from outside.
    ///
    /// # Errors
    /// When the rest is no path.
    pub fn written(text: &str) -> Result<RepoPath, Unparsed> {
        todo!()
    }
}

impl NamedPath {
    /// The file or folder a person, a worker or another program writes, which may start with `./`: the one reading of a named path from outside.
    ///
    /// # Errors
    /// When the rest is no path.
    pub fn written(text: &str) -> Result<NamedPath, Unparsed> {
        todo!()
    }
}

/// The path whose every step is plain by [`RepoStep::of`].
impl FromStr for RepoPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<RepoPath, Unparsed> {
        todo!()
    }
}

impl crate::Word for RepoPath {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A path's order is its text's, so a map of paths ranges by text.
impl Borrow<str> for RepoPath {
    fn borrow(&self) -> &str {
        todo!()
    }
}

/// A path named before it is known to name a file or a folder: one a person
/// gives a run or a commit, or the place a write would take, where a folder
/// may stand on disk. It owns the one test of whether a path is it or lies
/// under it.
#[derive(
    Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord, crate::TextSchema,
)]
pub struct NamedPath(Steps);

impl NamedPath {
    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        todo!()
    }

    /// Whether the file `path` is it or lies under it.
    #[must_use]
    pub fn covers(&self, path: &RepoPath) -> bool {
        todo!()
    }

    /// Whether the directory `dir` is it or lies under it.
    #[must_use]
    pub fn covers_dir(&self, dir: &RepoDir) -> bool {
        todo!()
    }

    /// Whether it is the directory `dir` or lies under it.
    #[must_use]
    pub fn lies_in(&self, dir: &RepoDir) -> bool {
        todo!()
    }

    /// What it names among `files`: a file they hold at it, a folder at it
    /// where they hold a file under it, or the place of a file they do not
    /// hold.
    ///
    /// # Errors
    /// The files do not read or list.
    pub fn among(self, files: &(impl Files + ?Sized)) -> Result<FoundPath, Unreadable> {
        todo!()
    }

    /// Whether `files` hold a folder at this path rather than a file.
    ///
    /// # Errors
    /// The files do not read or list.
    pub fn is_dir(&self, files: &(impl Files + ?Sized)) -> Result<bool, Unreadable> {
        todo!()
    }
}

/// What a [`NamedPath`] names among a revision's files: a file they hold, a
/// folder they hold a file under, or the place of a file they do not hold.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FoundPath {
    /// A file the revision holds.
    File(RepoPath),
    /// A folder the revision holds a file under.
    Dir(RepoDir),
    /// The place of a file the revision does not hold.
    Absent(RepoPath),
}

/// A file's path names the place the file takes.
impl From<RepoPath> for NamedPath {
    fn from(path: RepoPath) -> NamedPath {
        todo!()
    }
}

/// The path whose every step is plain by [`RepoStep::of`], as a person writes it.
impl FromStr for NamedPath {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<NamedPath, Unparsed> {
        todo!()
    }
}

impl crate::Word for NamedPath {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A `.fair` file's path in the repository: its path under the design folder.
impl From<&DesignPath> for RepoPath {
    fn from(path: &DesignPath) -> RepoPath {
        todo!()
    }
}

/// The path in the repository of a file under the design folder.
impl From<&DesignFile> for RepoPath {
    fn from(file: &DesignFile) -> RepoPath {
        todo!()
    }
}

/// A file of the design's text's path in the repository.
impl From<&TextFile> for RepoPath {
    fn from(file: &TextFile) -> RepoPath {
        todo!()
    }
}

/// A name is one plain step, the directory of that name.
impl From<&Name> for RepoDir {
    fn from(name: &Name) -> RepoDir {
        todo!()
    }
}

/// A node's key is one plain step, the directory of that name.
impl From<&NodeKey> for RepoDir {
    fn from(key: &NodeKey) -> RepoDir {
        todo!()
    }
}

/// A design folder's directory in the repository, the design folder then its
/// names: the one way from a folder to a directory, the design folder's
/// own among them.
impl From<&FolderPath> for RepoDir {
    fn from(folder: &FolderPath) -> RepoDir {
        todo!()
    }
}

/// A directory of the repository, or under one of its directories: the top,
/// or a path of plain steps. Its field is private, so only this module makes
/// one from a path's text, and no caller takes a file's path out of it or
/// makes one of a file's path.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct RepoDir(Option<Steps>);

impl RepoDir {
    /// The repository's top.
    pub const TOP: RepoDir = RepoDir(None);

    /// A directory the program writes as a literal, its path with no
    /// trailing slash, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> RepoDir {
        todo!()
    }

    /// The directory at the path `text`, with no trailing slash, where its
    /// reader knows it names a directory, as a walk of a folder on disk does;
    /// `None` where `text` is no path.
    #[must_use]
    pub fn named(text: &str) -> Option<RepoDir> {
        todo!()
    }

    /// Whether it is the repository's top.
    #[must_use]
    pub const fn is_top(&self) -> bool {
        todo!()
    }

    /// Its own name, its last step; `None` for the top.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        todo!()
    }

    /// Its steps from the top, in order; none for the top.
    pub(crate) fn steps(&self) -> impl Iterator<Item = &str> {
        todo!()
    }

    /// Its path as text, steps parted by `/` with no trailing slash, as
    /// git's tree lookups and a disk path take it; empty for the top.
    #[must_use]
    pub fn path_text(&self) -> &str {
        todo!()
    }

    /// The directory `written`, a relative path from this one with `.` and `..`
    /// steps read by [`RepoStep::of`], names.
    ///
    /// # Errors
    /// Why it names no directory of the repository: it is absolute, climbs
    /// above the top, or holds a step no path holds.
    pub fn resolve(&self, written: &str) -> Result<RepoDir, PathRefused> {
        todo!()
    }

    /// The file `written`, a path from this directory read as
    /// [`RepoDir::resolve`] reads one, or `None` where that gives no
    /// directory or gives the top, which is no file.
    #[must_use]
    pub fn resolve_file(&self, written: &str) -> Option<RepoPath> {
        todo!()
    }

    /// The path from `from` to it that [`RepoDir::resolve`] reads from
    /// `from`: a `..` for each step of `from` below the folder both lie in,
    /// then its own steps below that, or `.` where it is `from`.
    #[must_use]
    pub fn written_from(&self, from: &RepoDir) -> String {
        todo!()
    }

    /// The file at `path` under it.
    #[must_use]
    pub fn join(&self, path: &RepoPath) -> RepoPath {
        todo!()
    }

    /// The text of `steps` under it, when it holds them.
    fn strip_from<'p>(&self, steps: &'p Steps) -> Option<&'p str> {
        todo!()
    }

    /// The path of `file` under it, when it holds `file`: the one test of
    /// whether a directory holds a file.
    #[must_use]
    pub fn holds(&self, file: &RepoPath) -> Option<RepoPath> {
        todo!()
    }

    /// Whether it is `dir` or lies under it: the one test of whether a
    /// directory holds another.
    #[must_use]
    pub fn lies_in(&self, dir: &RepoDir) -> bool {
        todo!()
    }

    /// The directory `dir` relative to it, when `dir` lies in it.
    #[must_use]
    pub fn holds_dir(&self, dir: &RepoDir) -> Option<RepoDir> {
        todo!()
    }

    /// Whether `files` holds any path it holds, at any depth.
    #[must_use]
    pub(crate) fn holds_any(&self, files: &BTreeSet<RepoPath>) -> bool {
        todo!()
    }

    /// Each entry of `files` whose path it holds, at any depth, in order: the
    /// one listing of the files under a directory, which reads only them.
    pub fn within<'m, V>(
        &self,
        files: &'m BTreeMap<RepoPath, V>,
    ) -> impl Iterator<Item = (&'m RepoPath, &'m V)> + 'm {
        todo!()
    }

    /// The directory `dir`, a path from it, under it.
    #[must_use]
    pub fn below(&self, dir: &RepoDir) -> RepoDir {
        todo!()
    }

    /// The directory that holds it, or `None` for the top.
    #[must_use]
    pub fn parent(&self) -> Option<RepoDir> {
        todo!()
    }

    /// How many steps it is below the top.
    #[must_use]
    pub fn depth(&self) -> usize {
        todo!()
    }
}

/// The directory a text shows: empty for the top, else a path and a slash.
impl FromStr for RepoDir {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<RepoDir, Unparsed> {
        todo!()
    }
}

/// Why a written path, read from a directory, names no directory of the
/// repository: the verdict of [`RepoDir::resolve`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRefused(Refusal);

/// Why a path is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Refusal {
    /// It starts at `/`.
    Absolute,
    /// It climbs above the repository's top, to the place it names.
    Above(AboveTop),
    /// It holds a step no path holds.
    Step,
}

/// The verdict's word says the whole why, as a clause after the path:
/// "starts at /, outside the repository", "climbs above the repository's top
/// to ../elsewhere, outside the repository", "holds a step no path holds".
impl crate::Word for PathRefused {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A place above the repository's top: how many steps it climbs past the
/// top and the steps it takes after, written from the top as
/// `../elsewhere`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AboveTop {
    over: std::num::NonZeroUsize,
    then: Vec<String>,
}

impl AboveTop {
    /// The place as written from the top: a `..` for each step past it, then the steps after.
    fn written(&self) -> String {
        todo!()
    }
}

/// A directory's word is the start of a path under it: nothing for the
/// top, else its path and a slash.
impl crate::Word for RepoDir {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A path under a deliverable's folder, as a ties row and a hold's selector
/// name a file: a frame of its own, apart from a path from the repository's
/// top, which a revision's files and its code reading take. Read from text,
/// made of a path from the top by [`InDeliverable::within`], or fixed in
/// code; [`InDeliverable::under`] gives it from the top.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct InDeliverable(RepoPath);

impl InDeliverable {
    /// The path `text` under a deliverable's folder, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> InDeliverable {
        todo!()
    }

    /// The path under `folder` of `path`, from the repository's top; none
    /// where the folder does not hold it.
    #[must_use]
    pub fn within(folder: &RepoDir, path: &RepoPath) -> Option<InDeliverable> {
        todo!()
    }

    /// Its path from the repository's top, under `folder`.
    #[must_use]
    pub fn under(&self, folder: &RepoDir) -> RepoPath {
        todo!()
    }
}

/// The path `text` spells under a folder.
impl FromStr for InDeliverable {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<InDeliverable, Unparsed> {
        todo!()
    }
}

/// Its path under the folder, as a file target spells it.
impl crate::Word for InDeliverable {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A project's files at one revision, by repository path.
pub trait Files: Send + Sync {
    /// Hands the file at `path` to `into`, and says whether a file is there: what [`FilesAs::read_as`] reads through.
    ///
    /// # Errors
    /// A file is there and does not read.
    fn open(&self, path: &RepoPath, into: &mut Sink<'_>) -> Result<bool, Unreadable>;

    /// The paths of the files under `dir`, at any depth, in order.
    ///
    /// # Errors
    /// The files under `dir` do not list, as when git fails.
    fn paths(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable>;

    /// Whether `path` names a file, from the files' own index.
    ///
    /// # Errors
    /// The index does not read.
    fn is_file(&self, path: &RepoPath) -> Result<bool, Unreadable>;

    /// Whether `dir` holds a file, stopping at the first file found.
    ///
    /// # Errors
    /// The files under `dir` do not list.
    fn is_dir(&self, dir: &RepoDir) -> Result<bool, Unreadable>;

    /// What changed since the previous revision, when this revision was built over one; none for an initial revision.
    fn changes(&self) -> Option<&FileChanges> {
        todo!()
    }
}

/// The one read of a file of a revision as a form.
pub trait FilesAs: Files {
    /// The file at `path`, read as `F`.
    ///
    /// # Errors
    /// A file is there and does not read.
    fn read_as<F: Format>(&self, path: &RepoPath) -> Result<FileOf<F>, Unreadable> {
        todo!()
    }
}

impl<T: Files + ?Sized> FilesAs for T {}

/// A map of paths to text is the files of a revision a test or a fixture writes.
#[cfg(feature = "fixtures")]
impl<T: AsRef<str> + Send + Sync> Files for BTreeMap<RepoPath, T> {
    fn open(&self, path: &RepoPath, into: &mut Sink<'_>) -> Result<bool, Unreadable> {
        todo!()
    }

    fn paths(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        todo!()
    }

    fn is_file(&self, path: &RepoPath) -> Result<bool, Unreadable> {
        todo!()
    }

    fn is_dir(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        todo!()
    }
}

/// A file that is there and does not read, or a directory whose files do
/// not list, with the error of what read it, such as git, and whose fault it
/// is, as its maker states it, in the words of the crate whose read failed.
#[derive(Clone, Debug)]
pub struct Unreadable {
    at: Unread,
    source: Arc<crate::CrateWords>,
}

/// What did not read, and whose fault that is.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Unread {
    /// A file that is there and does not decode: the file's own fault.
    Undecodable(RepoPath),
    /// A file whose read failed: the reader's fault.
    File(RepoPath, crate::Failure),
    /// The files under a directory, which did not list: the reader's fault.
    Listing(RepoDir, crate::Failure),
    /// What lies in the submodule at a directory, whose commit the tree pins and the repository does not hold: the checkout's state, which a check states of its files.
    Unheld(RepoDir),
}

impl Unreadable {
    /// The file at `path` is there and does not decode, as `source` says, such as text that is not UTF-8: the file's own fault.
    #[must_use]
    pub fn undecodable(path: &RepoPath, source: crate::CrateWords) -> Unreadable {
        todo!()
    }

    /// The read of the file at `path` failed, with `failure` and `source`, such as git or the disk: the reader's fault, which says nothing of the file.
    #[must_use]
    pub fn unread(
        path: &RepoPath,
        failure: crate::Failure,
        source: crate::CrateWords,
    ) -> Unreadable {
        todo!()
    }

    /// The files under `dir` did not list, with `failure` and `source`: the reader's fault.
    #[must_use]
    pub fn listing(
        dir: &RepoDir,
        failure: crate::Failure,
        source: crate::CrateWords,
    ) -> Unreadable {
        todo!()
    }

    /// The submodule at `submodule` holds what was read, and the repository does not hold the commit the tree pins it at, as `source` says, naming the submodule, as when it is not initialized: the checkout's state, which a check states of its files.
    #[must_use]
    pub fn unheld(submodule: &RepoDir, source: crate::CrateWords) -> Unreadable {
        todo!()
    }

    /// The file, when the file itself is at fault: it is there and does not decode. `None` when the reader failed, which says nothing of the files, and for a submodule not held, which names no one file.
    #[must_use]
    pub fn file(&self) -> Option<&RepoPath> {
        todo!()
    }
}

/// A file that is there and does not decode, and a submodule the checkout does not hold, are what the files gave; a read or a listing that failed is git's or the disk's.
impl crate::Fails for Unreadable {
    fn failure(&self) -> crate::Failure {
        todo!()
    }
}

/// Two reads fail alike when they fail on one file or one listing.
impl PartialEq for Unreadable {
    fn eq(&self, other: &Unreadable) -> bool {
        todo!()
    }
}

impl Eq for Unreadable {}

// The file it cites, or the directory, then what its source says.
crate::error!(Unreadable: crate::Cited {
    Unreadable { at: Unread::Undecodable(path) | Unread::File(path, _), source } => [
        cite(path), " does not read: ", then(source),
    ],
    Unreadable { at: Unread::Listing(dir, _), source } => [
        "the files under ", cite(dir), " do not list: ", then(source),
    ],
    // The reader's words name the submodule and say how to fetch it.
    Unreadable { at: Unread::Unheld(_), source } => [then(source)],
});

/// A file git found renamed, as its paths before and after.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rename {
    /// The path before.
    pub from: RepoPath,
    /// The path after.
    pub to: RepoPath,
}

/// A line of git's conflict markers in a file a merge wrote: seven of `<`, `|`, `=` or `>`, alone or before a space and a label. The one rule of a marker line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConflictMarker {
    /// `<<<<<<<`, which opens ours.
    Ours,
    /// `|||||||`, which opens the base.
    Base,
    /// `=======`, which opens theirs.
    Theirs,
    /// `>>>>>>>`, which closes the block.
    End,
}

impl ConflictMarker {
    /// The marker `line` is, its line end left off; none where it is no marker.
    #[must_use]
    pub fn of(line: &[u8]) -> Option<ConflictMarker> {
        todo!()
    }

    /// Whether the file `raw` holds a line that is a marker, which a form's reader asks inside its read.
    #[must_use]
    pub fn held_in(raw: Raw<'_>) -> bool {
        todo!()
    }
}
