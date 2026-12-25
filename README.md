# fair-lang

`fair-lang` is the compact `.fair` design language, its static checker and SMT prover, its explicit-state model checker and trace verifier, and the standalone `fair` command-line tool.

Write types, interfaces, data flows, state machines, graded rules, cost budgets, and open questions in plain `.fair` files. Check them statically for unhandled state transitions, violated invariants, flow mismatches, secret leaks, wait bounds, and algorithmic blowups. Lower state machines to TLA+, run built-in BFS model checking, verify JSONL execution traces from any language, and run declarative TOML probes against the real environment.

New to `.fair`? Read [docs/getting-started.md](docs/getting-started.md) and work through [examples/todo/README.md](examples/todo/README.md).

## Install

### Prebuilt binaries (Linux and macOS)

Prebuilt release archives for Linux (`x86_64-unknown-linux-gnu`) and macOS Apple Silicon (`aarch64-apple-darwin`) are published on [GitHub Releases](https://github.com/Nebopolis/fair-lang/releases) for each `v*` tag.

On Linux (`x86_64`), download the release archive and its checksum file, verify the digest, and install `fair` on your `PATH`:

```bash
VERSION=v1.0.0
TARGET=x86_64-unknown-linux-gnu
BASE="https://github.com/Nebopolis/fair-lang/releases/download/${VERSION}"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz.sha256"
sha256sum -c "fair-${VERSION}-${TARGET}.tar.gz.sha256"
tar -xzf "fair-${VERSION}-${TARGET}.tar.gz"
install -Dm755 "fair-${VERSION}-${TARGET}/fair" "${HOME}/.local/bin/fair"
```

On macOS (`arm64`), download and verify with `shasum`, install `fair`, and clear the download quarantine flag if Gatekeeper blocks an unsigned binary:

```bash
VERSION=v1.0.0
TARGET=aarch64-apple-darwin
BASE="https://github.com/Nebopolis/fair-lang/releases/download/${VERSION}"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz.sha256"
shasum -a 256 -c "fair-${VERSION}-${TARGET}.tar.gz.sha256"
tar -xzf "fair-${VERSION}-${TARGET}.tar.gz"
mkdir -p "${HOME}/.local/bin"
cp "fair-${VERSION}-${TARGET}/fair" "${HOME}/.local/bin/fair"
chmod +x "${HOME}/.local/bin/fair"
xattr -d com.apple.quarantine "${HOME}/.local/bin/fair" 2>/dev/null || true
```

Ensure `${HOME}/.local/bin` is on your `PATH`, then verify with `fair version`.

### Build from source

Building from source requires Rust 1.94 or later (see `rust-toolchain.toml`) and a C compiler (for example `gcc` or `clang` on Linux, or Xcode Command Line Tools on macOS):

```bash
cargo install --locked --git https://github.com/Nebopolis/fair-lang fair-cli
```

Or install from a local checkout:

```bash
cargo install --locked --path crates/fair-cli
```

### Claude Code plugin

This repository is a Claude Code plugin marketplace (`fair-lang`) that installs the `fair-compact` skill for authoring, formatting, and checking `.fair` designs:

```bash
claude plugin marketplace add Nebopolis/fair-lang
claude plugin install fair-lang@fair-lang
```

To update the plugin later:

```bash
claude plugin marketplace update fair-lang
claude plugin update fair-lang@fair-lang
```

## Quick start

Check the included todo example design:

```bash
fair fmt --check examples/todo/design
fair check examples/todo/design
fair verify examples/todo/design --probes --require-coverage
```

Generate covering witness traces and verify them back against the model:

```bash
fair verify examples/todo/design --witnesses /tmp/todo.jsonl
fair verify examples/todo/design --traces /tmp/todo.jsonl --require-coverage
```

Read the built-in language reference at any time:

```bash
fair reference
fair reference grammar
fair reference kinds
fair reference std
fair reference std.store
```

## CLI commands

| Command | Purpose |
|---|---|
| `fair check [DIR] [SCOPE]` | Run syntax, name, type, flow, cost, and step-proof checks. Exits 0 with no errors or warnings (notes do not fail). Supports `--json`, `--work-limit`, `--timeline-limit`, and `--strict-deliverables`. |
| `fair fmt [DIR]` | Format `.fair` files into canonical spelling and mint `meta/ids.tsv` keys. Use `--check` for CI. It fails while a changed node could own several rows that a tie may name. |
| `fair verify [DIR]` | Lower state machines, run built-in BFS model checking (`--product`, `--tlc`), emit `.tla`/`.cfg` (`--emit`), generate (`--witnesses`) or verify (`--traces`) `# fair-trace 1` JSONL traces, and run TOML probes (`--probes`, `--probes-dir`, `--write-probes`, `--require-coverage`). `--z3` asks an installed Z3 each goal the checker decides, and exits 1 where Z3 finds otherwise. `--z3-std` asks it std's laws too, `--z3-seconds` bounds each question, and `--emit` keeps the SMT-LIB scripts. |
| `fair questions [DIR]` | Print every question the checks ask as JSON for a prover outside the checker. `--judged` adds what the checker decides, and `--known <CALLS>` prints questions whose answer is yes, to test such a prover. `--laws` prints the laws of std a question may be given, which `lean/std.json` holds and `lean/FairCore/Std.lean` proves. |
| `fair surface [DIR]` | Print the deterministic derived surface projection of a design. |
| `fair obligations [DIR]` | List every derived statement and its count by kind. |
| `fair audit [DIR]` | Summarize proved rules, rules nothing shows, assumptions, failed rules, and state machines. |
| `fair same [DIR] --base <DIR>` | List each node a change reached: `same` where only the names in it changed or the check shows old and new equal for every input, `look` with the reason where it does not, and `new` or `gone`. A new or gone `helper` is private, has a body and says nothing but through what reads it. |
| `fair poke [DIR] [SCOPE]` | Make each small change of the design, or of one folder or node, and check it again. List the changes that go unnoticed: nothing the design claims rests on what they change. A change drops a condition, a negation, a guard or a list of calls, or swaps an operator, a quantifier, a truth, a number or an answer. Rules and attributes are not changed. |
| `fair walk [DIR] [SCOPE]` | Read the design from its entrypoints down. A folder, a section or the whole design prints its nodes by layer: first the entrypoints, then what each layer reads. A node prints its lines, the rules it is held to, what it trusts, and what to open next. |
| `fair blind DIR OUT` | Write a copy of the design into an empty folder with opaque names, other letters in each text and no comments. Print what each name of the copy stands for. The copy checks as the design does, except where a rule rests on the letters of a text or a name. A word that the design shares with std or the language stays. |
| `fair costs [DIR] [REGION]` | List `cost.budget` commands costliest first. Supports `--json`. |
| `fair view <VIEW> <OUTPUT>` | Check rendered command output (file or `-` for stdin) against a `view.view` layout. |
| `fair shape [DIR]` / `untyped [DIR]` / `open [DIR]` | Report structural shape counts, untyped expressions, and open holes, debts, or questions. |
| `fair show <NODE>` / `refs` / `interface` / `grants` / `explain` / `profile` / `render` | Inspect nodes, references, folder exports, flow grants, rule proofs, and prover telemetry. Pass `--dir <DIR>` when the design is not at `./design`. |
| `fair reference [TOPIC]` | Print the language grammar, finding codes, or standard library sources. |
| `fair version` | Print the `fair` version and supported `.fair` language version. |

A command that reads a design exits 2 when the folder holds none. The error names the folder, and the `design/` below it when you give a project's folder. A scope, node, filter, trace file or probe directory that matches nothing also exits 2. When a file does not parse, a command answers from the other files, names the one it left out and exits 1.

## Standalone checking of deliverable declarations

Designs authored for external harnesses such as [fairbanks](https://github.com/Nebopolis/fairbanks) declare targets with `via deliver.code { ... }`, `via deliver.workspace { ... }`, `deliver.verify { ... }`, or custom `deliver.<kind>` records. By default, `fair check` validates the design and all standard `deliver` framework fields (`path`, `reach`, `covers`, `ephemeral`, `public`), skips target-specific fields, and emits an informational `note[std.unregistered_deliverable]` without failing the check. Pass `--strict-deliverables` to reject unregistered deliverable kinds as errors.

## Documentation

- [Getting started](docs/getting-started.md)
- [Todo example walkthrough](examples/todo/README.md)
- [Language specification](crates/language/fair-lang/LANGUAGE.md)
- Claude Code skill: [plugin/skills/fair-compact/SKILL.md](plugin/skills/fair-compact/SKILL.md)

## Workspace layout

- `crates/foundation/`: core identifiers, values, forms (`fair-form`), and OS I/O boundary (`fair-os`)
- `crates/language/`: parser (`fair-syntax`), resolver (`fair-names`), type checker (`fair-types`), elaborator (`fair-elab`), semantic model (`fair-sema`), interpreter (`fair-interp`), SMT solver (`fair-solve`), prover (`fair-prove`), recorded questions and their SMT-LIB scripts (`fair-core`), a reader that shows goals hold at any size (`fair-compare`), checker (`fair-check`), standard library (`fair-std`), deliverable framework (`fair-deliver`), formatter and editor (`fair-edit`), and facade (`fair-lang`)
- `crates/fair-model/`: TLA+ lowering, built-in BFS and TLC model checking, Z3 as a second prover, JSONL trace conformance, and TOML probes
- `crates/fair-cli/`: standalone `fair` binary
- `lean/`: the meaning of every recorded question in Lean 4, which `lake build` checks. CI runs each known call through it and compares the value with the evaluator's.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
