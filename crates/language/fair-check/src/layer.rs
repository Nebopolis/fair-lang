//! What a check reads: a model, std's or a design's, with std's natives
//! and the design's deliverables, and the declarations of the library the
//! checks read.

use std::ops::Deref;

use fair_interp::interp::interpreted::Interpreted;
use fair_sema::model::Modelled;

use crate::items::CheckRoles;

/// A model as a check reads it, with the declarations of the library the
/// checks read.
pub(crate) struct Cx<'a> {
    within: &'a Interpreted,
    roles: CheckRoles<'a>,
}

impl<'a> Cx<'a> {
    /// `within`'s model for a check to read, with the declarations its std marks for the checks.
    #[must_use]
    pub(crate) const fn of(within: &'a Interpreted, roles: CheckRoles<'a>) -> Cx<'a> {
        Cx { within, roles }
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

    /// The declarations of the library the checks read.
    #[must_use]
    pub(crate) const fn roles(&self) -> &CheckRoles<'a> {
        &self.roles
    }
}

impl Deref for Cx<'_> {
    type Target = Modelled;

    fn deref(&self) -> &Modelled {
        self.within.model()
    }
}
