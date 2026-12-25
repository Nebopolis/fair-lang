//! The checks, and the suite that runs them. The suite shows every
//! diagnostic a stage holds itself, so no check restates one.

use fair_sema::codes::MachinesCode;
use fair_types::codes::TypesCode;

use crate::check::Report;
use crate::codes::{AttrsCode, CompositionCode, ModelCode, StepsCode};
use crate::cost::CommandCost;
use crate::deliver::Deliver;
use crate::finding::Findings;
use crate::layer::Cx;
use crate::oblige::{About, Asked, GoalDraft, Meets};
use crate::within::Subject;
use crate::{
    attrs, compose, cost, flows, functions, journeys, levels, load, machines, model, owed,
    refinement, routines, shapes, steps, surface, views, world,
};

/// Each value of a sound body against each refinement its place asks:
/// the obligations the elaborator recorded. Those of a body that holds
/// an error are not asked, and the error is shown as itself.
fn refinements<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Runs every check over `cx`, in order: each computing check's findings
/// into `findings`, each asking check's goals into `draft`. `design` is
/// the deliverables check over the kinds and the deliverables a design
/// declares, none for std's own text, which has no design to decide the
/// rules over the model of or deliverables to check. What each command
/// `via cost.budget` reads.
pub(crate) fn run<'m>(
    cx: &Cx<'m>,
    design: Option<Deliver<'_>>,
    findings: &mut Findings<'m>,
    draft: &mut GoalDraft<'m>,
) -> Vec<CommandCost> {
    todo!()
}
