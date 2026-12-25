//! What several workspaces share: names, a tool's name, a model's name and
//! tier, written decimal numbers, finding severities, the means to declare
//! finding codes, how a rule is shown to hold and how its evidence stands, a
//! repository's paths and its files at one revision, git's object ids and a
//! branch's name, a design's places, a job's key and its runtime folder's
//! place, the cells a tie row is written in, a value kept in versioned parts
//! counted by one clock, the words a reading of an edit is stated in, who a
//! session with a person's tools speaks as, whose failure an error is, a
//! crate's name, and a check's report of findings. Every value read from text
//! is read by `FromStr` from its [`Word`], and is saved and sent as its word;
//! its `Display` is the phrase a person reads. It exports the derives of its
//! own traits, so no other crate names `fair-derive`.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

// The derives name foundation traits as `::fair_base::...`, here too.
extern crate self as fair_base;

/// Builds a fixed value of `$ty` at compile time, so a literal that breaks the type's rule fails to compile instead of panicking at runtime.
///
/// ```
/// use fair_base::{BranchName, fixed};
/// let main = fixed!(BranchName, "main");
/// assert_eq!(main.as_str(), "main");
/// ```
///
/// Calling `BranchName::fixed` outside a constant fails to compile:
///
/// ```compile_fail
/// use fair_base::BranchName;
/// let _ = BranchName::fixed("a");
/// ```
///
/// Passing a non-constant string fails to compile:
///
/// ```compile_fail
/// use fair_base::{BranchName, fixed};
/// fn make(name: &'static str) -> BranchName {
///     fixed!(BranchName, name)
/// }
/// ```
///
/// Passing a literal that breaks the type's rule fails to compile:
///
/// ```compile_fail
/// use fair_base::{BranchName, fixed};
/// let _ = fixed!(BranchName, "-bad");
/// ```
#[macro_export]
macro_rules! fixed {
    ($ty:path, $value:expr $(,)?) => {
        const { <$ty>::__fixed($value) }
    };
}

mod again;
#[cfg(test)]
mod base_tests;
mod branch;
mod codes;
mod crate_name;
mod design;
mod digest;
mod edit;
mod finding;
mod is;
mod job;
mod key;
mod model;
mod name;
mod near;
mod nonzero;
mod num;
pub mod oid;
mod parts;
mod read;
mod reads;
mod repo;
mod rust_map;
mod sent;
mod severity;
mod shown;
mod stated;
mod tie;
mod verdict;
mod versioned;
mod voice;
mod walk;
mod whose;
mod word;
mod words;

pub use again::CallAgain;
pub use branch::{BranchName, NameWord, literal_steps};
pub use codes::{CodeKind, DeclaredCode, KindCode, Twice, Weight};
pub use crate_name::CrateName;
pub use design::{
    DESIGN_CHECK, DesignFile, DesignPath, FolderPath, Located, NodePath, Outlined, PartKey,
    ShownFolder, TextFile,
};
pub use digest::Digest;
pub use edit::{CommitOrigin, EditKind};
pub use fair_derive::{
    Codes, FieldsSchema, Is, Leaf, Numbered, Parts, SaidPhrase, SavedWord, Spelled, TextSchema,
    Variants, Visit, WordSchema, alike, facts,
};
pub use fair_derive_names::{RUST_KEYWORDS, derived_method};
// The opaque results of a read, which a holder of files and a reader of them name; a form is defined only where `fair-form` is a dependency.
pub use fair_form::{FileOf, Sink, Spelt};
pub use finding::{FindingKind, ReportKind};
pub use is::{All, Has, Is, IsUnit};
pub use job::{JobHash, Resolved, RuntimeDir};
pub use key::{KeyMint, NodeKey, ShortHash};
pub use model::{ModelName, Tier, tier};
pub use name::Name;
pub use near::{closest, distance};
pub use nonzero::NonZeroInt;
pub use num::{Decimal, Digits, OutOfRange, Sign};
pub use oid::id::{BlobId, CommitId, IdKind, ObjectId, Oid, TreeId};
pub use parts::{Leaf, Parts, Text};
pub use read::{IdNumber, Numbered, Separated, Unparsed};
pub use reads::{ReadKind, read_kind};
pub use repo::{
    ConflictMarker, DeliverablePlace, DesignHome, DirName, EntrySet, FileChanges, FileWrites,
    Files, FilesAs, FilesWrite, FoundPath, InDeliverable, KeptFolder, MemoryFiles, NamedPath,
    PathChange, PathRefused, PlainPath, Refusing, Rename, RepoDir, RepoEntry, RepoPath, Unreadable,
    Unwritten, is_plain_step,
};
pub use rust_map::RustMap;
pub use sent::SentWords;
pub use severity::{BySeverity, Severity};
pub use shown::TiedNode;
pub use stated::{RowKey, StatedAt, StatedFinding, StatedSubject};
pub use tie::Cell;
pub use verdict::{CheckEnd, NoVerdict};
pub use versioned::{Clock, PartVersion, Versioned};
pub use voice::Speaker;
pub use whose::{Fails, Failure, SaidFailure, failure};
pub use word::{SavedText, Word};
pub use words::{
    Citation, CitationMark, CiteKind, Cited, CitedText, CrateWords, Foreign, Mark, MarkedWords,
    OwnCrate, OwnWords, Plainly, Render, Sent, TypedText, Uncited, WordsOf,
};

/// What only the derives and the hand-written walks name: the seals a trait takes, the marker of a walk, and the functions a word's saved form goes through.
#[doc(hidden)]
pub mod __derived;
