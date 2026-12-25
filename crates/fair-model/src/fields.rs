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

fn is_not(name: &str, value: &TraceFieldValue, allowed: Vec<String>) -> TraceMismatchKind {
    TraceMismatchKind::WrongField {
        field: name.to_owned(),
        recorded: value.to_string(),
        allowed,
    }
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

/// The inputs `machine` reads among those `recorded` of a step on `event`, with each recorded
/// value that is none of its input's, and a gap for each name that is no input it reads.
pub(crate) fn taken_in(
    machine: &LoweredMachine,
    event: &str,
    recorded: &BTreeMap<String, TraceFieldValue>,
) -> (Known, Vec<(TraceMismatchKind, String)>, Vec<Gap>) {
    let (mut known, mut wrong, mut gaps) = (Known::new(), Vec::new(), Vec::new());
    // An event's own name for a value stands under the event's path.
    let events = || (machine.events.iter()).filter(|declared| path_matches(declared, event));
    for (name, value) in recorded {
        let is_it = |input: &&StateFieldSpec| {
            input.name == *name || events().any(|event| input.name == format!("{event}.{name}"))
        };
        let Some(spec) = machine.inputs.iter().find(is_it) else {
            gaps.push(not_decided(format!(
                "no guard and no update the model reads takes `{name}` of `{event}`"
            )));
            continue;
        };
        match read_as(spec, value) {
            Some(read) => {
                known.insert(spec.name.clone(), read.clone());
            }
            None => wrong.push((
                is_not(&spec.name, value, spec.domain.clone()),
                format!("takes in `{name}` = `{value}`, which is none of its values"),
            )),
        }
    }
    (known, wrong, gaps)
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

/// The fields as a guard of `machine` reads them at a step: those before it, and each no step
/// writes as it is after it, since the world may set it between two steps.
fn read_at<'t>(
    machine: &LoweredMachine,
    Around { before, after, .. }: Around<'t>,
) -> BTreeMap<&'t str, &'t str> {
    let written =
        |name: &String| (machine.transitions.iter()).any(|tr| tr.field_updates.contains_key(name));
    (before.iter())
        .chain(after.iter().filter(|(name, _)| !written(name)))
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// What the values recorded around a step from `state` on `event` leave unchecked of `machine`
/// staying there, which it does where no case takes the step; none where they make the guard of a
/// case true.
pub(crate) fn may_stay(
    machine: &LoweredMachine,
    (state, event): (&str, &str),
    around: Around<'_>,
) -> Option<Vec<Gap>> {
    let landing = (machine.transitions.iter()).map(|t| (&t.from, &t.event, &t.guard_expr, t.binds));
    let ending = (machine.exits.iter()).map(|c| (&c.from, &c.event, &c.guard_expr, c.binds));
    let (mut fails, mut gaps) = (Vec::new(), Vec::new());
    for (from, on, guard, binds) in landing.chain(ending) {
        if from != state || !path_matches(on, event) {
            continue;
        }
        match guard {
            Some(guard) if binds => fails.push(StateExpr::Not(Box::new(guard.clone()))),
            _ => gaps.push(partly_read()),
        }
    }
    let (env, no_case) = (read_at(machine, around), StateExpr::And(fails));
    let gap = guard_holds(machine, (state, &no_case), &env, around.inputs).ok()?;
    gaps.extend(gap);
    gaps.dedup();
    Some(gaps)
}

fn partly_read() -> Gap {
    not_decided("a guard may hold a condition the model does not read".to_owned())
}

/// Each input of `machine` as a trace that records `inputs` leaves it: one the trace leaves out may
/// have been any of its values.
fn may_be(machine: &LoweredMachine, inputs: &Known) -> Vec<StateFieldSpec> {
    machine.inputs_as(|name| inputs.get(name).map(String::as_str))
}

/// The gap `what` leaves, which reads the inputs `read`, where the trace does not record one.
fn left_out(what: &str, read: &BTreeSet<String>, inputs: &Known) -> Option<Gap> {
    let left = read.iter().find(|name| !inputs.contains_key(*name))?;
    let why = format!("{what} is not checked: the trace leaves out `{left}`");
    Some(not_recorded(left, why))
}

/// Whether `guard`, of a step from `state`, may hold where the fields hold `env` and the step took
/// `inputs`: what of it is not checked, or why it is false.
fn guard_holds(
    machine: &LoweredMachine,
    (state, guard): (&str, &StateExpr),
    env: &BTreeMap<&str, &str>,
    inputs: &Known,
) -> Result<Option<Gap>, (TraceMismatchKind, String)> {
    let (mut read, mut taken_in) = (BTreeSet::new(), BTreeSet::new());
    guard.referenced_fields(&mut read);
    guard.referenced_inputs(&mut taken_in);
    if let Some(gap) = unread(machine, env, "a guard", &read) {
        return Ok(Some(gap));
    }
    if guard.may_hold(state, env, &may_be(machine, inputs)) {
        return Ok(left_out("a guard", &taken_in, inputs));
    }
    let fields = (read.into_iter()).map(|name| (name.clone(), env[name.as_str()].to_owned()));
    let took = (inputs.iter())
        .filter(|(name, _)| taken_in.contains(*name))
        .map(|(name, value)| (name.clone(), value.clone()));
    let held: BTreeMap<String, String> = fields.chain(took).collect();
    let each: Vec<String> = (held.iter())
        .map(|(name, value)| format!("`{name}` = `{value}`"))
        .collect();
    let why = format!("whose guard is false of {}", each.join(", "));
    Err((TraceMismatchKind::FalseGuard { held }, why))
}

/// What is recorded around a step says of `tr`, a transition of `machine`.
pub(crate) fn taken(machine: &LoweredMachine, tr: &MachineTransition, around: Around<'_>) -> Taken {
    let Around {
        before,
        after,
        inputs,
    } = around;
    let mut gaps = Vec::new();
    let written =
        |name: &String| (machine.transitions.iter()).any(|tr| tr.field_updates.contains_key(name));
    let env = read_at(machine, around);

    if let Some(guard) = &tr.guard_expr {
        match guard_holds(machine, (&tr.from, guard), &env, inputs) {
            Ok(gap) => gaps.extend(gap),
            Err((kind, why)) => return Taken::Refused(kind, why),
        }
    }
    if tr.guarded && !tr.binds {
        gaps.push(partly_read());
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
            let allowed = next.values(spec, &tr.from, &env, &may_be(machine, inputs));
            if allowed.len() > 1 {
                let mut taken_in = BTreeSet::new();
                next.referenced_inputs(&mut taken_in);
                gaps.extend(left_out(&format!("`{name}`"), &taken_in, inputs));
            }
            allowed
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
