//! Per-goal prover profiling and trace capture.

use std::cell::RefCell;
use std::collections::BTreeMap;

pub use fair_solve::SearchStats;

/// Telemetry for one question asked for a goal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttemptProfile {
    /// Solver pass (`"held"` or `"whole"`).
    pub pass: &'static str,
    /// What it asked: `"goal"`, or an auxiliary question of the goal's model,
    /// `"pin"`, `"inputs"` or `"deferred"`.
    pub stage: &'static str,
    /// Number of givens handed to the solver in this probe.
    pub givens: usize,
    /// One entry per `fair-solve` search (`Owing::Read` and/or `Owing::Every`).
    pub searches: Vec<SearchStats>,
}

/// Complete profile recorded for one `Prover::decide` call when profiling is active.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoalProfile {
    /// Tactic that answered the goal (`"eval"`, `"solver"`, `"progress"`, `"unwritten"`).
    pub tactic: &'static str,
    /// Total wall time for deciding the goal in microseconds.
    pub elapsed_us: u64,
    /// Cumulative lowering wall time across passes in microseconds.
    pub lowering_us: u64,
    /// Total solver work units spent across all passes, stages and owings.
    pub total_work: u64,
    /// Peak interned term count in `fair-solve::Store` across passes.
    pub store_terms: usize,
    /// Total timeline points allocated during progress checks for this goal.
    pub timeline_points: usize,
    /// Lowered givens grouped by `.fair` origin (from the final pass).
    pub givens_by_source: BTreeMap<String, usize>,
    /// Chronological list of probe attempts across passes and stages.
    pub attempts: Vec<AttemptProfile>,
    /// Readback failures/unconfirmed notes with raw solver model entity dumps.
    pub readback_issues: Vec<String>,
    /// What the goal's small values said at each size it was computed at.
    pub sizes: Vec<SizeProfile>,
}

/// What a goal's values up to one size said of it.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SizeProfile {
    /// The size.
    pub size: usize,
    /// The cases it holds at.
    pub held: usize,
    /// The cases a type or something given refuses.
    pub refused: usize,
    /// The cases it has no answer at.
    pub unread: usize,
    /// Why the first of those has none, or the type no value was found of.
    pub why: Option<String>,
    /// The steps evaluation took.
    pub steps: u64,
    /// Wall time in microseconds.
    pub elapsed_us: u64,
}

impl GoalProfile {
    /// Sum of work spent per theory across every recorded search attempt.
    #[must_use]
    pub fn work_by_theory(&self) -> (u64, u64, u64, u64, u64) {
        let (mut eq, mut ar, mut df, mut ins, mut pf) = (0, 0, 0, 0, 0);
        for attempt in &self.attempts {
            for s in &attempt.searches {
                eq += s.equality_work;
                ar += s.arith_work;
                df += s.differences_work;
                ins += s.instances_work;
                pf += s.proof_work;
            }
        }
        (eq, ar, df, ins, pf)
    }

    /// Aggregate axiom counts across every recorded search attempt.
    #[must_use]
    pub fn axioms_total(&self) -> BTreeMap<&'static str, u32> {
        let mut out = BTreeMap::new();
        for attempt in &self.attempts {
            for s in &attempt.searches {
                for (&kind, &count) in &s.axioms {
                    *out.entry(kind).or_insert(0) += count;
                }
            }
        }
        out
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<GoalProfile>> = const { RefCell::new(None) };
}

/// Runs `f` with an active per-goal profile collector on this thread and returns
/// the collected [`GoalProfile`].
pub(crate) fn collect<R>(f: impl FnOnce() -> R) -> (R, GoalProfile) {
    let started = std::time::Instant::now();
    let prev = ACTIVE.with(|slot| slot.borrow_mut().replace(GoalProfile::default()));
    let out = f();
    let mut profile = ACTIVE.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), prev));
    let mut profile = profile.take().unwrap_or_default();
    profile.elapsed_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    profile.total_work = profile
        .attempts
        .iter()
        .flat_map(|a| a.searches.iter())
        .map(|s| s.work_spent)
        .sum();
    (out, profile)
}

/// Whether profiling is currently active on this thread.
pub(crate) fn is_active() -> bool {
    ACTIVE.with(|slot| slot.borrow().is_some())
}

/// Runs `f` with any active goal profile temporarily paused so auxiliary
/// verification work does not pollute the enclosing goal's telemetry.
pub(crate) fn pause<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(Option<GoalProfile>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            ACTIVE.with(|slot| *slot.borrow_mut() = prev);
        }
    }
    let _guard = Restore(ACTIVE.with(|slot| slot.borrow_mut().take()));
    f()
}

/// Records the tactic that handled the goal.
pub(crate) fn set_tactic(tactic: &'static str) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.tactic = tactic;
        }
    });
}

/// Records what the goal's values up to one size said of it.
pub(crate) fn record_size(size: SizeProfile) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.sizes.push(size);
        }
    });
}

/// Records lowering time, store term count, and givens breakdown for a solver pass.
pub(crate) fn record_lowering(
    lowering_us: u64,
    store_terms: usize,
    givens_by_source: BTreeMap<String, usize>,
) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.lowering_us = p.lowering_us.saturating_add(lowering_us);
            p.store_terms = p.store_terms.max(store_terms);
            p.givens_by_source = givens_by_source;
        }
    });
}

/// Records one probe attempt (pass, stage, givens count, and solver search stats).
pub(crate) fn record_attempt(attempt: AttemptProfile) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.attempts.push(attempt);
        }
    });
}

/// Records a readback failure or unconfirmed note alongside raw model values.
pub(crate) fn record_readback_issue(note: String) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.readback_issues.push(note);
        }
    });
}

/// Records timeline points allocated by a progress check for the active goal.
pub(crate) fn record_timeline_points(points: usize) {
    ACTIVE.with(|slot| {
        if let Some(p) = &mut *slot.borrow_mut() {
            p.timeline_points = p.timeline_points.saturating_add(points);
        }
    });
}
