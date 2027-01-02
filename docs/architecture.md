# Architecture

This page is for you if you are about to change the code of fair-lang. It shows how a design becomes findings, what each crate promises and which files a change touches. To learn the language first, read [Getting started](getting-started.md). To call the library from your own program, read the [API page](api.md).

The workspace has 30 crates. `fair-lang` is the library, `fair-model` compares a design with what is outside it, `fair-kept` keeps what checks showed between runs, `fair-imports` reads imported libraries from disk, and `fair-cli` is the `fair` program. `fair-lang` does no input or output: a caller reads the files and passes their text. Every path on this page starts at the top of the repository.

## From text to findings

A design is a folder of `.fair` files. Each declaration in it is a *node*. `meta/ids.tsv` in the same folder gives each node a *key*, a short id that stays the same when the node is renamed or moved.

```mermaid
flowchart TD
    text["Files as text"] --> tree["Trees (fair-syntax)"]
    tree --> keyed["Nodes with keys (fair-edit)"]
    keyed --> names["Names looked up (fair-names)"]
    names --> types["Types of declarations (fair-types)"]
    types --> terms["Typed bodies as core terms (fair-elab, fair-terms)"]
    terms --> model["The model: machines, flows, attributes (fair-sema)"]
    model --> interp["A meaning for each term (fair-interp)"]
    interp --> checks["Checks (fair-check)"]
    checks -->|"a goal to prove"| prove["Prover (fair-prove)"]
    prove <-->|"questions"| solve["Solver (fair-solve)"]
    prove <-->|"what the solver leaves open"| compare["Comparison (fair-core, fair-compare)"]
    prove -->|"a verdict"| ledger["Ledger (fair-check)"]
    checks -->|"computed findings"| findings["Findings with file, line and key (fair-lang)"]
    ledger --> findings
```

The arrows show the order of the work, and not which crate uses which. A few words come back on this page:

- A *core term* is the small internal form of an expression. To *lower* an expression is to turn it into a simpler form, such as a core term or a formula of the solver.
- A *goal* is one statement that the prover has to decide. A check either computes a finding directly or asks a goal, and the ledger has one row for each goal.
- A *question* is what a prover is asked about a goal: a claim, with everything that may be assumed. One goal can need several.
- *Std* is the standard library, the `.fair` texts in `crates/language/fair-std/std/`. It goes through the same steps once, before any design, and does not load when it has a fault.

The core language defines high-level concepts, and std provides each concrete mechanism. Rust gives no meaning to a concrete mechanism that std names: lifespans are one example, where the core reads `std.core.lifespan` and `std.core.outlives`, and `std.process` and `std.store` define processes and files with them. What a mechanism means is said in std's `.fair`, Rust in std's own package may compute it, and a design takes std as correct, so a wrong answer of std's Rust is a bug in std. File paths still get their meaning from Rust.

A fault in a design never stops the check. A line that does not parse keeps its place in the tree and holds its error, and the lines around it still parse. `fair_elab::design` puts later faults in the model, and the check reports them as findings.

### What the list of findings guarantees

- No two findings of the language's own checks have the same finding key. That key is the finding's code, its place and its subject, and never its text. This needs a key of its own for each node. If a node key is on two rows of `meta/ids.tsv`, the check reports `names.shared_id`.
- Each finding has a code that the language or a caller declared.
- A file that does not parse has at least one failing `parse` finding, and shows no other kind. You do not see errors that the bad line caused elsewhere in the file.

`LanguageFindings::of` in `crates/language/fair-lang/src/checked.rs` filters the findings of such a file.

## The stages and their crates

The crates stand in seven stages: foundation, reading, meaning, proving, facade, machines and command. A crate uses only crates of its own stage or of an earlier one.

`design/docs/crates_map/crates_map.fair` states the stage and the uses of each crate, and the design check proves that no two stages use each other in a circle. When you add a crate or a dependency between crates, change that file too.

### Foundation

These crates are in `crates/foundation/`. They know the paths and keys of a design, and not its language.

