---
name: fair-compact
description: Write and check designs in compact symbolic .fair (types, interfaces, data flow, state machines, graded rules, constraints, what is not yet known) with fair, whose checks and step check find unhandled state/event pairs, rules a transition can break, and flow and contract mismatches. Use when the user asks to symbolize, model, formalize or analyze a codebase or subsystem in .fair, to design a new system in compact .fair before its code exists, to write or edit a `.fair` file whose first line is `# fair`, or to read and triage the findings of `fair check`.
license: MIT OR Apache-2.0
---

# Fair Compact

## Purpose

The compact symbolic .fair states a design as a model that a checker can read: one fact per line, in the form the checker reads for its kind of claim. Writing a design in it makes the design's gaps and contradictions show up as checker findings instead of review comments. It works in two directions: symbolize an existing repository, or design a new system in the model first and grow the code against it.

`fair` is the standalone language CLI. This skill holds:

- `LANGUAGE.md`: the core language, section by section, bundled from `crates/language/fair-lang/LANGUAGE.md`. `fair reference grammar` prints the grammar it states, `fair reference kinds` every finding code, and `fair reference std.NAME` a std module's source.

## The `fair` binary

Use `fair` on `PATH`. Most commands default to `design/` when `DIR` is omitted, and name a node by its name qualified from `design/`, such as `jobs.job_state`. `DIR` is the design folder and not its project's folder. A command exits 2 when `DIR` holds no `.fair` file, so write the first file before you run one. It answers without a file that does not parse, names that file and exits 1.

| Task | Command |
|---|---|
| Print the index of the reference, the grammar, or one std module's source | `fair reference [TOPIC]`, such as `fair reference grammar` or `fair reference std.deliver` |
| Store each file in its one spelling, and give every node a row in `meta/ids.tsv` | `fair fmt [DIR]` |
| Name each file fmt would change, and write nothing | `fair fmt --check [DIR]` |
| Print every finding on the design or a scope | `fair check [DIR] [SCOPE] [--json] [--strict-deliverables]` |
| Also compare a JSONL trace with the state machines, or run TOML probes | `fair check [DIR] [--traces FILE] [--probes] [--require-coverage]`. What departs is printed after the findings and is none of them: find out whether the code or the design is wrong |
| Write traces that together take each transition | `fair write-traces DIR OUT` |
| Show a node with its attributes in effect, or its referrers | `fair show NODE`, `fair refs NODE` |
| List every hole, debt and question, the most reached first | `fair open [DIR]` |
| Show what the step check said of a rule, or profile prover goals | `fair explain RULE`, `fair profile [FILTER]` |
| Show a node rendered, or a folder's exported interface | `fair render NODE... [--annotated]`, `fair interface [FOLDER...] [--view]` |
| Count how connected the design is and how much is prose, or what the typer gives no type | `fair shape [DIR] [REGION]`, `fair untyped [DIR]` |
| List the small changes of a design, a folder or a node that no rule or type notices | `fair poke [DIR] [SCOPE]` |
| Read a design from its entrypoints down, or one node with its rules, what it trusts and what to open next | `fair walk [DIR] [SCOPE]` |
| Write a copy with opaque names and no comments, to see what the lines say alone | `fair blind DIR OUT` |
| Print the derived surface projection, statement set, or audit summary | `fair surface [DIR]`, `fair obligations [DIR]`, `fair audit [DIR]` |
| List every budgeted command costliest first, with its grade, worst product, factor count and regimes | `fair costs [DIR] [REGION] [--json]` |
| Check a command's output against the layout of the view at that command | `fair view VIEW OUTPUT [--dir DIR]` (`-` reads standard input) |

Run `fair --help` for this build's subcommands. Designs that declare external harness deliverables such as `via deliver.code` check cleanly in standalone mode with `note[std.unregistered_deliverable]` unless `--strict-deliverables` is passed.

## When to Use

- Symbolize a repository or one subsystem of it.
- Design a new service in the model before writing its code.
- Analyze a state machine, a lifecycle or a protocol.
- Write or edit a `.fair` file, whose first line is `# fair`.
- Verify state machines, `# fair-trace 1` JSONL execution traces, and TOML probes.
- Read and triage `fair check` output.
- Add a layer to a design: more detail under one part, or a view above the detail for a reader.

## Before You Start

1. Read `LANGUAGE.md` in full before you write any .fair line, then inspect `examples/todo/design/`. Read a std module's source with `fair reference std.NAME` before you use it.
2. Agree three things with the user: the scope, where the project goes, and what the result is (a model, a findings report, or both). If they have no preference, offer `design/` at the repository root with `# fair 1.0` on line 1 of `design/project.fair`.

## Method

Work in this order. Run `fair fmt` and `fair check` after each step, not only at the end. When you symbolize existing code, steps 1 and 10 read the code. When you design a new system, they read the user's intent and the contracts of the systems it talks to.

### 1. Read for intent, then for behaviour

Read the public contract first (a .proto, OpenAPI, GraphQL schema, CLI or library API). Then read the domain types, especially state enums, and every place that assigns the state. Read the tests and the docs last. Tests, docs and names state intent. Code states behaviour. The design is the intent. Where code and intent disagree, that is a finding or a hole. Do not settle it silently by copying the code.

