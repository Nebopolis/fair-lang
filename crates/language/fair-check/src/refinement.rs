//! Piecewise component refinement (`std.world.part_of`): verifies that the
//! parts refining a higher-level component conserve every external boundary
//! flow and add no unlisted boundary flow to or from outside components.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Declared, kind};

use crate::check::Report;
use crate::codes::RefinementCode;
use crate::finding::Found;
use crate::items::DesignLevel;
use crate::layer::Cx;
use crate::levels::module_level;
use crate::unread::{Looking, Unread};
use crate::within::Subject;
use crate::world::of_on;

/// What the component refinement check finds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum RefinementGap {
    /// A component refines itself or participates in a refinement cycle.
    Cycle { component: NodePath },
    /// An external incoming flow into a refined component has no matching incoming flow on any refining part.
    UncoveredIngress {
        component: NodePath,
        from: NodePath,
        item: NodePath,
    },
    /// An external outgoing flow from a refined component has no matching outgoing flow from any refining part.
    UncoveredEgress {
        component: NodePath,
        to: NodePath,
        item: NodePath,
    },
    /// A refining part has an external flow to or from an outside component not declared on the refined component.
    UnlistedBoundary {
        part: NodePath,
        refines: NodePath,
        outside: NodePath,
        item: NodePath,
        incoming: bool,
    },
}

impl Found for RefinementGap {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            RefinementGap::Cycle { .. } => RefinementCode::Cycle,
            RefinementGap::UncoveredIngress { .. } => RefinementCode::UncoveredIngress,
            RefinementGap::UncoveredEgress { .. } => RefinementCode::UncoveredEgress,
            RefinementGap::UnlistedBoundary { .. } => RefinementCode::UnlistedBoundary,
        }
        .declared()
    }
}

fair_base::words!(RefinementGap: fair_deliver::FindingCites {
    RefinementGap::Cycle { component } => [
        cite(component), " participates in a `world.part_of` refinement cycle",
    ],
    RefinementGap::UncoveredIngress { component, from, item } => [
        "no component refining ", cite(component), " receives ", cite(item), " from ", cite(from),
    ],
    RefinementGap::UncoveredEgress { component, to, item } => [
        "no component refining ", cite(component), " sends or calls ", cite(item), " to ", cite(to),
    ],
    RefinementGap::UnlistedBoundary { part, refines, outside, item, incoming } if *incoming => [
        cite(part), " refines ", cite(refines), " and receives ", cite(item), " from ",
        cite(outside), ", which ", cite(refines), " does not declare on its boundary",
    ],
    RefinementGap::UnlistedBoundary { part, refines, outside, item, .. } => [
        cite(part), " refines ", cite(refines), " and sends or calls ", cite(item), " to ",
        cite(outside), ", which ", cite(refines), " does not declare on its boundary",
    ],
});

/// Checks piecewise boundary conservation for every component with `std.world.part_of` refiners.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let Some((mark, of_field)) = cx.component_refines_mark() else {
        return;
    };
    let outside_mark = cx.outside_mark();
    let is_outside =
        |c: Declared<'_, kind::Component>| outside_mark.is_some_and(|outside| c.carries(outside));

    let mut parent_of: BTreeMap<Declared<'_, kind::Component>, Declared<'_, kind::Component>> =
        BTreeMap::new();
    let mut parts_of: BTreeMap<
        Declared<'_, kind::Component>,
        BTreeSet<Declared<'_, kind::Component>>,
    > = BTreeMap::new();

    for component in cx.declared::<kind::Component>() {
        let Some(attr) = component.attrs().find(|attr| attr.record() == mark) else {
            continue;
        };
        let value = match Eval::over(cx.within()).given(attr, of_field) {
            Ok(value) => value,
            Err(why) => {
                let what = of_on(of_field, component.any());
                if let (Some(unread), Some(at)) =
                    (Unread::of(Looking::Refinement, what, &why), component.at())
                {
                    out.say((at, Subject::WHOLE), &unread);
                }
                continue;
            }
        };
        let Some(target) = value
            .declared()
            .and_then(Declared::as_kind::<kind::Component>)
        else {
            continue;
        };
        parent_of.insert(component, target);
        parts_of.entry(target).or_default().insert(component);
    }

    if parts_of.is_empty() {
        return;
    }

    // Cycle check: report only components that lie on a cycle, not acyclic stems leading into one.
    let mut cyclic = BTreeSet::new();
    for &component in parent_of.keys() {
        let mut cursor = component;
        let mut seen = BTreeSet::new();
        while let Some(&next) = parent_of.get(&cursor) {
            if !seen.insert(cursor) {
                if cursor == component {
                    cyclic.insert(component);
                    if let Some(at) = component.at() {
                        out.say(
                            (at, Subject::WHOLE),
                            &RefinementGap::Cycle {
                                component: component.path(),
                            },
                        );
                    }
                }
                break;
            }
            cursor = next;
        }
    }

    // Piecewise boundary flow conservation per acyclic refined component C.
    for (&upper, parts) in &parts_of {
        if cyclic.contains(&upper) {
            continue;
        }
        check_boundary(cx, upper, parts, &is_outside, out);
    }
}

