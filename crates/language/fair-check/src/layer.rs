//! What a check reads: a model, std's or a design's, with std's natives
//! and the design's deliverables.

use std::ops::Deref;

use fair_interp::interp::interpreted::Interpreted;
use fair_sema::model::Modelled;

/// A model as a check reads it.
pub(crate) struct Cx<'a> {
    within: &'a Interpreted,
}

impl<'a> Cx<'a> {
    /// `within`'s model for a check to read.
    #[must_use]
    pub(crate) const fn of(within: &'a Interpreted) -> Cx<'a> {
        Cx { within }
    }

    /// The interpretation of the model, borrowed for as long as it is, not as long as this.
    #[must_use]
    pub(crate) const fn within(&self) -> &'a Interpreted {
        self.within
    }

    /// The model, borrowed for as long as the model is, not as long as this.
    #[must_use]
    pub(crate) fn model(&self) -> &'a Modelled {
        self.within.model()
    }
}

impl Deref for Cx<'_> {
    type Target = Modelled;

    fn deref(&self) -> &Modelled {
        self.within.model()
    }
}