| Crate | What it promises | What it trusts |
|---|---|---|
| `fair-derive-names` | One rule for the name of each method a derive writes | `heck` for snake case |
| `fair-derive` | Derives for field walks, saved words and finding codes. `fair-base` exports them, so no other crate names it | `fair-derive-names` for each name |
| `fair-form` | An input's bytes become a type in one place, and a value is printed to stored bytes in one place. It does no I/O | `serde_json` and `toml` |
| `fair-base` | Names, paths, ids, severities and finding codes, each read from text by one rule. No other crate checks a path or an id again | A provider of files lists every file it holds |
| `fair-os` | The disk, standard input, the environment and other programs are reached only here | The operating system |

### Reading

The crates of this stage and the next two are in `crates/language/`, and so is `fair-lang`.

| Crate | What it promises | What it trusts |
|---|---|---|
| `fair-lang-derive` | Derives for the language crates' own traits | The crates that own those traits |
| `fair-lang-base` | Source spans, diagnostics, typed ids and exact fractions | `fair-base` |
| `fair-syntax` | Text becomes a tree, and a tree is written back in one spelling. A bad line costs one error | Nothing about names or types |
| `fair-core-ids` | Ids and tables in layers: a design's layer lies over std's. It settles a fact once for each written position | The positions of `fair-syntax` |
| `fair-names` | One resolver looks up every name | The trees of `fair-syntax` |

### Meaning

| Crate | What it promises | What it trusts |
|---|---|---|
| `fair-types` | What a type is, and the one relation between two types | The names are resolved |
| `fair-value` | What a value is, and every reason a value can be missing | The layouts of records and enums |
| `fair-terms` | The small set of core terms | The types of its parts |
| `fair-elab` | Each expression is typed once and lowered to core terms | The names and types that the crates before it settled |
| `fair-sema` | The model of a design: machines, flows, attributes, and what each step reads and writes | The core terms of `fair-elab` |
| `fair-interp` | One meaning for each form of core term, over any *domain*: plain values, walks or solver formulas | The model |
| `fair-extra` | `.fair` texts about Claude Code, Anthropic, Linux and systemd, versioned apart from std | The facts it states of those products |
| `fair-std` | The texts of std and the functions that std computes in Rust | `fair-elab` to read them |
| `fair-deliver` | What a project ships, read from the `deliver` records of a design, and the deliverables check | The kinds that a caller declares |
| `fair-edit` | A node keeps its key across an edit. It also formats a design and compares two of them | The outline of `fair-syntax` |

### Proving

| Crate | What it promises | What it trusts |
|---|---|---|
| `fair-solve` | An answer to one question. It knows no `.fair` | The SAT solver in `vendor/batsat` |
| `fair-prove` | A verdict on one goal | Evaluation, the solver, the comparison and its own lowering in `src/lower/` |
| `fair-core` | Each question written as plain data, a *recorded question* | The meaning that `fair-interp` gives |
| `fair-compare` | It shows that a question holds for values of any size, or gives no answer | The recorded question, and the same SAT solver |
| `fair-check` | Every check runs, and each goal has one row in the ledger | The verdicts of `fair-prove` |

### Facade, machines and command

| Crate | What it promises | What it trusts |
|---|---|---|
| `fair-lang` | The public library, with a place and a key on each finding | The stages before it |
| `fair-model` | Trace checks and probes of the real world | `fair-lang` for each step of a trace |
| `fair-kept` | What earlier checks showed, kept in the user's cache folder and found by the text they read | `fair-lang` for which goals a kept check still answers |
| `fair-imports` | The libraries `[imports]` in `meta/settings.toml` names, followed from disk through `fair-os`, with version, cycle and name-clash checks | `fair-lang` for `[imports]` parsing and `fair-os` for disk reads |
| `fair-cli` | The `fair` program: it reads files through `fair-os`, prints and chooses the exit code | `fair-lang`, `fair-model`, `fair-kept` and `fair-imports` for each answer |

`fair-model`, `fair-kept`, `fair-imports` and `fair-cli` are in `crates/`.

## How a goal is decided

The prover takes these steps in order, and stops at the first that decides the goal:

