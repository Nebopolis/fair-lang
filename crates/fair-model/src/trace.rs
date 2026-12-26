use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fair_form::{Fault, Format, Json, Print, Printer, Raw};
use fair_os::{Disk, WholeFile as _};
use serde::{Deserialize, Serialize};

use fair_lang::{
    Judge, MachineSpec, MachineTransition, StepFit, StepGap, StepRecord, Written, WrongValue,
    goes_by,
};

/// Exact-match version for the `# fair-trace <version>` JSONL trace header.
pub const TRACE_VERSION: u32 = 1;

struct PlainText(String);

impl Format for PlainText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PlainText, Fault> {
        Ok(PlainText(raw.text()?.to_owned()))
    }
}

impl Print for PlainText {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        use std::io::Write as _;
        to.write_all(self.0.as_bytes())
    }
}

/// Typed field value carried in a runtime trace snapshot (no dynamic JSON values).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TraceFieldValue {
    /// Boolean field value.
    Bool(bool),
    /// Signed integer field value.
    Int(i64),
    /// Textual field value (enum variant, path, string, or formatted timestamp).
    Text(String),
    /// Absent / optional `none` field value.
    Null,
}

impl std::fmt::Display for TraceFieldValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Text(value) => f.write_str(value),
            Self::Null => f.write_str("none"),
        }
    }
}

impl TraceFieldValue {
    fn written(&self) -> Written<'_> {
        match self {
            Self::Bool(value) => Written::Truth(*value),
            Self::Int(value) => Written::Number(*value),
            Self::Text(value) => Written::Word(value.into()),
            Self::Null => Written::Absent,
        }
    }
}

impl From<&Written<'_>> for TraceFieldValue {
    fn from(written: &Written<'_>) -> Self {
        match written {
            Written::Truth(value) => Self::Bool(*value),
            Written::Number(value) => Self::Int(*value),
            Written::Word(value) => Self::Text(value.to_string()),
            Written::Absent => Self::Null,
        }
    }
}

/// One execution trace step emitted in language-agnostic JSONL format by a test suite.
///
/// Minimal JSONL line shape:
/// `{"machine":"launch.launcher.launch_route","state":"idle","event":"route","next":"asking"}`
///
/// Optional extended fields enable instance continuity checking (`instance`),
/// state-record field validation (`fields`), guard checking against what the event brought
/// (`inputs`), unmodeled-action checking (`actions`), and step duration recording (`span_ms`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceEvent {
    /// Machine path, or the last name of it where no other machine has that.
    pub machine: String,
    /// Optional instance identifier; when present, consecutive steps for `(machine, instance)`
    /// must chain (`prev.next == curr.state`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// State observed before the event.
    pub state: String,
    /// Event or op name applied (use `"INIT"` to assert an initial state without a transition).
    pub event: String,
    /// State observed after the event.
    pub next: String,
    /// Optional state-record fields as observed after the event. Each has to hold a value the
    /// step's effects allow, and one no effect of the step writes has to keep its value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, TraceFieldValue>,
    /// Optional values the step took in, which its guard has to hold of: each that its event
    /// brought, by the name the event gives it, and each fn the design leaves to the world, by its
    /// path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, TraceFieldValue>,
    /// Optional observed external calls/actions emitted during this step, checked against
    /// the matched transition's declared `calls`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// Optional observed step duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_ms: Option<u64>,
}

impl TraceEvent {
    /// Constructs a trace step with an optional instance id and no extra fields or actions.
    #[must_use]
    pub fn step(
        machine: impl Into<String>,
        instance: Option<&str>,
        state: impl Into<String>,
        event: impl Into<String>,
        next: impl Into<String>,
    ) -> Self {
        Self {
            machine: machine.into(),
            instance: instance.map(str::to_owned),
            state: state.into(),
            event: event.into(),
            next: next.into(),
            fields: BTreeMap::new(),
            inputs: BTreeMap::new(),
            actions: Vec::new(),
            span_ms: None,
        }
    }

    /// Attaches observed external actions/calls to this trace step.
    #[must_use]
    pub fn with_actions(mut self, actions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.actions.extend(actions.into_iter().map(Into::into));
        self
    }

    /// Attaches one observed state-record field snapshot value to this trace step.
    #[must_use]
    pub fn with_field(mut self, name: impl Into<String>, value: TraceFieldValue) -> Self {
        self.fields.insert(name.into(), value);
        self
    }

