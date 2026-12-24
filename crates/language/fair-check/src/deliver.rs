//! The deliverables check: what a design's lines say of its deliverables
//! that the kinds in use and the deliverables it declares do not have. A
//! deliverable is left out where an earlier one on its folder writes a place
//! the same way; and a deliverable is left out whose path is absolute, climbs
//! above the repository's top, holds a step no path holds, is not of the
//! form its kind declares, or lies in a folder the host keeps.

use crate::codes::DeliverCode;
use fair_base::DeclaredCode;
use fair_deliver::{Deliverables, LeftOut, LeftOutCause, ReservedCheck};

use crate::check::Report;
use crate::finding::Found;
use crate::unread::{Looking, Unread};
use crate::within::Subject;

/// The deliverables check, of the `deliver` kind, over the deliverables a
/// design declares.
pub(crate) struct Deliver<'d> {
    pub(crate) delivered: &'d Deliverables,
}

/// What the deliverables check finds, in fair-deliver's own words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Undelivered {
    /// A deliverable left out for its place or its path.
    Deliverable(LeftOut),
    /// A check left out for taking the design check's name.
    Check(ReservedCheck),
}

impl Found for Undelivered {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Undelivered::Deliverable(found) => match found.cause() {
                LeftOutCause::Place => DeliverCode::Place,
                LeftOutCause::Path => DeliverCode::Path,
            },
            Undelivered::Check(_) => DeliverCode::Check,
        }
        .declared()
    }
}

fair_base::words!(Undelivered: fair_deliver::FindingCites {
    Undelivered::Deliverable(found) => [then(found)],
    Undelivered::Check(found) => [then(found)],
});

impl Deliver<'_> {
    pub(crate) fn check(&self, out: &mut Report<'_, '_>) {
        for left_out in fair_deliver::left_out(self.delivered) {
            let at = (left_out.node, Subject::WHOLE);
            out.say(at, &Undelivered::Deliverable(left_out.clone()));
        }
        for reserved in fair_deliver::reserved(self.delivered) {
            let at = (reserved.node, Subject::WHOLE);
            out.say(at, &Undelivered::Check(reserved.clone()));
        }
        for unread in fair_deliver::unread(self.delivered) {
            let said = Unread {
                looking: Looking::Deliver,
                what: unread.what.clone(),
                why: unread.why.clone(),
            };
            out.say((unread.node, Subject::WHOLE), &said);
        }
    }
}