### 2. Lay out the project

The project is every `.fair` file under `design/` and the tables under `design/meta/` (`LANGUAGE.md` section 2). No line lists the files. A folder is a module, and a file is organization only. Declare what the project ships on the folder it belongs to (`LANGUAGE.md` section 5), with no `use`: a `via deliver.code { path = "..." }` line in a file of the folder whose design a crate carries, a `via deliver.workspace { path = "...", public = { ... } }` line on the folder that groups crates, a `deliver.check NAME { program = "...", args = [...] }` per command the host runs, such as the tests, in the folder of what it checks, and a `deliver.page NAME { path = "...", about = "...", covers = { ... } }` per document, with the parts of the design it covers. Give a directory that only ties name, such as one of scripts, a crate with `ties_only = true`, so no layer writes there. The tool's settings, such as tooled mode and each layer's model, go in `design/meta/settings.toml`, not in a `.fair` line.

Make a folder for each part of the system that others reach through an interface. Inside a folder a name is bare. From outside it is qualified by its folder path, and only exports are reachable. Export a node by marking it `pub` (or with `fairbanks design export NODE` when using fairbanks). A rule or guard reads another folder's machine state through the machine's qualified name, `launch.plan.launch_planning.plan` or `launch.launcher.launch_route.state` for a component's machine, with no `use`: export the machine with its record and event type (and for a component's machine, mark both the component and machine `pub`), and the read adds no import edge, so it may point against the import order. Use `section` lines to split a file by design decision. Do not mirror the code's module layout.

Ids live in `meta/ids.tsv`, and nothing in a `.fair` file is an id. Run `fair fmt` after you add a node, so it has a row before anything ties it. After an edit that rewrites several nodes at once, fmt may report `names.row_ambiguous`, mint no row and exit 1. Delete from `meta/ids.tsv` the rows it names that no row of `meta/ties.tsv` names, and run `fair fmt` again, which mints new rows.

### 3. Write the contracts