1. If the goal is about a step that changes nothing the goal reads, it holds.
2. If the design says with `via upto` to which size a rule is checked, the prover computes the goal at each value up to that size.
3. If the design names with `via holds_by` the rules that show the goal, the prover asks the comparison and then the solver. Both read each named rule in place of the body of its function, and every other body as it is. They can show that the goal holds. A value that breaks it here decides nothing, because the body that was not read may rule that value out.
4. The prover evaluates the goal where it can. Otherwise it asks the solver, with a small share of the work limit.
5. It asks the comparison.
6. It asks both again with fewer bodies read: first the body of the goal's own function alone, then every body but those that the types of its values call. As in step 3, this can only show that the goal holds.
7. It asks for each part of a rule alone, in the ways that `WAYS` in `crates/language/fair-prove/src/prover.rs` lists: by the named rules, then by the solver and then by the comparison, both with every body and with the fewer bodies of steps 3 and 6. The parts are the conjuncts of the rule and the members of a written set that it ranges over. A rule under a function that reads `result` also has a part for each case of the function's definition, and one for the inputs that take no case, so the parts leave no input out. The rule holds if each part holds. It breaks if a part breaks with every body read.
8. It gives steps 3, 6 and 7 their long turns.
9. It asks the solver again with every body, if the first try ran out of its share.
10. It computes the goal at small values, which can show that a goal breaks.

In steps 3, 6, 7 and 9 the solver is asked in several ways, which `Tells` in `crates/language/fair-prove/src/lower.rs` describes. They differ in what the solver states when a model it finds is none. No way settles all that another does, so each has a turn. `IN_FULL` and `Turns` in `crates/language/fair-prove/src/prover.rs` hold the turns, short ones first. A long turn has all of the work limit.

The first turn of step 3 tells the solver the named rules before anything else. What a rule says of every value of a type is told of the values that its calls have in the question, and what else is given follows as a model calls for it. If the rule has parts, it has a small turn of this kind as one goal, then each part has one, and then the whole rule has a larger one. A type is one fact in these turns, that a value is of it, and what the type says is told only where a model needs it. A call that a named rule stands for also has the type of what it gives.

What is said of every value of a type holds of the values that saying it leads to, too. A rule over every list `more` is an example, and so is what an induction assumes. Telling such a statement can go on without end, so the solver tells it at most two steps away from the terms of the question. Past that it gives no model as an answer. `Generations` in `crates/language/fair-solve/src/generations.rs` counts the steps.

A rule that `via holds_by` names is a goal of its own.

For a function with no body, the goal is that some answer meets all that is stated of it. If the design states one with `via met_by`, the goal is that this answer does, and it takes the steps above. It is given nothing that rests on what is stated of the function, so an answer cannot show itself. `rests_on_what_is_asked` in `crates/language/fair-interp/src/interp/session.rs` decides this.

All that is stated is first asked at once, with a share of the work limit. If that does not decide it, the prover asks each condition alone with all of it: what the line of the function says of its result, then each rule under it. A rule is asked by the rules that it names with `via holds_by`, and by those of the function if it names none. The prover gives a rule the condition of the line, which it has shown by then, and no other rule under the function. If one condition is not shown, it asks all at once again with all of the work limit, and the message names that condition. `Prover::answered` in `crates/language/fair-prove/src/prover.rs` does this.

Where what is stated of functions turns on each other, an answer of each alone is not enough. The prover then asks whether all that is stated leaves a value of a call (`BySolver::conflict` in `crates/language/fair-prove/src/prover.rs`). If it does not, the goal breaks. If neither is shown, the goal is undecided. The answers that `via met_by` states of such functions are asked together.

Nothing may show itself. A goal takes what an interface promises, and the type of a function's result, only at the calls that a body makes. A law of the design and a named rule rest on the laws of std alone. If one reads an op of an interface, it also takes what the interface promises, and then it shows no promise and no type. `may_rest_on` in `crates/language/fair-interp/src/interp/session.rs` decides this.

A goal that a step keeps a rule can also hold because no run reaches a state that breaks it. `Prover::decide` in `crates/language/fair-prove/src/prover.rs` holds this order.

`fair-prove` does not name `fair-compare`. It calls its own trait `Shows`, and `AnySize` in `crates/language/fair-check/src/any_size.rs` implements that trait with the comparison.

Work is counted in steps and not in seconds, so a slow machine gets the same verdict as a fast one.

### What the solver answers

`Answer` in `crates/language/fair-solve/src/answer.rs` has three cases:

