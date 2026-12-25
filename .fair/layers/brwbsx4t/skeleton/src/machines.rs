//! The machines check: what each machine's tables say of its states and
//! events. What the tables decide it finds itself. Whether guards can
//! both hold, or can all fail, and which states are reached and left
//! whatever each choice of state takes, it asks the prover.

use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_sema::codes::MachinesCode;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{MachineRef, StepRef};
use fair_syntax::NodeRef;
use std::collections::BTreeMap;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::oblige::{About, Asked, CaseTaken, Disjoint, Leaves, PairCovered, Reached};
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
        todo!()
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
    MachineSaid::Adds { of, state, event, to } => [
        "this machine refines ", cite(of), " and adds ",
        each(to, ", ", |target| [cite(state), " on ", cite(event), " → ", then(target)]),
        ", which ", cite(of), " does not allow",
    ],
});

/// The subject of one pair, with where each of its moves goes.
type Targets = (Subject, Vec<CitedText<Cited>>);

/// What each machine that refines another owes it: every transition of
/// the other kept, and none added the other does not allow. The moves
/// of one pair at one node are one finding about that pair.
fn refinements(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each machine's pairs, its states' reach, and the steps that take one
/// pair: the step model's tables.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// What one machine's tables decide.
fn tables(model: MachineRef<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Asks of each state that the initial state reach it, and of each that
/// is not terminal that a case leave it where it is reached.
fn reach<'m>(model: MachineRef<'m>, line: NodeRef, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Asks of each machine that each state be reached and left, that no case
/// be shadowed or overlap another, and that each pair of state and event
/// be covered.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}