Write each contract the design talks through with `use std.proto` (`LANGUAGE.md` section 12, and std's `proto.fair`). For a contract another system owns, transcribe it from its .proto: an interface per service with a `via proto.source` attribute naming the file and package, an op per rpc, a record per message and an enum per enum. Transcribe it mechanically, and change it only to follow its source. A contract from another system is vendored into the repository first, so its tie paths sit under a crate's folder.

A gRPC contract the project owns can be authored directly: each field and value carries `via proto.number { n = N }`, and a removed number goes in `via proto.reserved`.

### 4. Write the vocabulary

- Enums for the state, the events and every closed set of values. Add a subset for each set the code or docs name, such as the ended states, and use the subset by name.
- Records for the state the design reads. The record a machine moves holds its state in a field of the state enum.
- A `var` for state a component holds.
- A `const` for each value a rule or function depends on, with the value the code uses, and a tie to the item that carries it. No check compares the two values.
- Every user-visible string and every value the code compares against, as a node. A worker writes only what the nodes say. If a pane title lists the keys of `tui_key`, state that by a function or rule over `tui_key`, so a new key reaches the title. A rule that reads only consts and functions, such as `∀ k ∈ tui_key · hinted(k)` or `stop_wait < stop_hook_timeout`, sits at the top level, and the check computes it once. If code compares a path against the default config directory, name the `default_config_dir` const, not the literal `"~/.claude"`.
- Names in your own spelling, and the wire's as attributes: `via wire { case = camel }` on a record or enum, `via wire_name { name = "check_timeout_secs" }` on one member that no case spells. Where code compares a text with a member's name, such as a tool name, a hook event or a JSON key, use `name_of(m)`, or `each t ∈ worker_tool where ... · name_of(t)` for a set of them, not the literal. Read a value an attribute states, such as the version on `via observed.outside`, with `attr_of(node, R).field`, not a second const with the same literal.
- A template's holes are the fields of a record, `template[change_at]`. Join templates that share a prefix with `++`, and apply one to values with `t { job = j, change = c }`. An empty map is `{}`.

### 5. Write the components and flows

A component is a process, service or module that calls another. A flow says which ops, values or events go from one component to another. An access scope on a flow comes from the authorization code or the design's own allow-list.

A person, or a program, library or service the design does not build, is a component that carries `via observed.outside`, with `{ version = ... }` for the version the design assumes where it has one. Any other component is part of the system, and the checker asks about what its flows carry that nothing serves or brings. Describe what you call of it from the calling side with the std surface modules: an interface `via cli.program` whose ops carry `via cli.word` and whose input fields are the command's arguments, or `via http.service` with `http.route`. Mark an op the code makes by replacing its own process `via process.exec`.

### 5a. Write the world facts

Use the std pieces for what the world decides, and define your functions over them, rather than leaving a function with no definition. std.store has `kind`, `modified`, `size` and `entries` over a path or a declared `file` or `dir`, the write modes `once` (create-new) and `atomic`, `aside` for a file moved aside when it does not parse, the effect `move`, a rename with no replace, `nearest_at_or_above(dir, name)`, and `content(f)`, which an effect's rule sets as `store.write(f) ∧ store.content(f') := x`. Write a file or dir that lies in a declared dir as `under` it, `store.file state { path = "state.json", under = state_dir }`, and read a file's or dir's whole path as `store.path_of(f)`, rather than repeating the dir's path or keeping a const of the path beside the file. For a numbered log, put `via store.sequenced { number = ... }` and `via store.bound { compacted_by = ..., keeps = ... }` on its file, and keep a reader's place as a `store.cursor` that `store.advance` moves and `store.unread` reads. std.slot has `pool` with the effects `claim` and `free`: guard a claim with `slot.room`, and use `most` 1 for a mutex. std.core's `path_text(p)` reads a path as text, and `join_path(p, q)`, `parent(p)`, `base_name(p)`, `stem(p)` and `extension(p)` build and take apart paths. std.clock has `passed(deadline)`, `live(until)` and `elapsed(last, d)`, whose optional none reads as passed, live and elapsed; the checker knows a passed deadline stays passed as now advances. std.clock's `limit { most }` on an op, effect or flow gives up a call after most, and `local_day(t)` is a local calendar day. std.process has `own_exe`, `started`, `start_ticks`, and the effect `run(program)`, so a rule can state that a machine runs no given program, `¬process.run("systemctl")`, `wrapped` and `shell_quote` for a command's words, and the attributes `own_group`, `detached` and `holds_pipes` for how a program runs. std.git has git's model: object ids, refs, commits, `merge_base`, `ancestor`, `commit_on` its parents, `heads_of` a set, `commits_past`, `first_parents` and `patch_id`, the names `takes_branch` allows and `dashed` joins, the facts `switch_keeps_edits` and `two_way_checkout_keeps_edits`, the worktree root, a linked worktree's common dir and the main worktree's root, `update_ref` with an expected old value, a two-ref transaction, and `trailers(message)`. Use it rather than declaring a git component of your own. std.formats has the refined text types `uuid` and `iso_time`, which a const of either type is checked against, `utf8_bytes` and `utf8_text` between a text and its bytes, and `stored` and `read_stored` between any value and the bytes a program keeps it as. std.latch has a latched notice, `notice` with `raise(n, about)` and `close(n)`, and `counted` with `count(c, most)` and `reset(c)`: keep one as a field of the machine's record and call `latch.raise` with no `¬open` guard, since a raise that finds the notice open raises none. std.lock has an advisory file lock, `lock` with the effects `acquire` and `release`, and the machine `locking`, which a design's lock machine `refines lock.locking`, plus `via lock.owned` for a runtime file its process holds a lock beside. std.digest has the type `hex`, `via digest.derived` for a field that holds its record's inputs digest, the functions `parse_hex`, `hex_text` and `digits`, and the contracts `short`, `strong`, `spread` and `prefix`. std.tables writes a table of texts: `line_of` joins cells that hold no tab and no line end, `row` escapes cells that hold any text, and `table` puts lines under a header. `cell_of` writes a value with parts, such as a map, as one cell and leaves its layout to the code. Name their rules, such as `tables.line_of.cuts_back_into_its_cells`, to show that a table reads back. std.strings names the `carriage_return`. std.store's format `rows` is a line table that merges line by line, with `tolerant` for a reader that reads past a line it cannot read. A std effect called in a `do`, or named as a conjunct of an effect's rule's `then` or what it implies, applies its rules. Rules give no order, so under an effect with no `do` a named call is made where the rule's `when` and any antecedent hold, and a `do` is the form for calls made in an order. Under an effect with a `do`, a rule names only calls the list makes. A value an outside component answers is a function `via observed { of = COMPONENT }`, or `of = Interface.Op`. State what the design takes on trust about it as the function's contract with `via observed.fact { of = COMPONENT, source = "...", since = "..." }`, so the checker reads it at each call. A fact no contract can state is a rule with the same attribute, whose `then` is a formal expression the checker assumes. Give it a `deliver.verify` probe whose `rule` field names it wherever a probe can observe it: the probe is the rule's evidence and does not replace it. When the world changes, edit the fact or the component's version and run `fair refs NODE` and `fair check design` to see what rested on the fact and what findings change.

### 6. Write each machine

Start from the state enum and every assignment to the state. Write one transition per move the intent endorses: its states (or subsets), its event, its cases with their guards, and its effects after `do` (`LANGUAGE.md` section 11). Write `otherwise refuse` when the code rejects every op it does not name, `→ stay` for a pair the code ignores, and `otherwise stay` when it ignores every event it does not name. Indent the machine under its component, or write `machine NAME of COMPONENT` when it sits in another file. A machine with neither belongs to its folder's implicit component. Leave out moves that are only an accident of the code, and record them as findings.

### 7. Write the functions, inherent ops and effects

Define a function over the declared state when its condition matters to correctness. Give a function over values of any type a type parameter, `fn first[T](l: list[T]) → T?`, so each call's result keeps its argument's type. When an operation belongs directly to a `record`, `enum`, or opaque `type` (not a transparent `type Alias = Target` alias), declare it as an inherent `op` indented under that type instead of a free `fn`: `[pub] op NAME[TPARAMS](params) [→ TYPE]` supports all five forms (`= EXPR`, pattern-matching `| PAT → EXPR` cases, `∈ TYPE where PRED` postconditions, stateful `reads ... writes ... [undo ...] [do ...]` frames, and nested `rule` and `via` lines). A leading bare `self` parameter has the enclosing type implicitly and makes the op callable as `val.op(args...)` or `Type.op(val, args...)`. An inherent `op` without `self` is an associated constructor or helper callable as `Type.op(args...)`. Inside `∈ TYPE where PRED`, `self` refers to the return value; use a nested `rule` under the op (where `result` is the return value and `self` is the receiver) to relate the return value to the receiver. Inherent `op`s keep `Type.op` node paths under their owning type, cannot collide with a record's fields, an enum's variants, or a `provides` interface op of the same name, check `reads`/`writes` paths against the enclosing record's fields, and must not expose private types from a `pub op` on a `pub` type. Choose between a body and a contract as the next paragraphs say. The checker takes a contract as settled and checks that contracts compose at each call. A design relies on std's arithmetic laws (`std.num`, `LANGUAGE.md` section 19) and does not restate them in a contract, such as `u ≥ 0 ⇒ self ≥ 0` beside `self ≥ u - 0.5` on an int. Use `num.round`, `num.percent_of` and `num.micros` rather than declaring your own. Use `std.sets` for set and list tools, such as `sets.ordered_union`, `sets.dedupe`, `sets.distinct`, `sets.disjoint` and `sets.fresh`, and write a group or a partition as set builders (`LANGUAGE.md` section 19). Order values that have no order of their own by `sets.rank`, which gives each value a number of its own. Its laws state the facts of `∪`, `∩`, `∖`, `⊆` and `length`, so a contract does not restate them. Use `std.strings` for text tools (`strings.head`, `strings.tail`, `strings.trim_end`, `strings.words`, `strings.join`, `strings.split`, `strings.cut_at`, `strings.split_last`, `strings.first_line`, `strings.contains`, `strings.ends_with`, `strings.lower`, `strings.decimal`, `strings.parse_decimal`), `num.median`, and `std.graph` for reach, shortest paths, cycles, the members that no other one reaches (`heads`) and dependency order over a set of `graph.edge`. Write `x ∈ T` to say x meets the refined type T. Write `?` where nobody has decided. Give each effect its `reads` and `writes`, and state what it leaves or gives as a rule under it with `:=` (`x' := E`, `result := E`) or `:∈` (`x' :∈ T` for a plain type `T`). Every other condition in the rule, including `=`, is checked against that outcome, and rules of machines on events and rules of functions keep `=`. A conjunct of that rule with no prime that names no call is what the effect needs of the state it is called in, and the step check holds each caller to it. An effect that no step calls is checked as a step that may be taken in any state, so what it says has to keep the design's rules and its types by itself. When an effect makes other calls, a std effect such as `latch.close`, `lock.acquire` or `store.write` included, list them after `do` on its line in the order the code makes them, `effect hold_result writes result_held, stuck.open do take_result, latch.close(stuck)`. Their rules apply only through the `do`, and a crash can stop after any of them, which a rule `when process_event.crashed` states.

**Say what the answer is.** Ask of each function whether two different answers could both be right.

- If one answer is right, define it, `= EXPR` or by cases. A definition says what the answer is, not how to compute it, so the code may still compute it any other way. Conditions that only describe the one answer often say less than you mean. `fn widest(rows: list[list[text]], column: int) → int ∈ int where (self ≥ 0 ∧ (∀ row ∈ rows · match nth(row, column) | none → true | @cell → length(cell) ≤ self))` lets the code answer 1000. `max width ∈ { 0 } ∪ (each row ∈ rows · (match nth(row, column) | none → 0 | @cell → length(cell))) · width` is the width of the widest cell.
- If the answer is a part of what a value holds, such as what a parser read in a file or what a check found, give the record of that value a field for it and define the function over the field. Several functions with no body that ask about one value are one record that is not written yet.
- If several answers are right, write a contract, `∈ T where P` or `∈ SET`, and say in it only what others rely on.
- State what else has to be so of the answer as a rule under the definition. The check then proves it, where a contract would only assume it.
- Write what reads back the text of another function, or looks one thing up, as `the s ∈ slot_id where word(s) = raw`. The check then asks what matters, whether two can be so.
- Write a map as the map it is, `each k ∈ S · (k, V)`, `sets.with_entry(m, k, v)` or `sets.without_keys(m, gone)`, and not as a condition on `lookup` at each key. An effect's rule says so of the map after it: `held' := sets.with_entry(held, k, v)`.
- List a set in order with `each x ∈ S by k · x`, and not as a condition on which member comes before which.
- State a text made of parts, such as a path, a dotted name or a line of cells, by its parts, `∀ step ∈ strings.cut_at(raw, "/") · is_step(step)`, and not by what the whole text may start with, hold and end in.
- A function whose answer the outside world gives, and a step may change, is `via observed`. One whose answer never changes, such as the bytes a text is written as, carries its facts alone. Do not describe the world's algorithm.
- A fact that is no project's own, such as what git takes for a branch name, is std's to state. Use std's function, and state no copy of the fact.

