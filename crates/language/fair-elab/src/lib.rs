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
    let extra_root = fair_base::fixed!(Name, fair_names::standard::EXTRA);
    let std_sources = (files.texts()).map(|(name, text)| (FolderPath::of([name.clone()]), text));
    let extra_sources = (files.extra_texts())
        .map(|(name, text)| (FolderPath::of([extra_root.clone(), name.clone()]), text));
    let sources = (std_sources.chain(extra_sources))
        .chain(files.imported_texts())
        .enumerate()
        .map(|(at, (folder, text))| (at, folder, text));
    let root = fair_base::fixed!(Name, STD);
    let parsed = Parsed::read(language, root, &mut FileIds::std(), sources);
    let files_layer = Files::std(parsed);
    let (declared, left) = DeclaredFiles::std(&files_layer, files)?;
    let signed = SignedFiles::std(declared, left.sign)?;
    let sink = Elaborating::std(signed, claims)?;
    let elaborated = elab::run_std(&files_layer, sink, left.unelaborated);
    Ok(Modelled::over_std(elaborated))
}

/// Models a design's files, `parsed`, over `std`.
#[must_use]
pub fn design<R: 'static>(
    std: &Arc<StdModel<R>>,
    codes: &[&'static DeclaredCode],
    parsed: Parsed,
) -> ModelledDesign {
    let std_names: &DeclaredFiles = std.ground();
    let files_layer = Files::design(parsed, std_names.files());
    let (declared, left) = DeclaredFiles::design(&files_layer, std, codes);
    let std_signed = Arc::clone(std) as Arc<dyn fair_core_ids::Ground<SignedFiles>>;
    let signed = SignedFiles::design(declared, left.sign, std_signed);
    let sink = Elaborating::design(signed, std);
    let elaborated = elab::run_design(&files_layer, sink, left.unelaborated);
    ModelledDesign {
        model: Modelled::over(elaborated),
    }
}
