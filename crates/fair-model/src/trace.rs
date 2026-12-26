use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fair_form::{Fault, Format, Json, Print, Printer, Raw};
use fair_os::{Disk, WholeFile as _};
use serde::{Deserialize, Serialize};

use fair_lang::MachineTransition;

use crate::checker::unread;
use crate::fields::{Around, Gap, Known, Taken, known, may_stay, taken, taken_in};
use crate::lower::LoweredMachine;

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
    /// Machine path or module name (matches `source_name`, its short leaf name, or `module_name`).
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
    /// The trace named no one machine of the lowered design that a step can be held against: none,
    /// several that end in the name, or one that rests on an error of its design.
    UnknownMachine,
    /// The initial state observed is not among the machine's declared `initial` states.
    InvalidInitial,
    /// Consecutive steps for the same `(machine, instance)` did not chain (`prev.next != curr.state`).
    StateDiscontinuity {
        /// The state the instance's last step left it in.
        left: String,
    },
    /// The lowered machine neither permits the observed `(state, event, next)` transition nor stays on it.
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
        /// The values the model allows it there.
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

/// Full result of verifying a JSONL execution trace against lowered machines.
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
    fn covers(&self, machine: &LoweredMachine, transition: &MachineTransition) -> bool {
        (self.coverage.iter())
            .filter(|c| c.machine == machine.source_name)
            .any(|c| !c.uncovered_transitions.contains(transition))
    }
}

/// The transitions of `machine` that its initial states reach and no report covers; coverage is the union over every report.
#[must_use]
pub fn uncovered_reachable<'a>(
    machine: &'a LoweredMachine,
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

/// Matches a trace event or action name against a declared `.fair` path (full path or leaf segment).
pub(crate) fn path_matches(declared: &str, observed: &str) -> bool {
    declared == observed
        || declared
            .rsplit_once('.')
            .is_some_and(|(_, leaf)| leaf == observed)
}

/// Reads a JSONL execution trace file from disk and returns its full [`TraceReport`].
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file_report(
    lowered: &[LoweredMachine],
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
    Ok(verify_jsonl_trace_report(lowered, &text))
}

/// Reads a JSONL execution trace file from disk and verifies it against `lowered`.
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file(
    lowered: &[LoweredMachine],
    path: &Path,
) -> Result<Vec<TraceMismatch>, TraceFileFault> {
    Ok(verify_jsonl_trace_file_report(lowered, path)?.mismatches)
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
    step.calls
        .iter()
        .filter(move |call| path_matches(call, action))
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
struct Recorded<'t> {
    line: usize,
    m_idx: usize,
    machine: &'t LoweredMachine,
    ev: &'t TraceEvent,
}

impl Recorded<'_> {
    fn departs(self, kind: TraceMismatchKind, message: String) -> TraceMismatch {
        TraceMismatch {
            line: self.line,
            kind,
            step: Some(TraceEvent {
                machine: self.machine.source_name.clone(),
                ..self.ev.clone()
            }),
            message,
        }
    }
}

/// Mutable tracking state across a JSONL trace verification pass.
struct TraceState {
    actions: TraceActions,
    mismatches: Vec<TraceMismatch>,
    last_state: BTreeMap<(usize, Option<String>), String>,
    /// The fields each instance's last step recorded.
    last_fields: BTreeMap<(usize, Option<String>), Known>,
    /// How many steps of each machine each gap is of.
    gaps: BTreeMap<(usize, Gap), usize>,
    covered_states: Vec<BTreeSet<String>>,
    covered_transitions: Vec<BTreeSet<usize>>,
}

impl TraceState {
    fn check_event(&mut self, step: Recorded<'_>) {
        let Recorded {
            m_idx, machine, ev, ..
        } = step;
        for key in ev.fields.keys() {
            if !machine.state_fields.iter().any(|f| f == key) {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::UnknownField { field: key.clone() },
                    format!(
                        "machine `{}` has no declared state field `{key}` (declared: {:?})",
                        machine.source_name, machine.state_fields
                    ),
                ));
            }
        }

        let stream_key = (m_idx, ev.instance.clone());
        let prev_state = self.last_state.get(&stream_key).cloned();
        let (after, wrong) = known(machine, &ev.next, &ev.fields);
        for (kind, why) in wrong {
            let message = format!("machine `{}` {why}", machine.source_name);
            self.mismatches.push(step.departs(kind, message));
        }
        let before = self.last_fields.insert(stream_key.clone(), after.clone());
        // Steps of no named instance, or apart, say nothing of each other's fields.
        let before = before
            .filter(|_| ev.instance.is_some() && prev_state.as_ref() == Some(&ev.state))
            .unwrap_or_default();

        if ev.event == "INIT" {
            if !machine.initial.is_empty() && !machine.initial.iter().any(|s| s == &ev.next) {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::InvalidInitial,
                    format!(
                        "machine `{}` started in `{}`, expected one of {:?}",
                        machine.source_name, ev.next, machine.initial
                    ),
                ));
            }
            self.covered_states[m_idx].insert(ev.next.clone());
            self.last_state.insert(stream_key, ev.next.clone());
            return;
        }

        if let Some(prev) = &prev_state {
            if ev.instance.is_some() && prev != &ev.state {
                self.mismatches.push(step.departs(
                    TraceMismatchKind::StateDiscontinuity { left: prev.clone() },
                    format!(
                        "machine `{}` instance `{}` jumped from `{prev}` to `{}` before `{}`",
                        machine.source_name,
                        ev.instance.as_deref().unwrap_or(""),
                        ev.state,
                        ev.event
                    ),
                ));
            }
        } else if !machine.initial.is_empty() && !machine.initial.iter().any(|s| s == &ev.state) {
            self.mismatches.push(step.departs(
                TraceMismatchKind::InvalidInitial,
                format!(
                    "machine `{}` first step left `{}`, which is not an initial state ({:?})",
                    machine.source_name, ev.state, machine.initial
                ),
            ));
        }

        let (inputs, wrong, unread) = taken_in(machine, &ev.event, &ev.inputs);
        for (kind, why) in wrong {
            let message = format!("machine `{}` {why}", machine.source_name);
            self.mismatches.push(step.departs(kind, message));
        }
        for gap in unread {
            *self.gaps.entry((m_idx, gap)).or_default() += 1;
        }
        let around = Around {
            before: &before,
            after: &after,
            inputs: &inputs,
        };
        self.check_transition(step, around);
        self.last_state.insert(stream_key, ev.next.clone());
    }

    /// The transitions of `named` that the values recorded around `step` allow, noting what they
    /// leave unchecked: none, with a mismatch unless the machine `stays`, where they allow no
    /// transition.
    fn allowed(
        &mut self,
        step: Recorded<'_>,
        (named, stays, around): (Vec<usize>, bool, Around<'_>),
    ) -> Vec<usize> {
        let Recorded {
            m_idx, machine, ev, ..
        } = step;
        let mut allowed = Vec::new();
        let mut unchecked: Option<Vec<Gap>> = None;
        let mut refused: Option<(TraceMismatchKind, String)> = None;
        for index in named {
            match taken(machine, &machine.transitions[index], around) {
                Taken::Allowed(gaps) => {
                    allowed.push(index);
                    if unchecked.as_ref().is_none_or(|had| gaps.len() < had.len()) {
                        unchecked = Some(gaps);
                    }
                }
                Taken::Refused(kind, why) => {
                    refused.get_or_insert((kind, why));
                }
            }
        }
        for gap in unchecked.into_iter().flatten() {
            *self.gaps.entry((m_idx, gap)).or_default() += 1;
        }
        if allowed.is_empty()
            && !stays
            && let Some((kind, why)) = refused
        {
            self.mismatches.push(step.departs(
                kind,
                format!(
                    "machine `{}` takes `{}` on `{}` → `{}`, {why}",
                    machine.source_name, ev.state, ev.event, ev.next
                ),
            ));
        }
        allowed
    }

    fn check_transition(&mut self, step: Recorded<'_>, around: Around<'_>) {
        let Recorded {
            m_idx, machine, ev, ..
        } = step;
        let matching: Vec<usize> = machine
            .transitions
            .iter()
            .enumerate()
            .filter(|(_, tr)| {
                tr.from == ev.state && tr.to == ev.next && path_matches(&tr.event, &ev.event)
            })
            .map(|(i, _)| i)
            .collect();

        // A machine that stays leaves each field as it was, where no case has to take the step.
        let Around { before, after, .. } = around;
        let stay = (ev.state == ev.next
            && (machine.stays.iter())
                .any(|pair| pair.state == ev.state && path_matches(&pair.event, &ev.event))
            && (before.iter()).all(|(name, had)| after.get(name).is_none_or(|now| now == had)))
        .then(|| may_stay(machine, (&ev.state, &ev.event), around))
        .flatten();
        let stays = stay.is_some();

        if matching.is_empty() && !stays {
            self.mismatches.push(step.departs(
                TraceMismatchKind::IllegalTransition,
                format!(
                    "machine `{}` has no transition `{}` on `{}` → `{}`",
                    machine.source_name, ev.state, ev.event, ev.next
                ),
            ));
            return;
        }
        let matching = self.allowed(step, (matching, stays, around));
        if matching.is_empty() {
            for gap in stay.into_iter().flatten() {
                *self.gaps.entry((m_idx, gap)).or_default() += 1;
            }
        }
        if !matching.is_empty() || stays {
            self.covered_states[m_idx].insert(ev.state.clone());
            self.covered_states[m_idx].insert(ev.next.clone());
            // A machine that stays owes no call.
            let mut covered = stays && ev.actions.is_empty();
            for &index in &matching {
                if self
                    .actions
                    .covers(&machine.transitions[index], &ev.actions)
                {
                    self.covered_transitions[m_idx].insert(index);
                    covered = true;
                }
            }
            let mut unmodeled = false;
            for action in &ev.actions {
                if !matching.iter().any(|&index| {
                    matching_calls(&machine.transitions[index], action)
                        .next()
                        .is_some()
                }) {
                    unmodeled = true;
                    self.mismatches.push(step.departs(
                        TraceMismatchKind::UnmodeledAction {
                            action: action.clone(),
                        },
                        format!(
                            "machine `{}` transition `{}` on `{}` → `{}` observed unmodeled action `{action}`",
                            machine.source_name, ev.state, ev.event, ev.next
                        ),
                    ));
                }
            }

            if !covered && !unmodeled {
                let alternatives = matching
                    .iter()
                    .map(|&i| machine.transitions[i].calls.join(", "))
                    .collect::<Vec<_>>()
                    .join(" or ");
                self.mismatches.push(step.departs(
                    TraceMismatchKind::IllegalTransition,
                    format!(
                        "machine `{}` transition `{}` on `{}` → `{}` observed actions {:?}, expected {alternatives}",
                        machine.source_name, ev.state, ev.event, ev.next, ev.actions
                    ),
                ));
            }
        }
    }

    fn build_coverage(&self, lowered: &[LoweredMachine]) -> Vec<MachineTraceCoverage> {
        lowered
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let uncovered_states = m
                    .states
                    .iter()
                    .filter(|s| !self.covered_states[i].contains(s.as_str()))
                    .cloned()
                    .collect();
                let uncovered_transitions = m
                    .transitions
                    .iter()
                    .enumerate()
                    .filter(|(ti, _)| !self.covered_transitions[i].contains(ti))
                    .map(|(_, tr)| tr.clone())
                    .collect();
                MachineTraceCoverage {
                    machine: m.source_name.clone(),
                    states_covered: m
                        .states
                        .iter()
                        .filter(|s| self.covered_states[i].contains(s.as_str()))
                        .count(),
                    total_states: m.states.len(),
                    transitions_covered: self.covered_transitions[i].len(),
                    total_transitions: m.transitions.len(),
                    uncovered_states,
                    uncovered_transitions,
                }
            })
            .collect()
    }
}

