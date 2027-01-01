//! A value a check rests on that did not compute, said once for the checks
//! that read one: the check did not look at what it says.

use fair_base::{Cited, CitedText, DeclaredCode};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::value::ModelNoValue;

use crate::codes::{DeliverCode, JourneysCode, LevelsCode, RefinementCode, StepsCode, WaitsCode};
use crate::finding::Found;

/// `field` of what `on` carries, as a finding names it.
pub(crate) fn of_on(field: Declared<'_, kind::Field>, on: Declared<'_, Any>) -> CitedText<Cited> {
    CitedText::new()
        .text("`")
        .text(field.name().as_str())
        .text("` of ")
        .cite(on.path())
}

/// The check that did not look, whose kind says the finding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Looking {
    Deliver,
    Levels,
    Refinement,
    Journeys,
    Steps,
    Waits,
}

/// That the value `what` names was not read, for `why`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unread {
    pub(crate) looking: Looking,
    pub(crate) what: CitedText<Cited>,
    pub(crate) why: CitedText<Cited>,
}

impl Unread {
    /// What `looking` says of the value `what` that has none for `why`;
    /// nothing where it rests on an error, which shows itself.
    pub(crate) fn of(
        looking: Looking,
        what: CitedText<Cited>,
        why: &ModelNoValue<'_>,
    ) -> Option<Unread> {
        why.error().is_none().then(|| Unread {
            looking,
            what,
            why: why.said(),
        })
    }
}

impl Found for Unread {
    fn code(&self) -> &'static DeclaredCode {
        match self.looking {
            Looking::Deliver => DeliverCode::Undecided.declared(),
            Looking::Levels => LevelsCode::Undecided.declared(),
            Looking::Refinement => RefinementCode::Undecided.declared(),
            Looking::Journeys => JourneysCode::Undecided.declared(),
            Looking::Steps => StepsCode::Undecided.declared(),
            Looking::Waits => WaitsCode::Undecided.declared(),
        }
    }
}

fair_base::words!(Unread: fair_deliver::FindingCites {
    Unread { what, why, .. } => ["not checked: ", then(what), " was not read: ", then(why)],
});
