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
        match self {
            TableError::VersionMismatch { expected, found } => {
                write!(f, "expected version header `{expected}`, found `{found}`")
            }
            TableError::MalformedRow { line, row } => {
                write!(f, "malformed table row at line {line}: `{row}`")
            }
            TableError::Io(msg) => f.write_str(msg),
        }
    }
}

struct PlainText(String);

impl Format for PlainText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PlainText, Fault> {
        Ok(PlainText(raw.text()?.to_owned()))
    }
}

struct RawText<'a>(&'a str);

impl Print for RawText<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        to.write_all(self.0.as_bytes())
    }
}

/// Reads the design's `meta/probes.tsv`, enforcing exact-match `# fair-probes 1`.
///
/// # Errors
/// Returns [`TableError`] on version mismatch, malformed row, or read error.
pub fn read_probes_table(path: &Path) -> Result<Vec<ProbeRow>, TableError> {
    let Some(PlainText(text)) = Disk::read::<PlainText>(path)
        .map_err(|err| TableError::Io(err.to_string()))?
        .present()
        .map_err(|fault| TableError::Io(fault.to_string()))?
    else {
        return Ok(Vec::new());
    };
    let expected = format!("# fair-probes {PROBES_VERSION}");
    let mut lines = text.lines().enumerate();
    let first = lines.next().map_or("", |(_, l)| l.trim());
    if first != expected {
        return Err(TableError::VersionMismatch {
            expected,
            found: first.to_owned(),
        });
    }
    let mut rows = Vec::new();
    let mut header_seen = false;
    for (idx, raw) in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !header_seen {
            header_seen = true;
            if trimmed.starts_with("probe\t") {
                continue;
            }
        }
        let cols: Vec<&str> = raw.split('\t').collect();
        if cols.len() < 6 {
            return Err(TableError::MalformedRow {
                line: idx + 1,
                row: raw.to_owned(),
            });
        }
        rows.push(ProbeRow {
            probe: cols[0].to_owned(),
            node: cols[1].to_owned(),
            metric: cols[2].to_owned(),
            value: cols[3].to_owned(),
            unit: cols[4].to_owned(),
            status: cols[5].to_owned(),
            rule: cols.get(6).copied().unwrap_or("").to_owned(),
            source: cols.get(7).copied().unwrap_or("").to_owned(),
        });
    }
    Ok(rows)
}

/// Atomically writes the design's `meta/probes.tsv` with its `# fair-probes 1` header.
///
/// # Errors
/// Returns [`TableError::Io`] if writing fails.
pub fn write_probes_table(path: &Path, rows: &[ProbeRow]) -> Result<(), TableError> {
    let mut out = format!(
        "# fair-probes {PROBES_VERSION}\nprobe\tnode\tmetric\tvalue\tunit\tstatus\trule\tsource\n"
    );
    for row in rows {
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.probe, row.node, row.metric, row.value, row.unit, row.status, row.rule, row.source
        );
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        Disk::make_dir(parent).map_err(|err| TableError::Io(err.to_string()))?;
    }
    path.write_whole(&RawText(&out))
        .map_err(|err| TableError::Io(err.to_string()))
}

/// Reads the design's `meta/sizes.tsv`, enforcing exact-match `# fair-sizes 1`.
///
/// # Errors
/// Returns [`TableError`] on version mismatch, malformed row, or read error.
pub fn read_sizes_table(path: &Path) -> Result<Vec<SizeRow>, TableError> {
    let Some(PlainText(text)) = Disk::read::<PlainText>(path)
        .map_err(|err| TableError::Io(err.to_string()))?
        .present()
        .map_err(|fault| TableError::Io(fault.to_string()))?
    else {
        return Ok(Vec::new());
    };
    let expected = format!("# fair-sizes {SIZES_VERSION}");
    let mut lines = text.lines().enumerate();
    let first = lines.next().map_or("", |(_, l)| l.trim());
    if first != expected {
        return Err(TableError::VersionMismatch {
            expected,
            found: first.to_owned(),
        });
    }
    let mut rows = Vec::new();
    let mut header_seen = false;
    for (idx, raw) in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !header_seen {
            header_seen = true;
            if trimmed.starts_with("entity\t") {
                continue;
            }
        }
        let cols: Vec<&str> = raw.split('\t').collect();
        if cols.len() < 3 {
            return Err(TableError::MalformedRow {
                line: idx + 1,
                row: raw.to_owned(),
            });
        }
        rows.push(SizeRow {
            entity: cols[0].to_owned(),
            count: cols[1].to_owned(),
            source: cols[2].to_owned(),
        });
    }
    Ok(rows)
}

