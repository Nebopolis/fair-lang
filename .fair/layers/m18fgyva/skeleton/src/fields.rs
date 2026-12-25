//! What the values a trace records around a step say of a transition: whether its guard holds of
//! the fields before the step and of what its event brought, and whether its effects allow what
//! each field holds after it.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang::{FieldValues, MachineTransition, StateExpr, StateFieldSpec};

use crate::lower::LoweredMachine;
use crate::trace::{TraceFieldValue, TraceGapKind, TraceMismatchKind, path_matches};

/// The value recorded of each finite field, or of each input, as the model names it.
pub(crate) type Known = BTreeMap<String, String>;

/// What a trace records around one step.
#[derive(Clone, Copy)]
pub(crate) struct Around<'t> {
    /// The fields before it.
    pub(crate) before: &'t Known,
    /// The fields after it.
    pub(crate) after: &'t Known,
    /// The inputs it took.
    pub(crate) inputs: &'t Known,
}

/// What a step leaves unchecked: whether a fuller trace would close it, and the reason.
pub(crate) type Gap = (TraceGapKind, String);

/// What the recorded fields say of a transition.
pub(crate) enum Taken {
    /// The step may be it, for all but these gaps.
    Allowed(Vec<Gap>),
    /// The step is not it.
    Refused(TraceMismatchKind, String),
}

/// The value of `spec` that `recorded` is, none where it is none of its values.
fn read_as<'s>(spec: &'s StateFieldSpec, recorded: &TraceFieldValue) -> Option<&'s String> {
    todo!()
}

fn is_not(name: &str, value: &TraceFieldValue, allowed: Vec<String>) -> TraceMismatchKind {
    todo!()
}

/// The fields `machine` holds values of among those `recorded`, with each recorded value that is
/// none of its field's.
pub(crate) fn known(
    machine: &LoweredMachine,
    next: &str,
    recorded: &BTreeMap<String, TraceFieldValue>,
) -> (Known, Vec<(TraceMismatchKind, String)>) {
    todo!()
}

/// The inputs `machine` reads among those `recorded` of a step on `event`, with each recorded
/// value that is none of its input's, and a gap for each name that is no input it reads.
pub(crate) fn taken_in(
    machine: &LoweredMachine,
    event: &str,
    recorded: &BTreeMap<String, TraceFieldValue>,
) -> (Known, Vec<(TraceMismatchKind, String)>, Vec<Gap>) {
    todo!()
}

fn not_recorded(field: &str, why: String) -> Gap {
    todo!()
}

fn not_decided(why: String) -> Gap {
    todo!()
}

/// The gap `what` leaves, which reads `fields`, where one of them has no value in `held`.
fn unread(
    machine: &LoweredMachine,
    held: &BTreeMap<&str, &str>,
    what: &str,
    fields: &BTreeSet<String>,
) -> Option<Gap> {
    todo!()
}

/// The fields as a guard of `machine` reads them at a step: those before it, and each no step
/// writes as it is after it, since the world may set it between two steps.
fn read_at<'t>(
    machine: &LoweredMachine,
    Around { before, after, .. }: Around<'t>,
) -> BTreeMap<&'t str, &'t str> {
    todo!()
}

/// What the values recorded around a step from `state` on `event` leave unchecked of `machine`
/// staying there, which it does where no case takes the step; none where they make the guard of a
/// case true.
pub(crate) fn may_stay(
    machine: &LoweredMachine,
    (state, event): (&str, &str),
    around: Around<'_>,
) -> Option<Vec<Gap>> {
    todo!()
}

fn partly_read() -> Gap {
    todo!()
}

/// Each input of `machine` as a trace that records `inputs` leaves it: one the trace leaves out may
/// have been any of its values.
fn may_be(machine: &LoweredMachine, inputs: &Known) -> Vec<StateFieldSpec> {
    todo!()
}

/// The gap `what` leaves, which reads the inputs `read`, where the trace does not record one.
fn left_out(what: &str, read: &BTreeSet<String>, inputs: &Known) -> Option<Gap> {
    todo!()
}

/// Whether `guard`, of a step from `state`, may hold where the fields hold `env` and the step took
/// `inputs`: what of it is not checked, or why it is false.
fn guard_holds(
    machine: &LoweredMachine,
    (state, guard): (&str, &StateExpr),
    env: &BTreeMap<&str, &str>,
    inputs: &Known,
) -> Result<Option<Gap>, (TraceMismatchKind, String)> {
    todo!()
}

/// What is recorded around a step says of `tr`, a transition of `machine`.
pub(crate) fn taken(machine: &LoweredMachine, tr: &MachineTransition, around: Around<'_>) -> Taken {
    todo!()
}

/// The values `allowed` of `spec`, as a message lists them.
fn said(spec: &StateFieldSpec, allowed: &[&str]) -> String {
    todo!()
}