### 8. Write the rules

Take rules from test assertions, documented guarantees, invariants in comments, assertions and error paths, or from the user's stated intent. Grade them: `must` for what a test or a doc requires, `should` for a preference, `may` for allowed behaviour. Prefer rules over fields, values and defined functions, because the step check reads them against every step. Name every rule. State each claim in the form the checker or a tool reads, never in prose. `LANGUAGE.md` section 13 pairs each claim with its form, and says which of them `fair check design` runs.

A rule over a machine's record reads in that machine's scope only when it sits under the machine or is written `rule NAME for MACHINE`, and only then does the step check hold the machine to it. A rule, function or effect indented under a component reads that component's vars by their bare names, as its machines do, and the step check holds the component's machines to its rules. What sits under the component names its functions and effects bare, and anything else names them `component.name`. Any other rule reads its folder's names alone.

Use the form that lets the checker rule out the design that breaks each guarantee:

- "Writes nothing else": list every place in the effect's `writes`, and put `via store.frame { writes = { ... } }` on the component. The checks then report any write the frame omits.
- "Never blocks", "answers while X stalls": put `via clock.responsive` on the component, and move the waiting calls to a component of their own. Mark an effect that may wait without bound `via clock.blocking`.
- "Within d", "never hangs": give each waiting state a timeout arm on an event `via clock.timer { after = ... }`, and write `when EVENT then ◇≤d · STATE ∈ { ... }` `by check`. A call of another component's op in a step counts its wait before the state's timer; where the receiver has no bound, give the op a `clock.limit { most = ... }`, which its server must prove, or the rule breaks naming the receiver.
- "No log or error holds a token": mark the field `via secret { stays = C, to = { ... } }`, and declare the program's log as a std.store `log` value, whose entry enum names what a line holds.
- "Both paths give the same answer": have both call one function, and state it as a step rule.
- "On failure, nothing changes": read the outcome as a field `via observed`, give the machine a case for it, and state the step rule.
- "The command takes these arguments and options": give the command's variant, or its op's input, one field per argument, with the type and default that command has. Mark an argument written by its place `via cli.positional`. Hold a group of options as a field of their record `via cli.group`, written flat, or `via cli.group { prefixed = true }` for options such as `--from-host`; an unmarked field of a record type is one option that takes a record's value. Name the options every command takes in `cli.program { options = R }`. Mark an argument that falls back to an environment variable `via cli.env { name = ... }`, the name a text or a const. The `surface` check reports two arguments written as one option, a positional argument after an optional one, a list, set or map that reads a variable, and two arguments of one command that read one variable.
- "This field goes in the query string", "the body is a bare string", "a 204 has no body": mark a query parameter `via http.query`, a request header `via http.header`, and a field that is the whole body `via http.body`, and write the route's path with holes that are fields of the op's input. State headers every call carries once, as the fields of the record `via http.headers { from = R }` names: on the interface `via http.service` for the service's own, and on the caller's flow to it for the headers that caller sends, such as its `User-Agent`. Fix a header's value with a refinement, `agent: (text where self = tool_agent)`. A result variant `via http.status` answers with its fields as the body, `{}` where it has none, and no body at 204. An enum is written externally tagged, `{"Variant": {...}}`; a variant that carries a record's fields in place, as serde's newtype variant over a struct does, spreads it: `| boxed { ...parcel }`.
- "The command prints a table", "one record prints as `key: value` lines": give the `view.view` at the command a `layout`, `view.line_layout.table` or `view.line_layout.fields`, and list the members it `shows`, `shows = [title, words]`, in the order the command writes them, each once and under a name of its own, a path such as `keeper.name` under its last field's. A table's columns stand two spaces past the widest cell before them. Check a real run's output against it with `fair view VIEW OUTPUT`, from the program's tests or a `deliver.check`.