    /// Attaches one value the step took in to this trace step.
    #[must_use]
    pub fn with_input(mut self, name: impl Into<String>, value: TraceFieldValue) -> Self {
        self.inputs.insert(name.into(), value);
        self
    }
}

/// Formats `events` as a `# fair-trace 1` JSONL document using `fair_form::Json`.
///
/// # Errors
/// Returns an error if serializing any trace event fails or produces invalid UTF-8.
pub fn format_jsonl_trace(events: &[TraceEvent]) -> Result<String, String> {
    let mut bytes = format!("# fair-trace {TRACE_VERSION}\n").into_bytes();
    for event in events {
        Json(event)
            .write_line(&mut bytes)
            .map_err(|err| format!("failed to format trace event: {err}"))?;
    }
    PlainText::read_bytes(&bytes)
        .map(|plain| plain.0)
        .map_err(|err| format!("trace output was not UTF-8: {err}"))
}

/// Formats `events` as `# fair-trace 1` JSONL and writes them atomically to `path`.
///
/// # Errors
/// Returns an error if formatting or writing `path` fails.
pub fn write_jsonl_trace_file(path: &Path, events: &[TraceEvent]) -> Result<(), String> {
    let text = format_jsonl_trace(events)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        Disk::make_dir(parent)
            .map_err(|err| format!("failed to create directory `{}`: {err}", parent.display()))?;
    }
    path.write_whole(&PlainText(text))
        .map_err(|err| format!("failed to write trace `{}`: {err}", path.display()))
}

/// Category of a trace conformance mismatch, with what departs from the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceMismatchKind {
    /// The `# fair-trace <version>` header does not match [`TRACE_VERSION`].
    VersionMismatch,
    /// The JSONL line failed to parse.
    MalformedJson,
    /// The trace named no one machine of the design that a step can be held against: none,
    /// several that end in the name, or one that rests on an error of its design.
    UnknownMachine,
    /// The initial state observed is not among the machine's declared `initial` states.
    InvalidInitial,
    /// Consecutive steps for the same `(machine, instance)` did not chain (`prev.next != curr.state`).
    StateDiscontinuity {
        /// The state the instance's last step left it in.
        left: String,
    },
    /// The machine neither has the observed `(state, event, next)` transition nor stays on it.
    IllegalTransition,
    /// The trace reported a field key not declared on the machine's state record.
    UnknownField {
        /// The field, as the trace names it.
        field: String,
    },
    /// A recorded field holds a value that the step taken does not give it, or a recorded input one
    /// it never has.
    WrongField {
        /// The field, or the input by its path.
        field: String,
        /// The value the trace records.
        recorded: String,
        /// The values the design allows it there: each where its type names its values, and else
        /// one.
        allowed: Vec<String>,
    },
    /// The guard of the step taken is false of the fields recorded before it and the inputs it took.
    FalseGuard {
        /// The value of each field the guard reads, and of each recorded input by its path.
        held: BTreeMap<String, String>,
    },
    /// The trace observed an external action/call not declared on the matched transition.
    UnmodeledAction {
        /// The action, as the trace names it.
        action: String,
    },
}

/// One trace conformance failure reported at its 1-based line number in the JSONL file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceMismatch {
    /// 1-based line number in the JSONL trace input.
    pub line: usize,
    /// Mismatch kind.
    pub kind: TraceMismatchKind,
    /// The step as recorded, with its machine's `.fair` path; none where the line is no step of a
    /// machine.
    pub step: Option<TraceEvent>,
    /// Human-readable explanation.
    pub message: String,
}

/// Whether a fuller trace would close a [`TraceGap`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TraceGapKind {
    /// The trace leaves out a field or an input it can record.
    NotRecorded {
        /// The field, or the input by its path.
        field: String,
    },
    /// The model does not decide it, or a trace has no place for it, so no trace closes it.
    NotDecided,
}

/// Something of a machine's steps that a trace does not show, or that the model does not decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceGap {
    /// Machine `.fair` path.
    pub machine: String,
    /// Whether a fuller trace would close it.
    pub kind: TraceGapKind,
    /// What is not checked, and why.
    pub reason: String,
    /// How many of the trace's steps it is so of.
    pub steps: usize,
}

