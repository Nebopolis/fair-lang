//! Shared std and design test fixtures for language crates below
//! `fair-deliver`: std read with an empty bare module (no deliverables), plus
//! the core types' modules for custom-core tests. No shipped crate enables it.

use std::sync::{Arc, OnceLock};

use fair_base::{FolderPath, Name};
use fair_interp::interp::interpreted::Interpreted;
use fair_names::standard::StdError;
use fair_sema::model::Modelled;
use fair_syntax::{FileIds, Language, Parsed};

use crate::Std;

/// The core types' four modules, by name and text, as `Std::read` lays them
/// out, `view`, whose roles the model requires of every std, and `model`,
/// which holds `declared` that `view` uses.
pub fn core() -> impl Iterator<Item = (Name, String)> {
    let more = [
        (
            fair_base::fixed!(Name, "model"),
            include_str!("../std/model.fair"),
        ),
        (
            fair_base::fixed!(Name, "view"),
            include_str!("../std/view.fair"),
        ),
    ];
    let more = more.map(|(name, text)| (name, text.to_owned()));
    crate::read::core().chain(more)
}

/// Reads std with an empty bare module after transforming the text of `module`
/// with `edit`.
///
/// # Errors
/// Std does not read and declare clean, or lacks a declaration the core or
/// std's natives read by role.
pub fn read_with_module_edit(
    language: &Arc<Language>,
    module: &str,
    edit: impl Fn(&str) -> String,
) -> Result<Std, StdError> {
    let files = Std::build_files(None, |name, text| {
        if name.as_str() == module {
            edit(&text)
        } else {
            text
        }
    })?;
    Std::read_files(language, files)
}

/// The language every test reads by, and std read once with an empty bare
/// module (no deliverables).
fn loaded() -> &'static (Arc<Language>, Std) {
    static STD: OnceLock<(Arc<Language>, Std)> = OnceLock::new();
    STD.get_or_init(|| {
        let language = Arc::new(Language::new());
        let files = match Std::build_files(None, |_, text| text) {
            Ok(files) => files,
            Err(err) => panic!("std files build: {err:?}"),
        };
        let std = match Std::read_files(&language, files) {
            Ok(std) => std,
            Err(err) => panic!("std reads: {err:?}"),
        };
        (language, std)
    })
}

/// The language every test reads by.
#[must_use]
pub fn language() -> &'static Arc<Language> {
    &loaded().0
}

/// Std as it ships without deliverables, read once.
#[must_use]
pub fn std() -> &'static Std {
    &loaded().1
}

/// A test design read over [`std`], with its interpretation and the ids table
/// mapping each file path to its `FileId`.
#[derive(Debug)]
pub struct FixtureDesign {
    /// The design modelled over std and interpreted with std's natives.
    pub interpreted: Interpreted,
    /// The file ids minted for each written path.
    pub ids: FileIds<String>,
}

impl FixtureDesign {
    /// The design's finished model.
    #[must_use]
    pub fn model(&self) -> &Arc<Modelled> {
        self.interpreted.model()
    }
}

/// Reads `files`, each a path under the top folder and its `.fair` text, over
/// [`std`].
///
/// # Panics
/// A file's folder prefix is not a valid [`FolderPath`].
#[must_use]
pub fn design<'t>(files: &[(&str, &'t str)]) -> FixtureDesign {
    let mut ids = FileIds::design();
    let file = |(path, text): &(&str, &'t str)| {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let Ok(folder) = folder.parse::<FolderPath>() else {
            panic!("a folder path: {folder}");
        };
        ((*path).to_owned(), folder, *text)
    };
    let parsed = Parsed::read(
        language(),
        FolderPath::top().name(),
        &mut ids,
        files.iter().map(file),
    );
    let designed = std().design(&[], parsed);
    FixtureDesign {
        interpreted: designed.interpreted,
        ids,
    }
}