### 9. Write what is not known

- A hole, `?`, where intent and code disagree or nobody has decided. Over a finite set, give it an `interim` that names what the code does today, or the safest value for a new design. The checks run every world the hole opens.
- A plain rule that speaks directly of a function with no body is part of what that function is: it is never asked for a proof. Every other plain rule is a claim, and the check proves it. So is one that reads, through what it calls, a place that a step writes: each such step has to keep it. A relation among the design's own consts, such as a timeout that must stay shorter than a deadline, is a claim.
- A rule `via observed.fact { of = COMPONENT, source = "..." }` is a fact about the outside world. Every goal that reads what it speaks of is given it, and so is every step where it reads a state. It is external, so it is no open item, and neither is the contract of a function `via observed`. The check never asks for a proof of it, so a false one gives no finding: a probe whose `rule` names it observes it. On a rule that says only what the design defines it is an error.
- Both kinds of fact are checked for conflicts with each other, with contracts and with bodies. A conflict is an error, and so is a fact for which the check cannot tell: say it in a contract, or say less. To tell which kind to write, ask whether you would fix the code or the design if it turned out false. For the code, write a plain rule. For the design, write `via observed.fact`.

Fill a hole by replacing `?` with the chosen value in the `.fair` file and running `fair check design`.

### 10. Tie the model to the code

