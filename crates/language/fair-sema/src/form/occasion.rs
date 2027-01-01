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
        match self {
            Occasion::Op(op) => Some(op),
            Occasion::Event(_) | Occasion::Events(_) => None,
        }
    }

    /// The event taken, none for an op or a subset.
    /// The event variant this occasion names, if it is one.
    #[must_use]
    pub const fn as_event(self) -> Option<VariantId> {
        match self {
            Occasion::Event(variant) => Some(variant),
            Occasion::Op(_) | Occasion::Events(_) => None,
        }
    }

    /// The events it names, each of a subset's as `held` lists them.
    pub(crate) fn events<'h>(
        self,
        held: impl FnOnce(SubsetId) -> &'h [VariantId],
    ) -> impl Iterator<Item = Event> + 'h {
        let (one, each): (Option<Event>, &[VariantId]) = match self {
            Occasion::Op(op) => (Some(Event::Op(op)), &[]),
            Occasion::Event(variant) => (Some(Event::Variant(variant)), &[]),
            Occasion::Events(subset) => (None, held(subset)),
        };
        one.into_iter()
            .chain(each.iter().copied().map(Event::Variant))
    }
}
