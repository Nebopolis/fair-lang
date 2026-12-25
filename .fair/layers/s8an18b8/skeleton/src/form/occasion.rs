//! What a rule's `when` names as the step it holds of.

use fair_lang_base::{Diagnosed, Leaf};
use fair_lang_derive::Group;
use fair_names::symbols::{OpId, SubsetId, VariantId};

use crate::model::machine::Event;

/// What a rule's `when` names as the step it holds of: an op, an event,
/// or the events of a subset.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Occasion {
    /// An op served: the rule reads `input` and `answer`.
    Op(OpId),
    /// An event taken.
    Event(VariantId),
    /// Any event of a subset taken.
    Events(SubsetId),
}

impl Occasion {
    /// The op served, none for an event or a subset.
    pub(crate) const fn op(self) -> Option<OpId> {
        todo!()
    }

    /// The event taken, none for an op or a subset.
    pub(crate) const fn as_event(self) -> Option<VariantId> {
        todo!()
    }

    /// The events it names, each of a subset's as `held` lists them.
    pub(crate) fn events<'h>(
        self,
        held: impl FnOnce(SubsetId) -> &'h [VariantId],
    ) -> impl Iterator<Item = Event> + 'h {
        todo!()
    }
}
