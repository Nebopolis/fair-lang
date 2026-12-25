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
        self.expect_equals.is_some()
            || self.expect_contains.is_some()
            || self.expect_not_contains.is_some()
            || self.expect_min.is_some()
            || self.expect_max.is_some()
    }

    /// Whether this probe covers the design node path `target` via its `node` or `rule` field.
    #[must_use]
    pub fn covers(&self, target: &str) -> bool {
        self.node == target || self.rule.as_deref() == Some(target)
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
        self.uncovered.is_empty()
    }

    /// Total number of observed design nodes audited.
    #[must_use]
    pub fn total(&self) -> usize {
        self.covered.len() + self.uncovered.len()
    }
}

/// Computes probe coverage for the observed design node paths `observed` against `specs`.
#[must_use]
pub fn probe_coverage(observed: &[String], specs: &[ProbeSpec]) -> ProbeCoverage {
    let mut covered = Vec::new();
    let mut uncovered = Vec::new();
    for path in observed {
        if specs.iter().any(|spec| spec.covers(path)) {
            covered.push(path.clone());
        } else {
            uncovered.push(path.clone());
        }
    }
    ProbeCoverage { covered, uncovered }
}

const fn default_timeout_secs() -> u64 {
    10
}

/// Reads every `*.toml` probe specification under `dir` in sorted path order.
///
/// # Errors
/// Returns an error description if reading `dir` or parsing any `.toml` spec fails.
pub fn load_probes_dir(dir: &Path) -> Result<Vec<ProbeSpec>, String> {
    let mut files: Vec<_> = Disk::files_under(dir, |_| false)
        .map_err(|err| format!("failed to list probes in `{}`: {err}", dir.display()))?
        .into_iter()
        .filter(|rel| rel.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    files.sort();

    let mut specs = Vec::with_capacity(files.len());
    for full in files {
        let read = Disk::read::<Toml<ProbeSpec>>(&full)
            .map_err(|err| format!("failed to read `{}`: {err}", full.display()))?;
        let Some(Toml(spec)) = read
            .present()
            .map_err(|fault| format!("invalid probe spec `{}`: {fault}", full.display()))?
        else {
            continue;
        };
        specs.push(spec);
    }
    Ok(specs)
}

#[cfg(test)]
mod tests {
    use super::{ProbeSpec, ProbeTable, probe_coverage};

    #[test]
    fn probe_coverage_matches_node_and_rule_fields() {
        let spec = |name: &str, node: &str, rule: Option<&str>| ProbeSpec {
            name: name.to_owned(),
            node: node.to_owned(),
            rule: rule.map(str::to_owned),
            source: None,
            metric: "m".to_owned(),
            unit: String::new(),
            table: ProbeTable::Probes,
            command: "true".to_owned(),
            args: Vec::new(),
            expect_equals: None,
            expect_contains: None,
            expect_not_contains: None,
            expect_min: None,
            expect_max: None,
            allow_unavailable: false,
            timeout_secs: 5,
        };
        let specs = vec![
            spec("p1", "claude_code.mcp_server_at_session_end", None),
            spec(
                "p2",
                "claude_code.claude_code",
                Some("claude_code.r_bg_trust"),
            ),
        ];
        let observed = vec![
            "claude_code.mcp_server_at_session_end".to_owned(),
            "claude_code.r_bg_trust".to_owned(),
            "claude_code.session_keeps_model".to_owned(),
        ];
        let cov = probe_coverage(&observed, &specs);
        assert_eq!(cov.total(), 3);
        assert_eq!(
            cov.covered,
            vec![
                "claude_code.mcp_server_at_session_end",
                "claude_code.r_bg_trust",
            ]
        );
        assert_eq!(cov.uncovered, vec!["claude_code.session_keeps_model"]);
        assert!(!cov.is_complete());
    }
}
