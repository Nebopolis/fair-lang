//! Shared shipped-std fixture re-exports plus custom-core std helpers for
//! elaboration and std-loading tests.

#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::sync::Arc;

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diags, FileId};
use fair_names::marks::{Role, Words};
use fair_names::standard::StdFiles;
use fair_sema::model::{Modelled, StdModel};
use fair_sema::std_items::Claims;
use fair_std::Std;
use fair_syntax::{FileIds, Language, Parsed};
use fair_types::SignedFiles;

/// An empty native role vocabulary for custom-core std tests that compute no
/// library natives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum NoComputes {}

impl Role for NoComputes {
    const ALL: &'static [NoComputes] = &[];
    const WORDS: Words = Words::new(&[]);

    fn word(self) -> &'static str {
        todo!()
    }
}

/// Claims for tests that declare no library natives.
pub(crate) const NO_CLAIMS: Claims<NoComputes> = Claims::of(|role| match role {});

/// The language every test reads by.
pub(crate) fn language() -> &'static Arc<Language> {
    todo!()
}

/// Std as it ships, read once.
pub(crate) fn std() -> &'static Std {
    todo!()
}

/// The core's own text, as std ships it.
pub(crate) fn core() -> String {
    todo!()
}

/// Std's files over the core types' modules and an empty bare module named
/// `deliver`, with `core`'s text as given, and the modules `more`.
pub(crate) fn core_files(core: &str, more: &[(&str, &str)]) -> StdFiles {
    todo!()
}

/// A design's files, each by its path under the top folder, modelled over
/// `std`.
pub(crate) struct Design {
    model: Arc<Modelled>,
    ids: FileIds<String>,
}

/// `files`, each a path under the top folder and its text, as a design
/// modelled over `std`.
pub(crate) fn design(_std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

/// `files` as a design modelled over a custom `std` as read by
/// [`fair_elab::std`].
pub(crate) fn design_over<'t, R: 'static>(
    std: &Arc<StdModel<R>>,
    files: &[(&str, &'t str)],
) -> Design {
    todo!()
}

impl Design {
    /// The design through every stage.
    pub(crate) fn modelled(&self) -> &Modelled {
        todo!()
    }

    /// The design's signed types and names.
    pub(crate) fn signed(&self) -> &SignedFiles {
        todo!()
    }

    /// Every error and warning the design holds, each once, in order.
    pub(crate) fn diags(&self) -> Diags<'_> {
        todo!()
    }

    /// The path of the file `file`.
    pub(crate) fn path(&self, file: FileId) -> Option<&String> {
        todo!()
    }
}