/// State and transition coverage achieved for one machine by a trace run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineTraceCoverage {
    /// Machine `.fair` path.
    pub machine: String,
    /// Distinct declared states observed in the trace.
    pub states_covered: usize,
    /// Total declared states on the machine.
    pub total_states: usize,
    /// Distinct declared transitions observed in the trace.
    pub transitions_covered: usize,
    /// Total declared transitions on the machine.
    pub total_transitions: usize,
    /// Declared states never observed in the trace.
    pub uncovered_states: Vec<String>,
    /// Declared transitions never observed in the trace.
    pub uncovered_transitions: Vec<MachineTransition>,
}

impl MachineTraceCoverage {
    /// Whether any state or transition of this machine appeared in the trace.
    #[must_use]
    pub fn observed(&self) -> bool {
        self.states_covered > 0 || self.transitions_covered > 0
    }

    /// Whether every declared state and transition of this machine was covered.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.uncovered_states.is_empty() && self.uncovered_transitions.is_empty()
    }
}

/// Full result of verifying a JSONL execution trace against the machines of a design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceReport {
    /// Number of trace event lines processed.
    pub events_checked: usize,
    /// Every conformance mismatch found.
    pub mismatches: Vec<TraceMismatch>,
    /// What no step was checked for, or only some: a trace with a gap is not shown to conform.
    pub gaps: Vec<TraceGap>,
    /// Per-machine state and transition coverage.
    pub coverage: Vec<MachineTraceCoverage>,
}

impl TraceReport {
    /// Whether the trace had zero mismatches and covered every declared state and transition.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.mismatches.is_empty() && self.coverage.iter().all(MachineTraceCoverage::is_complete)
    }

    /// Whether the trace observed `transition` of `machine`.
    fn covers(&self, machine: &MachineSpec, transition: &MachineTransition) -> bool {
        let name = machine.name.to_string();
        (self.coverage.iter())
            .filter(|c| c.machine == name)
            .any(|c| !c.uncovered_transitions.contains(transition))
    }
}

/// The transitions of `machine` that its initial states reach and no report covers; coverage is the union over every report.
#[must_use]
pub fn uncovered_reachable<'a>(
    machine: &'a MachineSpec,
    reports: &[TraceReport],
) -> Vec<&'a MachineTransition> {
    let mut seen: BTreeSet<&str> = machine.initial.iter().map(String::as_str).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for t in &machine.transitions {
            if seen.contains(t.from.as_str()) && seen.insert(t.to.as_str()) {
                grew = true;
            }
        }
    }
    (machine.transitions.iter())
        .filter(|t| seen.contains(t.from.as_str()))
        .filter(|t| !reports.iter().any(|report| report.covers(machine, t)))
        .collect()
}

/// Why a trace file gave no report.
#[derive(Debug)]
pub enum TraceFileFault {
    /// The file could not be read.
    Unreadable {
        /// The trace file.
        path: PathBuf,
        /// Why the read failed.
        error: std::io::Error,
    },
    /// The file is not valid text.
    NotText {
        /// The trace file.
        path: PathBuf,
        /// Why it does not read as text.
        fault: Fault,
    },
    /// The file does not exist.
    Missing {
        /// The trace file.
        path: PathBuf,
    },
}

impl std::fmt::Display for TraceFileFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable { path, error } => {
                write!(f, "failed to read trace `{}`: {error}", path.display())
            }
            Self::NotText { path, fault } => {
                write!(f, "trace `{}` is not valid UTF-8: {fault}", path.display())
            }
            Self::Missing { path } => {
                write!(f, "trace file `{}` does not exist", path.display())
            }
        }
    }
}

impl std::error::Error for TraceFileFault {}

/// Reads a JSONL execution trace file from disk and returns its full [`TraceReport`].
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file_report(
    judge: &Judge<'_>,
    path: &Path,
) -> Result<TraceReport, TraceFileFault> {
    let Some(PlainText(text)) = Disk::read::<PlainText>(path)
        .map_err(|error| TraceFileFault::Unreadable {
            path: path.to_owned(),
            error,
        })?
        .present()
        .map_err(|fault| TraceFileFault::NotText {
            path: path.to_owned(),
            fault,
        })?
    else {
        return Err(TraceFileFault::Missing {
            path: path.to_owned(),
        });
    };
    Ok(verify_jsonl_trace_report(judge, &text))
}

/// Reads a JSONL execution trace file from disk and verifies it against the machines of `judge`.
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file(
    judge: &Judge<'_>,
    path: &Path,
) -> Result<Vec<TraceMismatch>, TraceFileFault> {
    Ok(verify_jsonl_trace_file_report(judge, path)?.mismatches)
}

