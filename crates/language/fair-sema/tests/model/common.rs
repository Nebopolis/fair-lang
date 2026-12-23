//! Designs modelled over the shared shipped-std fixture.

use std::sync::Arc;

use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_types::SignedFiles;

pub(crate) struct ModelDesign {
    model: Arc<Modelled>,
}

pub(crate) fn design(files: &[(&str, &str)]) -> ModelDesign {
    let read = fair_deliver::fixture::design(files);
    ModelDesign {
        model: Arc::clone(read.model()),
    }
}

impl ModelDesign {
    pub(crate) fn modelled(&self) -> &Modelled {
        &self.model
    }

    pub(crate) fn signed(&self) -> &SignedFiles {
        self.modelled().signed()
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        Diags::of(self.modelled())
    }
}