/// Verifies a language-agnostic JSONL trace against `lowered` and computes coverage.
#[must_use]
pub fn verify_jsonl_trace_report(lowered: &[LoweredMachine], jsonl: &str) -> TraceReport {
    trace_report(lowered, jsonl, TraceActions::Observed)
}

/// The one machine at `named`, those of `lowered` that go by `name`, or why no step can be held
/// against one.
fn one_known(lowered: &[LoweredMachine], named: &[usize], name: &str) -> Result<usize, String> {
    let &[m_idx] = named else {
        let each: Vec<&str> = (named.iter())
            .map(|idx| lowered[*idx].source_name.as_str())
            .collect();
        return Err(if each.is_empty() {
            format!("unknown machine `{name}`")
        } else {
            format!("`{name}` may be each of {}", each.join(", "))
        });
    };
    match unread(&lowered[m_idx]) {
        Some(why) => Err(format!("nothing is known of machine `{name}`: {why}")),
        None => Ok(m_idx),
    }
}

/// Verifies a JSONL trace against `lowered` using the requested action-matching policy.
#[must_use]
pub fn trace_report(lowered: &[LoweredMachine], jsonl: &str, actions: TraceActions) -> TraceReport {
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_leaf: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, m) in lowered.iter().enumerate() {
        by_name.insert(m.module_name.as_str(), idx);
        if let Some((_, leaf)) = m.source_name.rsplit_once('.') {
            by_leaf.entry(leaf).or_default().push(idx);
        }
    }
    for (idx, m) in lowered.iter().enumerate() {
        by_name.insert(m.source_name.as_str(), idx);
    }

    let mut state = TraceState {
        actions,
        mismatches: Vec::new(),
        last_state: BTreeMap::new(),
        last_fields: BTreeMap::new(),
        gaps: BTreeMap::new(),
        covered_states: vec![BTreeSet::new(); lowered.len()],
        covered_transitions: vec![BTreeSet::new(); lowered.len()],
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

        let named = (by_name.get(ev.machine.as_str()).map(std::slice::from_ref))
            .or_else(|| by_leaf.get(ev.machine.as_str()).map(Vec::as_slice))
            .unwrap_or_default();
        let m_idx = match one_known(lowered, named, &ev.machine) {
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
        state.check_event(Recorded {
            line,
            m_idx,
            machine: &lowered[m_idx],
            ev: &ev,
        });
    }

    let coverage = state.build_coverage(lowered);
    let gaps = (state.gaps.into_iter()).map(|((m_idx, (kind, reason)), steps)| TraceGap {
        machine: lowered[m_idx].source_name.clone(),
        kind,
        reason,
        steps,
    });
    TraceReport {
        events_checked,
        mismatches: state.mismatches,
        gaps: gaps.collect(),
        coverage,
    }
}

/// Verifies a language-agnostic JSONL trace against `lowered` machine specifications.
#[must_use]
pub fn verify_jsonl_trace(lowered: &[LoweredMachine], jsonl: &str) -> Vec<TraceMismatch> {
    verify_jsonl_trace_report(lowered, jsonl).mismatches
}

#[cfg(test)]
mod tests {
    use super::TraceGapKind::{NotDecided, NotRecorded};
    use super::*;
    use crate::checker::{
        BuiltinChecker, CheckOutcome, ModelChecker as _, ProductOutcome, check_product,
    };
    use crate::lower::lower_machine;
    use fair_base::NodePath;
    use fair_lang::{MachineSpec, MachineTransition};

