//! The steps check: each machine's steps against the rules it is held
//! to, the refinements of the places they write, and their calls. It
//! asks the prover, and finds nothing itself.

use std::collections::BTreeSet;

use crate::check::Report;
use crate::codes::{StepsCode, WaitsCode};
use crate::finding::Found;
use fair_base::{Cited, CitedText, DeclaredCode, KindCode, NodePath};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::every::CannotAsk;
use fair_sema::model::handles::{Graded as _, Kept, StepRuleAsk};
use fair_sema::model::place::PlaceAt;
use fair_syntax::NodeRef;

use crate::layer::Cx;
use crate::oblige::{
    About, Answers, Asked, CanTake, EndWithin, Goal, Holds, Keeps, KeepsAlone, KeepsEnd,
    LeftWithin, Starts, StillMeets, Taken,
};
use crate::skipped::Skip;
use crate::unread::{Looking, Unread};
use crate::within::Subject;

enum LifespanFinding {
    UnlifespannedComponent(NodePath),
    UnlifespannedFolder(NodePath),
    BadStartTarget {
        place: CitedText<Cited>,
        lifespan: NodePath,
    },
    BadStartRead {
        place: CitedText<Cited>,
        collection: CitedText<Cited>,
        lifespan: NodePath,
    },
}

fair_base::words!(LifespanFinding: Cited {
    LifespanFinding::UnlifespannedComponent(home) => [
        cite(home),
        " writes what outlives memory and lives in no lifespan: give it a `via` lifespan attribute",
    ],
    LifespanFinding::UnlifespannedFolder(home) => [
        "steps in ",
        cite(home),
        " write what outlives memory and live in no lifespan: give the folder or a component a `via` lifespan attribute",
    ],
    LifespanFinding::BadStartTarget { place, lifespan } => [
        then(place),
        " does not start anew when ",
        cite(lifespan),
        " ends, so a start rule cannot set it",
    ],
    LifespanFinding::BadStartRead {
        place,
        collection,
        lifespan,
    } => [
        then(collection),
        " starts anew when ",
        cite(lifespan),
        " ends, so ",
        then(place),
        " has nothing that it was: a `via unique` field that outlives the lifespan keeps the members",
    ],
});

impl Found for LifespanFinding {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            LifespanFinding::UnlifespannedComponent(_)
            | LifespanFinding::UnlifespannedFolder(_) => StepsCode::NoLifespan.declared(),
            LifespanFinding::BadStartTarget { .. } => StepsCode::StartPlace.declared(),
            LifespanFinding::BadStartRead { .. } => StepsCode::StartWas.declared(),
        }
    }
}

/// Checks structural lifespan obligations: steps writing places that outlive memory
/// must live in a lifespan, and start-outcome rules (`:=` / `:∈`) may target only
/// places that start anew in their lifespan.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let model = cx.model();
    for one in model.unlifespanned_writes() {
        let home = model.handle::<Any>(one.home).path();
        let found = if one.is_folder {
            LifespanFinding::UnlifespannedFolder(home)
        } else {
            LifespanFinding::UnlifespannedComponent(home)
        };
        out.say((one.at, Subject::WHOLE), &found);
    }
    for bad in model.bad_start_targets() {
        let place = PlaceAt::new(model, bad.place.clone()).said();
        let lifespan = model.handle::<Any>(bad.lifespan).path();
        let found = LifespanFinding::BadStartTarget { place, lifespan };
        out.say((bad.at, Subject::node(bad.at)), &found);
    }
    for bad in model.bad_start_reads() {
        let place = PlaceAt::new(model, bad.place.clone()).said();
        let collection = PlaceAt::new(model, bad.collection.clone()).said();
        let lifespan = model.handle::<Any>(bad.lifespan).path();
        let found = LifespanFinding::BadStartRead {
            place,
            collection,
            lifespan,
        };
        out.say((bad.at, Subject::node(bad.at)), &found);
    }
    let mut failed_on = BTreeSet::new();
    for err in cx.within().wait_errors() {
        failed_on.insert(err.on);
        report_wait_error(model, err, out);
    }
    let mut eval = fair_interp::eval::Eval::over(cx.within());
    for op in model.declared_by_design::<kind::Op>() {
        if !failed_on.contains(&op.sym())
            && let Err(err) = eval.ends_within_err(op, None)
        {
            report_wait_error(model, &err, out);
        }
    }
}

