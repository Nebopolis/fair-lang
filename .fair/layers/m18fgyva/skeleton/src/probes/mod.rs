//! Declarative real-world fact-finding probes and evidence tables.

/// Bounded execution of declarative real-world probes.
mod runner;
/// Declarative TOML probe specification format.
mod spec;
/// The design's versioned evidence tables, `meta/probes.tsv` and `meta/sizes.tsv`.
mod tables;

pub use runner::{ProbeObservation, ProbeStatus, run_probe, run_probes_dir};
pub use spec::{ProbeCoverage, ProbeSpec, ProbeTable, load_probes_dir, probe_coverage};
pub use tables::{
    PROBES_VERSION, ProbeRow, SIZES_VERSION, SizeRow, TableError, carry_back_observations,
    read_probes_table, read_sizes_table, write_probes_table, write_sizes_table,
};
