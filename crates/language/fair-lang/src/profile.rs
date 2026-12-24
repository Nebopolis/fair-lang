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
    let mut out = String::new();
    write_summary(rows, limits, &mut out);
    let mut ranked: Vec<&ProfileRow> = rows
        .iter()
        .filter(|row| {
            !opts.undecided
                || matches!(
                    row.became.outcome(),
                    RowOutcome::Undecided(_) | RowOutcome::Faulted
                )
        })
        .collect();
    ranked.sort_by(|a, b| {
        let (wa, pa, ta) = row_cost(a);
        let (wb, pb, tb) = row_cost(b);
        wb.cmp(&wa)
            .then_with(|| pb.cmp(&pa))
            .then_with(|| tb.cmp(&ta))
    });
    let limit = if opts.all {
        ranked.len()
    } else {
        opts.top.min(ranked.len())
    };
    let force_details = filter.is_some() && ranked.len() <= 15;
    let _ = writeln!(out, "\nranked goals (showing {limit} of {}):", ranked.len());
    for row in ranked.into_iter().take(limit) {
        write_row(row, opts.min_ms, force_details, &mut out);
    }
    if out.ends_with('\n') {
        out.pop();
    }
    out
}

fn row_cost(row: &ProfileRow) -> (u64, usize, u64) {
    row.profile.as_ref().map_or((0, 0, 0), |prof| {
        (prof.total_work, prof.timeline_points, prof.elapsed_us)
    })
}

fn fmt_ms(us: u64) -> String {
    format!("{}.{}", us / 1000, (us % 1000) / 100)
}

fn write_summary(rows: &[ProfileRow], limits: ProverLimits, out: &mut String) {
    let mut verdicts: BTreeMap<String, usize> = BTreeMap::new();
    let mut tactics: BTreeMap<&str, usize> = BTreeMap::new();
    let mut axioms: BTreeMap<&'static str, u64> = BTreeMap::new();
    let (mut total_us, mut total_lower_us, mut total_work) = (0u64, 0u64, 0u64);
    let (mut eq_w, mut ar_w, mut df_w, mut ins_w, mut pf_w) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut attempts_total, mut searches_total, mut timeline_total) = (0usize, 0usize, 0usize);
    for row in rows {
        *verdicts.entry(row.became.to_string()).or_insert(0) += 1;
        if let Some(prof) = &row.profile {
            *tactics.entry(prof.tactic).or_insert(0) += 1;
            total_us += prof.elapsed_us;
            total_lower_us += prof.lowering_us;
            total_work += prof.total_work;
            timeline_total = timeline_total.saturating_add(prof.timeline_points);
            let (eq, arith, diff, inst, proof) = prof.work_by_theory();
            eq_w += eq;
            ar_w += arith;
            df_w += diff;
            ins_w += inst;
            pf_w += proof;
            attempts_total += prof.attempts.len();
            searches_total += prof
                .attempts
                .iter()
                .map(|attempt| attempt.searches.len())
                .sum::<usize>();
            for (kind, count) in prof.axioms_total() {
                *axioms.entry(kind).or_insert(0) += u64::from(count);
            }
        }
    }
    let _ = write!(
        out,
        "summary: {} goals | {} ms total ({} ms lowering) | {} work | {} attempts / {} searches",
        rows.len(),
        fmt_ms(total_us),
        fmt_ms(total_lower_us),
        total_work,
        attempts_total,
        searches_total
    );
    if timeline_total > 0 {
        let _ = write!(out, " | {timeline_total} timeline pts");
    }
    out.push('\n');
    if !limits.is_default() {
        let _ = writeln!(
            out,
            "limits: work_limit={} (default {}), timeline_limit={} (default {})",
            limits.work_budget(),
            ProverLimits::DEFAULT_WORK_BUDGET,
            limits.timeline_points(),
            ProverLimits::DEFAULT_TIMELINE_POINTS
        );
    }
    let v_str: Vec<String> = verdicts.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let t_str: Vec<String> = tactics.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let _ = writeln!(
        out,
        "verdicts: {} | tactics: {}",
        v_str.join(", "),
        t_str.join(", ")
    );
    let _ = writeln!(
        out,
        "theory work: equality={eq_w}, arith={ar_w}, diff={df_w}, instances={ins_w}, proof={pf_w}"
    );
    let mut top_ax: Vec<(&str, u64)> = axioms.into_iter().collect();
    top_ax.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    let ax_str: Vec<String> = top_ax
        .into_iter()
        .take(10)
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if !ax_str.is_empty() {
        let _ = writeln!(out, "top axioms: {}", ax_str.join(", "));
    }
}

