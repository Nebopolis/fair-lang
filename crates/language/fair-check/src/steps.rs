//! The steps check: each machine's steps against the rules it is held
//! to, the refinements of the places they write, and their calls. It
//! asks the prover, and finds nothing itself.

use std::collections::BTreeSet;

use crate::codes::{StepsCode, WaitsCode};
use fair_base::KindCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::Kept;
use fair_syntax::NodeRef;

use crate::layer::Cx;
use crate::oblige::{
    About, Answers, Asked, CanTake, Goal, Holds, Keeps, KeepsAlone, LeftWithin, Starts, StillMeets,
    Taken,
};
use crate::within::Subject;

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
            let goal = |held| Keeps { held };
            ask_kept(taken.held_rules(), goal, StepsCode::Breaks, out);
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
    starting(cx, out);
    unheld(cx, out);
    answering(cx, out);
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

/// That each op's server answers a call within the op's limit, where it has one.
fn answering<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for op in cx.model().declared::<kind::Op>() {
        let Some(node) = op.at().filter(|_| op.limited(None)) else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        out.oblige(about, Answers { op }, WaitsCode::Late);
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
