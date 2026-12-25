# Getting started with fair-lang

`fair-lang` lets you write compact `.fair` design specifications and check them mechanically before you write code. This guide covers the mental model, the two check commands, and how to read findings.

## Mental model

A `.fair` design lives in a folder, usually named `design/`. Every folder inside `design/` is one module, and every `.fair` file in that folder shares the same namespace.

- `design/project.fair` starts with `# fair 1.0` on line 1. Every other `.fair` file starts with `# fair` on line 1.
- `.fair` files contain no `#` comments outside line 1. Put every requirement in a type, function, attribute, or rule so the checker can inspect it.
- `fair fmt <DIR>` rewrites every `.fair` file into canonical spelling and maintains `design/meta/ids.tsv`, which assigns each declaration a stable short key.

Each file builds a model out of a few core forms:

| Form | Purpose |
|---|---|
| `enum`, `record`, `type` | Domain data types, subsets, and `where` refinements. |
| `fn`, `effect` | Pure functions and state-changing effects with explicit `writes` frames. |
| `machine` | Finite state machines over an enum with initial state, terminal states, transitions, and `do` effects. |
| `rule` | Graded invariants and step laws (`must`, `should`, `may`), checked by SMT proof, assumption, test, or review. |
| `component`, `flow`, `interface` | Boundaries between internal components and external systems (`via observed.outside`), plus the ops and events that cross them. |
| `verify/` | Optional `# fair-trace 1` JSONL execution traces and TOML environment probes checked by `fair verify`. |

## `fair check` vs `fair verify`

`fair-lang` splits static proof from runtime and state-space verification across two commands:

- `fair check <DIR>` runs the full static pipeline: parsing, name resolution, type checking, flow and access checks, complexity budgets, and SMT step proofs. For every `machine` transition, the prover checks that every `must` rule still holds after the transition's `do` effects run. It exits `0` when there are no errors or warnings (notes do not fail the check) and `1` when any error or warning appears.
- `fair verify <DIR>` lowers state machines to an explicit-state model and checks them dynamically. It runs built-in BFS model checking (or optional TLC with `--tlc`), generates (`--witnesses`) or checks (`--traces`) `# fair-trace 1` JSONL traces from any implementation language, emits `.tla`/`.cfg` files (`--emit`), and runs TOML probes (`--probes`) against commands on your machine.

Run `fair fmt --check <DIR>` alongside both commands in CI so files stay in canonical spelling.

## Reading findings and counterexamples

Each line from `fair check` has a severity, a dotted finding code, a file and line, a node path, and a reason:

```text
error[steps.breaks] items.fair:35 item_lifecycle.r_others_unblocked: step item_state.blocked on item_event.unblock → item_state.active of item_lifecycle breaks item_lifecycle.r_others_unblocked when item.state = item_state.blocked, item.state' = item_state.active, item.blocker = "", item.blocker' = ""
```

In a counterexample, unprimed names (`item.state`, `item.blocker`) are values before the step, and primed names (`item.state'`, `item.blocker'`) are values after the step. Here the `unblock` transition moved `state` from `blocked` to `active` without clearing `blocker`, which broke `r_others_unblocked`.

Use these inspection commands to dig into any finding:

- `fair explain --dir <DIR> <RULE>` prints every transition checked against `<RULE>` and whether it holds, breaks, or stays undecided.
- `fair audit <DIR>` summarizes proved rules, rules nothing shows, assumptions, failed rules, and state machines across the whole design.
- `fair same <DIR> --base <OLD_DIR>` lists the nodes a rewrite reached, and says which of them still say what they said.
- `fair poke <DIR> <NODE>` changes each line of a node in turn, and lists the changes that no rule or type notices. State a rule that notices the change, or cut the line.
- `fair walk <DIR>` lists the entrypoints of a design and what they read, layer by layer. `fair walk <DIR> <NODE>` prints one node with its rules, what it trusts, and what to open next.
- `fair blind <DIR> <OUT>` writes a copy with opaque names and no comments. Give the copy to a reader who does not know the design, and ask what it does. What they get wrong, the design says only in its names.
- `fair show --dir <DIR> <NODE>` prints a node with its resolved attributes.
- `fair open <DIR>` lists open holes (`?`), debts, and unresolved questions, most depended-on first.
- `fair reference [TOPIC]` prints the built-in language index, `grammar`, `kinds`, `std`, or any `std.<module>` source.

## Standalone `fair` vs `fairbanks`

Use `fair-lang` on its own when you want a standalone design checker, SMT prover, model checker, trace verifier, or probe runner with no code-generation harness. `fair check` also reads designs written for external harnesses: it validates standard `deliver` framework fields, skips target-specific fields, and emits an informational `note[std.unregistered_deliverable]` unless you pass `--strict-deliverables`.

Use [fairbanks](https://github.com/Nebopolis/fairbanks) when you want a host that watches commits on a design branch, carries `.fair` changes into Rust code, documentation, and verification suites in isolated worktrees, and tracks bidirectional ties between design nodes and code items.

## Next steps

- Follow the hands-on walkthrough in [examples/todo/README.md](../examples/todo/README.md) to break a rule, read its SMT counterexample, fix it, and run trace verification.
- Read the complete language specification in [LANGUAGE.md](../crates/language/fair-lang/LANGUAGE.md).