/// Explicit adapters owe the calls of the step taken. Standalone traces may omit action data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceActions {
    /// Check observed actions when present, without requiring explicit action logs on every step.
    Observed,
    /// Require each taken transition's declared calls to appear in the trace step's actions.
    ExplicitAdapter,
}

fn matching_calls<'a>(
    step: &'a MachineTransition,
    action: &'a str,
) -> impl Iterator<Item = &'a String> {
    step.calls.iter().filter(move |call| goes_by(call, action))
}

impl TraceActions {
    /// A step may be optional, but once taken its calls belong to that alternative.
    fn covers(self, step: &MachineTransition, actions: &[String]) -> bool {
        match self {
            Self::Observed => true,
            Self::ExplicitAdapter => {
                let mut observed = BTreeSet::new();
                for action in actions {
                    if step.calls.contains(action) {
                        observed.insert(action);
                    } else {
                        let mut calls = matching_calls(step, action);
                        let (Some(call), None) = (calls.next(), calls.next()) else {
                            return false;
                        };
                        observed.insert(call);
                    }
                }
                step.calls.iter().all(|call| observed.contains(call))
            }
        }
    }
}

/// One recorded step of a machine, at its line of the trace.
#[derive(Clone, Copy)]
struct Line<'t> {
    line: usize,
    m_idx: usize,
    machine: &'t MachineSpec,
    ev: &'t TraceEvent,
}

impl Line<'_> {
    fn departs(self, kind: TraceMismatchKind, message: &str) -> TraceMismatch {
        let name = &self.machine.name;
        TraceMismatch {
            line: self.line,
            kind,
            step: Some(TraceEvent {
                machine: name.to_string(),
                ..self.ev.clone()
            }),
            message: format!("machine `{name}` {message}"),
        }
    }
}

/// What each field or input of `each` holds, as the design reads it.
fn written(each: &BTreeMap<String, TraceFieldValue>) -> BTreeMap<&str, Written<'_>> {
    each.iter()
        .map(|(name, value)| (name.as_str(), value.written()))
        .collect()
}

/// `each`, as a message lists alternatives.
fn listed(each: &[String]) -> String {
    let each: Vec<String> = each.iter().map(|one| format!("`{one}`")).collect();
    each.join(" or ")
}

/// Mutable tracking state across a JSONL trace verification pass.
struct TraceState<'j, 'd> {
    judge: &'j Judge<'d>,
    actions: TraceActions,
    mismatches: Vec<TraceMismatch>,
    last_state: BTreeMap<(usize, Option<String>), String>,
    /// The fields each instance's last step recorded.
    last_fields: BTreeMap<(usize, Option<String>), BTreeMap<String, TraceFieldValue>>,
    /// How many steps of each machine each gap is of.
    gaps: BTreeMap<(usize, StepGap), usize>,
    covered_states: Vec<BTreeSet<String>>,
    covered_transitions: Vec<BTreeSet<usize>>,
}

