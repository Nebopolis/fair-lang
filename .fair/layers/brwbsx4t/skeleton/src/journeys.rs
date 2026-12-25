//! End-to-end journeys (`std.world.journey`): verifies that a directed flow and
//! step path connects each declared journey's `from` entry item to its `to`
//! destination item or record.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use fair_base::{CitedText, DeclaredCode, NodePath};
use fair_sema::model::declared::{Any, Declared, kind};

use crate::check::Report;
use crate::codes::JourneysCode;
use crate::finding::Found;
use crate::layer::Cx;
use crate::unread::{Looking, Unread};
use crate::within::Subject;
use crate::world::of_on;

/// A declared journey whose `to` target is unreachable from its `from` start.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct BrokenJourney {
    journey: NodePath,
    from: NodePath,
    to: NodePath,
}

impl Found for BrokenJourney {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(BrokenJourney: fair_deliver::FindingCites {
    BrokenJourney { journey, from, to } => [
        "journey ", cite(journey), " has no flow or step path from ", cite(from), " to ", cite(to),
    ],
});

/// Checks every declared `std.world.journey` value for directed reachability from `from` to `to`.
pub(crate) fn check<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

fn reaches<'m>(
    edges: &BTreeMap<Declared<'m, Any>, BTreeSet<Declared<'m, Any>>>,
    start: Declared<'m, Any>,
    goal: Declared<'m, Any>,
) -> bool {
    todo!()
}
