//! Text formatting for `design profile` reports.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use fair_check::RowOutcome;

use crate::ProverLimits;
use crate::found::ProfileRow;

/// Options controlling how a profile report is ranked and detailed.
pub(crate) struct ProfileOptions {
    pub(crate) top: usize,
    pub(crate) all: bool,
    pub(crate) undecided: bool,
    pub(crate) min_ms: u64,
}

/// Formats profiled goals into the human-readable report printed by `design profile`.
pub(crate) fn render(
    rows: &[ProfileRow],
    filter: Option<&str>,
    opts: &ProfileOptions,
    limits: ProverLimits,
) -> String {
    todo!()
}

fn row_cost(row: &ProfileRow) -> (u64, usize, u64) {
    todo!()
}

fn fmt_ms(us: u64) -> String {
    todo!()
}

fn write_summary(rows: &[ProfileRow], limits: ProverLimits, out: &mut String) {
    todo!()
}

fn write_row(row: &ProfileRow, min_ms: u64, force_details: bool, out: &mut String) {
    todo!()
}

fn write_attempt_searches(prof: &fair_check::GoalProfile, out: &mut String) {
    todo!()
}
