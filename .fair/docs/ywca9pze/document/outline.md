## Commands by purpose

```fair
pub enum Command =
| check {
    at: DirThenPart = [] via positional,
    json: bool = false,
    work_limit: (int where self > 0)? = none,
    timeline_limit: (int where self > 0)? = none,
    strict_deliverables: bool = false
  }
| fmt { dir: path = "design" via positional, check: bool = false }
| verify {
    dir: path = "design" via positional,
    emit: path? = none,
    traces: path? = none,
    witnesses: path? = none,
    require_coverage: bool = false,
    product: bool = false,
    tlc: bool = false,
    z3: bool = false,
    z3_seconds: (int where self ≥ 0) = z3_wait,
    z3_std: bool = false,
    probes: bool = false,
    probes_dir: path? = none,
    write_probes: bool = false,
    strict_deliverables: bool = false
  }
| surface { dir: path = "design" via positional }
| questions {
    dir: path = "design" via positional,
    known: (int where self ≥ 0)? = none,
    std: bool = false,
    laws: bool = false,
    judged: bool = false
  }
| obligations { dir: path = "design" via positional }
| audit { dir: path = "design" via positional }
| same { dir: path = "design" via positional, base: path }
| walk { at: DirThenPart = [] via positional }
| blind { dir: path via positional, out: path via positional }
| poke { at: DirThenPart = [] via positional }
| view { view: text via positional, output: text via positional, dir: path = "design" }
| reference { topic: text? = none via positional }
| costs { at: DirThenPart = [] via positional, json: bool = false }
| show { node: text via positional, dir: path = "design" }
| refs { node: text via positional, dir: path = "design" }
| `interface` {
    folders: list[text] = [] via positional,
    view: bool = false,
    dir: path = "design"
  }
| grants { component: text via positional, dir: path = "design" }
| shape { at: DirThenPart = [] via positional, list: Listed? = none }
| untyped { dir: path = "design" via positional, list: bool = false }
| open { dir: path = "design" via positional }
| explain {
    rule: text via positional,
    dir: path = "design",
    work_limit: (int where self > 0)? = none,
    timeline_limit: (int where self > 0)? = none
  }
| profile {
    filter: text? = none via positional,
    dir: path = "design",
    top: (int where self ≥ 0) = 20,
    all: bool = false,
    undecided: bool = false,
    min_ms: (int where self ≥ 0) = 0,
    work_limit: (int where self > 0)? = none,
    timeline_limit: (int where self > 0)? = none
  }
| render { nodes: list[text] = [] via positional, annotated: bool = false, dir: path = "design" }
| version
via program { name = "fair" }
```
tie: carries z01p8b9c:src/cli.rs <OutputFrom as std::str::FromStr>::Err
tie: carries z01p8b9c:src/cli.rs <OutputFrom as std::str::FromStr>::from_str
tie: carries z01p8b9c:src/cli.rs Cli
tie: carries z01p8b9c:src/cli.rs Command
tie: carries z01p8b9c:src/cli.rs OutputFrom
tie: carries z01p8b9c:src/cli.rs OutputFrom::read
```fair
pub enum Purpose =
| check_and_format
| ask_why
| run_the_machines
| compare_and_test_the_design
| read_a_design
| look_things_up
```
```fair
pub fn purpose_of(c: Command) → Purpose
  | check { etc } → Purpose.check_and_format
  | Command.fmt { etc } → Purpose.check_and_format
  | explain { etc } → Purpose.ask_why
  | profile { etc } → Purpose.ask_why
  | audit { etc } → Purpose.ask_why
  | open { etc } → Purpose.ask_why
  | costs { etc } → Purpose.ask_why
  | untyped { etc } → Purpose.ask_why
  | verify { etc } → Purpose.run_the_machines
  | view { etc } → Purpose.run_the_machines
  | same { etc } → Purpose.compare_and_test_the_design
  | poke { etc } → Purpose.compare_and_test_the_design
  | blind { etc } → Purpose.compare_and_test_the_design
  | walk { etc } → Purpose.read_a_design
  | show { etc } → Purpose.read_a_design
  | refs { etc } → Purpose.read_a_design
  | render { etc } → Purpose.read_a_design
  | `interface` { etc } → Purpose.read_a_design
  | grants { etc } → Purpose.read_a_design
  | shape { etc } → Purpose.read_a_design
  | surface { etc } → Purpose.read_a_design
  | obligations { etc } → Purpose.read_a_design
  | questions { etc } → Purpose.look_things_up
  | reference { etc } → Purpose.look_things_up
  | version → Purpose.look_things_up
```

## Exit codes

```fair
pub enum Outcome =
| passed via `exit` { code = 0 }
| failed via `exit` { code = 1 }
| refused via `exit` { code = 2 }
```
tie: carries z01p8b9c:src/app.rs Outcome
tie: carries z01p8b9c:src/main.rs main

## Name the design and a part of it

```fair
pub type DirThenPart = list[text] where length(self) ≤ 2
```

## Read a finding

```fair
pub record FindingLine { severity: text, code: text, place: text, node: text, message: text }
```
```fair
pub const finding_line: template[FindingLine] = "{severity}[{code}] {place} {node}: {message}"
```
```fair
pub enum ReadersMark = before_the_step | after_the_step
```
```fair
pub fn mark_of(field: text, mark: ReadersMark) → text = (
  match mark | ReadersMark.before_the_step → field | ReadersMark.after_the_step → field ++ "'"
)
```

## What `fair` needs

```fair
pub enum Tool = z3 | tlc
```
```fair
pub fn tool_for(c: Command) → set[Tool] = (
  match c
  | Command.verify { @z3, @tlc, etc } → (
    (match z3 | true → { Tool.z3 } | false → {}) ∪ (match tlc | true → { Tool.tlc } | false → {})
  )
  | _ → {}
)
```
```fair
pub fn without_the_tool(needed: set[Tool], there: set[Tool]) → Outcome? = (
  match needed ⊆ there | true → none | false → Outcome.refused
)
```
```fair
rule r_only_verify_asks_another_program must then ∀ c ∈ Command · tool_for(c) ≠ {} ⇒ c is verify
```

## Which commands write files

```fair
enum Written =
| design_files
| lowered_files
| solver_scripts
| blind_copy
| witness_file
| probe_tables
```
```fair
fn written_by(c: Command) → set[Written] = (
  match c
  | Command.fmt { check = false, etc } → { Written.design_files }
  | Command.blind { etc } → { Written.blind_copy }
  | Command.verify { @emit, @witnesses, @write_probes, @z3, etc } → (
    (match z3 ∧ emit ≠ none | true → { Written.solver_scripts } | false → {})
    ∪ (match emit = none | true → {} | false → { Written.lowered_files })
    ∪ (match witnesses = none | true → {} | false → { Written.witness_file })
    ∪ (match write_probes | true → { Written.probe_tables } | false → {})
  )
  | _ → {}
)
```

