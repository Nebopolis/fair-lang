//! A value a check rests on that did not compute, said once for the checks
//! that read one: the check did not look at what it says.

use fair_base::{Cited, CitedText, DeclaredCode};
use fair_sema::model::value::ModelNoValue;

use crate::codes::{
    DeliverCode, FramesCode, JourneysCode, LevelsCode, RefinementCode, SecretsCode, WorldCode,
};
use crate::finding::Found;

/// The check that did not look, whose kind says the finding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Looking {
    Secrets,
    World,
    Deliver,
    Frames,
    Levels,
    Refinement,
    Journeys,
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
        todo!()
    }
}

impl Found for Unread {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Unread: fair_deliver::FindingCites {
    Unread { what, why, .. } => ["not checked: ", then(what), " was not read: ", then(why)],
});
