//! A design's folders as an evaluation reads them from the design's own
//! name tables: each folder, the folders its files import by a `use`, and
//! the value of `KIND[folder]` that names each.

use std::collections::BTreeSet;

use fair_base::FolderPath;
use fair_names::symbols::{Group as _, ModuleId, OfHolder as _, Sym};
use fair_syntax::NodeRef;

use crate::library::Folders;
use fair_value::EvalValue;

impl Folders<'_> {
    /// Every folder of the design, ordered by path, std's modules excluded
    /// (a [`Folders`] is opened only over a design layer).
    #[must_use]
    pub fn all(&self) -> BTreeSet<FolderPath> {
        let files = self.files;
        let modules = files.symbols().ids().filter_map(ModuleId::of);
        modules
            .filter_map(|module| files.folder_of(module))
            .collect()
    }

    /// The design folders whose names a file of `folder` imports by a `use`
    /// line, ordered and deduplicated, std's modules excluded (a [`Folders`]
    /// is opened only over a design layer).
    #[must_use]
    pub fn imports(&self, folder: &FolderPath) -> BTreeSet<FolderPath> {
        self.files.imported(folder).into_iter().collect()
    }

    /// Each design folder a file of `folder` imports by a `use` line, with the
    /// `use` line that imports it.
    #[must_use]
    pub fn import_sites(&self, folder: &FolderPath) -> Vec<(FolderPath, NodeRef)> {
        self.files.imported_sites(folder)
    }

    /// The value of `KIND[folder]` that names `folder`.
    #[must_use]
    pub fn value(&self, folder: &FolderPath) -> Option<EvalValue> {
        let module = self.files.module_at(folder)?;
        Some(EvalValue::Node(fair_names::symbols::Holder::Decl(
            module.symbol(),
        )))
    }

    /// The folder the value `value` of `KIND[folder]` names.
    #[must_use]
    pub fn folder(&self, value: &EvalValue) -> Option<FolderPath> {
        let EvalValue::Node(holder) = value else {
            return None;
        };
        let module = ModuleId::of(Sym::of_holder(*holder)?)?;
        self.files.folder_of(module)
    }

    /// The folder the model-bound value `value` of `KIND[folder]` names.
    #[must_use]
    pub fn folder_of(&self, value: &fair_sema::model::value::ModelValue<'_>) -> Option<FolderPath> {
        self.folder(value.raw())
    }
}