fn report_wait_error(
    model: &fair_sema::model::Modelled,
    err: &fair_interp::eval::WaitError,
    out: &mut Report<'_, '_>,
) {
    let on = model.declaration(err.on);
    let func = model.handle::<kind::Fn>(err.func);
    let Some(at) = on.at_design().or_else(|| func.at_design()) else {
        return;
    };
    let what = CitedText::new()
        .cite(func.path())
        .text(" on ")
        .cite(on.path());
    let why = fair_sema::model::value::ModelNoValue::new(model, err.why.clone());
    if let Some(unread) = Unread::of(Looking::Waits, what, &why) {
        out.say((at, Subject::declared(func)), &unread);
    }
}

/// Each rule a machine is held to, after or across each step that writes
/// what it reads; each refinement of a place a step writes, after it; and
/// that each step's calls can all hold. The same is asked of each step no
/// machine takes.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let model = cx.model();
    for declared in model.declared::<kind::Machine>() {
        let Some(Ok(machine)) = declared.model() else {
            continue;
        };
        for taken in machine.steps() {
            let named = taken.named();
            for outcome in taken.step_rules() {
                match outcome {
                    StepRuleAsk::Asked(held) => {
                        ask_kept(
                            std::iter::once(held),
                            |held| Keeps { held },
                            StepsCode::Breaks,
                            out,
                        );
                    }
                    StepRuleAsk::Cannot(held, why) => {
                        let rule = held.rule();
                        let at_step = (taken.at(), Subject::after(rule.any(), named));
                        let about = about(rule, Subject::step(named), at_step);
                        if let Some(ruled) = out.rule_step(about.clone(), taken, held) {
                            let skip = match why {
                                CannotAsk::ExitsInstance => {
                                    Skip::exits_step(rule.path(), taken.said_of_machine())
                                }
                            };
                            out.cannot_ask_step(ruled, about, taken, skip);
                        }
                    }
                }
            }
            for refinement in taken.refinements() {
                let about = About {
                    node: refinement.stated_by().at_design().unwrap_or(taken.at()),
                    subject: Subject::after(refinement.stated_by(), named),
                };
                let goal = StillMeets { refinement };
                out.oblige_step(about, taken, goal, StepsCode::Breaks);
            }
            if taken.may_be_ruled() {
                let about = About {
                    node: taken.at(),
                    subject: Subject::step(named),
                };
                let goal = CanTake {
                    step: Taken::Machine(taken),
                };
                out.oblige_step(about, taken, goal, StepsCode::Breaks);
            }
        }
    }
    alone(cx, out);
    lifespan_ends(cx, out);
    starting(cx, out);
    unheld(cx, out);
    answering(cx, out);
}

/// That each end step of every lifespan keeps every rule asked across it,
/// leaves every place it sets or writes within its refinements, and has
/// satisfiable start-outcome rules.
fn lifespan_ends<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for end in cx.model().lifespan_ends() {
        let named = end.named();
        if end.has_start_rules() {
            let about = About {
                node: end.at(),
                subject: Subject::end(named),
            };
            let goal = CanTake {
                step: Taken::End(end),
            };
            out.oblige(about, goal, StepsCode::Breaks);
        }
        for refinement in end.refinements() {
            let about = About {
                node: refinement
                    .written()
                    .stated_by()
                    .at_design()
                    .unwrap_or(end.at()),
                subject: Subject::after_end(refinement.written().stated_by(), named),
            };
            out.oblige(about, EndWithin { refinement }, StepsCode::Breaks);
        }
        for kept in end.rules() {
            let rule = kept.rule();
            let at_end = (end.at(), Subject::after_end(rule.any(), named));
            let about = about(rule, Subject::end(named), at_end);
            if let Some(ruled) = out.rule(about.clone(), rule) {
                let goal = |_| KeepsEnd { rule: kept };
                out.oblige_rule(ruled, about, StepsCode::Breaks, goal);
            }
        }
    }
    for (rule, events) in cx.model().unheld_lifespan_rules() {
        let Some(node) = rule.at() else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        if let Some(ruled) = out.rule(about.clone(), rule) {
            let named = events.into_iter().map(|ev| ev.path()).collect();
            out.no_lifespan(ruled, about, named);
        }
    }
}

