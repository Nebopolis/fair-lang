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
    let word = recorded.to_string();
    let exact = spec.domain.iter().find(|one| **one == word);
    exact.or_else(|| {
        // The last value of a count stands for each value past it.
        let last = spec.last_count()?;
        let (TraceFieldValue::Int(n), Ok(most)) = (recorded, last.parse::<i64>()) else {
            return None;
        };
        (*n > most).then_some(last)
    })
}

/// The fields `machine` holds values of among those `recorded`, with each recorded value that is
/// none of its field's.
pub(crate) fn known(
    machine: &LoweredMachine,
    next: &str,
    recorded: &BTreeMap<String, TraceFieldValue>,
) -> (Known, Vec<(TraceMismatchKind, String)>) {
    let mut known = Known::new();
    let mut wrong = Vec::new();
    let is_not = |name: &String, value: &TraceFieldValue, allowed: Vec<String>| {
        TraceMismatchKind::WrongField {
            field: name.clone(),
            recorded: value.to_string(),
            allowed,
        }
    };
    for (name, value) in recorded {
        if machine.phase_field.as_ref() == Some(name) {
            if value.to_string() != next {
                wrong.push((
                    is_not(name, value, vec![next.to_owned()]),
                    format!("records `{name}` = `{value}` in the state `{next}`"),
                ));
            }
            continue;
        }
        let Some(spec) = machine.finite_fields.iter().find(|one| one.name == *name) else {
            continue;
        };
        match read_as(spec, value) {
            Some(read) => {
                known.insert(name.clone(), read.clone());
            }
            None => wrong.push((
                is_not(name, value, spec.domain.clone()),
                format!("records `{name}` = `{value}`, which is none of its values"),
            )),
        }
    }
    (known, wrong)
}

fn not_recorded(field: &str, why: String) -> Gap {
    let field = field.to_owned();
    (TraceGapKind::NotRecorded { field }, why)
}

fn not_decided(why: String) -> Gap {
    (TraceGapKind::NotDecided, why)
}

/// The gap `what` leaves, which reads `fields`, where one of them has no value in `held`.
fn unread(
    machine: &LoweredMachine,
    held: &BTreeMap<&str, &str>,
    what: &str,
    fields: &BTreeSet<String>,
) -> Option<Gap> {
    let is_var =
        |name: &str| (machine.finite_fields.iter()).any(|s| s.name == name && s.var.is_some());
    let mut missing = (fields.iter()).filter(|name| !held.contains_key(name.as_str()));
    let first = missing.clone().next()?;
    Some(match missing.find(|name| is_var(name)) {
        Some(var) => not_decided(format!(
            "{what} is not checked: it reads the var `{var}`, which a trace does not record"
        )),
        None => not_recorded(
            first,
            format!("{what} is not checked: no step before records `{first}`"),
        ),
    })
}

/// What the fields recorded `before` and `after` a step say of `tr`, a transition of `machine`.
pub(crate) fn taken(
    machine: &LoweredMachine,
    tr: &MachineTransition,
    (before, after): (&Known, &Known),
) -> Taken {
    let mut gaps = Vec::new();
    let written =
        |name: &String| (machine.transitions.iter()).any(|tr| tr.field_updates.contains_key(name));
    // A field no step writes is the world's, which may set it between two steps.
    let env: BTreeMap<&str, &str> = (before.iter())
        .chain(after.iter().filter(|(name, _)| !written(name)))
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();

    if let Some(guard) = &tr.guard_expr {
        let mut read = BTreeSet::new();
        guard.referenced_fields(&mut read);
        if let Some(gap) = unread(machine, &env, "a guard", &read) {
            gaps.push(gap);
        } else if !guard.may_hold(&tr.from, &env, &machine.inputs) {
            let held: BTreeMap<String, String> = (read.into_iter())
                .map(|name| (name.clone(), env[name.as_str()].to_owned()))
                .collect();
            let each: Vec<String> = (held.iter())
                .map(|(name, value)| format!("`{name}` = `{value}`"))
                .collect();
            let why = format!("whose guard is false of {}", each.join(", "));
            return Taken::Refused(TraceMismatchKind::FalseGuard { held }, why);
        } else if guard.reads_input() {
            let why = "a guard reads an input, which a trace does not record";
            gaps.push(not_decided(why.to_owned()));
        }
    }
    if tr.guarded && !tr.binds {
        let why = "a guard may hold a condition the model does not read";
        gaps.push(not_decided(why.to_owned()));
    }
    for rule in &tr.lost_updates {
        gaps.push(not_decided(format!(
            "the model does not read all of `{rule}`"
        )));
    }

    for spec in &machine.finite_fields {
        let name = &spec.name;
        if spec.var.is_some() {
            if tr.field_updates.contains_key(name) {
                gaps.push(not_decided(format!(
                    "the step writes the var `{name}`, which a trace does not record"
                )));
            }
            continue;
        }
        let Some(value) = after.get(name) else {
            gaps.push(not_recorded(name, format!("the trace leaves out `{name}`")));
            continue;
        };
        if !written(name) {
            if before.get(name).is_some_and(|had| had != value) {
                gaps.push(not_decided(format!(
                    "`{name}` changed, which no step of the machine writes"
                )));
            }
            continue;
        }
        let allowed = if let Some(next) = tr.field_updates.get(name) {
            let mut read = BTreeSet::new();
            next.referenced_fields(&mut read);
            if let Some(gap) = unread(machine, &env, &format!("`{name}`"), &read) {
                gaps.push(gap);
                continue;
            }
            next.values(spec, &tr.from, &env)
        } else if let Some(kept) = env.get(name.as_str()) {
            vec![*kept]
        } else {
            gaps.push(not_recorded(
                name,
                format!("`{name}` is not checked: no step before records `{name}`"),
            ));
            continue;
        };
        if !allowed.contains(&value.as_str()) {
            let why = format!(
                "after which `{name}` is `{value}`, not {}",
                said(spec, &allowed)
            );
            let kind = TraceMismatchKind::WrongField {
                field: name.clone(),
                recorded: value.clone(),
                allowed: allowed.into_iter().map(str::to_owned).collect(),
            };
            return Taken::Refused(kind, why);
        }
    }
    let modelled = |name: &&String| {
        machine.phase_field.as_ref() == Some(*name)
            || machine.finite_fields.iter().any(|spec| spec.name == **name)
    };
    for name in machine.state_fields.iter().filter(|name| !modelled(name)) {
        gaps.push(not_decided(format!(
            "the model holds no values of `{name}`"
        )));
    }
    Taken::Allowed(gaps)
}

/// The values `allowed` of `spec`, as a message lists them.
fn said(spec: &StateFieldSpec, allowed: &[&str]) -> String {
    let past = |value: &&str| match spec.values {
        FieldValues::Count if spec.last_count().is_some_and(|last| last == value) => {
            format!("`{value}` or more")
        }
        FieldValues::Bool | FieldValues::Named | FieldValues::Count => format!("`{value}`"),
    };
    let each: Vec<String> = allowed.iter().map(past).collect();
    if each.is_empty() {
        "any value".to_owned()
    } else {
        each.join(" or ")
    }
}
