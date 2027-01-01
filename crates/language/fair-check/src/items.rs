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
    /// The mark of a function, an op, an interface or a folder whose calls
    /// read at most what its ceiling allows.
    #[role(record)]
    Budget,
    /// The field or the record whose collection or data bounds a budget's reads.
    BudgetWithin,
    /// Whether a budget allows a read of any collection once.
    BudgetAll,
    /// The field or the record whose collection or data bounds a budget's calls.
    BudgetCallsWithin,
    /// Whether a budget allows calls in proportion to any collection once.
    BudgetCallsAll,
    /// A rate limit a service enforces.
    #[role(record)]
    Quota,
    /// The service that enforces it.
    QuotaOf,
    /// What it counts calls for.
    QuotaScope,
    /// Whose calls draw on one count.
    QuotaShared,
    /// The most calls it allows in its span, a hint.
    QuotaMost,
    /// Its span.
    QuotaPer,
    /// Where the service states it.
    QuotaSource,
    /// The mark of a call whose calls do or do not stop when its caller stops waiting.
    #[role(record)]
    Cancel,
    /// Whether they stop.
    CancelStops,
    /// The mark of a command whose cost past its budget is known and fine.
    #[role(record)]
    Tolerate,
    /// Why its cost is fine.
    TolerateWhy,
    /// The factors whose blowup it accepts.
    TolerateBlowup,
    /// The factors whose read past the budget it accepts.
    TolerateOverBudget,
    /// The factors whose regime it accepts.
    TolerateRegime,
    /// The factors whose calls on a quota it accepts.
    TolerateRate,
    /// The factors whose calls under a time limit it accepts.
    TolerateUnfinished,
    /// The factors whose calls that go on after the caller leaves it accepts.
    TolerateOutlives,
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
    CheckRoles::find(model)?;
    fair_interp::growth::declared(model)
}

/// The words of the checks' own vocabulary and the cost domain's, for the load's mark check.
#[must_use]
pub const fn words() -> &'static [Words] {
    &[
        CheckRole::WORDS,
        DesignLevel::WORDS,
        fair_interp::growth::WORDS,
    ]
}