    /// The machines of a design of one file, `m/m.fair`, that says `src`.
    fn lowered(src: &str) -> Vec<LoweredMachine> {
        let kinds =
            fair_lang::Kinds::new(Vec::new()).unwrap_or_else(|e| panic!("kinds failed: {e:?}"));
        let decls = fair_lang::Declarations::new(kinds, Vec::new())
            .unwrap_or_else(|e| panic!("decls failed: {e:?}"));
        let std = fair_lang::Std::load(&decls).unwrap_or_else(|e| panic!("std load failed: {e:?}"));
        let path: fair_base::DesignPath = "m/m.fair".parse().unwrap_or_else(|_| unreachable!());
        let text = fair_lang::DesignText::read_bytes(src.as_bytes())
            .unwrap_or_else(|e| panic!("text failed: {e:?}"));
        let files: fair_lang::DesignFiles = [(fair_base::DesignFile::fair(path), text)]
            .into_iter()
            .collect();
        crate::lower::lower_design(&fair_lang::Design::load(&std, files))
    }

    fn sample_machine() -> MachineSpec {
        MachineSpec {
            name: "door.life"
                .parse::<NodePath>()
                .unwrap_or_else(|_| unreachable!()),
            component: None,
            refines: None,
            state_fields: vec!["state".into(), "bolt".into()],
            phase_field: Some("state".into()),
            finite_fields: Vec::new(),
            inputs: Vec::new(),
            within: Vec::new(),
            within_whole: true,
            states: vec!["closed".into(), "open".into(), "locked".into()],
            initial: vec!["closed".into()],
            terminal: vec!["locked".into()],
            events: vec!["ev.unlock".into(), "ev.close".into(), "ev.lock".into()],
            transitions: vec![
                MachineTransition {
                    from: "closed".into(),
                    event: "ev.unlock".into(),
                    to: "open".into(),
                    guarded: false,
                    calls: vec!["hw.Actuator.Release".into()],
                    guard_expr: None,
                    binds: true,
                    field_updates: BTreeMap::new(),
                    reads: Vec::new(),
                    lost_updates: Vec::new(),
                    guard_whole: true,
                },
                MachineTransition {
                    from: "open".into(),
                    event: "ev.close".into(),
                    to: "closed".into(),
                    guarded: false,
                    calls: Vec::new(),
                    guard_expr: None,
                    binds: true,
                    field_updates: BTreeMap::new(),
                    reads: Vec::new(),
                    lost_updates: Vec::new(),
                    guard_whole: true,
                },
                MachineTransition {
                    from: "closed".into(),
                    event: "ev.lock".into(),
                    to: "locked".into(),
                    guarded: false,
                    calls: vec!["hw.Actuator.Engage".into()],
                    guard_expr: None,
                    binds: true,
                    field_updates: BTreeMap::new(),
                    reads: Vec::new(),
                    lost_updates: Vec::new(),
                    guard_whole: true,
                },
            ],
            rules: Vec::new(),
            invariants: Vec::new(),
            refusals: Vec::new(),
            exits: Vec::new(),
            pairs: Vec::new(),
            losses: Vec::new(),
            unstated: Vec::new(),
        }
    }

    #[test]
    fn a_machine_whose_field_combinations_pass_the_bound_is_checked_and_says_it_was_cut() {
        let mut spec = sample_machine();
        spec.finite_fields = (0..5)
            .map(|i| fair_lang::StateFieldSpec {
                name: format!("f{i}"),
                values: fair_lang::FieldValues::Named,
                domain: (0..7).map(|v| v.to_string()).collect(),
                default: None,
                var: None,
            })
            .collect();
        let outcome = BuiltinChecker.check(&lower_machine(&spec));
        assert!(matches!(outcome, CheckOutcome::Passed { cut: Some(_), .. }));
    }

    #[test]
    fn an_input_named_as_a_field_is_its_own_variable_chosen_at_each_step() {
        let bool_spec = |name: &str| fair_lang::StateFieldSpec {
            name: name.to_owned(),
            values: fair_lang::FieldValues::Bool,
            domain: vec!["false".to_owned(), "true".to_owned()],
            default: Some("false".to_owned()),
            var: None,
        };
        let mut spec = sample_machine();
        spec.finite_fields = vec![bool_spec("bolt")];
        spec.inputs = vec![fair_lang::StateFieldSpec {
            default: None,
            ..bool_spec("bolt")
        }];
        spec.transitions[0].guard_expr = Some(fair_lang::StateExpr::InputIs {
            input: "bolt".to_owned(),
            value: "true".to_owned(),
        });
        let lowered = lower_machine(&spec);
        assert!(
            lowered
                .tla
                .contains("VARIABLES state, last_event, f_bolt\n")
                && lowered
                    .tla
                    .contains("/\\ \\E in_bolt \\in BOOLEAN : in_bolt = TRUE"),
            "{}",
            lowered.tla
        );
        assert!(
            matches!(BuiltinChecker.check(&lowered), CheckOutcome::Passed { .. }),
            "the step is taken at the input's value where it holds"
        );
    }

    #[test]
    fn lowers_checks_and_verifies_jsonl_traces_with_coverage_and_actions() {
        let lowered = lower_machine(&sample_machine());
        assert!(lowered.tla.contains("---- MODULE door_life ----"));
        assert!(lowered.tla.contains("Step_closed_ev_unlock_open =="));
        assert!(lowered.cfg.contains("SPECIFICATION Spec"));

        let outcome = BuiltinChecker.check(&lowered);
        assert_eq!(
            outcome,
            CheckOutcome::Passed {
                distinct_states: 3,
                transitions_explored: 3,
                diameter: 1,
                unreachable_states: Vec::new(),
                trap_cycles: Vec::new(),
                cut: None,
            }
        );

        let good_trace = concat!(
            "# fair-trace 1\n",
            r#"{"machine":"door.life","instance":"d1","state":"closed","event":"unlock","next":"open","fields":{"bolt":false},"actions":["Release"]}"#,
            "\n",
            r#"{"machine":"door.life","instance":"d1","state":"open","event":"close","next":"closed"}"#,
            "\n",
            r#"{"machine":"door.life","instance":"d1","state":"closed","event":"lock","next":"locked","actions":["hw.Actuator.Engage"]}"#,
            "\n",
        );
        let report = verify_jsonl_trace_report(std::slice::from_ref(&lowered), good_trace);
        assert_eq!(report.mismatches, Vec::new());
        assert_eq!(report.events_checked, 3);
        assert_eq!(report.coverage[0].states_covered, 3);
        assert_eq!(report.coverage[0].transitions_covered, 3);
        assert_eq!(report.coverage[0].uncovered_transitions, Vec::new());

        // Catch unmodeled action, unknown field, and state discontinuity.
        let bad_trace = concat!(
            r#"{"machine":"door.life","instance":"d2","state":"closed","event":"unlock","next":"open","fields":{"bogus":1},"actions":["SecretWrite"]}"#,
            "\n",
            r#"{"machine":"door.life","instance":"d2","state":"closed","event":"lock","next":"locked"}"#,
            "\n",
        );
        let errs = verify_jsonl_trace(&[lowered], bad_trace);
        let field = "bogus".to_owned();
        let action = "SecretWrite".to_owned();
        let left = "open".to_owned();
        for kind in [
            TraceMismatchKind::UnknownField { field },
            TraceMismatchKind::UnmodeledAction { action },
            TraceMismatchKind::StateDiscontinuity { left },
        ] {
            assert!(errs.iter().any(|e| e.kind == kind), "{kind:?}: {errs:?}");
        }
    }

    #[test]
    fn a_mismatch_gives_its_step_by_the_path_of_its_machine() {
        let lowered = [lower_machine(&sample_machine())];
        let step = r#"{"machine":"life","instance":"d1","state":"closed","event":"unlock","next":"locked","fields":{"bolt":true}}"#;
        let errs = verify_jsonl_trace(&lowered, step);
        let at = TraceEvent::step("door.life", Some("d1"), "closed", "unlock", "locked")
            .with_field("bolt", TraceFieldValue::Bool(true));
        assert_eq!(
            (errs.iter().map(|e| (&e.kind, &e.step))).collect::<Vec<_>>(),
            [(&TraceMismatchKind::IllegalTransition, &Some(at))]
        );

        for (line, kind) in [
            ("# fair-trace 0", TraceMismatchKind::VersionMismatch),
            ("{", TraceMismatchKind::MalformedJson),
            (
                r#"{"machine":"gate","state":"closed","event":"unlock","next":"open"}"#,
                TraceMismatchKind::UnknownMachine,
            ),
        ] {
            let errs = verify_jsonl_trace(&lowered, line);
            assert_eq!(
                (errs.iter().map(|e| (&e.kind, &e.step))).collect::<Vec<_>>(),
                [(&kind, &None)]
            );
        }
    }

