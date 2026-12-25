//! Integration tests for `fair-solve` E-matching late laws and arithmetic invariants.

use fair_lang_base::Rational;
use fair_solve::{
    Answer, BoolS, DEFAULT_BUDGET, Engine, Error, IntS, NotBuilt, Sort, Stated, TimeUnit,
    Unanswered, Unfolds, Unknown,
};

#[derive(Debug)]
struct TestErr(String);

impl std::fmt::Display for TestErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl From<Error> for TestErr {
    fn from(e: Error) -> Self {
        todo!()
    }
}

impl From<NotBuilt> for TestErr {
    fn from(e: NotBuilt) -> Self {
        todo!()
    }
}

impl From<Unknown> for TestErr {
    fn from(e: Unknown) -> Self {
        todo!()
    }
}

impl From<Unanswered> for TestErr {
    fn from(e: Unanswered) -> Self {
        todo!()
    }
}

#[test]
fn late_watched_forall_law_matches_earlier_terms() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn time_unit_and_basic_proving_and_refutation_invariants() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn incremental_question_preserves_unsat_core_and_shared_budget() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn multi_pattern_semi_naive_ematching_joins_late_arriving_terms() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn make_constructor_disjointness_and_injectivity() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn set_algebra_and_literal_size_rewrites() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn sort_universe_positive_instantiation_soundness() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn nested_sort_universe_instantiates_outer_universe() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn data_extensionality_never_collapses_seq_fields_or_nested_data() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn lowering_respects_work_budget_instead_of_running_unbounded() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn congruence_cascade_deduplicates_due_work_and_proves_cleanly() -> Result<(), TestErr> {
    todo!()
}

#[test]
fn mid_lowering_step_cap_abort_rebuilds_cleanly_without_unsound_refutation() -> Result<(), TestErr>
{
    todo!()
}
