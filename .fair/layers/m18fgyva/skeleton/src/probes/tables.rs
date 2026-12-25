use std::fmt::{self, Write as _};
use std::io::Write as _;
use std::path::Path;

use fair_form::{Fault, Format, Print, Printer, Raw};
use fair_os::{Disk, WholeFile as _};

use super::runner::ProbeObservation;
use super::spec::ProbeTable;

/// Exact-match format version for the design's `meta/probes.tsv`.
pub const PROBES_VERSION: u32 = 1;

/// Exact-match format version for the design's `meta/sizes.tsv`.
pub const SIZES_VERSION: u32 = 1;

/// One grounded probe row stored in the design's `meta/probes.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeRow {
    /// Probe identifier.
    pub probe: String,
    /// Design node path.
    pub node: String,
    /// Metric name.
    pub metric: String,
    /// Observed value.
    pub value: String,
    /// Unit label.
    pub unit: String,
    /// Observation status (`verified`, `measured`, `contradicted`, `unavailable`, or `failed`).
    pub status: String,
    /// Optional `.fair` rule or assumption path grounded by this probe.
    pub rule: String,
    /// Optional provenance link (doc URL, manpage, or reference path).
    pub source: String,
}

/// One grounded entity-size row stored in the design's `meta/sizes.tsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SizeRow {
    /// Entity or record name.
    pub entity: String,
    /// Observed count or size value.
    pub count: String,
    /// Probe that produced this count.
    pub source: String,
}

/// Why reading or writing an evidence table of the design's `meta/` failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableError {
    /// Missing or mismatched exact version header (`# fair-probes 1` / `# fair-sizes 1`).
    VersionMismatch {
        /// Expected version header line.
        expected: String,
        /// Actual first line found.
        found: String,
    },
    /// A row had fewer columns than required.
    MalformedRow {
        /// 1-based line number.
        line: usize,
        /// Raw row text.
        row: String,
    },
    /// Underlying filesystem error.
    Io(String),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

struct PlainText(String);

impl Format for PlainText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PlainText, Fault> {
        todo!()
    }
}

struct RawText<'a>(&'a str);

impl Print for RawText<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        todo!()
    }
}

/// Reads the design's `meta/probes.tsv`, enforcing exact-match `# fair-probes 1`.
///
/// # Errors
/// Returns [`TableError`] on version mismatch, malformed row, or read error.
pub fn read_probes_table(path: &Path) -> Result<Vec<ProbeRow>, TableError> {
    todo!()
}

/// Atomically writes the design's `meta/probes.tsv` with its `# fair-probes 1` header.
///
/// # Errors
/// Returns [`TableError::Io`] if writing fails.
pub fn write_probes_table(path: &Path, rows: &[ProbeRow]) -> Result<(), TableError> {
    todo!()
}

/// Reads the design's `meta/sizes.tsv`, enforcing exact-match `# fair-sizes 1`.
///
/// # Errors
/// Returns [`TableError`] on version mismatch, malformed row, or read error.
pub fn read_sizes_table(path: &Path) -> Result<Vec<SizeRow>, TableError> {
    todo!()
}

/// Atomically writes the design's `meta/sizes.tsv` with its `# fair-sizes 1` header.
///
/// # Errors
/// Returns [`TableError::Io`] if writing fails.
pub fn write_sizes_table(path: &Path, rows: &[SizeRow]) -> Result<(), TableError> {
    todo!()
}

/// Carries probe observations back into `design_dir/meta/probes.tsv` and `design_dir/meta/sizes.tsv`.
///
/// Symbolic `.fair` design files are never touched.
///
/// # Errors
/// Returns [`TableError`] if an existing table has a mismatched version header or cannot be written.
pub fn carry_back_observations(
    design_dir: &Path,
    observations: &[ProbeObservation],
) -> Result<(usize, usize), TableError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::super::runner::{ProbeStatus, run_probes_dir};
    use super::*;
    use fair_os::Scratch;

    #[test]
    fn runs_probes_carries_back_to_meta_tables_and_enforces_exact_version() {
        todo!()
    }
}
