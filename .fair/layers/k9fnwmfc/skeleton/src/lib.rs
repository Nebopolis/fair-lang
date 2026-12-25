//! Elaboration of a `.fair` design: typing every expression, lowering into
//! `fair-terms` core forms, narrowing types along control flow, and reading
//! std ([`std`]) and a design ([`design`]) into finished models.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use std::sync::Arc;

use fair_base::{DeclaredCode, FolderPath, Name};
use fair_core_ids::Ground as _;
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::marks::Role;
use fair_names::standard::{StdError, StdFiles};
use fair_sema::elaborated::Elaborating;
use fair_sema::model::{Modelled, StdModel};
use fair_sema::std_items::Claims;
use fair_syntax::{FileIds, Language, Parsed};
use fair_types::SignedFiles;

mod bind;
mod build;
pub mod codes;
mod decl;
mod elab;
mod expr;
mod leaving;
mod lower;
mod narrow;
mod ops;
mod pat;
mod reach;
mod stood;

/// The folder of std's modules, as a `use` line names it.
const STD: &str = "std";

/// A design modelled over std.
#[derive(Debug)]
pub struct ModelledDesign {
    /// The design's finished model.
    pub model: Modelled,
}

/// Reads std from `files`, laid out by its reader, through every core stage
/// into std's finished model, marking the functions `claims` names.
///
/// # Errors
/// Std does not read and declare clean, or lacks a declaration the core reads
/// by role.
pub fn std<R: Role>(
    language: &Arc<Language>,
    files: &StdFiles,
    claims: Claims<R>,
) -> Result<StdModel<R>, StdError> {
    todo!()
}

/// Models a design's files, `parsed`, over `std`.
#[must_use]
pub fn design<R: 'static>(
    std: &Arc<StdModel<R>>,
    codes: &[&'static DeclaredCode],
    parsed: Parsed,
) -> ModelledDesign {
    todo!()
}
