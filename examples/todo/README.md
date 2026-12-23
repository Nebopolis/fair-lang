# Todo list example

A standalone `.fair` design for a bounded todo list with an item lifecycle state machine, graded invariants, an observed external component, and a declarative TOML probe.

## What is in this example

- `design/project.fair` declares `# fair 1.0`.
- `design/vocab.fair` defines the item states (`open`, `active`, `blocked`, `done`, `dropped`), subsets (`live`, `ended`), events, priorities, and the bounded `todo_list` record.
- `design/items.fair` defines limits, state-changing effects (`set_blocker`, `clear_blocker`, `stamp_finished`, `clear_finished`, `bump_reopens`, `count_reopen`), the `item_lifecycle` machine, six `must` rules on its transitions, and the `next_item` query.
- `design/world.fair` declares the observed `toolchain` component.
- `design/meta/ids.tsv` stores the stable node keys maintained by `fair fmt`.
- `verify/probes/01_toolchain_version.toml` probes `rustc --version` against the `toolchain` component.

## Walkthrough

Copy the example to a scratch folder so you can edit it freely:

```bash
cp -R examples/todo /tmp/fair-todo
cd /tmp/fair-todo
```

### 1. Run the baseline checks

Format-check, statically check, audit, and verify the unmodified design:

```bash
fair fmt --check design
fair check design
fair audit design
fair verify design --probes --require-coverage
```

`fair check design` prints six `note[flows.unbrought]` lines and exits `0` (`0 errors, 0 warnings, 6 notes in 4 .fair files`). Those notes record that `item_lifecycle` is a standalone machine with no outside component sending its events yet. Notes do not fail a check.

`fair verify design --probes --require-coverage` explores all 5 reachable states and 25 transitions of `item_lifecycle` with the built-in BFS checker and runs `verify/probes/01_toolchain_version.toml`.

### 2. Introduce a breaking edit

Open `design/items.fair` and remove `do clear_blocker` from the `unblock` transition so line 24 reads:

```fair
  blocked on unblock → active
```

This models a common bug: moving an item out of `blocked` while forgetting to clear its `blocker` text.

### 3. Read the SMT counterexample

Run `fair check design` again:

```bash
fair check design
```

The checker fails with exit code `1` and prints a concrete counterexample for `r_others_unblocked`:

```text
error[steps.breaks] items.fair:35 item_lifecycle.r_others_unblocked: step item_state.blocked on item_event.unblock → item_state.active of item_lifecycle breaks item_lifecycle.r_others_unblocked when item.state = item_state.blocked, item.state' = item_state.active, item.blocker = "", item.blocker' = ""
```

Unprimed fields show the state before the transition and primed fields show the state after it. Because `blocker` stayed `""` (not `none`) while `state'` became `active`, the rule `when state ≠ blocked then blocker = none` broke.

Inspect every transition checked against that rule with `fair explain`:

```bash
fair explain --dir design item_lifecycle.r_others_unblocked
```

### 4. Fix the design and verify

Restore `do clear_blocker` on line 24 of `design/items.fair`:

```fair
  blocked on unblock → active do clear_blocker
```

Re-run formatting, static checks, and `fair explain`:

```bash
fair fmt --check design
fair check design
fair explain --dir design item_lifecycle.r_others_unblocked
```

Every transition now prints `holds`, and `fair check design` exits `0`.

### 5. Generate traces and emit TLA+

Generate edge-covering `# fair-trace 1` witness traces and verify them back against the lowered machine:

```bash
fair verify design --witnesses /tmp/todo.jsonl
fair verify design --traces /tmp/todo.jsonl --require-coverage
```

Emit TLA+ `.tla` and `.cfg` files if you want to inspect the lowered model or run TLC (`--tlc`):

```bash
fair verify design --emit /tmp/todo-tla
```