impl TraceState<'_, '_> {
    /// Notes each field `step` records that its machine has not, or whose value is none of its
    /// own.
    fn check_fields(&mut self, step: Line<'_>) {
        let Line {
            m_idx, machine, ev, ..
        } = step;
        for (key, value) in &ev.fields {
            if !machine.state_fields.contains(key) {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::UnknownField { field: key.clone() },
                    &format!(
                        "has no declared state field `{key}` (declared: {:?})",
                        machine.state_fields
                    ),
                ));
                continue;
            }
            if machine.phase_field.as_ref() == Some(key) {
                if value.to_string() != ev.next {
                    let kind = TraceMismatchKind::WrongField {
                        field: key.clone(),
                        recorded: value.to_string(),
                        allowed: vec![ev.next.clone()],
                    };
                    let why = format!("records `{key}` = `{value}` in the state `{}`", ev.next);
                    self.mismatches.push(step.departs(kind, &why));
                }
            } else if let Some(wrong) = self.judge.wrong_field(m_idx, key, &value.written()) {
                let why = format!("records `{key}` = `{value}`, which is none of its values");
                self.mismatches.push(step.departs(wrong_field(wrong), &why));
            }
        }
    }

    fn check_event(&mut self, step: Line<'_>) {
        let Line {
            m_idx, machine, ev, ..
        } = step;
        self.check_fields(step);
        let stream_key = (m_idx, ev.instance.clone());
        let prev_state = (self.last_state).insert(stream_key.clone(), ev.next.clone());
        let before = self.last_fields.insert(stream_key, ev.fields.clone());
        // Steps of no named instance, or apart, say nothing of each other's fields.
        let before = before
            .filter(|_| ev.instance.is_some() && prev_state.as_ref() == Some(&ev.state))
            .unwrap_or_default();

        if ev.event == "INIT" {
            if !machine.initial.is_empty() && !machine.initial.contains(&ev.next) {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::InvalidInitial,
                    &format!(
                        "started in `{}`, expected one of {:?}",
                        ev.next, machine.initial
                    ),
                ));
            }
            self.covered_states[m_idx].insert(ev.next.clone());
            return;
        }

        if let Some(prev) = &prev_state {
            if ev.instance.is_some() && prev != &ev.state {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::StateDiscontinuity { left: prev.clone() },
                    &format!(
                        "instance `{}` jumped from `{prev}` to `{}` before `{}`",
                        ev.instance.as_deref().unwrap_or(""),
                        ev.state,
                        ev.event
                    ),
                ));
            }
        } else if !machine.initial.is_empty() && !machine.initial.contains(&ev.state) {
            self.mismatches.push(step.departs(
                TraceMismatchKind::InvalidInitial,
                &format!(
                    "first step left `{}`, which is not an initial state ({:?})",
                    ev.state, machine.initial
                ),
            ));
        }
        self.check_transition(step, &before);
    }

    /// Holds `step` to the design, after a step that left `before` in the fields of its instance.
    fn check_transition(&mut self, step: Line<'_>, before: &BTreeMap<String, TraceFieldValue>) {
        let Line { m_idx, ev, .. } = step;
        let judged = self.judge.judge(
            m_idx,
            &StepRecord {
                state: &ev.state,
                event: &ev.event,
                next: &ev.next,
                before: written(before),
                after: written(&ev.fields),
                inputs: written(&ev.inputs),
            },
        );
        for wrong in &judged.wrong {
            let why = format!(
                "takes in `{}` = `{}`, which is none of its values",
                wrong.name, wrong.recorded
            );
            let kind = wrong_field(wrong.clone());
            self.mismatches.push(step.departs(kind, &why));
        }
        for gap in &judged.gaps {
            *self.gaps.entry((m_idx, gap.clone())).or_default() += 1;
        }
        let goes = format!("`{}` on `{}` → `{}`", ev.state, ev.event, ev.next);
        let (kind, why) = match &judged.fit {
            StepFit::Fits { transitions, stays } => {
                self.covered_states[m_idx].extend([ev.state.clone(), ev.next.clone()]);
                self.check_actions(step, (transitions, *stays), &goes);
                return;
            }
            StepFit::NoStep => (
                TraceMismatchKind::IllegalTransition,
                format!("has no transition {goes}"),
            ),
            StepFit::NotFrom { held } => {
                let each: Vec<String> = (held.iter())
                    .map(|(name, value)| format!("`{name}` = `{value}`"))
                    .collect();
                let why = format!(
                    "takes {goes}, whose guard is false of {}",
                    if each.is_empty() {
                        "every value".to_owned()
                    } else {
                        each.join(", ")
                    }
                );
                (TraceMismatchKind::FalseGuard { held: held.clone() }, why)
            }
            StepFit::NotLeft(wrong) => {
                let allowed = if wrong.allowed.is_empty() {
                    "which it never leaves there".to_owned()
                } else {
                    format!("where it leaves {}", listed(&wrong.allowed))
                };
                let why = format!(
                    "takes {goes}, after which `{}` is `{}`, {allowed}",
                    wrong.name, wrong.recorded
                );
                (wrong_field(wrong.clone()), why)
            }
        };
        self.mismatches.push(step.departs(kind, &why));
    }

    /// Covers each of `transitions`, those `step` may be, whose calls it records, with a mismatch
    /// for each action that is no call of one, and where it records the calls of none.
    fn check_actions(
        &mut self,
        step: Line<'_>,
        (transitions, stays): (&BTreeSet<usize>, bool),
        goes: &str,
    ) {
        let Line {
            m_idx, machine, ev, ..
        } = step;
        // A machine that stays owes no call.
        let mut covered = stays && ev.actions.is_empty();
        for &index in transitions {
            if self
                .actions
                .covers(&machine.transitions[index], &ev.actions)
            {
                self.covered_transitions[m_idx].insert(index);
                covered = true;
            }
        }
        let is_call = |action: &str| {
            let mut each = transitions.iter().map(|&index| &machine.transitions[index]);
            each.any(|one| matching_calls(one, action).next().is_some())
        };
        let mut unmodeled = false;
        for action in ev.actions.iter().filter(|action| !is_call(action)) {
            unmodeled = true;
            let action = action.clone();
            let why = format!("transition {goes} observed unmodeled action `{action}`");
            let kind = TraceMismatchKind::UnmodeledAction { action };
            self.mismatches.push(step.departs(kind, &why));
        }
        if !covered && !unmodeled {
            let alternatives = (transitions.iter())
                .map(|&index| machine.transitions[index].calls.join(", "))
                .collect::<Vec<_>>()
                .join(" or ");
            self.mismatches.push(step.departs(
                TraceMismatchKind::IllegalTransition,
                &format!(
                    "transition {goes} observed actions {:?}, expected {alternatives}",
                    ev.actions
                ),
            ));
        }
    }

    fn build_coverage(&self) -> Vec<MachineTraceCoverage> {
        (self.judge.machines().zip(&self.covered_states))
            .zip(&self.covered_transitions)
            .map(|((machine, states), transitions)| MachineTraceCoverage {
                machine: machine.name.to_string(),
                states_covered: machine
                    .states
                    .iter()
                    .filter(|s| states.contains(*s))
                    .count(),
                total_states: machine.states.len(),
                transitions_covered: transitions.len(),
                total_transitions: machine.transitions.len(),
                uncovered_states: (machine.states.iter())
                    .filter(|s| !states.contains(*s))
                    .cloned()
                    .collect(),
                uncovered_transitions: (machine.transitions.iter().enumerate())
                    .filter(|(index, _)| !transitions.contains(index))
                    .map(|(_, transition)| transition.clone())
                    .collect(),
            })
            .collect()
    }
}

