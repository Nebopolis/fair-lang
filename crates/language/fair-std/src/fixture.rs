//! The core types' modules as std lays them out, for the tests of the crate
//! below this one that read std over the core and an empty bare module of
//! their own. No shipped crate reads it.

use std::sync::Arc;

use fair_base::Name;
use fair_names::standard::StdError;
use fair_syntax::Language;

use crate::{DeliverModule, Std};

/// The core types' four modules, by name and text, as `Std::read` lays them
/// out (`core`'s with the `wire_case` enum `WireCase` declares), and `view`,
/// whose roles the model requires of every std.
pub fn core() -> impl Iterator<Item = (Name, String)> {
    let view = (
        fair_base::fixed!(Name, "view"),
        include_str!("../std/view.fair").to_owned(),
    );
    crate::read::core().chain(std::iter::once(view))
}

/// Reads std with `deliver` as its bare module after transforming the text of
/// `module` with `edit`.
///
/// # Errors
/// Std does not read and declare clean, or lacks a declaration the core or
/// std's natives read by role.
pub fn read_with_module_edit(
    language: &Arc<Language>,
    deliver: DeliverModule,
    module: &str,
    edit: impl Fn(&str) -> String,
) -> Result<Std, StdError> {
    let files = Std::build_files(deliver, |name, text| {
        if name.as_str() == module {
            edit(&text)
        } else {
            text
        }
    })?;
    Std::read_files(language, files)
}