Each row of `meta/ties.tsv` ties a node, by id, to a file of a crate and an item in it, with a role: `carries`, `places`, `tests`, `page` or `none` (`LANGUAGE.md` section 16). The row names the crate by the id of its `via` line and the file by its path under the crate's folder, `t7m2qa1c:src/lib.rs`. A `none` row names the crate alone, `t7m2qa1c`, and says that crate holds no code of the node. A row is a reference from the node to the code that implements it. The check reports a row whose node, file or item is gone, and never compares a node with its code. Tie each enum, constant and interface to the item that carries it, and each machine and section to the file that places it. Tie a test that runs the code, such as one that writes a `# fair-trace 1` trace, to the node it exercises. For a new design whose code does not exist yet, add each tie when its code lands.

### 11. Check, and triage every finding

```bash
fair check design SCOPE
```

SCOPE is the folder or node you changed, such as `jobs` or `jobs.job`, and the check gives the findings and verdict on it and what it reads. Every kind of check runs on every run, and a kind skips only what an earlier error leaves unreadable. Fix the errors first, and run it again until there are none. Then take each warning in turn. It is either a gap in the model, which you fix in the model, or a finding about the design or the code, which you record. Never silence a warning by weakening a rule you have evidence for. Notes list what is open: holes, debts, provisional nodes, and any unregistered `deliver.<kind>` declarations.

When a step may break a rule and the counterexample does not show why, run `fair explain RULE`, and read the clauses and the model. A finding and the explain rows name the rule, not the step. The counterexample's values give the state before the step. To find the step, check a copy of the design with the rule scoped to one state at a time, `when state = S`.

An edit can leave a rule or a function undecided at the solver's work limit, such as a stricter text type or a new field on a record it reads. Read first whether the edit makes it false, and change the design where it does. Where it is true, state under each function it turns on a `must` rule of what that function gives, in terms of its own arguments and `result`, and name those rules by `via holds_by { rules = { f.keeps_each, g.is_short } }` under the one left undecided. The check then reads each named rule in place of its function's body, and checks each on its own. A named rule says what its function is for, such as `sets.set_of(result) = sets.set_of(xs)`, and would belong there with no hint. For what a provider's definition has to keep, write the hint under that definition and never under the interface's rule, which says nothing of how one provider works. Do not reshape the design to chase the verdict. When the machine runs per element, `for c ∈ queue.commands`, check a copy that runs it over one var, `over cur.state` with `var cur: command`. A verdict the copy decides, where the per-element machine runs out of work, is the checker's limit, not the design's.

State the named rules so that each follows from the one before it:

- Name a rule for each function whose body says more than the goal needs, and no other. Each named rule is read at every call of its function, so one that the goal does not need, above all one over every row of a table, costs work and shows nothing.
- Start from a member that the answer already has, `∀ one ∈ result · next(one) ∈ result`, and not from parts that the rule puts together again.
- Where one function builds on another, say under each what it holds in the same words, so the rule of the outer one is the rule of the inner one a step further.
- Where a third function compares two, give each of the two a rule with the same right side, `result = {} ⇔ P` under one and `result ⇔ P` under the other, and name both.
- Where a later rule turns on what the function has already been shown to give, name that earlier rule of the same function. In a function that calls itself, a rule that does so is not taken at the shorter value, so there state both in one rule.
- Take the members of one form by asking for it, `each one ∈ S where one is at · one.place`, and not as the union of a set for each member.
- Give the edges of a graph a function of their own, with a rule that says from what to what each one goes, and name that rule beside those of `graph.reach`.

A function with no body is right only where some value meets all that is stated of it. Where the check finds none, it reports the function as `steps.undecided`. Read it first as a question about the design: whether its contract and rules can hold together at every input. Where they can, state a value that meets them by `via met_by { answer = min p ∈ prices by p }` under the function, over its parameters. The value may be the plainest one that does, since the code may give another. The check then shows it for every input, or says that it does not meet the contract.

An effect, an op or a definition that writes is right only where the outcome its rules state meets all of them. State what a call leaves and gives as a value, `n' = n + 1`, and not only as a condition, `n' > n`. A place that no rule states stays as it was. Where several outcomes are right, keep the condition as the `must` rule and state one outcome beside it by a rule graded `may`, `rule by_one may then n' = n + 1`. The outcome may be the plainest one, since the code may leave another that the `must` rules allow. For an op that writes `this`, give a type that provides it.

Answer every finding by changing the design.

### 12. Report the findings

Keep findings outside the model, in the tracker or a findings file the user asks for. The model holds the design only. Give each finding the nodes it concerns, the checker message or the reasoning, and the code location as `path:line`. Lead with the findings that the checks found and reading did not.

## Layers of a design

A design has the layers its subject needs, and none is required. Folder and file names carry no meaning to the checker. A folder's `pub` nodes are its boundary: what another folder, layer or project may read and rely on. Split a folder when its boundary is much smaller than what it holds.

To add detail to one part, write a new folder that refines it:

- Mark each component of the detail that carries a share of the part `via world.part_of { of = PART }`, from `std.world`. The part's folder exports it, and the detail imports it.
- The checks hold the parts to the whole. Each op or event the part exchanges with an outside component is exchanged by one of its parts (`refinement.uncovered_ingress`, `refinement.uncovered_egress`), and a part exchanges nothing with the outside that the whole does not state (`refinement.unlisted_boundary`).
- The import runs from the detail up, so the summary never names the detail. State a guarantee in the layer whose terms it uses, and do not state it again in another.

