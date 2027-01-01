//! The declarations of std's library the checks know by what each is for,
//! each marked `given <word>` in its module's text.

use fair_lang_derive::Role;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::StdError;
use fair_sema::model::Modelled;

/// The declarations of std's library the checks read, found by their marks
/// when a caller takes std up for checking.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field, find)]
pub(crate) enum CheckRole {
    /// Marks a node defined at a lower design level (`std.world.below`).
    #[role(record)]
    BelowAttr,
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
    &[CheckRole::WORDS]
}
