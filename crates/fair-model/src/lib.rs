//! Deterministic `.fair` state-machine verification:
//!
//! - `.fair` machine specification to TLA+ (`.tla` + `.cfg`) lowering.
//! - Explicit-state BFS model checking (`BuiltinChecker`), multi-machine product
//!   composition checking, covering witness traces, and optional TLC oracle execution.
//! - Language-agnostic `# fair-trace 1` JSONL execution trace conformance checking.
//! - Declarative TOML real-world fact-finding probes and `# fair-probes 1` / `# fair-sizes 1`
//!   evidence tables under the design's `meta/`.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![forbid(unsafe_code)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// Pluggable model-checking backends: built-in pure-Rust BFS and optional TLC oracle.
mod checker;
/// A second prover's answer to each goal the checker decided.
mod cross;
/// What the fields a trace records say of a transition.
mod fields;
/// Deterministic `.fair` machine specification to TLA+ (`.tla` + `.cfg`) lowering.
mod lower;
/// Declarative real-world fact-finding probes and the design's `meta/` evidence tables.
mod probes;
/// Language-agnostic JSONL execution trace conformance checker.
mod trace;

pub use checker::{
    BuiltinChecker, CheckOutcome, Cut, MAX_FIELD_BFS_STATES, MAX_MOVE_SUCCESSORS, ModelChecker,
    ProductOutcome, ProductStep, TlcChecker, TraceStep, check_design, check_interacting_products,
    check_product, covering_traces,
};
pub use cross::{CrossedGoal, Crossing, Found, Stands, Z3};
pub use lower::{LoweredMachine, emit_lowered, lower_design, lower_machine};
pub use probes::{
    PROBES_VERSION, ProbeCoverage, ProbeObservation, ProbeRow, ProbeSpec, ProbeStatus, ProbeTable,
    SIZES_VERSION, SizeRow, TableError, carry_back_observations, load_probes_dir, probe_coverage,
    read_probes_table, read_sizes_table, run_probe, run_probes_dir, write_probes_table,
    write_sizes_table,
};
pub use trace::{
    MachineTraceCoverage, TRACE_VERSION, TraceActions, TraceEvent, TraceFieldValue, TraceFileFault,
    TraceGap, TraceGapKind, TraceMismatch, TraceMismatchKind, TraceReport, format_jsonl_trace,
    trace_report, uncovered_reachable, verify_jsonl_trace, verify_jsonl_trace_file,
    verify_jsonl_trace_file_report, verify_jsonl_trace_report, write_jsonl_trace_file,
};
