//! What a `.fair` design is compared with outside itself:
//!
//! - Language-agnostic `# fair-trace 1` JSONL traces of what running code did, and witness traces
//!   that together take each transition of a machine.
//! - Declarative TOML real-world fact-finding probes and `# fair-probes 1` / `# fair-sizes 1`
//!   evidence tables under the design's `meta/`.
//! - A second prover's answer to each goal the checker decided.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![forbid(unsafe_code)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// A second prover's answer to each goal the checker decided.
mod cross;
/// Declarative real-world fact-finding probes and the design's `meta/` evidence tables.
mod probes;
/// Language-agnostic JSONL execution trace conformance checker.
mod trace;

pub use cross::{CrossedGoal, Crossing, Found, Stands, Z3};
pub use probes::{
    PROBES_VERSION, ProbeCoverage, ProbeObservation, ProbeRow, ProbeSpec, ProbeStatus, ProbeTable,
    SIZES_VERSION, SizeRow, TableError, carry_back_observations, load_probes_dir, probe_coverage,
    read_probes_table, read_sizes_table, run_probe, run_probes_dir, write_probes_table,
    write_sizes_table,
};
pub use trace::{
    CoveringTraces, MachineTraceCoverage, TRACE_VERSION, TraceActions, TraceEvent, TraceFieldValue,
    TraceFileFault, TraceGap, TraceGapKind, TraceMismatch, TraceMismatchKind, TraceReport,
    covering_traces, format_jsonl_trace, trace_report, uncovered_reachable, verify_jsonl_trace,
    verify_jsonl_trace_file, verify_jsonl_trace_file_report, verify_jsonl_trace_report,
    write_jsonl_trace_file,
};