    #[test]
    fn builtin_checker_detects_deadlock_and_non_terminal_trap_cycle() {
        let mut dead_spec = sample_machine();
        dead_spec.transitions.retain(|t| t.from != "open");
        let dead = lower_machine(&dead_spec);
        match BuiltinChecker.check(&dead) {
            CheckOutcome::Deadlock { state, trace } => {
                assert_eq!(state, "open");
                assert_eq!(trace.len(), 2);
            }
            other => panic!("expected Deadlock, got {other:?}"),
        }

        // Replace `open -> closed` with a self-loop `open -> open` so `open` is a non-terminal trap cycle.
        let mut trap_spec = sample_machine();
        for tr in &mut trap_spec.transitions {
            if tr.from == "open" {
                tr.to = "open".into();
            }
        }
        let trap = lower_machine(&trap_spec);
        match BuiltinChecker.check(&trap) {
            CheckOutcome::Passed { trap_cycles, .. } => {
                assert_eq!(trap_cycles, vec![vec!["open".to_owned()]]);
            }
            other => panic!("expected Passed with trap_cycles, got {other:?}"),
        }
    }

    #[test]
    fn product_checker_catches_cross_machine_deadlock() {
        // Machine A wants `sync` from `ready`, Machine B only accepts `sync` from `armed`,
        // but Machine B starts in `idle` and has no move to `armed` without `sync`.
        let a = lower_machine(&MachineSpec {
            name: "a.m".parse::<NodePath>().unwrap_or_else(|_| unreachable!()),
            component: None,
            refines: None,
            state_fields: Vec::new(),
            phase_field: None,
            finite_fields: Vec::new(),
            inputs: Vec::new(),
            within: Vec::new(),
            within_whole: true,
            states: vec!["ready".into(), "done".into()],
            initial: vec!["ready".into()],
            terminal: vec!["done".into()],
            events: vec!["shared.sync".into()],
            transitions: vec![MachineTransition {
                from: "ready".into(),
                event: "shared.sync".into(),
                to: "done".into(),
                guarded: false,
                calls: Vec::new(),
                guard_expr: None,
                binds: true,
                field_updates: BTreeMap::new(),
                reads: Vec::new(),
                lost_updates: Vec::new(),
                guard_whole: true,
            }],
            rules: Vec::new(),
            invariants: Vec::new(),
            refusals: Vec::new(),
            exits: Vec::new(),
            pairs: Vec::new(),
            losses: Vec::new(),
            unstated: Vec::new(),
        });
        let b = lower_machine(&MachineSpec {
            name: "b.m".parse::<NodePath>().unwrap_or_else(|_| unreachable!()),
            component: None,
            refines: None,
            state_fields: Vec::new(),
            phase_field: None,
            finite_fields: Vec::new(),
            inputs: Vec::new(),
            within: Vec::new(),
            within_whole: true,
            states: vec!["idle".into(), "armed".into(), "done".into()],
            initial: vec!["idle".into()],
            terminal: vec!["done".into()],
            events: vec!["shared.sync".into(), "b.go".into()],
            transitions: vec![MachineTransition {
                from: "armed".into(),
                event: "shared.sync".into(),
                to: "done".into(),
                guarded: false,
                calls: Vec::new(),
                guard_expr: None,
                binds: true,
                field_updates: BTreeMap::new(),
                reads: Vec::new(),
                lost_updates: Vec::new(),
                guard_whole: true,
            }],
            rules: Vec::new(),
            invariants: Vec::new(),
            refusals: Vec::new(),
            exits: Vec::new(),
            pairs: Vec::new(),
            losses: Vec::new(),
            unstated: Vec::new(),
        });
        match check_product(&[a, b], 1000) {
            ProductOutcome::Deadlock { states, .. } => {
                assert_eq!(states.len(), 2);
                assert_eq!(states[0].1, "ready");
                assert_eq!(states[1].1, "idle");
            }
            other @ (ProductOutcome::Passed { .. } | ProductOutcome::Unavailable { .. }) => {
                panic!("expected product Deadlock, got {other:?}")
            }
        }
    }

    fn load_design(src: &str) -> fair_lang::Design {
        let kinds =
            fair_lang::Kinds::new(Vec::new()).unwrap_or_else(|e| panic!("kinds failed: {e:?}"));
        let decls = fair_lang::Declarations::new(kinds, Vec::new())
            .unwrap_or_else(|e| panic!("decls failed: {e:?}"));
        let std = fair_lang::Std::load(&decls).unwrap_or_else(|e| panic!("std load failed: {e:?}"));
        let path: fair_base::DesignPath = "m/m.fair".parse().unwrap_or_else(|_| unreachable!());
        let text = fair_lang::DesignText::read_bytes(src.as_bytes())
            .unwrap_or_else(|e| panic!("text failed: {e:?}"));
        let files: fair_lang::DesignFiles = [(fair_base::DesignFile::fair(path), text)]
            .into_iter()
            .collect();
        fair_lang::Design::load(&std, files)
    }

