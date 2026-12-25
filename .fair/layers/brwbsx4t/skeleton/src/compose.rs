//! The composition: what reaches each machine along the flows. An op a
//! machine of a component takes reaches it only where a flow carries it
//! to the component, and a transition is taken only where something brings
//! what it takes. A pair no transition answers is the machines check's.

use std::collections::BTreeSet;

use crate::codes::CompositionCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::MachineRef;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::oblige::{Asked, Instances};
use crate::steps::ask_kept;
use crate::within::Subject;
use fair_base::{DeclaredCode, NodePath};

/// What the composition check finds of a machine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Arrives {
    /// An op a machine of `component` takes that nothing raises for it: no
    /// flow carries it there.
    Unraised { op: NodePath, component: NodePath },
    /// A transition of a machine none of whose events or ops anything
    /// brings, which no item that reaches the machine takes.
    Unreached,
}

impl Found for Arrives {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Arrives: fair_deliver::FindingCites {
    Arrives::Unraised { op, component } => [
        "nothing raises ", cite(op), " for ", cite(component),
        ": no flow carries it from the outside or from a machine that sends it, and no timer raises it",
    ],
    Arrives::Unreached => [
        "no flow, send, timer or observation brings what this transition takes, so it is never taken",
    ],
});

/// Whether a flow brings `op` to the component of `machine` from where it
/// is raised: the outside, another folder, or a component whose steps call it.
fn raised(
    cx: &Cx<'_>,
    machine: MachineRef<'_>,
    event: Declared<'_, kind::Event>,
    op: Declared<'_, kind::Op>,
) -> bool {
    todo!()
}

/// Each op a machine of a component takes that no flow carries to it, and
/// each transition nothing brings what it takes.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each rule over the collection a machine runs an instance for each
/// member of, across each step of one instance that writes nothing else
/// the rule reads: two instances are the step's and any other.
pub(crate) fn member_rules<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}
