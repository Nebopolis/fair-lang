//! The `deliver` module's own declarations that its readers read, each
//! marked `given <word>` in the module's text, so a field renamed in the
//! text keeps its role and a role the text lacks fails the load rather than
//! reading as no deliverable.

use crate::DeliverReach;
use fair_lang_derive::Role;
use fair_names::standard::StdError;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::roles::EnumCases;

/// The `deliver` module's own declarations a deliverable's and a check's
/// readers read.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(field, find)]
pub(crate) enum DeliverRole {
    /// Where what a deliverable ships lies, every scope rule's.
    DeliverablePath,
    /// The members a grouping deliverable names public.
    GroupingPublic,
    /// What a covering deliverable may cover.
    CoveringReach,
    /// What a covering deliverable's named value names.
    CoveringCovers,
    /// Whether a covering deliverable's folder is the job's checkout's alone, untracked by git.
    CoveringEphemeral,
    /// The record of a check, whose values are the checks a design declares.
    #[role(record)]
    Check,
    /// A check's program.
    CheckProgram,
    /// A check's arguments.
    CheckArgs,
}

/// What a model's `deliver` module gives its readers: its own fields and
/// the cases of how far a covering deliverable reaches.
pub struct DeliverReads<'m> {
    pub(crate) fields: DeliverRoles<'m>,
    pub(crate) reach: EnumCases<DeliverReach>,
}

impl<'m> DeliverReads<'m> {
    /// The record of a check, whose values are the checks a design declares.
    #[must_use]
    pub const fn check_record(&self) -> Declared<'m, kind::Record> {
        self.fields.check
    }
}

/// What the `deliver` module of `model` gives the readers of deliverables
/// and checks, where `model` is std's or a model over it.
///
/// # Errors
/// A role the readers read is filled by no declaration, or the module's
/// enum of reach has no case for a variant.
pub fn declared(model: &Modelled) -> Result<DeliverReads<'_>, StdError> {
    Ok(DeliverReads {
        fields: DeliverRoles::find(model)?,
        reach: model.cases::<DeliverReach>()?,
    })
}
