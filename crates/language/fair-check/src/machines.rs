//! The machines check: what each machine's tables say of its states and
//! events. What the tables decide it finds itself. Whether guards can
//! both hold, or can all fail, and which states are reached and left
//! whatever each choice of state takes, it asks the prover.

use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{MachineRef, StepRef};
use fair_sema::model::machine::Unrefined;
use fair_syntax::NodeRef;
use std::collections::BTreeMap;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::oblige::{About, Asked, CaseTaken, Disjoint, Ends, Leaves, PairCovered, Reached};
use crate::within::Subject;

/// What the machines check finds in a machine's tables, each design name
/// by its path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum MachineSaid {
    /// A terminal state a step leaves.
    Terminal { state: NodePath },
    /// A state a line names that is no value of the machine's state.
    Shape { state: NodePath },
    /// Transitions a refining machine drops against the machine it
    /// refines, of one pair.
    Drops {
        of: NodePath,
        state: NodePath,
        event: NodePath,
        to: Vec<CitedText<Cited>>,
    },
    /// Transitions a refining machine only allows that the machine it
    /// refines requires, of one pair.
    Weakens {
        of: NodePath,
        state: NodePath,
        event: NodePath,
        to: Vec<CitedText<Cited>>,
    },
    /// Transitions a refining machine adds that the machine it refines
    /// does not allow, of one pair.
    Adds {
        of: NodePath,
        state: NodePath,
        event: NodePath,
        to: Vec<CitedText<Cited>>,
    },
}

impl Found for MachineSaid {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            MachineSaid::Terminal { .. } => MachinesCode::Terminal,
            MachineSaid::Shape { .. } => MachinesCode::Shape,
            MachineSaid::Drops { .. } | MachineSaid::Weakens { .. } | MachineSaid::Adds { .. } => {
                MachinesCode::Refines
            }
        }
        .declared()
    }
}

fair_base::words!(MachineSaid: fair_deliver::FindingCites {
    MachineSaid::Terminal { state } => [cite(state), " is terminal, and this transition leaves it"],
    MachineSaid::Shape { state } => [cite(state), " is no value of the machine's state"],
    MachineSaid::Drops { of, state, event, to } if to.len() == 1 => [
        "this machine refines ", cite(of), " and leaves out its transition ",
        each(to, ", ", |target| [cite(state), " on ", cite(event), " → ", then(target)]),
    ],
    MachineSaid::Drops { of, state, event, to } => [
        "this machine refines ", cite(of), " and leaves out its transitions ",
        each(to, ", ", |target| [cite(state), " on ", cite(event), " → ", then(target)]),
    ],
    MachineSaid::Weakens { of, state, event, to } => [
        "this machine refines ", cite(of), " and only allows ",
        each(to, ", ", |target| [cite(state), " on ", cite(event), " → ", then(target)]),
        ", which ", cite(of), " requires. Write it with no grade",
    ],
    MachineSaid::Adds { of, state, event, to } => [
        "this machine refines ", cite(of), " and adds ",
        each(to, ", ", |target| [cite(state), " on ", cite(event), " → ", then(target)]),
        ", which ", cite(of), " does not allow",
    ],
});

/// The subject of one pair, with where each of its moves goes.
type Targets = (Subject, Vec<CitedText<Cited>>);

