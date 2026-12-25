use std::path::Path;
use std::time::Duration;

use fair_os::{Processes, Run, Runner as _};

use super::spec::{ProbeSpec, ProbeTable, load_probes_dir};

/// Outcome of running a single real-world probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeStatus {
    /// Command succeeded and every declared expectation held.
    Verified,
    /// Command succeeded with no expectation (pure measurement / grounding fact).
    Measured,
    /// Command succeeded, but the observed output contradicted a declared expectation or assumption.
    Contradicted,
    /// Probe tool or environment resource was unavailable on this machine (`allow_unavailable = true`).
    Unavailable,
    /// Command failed to run, timed out, or exited non-zero.
    Failed,
}

impl ProbeStatus {
    /// Wire spelling written into the design's `meta/probes.tsv`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        todo!()
    }

    /// Whether the probe ran and observed what it states, so that its node rests on it.
    #[must_use]
    pub const fn grounds(self) -> bool {
        todo!()
    }

    /// Whether this observation should fail a strict probe gate.
    #[must_use]
    pub const fn is_failure(self) -> bool {
        todo!()
    }
}

/// One grounded observation produced by running a [`ProbeSpec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeObservation {
    /// Probe name.
    pub probe: String,
    /// Target design node or entity name.
    pub node: String,
    /// Optional `.fair` rule or assumption path grounded by this probe.
    pub rule: String,
    /// Optional provenance link (doc URL, manpage, or source path).
    pub source: String,
    /// Metric label.
    pub metric: String,
    /// First trimmed line of stdout (sanitized of tabs/newlines for TSV storage).
    pub value: String,
    /// Unit label.
    pub unit: String,
    /// Destination evidence table (`probes.tsv` or `sizes.tsv`).
    pub table: ProbeTable,
    /// Observation status.
    pub status: ProbeStatus,
    /// Diagnostic detail when `status` is `Failed`, `Contradicted`, or `Unavailable`.
    pub detail: Option<String>,
}

impl ProbeObservation {
    /// Whether this observation grounds the design node path `target` via its `node` or `rule`.
    #[must_use]
    pub fn covers(&self, target: &str) -> bool {
        todo!()
    }
}

impl std::fmt::Display for ProbeObservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

fn sanitize_cell(s: &str) -> String {
    todo!()
}

fn make_observation(
    spec: &ProbeSpec,
    value: String,
    status: ProbeStatus,
    detail: Option<String>,
) -> ProbeObservation {
    todo!()
}

fn check_expectations(spec: &ProbeSpec, stdout: &str, first_line: &str) -> Option<String> {
    todo!()
}

/// Upper bound on any probe timeout (1 hour) so an untrusted spec cannot overflow `Instant` into an infinite wait.
const MAX_PROBE_TIMEOUT_SECS: u64 = 3600;

/// Runs one [`ProbeSpec`] in `working_dir` with its configured timeout.
#[must_use]
pub fn run_probe(spec: &ProbeSpec, working_dir: &Path) -> ProbeObservation {
    todo!()
}

/// Loads and runs every `*.toml` probe in `probes_dir` with working directory `working_dir`.
///
/// # Errors
/// Returns an error description if reading `probes_dir` or parsing any probe spec fails.
pub fn run_probes_dir(
    probes_dir: &Path,
    working_dir: &Path,
) -> Result<Vec<ProbeObservation>, String> {
    todo!()
}
