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
        JourneysCode::Broken.declared()
    }
}

fair_base::words!(BrokenJourney: fair_deliver::FindingCites {
    BrokenJourney { journey, from, to } => [
        "journey ", cite(journey), " has no flow or step path from ", cite(from), " to ", cite(to),
    ],
});

/// Checks every declared `std.world.journey` value for directed reachability from `from` to `to`.
pub(crate) fn check<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>) {
    let roles = cx.roles();
    let declared_journeys: Vec<_> = cx.within().declared_values(roles.journey_record).collect();
    if declared_journeys.is_empty() {
        return;
    }

    // Directed graph over declarations (items, components, records):
    // - Flow `A -> B { item }`: `A -> item`, `item -> B`.
    // - Component `C` serving op `O`: `O -> C`.
    // - Machine `M` in home `H`: for each step on `ev` sending `sent` or calling `op`:
    //   `ev -> sent`, `ev -> op`, `ev -> M.record`, and `ev -> H`.
    let mut edges: BTreeMap<Declared<'m, Any>, BTreeSet<Declared<'m, Any>>> = BTreeMap::new();
    let mut add = |a: Declared<'m, Any>, b: Declared<'m, Any>| {
        edges.entry(a).or_default().insert(b);
    };

    for line in cx.lines() {
        let from = line.from().any();
        let to = line.to().any();
        for item in line.items() {
            let item = item.any();
            add(from, item);
            add(item, to);
        }
    }

    for component in cx.declared::<kind::Component>() {
        for op in cx.declared::<kind::Op>() {
            if component.serves(op) {
                add(op.any(), component.any());
            }
        }
    }

    for machine in cx.declared::<kind::Machine>() {
        let home = machine.home().map(Declared::any);
        if let Ok(Some(model)) = machine.model().transpose() {
            let record = model.state_record().map(Declared::any);
            for step in model.steps() {
                let events: Vec<_> = step.events().map(Declared::any).collect();
                let Ok(crossings) = step.crossings() else {
                    continue;
                };
                let crossings: Vec<_> = crossings.collect();
                for on in events {
                    if let Some(h) = home {
                        add(on, h);
                    }
                    if let Some(r) = record {
                        add(on, r);
                    }
                    for (crossing, _) in &crossings {
                        let sent = crossing.sent();
                        for item in sent.items() {
                            add(on, item.any());
                        }
                        if let Some(called) = sent.called() {
                            add(on, called.any());
                        }
                    }
                }
            }
        }
    }

    for (value_decl, result) in declared_journeys {
        let is_end = |field| field == roles.journey_from || field == roles.journey_to;
        let lacking = match &result {
            Ok(part) => (part.lacking(is_end)).map(|(field, why)| (of_on(field, value_decl), why)),
            Err(why) => Some((CitedText::new().cite(value_decl.path()), why.clone())),
        };
        if let Some((what, why)) = lacking
            && let (Some(unread), Some(at)) =
                (Unread::of(Looking::Journeys, what, &why), value_decl.at())
        {
            out.say((at, Subject::WHOLE), &unread);
        }
        let Ok(part) = result else {
            continue;
        };
        let Some(from) = part.field(roles.journey_from).and_then(|v| v.declared()) else {
            continue;
        };
        let Some(to) = part.field(roles.journey_to).and_then(|v| v.declared()) else {
            continue;
        };
        let Some(at) = value_decl.at() else {
            continue;
        };
        if !reaches(&edges, from, to) {
            out.say(
                (at, Subject::WHOLE),
                &BrokenJourney {
                    journey: value_decl.path(),
                    from: from.path(),
                    to: to.path(),
                },
            );
        }
    }
}

fn reaches<'m>(
    edges: &BTreeMap<Declared<'m, Any>, BTreeSet<Declared<'m, Any>>>,
    start: Declared<'m, Any>,
    goal: Declared<'m, Any>,
) -> bool {
    if start == goal {
        return true;
    }
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(cur) = queue.pop_front() {
        let Some(nexts) = edges.get(&cur) else {
            continue;
        };
        for &next in nexts {
            if next == goal {
                return true;
            }
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    false
}
