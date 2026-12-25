use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fair_form::{Fault, Format, Json, Print, Printer, Raw};
use fair_os::{Disk, WholeFile as _};
use serde::{Deserialize, Serialize};

use fair_lang::MachineTransition;

use crate::lower::LoweredMachine;

/// Exact-match version for the `# fair-trace <version>` JSONL trace header.
pub const TRACE_VERSION: u32 = 1;

struct PlainText(String);

impl Format for PlainText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PlainText, Fault> {
        todo!()
    }
}

impl Print for PlainText {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        todo!()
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

/// One execution trace step emitted in language-agnostic JSONL format by a test suite.
///
/// Minimal JSONL line shape:
/// `{"machine":"launch.launcher.launch_route","state":"idle","event":"route","next":"asking"}`
///
/// Optional extended fields enable instance continuity checking (`instance`),
/// state-record field validation (`fields`), unmodeled-action checking (`actions`),
/// and step duration recording (`span_ms`).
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
    /// Optional observed state-record field snapshot validated against declared `state_fields`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, TraceFieldValue>,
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
        todo!()
    }

    /// Attaches observed external actions/calls to this trace step.
    #[must_use]
    pub fn with_actions(mut self, actions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        todo!()
    }

    /// Attaches one observed state-record field snapshot value to this trace step.
    #[must_use]
    pub fn with_field(mut self, name: impl Into<String>, value: TraceFieldValue) -> Self {
        todo!()
    }
}

/// Formats `events` as a `# fair-trace 1` JSONL document using `fair_form::Json`.
///
/// # Errors
/// Returns an error if serializing any trace event fails or produces invalid UTF-8.
pub fn format_jsonl_trace(events: &[TraceEvent]) -> Result<String, String> {
    todo!()
}

/// Formats `events` as `# fair-trace 1` JSONL and writes them atomically to `path`.
///
/// # Errors
/// Returns an error if formatting or writing `path` fails.
pub fn write_jsonl_trace_file(path: &Path, events: &[TraceEvent]) -> Result<(), String> {
    todo!()
}

/// Category of a trace conformance mismatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceMismatchKind {
    /// The `# fair-trace <version>` header does not match [`TRACE_VERSION`].
    VersionMismatch,
    /// The JSONL line failed to parse.
    MalformedJson,
    /// The trace named no machine present in the lowered design.
    UnknownMachine,
    /// The initial state observed is not among the machine's declared `initial` states.
    InvalidInitial,
    /// Consecutive steps for the same `(machine, instance)` did not chain (`prev.next != curr.state`).
    StateDiscontinuity,
    /// The observed `(state, event, next)` transition is not permitted by the lowered machine.
    IllegalTransition,
    /// The trace reported a field key not declared on the machine's state record.
    UnknownField,
    /// The trace observed an external action/call not declared on the matched transition.
    UnmodeledAction,
}

/// One trace conformance failure reported at its 1-based line number in the JSONL file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceMismatch {
    /// 1-based line number in the JSONL trace input.
    pub line: usize,
    /// Mismatch kind.
    pub kind: TraceMismatchKind,
    /// Human-readable explanation.
    pub message: String,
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
        todo!()
    }

    /// Whether every declared state and transition of this machine was covered.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        todo!()
    }
}

/// Full result of verifying a JSONL execution trace against lowered machines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceReport {
    /// Number of trace event lines processed.
    pub events_checked: usize,
    /// Every conformance mismatch found.
    pub mismatches: Vec<TraceMismatch>,
    /// Per-machine state and transition coverage.
    pub coverage: Vec<MachineTraceCoverage>,
}

impl TraceReport {
    /// Whether the trace had zero mismatches and covered every declared state and transition.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        todo!()
    }

    /// Whether the trace observed `transition` of `machine`.
    fn covers(&self, machine: &LoweredMachine, transition: &MachineTransition) -> bool {
        todo!()
    }
}

