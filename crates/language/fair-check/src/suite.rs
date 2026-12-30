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
    let model = cx.model();
    for owed in model.obligations() {
        let about = About {
            node: owed.at(),
            subject: Subject::declared(owed.stated_by()),
        };
        let goal = Meets { obligation: owed };
        out.oblige(about, goal, TypesCode::Refinement);
    }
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
    let mut report = Report::into(findings);
    refinements(cx, &mut Asked::new::<TypesCode>(draft));
    machines::check(cx, &mut report);
    machines::ask(cx, &mut Asked::new::<MachinesCode>(draft));
    flows::check(cx, &mut report);
    attrs::check(cx, &mut report);
    attrs::ask(cx, &mut Asked::new::<AttrsCode>(draft));
    if design.is_some() {
        model::ask(cx, &mut Asked::new::<ModelCode>(draft));
    }
    functions::ask(cx, &mut Asked::new::<StepsCode>(draft));
    steps::ask(cx, &mut Asked::new::<StepsCode>(draft));
    compose::member_rules(cx, &mut Asked::new::<CompositionCode>(draft));
    Asked::new::<StepsCode>(draft).rest(cx);
    world::frames(cx, &mut report);
    world::waits(cx, &mut report);
    let (costs, handlers) = cost::check(cx, &mut report);
    load::check(cx, &handlers, &mut report);
    world::execs(cx, &mut report);
    world::check(cx, &mut report);
    world::ownership(cx, &mut report);
    world::secrets(cx, &mut report);
    levels::check(cx, &mut report);
    refinement::check(cx, &mut report);
    journeys::check(cx, &mut report);
    compose::check(cx, &mut report);
    routines::check(cx, &mut report, &mut Asked::new::<TypesCode>(draft));
    routines::silent(cx, &mut report);
    shapes::check(cx, &mut report);
    surface::check(cx, &mut report);
    owed::check(cx, &mut report);
    views::check(cx, &mut report);
    if let Some(deliver) = design {
        deliver.check(&mut report);
    }
    costs
}
