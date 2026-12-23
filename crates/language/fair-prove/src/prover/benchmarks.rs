//! Prover idiom benchmark suite (Pillar 4): exercises real `.fair` modeling
//! idioms with explicit verdict, work-unit, and wall-time ceilings, dumping the
//! full [`crate::GoalProfile`] on any regression.

use std::fmt::Write as _;

use fair_deliver::fixture;
use fair_sema::model::declared::kind;

use crate::{Decision, Goal, GoalProfile, Holds, Meets, Prover};

/// Formats a compact profiler dump when a benchmark exceeds its budget or
/// returns an unexpected verdict.
fn format_profile(label: &str, decision: Decision, profile: Option<&GoalProfile>) -> String {
    let Some(p) = profile else {
        return format!("{label}: decision={decision:?} (no profile recorded)");
    };
    let (eq, ar, df, ins, pf) = p.work_by_theory();
    let mut out = format!(
        "{label}: decision={decision:?} elapsed={}.{}ms lower={}.{}ms work={} terms={} tactic={} \
         theory[eq={eq} arith={ar} diff={df} inst={ins} proof={pf}] givens={:?}",
        p.elapsed_us / 1000,
        (p.elapsed_us % 1000) / 100,
        p.lowering_us / 1000,
        (p.lowering_us % 1000) / 100,
        p.total_work,
        p.store_terms,
        p.tactic,
        p.givens_by_source,
    );
    for a in &p.attempts {
        for s in &a.searches {
            let _ = write!(
                out,
                "\n  attempt pass={} stage={} owing={} givens={} -> {} work={}/{} runs={} rnds={} conf={} held={} E={} ite={}",
                a.pass,
                a.stage,
                s.owing,
                a.givens,
                s.outcome,
                s.work_spent,
                s.budget_start,
                s.sat_runs,
                s.rounds,
                s.theory_conflicts,
                s.held_entered,
                s.everys,
                s.ites,
            );
        }
    }
    out
}

/// Checks every rule named in `expected` against its expected verdict, work
/// ceiling, and wall-time ceiling (ms).
fn check_rules(text: &str, expected: &[(&str, Decision, u64, u64)]) {
    let design = fixture::design(&[("a/bench.fair", text)]);
    let prover = Prover::profiling(&design.interpreted);
    let symbols = design.model().signed().names().symbols();
    for &(rule_name, want, max_work, max_ms) in expected {
        let rule = design
            .model()
            .declared_by_design::<kind::Rule>()
            .find(|r| symbols.path(r.sym()).to_string().ends_with(rule_name))
            .unwrap_or_else(|| panic!("missing rule `{rule_name}`"));
        let decided = prover
            .decide(Goal::from(Holds { rule }))
            .unwrap_or_else(|err| panic!("rule `{rule_name}` faulted: {err:?}"));
        let profile = decided.profile();
        let report = format_profile(rule_name, decided.decision(), profile);
        assert_eq!(decided.decision(), want, "unexpected verdict:\n{report}");
        let p = profile.expect("profiling prover records profile");
        assert!(
            p.total_work <= max_work,
            "work regression (cap {max_work}):\n{report}"
        );
        assert!(
            p.elapsed_us <= max_ms * 1000,
            "wall-time regression (cap {max_ms}ms):\n{report}"
        );
    }
}

/// Checks every refinement obligation (`Meets`) across `text` holds within the
/// given work and wall-time ceilings.
fn check_obligations(text: &str, min_count: usize, max_work_each: u64, max_ms_each: u64) {
    let design = fixture::design(&[("a/bench.fair", text)]);
    let prover = Prover::profiling(&design.interpreted);
    let mut checked = 0usize;
    for obligation in design.model().obligations() {
        let decided = prover
            .decide(Goal::from(Meets { obligation }))
            .unwrap_or_else(|err| panic!("obligation #{checked} faulted: {err:?}"));
        let label = format!("obligation#{checked}");
        let profile = decided.profile();
        let report = format_profile(&label, decided.decision(), profile);
        assert_eq!(
            decided.decision(),
            Decision::Holds,
            "obligation did not hold:\n{report}"
        );
        let p = profile.expect("profiling prover records profile");
        assert!(
            p.total_work <= max_work_each,
            "work regression (cap {max_work_each}):\n{report}"
        );
        assert!(
            p.elapsed_us <= max_ms_each * 1000,
            "wall-time regression (cap {max_ms_each}ms):\n{report}"
        );
        checked += 1;
    }
    assert!(
        checked >= min_count,
        "expected at least {min_count} obligations, saw {checked}"
    );
}

#[test]
fn idiom_three_way_set_merge_unique_keys() {
    // Models field-nested UniqueRows preservation (like TiesMeeting::standing)
    // alongside nested collection string refinements that must defer cleanly.
    let text = "\
# fair
type KeyText = text where length(self) = 8
record Key { id: KeyText, tag: int }
record Row { key: Key, val: int }
fn unique_keys(rows: set[Row]) → bool = ∀ a, b ∈ rows · a.key = b.key ⇒ a = b
type UniqueRows = set[Row] where unique_keys(self)
record Table { entries: set[Row] } where unique_keys(entries)
record Edit { added: set[Row], stamped: set[Row] } where unique_keys(added ∪ stamped)
record Meeting { merged: Table, theirs: Edit, conflict: set[Key] }
fn pick_theirs(m: Meeting) → UniqueRows = (
  (each r ∈ m.merged.entries where r.key ∉ m.conflict · r)
  ∪ (each r ∈ m.theirs.added ∪ m.theirs.stamped where r.key ∈ m.conflict · r)
)
";
    check_obligations(text, 1, 2_000_000, 3_000);
}

