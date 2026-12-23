//! Per-search solver telemetry for profiling and tracing prover performance.

use std::collections::BTreeMap;

/// Telemetry collected for one `fair-solve` search when profiling is enabled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchStats {
    /// Which owing mode ran (`"read"` or `"every"`).
    pub owing: &'static str,
    /// How the search ended (`"proved"`, `"model"`, or the unanswered reason).
    pub outcome: String,
    /// Wall time spent in this search in microseconds.
    pub elapsed_us: u64,
    /// Wall time spent in theory `partial_check` and `settle` (microseconds).
    pub step_us: u64,
    /// Wall time spent in `Valuation::read` (microseconds).
    pub model_us: u64,
    /// Wall time spent in `needed` and `computed.differs` (microseconds).
    pub computed_us: u64,
    /// Wall time spent lowering clauses, axioms, woken parts, and held defs (microseconds).
    pub lower_us: u64,
    /// Initial work budget allocated to this search.
    pub budget_start: u64,
    /// Total work units consumed by theories and proof checking.
    pub work_spent: u64,
    /// Work units attributed to `Equality`.
    pub equality_work: u64,
    /// Work units attributed to `Arith`.
    pub arith_work: u64,
    /// Work units attributed to `Differences`.
    pub differences_work: u64,
    /// Work units attributed to `Instances` (quantified laws).
    pub instances_work: u64,
    /// Work units attributed to proof checking.
    pub proof_work: u64,
    /// Number of `batsat` solver invocations.
    pub sat_runs: u32,
    /// Number of theory conflicts raised during SAT search.
    pub theory_conflicts: u32,
    /// Number of model-refinement rounds (`against`).
    pub rounds: u32,
    /// Number of waiting implication/choice parts entered.
    pub woken_parts: u32,
    /// Number of held definitions entered.
    pub held_entered: u32,
    /// Number of theory give-ups recorded.
    pub give_ups: u32,
    /// Number of boolean literals lowered into `QuestionTree`.
    pub lits_created: u32,
    /// Number of valued atoms in `QuestionTree`.
    pub atoms: u32,
    /// Number of `Every` leaves lowered into `QuestionTree`.
    pub everys: u32,
    /// Number of `Forall` leaves lowered into `QuestionTree`.
    pub foralls: u32,
    /// Number of `Ite` nodes entered in `QuestionTree`.
    pub ites: u32,
    /// Count of stated axioms by schema kind.
    pub axioms: BTreeMap<&'static str, u32>,
}

/// Compact trace captured when a `fair-solve` search ends unanswered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchTrace {
    /// Which owing mode ran (`"read"` or `"every"`).
    pub owing: &'static str,
    /// Work budget allocated to the halted search.
    pub budget_start: u64,
    /// Work units spent by the halted search.
    pub work_spent: u64,
    /// Work units attributed to `Equality`.
    pub equality_work: u64,
    /// Work units attributed to `Arith`.
    pub arith_work: u64,
    /// Work units attributed to `Differences`.
    pub differences_work: u64,
    /// Work units attributed to `Instances` (quantified laws).
    pub instances_work: u64,
    /// Work units attributed to proof checking.
    pub proof_work: u64,
    /// Number of `batsat` solver invocations.
    pub sat_runs: u32,
    /// Number of model-refinement rounds (`against`).
    pub rounds: u32,
    /// Number of theory conflicts raised during SAT search.
    pub theory_conflicts: u32,
    /// Number of waiting implication/choice parts entered.
    pub woken_parts: u32,
    /// Number of held definitions entered.
    pub held_entered: u32,
    /// Number of theory give-ups recorded.
    pub give_ups: u32,
    /// Number of givens handed to this search.
    pub givens: usize,
    /// Number of boolean literals lowered into `QuestionTree`.
    pub lits_created: u32,
    /// Number of `Every` leaves lowered into `QuestionTree`.
    pub everys: u32,
    /// Number of `Forall` leaves lowered into `QuestionTree`.
    pub foralls: u32,
    /// Number of `Ite` nodes entered in `QuestionTree`.
    pub ites: u32,
}

impl SearchTrace {
    /// Name and work units of the theory or proof checker that consumed the most work, if any.
    #[must_use]
    pub fn dominant_theory(&self) -> Option<(&'static str, u64)> {
        [
            ("equality", self.equality_work),
            ("arith", self.arith_work),
            ("diff", self.differences_work),
            ("instances", self.instances_work),
            ("proof", self.proof_work),
        ]
        .into_iter()
        .max_by_key(|(_, work)| *work)
        .filter(|(_, work)| *work > 0)
    }
}
