## Ask for full coverage

```fair
pub record MachineTraceCoverage {
  machine: text,
  uncovered_states: list[text],
  uncovered_transitions: list[MachineTransition],
  observed: bool
}
  pub op is_complete(self) → bool = self.uncovered_states = [] ∧ self.uncovered_transitions = []
```
tie: carries m18fgyva:src/trace.rs MachineTraceCoverage
tie: carries m18fgyva:src/trace.rs MachineTraceCoverage::observed
tie: carries m18fgyva:src/trace.rs MachineTraceCoverage::is_complete

## Cover every observed node

```fair
pub record ProbeCoverage { covered: list[text], uncovered: list[text] }
  pub op is_complete(self) → bool = self.uncovered = []
```
tie: carries m18fgyva:src/probes/spec.rs ProbeCoverage
tie: carries m18fgyva:src/probes/spec.rs ProbeCoverage::total
tie: carries m18fgyva:src/probes/spec.rs ProbeCoverage::is_complete

## Declare a deliverable kind of your own

```fair
pub record Deliverable { node: NodeKey, kind: text, path: path }
```

## Keep what the probes saw

```fair
pub effect carry_back_observations(
  seen: list[ProbeObservation],
  probes: text?,
  sizes: text?
) → TableError? writes probes_table, sizes_table
  rule r_a_table_is_replaced_only_where_a_probe_is_for_it_and_both_read must then (
      (standing_fault(probes, sizes) ≠ none ⇒ result = standing_fault(probes, sizes))
      ∧ (standing_fault(probes, sizes) = none ⇒ result = none ∨ result = TableError.io)
      ∧ (
        store.write(probes_table)
        ⇒ standing_fault(probes, sizes) = none ∧ rows_for(ProbeTable.probes, seen) ≠ []
      )
      ∧ (
        store.write(sizes_table)
        ⇒ standing_fault(probes, sizes) = none ∧ rows_for(ProbeTable.sizes, seen) ≠ []
      )
      ∧ (
        result = none
        ⇒ (
          (rows_for(ProbeTable.probes, seen) ≠ [] ⇒ store.write(probes_table))
          ∧ (rows_for(ProbeTable.sizes, seen) ≠ [] ⇒ store.write(sizes_table))
        )
      )
    )
  rule r_a_table_written_holds_the_rows_of_this_run_alone must then (
      (
        store.write(probes_table)
        ⇒ (
          store.content(probes_table')
          = table_text(header("fair-probes", PROBES_VERSION), rows_for(ProbeTable.probes, seen))
        )
      )
      ∧ (
        store.write(sizes_table)
        ⇒ (
          store.content(sizes_table')
          = table_text(header("fair-sizes", SIZES_VERSION), rows_for(ProbeTable.sizes, seen))
        )
      )
    )
```
tie: carries m18fgyva:src/probes/tables.rs carry_back_observations

## Pick your way in

```fair
pub enum Place = ci | tests_of_a_program | the_machine_it_runs_on | a_tool_of_your_own
```
```fair
pub enum Means = exit_code_and_json | trace_file | probe_file | the_library | your_own_deliverable
```
```fair
pub fn means_of(place: Place) → Means
  | ci → Means.exit_code_and_json
  | tests_of_a_program → Means.trace_file
  | the_machine_it_runs_on → Means.probe_file
  | a_tool_of_your_own → Means.the_library
```

## Read the exit code

```fair
pub fn build_passes(formatted: Outcome, checked: Outcome, verified: Outcome) → bool = (
  formatted = Outcome.passed ∧ checked = Outcome.passed ∧ verified = Outcome.passed
)
```
```fair
rule r_a_command_that_did_no_work_fails_the_build must then (
  ∀ a, b ∈ Outcome
  · (
    ¬ build_passes(Outcome.refused, a, b)
    ∧ ¬ build_passes(a, Outcome.refused, b)
    ∧ ¬ build_passes(a, b, Outcome.refused)
  )
)
```

## What a probe can answer

```fair
pub enum ProbeStatus = verified | measured | contradicted | unavailable | failed
  pub op is_failure(self) → bool = self ∈ { ProbeStatus.contradicted, ProbeStatus.failed }
  pub op grounds(self) → bool = self ∈ { ProbeStatus.verified, ProbeStatus.measured }
```
tie: carries m18fgyva:src/probes/runner.rs ProbeStatus
tie: carries m18fgyva:src/probes/runner.rs ProbeStatus::as_str
tie: carries m18fgyva:src/probes/runner.rs ProbeStatus::is_failure
tie: carries m18fgyva:src/probes/runner.rs ProbeStatus::grounds

## What a probe file holds

```fair
pub record ProbeSpec {
  name: text,
  node: text,
  rule: text? = none,
  metric: text,
  unit: text = "",
  table: ProbeTable = ProbeTable.probes,
  command: text,
  args: list[text] = [],
  expect_equals: text? = none,
  expect_contains: text? = none,
  expect_not_contains: text? = none,
  expect_min: int? = none,
  expect_max: int? = none,
  allow_unavailable: bool = false,
  timeout_secs: (int where self ≥ 0) = 10
}
  pub op has_expectation(self) → bool = (
      self.expect_equals ≠ none
      ∨ self.expect_contains ≠ none
      ∨ self.expect_not_contains ≠ none
      ∨ self.expect_min ≠ none
      ∨ self.expect_max ≠ none
    )
```
tie: carries m18fgyva:src/probes/spec.rs ProbeSpec
tie: carries m18fgyva:src/probes/spec.rs default_timeout_secs
tie: carries m18fgyva:src/probes/spec.rs load_probes_dir
tie: carries m18fgyva:src/probes/spec.rs ProbeSpec::has_expectation

## What a trace line holds

```fair
pub record TraceEvent {
  machine: text,
  instance: text?,
  state: text,
  event: text,
  next: text,
  fields: map[text, TraceFieldValue] = {},
  actions: list[text] = []
}
```
tie: carries m18fgyva:src/trace.rs TraceEvent
tie: carries m18fgyva:src/trace.rs TraceEvent::step
tie: carries m18fgyva:src/trace.rs TraceEvent::with_actions
tie: carries m18fgyva:src/trace.rs TraceEvent::with_field
tie: carries m18fgyva:src/trace.rs format_jsonl_trace
tie: carries m18fgyva:src/trace.rs verify_jsonl_trace
tie: carries m18fgyva:src/trace.rs write_jsonl_trace_file

## When the trace is wrong

```fair
pub enum TraceMismatchKind =
| version_mismatch
| malformed_json
| unknown_machine
| invalid_initial
| state_discontinuity { left: text }
| illegal_transition
| unknown_field { field: text }
| wrong_field { field: text, recorded: text, allowed: list[text] }
| false_guard { held: map[text, text] }
| unmodeled_action { action: text }
```
tie: carries m18fgyva:src/trace.rs TraceMismatchKind

