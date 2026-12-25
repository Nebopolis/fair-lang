//! A design's folders as an evaluation reads them from the design's own
//! name tables: each folder, the folders its files import by a `use`, and
//! the value of `KIND[folder]` that names each.

use std::collections::BTreeSet;

use fair_base::FolderPath;
use fair_names::symbols::{Group as _, ModuleId, OfHolder as _, Sym};

use crate::library::Folders;
use fair_value::EvalValue;

impl Folders<'_> {
    /// Every folder of the design, ordered by path, std's modules excluded
    /// (a [`Folders`] is opened only over a design layer).
    #[must_use]
    pub fn all(&self) -> BTreeSet<FolderPath> {
        todo!()
    }

    /// The design folders whose names a file of `folder` imports by a `use`
    /// line, ordered and deduplicated, std's modules excluded (a [`Folders`]
    /// is opened only over a design layer).
    #[must_use]
    pub fn imports(&self, folder: &FolderPath) -> BTreeSet<FolderPath> {
        todo!()
    }

    /// The value of `KIND[folder]` that names `folder`.
    #[must_use]
    pub fn value(&self, folder: &FolderPath) -> Option<EvalValue> {
        todo!()
    }

    /// The folder the value `value` of `KIND[folder]` names.
    #[must_use]
    pub fn folder(&self, value: &EvalValue) -> Option<FolderPath> {
        todo!()
    }

    /// The folder the model-bound value `value` of `KIND[folder]` names.
    #[must_use]
    pub fn folder_of(&self, value: &fair_sema::model::value::ModelValue<'_>) -> Option<FolderPath> {
        todo!()
    }
}