/// That the rules of each step no machine takes can all hold, that it leaves
/// each place it writes within its type, and that it keeps each rule of the
/// design that reads what it writes.
fn alone<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for taken in cx.model().lone_steps() {
        let node = taken.at();
        if taken.is_first() {
            let about = About {
                node,
                subject: Subject::WHOLE,
            };
            let step = Taken::Lone(taken);
            out.oblige(about, CanTake { step }, StepsCode::Breaks);
        }
        for refinement in taken.refinements() {
            let about = About {
                node,
                subject: Subject::declared(refinement.written().stated_by()),
            };
            out.oblige(about, LeftWithin { refinement }, StepsCode::Breaks);
        }
        for kept in taken.rules() {
            let rule = kept.rule();
            let at_step = (node, Subject::declared(rule));
            let about = about(rule, Subject::declared(taken.declared()), at_step);
            if let Some(ruled) = out.rule(about.clone(), rule) {
                let goal = |_| KeepsAlone { rule: kept };
                out.oblige_rule(ruled, about, StepsCode::Breaks, goal);
            }
        }
    }
}

/// That each rule of a state leaves the machine it is of a state to start in,
/// or the first machine held to it where it is of none.
fn starting<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let mut seen = BTreeSet::new();
    for machine in cx.model().declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        for rule in model.start_rules() {
            if !seen.insert(rule.id()) {
                continue;
            }
            let at_machine = (machine.node(), Subject::declared(rule));
            let about = about(rule, Subject::declared(machine), at_machine);
            if let Some(ruled) = out.rule(about.clone(), rule) {
                let goal = |rule| Starts { rule, machine };
                out.oblige_rule(ruled, about, StepsCode::Breaks, goal);
            }
        }
    }
}

/// That each op's server answers a call within its `ends_within` bound, where it has one.
fn answering<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let mut eval = fair_interp::eval::Eval::over(cx.within());
    for op in cx.model().declared::<kind::Op>() {
        if let Some(node) = op.at()
            && matches!(eval.ends_within(op, None), Ok(Some(_)))
        {
            let about = About {
                node,
                subject: Subject::WHOLE,
            };
            out.oblige(about, Answers { op }, WaitsCode::Late);
        }
    }
}

/// Each rule of a machine or of the design that no machine is held to
/// across its steps: one over a run, which the progress check asks, and
/// one of a state of the design no step writes what it reads of, asked in
/// any state.
fn unheld<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for rule in cx.model().unheld_rules() {
        let about = About {
            node: rule.node(),
            subject: Subject::WHOLE,
        };
        if rule.is_assumed() && rule.given_law().is_some() {
            out.oblige(about, Holds { rule }, StepsCode::Breaks);
            continue;
        }
        if let Some(ruled) = out.rule(about.clone(), rule) {
            out.oblige_rule(ruled, about, StepsCode::Breaks, |rule| Holds { rule });
        }
    }
}

/// What a goal of `rule` is about: the rule, for `asked`, where the design
/// states it, and for a rule of std the part of the design it is asked of.
fn about(
    rule: Declared<'_, kind::Rule>,
    asked: Subject,
    (node, subject): (NodeRef, Subject),
) -> About {
    match rule.at_design() {
        Some(node) => About {
            node,
            subject: asked,
        },
        None => About { node, subject },
    }
}

/// Asks each rule `held` gives across its step, as the goal `goal` makes of it.
/// The prover (`Prover::decide`) refuses any goal that rests on a failed part.
pub(crate) fn ask_kept<'m, H: Kept<'m>, G: Into<Goal<'m>>>(
    held: impl Iterator<Item = H>,
    goal: impl Fn(H) -> G,
    breaks: impl KindCode,
    out: &mut Asked<'_, 'm>,
) {
    for h in held {
        let (rule, step) = (h.rule(), h.step());
        let at_step = (step.at(), Subject::after(rule.any(), step.named()));
        let about = about(rule, Subject::step(step.named()), at_step);
        if let Some(ruled) = out.rule_step(about.clone(), step, h) {
            out.oblige_step_rule(ruled, about, step, breaks, &goal);
        }
    }
}
