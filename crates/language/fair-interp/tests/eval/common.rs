//! Designs modelled and interpreted over the shared shipped-std fixture.

use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_types::SignedFiles;

pub(crate) struct ModelDesign {
    interpreted: Interpreted,
}

pub(crate) fn design(files: &[(&str, &str)]) -> ModelDesign {
    ModelDesign {
        interpreted: fair_deliver::fixture::design(files).interpreted,
    }
}

impl ModelDesign {
    pub(crate) fn modelled(&self) -> &Modelled {
        self.interpreted.model()
    }

    pub(crate) fn signed(&self) -> &SignedFiles {
        self.modelled().signed()
    }

    pub(crate) const fn interpreted(&self) -> &Interpreted {
        &self.interpreted
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        Diags::of(self.modelled())
    }
}