#[test]
fn idiom_multi_step_fixpoint_pruning() {
    // Exercises flat finite-superset set comprehensions without nested ite chains.
    let text = "\
# fair
use std.sets
record Move { from: int, to: int }
fn prune_once(acc: set[Move], existing: set[int]) → set[Move] = (
  each m ∈ acc where m.to ∉ existing ∨ (∃ next ∈ acc · next.from = m.to) · m
)
fn prune_fixpoint(fuel: list[Move], acc: set[Move], existing: set[int]) → set[Move]
  | [], @cur, _ → cur
  | [_, ...@rest], @cur, @ex → prune_fixpoint(rest, prune_once(cur, ex), ex)
fn move_fixpoint(eligible: list[Move], existing: set[int]) → set[Move] = (
  prune_fixpoint(eligible, sets.set_of(eligible), existing)
)
rule r_cycle_kept_with_blocked must then (
  ∀ a, b, c, d ∈ int
  · (
    sets.distinct([a, b, c, d])
    ⇒ (
      move_fixpoint(
        [Move { from = a, to = b }, Move { from = b, to = a }, Move { from = c, to = d }],
        { a, b, c, d }
      )
      = { Move { from = a, to = b }, Move { from = b, to = a } }
    )
  )
)
";
    check_rules(
        text,
        &[("r_cycle_kept_with_blocked", Decision::Holds, 500_000, 3_000)],
    );
}

#[test]
fn idiom_positive_over_sort_contract_lookup() {
    // Exercises sound positive `∀ x ∈ InfiniteRecord` instantiation inside a
    // contract-only lookup (like file_at_of) and verifies a broken rule does not prove.
    let text = "\
# fair
record Entry { name: text, slot: int }
fn find_slot(entries: list[Entry], target: text) → int? ∈ int? where (
  (self = none ⇔ (∀ e ∈ entries · ∀ x ∈ Entry · ¬ (e = x ∧ x.name = target)))
  ∧ (∀ found ∈ int · self = found ⇔ (∃ e ∈ entries · e.name = target ∧ e.slot = found))
)
rule r_find_hits must then (
  ∀ k ∈ text · ∀ v ∈ int · find_slot([Entry { name = k, slot = v }], k) = v
)
rule r_find_wrong must then (
  ∀ k ∈ text · ∀ v ∈ int · find_slot([Entry { name = k, slot = v }], k) = none
)
";
    check_rules(
        text,
        &[
            ("r_find_hits", Decision::Holds, 500_000, 3_000),
            // `find_slot` has no body, so the broken rule is a law of it, and the solver proves it
            // cannot hold with `find_slot`'s contract: an entry named `k` makes its answer some.
            ("r_find_wrong", Decision::Breaks, 500_000, 3_000),
        ],
    );
}

#[test]
fn idiom_skolemized_rule_and_counterexample_readback() {
    // Exercises frontend skolemization on pure universal rules over infinite
    // records: valid rule holds cleanly and broken rule confirms a real witness.
    let text = "\
# fair
record Stamp { node: int, item: int }
record Row { id: int, stamp: Stamp }
fn restamped(prior: set[Row], after: set[Row]) → set[Row] = (
  each r ∈ after
  where (∃ old ∈ prior · old.id = r.id ∧ old.stamp ≠ r.stamp)
  · r
)
rule r_restamp_detected must then (
  ∀ id ∈ int
  · ∀ s1, s2 ∈ Stamp
  · s1 ≠ s2 ⇒ Row { id, stamp = s2 } ∈ restamped({ Row { id, stamp = s1 } }, { Row { id, stamp = s2 } })
)
rule r_restamp_false_claim must then (
  ∀ id ∈ int
  · ∀ s1, s2 ∈ Stamp
  · Row { id, stamp = s2 } ∈ restamped({ Row { id, stamp = s1 } }, { Row { id, stamp = s2 } })
)
";
    check_rules(
        text,
        &[
            ("r_restamp_detected", Decision::Holds, 500_000, 3_000),
            ("r_restamp_false_claim", Decision::Breaks, 500_000, 3_000),
        ],
    );
}

#[test]
fn idiom_multi_field_constructor_projection_and_opaque_wrapper() {
    // Exercises structural constructor projection/tag folding, pure structural
    // call release, and opaque record wrappers with nested string refinements.
    let text = "\
# fair
pub type Code = text where length(self) = 4
enum Shape = simple { at: Code } | tagged { at: Code, tag: int }
pub opaque record Wrapped { shape: Shape, flag: bool }
  pub op make_simple(at: Code, flag: bool) → Wrapped = Wrapped { shape = Shape.simple { at }, flag }
  pub op is_simple(self) → bool = self.shape is simple
  pub op code(self) → Code = match self.shape | Shape.simple { @at } → at | Shape.tagged { @at, etc } → at
rule r_wrapped_round_trip must then (
  ∀ c ∈ Code · ∀ f ∈ bool · Wrapped.make_simple(c, f).is_simple() ∧ Wrapped.make_simple(c, f).code() = c
)
";
    check_rules(
        text,
        &[("r_wrapped_round_trip", Decision::Holds, 200_000, 3_000)],
    );
}
