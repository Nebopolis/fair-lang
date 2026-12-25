//! Designs modelled over the shared shipped-std fixture.

use std::sync::Arc;

use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_types::SignedFiles;

pub(crate) struct ModelDesign {
    model: Arc<Modelled>,
}

pub(crate) fn design(files: &[(&str, &str)]) -> ModelDesign {
    todo!()
}

impl ModelDesign {
    pub(crate) fn modelled(&self) -> &Modelled {
        todo!()
    }

    pub(crate) fn signed(&self) -> &SignedFiles {
        todo!()
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        todo!()
    }
}