fn write_row(row: &ProfileRow, min_ms: u64, force_details: bool, out: &mut String) {
    let label = row
        .name
        .as_ref()
        .map_or_else(|| row.at.to_string(), |name| format!("{name} ({})", row.at));
    let Some(goal_prof) = &row.profile else {
        let _ = writeln!(out, "- [{}] {label}", row.became);
        return;
    };
    let search_count: usize = goal_prof.attempts.iter().map(|a| a.searches.len()).sum();
    let _ = write!(
        out,
        "- [{}] {label} | {} ms (lower {} ms) | work={} | terms={} | {}/{} att/srch",
        row.became,
        fmt_ms(goal_prof.elapsed_us),
        fmt_ms(goal_prof.lowering_us),
        goal_prof.total_work,
        goal_prof.store_terms,
        goal_prof.attempts.len(),
        search_count,
    );
    if goal_prof.timeline_points > 0 {
        let _ = write!(out, " | timeline_pts={}", goal_prof.timeline_points);
    }
    let _ = writeln!(out, " | {}", goal_prof.tactic);
    if let Some(step) = &row.step {
        let _ = writeln!(out, "    step: {step}");
    }
    let show_detail = force_details
        || matches!(
            row.became.outcome(),
            RowOutcome::Undecided(_) | RowOutcome::Faulted | RowOutcome::Breaks
        )
        || goal_prof.elapsed_us >= min_ms.saturating_mul(1000);
    if !show_detail {
        return;
    }
    if matches!(
        row.became.outcome(),
        RowOutcome::Undecided(_) | RowOutcome::Faulted | RowOutcome::Breaks
    ) && let Some(msg) = &row.message
    {
        let _ = writeln!(out, "    verdict: {msg}");
    }
    let (eq, arith, diff, inst, proof) = goal_prof.work_by_theory();
    if goal_prof.total_work > 0 {
        let _ = writeln!(
            out,
            "    theory work: eq={eq} arith={arith} diff={diff} inst={inst} proof={proof}"
        );
    }
    let mut srcs: Vec<(&String, &usize)> = goal_prof.givens_by_source.iter().collect();
    srcs.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    let src_str: Vec<String> = srcs
        .into_iter()
        .take(8)
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if !src_str.is_empty() {
        let _ = writeln!(out, "    givens: {}", src_str.join(", "));
    }
    write_attempt_searches(goal_prof, out);
    for one in &goal_prof.sizes {
        let why = (one.why.as_ref()).map_or_else(String::new, |why| format!(" [{why}]"));
        let _ = writeln!(
            out,
            "    size {}: held={} refused={} unread={} steps={} | {} ms{why}",
            one.size,
            one.held,
            one.refused,
            one.unread,
            one.steps,
            fmt_ms(one.elapsed_us),
        );
    }
    for note in &goal_prof.readback_issues {
        let _ = writeln!(out, "    readback: {note}");
    }
}

fn write_attempt_searches(prof: &fair_check::GoalProfile, out: &mut String) {
    for att in &prof.attempts {
        for search in &att.searches {
            let mut ax: Vec<(&str, u32)> = search.axioms.iter().map(|(&k, &v)| (k, v)).collect();
            ax.sort_by_key(|entry| std::cmp::Reverse(entry.1));
            let ax_top: Vec<String> = ax
                .into_iter()
                .take(5)
                .map(|(k, v)| format!("{k}:{v}"))
                .collect();
            let sat_us = search
                .elapsed_us
                .saturating_sub(search.step_us)
                .saturating_sub(search.model_us)
                .saturating_sub(search.computed_us)
                .saturating_sub(search.lower_us);
            let phases = if search.elapsed_us >= 10_000 {
                format!(
                    " phases[sat={}ms step={}ms model={}ms comp={}ms low={}ms]",
                    fmt_ms(sat_us),
                    fmt_ms(search.step_us),
                    fmt_ms(search.model_us),
                    fmt_ms(search.computed_us),
                    fmt_ms(search.lower_us),
                )
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                "    attempt pass={} stage={} owing={} givens={} -> {} | {}ms{phases} work={}/{} runs={} rnds={} conf={} woke={} held={} lits={} E={} F={} ite={} [{}]",
                att.pass,
                att.stage,
                search.owing,
                att.givens,
                search.outcome,
                fmt_ms(search.elapsed_us),
                search.work_spent,
                search.budget_start,
                search.sat_runs,
                search.rounds,
                search.theory_conflicts,
                search.woken_parts,
                search.held_entered,
                search.lits_created,
                search.everys,
                search.foralls,
                search.ites,
                ax_top.join(",")
            );
        }
    }
}