These views help a reader of a large design. Write one where someone asks its question:

- **Outside systems.** Declare each system the project does not own as a `pub component` with `via observed.outside`, and `{ version = ... }` where the design assumes one, in one place that the others import. State there what the project takes on trust about it that its own documentation does not promise, or that a reader would not expect. A set, ``pub const outside: set[KIND[`component`]] = { ... }``, is held to every flow by a model rule: `∀ f ∈ flows · (attr_of(f.from, observed.outside) ≠ none ⇒ f.from ∈ outside) ∧ (attr_of(f.to, observed.outside) ≠ none ⇒ f.to ∈ outside)`.
- **Structure.** ``const parts: set[KIND[`component`]] = { ... }``, with a model rule that every flow to or from the outside meets one of them: `∀ f ∈ flows · (f.from ∈ outside ⇒ f.to ∈ parts) ∧ (f.to ∈ outside ⇒ f.from ∈ parts)`.
- **Journeys.** One function, ``fn hop(a: KIND[`component`], b: KIND[`component`], item: KIND[`op` ∪ variant]) = ∃ f ∈ flows · f.from = a ∧ f.to = b ∧ item ∈ f.items``, and one rule per journey, its hops in order: `rule j_deliver must then hop(dispatcher, receiver, Webhook.Post) ∧ hop(receiver, dispatcher, delivery_event.succeeded)`. The item is a reference to the op or variant, so a variant whose enum carries fields is named the same way. A journey that cannot be written as hops is a finding, such as a value that reaches a component when no flow carries it on. The check confirms that each hop's flow exists, not that its receiver acts on what arrives, and nothing checks timing across machines.

Test a layer by what breaks it. In a copy of the design, delete a flow that a journey uses, or remove a member of `outside` or `parts`, and check that its rule breaks. Then give a fresh agent the layer alone and ask it the questions the layer is for. What it gets wrong or cannot find is a gap. A layer that grows toward the size of the one below is restating it.

Run `fair open design` and `fair audit design` to check whether any guarantee rests on an open hole or assumption rather than a proved check or probe.

### Import another project

`[imports.NAME]` in `design/meta/settings.toml` mounts another project's whole design under `extra.NAME`. Its folders keep their paths, and only their `pub` nodes are seen:

```
[imports.people]
path = "/home/me/people/design"
version = "1.0"
```

`use extra.people.oncall { rota }` then reads `rota` from its `oncall` folder. `path` is absolute or from this `design/`, and `version` is the one on line 1 of its `project.fair`. The projects it imports are mounted too, so a project has one name in every design that reads it, and imports form no cycle. `fairbanks` reads these settings. The `fair` command does not, so check a design with imports by `fairbanks check design`.

## Reading the Output

Each line is `severity[code] path:line name: message`, where the code is the finding's kind and what it is below it, such as `names.unresolved`. No worlds are enumerated: a hole is a choice the solver makes, and a break names the values of its counterexample.