| Answer | Meaning |
|---|---|
| `Proved` | The goal holds wherever the given facts do. It lists the facts that were enough |
| `Refuted` | The goal fails in the model that comes with the answer |
| `Unanswered` | Neither was shown. It says why: a limit, a property of the question such as a product of two unknowns, or a fault of the solver |

`Unanswered` is normal. Never turn it into an answer of the solver. The check reports it as an `undecided` error, which says what to state so that it can be answered.

### What a verdict says

The prover returns a `Decided`: the goal together with its verdict. `Decided::decision` gives one of four words: `holds`, `breaks`, `undecided` or `faulted`. A faulted goal is one the checker could not ask, which is a bug in the checker and not in the design.

A verdict that holds also has an `EvidenceKind`, defined in `crates/language/fair-prove/src/verdict/ruling.rs`. Some kinds show the goal and some do not:

| Evidence | Shown | What it means |
|---|---|---|
| `computed` | Yes | Evaluation decided it |
| `proved` | Yes | The solver or the comparison proved it |
| `satisfied` | Yes | The solver found values that meet it, which is all it asks |
| `vacuous` | Yes | The case it is about never occurs |
| `unstated` | Yes | The calls of the step state no rule |
| `unwritten` | Yes | The step changes nothing that the goal reads |
| `kept` | Yes | Only a value that nothing states could break it, and the type of that value keeps it sound |
| `runs` | Yes | Only a state that no run reaches could break it |
| `stated` | No | It is a law of a function with no body, and no contradiction was found |
| `stated_undecided` | No | It is such a law, and the search did not decide whether it can hold |
| `up_to` | No | It was computed at each value up to a stated size, and not past it |

> [!WARNING]
> `holds` alone does not mean shown. Call `EvidenceKind::shows` before you report a goal as proved. The check reports `stated` and `up_to` as *gaps*: goals that hold and are not shown. It reports `stated_undecided` as an error.

## What is built once and kept

You load `Std` once and share it between designs. A `Design` is a cheap handle over one `DesignRead` in `crates/language/fair-lang/src/design.rs`. `Design::load` only reads the files and follows the keys. Each later stage is built when something first asks for it, and is then kept. These are the main ones:

| Field of `DesignRead` | What it keeps |
|---|---|
| `designed` | The model and its interpretation |
| `deliverables` | The *deliverables* resolved over the model: what the project says it ships |
| `uses` | Every name that the design's files write |
| `found` | The findings and the ledger of the check |

An edited design is a new `Design`, so nothing that is kept ever has to be cleared.

Only a check with the default limits is kept in `found`. `fair check --work-limit` and `--timeline-limit` compute the findings again and store nothing. Otherwise later readers would get verdicts that a small limit left undecided. `design/language/stages.fair` states this rule as the machine `found_stage`.

Between runs, `fair check` keeps a `Shown` for each design in the user's cache folder: the text it read, and the goals that hold. `fair-kept` reads and writes that folder. A program that gives its `Std` the same place, with `keeping_checks`, has every check of its designs start there. The next check reads the old text beside the new one and takes the reach of the change from `impact_graph`, as `fair poke` and the comparison of two designs do. A goal that is kept and that the change does not reach keeps its row of the ledger and is not asked. Goals that broke or were not decided are always asked again.

## Follow a change through the crates

### An operator

The operator `⊆` says that one set lies within another. First ask whether you need an operator. A function in `crates/language/fair-std/std/` is often enough, as `disjoint` in `sets.fair` is. If typing can lower your operator to core terms that exist, you need only the token, operator and typing rows below. An operator with a meaning of its own needs every row:

| Part | File | What is there |
|---|---|---|
| Token | `crates/language/fair-syntax/src/token.rs` | `Punct::SubsetOf`. An operator spelled as a word, such as `before`, stands in `word.rs` instead |
| Operator | `crates/language/fair-syntax/src/ops.rs` | `Between::SubsetOf`, its row in the table of levels, and a method of `InfixFold`. The level says how tightly it binds: `⊆` stands with the comparisons |
| Core term | `crates/language/fair-terms/src/forms.rs` | `Operation::Subset`. `handles.rs`, `anti_theatre.rs` and `shown.rs` beside it match on it |
| Typing | `crates/language/fair-elab/src/ops.rs` and `lower.rs` | The check that both sides are sets, and `lower_subset`, which makes the term |
| Meaning | `crates/language/fair-interp/src/interp/forms.rs` | `subset_of`, which gives the term its one meaning through the trait `Theory` in `theory.rs`. `compared.rs` and `precondition.rs` match on the term too |
| Domains | `crates/language/fair-interp/src/eval/domain.rs`, `crates/language/fair-interp/src/cost.rs` and `crates/language/fair-prove/src/lower/solving.rs` | `Theory::subset` for values, for walks and for the solver. Values use `ValueOf::subset` in `crates/language/fair-value/src/lib.rs` |
| Recorded question | `crates/language/fair-core/src/write.rs` | `Theory::subset`, which writes the word `subset` |
| SMT-LIB | `crates/fair-model/tests/questions/smt.rs` | The word `subset` as a script for Z3 |
| Comparison, Lean | `crates/language/fair-compare/src/read.rs`, and `Syntax.lean`, `Decode.lean` and `Prim.lean` in `lean/FairCore/` | The word `subset`, with its meaning for each reader |
| Reach of an edit | `crates/language/fair-lang/src/reach.rs` | A match over the term |

The compiler finds most of these places for you, one crate at a time. When you add a method to `Theory`, `cargo check -p fair-interp` names each domain in that crate that lacks it.

> [!WARNING]
> The compiler does not find the readers of recorded questions. In `read.rs`, the Lean files and the tests `smt.rs` and `small.rs` in `crates/fair-model/tests/questions/`, an operator is a word in data. Search each for `subset`, and add your word at every place you find. `read.rs` has three.

Then change what stands around the code:

- **Grammar.** `crates/language/fair-syntax/GRAMMAR.txt` is generated, and a test compares it with the grammar that reads. In `crates/language`, run `cargo run -p fair-syntax --example file -- --grammar fair-syntax/GRAMMAR.txt`.
- **Reference.** Describe the operator in `crates/language/fair-lang/LANGUAGE.md`, and copy that file to `plugin/skills/fair-compact/LANGUAGE.md`. CI fails when the two differ.
- **Every form.** The designs in `crates/language/fair-elab/tests/whole/` write each part of the grammar. Add a line with your operator, or any other form you add to the grammar. The test `elaboration_leaves_out_nothing_that_a_design_says` names each part that no design there writes, and each that elaboration does not read.
- **Tests.** Add it to `crates/language/fair-syntax/src/tests/terms.rs`, to the tests in `crates/language/fair-check/src/tests/`, and to the random claims in `crates/fair-model/tests/questions/random.rs`, which `small.rs` beside it evaluates. `crates/language/fair-lang/tests/all/std_names.rs` lists the signs that the reference may use.
- **Design.** Search `design/language` for `subset_of` and `is_subset`. The token, the core term, the computed value and its law each have a line there.

