use std::path::Path;

use fair_form::Toml;
use fair_os::Disk;
use serde::Deserialize;

/// Which evidence table of the design's `meta/` a probe carries its observation into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProbeTable {
    /// Carries back into the design's `meta/probes.tsv`.
    #[default]
    Probes,
    /// Carries back into the design's `meta/sizes.tsv`.
    Sizes,
}

/// Declarative real-world probe specification read from `<probe>.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeSpec {
    /// Unique probe identifier.
    pub name: String,
    /// Design node path or entity name this probe grounds (e.g. `claude.claude_code` or `login_record`).
    pub node: String,
    /// Optional `.fair` rule or assumption path this probe verifies (e.g. `claude.c_status_line_input`).
    #[serde(default)]
    pub rule: Option<String>,
    /// Optional provenance link: documentation URL, manpage, or reference source for this fact.
    #[serde(default)]
    pub source: Option<String>,
    /// Metric name recorded in `probes.tsv` (or entity description for `sizes.tsv`).
    pub metric: String,
    /// Unit label (e.g. `"bytes"`, `"count"`, `"version"`, `"bool"`).
    #[serde(default)]
    pub unit: String,
    /// The evidence table of the design's `meta/` it targets (`probes` or `sizes`).
    #[serde(default)]
    pub table: ProbeTable,
    /// Executable program to invoke.
    pub command: String,
    /// Arguments passed to `command`.
    #[serde(default)]
    pub args: Vec<String>,
    /// Optional exact first-line stdout match required to verify the assumption.
    #[serde(default)]
    pub expect_equals: Option<String>,
    /// Optional substring expected in stdout for the probe to verify.
    #[serde(default)]
    pub expect_contains: Option<String>,
    /// Optional forbidden substring in stdout; presence triggers a contradiction.
    #[serde(default)]
    pub expect_not_contains: Option<String>,
    /// Optional minimum integer value parsed from the first trimmed stdout line.
    #[serde(default)]
    pub expect_min: Option<i64>,
    /// Optional maximum integer value parsed from the first trimmed stdout line.
    #[serde(default)]
    pub expect_max: Option<i64>,
    /// If true, missing executable reports `unavailable` rather than `failed`.
    #[serde(default)]
    pub allow_unavailable: bool,
    /// Execution timeout in seconds (defaults to 10s).
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

impl ProbeSpec {
    /// Whether this probe declares any assertion against real-world output.
    #[must_use]
    pub const fn has_expectation(&self) -> bool {
        todo!()
    }

    /// Whether this probe covers the design node path `target` via its `node` or `rule` field.
    #[must_use]
    pub fn covers(&self, target: &str) -> bool {
        todo!()
    }
}

/// Coverage of `via observed` / `via observed.fact` design nodes by declared probes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProbeCoverage {
    /// Observed design node paths grounded by at least one probe spec.
    pub covered: Vec<String>,
    /// Observed design node paths with no covering probe spec.
    pub uncovered: Vec<String>,
}

impl ProbeCoverage {
    /// Whether every observed node has at least one covering probe.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        todo!()
    }

    /// Total number of observed design nodes audited.
    #[must_use]
    pub fn total(&self) -> usize {
        todo!()
    }
}

/// Computes probe coverage for the observed design node paths `observed` against `specs`.
#[must_use]
pub fn probe_coverage(observed: &[String], specs: &[ProbeSpec]) -> ProbeCoverage {
    todo!()
}

const fn default_timeout_secs() -> u64 {
    todo!()
}

/// Reads every `*.toml` probe specification under `dir` in sorted path order.
///
/// # Errors
/// Returns an error description if reading `dir` or parsing any `.toml` spec fails.
pub fn load_probes_dir(dir: &Path) -> Result<Vec<ProbeSpec>, String> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::{ProbeSpec, ProbeTable, probe_coverage};

    #[test]
    fn probe_coverage_matches_node_and_rule_fields() {
        todo!()
    }
}
