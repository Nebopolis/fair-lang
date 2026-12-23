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
        match self {
            Arrives::Unraised { .. } => CompositionCode::Unraised,
            Arrives::Unreached => CompositionCode::Unreached,
        }
        .declared()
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
    machine.origins(event).any(|origin| {
        let Some(line) = origin else {
            return false;
        };
        let from = line.from();
        let calls = cx
            .sends()
            .any(|sent| sent.calls(op) && sent.senders().any(|sender| sender == from));
        line.crosses() || calls
    })
}

/// Each op a machine of a component takes that no flow carries to it, and
/// each transition nothing brings what it takes.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for machine in cx.declared::<kind::Machine>() {
        let Some(component) = machine.home() else {
            continue;
        };
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        let Some(at) = machine.at() else { continue };
        let taken: BTreeSet<Declared<'_, kind::Event>> =
            (model.steps()).flat_map(|step| step.events()).collect();
        let mut transitions: Vec<(fair_syntax::NodeRef, bool)> = Vec::new();
        for step in model.steps() {
            if !step.is_case() {
                continue;
            }
            let brought = step.events().any(|event| model.delivers(event));
            match transitions.iter_mut().find(|(one, _)| *one == step.at()) {
                Some((_, any)) => *any |= brought,
                None => transitions.push((step.at(), brought)),
            }
        }
        for (transition, _) in transitions.iter().filter(|(_, brought)| !brought) {
            out.say((*transition, Subject::WHOLE), &Arrives::Unreached);
        }
        for event in &taken {
            if let Some(op) = event.as_kind::<kind::Op>()
                && !raised(cx, model, *event, op)
            {
                let found = Arrives::Unraised {
                    op: op.path(),
                    component: component.path(),
                };
                out.say((at, Subject::declared(op)), &found);
            }
        }
    }
}

/// Each rule over the collection a machine runs an instance for each
/// member of, across each step of one instance that writes nothing else
/// the rule reads: two instances are the step's and any other.
pub(crate) fn member_rules<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for machine in cx.model().declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        for step in model.steps() {
            // The steps check asks a rule this step writes more of.
            let goal = |member| Instances { member };
            let members = step.member_rules();
            ask_kept(members, goal, CompositionCode::Breaks, out);
        }
    }
}