To see how an operator is recorded, run `fair questions DIR` on a small design that has a rule about it. To see the script that Z3 gets, add the design as a case in `crates/language/fair-lang/tests/cases-next/` and set `FAIR_Z3_SCRIPTS` to a folder when you run the [tests that ask Z3](#where-z3-and-lean-stand). They keep the scripts of each case there.

### A finding code

`deliver.path` reports a deliverable whose path is invalid, so it is left out. A deliverables finding code lives in `crates/language/fair-deliver/src/findings.rs` (`DeliverCode`, exported through `CODES` and joined into `LANGUAGE` in `crates/language/fair-lang/src/language.rs`). A language finding code touches five places:

1. The code is a variant of an enum in `crates/language/fair-check/src/codes.rs`. Its attribute gives the word and the severity, and its doc comment is the text that `fair reference kinds` prints.
2. `KINDS` in the same file lists the enum. `crates/language/fair-lang/src/language.rs` gathers the kinds of every crate, and does not compile when two codes have the same spelling.
3. The check puts findings in the `Report` (or adds goals to `Asked`).
4. `run` in `crates/language/fair-check/src/suite.rs` calls the check.
5. The tests live in `crates/language/fair-check/src/tests/`.

Parsing, names, types, elaboration and the model declare codes of their own. Look in `src/code.rs` of `fair-syntax`, and in `src/codes.rs` of `fair-names`, `fair-types`, `fair-elab` and `fair-sema`.

## Where Z3 and Lean stand

Z3 and Lean are for the development of fair-lang. They test the checker from outside. No crate and no command uses either, so a person who uses `fair` or the crates needs neither.

Both read `Questions`, defined in `crates/language/fair-core/src/question.rs`. It holds the recorded questions of one design: the goals, and the data types, functions, facts and machines they read. `fair questions` prints it as JSON. It does not use the code in `crates/language/fair-prove/src/lower/` that lowers goals for the solver. A mistake in that code can therefore show up as a difference between Z3 and the checker.

**Z3.** The tests in `crates/fair-model/tests/questions/` turn the recorded questions of each case design into scripts, ask Z3, and compare the result with the checker's verdict. They leave out goals that evaluation alone decides and goals about whole runs. The type `Stands` in `z3.rs` names the outcome:

| `Stands` | Meaning |
|---|---|
| `Same` | Both say that the goal holds, or both say that it breaks |
| `Otherwise` | One says that it holds and the other that it breaks |
| `Apart` | One of them does not decide it |

`Otherwise` fails the test, unless the list `OTHERWISE` in `main.rs` gives the reason. Z3 does not know which states a run reaches. If a goal holds with the evidence `runs` and Z3 finds a break, the outcome is `Apart`.

**Lean.** The folder `lean/` gives each term form a meaning in Lean 4. `Std.lean`, `Promises.lean` and `Rules.lean` in `lean/FairCore/` prove what `lean/std.json` holds, but for the few laws that `Std.lean` lists as assumed: the laws of std, what std states of functions with no body, and rules under functions. The program `faircases` in `lean/Cases.lean` computes known calls and compares its values with those of the evaluator. [lean/README.md](../lean/README.md) lists what those proofs trust.

## The repository describes itself

The folder `design/` is a design of these crates, written in `.fair`. Its folders follow the crates: `design/language/solve` describes `fair-solve`, and `design/foundation`, `design/model` and `design/cli` describe the rest. `design/docs` describes these pages. Read the design of a crate before you change the crate, because it states the promises that the code has to keep.

You can ask about any part by name, from the top of the repository:

- `fair show language.solve.Answer --dir design` prints one node.
- `fair refs language.solve.Answer --dir design` lists each place that reads it.
- `fair walk design language.solve` prints a whole folder from its entry points down.

A table of ties in the folder `design/meta/` links each node to the code that carries it and to the tests that test it. `fair check` checks the design alone. It does not compare the design with the code.

When you change what a crate promises, change its design in the same commit. Then run `fair fmt design`.

## Before you open a pull request

While you work, test the crate you are changing, such as `cargo test -p fair-core-ids`. Then run what `.github/workflows/ci.yml` runs, from the top of the repository:

1. Check the format with `cargo fmt --all -- --check`.
2. Run the lints with `cargo clippy --workspace --all-targets -- -D warnings`.
3. Check that the program compiles without the features only tests use, with `cargo check -p fair-cli`.
4. Run the tests with `cargo nextest run --workspace`, and the doc tests with `cargo test --workspace --doc`. The first needs `cargo-nextest`. It also builds `target/debug/fair`, which the steps below run.
5. Check the dependencies with `cargo deny check`, which needs `cargo-deny`.
6. Compare the two copies of the reference with `diff -u crates/language/fair-lang/LANGUAGE.md plugin/skills/fair-compact/LANGUAGE.md`.
7. Check the design with `./target/debug/fair fmt --check design` and `./target/debug/fair check design`. The second takes a few minutes. It passes with 0 errors and 0 warnings. It also prints notes, which do not fail it.
8. Check `examples/todo/design` with its trace and its probes, with the commands at the end of the `design` job in `ci.yml`.

If you changed a term form, an operator, a law or std, also hold the checker against Z3 and Lean. You need `z3` and Lean's `lake` on your `PATH`:

```bash
(cd lean && lake build)
cargo test --workspace --test questions -- --ignored
cargo test --workspace --test table -- --ignored
```

CI runs all three commands for every pull request, whatever you changed.

The lints in `Cargo.toml` refuse `unsafe`, `todo!` and dead code. `clippy.toml` refuses calls that belong to one crate, such as decoding JSON outside `fair-form`. When it stops you, call the crate that owns the job instead.
