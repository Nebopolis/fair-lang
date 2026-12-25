//! Designs modelled and interpreted over the shared shipped-std fixture.

use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_types::SignedFiles;

pub(crate) struct ModelDesign {
    interpreted: Interpreted,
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

    pub(crate) const fn interpreted(&self) -> &Interpreted {
        todo!()
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        todo!()
    }
}
