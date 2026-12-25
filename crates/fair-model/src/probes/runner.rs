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
        match self {
            ProbeStatus::Verified => "verified",
            ProbeStatus::Measured => "measured",
            ProbeStatus::Contradicted => "contradicted",
            ProbeStatus::Unavailable => "unavailable",
            ProbeStatus::Failed => "failed",
        }
    }

    /// Whether the probe ran and observed what it states, so that its node rests on it.
    #[must_use]
    pub const fn grounds(self) -> bool {
        matches!(self, Self::Verified | Self::Measured)
    }

    /// Whether this observation should fail a strict probe gate.
    #[must_use]
    pub const fn is_failure(self) -> bool {
        matches!(self, Self::Contradicted | Self::Failed)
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
        self.status.grounds() && (self.node == target || self.rule == target)
    }
}

impl std::fmt::Display for ProbeObservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{}] {} ({} {}) = `{}` {}",
            self.status.as_str(),
            self.probe,
            self.node,
            self.metric,
            self.value,
            self.unit
        )?;
        if !self.rule.is_empty() {
            write!(f, " [rule: {}]", self.rule)?;
        }
        if !self.source.is_empty() {
            write!(f, " [source: {}]", self.source)?;
        }
        if let Some(why) = &self.detail {
            write!(f, " {why}")?;
        }
        Ok(())
    }
}

fn sanitize_cell(s: &str) -> String {
    s.trim().replace(['\t', '\r', '\n'], " ")
}

fn make_observation(
    spec: &ProbeSpec,
    value: String,
    status: ProbeStatus,
    detail: Option<String>,
) -> ProbeObservation {
    ProbeObservation {
        probe: sanitize_cell(&spec.name),
        node: sanitize_cell(&spec.node),
        rule: sanitize_cell(spec.rule.as_deref().unwrap_or("")),
        source: sanitize_cell(spec.source.as_deref().unwrap_or("")),
        metric: sanitize_cell(&spec.metric),
        value,
        unit: sanitize_cell(&spec.unit),
        table: spec.table,
        status,
        detail,
    }
}

fn check_expectations(spec: &ProbeSpec, stdout: &str, first_line: &str) -> Option<String> {
    if let Some(expected) = &spec.expect_equals
        && first_line != expected.trim()
    {
        return Some(format!("expected `{expected}`, observed `{first_line}`"));
    }
    if let Some(expected) = &spec.expect_contains
        && !stdout.contains(expected.as_str())
    {
        return Some(format!("stdout did not contain expected `{expected}`"));
    }
    if let Some(forbidden) = &spec.expect_not_contains
        && stdout.contains(forbidden.as_str())
    {
        return Some(format!("stdout contained forbidden `{forbidden}`"));
    }
    if spec.expect_min.is_some() || spec.expect_max.is_some() {
        let num = match first_line.parse::<i64>() {
            Ok(n) => n,
            Err(err) => {
                return Some(format!(
                    "expected integer output for numeric bound, got `{first_line}` ({err})"
                ));
            }
        };
        if let Some(min) = spec.expect_min
            && num < min
        {
            return Some(format!("observed {num} < expect_min {min}"));
        }
        if let Some(max) = spec.expect_max
            && num > max
        {
            return Some(format!("observed {num} > expect_max {max}"));
        }
    }
    None
}

/// Upper bound on any probe timeout (1 hour) so an untrusted spec cannot overflow `Instant` into an infinite wait.
const MAX_PROBE_TIMEOUT_SECS: u64 = 3600;

/// Runs one [`ProbeSpec`] in `working_dir` with its configured timeout.
#[must_use]
pub fn run_probe(spec: &ProbeSpec, working_dir: &Path) -> ProbeObservation {
    let mut cmd = std::process::Command::new(&spec.command);
    cmd.args(&spec.args).current_dir(working_dir);
    let timeout = Duration::from_secs(spec.timeout_secs.clamp(1, MAX_PROBE_TIMEOUT_SECS));

    let end = match Processes.wait(Run::new(cmd, timeout)) {
        Ok(end) => end,
        Err(err) => {
            let status = if spec.allow_unavailable {
                ProbeStatus::Unavailable
            } else {
                ProbeStatus::Failed
            };
            return make_observation(
                spec,
                String::new(),
                status,
                Some(format!("failed to start `{}`: {err}", spec.command)),
            );
        }
    };

    let stdout = end.printed().out().to_string();
    let first_line = stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map_or_else(String::new, sanitize_cell);

    if !end.succeeded() {
        let stderr = end.printed().err().to_string();
        let status = if spec.allow_unavailable {
            ProbeStatus::Unavailable
        } else {
            ProbeStatus::Failed
        };
        return make_observation(
            spec,
            first_line,
            status,
            Some(format!("{end}: {}", stderr.trim())),
        );
    }

    if let Some(reason) = check_expectations(spec, &stdout, &first_line) {
        return make_observation(spec, first_line, ProbeStatus::Contradicted, Some(reason));
    }

    let status = if spec.has_expectation() {
        ProbeStatus::Verified
    } else {
        ProbeStatus::Measured
    };
    make_observation(spec, first_line, status, None)
}

/// Loads and runs every `*.toml` probe in `probes_dir` with working directory `working_dir`.
///
/// # Errors
/// Returns an error description if reading `probes_dir` or parsing any probe spec fails.
pub fn run_probes_dir(
    probes_dir: &Path,
    working_dir: &Path,
) -> Result<Vec<ProbeObservation>, String> {
    let specs = load_probes_dir(probes_dir)?;
    Ok(specs.iter().map(|s| run_probe(s, working_dir)).collect())
}