| Kind | What it reports |
|---|---|
| `parse` | a line no form reads. The file's other findings come back once it parses |
| `names` | an id on two rows, a node with no row, a row that names no node, a name declared twice in a folder, an undeclared name, an import cycle, a non-export used from outside, a `pub` node that names a type its folder does not export |
| `types` | a value of the wrong type, a unit mismatch, a refinement a const breaks, an attribute off its `on` set or in conflict with another, an effect whose rules or `do` write a path its `writes` omits, a rule that names a call the `do` beside it does not make, a `do` that reaches its own effect again |
| `model` | a std module's rules, or the project's, broken |
| `matches` | a match or function by cases that leaves a value uncovered, or a shadowed case. It is an error too where the coverage rests on a case whose values the checker cannot list |
| `machines` | an unhandled pair, a shadowed case, an unreachable state, a dead end, a state a run comes to and can no longer end from. Where the check cannot tell, state by `via rests { at = { S } }` on the machine that a run may stay in S, or give S a case that leaves it whatever the machine holds |
| `flows` | a flow end that is no component, an event the receiver runs on nowhere, a `send` no flow carries. It asks an open question for an op a flow carries that the receiver serves nowhere, and for an event variant that no flow from the outside, send or timer brings and that carries no `via observed`. A view at an op serves it |
| `steps` | a rule a step may break, with a counterexample, `x'` for a value after the step, or a step that cannot happen; two calls that rules name and no `do` orders, where what they leave depends on which comes first; a rule over consts and functions that does not hold; a `◇≤d` rule with a path that ends, loops or waits with no timeout before its target, that waits on a receiver with no bound or a cycle of receivers, or whose waits add to more than d; an undecided rule, with the operator or terms that blocked it |
| `ties` | a tie to a node, deliverable, file, item or heading that is gone, a row of `meta/ties.tsv` that does not read |
| `code` | a crate folder that holds files and no manifest, a registry dependency the design's imports do not name, and on `adopted = true` crates: untied Rust items (`code.dangling`), disconnected design leaves (`code.disconnected`), prose-only logic (`code.prose_logic`), unused `pub` exports (`code.unused_export`), and duplicate `store.file` paths (`code.duplicate_store`) |
| `open` | holes, debts and questions, with what rests on each |
| `world` | a fact or observed value whose `of` is no outside component, a fact that holds from a later version than its component is assumed at, a fact about what the design defines itself |
| `process` | an op made by exec that another call follows, or whose step does not end the machine |
| `secrets` | a flow that carries a secret to a component it does not stay in and is not given to, or a log whose entries hold one |
| `frames` | a step of a component `via store.frame` that calls an effect writing a file, dir or log its frame omits |
| `waits` | a step of a component `via clock.responsive` that calls an op, or an effect `via clock.blocking`; `waits.late`: a call of an op whose `clock.limit` its server may answer after |
| `load` | a component `via load.capacity` whose flows bring more calls at once than it holds, each flow's rate × copies × tries × the op's `clock.limit` summed, or a flow to it whose load is not known. A flow takes its fan-out from the calls of the `cost.runs` functions of the ops that arrive at its sender, matched by each `cost.call`'s `to`; where they grow with a factor, `load.unbounded` names each capacity of its ends and each `cost.quota` the calls draw on, which a bounded number of calls upstream exhausts, with the chain of rates, copies, tries and calls, and a `load.fan_out` on that flow is a `load.conflict`. Calls a constant bounds take their number from `load.fan_out` |
| `cost` | a function or op `via cost.budget` that reads, in some state, a product of growth factors that multiplies one factor twice (`cost.blowup`), or has a factor past its budget's ceiling (`cost.over_budget`): `{ within = account.transactions }` allows that field's factors, `{ within = account }` the collections of one account and the records below it, `{ all = true }` any factor once, and a plain budget a constant number of rows. A factor is one owner's collection field, such as `account.cards`; `cost.union { over, of }` makes a table field the product of its owners' fields, and `cost.order { log10 }` hints at a field's size for the listing. Each finding names the product, the state and each regime: a limit a guard keeps for the state that a step breaks. One within its budget whose cost rests on a regime with an unbounded multiple (`cost.regime`); one that calls a function or op whose reads are not known. `cost.tolerate { regime = { account.cards_this_month }, why = "a monthly report" }` shows a known one as expected: its `blowup`, `over_budget` and `regime` name the fields whose factors it accepts in that breach, and a product with any breach it does not name still fires. It covers its function's or op's own command and each product a caller reads inside a call of it, and a named field that makes no such breach, or a tolerance that names none, is `cost.undecided`. Calls to other services are a second measure: a function `via cost.call { to = SERVICE, quota = QUOTA }` is one call, its body's own calls are the service's work, and the budget's `calls_within` or `calls_all` bounds them, a constant number where neither is in effect. A rate limit is a declared value `cost.quota NAME { of, scope, shared, source }`. Calls that grow with a factor and draw on a quota are `cost.rate`, under a `clock.limit` `cost.unfinished`, and under `clock.cancel { stops = false }` `cost.outlives`, each tolerated by the field of its name. `LANGUAGE.md` section 10 has a worked example |

## Edge Cases

- **Several machines.** Each machine moves its own record's state field, and a rule about another machine's state names it through its record. Write `over attempt.state` to run a machine over the var `attempt`, so the machine's fields and `attempt`'s are one place that effects and other machines read as `attempt.field`. `over launch_attempt.state`, over the record type, gives the machine an instance of its own. One folder may hold machines over different records: each rule names its machine with `for`, or sits under it.
- **Peers.** Nodes that pass work to each other, such as a replica that escalates a command to the master, are one component per role. Each role runs a machine per command, `for c ∈ commands`, and the events between them carry the command's id with `via key`, so each reaches that command's instance. A receiver reads an event's fields as any value of their types, not as what the sender put in them. So state what a reply can hold by the field's type, `type known_write = write_outcome where self ≠ unknown` with the field `write: known_write`: the check holds each send to the type, and the receiver's rules read the refined value. Write each fact under one role's machine, `for MACHINE`. A rule that relates one role's instance to the other role's copy of the same command is not checked yet.
- **No contract.** Leave out the contract and name no ops.
- **A large repository.** Give each subsystem its own folder, with its interface as its `pub` nodes, and split each file into sections.
- **An existing prose design.** Translate it into the formal model, and account for each source sentence: encoded by the model, or released as not design, with the reason.
- **A fact the form cannot say.** Look through the forms of step 8 first. When none fits, report the gap to the fair-lang project. Do not add syntax the parser cannot read.
- **The reference and the checker disagree.** Believe `fair check`.

## Tips

- One fact per line. If a line needs "and", it may be two nodes.
- Use a subset's name wherever the model means that set.
- Write an event variant as `enum.variant`, as in `flow a → b { ev.take }`. A bare variant whose name std.core also declares, such as `take`, `first` or `lines`, resolves to std's.
- Give each outcome a caller can observe its own field. One flag for two outcomes, such as a reply's status and whether its write committed, makes the checker report breaks on paths that are normal.
- A contract, `∈`, is a decision, not an omission, and is settled once set. Mark an undecided value with `?`.
- Organize folders and sections by design decision, not by the code's layout.
- Run `fair render NODE --annotated` to inspect a node with all effective attributes.