/// What each machine that refines another owes it: every must transition
/// of the other kept as one, and none added the other does not allow. The
/// moves of one pair at one node are one finding about that pair.
fn refinements(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for machine in cx.declared::<kind::Machine>() {
        let Some(Ok(model)) = machine.model() else {
            continue;
        };
        let Some(of) = machine.refines() else {
            continue;
        };
        let Some(Ok(refined)) = of.model() else {
            continue;
        };
        let Some(line) = machine.at() else { continue };
        let mut found: BTreeMap<(NodeRef, NodePath, NodePath, Unrefined), Targets> =
            BTreeMap::new();
        for (how, moved) in model.unrefined(refined) {
            let at = match how {
                Unrefined::Dropped => line,
                Unrefined::Weakened | Unrefined::Added => moved.at(),
            };
            let pair = (at, moved.state_path(), moved.event_path(), how);
            let subject = Subject::pair_named(moved.state_name(), moved.event_name());
            found
                .entry(pair)
                .or_insert_with(|| (subject, Vec::new()))
                .1
                .push(moved.to());
        }
        for ((at, state, event, how), (subject, to)) in found {
            let of = of.path();
            let said = match how {
                Unrefined::Dropped => MachineSaid::Drops {
                    of,
                    state,
                    event,
                    to,
                },
                Unrefined::Weakened => MachineSaid::Weakens {
                    of,
                    state,
                    event,
                    to,
                },
                Unrefined::Added => MachineSaid::Adds {
                    of,
                    state,
                    event,
                    to,
                },
            };
            out.say((at, subject), &said);
        }
    }
}

/// Each machine's pairs, its states' reach, and the steps that take one
/// pair: the step model's tables.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for machine in cx.declared::<kind::Machine>() {
        if let Some(Ok(model)) = machine.model() {
            tables(model, out);
        }
    }
    refinements(cx, out);
}

/// What one machine's tables decide.
fn tables(model: MachineRef<'_>, out: &mut Report<'_, '_>) {
    let Some(line) = model.declared().at() else {
        return;
    };
    for state in model.misnamed() {
        let subject = Subject::declared(state);
        out.say(
            (line, subject),
            &MachineSaid::Shape {
                state: state.path(),
            },
        );
    }
    for step in model.steps().filter(StepRef::is_case) {
        for state in step.misnamed() {
            let subject = Subject::declared(state);
            let said = MachineSaid::Shape {
                state: state.path(),
            };
            out.say((step.at(), subject), &said);
        }
        for state in step.leaves_terminal() {
            let subject = Subject::state(state);
            let said = MachineSaid::Terminal {
                state: state.path(),
            };
            out.say((step.at(), subject), &said);
        }
    }
}

/// Asks of each state that the initial state reach it, and of each that
/// is not terminal that a case leave it where it is reached.
fn reach<'m>(model: MachineRef<'m>, line: NodeRef, out: &mut Asked<'_, 'm>) {
    for state in model.states() {
        let about = About {
            node: line,
            subject: Subject::state(state),
        };
        out.oblige(about.clone(), Reached { state }, MachinesCode::Unreachable);
        if !state.is_terminal() {
            out.oblige(about, Leaves { state }, MachinesCode::DeadEnd);
        }
    }
}

/// Asks of each machine that each state be reached and left, that each run can
/// go on to an end, that no case be shadowed or overlap another, and that each
/// pair of state and event be covered.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    for declared in cx.model().declared::<kind::Machine>() {
        let Some(line) = declared.at() else { continue };
        let machine = match declared.model() {
            None => continue,
            Some(Ok(model)) => model,
            Some(Err(why)) => {
                let subject = Subject::declared(declared);
                let about = About {
                    node: line,
                    subject,
                };
                out.no_model(about, why);
                continue;
            }
        };
        reach(machine, line, out);
        let about = About {
            node: line,
            subject: Subject::WHOLE,
        };
        let codes = (MachinesCode::NoEnd, MachinesCode::EndUndecided);
        out.oblige_or(about, Ends { machine }, codes);
        // A case below a condition is shadowed where the cases above take all it would.
        for step in machine.owed_cases() {
            let about = About {
                node: step.at(),
                subject: Subject::WHOLE,
            };
            let goal = CaseTaken { step };
            out.oblige(about, goal, MachinesCode::Shadowed);
        }
        for overlap in machine.overlaps() {
            let (first, second) = overlap.sites();
            let about = About {
                node: second,
                subject: Subject::node(first),
            };
            let goal = Disjoint { overlap };
            out.oblige(about, goal, MachinesCode::Overlap);
        }
        for pair in machine.owed_pairs() {
            let about = About {
                node: line,
                subject: Subject::pair(pair),
            };
            out.oblige(about, PairCovered { pair }, MachinesCode::Unhandled);
        }
    }
}
