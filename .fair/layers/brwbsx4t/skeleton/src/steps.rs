//! The steps check: each machine's steps against the rules it is held
//! to, the refinements of the places they write, and their calls. It
//! asks the prover, and finds nothing itself.

use std::collections::BTreeSet;

use crate::codes::{StepsCode, WaitsCode};
use fair_base::KindCode;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::Kept;

use crate::layer::Cx;
use crate::oblige::{
    About, Answers, Asked, CanTake, Goal, Holds, Keeps, Starts, StillMeets, Taken,
};
use crate::within::Subject;

/// Each rule a machine is held to, after or across each step that writes
/// what it reads; each refinement of a place a step writes, after it; and
/// that each step's calls can all hold.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// That each rule of a state leaves the machine it is of a state to start in,
/// or the first machine held to it where it is of none.
fn starting<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// That each op's server answers a call within the op's limit, where it has one.
fn answering<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Each rule of a machine or of the design that no machine is held to
/// across its steps: one over a run, which the progress check asks, and
/// one of the design no step writes what it reads of, asked in any state.
fn unheld<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Asks each rule `held` gives across its step, as the goal `goal` makes of it.
/// The prover (`Prover::decide`) refuses any goal that rests on a failed part.
pub(crate) fn ask_kept<'m, H: Kept<'m>, G: Into<Goal<'m>>>(
    held: impl Iterator<Item = H>,
    goal: impl Fn(H) -> G,
    breaks: impl KindCode,
    out: &mut Asked<'_, 'm>,
) {
    todo!()
}
