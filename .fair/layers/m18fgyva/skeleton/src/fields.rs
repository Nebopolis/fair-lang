//! What the fields a trace records around a step say of a transition: whether its guard holds
//! before the step, and whether its effects allow what each field holds after it.

use std::collections::{BTreeMap, BTreeSet};

use fair_lang::{FieldValues, MachineTransition, StateFieldSpec};

use crate::lower::LoweredMachine;
use crate::trace::{TraceFieldValue, TraceGapKind, TraceMismatchKind};

/// The value recorded of each finite field, as the model names it.
pub(crate) type Known = BTreeMap<String, String>;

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

/// The fields `machine` holds values of among those `recorded`, with each recorded value that is
/// none of its field's.
pub(crate) fn known(
    machine: &LoweredMachine,
    next: &str,
    recorded: &BTreeMap<String, TraceFieldValue>,
) -> (Known, Vec<(TraceMismatchKind, String)>) {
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

/// What the fields recorded `before` and `after` a step say of `tr`, a transition of `machine`.
pub(crate) fn taken(
    machine: &LoweredMachine,
    tr: &MachineTransition,
    (before, after): (&Known, &Known),
) -> Taken {
    todo!()
}

/// The values `allowed` of `spec`, as a message lists them.
fn said(spec: &StateFieldSpec, allowed: &[&str]) -> String {
    todo!()
}