fn wrong_field(wrong: WrongValue) -> TraceMismatchKind {
    TraceMismatchKind::WrongField {
        field: wrong.name,
        recorded: wrong.recorded,
        allowed: wrong.allowed,
    }
}

/// Verifies a language-agnostic JSONL trace against the machines of `judge` and computes coverage.
#[must_use]
pub fn verify_jsonl_trace_report(judge: &Judge<'_>, jsonl: &str) -> TraceReport {
    trace_report(judge, jsonl, TraceActions::Observed)
}

/// The place of the one of `machines` that goes by `name`, or why no step can be held against one.
fn one_known(machines: &[&MachineSpec], name: &str) -> Result<usize, String> {
    let of = |is_it: &dyn Fn(&str) -> bool| -> Vec<usize> {
        let paths = machines.iter().map(|one| one.name.to_string()).enumerate();
        paths
            .filter(|(_, path)| is_it(path))
            .map(|(nth, _)| nth)
            .collect()
    };
    let mut named = of(&|path| path == name);
    if named.is_empty() {
        named = of(&|path| goes_by(path, name));
    }
    let &[m_idx] = named.as_slice() else {
        let each: Vec<String> = (named.iter())
            .map(|nth| machines[*nth].name.to_string())
            .collect();
        return Err(if each.is_empty() {
            format!("unknown machine `{name}`")
        } else {
            format!("`{name}` may be each of {}", each.join(", "))
        });
    };
    let errors: Vec<String> = machines[m_idx].errors().collect();
    if errors.is_empty() {
        Ok(m_idx)
    } else {
        Err(format!(
            "nothing is known of machine `{name}`: it rests on an error: {}",
            errors.join("; ")
        ))
    }
}