/// Atomically writes the design's `meta/sizes.tsv` with its `# fair-sizes 1` header.
///
/// # Errors
/// Returns [`TableError::Io`] if writing fails.
pub fn write_sizes_table(path: &Path, rows: &[SizeRow]) -> Result<(), TableError> {
    let mut out = format!("# fair-sizes {SIZES_VERSION}\nentity\tcount\tsource\n");
    for row in rows {
        let _ = writeln!(out, "{}\t{}\t{}", row.entity, row.count, row.source);
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        Disk::make_dir(parent).map_err(|err| TableError::Io(err.to_string()))?;
    }
    path.write_whole(&RawText(&out))
        .map_err(|err| TableError::Io(err.to_string()))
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
    let meta = design_dir.join("meta");
    let probes_path = meta.join("probes.tsv");
    let sizes_path = meta.join("sizes.tsv");

    // Validate existing table headers first (exact-match version policy).
    let _ = read_probes_table(&probes_path)?;
    let _ = read_sizes_table(&sizes_path)?;

    let mut probe_rows = Vec::new();
    let mut size_rows = Vec::new();
    for obs in observations {
        match obs.table {
            ProbeTable::Probes => probe_rows.push(ProbeRow {
                probe: obs.probe.clone(),
                node: obs.node.clone(),
                metric: obs.metric.clone(),
                value: obs.value.clone(),
                unit: obs.unit.clone(),
                status: obs.status.as_str().to_owned(),
                rule: obs.rule.clone(),
                source: obs.source.clone(),
            }),
            ProbeTable::Sizes => size_rows.push(SizeRow {
                entity: obs.node.clone(),
                count: obs.value.clone(),
                source: obs.probe.clone(),
            }),
        }
    }

    if !probe_rows.is_empty() {
        write_probes_table(&probes_path, &probe_rows)?;
    }
    if !size_rows.is_empty() {
        write_sizes_table(&sizes_path, &size_rows)?;
    }
    Ok((probe_rows.len(), size_rows.len()))
}

#[cfg(test)]
mod tests {
    use super::super::runner::{ProbeStatus, run_probes_dir};
    use super::*;
    use fair_os::Scratch;

    #[test]
    fn runs_probes_carries_back_to_meta_tables_and_enforces_exact_version() {
        let dir = Scratch::new().unwrap_or_else(|_| unreachable!());
        let probes_dir = dir.path().join("probes");
        let design_dir = dir.path().join("design");
        Disk::make_dir(&probes_dir).unwrap_or_else(|_| unreachable!());

        probes_dir
            .join("01_config.toml")
            .write_whole(&RawText(
                "name = \"claude_json_exists\"\n\
                 node = \"claude.claude_code\"\n\
                 metric = \"config_format\"\n\
                 unit = \"text\"\n\
                 table = \"probes\"\n\
                 command = \"echo\"\n\
                 args = [\"json-v2\"]\n\
                 expect_contains = \"json\"\n",
            ))
            .unwrap_or_else(|_| unreachable!());
        probes_dir
            .join("02_sizes.toml")
            .write_whole(&RawText(
                "name = \"login_count\"\n\
                 node = \"service.records.login_record\"\n\
                 metric = \"rows\"\n\
                 table = \"sizes\"\n\
                 command = \"echo\"\n\
                 args = [\"4\"]\n",
            ))
            .unwrap_or_else(|_| unreachable!());

        let obs = run_probes_dir(&probes_dir, dir.path()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(obs.len(), 2);
        assert_eq!(obs[0].status, ProbeStatus::Verified);
        assert_eq!(obs[0].value, "json-v2");
        assert_eq!(obs[1].status, ProbeStatus::Measured);
        assert_eq!(obs[1].value, "4");

        let (p_count, s_count) =
            carry_back_observations(&design_dir, &obs).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((p_count, s_count), (1, 1));

        let read_p = read_probes_table(&design_dir.join("meta/probes.tsv"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(read_p.len(), 1);
        assert_eq!(read_p[0].value, "json-v2");

        let read_s =
            read_sizes_table(&design_dir.join("meta/sizes.tsv")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(read_s.len(), 1);
        assert_eq!(read_s[0].count, "4");

        // Exact-match version mismatch must error loudly.
        design_dir
            .join("meta/probes.tsv")
            .write_whole(&RawText(
                "# fair-probes 2\nprobe\tnode\tmetric\tvalue\tunit\tstatus\n",
            ))
            .unwrap_or_else(|_| unreachable!());
        let err = read_probes_table(&design_dir.join("meta/probes.tsv"));
        assert!(matches!(err, Err(TableError::VersionMismatch { .. })));
    }
}
