//! The declarations of std's library the checks know by what each is for,
//! each marked `given <word>` in its module's text.

use fair_lang_derive::{OwnEnum, Role};
use fair_names::language::{LibraryEnum, OwnEnum as _};
use fair_names::marks::{Role as _, Words};
use fair_names::standard::StdError;
use fair_sema::model::Modelled;

/// The declared abstraction level of a design folder (`std.world.design_level`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, OwnEnum)]
pub(crate) enum DesignLevel {
    /// External world contract (`world`).
    World,
    /// Architectural overview (`overview`).
    Overview,
    /// Full detail level (`detail`, default when omitted).
    Detail,
}

impl LibraryEnum for DesignLevel {}

/// The declarations of std's library the checks read, found by their marks
/// when a caller takes std up for checking.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field, find)]
pub(crate) enum CheckRole {
    /// The folder abstraction level attribute (`std.world.level`).
    #[role(record)]
    DesignLevelAttr,
    /// The level kind field on `std.world.level`.
    LevelKind,
    /// Marks a node defined at a lower design level (`std.world.below`).
    #[role(record)]
    BelowAttr,
    /// An end-to-end journey record (`std.world.journey`).
    #[role(record)]
    JourneyRecord,
    /// The starting op or event of a `std.world.journey`.
    JourneyFrom,
    /// The destination op, event, or record of a `std.world.journey`.
    JourneyTo,
}

/// Checks that `model` declares every std role the checks read.
///
/// # Errors
/// Std lacks a role the checks read.
pub fn declared(model: &Modelled) -> Result<(), StdError> {
    CheckRoles::find(model).map(|_| ())
}

/// The words of the checks' own vocabulary, for the load's mark check.
#[must_use]
pub const fn words() -> &'static [Words] {
    &[CheckRole::WORDS, DesignLevel::WORDS]
}