/// Verifies a JSONL trace against the machines of `judge` using the requested action-matching
/// policy.
#[must_use]
pub fn trace_report(judge: &Judge<'_>, jsonl: &str, actions: TraceActions) -> TraceReport {
    let machines: Vec<&MachineSpec> = judge.machines().collect();
    let mut known: BTreeMap<String, Result<usize, String>> = BTreeMap::new();
    let mut state = TraceState {
        judge,
        actions,
        mismatches: Vec::new(),
        last_state: BTreeMap::new(),
        last_fields: BTreeMap::new(),
        gaps: BTreeMap::new(),
        covered_states: vec![BTreeSet::new(); machines.len()],
        covered_transitions: vec![BTreeSet::new(); machines.len()],
    };
    let mut events_checked = 0usize;

    for (idx, raw) in jsonl.lines().enumerate() {
        let line = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "# fair-trace" || trimmed.starts_with("# fair-trace ") {
            let ver = trimmed.strip_prefix("# fair-trace").unwrap_or("").trim();
            if ver != TRACE_VERSION.to_string() {
                state.mismatches.push(TraceMismatch {
                    line,
                    kind: TraceMismatchKind::VersionMismatch,
                    step: None,
                    message: format!(
                        "trace header version `{ver}` does not match expected `# fair-trace {TRACE_VERSION}`"
                    ),
                });
                break;
            }
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }

        events_checked += 1;
        let Json(ev) = match Json::<TraceEvent>::read_bytes(trimmed.as_bytes()) {
            Ok(ev) => ev,
            Err(err) => {
                state.mismatches.push(TraceMismatch {
                    line,
                    kind: TraceMismatchKind::MalformedJson,
                    step: None,
                    message: format!("invalid JSONL trace line: {err}"),
                });
                continue;
            }
        };

        let found = (known.entry(ev.machine.clone()))
            .or_insert_with_key(|name| one_known(&machines, name))
            .clone();
        let m_idx = match found {
            Ok(m_idx) => m_idx,
            Err(message) => {
                state.mismatches.push(TraceMismatch {
                    line,
                    kind: TraceMismatchKind::UnknownMachine,
                    step: None,
                    message,
                });
                continue;
            }
        };
        state.check_event(Line {
            line,
            m_idx,
            machine: machines[m_idx],
            ev: &ev,
        });
    }

    let coverage = state.build_coverage();
    let gaps = (state.gaps.into_iter()).map(|((m_idx, gap), steps)| TraceGap {
        machine: machines[m_idx].name.to_string(),
        kind: match gap.left() {
            Some(field) => TraceGapKind::NotRecorded {
                field: field.to_owned(),
            },
            None => TraceGapKind::NotDecided,
        },
        reason: gap.to_string(),
        steps,
    });
    TraceReport {
        events_checked,
        mismatches: state.mismatches,
        gaps: gaps.collect(),
        coverage,
    }
}

/// Traces of one machine that the checker made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoveringTraces {
    /// Each run, of an instance of its own, from its `INIT` step on.
    pub runs: Vec<Vec<TraceEvent>>,
    /// Each transition that no run over small values is found to take.
    pub untaken: Vec<MachineTransition>,
}

/// Runs of the machine at `nth` of those of `judge` that together take each transition a run is
/// found to take, each step with all a trace can record of it. A machine that rests on an error
/// has none.
#[must_use]
pub fn covering_traces(judge: &Judge<'_>, nth: usize) -> CoveringTraces {
    let mut traces = CoveringTraces {
        runs: Vec::new(),
        untaken: Vec::new(),
    };
    let Some(machine) = judge.machines().nth(nth) else {
        return traces;
    };
    if machine.errors().next().is_some() {
        traces.untaken.clone_from(&machine.transitions);
        return traces;
    }
    let values = |each: &BTreeMap<String, Written<'_>>| {
        let each = each.iter();
        each.map(|(name, value)| (name.clone(), value.into()))
            .collect()
    };
    let runs = judge.runs(nth);
    let name = machine.name.to_string();
    for (at, run) in runs.found.iter().enumerate() {
        let instance = format!("witness-{}", at + 1);
        let start = TraceEvent {
            fields: values(&run.fields),
            ..TraceEvent::step(&name, Some(&instance), &run.start, "INIT", &run.start)
        };
        let steps = run.steps.iter().map(|step| {
            let took = &machine.transitions[step.transition];
            TraceEvent {
                fields: values(&step.fields),
                inputs: values(&step.inputs),
                actions: took.calls.clone(),
                ..TraceEvent::step(&name, Some(&instance), &took.from, &took.event, &took.to)
            }
        });
        traces
            .runs
            .push(std::iter::once(start).chain(steps).collect());
    }
    let untaken = runs.untaken.iter();
    traces.untaken = untaken.map(|at| machine.transitions[*at].clone()).collect();
    traces
}

/// Verifies a language-agnostic JSONL trace against the machines of `judge`.
#[must_use]
pub fn verify_jsonl_trace(judge: &Judge<'_>, jsonl: &str) -> Vec<TraceMismatch> {
    verify_jsonl_trace_report(judge, jsonl).mismatches
}