type FlowEdge<'m> = (Declared<'m, kind::Component>, Declared<'m, kind::Item>);
type EdgeSites<'m> = BTreeMap<FlowEdge<'m>, fair_syntax::NodeRef>;

fn upper_boundary<'m>(
    cx: &'m Cx<'_>,
    upper: Declared<'m, kind::Component>,
    parts: &BTreeSet<Declared<'m, kind::Component>>,
) -> (EdgeSites<'m>, EdgeSites<'m>) {
    let mut ingress = BTreeMap::new();
    let mut egress = BTreeMap::new();
    for line in cx.lines() {
        if line.to() == upper && line.from() != upper && !parts.contains(&line.from()) {
            for item in line.items() {
                ingress
                    .entry((line.from(), item))
                    .or_insert_with(|| line.at());
            }
        }
        if line.from() == upper && line.to() != upper && !parts.contains(&line.to()) {
            for item in line.items() {
                egress.entry((line.to(), item)).or_insert_with(|| line.at());
            }
        }
    }
    (ingress, egress)
}

/// Checks boundary flow conservation for one refined component `upper` and its refining `parts`.
fn check_boundary<'m>(
    cx: &'m Cx<'_>,
    upper: Declared<'m, kind::Component>,
    parts: &BTreeSet<Declared<'m, kind::Component>>,
    is_outside: &impl Fn(Declared<'m, kind::Component>) -> bool,
    out: &mut Report<'_, '_>,
) {
    let (upper_ingress_sites, upper_egress_sites) = upper_boundary(cx, upper, parts);
    let mut parts_ingress: BTreeSet<FlowEdge<'m>> = BTreeSet::new();
    let mut parts_egress: BTreeSet<FlowEdge<'m>> = BTreeSet::new();

    let upper_is_world = module_level(cx, upper.module()) == DesignLevel::World;
    let is_lower_detail_event = |item: Declared<'m, kind::Item>| -> bool {
        upper_is_world
            && item.as_kind::<kind::Op>().is_none()
            && module_level(cx, item.module()) != DesignLevel::World
    };

    for line in cx.lines() {
        let from_in = parts.contains(&line.from());
        let to_in = parts.contains(&line.to());
        if to_in && !from_in && line.from() != upper {
            for item in line.items() {
                parts_ingress.insert((line.from(), item));
                if is_outside(line.from())
                    && !is_lower_detail_event(item)
                    && !upper_ingress_sites.contains_key(&(line.from(), item))
                {
                    out.say(
                        (line.at(), Subject::declared(item.any())),
                        &RefinementGap::UnlistedBoundary {
                            part: line.to().path(),
                            refines: upper.path(),
                            outside: line.from().path(),
                            item: item.path(),
                            incoming: true,
                        },
                    );
                }
            }
        }
        if from_in && !to_in && line.to() != upper {
            for item in line.items() {
                parts_egress.insert((line.to(), item));
                if is_outside(line.to())
                    && !is_lower_detail_event(item)
                    && !upper_egress_sites.contains_key(&(line.to(), item))
                {
                    out.say(
                        (line.at(), Subject::declared(item.any())),
                        &RefinementGap::UnlistedBoundary {
                            part: line.from().path(),
                            refines: upper.path(),
                            outside: line.to().path(),
                            item: item.path(),
                            incoming: false,
                        },
                    );
                }
            }
        }
    }

    for (&(from, item), &at) in &upper_ingress_sites {
        if !parts_ingress.contains(&(from, item)) {
            out.say(
                (at, Subject::declared(item.any())),
                &RefinementGap::UncoveredIngress {
                    component: upper.path(),
                    from: from.path(),
                    item: item.path(),
                },
            );
        }
    }
    for (&(to, item), &at) in &upper_egress_sites {
        if !parts_egress.contains(&(to, item)) {
            out.say(
                (at, Subject::declared(item.any())),
                &RefinementGap::UncoveredEgress {
                    component: upper.path(),
                    to: to.path(),
                    item: item.path(),
                },
            );
        }
    }
}