    /// A step: its state, its event, the next state and the fields it records.
    type Step<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, TraceFieldValue)]);

    /// The report of a trace of one gun over a machine
    /// whose record has the fields `more` too.
    fn gun(more: &str, steps: &[Step<'_>]) -> TraceReport {
        let design = format!(
            "\
# fair
use std.observed
interface Api
  op arm()
  op fire()
component user
  via observed.outside
component gun
enum Phase = idle | busy
record State {{ phase: Phase, armed: bool = false, safe: bool = false{more} }}
effect arming writes armed
  rule r_arm must then armed'
effect disarming writes armed
  rule r_disarm must then ¬ armed'
effect making_safe writes safe
  rule r_safe must then safe'
flow user → gun {{ Api.arm, Api.fire }}
machine m of gun over State.phase initial idle otherwise refuse
  idle on Api.arm → idle do arming
  idle on Api.fire
    | armed → busy do disarming
    | else → stay
  busy on Api.arm → stay
  busy on Api.fire → idle do making_safe
"
        );
        traced(&design, steps)
    }

    /// The report of a trace of one instance of the machine `m` of the design `src`.
    fn traced(src: &str, steps: &[Step<'_>]) -> TraceReport {
        let events: Vec<TraceEvent> = steps
            .iter()
            .map(|(state, event, next, fields)| {
                let step = TraceEvent::step("m.m", Some("g"), *state, *event, *next);
                (fields.iter()).fold(step, |step, (name, value)| {
                    step.with_field(*name, value.clone())
                })
            })
            .collect();
        traced_events(src, &events)
    }

    fn traced_events(src: &str, events: &[TraceEvent]) -> TraceReport {
        let design = load_design(src);
        let text = format_jsonl_trace(events).unwrap_or_else(|e| panic!("format failed: {e}"));
        verify_jsonl_trace_report(&crate::lower::lower_design(&design), &text)
    }

    fn kinds(report: &TraceReport) -> Vec<(usize, TraceMismatchKind)> {
        (report.mismatches.iter())
            .map(|m| (m.line, m.kind.clone()))
            .collect()
    }

    fn gaps(report: &TraceReport) -> Vec<(TraceGapKind, &str, usize)> {
        let gaps = report.gaps.iter();
        gaps.map(|gap| (gap.kind.clone(), gap.reason.as_str(), gap.steps))
            .collect()
    }

    fn wrong(field: &str, recorded: &str, allowed: &str) -> TraceMismatchKind {
        TraceMismatchKind::WrongField {
            field: field.to_owned(),
            recorded: recorded.to_owned(),
            allowed: vec![allowed.to_owned()],
        }
    }

    const YES: TraceFieldValue = TraceFieldValue::Bool(true);
    const NO: TraceFieldValue = TraceFieldValue::Bool(false);

    #[test]
    fn a_recorded_field_holds_what_the_effects_of_its_step_allow() {
        let start = ("idle", "INIT", "idle", &[("armed", NO), ("safe", NO)][..]);
        let armed = ("idle", "arm", "idle", &[("armed", YES), ("safe", NO)][..]);
        let fired = ("idle", "fire", "busy", &[("armed", NO), ("safe", NO)][..]);
        let good = gun("", &[start, armed, fired]);
        assert_eq!((kinds(&good), &good.gaps), (Vec::new(), &Vec::new()));

        // The effect did nothing.
        let unarmed = ("idle", "arm", "idle", &[("armed", NO), ("safe", NO)][..]);
        let lost = gun("", &[start, unarmed]);
        assert_eq!(kinds(&lost), [(3, wrong("armed", "false", "true"))]);

        // A field another step writes changed with it.
        let moved = ("idle", "arm", "idle", &[("armed", YES), ("safe", YES)][..]);
        let beside = gun("", &[start, moved]);
        assert_eq!(kinds(&beside), [(3, wrong("safe", "true", "false"))]);

        // It fired with nothing armed.
        let early = gun("", &[start, fired]);
        let held = BTreeMap::from([("armed".to_owned(), "false".to_owned())]);
        assert_eq!(kinds(&early), [(3, TraceMismatchKind::FalseGuard { held })]);
    }

    #[test]
    fn a_trace_says_what_of_its_steps_it_leaves_unchecked() {
        let start = ("idle", "INIT", "idle", &[("armed", NO), ("safe", NO)][..]);
        let bare = ("idle", "arm", "idle", &[("safe", NO)][..]);
        let fired = ("idle", "fire", "busy", &[("armed", NO), ("safe", NO)][..]);
        let report = gun(", owner: text = \"\"", &[start, bare, fired]);
        assert_eq!(kinds(&report), []);
        let field = "armed".to_owned();
        assert_eq!(
            gaps(&report),
            [
                (
                    NotRecorded {
                        field: field.clone()
                    },
                    "a guard is not checked: no step before records `armed`",
                    1
                ),
                (NotRecorded { field }, "the trace leaves out `armed`", 1),
                (NotDecided, "the model holds no values of `owner`", 2),
            ]
        );
    }

    #[test]
    fn a_case_is_held_to_each_part_of_a_failed_condition_the_model_reads() {
        // The model holds no values of `asked`, so it reads only `failed` of each condition.
        for (stays, settles_failed) in [
            ("seen < asked ∨ failed", false),
            ("¬ (seen ≥ asked ∧ ¬ failed)", false),
            ("failed ⇒ seen < asked", true),
        ] {
            let design = format!(
                "\
# fair
enum phase = checking | settled
enum event = result | landed
record look {{ phase: phase, seen: int, asked: int, failed: bool }}
effect hear writes failed
  rule r_hear must then failed'
machine m over look.phase on event initial checking otherwise stay
  checking on result → stay do hear
  checking on landed
    | {stays} → stay
    | else → settled
"
            );
            let settled = |failed: bool| {
                let held = [("failed", TraceFieldValue::Bool(failed))];
                let start = ("checking", "INIT", "checking", &held[..]);
                let land = ("checking", "landed", "settled", &held[..]);
                kinds(&traced(&design, &[start, land]))
            };
            assert_eq!(settled(settles_failed), [], "{stays}");
            let held = [("failed".to_owned(), (!settles_failed).to_string())].into();
            assert_eq!(
                settled(!settles_failed),
                [(3, TraceMismatchKind::FalseGuard { held })],
                "{stays}"
            );
        }
    }

    const SETTLE: &str = "\
# fair
enum phase = checking | settled
enum reason = lapsed | moved | asked
enum event = landed { late: bool, why: reason, rows: int } | found { late: bool }
record look { phase: phase, failed: bool }
effect fail writes failed
  rule r_fail must then failed'
machine m over look.phase on event initial checking otherwise stay
  checking on found { @late } when late → stay do fail
  checking on landed { @late, @why, etc }
    | failed ∨ late ∨ why = moved → stay
    | else → settled
";

    /// The report of a trace that settles [`SETTLE`]'s look on `landed`, which brought `values`,
    /// where nothing failed.
    fn settled(values: &[(&str, TraceFieldValue)]) -> TraceReport {
        let step = |event| TraceEvent::step("m.m", Some("g"), "checking", event, "checking");
        let start = step("INIT").with_field("failed", NO);
        let land = TraceEvent {
            next: "settled".to_owned(),
            ..step("landed").with_field("failed", NO)
        };
        let land = (values.iter()).fold(land, |land, (name, value)| {
            land.with_input(*name, value.clone())
        });
        traced_events(SETTLE, &[start, land])
    }

    fn word(value: &str) -> TraceFieldValue {
        TraceFieldValue::Text(value.to_owned())
    }

    #[test]
    fn a_guard_is_held_to_the_values_its_event_brings() {
        let good = settled(&[("late", NO), ("why", word("asked"))]);
        assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));

        for (late, why, named) in [
            (YES, "asked", ["late", "why"]),
            (NO, "moved", ["m.event.landed.late", "m.event.landed.why"]),
        ] {
            let bad = settled(&[(named[0], late.clone()), (named[1], word(why))]);
            let held = [
                ("failed", "false"),
                ("m.event.landed.late", &late.to_string()),
                ("m.event.landed.why", why),
            ];
            let held = (held.iter())
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            assert_eq!(kinds(&bad), [(3, TraceMismatchKind::FalseGuard { held })]);
        }
    }

    #[test]
    fn a_value_an_event_brings_is_one_of_its_own_and_each_not_checked_is_said() {
        let none = settled(&[("late", NO), ("why", word("late"))]);
        assert_eq!(
            kinds(&none),
            [(
                3,
                TraceMismatchKind::WrongField {
                    field: "m.event.landed.why".to_owned(),
                    recorded: "late".to_owned(),
                    allowed: ["lapsed", "moved", "asked"].map(str::to_owned).to_vec(),
                }
            )]
        );

        // One value the trace leaves out may still hold the guard; a recorded one still breaks it.
        let part = settled(&[("why", word("asked"))]);
        let field = "m.event.landed.late".to_owned();
        assert_eq!(
            (kinds(&part), gaps(&part)),
            (
                vec![],
                vec![(
                    TraceGapKind::NotRecorded { field },
                    "a guard is not checked: the trace leaves out `m.event.landed.late`",
                    1
                )]
            )
        );
        assert!(matches!(
            kinds(&settled(&[("why", word("moved"))]))[..],
            [(3, TraceMismatchKind::FalseGuard { .. })]
        ));

        let more = settled(&[
            ("late", NO),
            ("why", word("asked")),
            ("rows", TraceFieldValue::Int(2)),
        ]);
        assert_eq!(
            (kinds(&more), gaps(&more)),
            (
                vec![],
                vec![(
                    TraceGapKind::NotDecided,
                    "no guard and no update the model reads takes `rows` of `landed`",
                    1
                )]
            )
        );
    }

    const HEARD: &str = "\
# fair
enum phase = checking | settled
enum reason = lapsed | moved | asked
enum event = heard { passed: bool, why: reason } | landed { late: bool }
record look { phase: phase, failed: bool, last: reason, owing: bool }
effect hear(passed: bool, why: reason) writes failed, last
  rule r_hear must then (failed' ⇔ failed ∨ ¬ passed) ∧ last' = why
effect stand(owes: bool) writes owing
  rule r_stand must then owing' = owes
machine m over look.phase on event initial checking terminal settled otherwise stay
  checking on heard { @passed, @why } → stay do hear(passed, why)
  checking on landed { @late } when late → settled do stand(late)
  rule r_owing must when phase = settled then owing
";

    #[test]
    fn a_field_an_effect_sets_from_what_its_event_brings_is_held_to_it() {
        let heard = |values: &[(&str, TraceFieldValue)], failed: bool, last: &str| {
            let step = |event: &str, failed: bool, last: &str| {
                TraceEvent::step("m.m", Some("g"), "checking", event, "checking")
                    .with_field("failed", TraceFieldValue::Bool(failed))
                    .with_field("last", word(last))
                    .with_field("owing", NO)
            };
            let found = (values.iter()).fold(step("heard", failed, last), |step, (name, value)| {
                step.with_input(*name, value.clone())
            });
            traced_events(HEARD, &[step("INIT", false, "lapsed"), found])
        };
        let brought = [("passed", NO), ("why", word("moved"))];
        let good = heard(&brought, true, "moved");
        assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));

        assert_eq!(
            kinds(&heard(&brought, false, "moved")),
            [(3, wrong("failed", "false", "true"))]
        );
        assert_eq!(
            kinds(&heard(&brought, true, "asked")),
            [(3, wrong("last", "asked", "moved"))]
        );

        // What the trace leaves out may have been any value.
        let part = heard(&brought[1..], true, "moved");
        let field = "m.event.heard.passed".to_owned();
        assert_eq!(
            (kinds(&part), gaps(&part)),
            (
                vec![],
                vec![(
                    TraceGapKind::NotRecorded { field },
                    "`failed` is not checked: the trace leaves out `m.event.heard.passed`",
                    1
                )]
            )
        );
    }

    #[test]
    fn the_guard_and_the_updates_of_one_step_read_one_value_of_its_event() {
        let lowered = crate::lower::lower_design(&load_design(HEARD));
        let found = crate::checker::BuiltinChecker.check(&lowered[0]);
        assert!(
            matches!(found, crate::checker::CheckOutcome::Passed { .. }),
            "{found:?}"
        );
        let chosen = "\\E in_m_event_landed_late \\in BOOLEAN : \
                      (in_m_event_landed_late = TRUE) /\\ \
                      ((IF in_m_event_landed_late = TRUE THEN (f_owing' = TRUE) ELSE (f_owing' = FALSE)))";
        assert!(lowered[0].tla.contains(chosen), "{}", lowered[0].tla);
    }

    fn checked(src: &str) -> crate::checker::CheckOutcome {
        let lowered = crate::lower::lower_design(&load_design(src));
        crate::checker::BuiltinChecker.check(&lowered[0])
    }

    #[test]
    fn a_machine_starts_and_goes_on_only_where_its_record_can_be() {
        let design = |condition: &str| {
            format!(
                "\
# fair
enum phase = asked | settled
enum event = answered | dropped
type natural = int where self ≥ 0
record look {{ phase: phase, fixes: natural, lost: bool }}{condition}
effect let_go writes lost, fixes
  rule r_let_go must then fixes' = 0
machine m over look.phase on event initial asked terminal settled otherwise stay
  asked on answered → settled
  asked on dropped → settled do let_go
  rule r_unfixed must when phase = settled then fixes = 0 ∧ ¬ lost
"
            )
        };
        let within = " where fixes = 0 ∧ ¬ lost";
        let found = checked(&design(within));
        assert!(
            matches!(found, crate::checker::CheckOutcome::Passed { .. }),
            "{found:?}"
        );
        let found = checked(&design(""));
        assert!(
            matches!(found, crate::checker::CheckOutcome::Violation { .. }),
            "{found:?}"
        );
        // TLC reads a variable only after the line that sets it.
        let tla = &crate::lower::lower_design(&load_design(&design(within)))[0].tla;
        let start = "  /\\ f_lost \\in BOOLEAN\n  /\\ Within\n  /\\ Inv_m_m_r_unfixed\n\n";
        let step = "  /\\ UNCHANGED <<f_fixes, f_lost>>\n  /\\ Within'\n\n";
        assert!(tla.contains(start) && tla.contains(step), "{tla}");
    }

    #[test]
    fn a_step_to_more_states_than_are_followed_is_cut_where_its_record_holds_none_of_them() {
        let names: Vec<String> = (0..7).map(|nth| format!("f{nth}")).collect();
        let fields: Vec<String> = (names.iter())
            .map(|name| format!("{name}: bool = false"))
            .collect();
        let found = checked(&format!(
            "# fair\nenum phase = asked | settled\nenum event = answered\n\
             record look {{ phase: phase, {} }} where phase = asked\n\
             effect shuffle writes {}\n\
             machine m over look.phase on event initial asked terminal settled otherwise stay\n  \
             asked on answered → settled do shuffle\n",
            fields.join(", "),
            names.join(", ")
        ));
        let CheckOutcome::Passed { cut: Some(cut), .. } = found else {
            panic!("{found:?}");
        };
        assert!(cut.successors());
    }

    #[test]
    fn a_machine_whose_record_can_hold_no_start_is_told() {
        let found = checked(
            "\
# fair
enum phase = asked | settled
enum event = answered
record look { phase: phase, lost: bool = true } where ¬ lost
machine m over look.phase on event initial asked terminal settled otherwise stay
  asked on answered → settled
  rule r_found must when phase = settled then ¬ lost
",
        );
        let crate::checker::CheckOutcome::Violation { property, .. } = &found else {
            panic!("{found:?}");
        };
        assert_eq!(
            property,
            "no initial state is one the state record can hold"
        );
    }

    #[test]
    fn a_violation_only_through_a_guard_the_model_does_not_read_is_not_decided() {
        let design = |effect: &str, more: &str| {
            format!(
                "\
# fair
enum phase = staging | done
enum event = all_staged | broke
type natural = int where self ≥ 0
record batch {{ phase: phase, staged: natural, removed: natural, broken: bool = false }}
{effect}machine m over batch.phase on event initial staging terminal done otherwise stay
  staging on all_staged when staged + removed = 0 → done
{more}  rule r_empty must when phase = done then staged = 0 ∧ ¬ broken
"
            )
        };
        let found = checked(&design("", ""));
        assert!(
            matches!(found, crate::checker::CheckOutcome::Undecided { .. }),
            "{found:?}"
        );
        // A step it reads whole breaks the rule for sure.
        let brk = "effect brk writes broken\n  rule r_brk must then broken'\n";
        let found = checked(&design(brk, "  staging on broke → done do brk\n"));
        let crate::checker::CheckOutcome::Violation { trace, .. } = &found else {
            panic!("{found:?}");
        };
        let events: Vec<&str> = trace.iter().map(|step| step.event.as_str()).collect();
        assert_eq!(events, ["INIT", "m.event.broke"]);
    }

    #[test]
    fn a_call_reads_the_state_the_calls_before_it_in_its_step_left() {
        let design = "\
# fair
enum phase = idle | busy
enum event = go
type natural = int where self ≥ 0
record lamp { phase: phase, lit: bool, seen: bool, turns: natural }
effect turn writes turns
  rule r_turn must then turns' = turns + 1
effect light writes lit
  rule r_light must then lit'
effect look writes seen
  rule r_look must when lit then seen'
  rule r_dark must when ¬ lit then ¬ seen'
machine m over lamp.phase on event initial idle otherwise stay
  idle on go when turns < 3 → busy do turn, turn, light, look
";
        let went = |seen: bool, turns: i64| {
            let held = |lit: bool, seen: bool, turns: i64| {
                [
                    ("lit", TraceFieldValue::Bool(lit)),
                    ("seen", TraceFieldValue::Bool(seen)),
                    ("turns", TraceFieldValue::Int(turns)),
                ]
            };
            let (start, after) = (held(false, false, 0), held(true, seen, turns));
            traced(
                design,
                &[
                    ("idle", "INIT", "idle", &start),
                    ("idle", "go", "busy", &after),
                ],
            )
        };
        let good = went(true, 2);
        assert_eq!((kinds(&good), gaps(&good)), (vec![], vec![]));
        assert_eq!(
            kinds(&went(false, 2)),
            [(3, wrong("seen", "false", "true"))]
        );
        assert_eq!(kinds(&went(true, 1)), [(3, wrong("turns", "1", "2"))]);
    }

    #[test]
    fn an_update_that_reads_another_field_after_the_step_is_not_read() {
        let design = "\
# fair
enum phase = idle | busy
enum event = go
record lamp { phase: phase, lit: bool, seen: bool }
effect light writes lit, seen
  rule r_light must then lit' ⇔ seen'
machine m over lamp.phase on event initial idle otherwise stay
  idle on go → busy do light
";
        let start = ("idle", "INIT", "idle", &[("lit", NO), ("seen", NO)][..]);
        let went = ("idle", "go", "busy", &[("lit", YES), ("seen", YES)][..]);
        let report = traced(design, &[start, went]);
        assert_eq!(
            (kinds(&report), gaps(&report)),
            (
                vec![],
                vec![(
                    TraceGapKind::NotDecided,
                    "the model does not read all of `m.light.r_light`",
                    1
                )]
            )
        );
    }

    #[test]
    fn a_machine_stays_only_where_the_values_recorded_leave_the_step_to_no_case() {
        let design = "\
# fair
enum phase = checking | settled
enum event = found { late: bool }
record look { phase: phase, failed: bool }
machine m over look.phase on event initial checking otherwise stay
  checking on found { @late } when late ∧ failed → settled
";
        let stayed = |failed: bool, late: Option<bool>| {
            let step = |event| {
                TraceEvent::step("m.m", Some("g"), "checking", event, "checking")
                    .with_field("failed", TraceFieldValue::Bool(failed))
            };
            let found = match late {
                Some(late) => step("found").with_input("late", TraceFieldValue::Bool(late)),
                None => step("found"),
            };
            traced_events(design, &[step("INIT"), found])
        };
        for (failed, late) in [(false, true), (true, false), (false, false)] {
            let report = stayed(failed, Some(late));
            assert_eq!((kinds(&report), gaps(&report)), (vec![], vec![]));
        }
        assert_eq!(
            kinds(&stayed(true, Some(true))),
            [(3, TraceMismatchKind::IllegalTransition)]
        );
        let unsaid = stayed(true, None);
        let field = "m.event.found.late".to_owned();
        assert_eq!(
            (kinds(&unsaid), gaps(&unsaid)),
            (
                vec![],
                vec![(
                    TraceGapKind::NotRecorded { field },
                    "a guard is not checked: the trace leaves out `m.event.found.late`",
                    1
                )]
            )
        );
    }

    #[test]
    fn a_guard_over_a_var_is_no_gap_a_fuller_trace_closes() {
        let design = "\
# fair
enum phase = off | lit
enum event = warm | start
record lamp { phase: phase }
var warmed: bool
effect warming writes warmed
  rule r_warm must then warmed'
machine m over lamp.phase on event initial off otherwise refuse
  off on warm → off do warming
  off on start when warmed → lit
";
        let warmed = [
            ("off", "INIT", "off", &[][..]),
            ("off", "warm", "off", &[]),
            ("off", "start", "lit", &[]),
        ];
        let report = traced(design, &warmed);
        assert_eq!(kinds(&report), []);
        assert_eq!(
            gaps(&report),
            [
                (
                    NotDecided,
                    "a guard is not checked: it reads the var `warmed`, which a trace does not record",
                    1
                ),
                (
                    NotDecided,
                    "the step writes the var `warmed`, which a trace does not record",
                    1
                ),
            ]
        );
    }

    #[test]
    fn finite_fields_and_invariants_pass_and_catch_violations_in_builtin_bfs() {
        let good_src = "\
# fair
use std.observed
interface Api
  op take() → bool
  op drop_it()
component user
  via observed.outside
component srv
enum Phase = free | held
record State { phase: Phase, ready: bool = false, locked: bool = false }
effect prepare writes ready
  rule r_prep must then ready'
effect acquire writes locked
  rule r_acq must then locked'
effect release writes locked
  rule r_rel must then ¬ locked'
flow user → srv { Api.take, Api.drop_it }
machine m of srv over State.phase initial free otherwise refuse
  free on Api.take
    | ¬ ready → held do prepare, acquire gives true
    | or → held do acquire gives true
    | or → stay gives false
  held on Api.take → stay gives false
  held on Api.drop_it → free do release
rule r_held for m must when phase = held then (ready ∧ locked)
rule r_free for m must when phase = free then ¬ locked
";
        let lowered = lowered(good_src);
        assert_eq!(lowered.len(), 1);
        assert!(
            lowered[0]
                .tla
                .contains("VARIABLES state, last_event, f_ready, f_locked"),
            "unexpected tla:\n{}",
            lowered[0].tla
        );
        assert!(
            lowered[0].tla.contains("Inv_m_r_held =="),
            "missing Inv_m_r_held in:\n{}",
            lowered[0].tla
        );
        assert!(lowered[0].cfg.contains("INVARIANT Inv_m_r_held"));

        let outcome = BuiltinChecker.check(&lowered[0]);
        assert!(
            matches!(outcome, CheckOutcome::Passed { .. }),
            "expected finite-field BFS pass, got {outcome:?}"
        );

        // With no `prepare`, `ready` stays false in `held`.
        let prepare = "effect prepare writes ready\n  rule r_prep must then ready'\n";
        let bad_src = (good_src.replace(prepare, "")).replace("do prepare, acquire", "do acquire");
        let bad_lowered = self::lowered(&bad_src);
        match BuiltinChecker.check(&bad_lowered[0]) {
            CheckOutcome::Violation { property, trace } => {
                assert!(
                    property.contains("r_held"),
                    "expected violation of r_held, got {property}"
                );
                assert_eq!(
                    trace.len(),
                    2,
                    "expected 2-step trace INIT -> take: {trace:?}"
                );
            }
            other => panic!("expected CheckOutcome::Violation for broken effect, got {other:?}"),
        }

        // Covering witness traces over the finite-field machine satisfy all invariants and cover every transition.
        let witnesses = crate::checker::covering_traces(&lowered[0]);
        assert!(
            !witnesses.is_empty(),
            "expected at least one covering trace for finite-field machine"
        );
        let flat: Vec<TraceEvent> = witnesses.into_iter().flatten().collect();
        assert!(
            flat.iter().any(|ev| !ev.fields.is_empty()),
            "expected finite-field snapshots in covering traces: {flat:?}"
        );
        let jsonl = format_jsonl_trace(&flat).unwrap_or_else(|e| panic!("format failed: {e}"));
        let report = verify_jsonl_trace_report(&lowered, &jsonl);
        assert_eq!(report.mismatches, Vec::new());
        assert!(
            report.is_complete(),
            "expected complete coverage for finite-field machine, got {:?}",
            report.coverage
        );
    }

    #[test]
    fn covering_traces_cover_every_transition_with_zero_mismatches() {
        let lowered = lower_machine(&sample_machine());
        let witnesses = crate::checker::covering_traces(&lowered);
        assert_eq!(
            witnesses.len(),
            1,
            "door.life transitions chain into a single covering witness trace: {witnesses:?}"
        );
        let flat: Vec<TraceEvent> = witnesses.into_iter().flatten().collect();
        let jsonl = format_jsonl_trace(&flat).unwrap_or_else(|e| panic!("format failed: {e}"));
        let report = verify_jsonl_trace_report(std::slice::from_ref(&lowered), &jsonl);
        assert_eq!(report.mismatches, Vec::new());
        assert!(report.coverage[0].observed());
        assert!(
            report.is_complete(),
            "expected full state and transition coverage, got {:?}",
            report.coverage
        );

        // Omitting the final transition leaves coverage incomplete.
        let partial_jsonl = format_jsonl_trace(&flat[..flat.len() - 1])
            .unwrap_or_else(|e| panic!("format failed: {e}"));
        let partial = verify_jsonl_trace_report(std::slice::from_ref(&lowered), &partial_jsonl);
        assert_eq!(partial.mismatches, Vec::new());
        assert!(!partial.is_complete());
        assert_eq!(partial.coverage[0].uncovered_transitions.len(), 1);
    }

    /// The head of a small machine over `st` that hears `ev`, for its transitions to follow.
    fn small(more: &str, head: &str) -> String {
        format!(
            "# fair\nenum st = idle | busy | done\nenum ev = go | stop\n{more}\n\
             machine m over it.state on ev initial idle {head}\n"
        )
    }

    #[test]
    fn a_state_left_by_exit_alone_is_no_deadlock_and_no_trap() {
        let var = "record item { state: st }\nvar it: item";
        let with_field = "record item { state: st, lit: bool = false }\nvar it: item\n\
                          rule r for m must when state = idle then ¬ lit";
        for more in [var, with_field] {
            for head in [
                "otherwise refuse\n  idle on go → busy\n  busy on stop → exit",
                "terminal done otherwise refuse\n  idle on go → busy\n  busy on go → idle\n  \
                 busy on stop → exit",
            ] {
                let machine = &lowered(&small(more, head))[0];
                match BuiltinChecker.check(machine) {
                    CheckOutcome::Passed { trap_cycles, .. } => {
                        assert_eq!(trap_cycles, Vec::<Vec<String>>::new(), "{head}");
                    }
                    other => panic!("{head}: {other:?}"),
                }
                assert!(machine.tla.contains("Exit_busy_"), "{}", machine.tla);
            }
        }
    }

    #[test]
    fn a_state_whose_only_way_out_never_opens_is_a_deadlock() {
        let var = "record item { state: st }\nvar it: item";
        for way in ["→ done", "→ exit"] {
            let head = format!(
                "terminal done otherwise refuse\n  idle on go → busy\n  \
                 busy on stop\n    | state = idle {way}"
            );
            let machine = &lowered(&small(var, &head))[0];
            let outcome = BuiltinChecker.check(machine);
            assert!(
                matches!(&outcome, CheckOutcome::Deadlock { state, .. } if state == "busy"),
                "{way}: {outcome:?} of {:?}",
                machine.transitions
            );
        }
    }

    #[test]
    fn an_exit_open_at_one_value_of_a_field_leaves_the_other_stuck() {
        let more = "record item { state: st, lit: bool }\nvar it: item";
        let head = "otherwise refuse\n  idle on go → busy\n  busy on stop\n    | lit → exit";
        let outcome = BuiltinChecker.check(&lowered(&small(more, head))[0]);
        assert!(
            matches!(&outcome, CheckOutcome::Deadlock { state, .. } if state == "busy (lit=false)"),
            "{outcome:?}"
        );
    }

    #[test]
    fn machines_that_end_together_do_not_stop() {
        let two = "# fair\nenum st = idle | busy\nenum ev = go | stop\nenum other = tick\n\
                   record a { state: st }\nrecord b { state: st }\nvar x: a\nvar y: b\n\
                   machine m over x.state on ev initial idle otherwise refuse\n  \
                   idle on go → busy\n  busy on stop → exit\n\
                   machine n over y.state on ev initial idle otherwise refuse\n  \
                   idle on go → busy\n  busy on stop → exit\n";
        let outcome = check_product(&lowered(two), 1000);
        assert!(
            matches!(
                outcome,
                ProductOutcome::Passed {
                    distinct_states: 3,
                    ..
                }
            ),
            "{outcome:?}"
        );
    }

    #[test]
    fn a_product_with_more_first_states_than_its_bound_says_it_was_cut() {
        // Each machine only stays, so no step finds a state the bound left out.
        let staying = |event: &str| {
            let mut spec = sample_machine();
            spec.initial.clone_from(&spec.states);
            spec.events = vec![event.to_owned()];
            for (step, state) in spec.transitions.iter_mut().zip(&spec.states) {
                step.from.clone_from(state);
                step.to.clone_from(state);
                event.clone_into(&mut step.event);
            }
            lower_machine(&spec)
        };
        let outcome = check_product(&[staying("a.one"), staying("b.two")], 4);
        assert!(
            matches!(
                outcome,
                ProductOutcome::Passed {
                    truncated: true,
                    ..
                }
            ),
            "{outcome:?}"
        );
    }

    #[test]
    fn a_trace_may_stay_only_where_the_machine_does() {
        let var = "record item { state: st, lit: bool = false }\nvar it: item";
        let head = "terminal done otherwise stay\n  idle on go → busy\n  busy on go\n    \
                    | lit → done";
        let machines = lowered(&small(var, head));
        let kinds = |event: &str| {
            let line = format!("{{\"machine\":\"m\",\"instance\":\"1\",{event}}}");
            let first = "{\"machine\":\"m\",\"instance\":\"1\",\"state\":\"idle\",\"event\":\"go\",\"next\":\"busy\"}\n";
            let whole = if event.contains("\"state\":\"busy\"") {
                format!("{first}{line}")
            } else {
                line
            };
            let found = verify_jsonl_trace(&machines, &whole);
            found.iter().map(|one| one.kind.clone()).collect::<Vec<_>>()
        };
        // `stop` moves neither, and the guard of `busy on go` may not hold.
        for stays in [
            r#""state":"idle","event":"stop","next":"idle""#,
            r#""state":"busy","event":"stop","next":"busy""#,
            r#""state":"busy","event":"go","next":"busy""#,
            r#""state":"busy","event":"stop","next":"busy","fields":{"lit":false}"#,
        ] {
            assert_eq!(kinds(stays), [], "{stays}");
        }
        let lit = |now: bool| {
            let step = |from: &str, on: &str, lit: bool| {
                format!(
                    "{{\"machine\":\"m\",\"instance\":\"1\",\"state\":\"{from}\",\"event\":\"{on}\",\"next\":\"busy\",\"fields\":{{\"lit\":{lit}}}}}"
                )
            };
            let found = verify_jsonl_trace(
                &machines,
                &format!(
                    "{}\n{}",
                    step("idle", "go", false),
                    step("busy", "stop", now)
                ),
            );
            found.iter().map(|one| one.kind.clone()).collect::<Vec<_>>()
        };
        assert_eq!(lit(false), []);
        // A machine that stays writes no field.
        assert_eq!(lit(true), [TraceMismatchKind::IllegalTransition]);
        for wrong in [
            r#""state":"idle","event":"go","next":"idle""#,
            r#""state":"idle","event":"stop","next":"busy""#,
            r#""state":"idle","event":"none","next":"idle""#,
        ] {
            assert_eq!(
                kinds(wrong),
                [TraceMismatchKind::IllegalTransition],
                "{wrong}"
            );
        }
        assert_eq!(
            kinds(r#""state":"idle","event":"stop","next":"idle","actions":["act"]"#),
            [TraceMismatchKind::UnmodeledAction {
                action: "act".to_owned()
            }]
        );
        let refusing = lowered(&small(
            var,
            &head.replace("otherwise stay", "otherwise refuse"),
        ));
        let line = r#"{"machine":"m","state":"idle","event":"stop","next":"idle"}"#;
        assert_eq!(verify_jsonl_trace(&refusing, line).len(), 1);
    }

    #[test]
    fn a_name_that_two_machines_end_in_names_neither() {
        let mut other = sample_machine();
        other.name = "gate.life".parse().unwrap_or_else(|_| unreachable!());
        let machines = [lower_machine(&sample_machine()), lower_machine(&other)];
        let line = r#"{"machine":"life","state":"closed","event":"unlock","next":"open"}"#;
        let found = verify_jsonl_trace(&machines, line);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, TraceMismatchKind::UnknownMachine);
        assert!(
            found[0].message.contains("door.life") && found[0].message.contains("gate.life"),
            "{found:?}"
        );
        let whole = line.replace("\"life\"", "\"gate.life\"");
        assert_eq!(verify_jsonl_trace(&machines, &whole), Vec::new());
    }
}
