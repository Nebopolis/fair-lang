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
        todo!()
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
    todo!()
}

type FlowEdge<'m> = (Declared<'m, kind::Component>, Declared<'m, kind::Item>);
type EdgeSites<'m> = BTreeMap<FlowEdge<'m>, fair_syntax::NodeRef>;

fn upper_boundary<'m>(
    cx: &'m Cx<'_>,
    upper: Declared<'m, kind::Component>,
    parts: &BTreeSet<Declared<'m, kind::Component>>,
) -> (EdgeSites<'m>, EdgeSites<'m>) {
    todo!()
}

/// Checks boundary flow conservation for one refined component `upper` and its refining `parts`.
fn check_boundary<'m>(
    cx: &'m Cx<'_>,
    upper: Declared<'m, kind::Component>,
    parts: &BTreeSet<Declared<'m, kind::Component>>,
    is_outside: &impl Fn(Declared<'m, kind::Component>) -> bool,
    out: &mut Report<'_, '_>,
) {
    todo!()
}
