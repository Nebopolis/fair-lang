## Break a rule

```fair
rule r_no_step_is_left_out must then ∀ s ∈ Step · s ∈ steps
```
```fair
rule r_you_see_a_break_before_you_repair_it must then (
  sets.precedes(steps, Step.break_it, Step.repair_it)
  ∧ sets.precedes(steps, Step.add_a_machine, Step.verify_the_machine)
)
```

## Check a trace of a program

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

## Repair it

```fair
pub enum RowOutcome =
| holds { evidence: EvidenceKind }
| breaks
| undecided
| faulted
| assumed
| not_asked
  pub op is_shown(self) → bool = (
      match self | RowOutcome.holds { @evidence } → evidence.shows() | _ → false
    )
```
tie: carries tg5w6s9t:src/checked.rs <LedgerRow as fmt::Display>::fmt
tie: carries tg5w6s9t:src/checked.rs Ledger
tie: carries tg5w6s9t:src/checked.rs Ledger::rows
tie: carries tg5w6s9t:src/checked.rs LedgerRow
tie: carries tg5w6s9t:src/checked.rs LedgerRow::assumed
tie: carries tg5w6s9t:src/checked.rs LedgerRow::became
tie: carries tg5w6s9t:src/checked.rs LedgerRow::design_file
tie: carries tg5w6s9t:src/checked.rs LedgerRow::is_assumption
tie: carries tg5w6s9t:src/checked.rs LedgerRow::node
tie: carries tg5w6s9t:src/checked.rs LedgerRow::outcome
tie: carries tg5w6s9t:src/checked.rs LedgerRow::reason
tie: carries tg5w6s9t:src/checked.rs LedgerRow::step
tie: carries tg5w6s9t:src/design.rs Design::ledger
tie: carries tg5w6s9t:src/found.rs Placer::row
tie: carries tg5w6s9t:src/found.rs row

## Write your first design

```fair
pub enum Step =
| write_the_types
| format_it
| check_it
| break_it
| read_the_counterexample
| repair_it
| add_a_machine
| verify_the_machine
| check_a_trace
```
```fair
pub const steps: list[Step] = [
  Step.write_the_types,
  Step.format_it,
  Step.check_it,
  Step.break_it,
  Step.read_the_counterexample,
  Step.repair_it,
  Step.add_a_machine,
  Step.verify_the_machine,
  Step.check_a_trace
]
```