/// The transitions of `machine` that its initial states reach and no report covers; coverage is the union over every report.
#[must_use]
pub fn uncovered_reachable<'a>(
    machine: &'a LoweredMachine,
    reports: &[TraceReport],
) -> Vec<&'a MachineTransition> {
    todo!()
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
        todo!()
    }
}

impl std::error::Error for TraceFileFault {}

/// Matches a trace event or action name against a declared `.fair` path (full path or leaf segment).
fn path_matches(declared: &str, observed: &str) -> bool {
    todo!()
}

/// Reads a JSONL execution trace file from disk and returns its full [`TraceReport`].
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file_report(
    lowered: &[LoweredMachine],
    path: &Path,
) -> Result<TraceReport, TraceFileFault> {
    todo!()
}

/// Reads a JSONL execution trace file from disk and verifies it against `lowered`.
///
/// # Errors
/// Returns the fault when `path` is missing or unreadable.
pub fn verify_jsonl_trace_file(
    lowered: &[LoweredMachine],
    path: &Path,
) -> Result<Vec<TraceMismatch>, TraceFileFault> {
    todo!()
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
    todo!()
}

impl TraceActions {
    /// A step may be optional, but once taken its calls belong to that alternative.
    fn covers(self, step: &MachineTransition, actions: &[String]) -> bool {
        todo!()
    }
}

/// Mutable tracking state across a JSONL trace verification pass.
struct TraceState {
    actions: TraceActions,
    mismatches: Vec<TraceMismatch>,
    last_state: BTreeMap<(usize, Option<String>), String>,
    covered_states: Vec<BTreeSet<String>>,
    covered_transitions: Vec<BTreeSet<usize>>,
}

impl TraceState {
    fn check_event(&mut self, line: usize, m_idx: usize, machine: &LoweredMachine, ev: TraceEvent) {
        todo!()
    }

    fn check_transition(
        &mut self,
        line: usize,
        m_idx: usize,
        machine: &LoweredMachine,
        ev: &TraceEvent,
    ) {
        todo!()
    }

    fn build_coverage(&self, lowered: &[LoweredMachine]) -> Vec<MachineTraceCoverage> {
        todo!()
    }
}

/// Verifies a language-agnostic JSONL trace against `lowered` and computes coverage.
#[must_use]
pub fn verify_jsonl_trace_report(lowered: &[LoweredMachine], jsonl: &str) -> TraceReport {
    todo!()
}

/// Verifies a JSONL trace against `lowered` using the requested action-matching policy.
#[must_use]
pub fn trace_report(lowered: &[LoweredMachine], jsonl: &str, actions: TraceActions) -> TraceReport {
    todo!()
}

/// Verifies a language-agnostic JSONL trace against `lowered` machine specifications.
#[must_use]
pub fn verify_jsonl_trace(lowered: &[LoweredMachine], jsonl: &str) -> Vec<TraceMismatch> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::{
        BuiltinChecker, CheckOutcome, ModelChecker as _, ProductOutcome, check_product,
    };
    use crate::lower::lower_machine;
    use fair_base::NodePath;
    use fair_lang::{MachineSpec, MachineTransition};

    fn sample_machine() -> MachineSpec {
        todo!()
    }

    #[test]
    fn a_machine_whose_field_combinations_pass_the_bound_is_checked_and_says_it_was_cut() {
        todo!()
    }

    #[test]
    fn an_input_named_as_a_field_is_its_own_variable_chosen_at_each_step() {
        todo!()
    }

    #[test]
    fn lowers_checks_and_verifies_jsonl_traces_with_coverage_and_actions() {
        todo!()
    }

    #[test]
    fn builtin_checker_detects_deadlock_and_non_terminal_trap_cycle() {
        todo!()
    }

    #[test]
    fn product_checker_catches_cross_machine_deadlock() {
        todo!()
    }

    #[test]
    fn finite_fields_and_invariants_pass_and_catch_violations_in_builtin_bfs() {
        todo!()
    }

    #[test]
    fn covering_traces_cover_every_transition_with_zero_mismatches() {
        todo!()
    }
}
