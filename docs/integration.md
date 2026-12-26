# Put fair into something else

This page shows how to run `fair` in a CI job, check what a program did against its design, check a fact about the computer it runs on, and read a design from a tool of your own. A design is a folder of `.fair` files, in most projects `design/`. If you have not written one yet, start with [Getting started](getting-started.md).

## Pick your way in

| You want to | You use | Section |
|---|---|---|
| Fail a build when the design is wrong | Exit codes of three commands | [Check a design in CI](#check-a-design-in-ci) |
| Show findings in another program | `fair check --json` | [Read the findings as JSON](#read-the-findings-as-json) |
| Show that a program follows its design | A trace file | [Check a program with traces](#check-a-program-with-traces) |
| Show that a computer is what the design expects | Probe files | [Check the computer with probes](#check-the-computer-with-probes) |
| Check designs inside a Rust program | The library | [Use the checker as a library](#use-the-checker-as-a-library) |
| Declare what your own tool builds | A deliverable kind | [Declare a deliverable kind of your own](#declare-a-deliverable-kind-of-your-own) |
| Prove a design's claims with another prover | `fair questions` | [Ask a prover of your own](#ask-a-prover-of-your-own) |

You need `fair` on your `PATH`, which the [README](../README.md) shows how to install. Some sections also use Python 3 and `jq`. The runs below start in a folder `try` that holds a copy of the examples. Make it once:

```bash
git clone https://github.com/Nebopolis/fair-lang
mkdir try
cp -r fair-lang/examples try/
cd try
```

In the output on this page, `...` stands for lines left out. A last line `[exit N]` gives an exit code other than 0, which `fair` does not print.

## Check a design in CI

Put this file in your project as `.github/workflows/fair.yml`. It installs `fair` from a release, checks the archive against its checksum, and runs three commands on the design in `design/`. Set `VERSION` to one of the [releases](https://github.com/Nebopolis/fair-lang/releases) and `TARGET` to the platform of the runner.

```yaml
name: Design

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  design:
    runs-on: ubuntu-latest
    env:
      VERSION: v1.0.0
      TARGET: x86_64-unknown-linux-gnu
    steps:
      - uses: actions/checkout@v4
      - name: Install fair
        run: |
          BASE="https://github.com/Nebopolis/fair-lang/releases/download/${VERSION}"
          cd "$RUNNER_TEMP"
          curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz"
          curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz.sha256"
          sha256sum -c "fair-${VERSION}-${TARGET}.tar.gz.sha256"
          tar -xzf "fair-${VERSION}-${TARGET}.tar.gz"
          echo "${RUNNER_TEMP}/fair-${VERSION}-${TARGET}" >> "$GITHUB_PATH"
      - name: Format
        run: fair fmt --check design
      - name: Check
        run: fair check design
      - name: Verify the state machines and run the probes
        run: fair verify design --probes --require-coverage
```

> [!NOTE]
> The `v1.0.0` archive has no `fair questions`, and its JSON has no `files`. Its `fair check` does not report rules that cannot all hold where a state machine starts, or a step to another state that breaks a condition of the record. Its `fair verify` exits 0 for a design with nothing to verify, for a trace with no event, for a design with a file that does not parse, for a state machine that rests on an error of the design, and for full coverage by a probe that never ran. It also does not check the values in `fields`, and it refuses a trace line for an event that changes nothing. For what this page describes, build from source with `cargo install --locked --git https://github.com/Nebopolis/fair-lang fair-cli`.

- `fair fmt --check` writes nothing. It names each file that `fair fmt` would change and exits 1. To repair that, run `fair fmt design` and commit the result with `design/meta/`. That folder holds the key of each part of the design, a fixed short name that stays when you rename the part.
- `fair check` looks for mistakes and tries to prove each rule. An error or a warning fails it. A note does not. A rule that `fair` can neither prove nor refute is a warning, so it fails too.
- `fair verify` walks through every state of each state machine in the design. With `--probes` it also runs the files in `verify/probes/`, next to `design/`.

`fair verify` exits 2 when it has nothing to do and when the design has an error, such as a line that does not parse or a name that stands for nothing. Drop `--probes --require-coverage` if your design has no probe file. Drop the whole last step if it has neither a probe file nor a state machine.

You can run the same commands on your own computer first:

```console
$ fair fmt --check examples/todo/design
read 4 .fair files, 0 files to change
$ fair check examples/todo/design
...
summary: 0 errors, 0 warnings, 6 notes in 4 .fair files
$ fair verify examples/todo/design --probes --require-coverage
[builtin-bfs] item_lifecycle: passed (5 states, 25 transitions, diameter 2)
checked 1 machines in 4 .fair files
[probe] [verified] rustc_version (toolchain rustc_version) = `rustc 1.100.1 (20ddd0171 2026-11-25)` version [source: https://www.rust-lang.org/]
[probe] grounded 0/0 observed nodes
```

`[builtin-bfs]` is the walk through a state machine. `diameter 2` says that every state is at most two steps from the first one. The last line counts the facts that the design marks as observed, and this design marks none. [Check the computer with probes](#check-the-computer-with-probes) explains them. The probe of this example asks for `rustc`, so it needs Rust on your computer.

### Read the exit code

| Code | Meaning |
|---|---|
| 0 | The command did its work and found nothing that fails |
| 1 | It found something that fails, such as a file to format, a broken rule or a wrong trace |
| 2 | It could not do its work, for example because the folder holds no design |

A build passes only when all three commands exit 0. In a script, test for "not 0" and never for "is 1", or a mistyped folder passes.

## Read the findings as JSON

`fair check --json` prints one JSON object on one line. The exit code is the same as without `--json`.

```console
$ fair check examples/todo/design --json > findings.json
$ jq '{ok, files, errors, warnings, notes}' findings.json
{
  "ok": true,
  "files": 4,
  "errors": 0,
  "warnings": 0,
  "notes": 6
}
```

| Field | What it holds |
|---|---|
| `ok` | `true` when there is no error and no warning |
| `files` | How many `.fair` files were read |
| `errors`, `warnings`, `notes` | How many findings of each severity there are |
| `findings` | A list, in which each finding has `severity`, `code`, `at` and `message` |
| `unregistered_deliverables` | The [deliverable kinds](#declare-a-deliverable-kind-of-your-own) `fair` does not know. The field is left out when there are none. |

`at` is the file inside the design folder and the line, such as `items.fair:21`. A CI step stops at the first command that fails, so keep the exit code while you read the report. This script prints only the findings that fail the check, then exits as `fair` did:

```bash
code=0
fair check design --json > findings.json || code=$?
jq -r '.findings[] | select(.severity == "error" or .severity == "warning") | "\(.at) \(.code) \(.message)"' findings.json
exit $code
```

When the command exits 2, it prints no JSON. The reason is on standard error.

## Check a program with traces

A trace is a file in which your program writes one line for each step it takes. `fair verify --traces` holds each line against the state machine in the design. The program can be in any language.

The example `examples/door` has this machine:

```fair
machine door_life over front.state on door_event initial closed terminal locked otherwise stay
  closed on unlatch → open
  closed on bolt → locked
  open on shut → closed
```

The program `examples/door/door.py` works a door and writes the trace:

```python
import json


class Door:
    def __init__(self, log, name):
        self.state, self.log, self.name = "closed", log, name
        self.write("INIT", self.state)

    def write(self, event, after):
        line = {"machine": "door_life", "instance": self.name, "state": self.state, "event": event, "next": after}
        self.log.write(json.dumps(line) + "\n")
        self.state = after

    def unlatch(self):
        self.write("unlatch", "open")

    def shut(self):
        self.write("shut", "closed")

    def bolt(self):
        self.write("bolt", "locked")


with open("door.jsonl", "w") as log:
    log.write("# fair-trace 1\n")
    front = Door(log, "front")
    front.unlatch()
    front.shut()
    front.bolt()
```

Run it, then check the trace:

```console
$ python3 examples/door/door.py
$ cat door.jsonl
# fair-trace 1
{"machine": "door_life", "instance": "front", "state": "closed", "event": "INIT", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "unlatch", "next": "open"}
{"machine": "door_life", "instance": "front", "state": "open", "event": "shut", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "bolt", "next": "locked"}
$ fair verify examples/door/design --traces door.jsonl --require-coverage
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] door.jsonl: conformant (4 events, states 3/3, transitions 3/3)
  door_life: states 3/3, transitions 3/3
checked 1 machines in 1 .fair files
```

To use this in CI, let your tests write the trace and add a step after them that runs `fair verify design --traces trace.jsonl`. Add `--require-coverage` if your tests are meant to take every transition.

### What a trace line holds

The first line, `# fair-trace 1`, names the version of the format. Each line after it is one JSON object:

| Field | Needed | What it holds |
|---|---|---|
| `machine` | yes | The machine's name. Write its whole path, such as `orders.payment_life`, when two folders have a machine of the same name. |
| `state` | yes | The state before the step |
| `event` | yes | The event, or `INIT` for a line that only states the first state |
| `next` | yes | The state after the step |
| `instance` | no, but always write it | Which object took the step, such as one door of many. Without it, `fair` does not check that a step starts in the state where the last step ended. |
| `fields` | no | Fields of the machine's state record with their values after the step. A value is `true` or `false`, a whole number, a text, the name of an enum variant without fields, or `null` for `none`. `fair` checks that the record has a field of each name, and that the design allows the step with these values. |
| `inputs` | no | The values the step's event brought, by the name the event gives each, such as `{"late": true}`. `fair` checks that the step's guard holds of them, and that each field an effect sets from one holds what it should. |
| `actions` | no | The calls your program made in the step. The design must declare each one on that transition. |
| `span_ms` | no | How long the step took, in whole milliseconds. `fair` does not judge it. |

### When the trace is wrong

Change the third step of the trace so that shutting the door locks it:

```console
$ sed 's/"event": "shut", "next": "closed"/"event": "shut", "next": "locked"/' door.jsonl > bad.jsonl
$ fair verify examples/door/design --traces bad.jsonl
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] line 4: machine `door_life` has no transition `open` on `shut` → `locked`
[trace] line 5: machine `door_life` instance `front` jumped from `locked` to `closed` before `bolt`
[trace] door_life: uncovered reachable transition `open --(door_event.shut)--> closed`
checked 1 machines in 1 .fair files
[exit 1]
```

Start with the first message. The fault is on line 4. Line 5 is reported only because it starts in `closed`, while the changed line 4 ends in `locked`. Then decide whether the program or the design is wrong.

These are all the ways a trace can fail:

| Message | Cause |
|---|---|
| `has no transition ...` | The design does not allow this step |
| `jumped from ... to ...` | A step of this instance does not start where its last step ended |
| `started in ...` or `first step left ...` | The instance does not begin in an initial state |
| `unknown machine ...` | The design has no machine of that name |
| `... may be each of ...` | Several machines have that last name. Write the whole path |
| `has no declared state field ...` | `fields` names a field the state record does not have |
| `records ...` or `takes in ...`, `which is none of its values` | A field or an input holds a value its type does not have |
| `records ... in the state ...` | The state in `fields` is not the one in `next` |
| `takes ... after which ... is ...` | The step gives the field another value than the one recorded |
| `takes ... whose guard is false of ...` | The fields recorded before the step do not meet the transition's condition |
| `observed unmodeled action ...` | `actions` names a call the transition does not declare |
| `invalid JSONL trace line` | The line is not JSON, or a field is missing or has the wrong type |
| `trace header version ...` | The first line names a version other than 1. `fair` reads no further. |

### Ask for full coverage

A trace that takes only some of the transitions passes. `fair` still lists the ones it did not take. Add `--require-coverage` to fail unless the trace visits every state and takes every transition:

```console
$ head -3 door.jsonl > short.jsonl
$ fair verify examples/door/design --traces short.jsonl --require-coverage
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] door_life: uncovered reachable transition `closed --(door_event.bolt)--> locked`
[trace] door_life: uncovered reachable transition `open --(door_event.shut)--> closed`
[trace] short.jsonl: conformant (2 events, states 2/3, transitions 1/3)
  door_life: states 2/3, transitions 1/3
[trace] door_life: uncovered state `locked`
checked 1 machines in 1 .fair files
[exit 1]
```

`conformant` says that every step is allowed. The run still fails, because the coverage is not full. A step on which the machine stays as it is, by `otherwise stay`, is allowed too, and covers no transition. A state machine that the trace never names does not fail the run. A trace file with no event exits 2.

To see a trace that covers everything, let `fair` write one with `fair verify examples/todo/design --witnesses todo.jsonl`. If `fair` finds no run that takes some transition, it names that transition and exits 1.

### When not all is checked

A trace may leave out a value that a step reads or writes. `fair` then accepts the step if the design allows it for some value there, and says what the trace leaves out. The verdict is then not `conformant`:

```console
$ fair verify examples/todo/design --witnesses todo.jsonl
wrote 74 covering witness events into todo.jsonl
...
$ fair verify examples/todo/design --traces todo.jsonl
[builtin-bfs] item_lifecycle: passed (5 states, 25 transitions, diameter 2)
[trace] todo.jsonl: no mismatch, but not all is checked (74 events, states 5/5, transitions 25/25)
[trace] item_lifecycle: not checked at 13 steps: a trace has no way to record `finished`
...
```

`finished` is a point in time, which a trace cannot hold. The run still exits 0. Read the `not checked` lines. If one says that the trace leaves out a field, let your program record that field in every line. If one says that no step before records a field, also write `instance` in every line, and start each instance with an `INIT` line that holds the field. The other lines name what no trace can show.

## Check the computer with probes

A design can state a fact about the world that no proof can show, such as a limit of the computer. `fair check` takes that fact as true. A probe is a small TOML file with a command that checks whether the fact is true on this computer.

This design is for a server that opens many files. Save it as `limits/design/limits.fair`:

```fair
# fair
use std.observed { fact, observed, outside }

pub component host
  via outside
pub fn open_files_limit → int
  via observed { of = host }
rule r_enough_open_files must by assumption then open_files_limit ≥ 256
  via fact { of = host, source = "the start script of the server" }

pub enum plan = small | large
pub fn files_needed(p: plan) → int
  | small → 64
  | large → 250
  rule r_the_files_suffice must then result ≤ open_files_limit
```

`via observed` marks a value that the world gives. The rule `r_enough_open_files` is the assumption: the limit is at least 256. `via fact` marks it and says where it comes from. `fair check` proves the last rule from it.

A node is any named part of a design. A function or rule marked `via observed` or `via fact` is an observed node, so this design has two. `via outside` marks the computer itself and does not count.

Save the probe as `limits/verify/probes/01_open_files.toml`:

```toml
name = "open_files"
node = "open_files_limit"
rule = "r_enough_open_files"
source = "https://pubs.opengroup.org/onlinepubs/9799919799/utilities/ulimit.html"
metric = "open_files"
unit = "count"
command = "sh"
args = ["-c", "ulimit -n"]
expect_min = 256
```

Run `fair fmt` after you write or change a design, because it gives each new node its key. Then check the design and run the probe:

```console
$ fair fmt limits/design
read 1 .fair files, 1 files written
$ fair check limits/design
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
$ fair verify limits/design --probes --require-coverage
checked 0 machines in 1 .fair files
[probe] [verified] open_files (open_files_limit open_files) = `1048576` count [rule: r_enough_open_files] [source: https://pubs.opengroup.org/onlinepubs/9799919799/utilities/ulimit.html]
[probe] grounded 2/2 observed nodes
```

The number is the limit of the computer that ran it, so yours can differ. `checked 0 machines` says that this design has no state machine.

### What a probe file holds

`fair` runs every `.toml` file in `verify/probes/` in the order of their names. Use `--probes-dir` to name another folder. Each command starts in the folder that holds `design/`. It runs without a shell, so call `sh -c` yourself where you need one.

| Field | Default | What it holds |
|---|---|---|
| `name` | needed | The probe's own name |
| `node` | needed | The node the probe looks at. For a file in a subfolder of the design, put the folder first, as in `server.open_files_limit`. |
| `metric` | needed | What is measured |
| `command` | needed | The program to run |
| `args` | none | Its arguments, as a list |
| `rule` | none | The rule that states the assumption, named as in `node` |
| `source` | none | Where the fact is documented |
| `unit` | empty | The unit of the value |
| `expect_equals` | none | The exact first line of the output |
| `expect_contains` | none | Text that must be somewhere in the output |
| `expect_not_contains` | none | Text that must not be in the output |
| `expect_min`, `expect_max` | none | Bounds for a whole number on the first line |
| `allow_unavailable` | `false` | Whether a command that does not run or does not succeed is accepted |
| `timeout_secs` | 10 | Seconds the command may take. A number below 1 counts as 1, and one above 3600 as 3600. |
| `table` | `"probes"` | Where the value is written back, `"probes"` or `"sizes"` |

The first line is the first one that is not empty. A field that is not in this table is an error, and the run exits 2. A `node` that the design does not have is no error, but the probe then covers nothing. `--require-coverage` shows that.

### What a probe can answer

| Status | Meaning | Fails the run |
|---|---|---|
| `verified` | The command succeeded and every expectation held | no |
| `measured` | The command succeeded and the file states no expectation | no |
| `contradicted` | The command succeeded and an expectation did not hold | yes |
| `failed` | The command did not start, took too long or did not exit 0 | yes |
| `unavailable` | The same as `failed`, with `allow_unavailable = true` | no |

Ask for more than your computer gives to see a contradiction:

```console
$ sed -i 's/expect_min = 256/expect_min = 9000000/' limits/verify/probes/01_open_files.toml
$ fair verify limits/design --probes
checked 0 machines in 1 .fair files
[probe] [contradicted] open_files (open_files_limit open_files) = `1048576` count [rule: r_enough_open_files] [source: https://pubs.opengroup.org/onlinepubs/9799919799/utilities/ulimit.html] observed 1048576 < expect_min 9000000
...
[probe] grounded 0/2 observed nodes
[exit 1]
```

Set `expect_min` back to 256 before you go on. The bound in the probe and the bound in the rule are two separate numbers, so change them together.

### Cover every observed node

The line `grounded 2/2 observed nodes` counts the observed nodes that a probe covers. A probe covers what it names as its `node` and its `rule`, but only when its status is `verified` or `measured`. With `--require-coverage`, the run fails and names each node that no probe covers. So it also fails for a node whose only probe is `unavailable`.

`--require-coverage` needs a trace or probes beside it. Alone, it is a wrong command line and exits 2.

### Keep what the probes saw

`--write-probes` runs the probes and writes what they saw into the design's `meta/` folder:

```console
$ fair verify limits/design --write-probes
...
$ cat limits/design/meta/probes.tsv
# fair-probes 1
probe	node	metric	value	unit	status	rule	source
open_files	open_files_limit	open_files	1048576	count	verified	r_enough_open_files	https://pubs.opengroup.org/onlinepubs/9799919799/utilities/ulimit.html
```

A probe with `table = "sizes"` goes to `meta/sizes.tsv` instead, with its node, value and name. Each run replaces a table with the rows of that run. It leaves a table alone when no probe names it. The `.fair` files never change, and `fair check` does not read these tables.

## Use the checker as a library

`fair-lang` reads, checks and formats designs, and `fair-os` reads the files from disk. `fair-model` runs state machines, traces and probes, so a Rust test can check a trace without starting `fair`. [The API page](api.md) shows how to add the crates and has complete programs.

## Declare a deliverable kind of your own

A deliverable is something a tool builds from a design, such as a package or a page. A design declares it with `deliver.` and the name of its kind. The kinds belong to the tool that builds them, so `fair` knows none by itself.

One such tool is [fairbanks](https://github.com/Nebopolis/fairbanks). It has agents write the code and the documents that a design declares. `fair` only checks the design.

Save this design as `service/design/service.fair`. It declares a kind `service` with a field `port`:

```fair
# fair
via deliver.service { path = "../server", port = "8080" }

pub enum Reply = ok | busy
pub fn status_of(reply: Reply) → int
  | Reply.ok → 200
  | Reply.busy → 503
```

```console
$ fair fmt service/design
read 1 .fair files, 1 files written
$ fair check service/design
note[std.unregistered_deliverable] service.fair:2: deliverable kind `deliver.service` is not registered in this tool; kind-specific fields were not checked
summary: 0 errors, 0 warnings, 1 notes in 1 .fair files
```

`fair` checks the rest of the design and the fields every kind can have: `path`, `reach`, `covers`, `ephemeral` and `public`. It does not check `port`. The note does not fail the check.

Pass `--strict-deliverables` to `fair check` to refuse every kind that `fair` does not know:

```console
$ fair check service/design --strict-deliverables
error[names.unresolved] service.fair:2: `service` names nothing: the folder std.deliver has no member of that name
summary: 1 errors, 0 warnings, 0 notes in 1 .fair files
[exit 1]
```

To have `port` checked as well, register the kind in a Rust program. This one prints the findings and then each service:

```rust
use fair_base::{Name, fixed};
use fair_lang::{
    Covering, Declarations, Design, FieldType, KindDecl, KindField, KindName, Kinds, PlainFolder,
    Std,
};
use fair_os::WorkingTree;

static PORT: KindField = KindField {
    name: fixed!(Name, "port"),
    ty: FieldType::text(),
    about: "the port the service listens on",
};

static SERVICE: KindDecl<PlainFolder, Covering> = KindDecl {
    name: fixed!(KindName, "service"),
    about: "a service, whose program is in the folder at its path",
    fields: &[&PORT],
    scope: Covering,
    form: PlainFolder,
    codes: &[],
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = Kinds::new(vec![(&SERVICE, Vec::new())])?;
    let std = Std::load(&Declarations::new(kinds, Vec::new())?)?;
    let project = std::env::args_os().nth(1).ok_or("give the folder that holds design/")?;
    let design = Design::read(&std, &WorkingTree::at(project.into()))?;
    for finding in design.check(Vec::new()).findings() {
        println!("{finding}");
    }
    for service in design.deliverables().of(&SERVICE) {
        let port = service.deliverable().text(&PORT);
        println!("{} listens on {port}", service.ships());
    }
    Ok(())
}
```

It needs the crates `fair-base`, `fair-lang` and `fair-os`. It exits 0 whatever it finds, so make it exit 1 on an error before you use it in a build. Built as `read-services` and run on the folder `service`, it prints:

```console
$ read-services service
server/ listens on 8080
```

`FieldType::text()` makes `port` a text. If the design says `port = 8080` without quotes, the same program reports `error[types.mismatch] service.fair:2: a text is asked here, and this is a int`.

## Ask a prover of your own

`fair check` proves rules with a prover of its own. `fair questions` prints everything the check asks as JSON. The `v1.0.0` archive does not have this command, so [build `fair` from source](#check-a-design-in-ci) first. Each entry in `goals` is one goal, which is one claim the check must show. The other lists hold what the goals refer to, such as `families` for the data types, `functions` and `facts`.

Save this as `goals.py`. It lists the goals of a design with what `fair` decides of each:

```python
import json
import subprocess

asked = subprocess.run(
    ["fair", "questions", "examples/refund/design", "--judged"],
    capture_output=True, text=True, check=True,
)
for goal in json.loads(asked.stdout)["goals"]:
    print(goal["at"], goal["about"], goal["verdict"], goal["asked"]["k"])
```

```console
$ python3 goals.py
refund.fair:5 cents ['holds'] questions
refund.fair:7 cents ['holds'] questions
refund.fair:7 payment ['holds'] questions
...
refund.fair:9 refund ['holds'] questions
refund.fair:10 refund ['holds'] questions
```

Each line gives the place, the node the goal is about, what `fair` decides, and the kind of goal. `questions` means that the goal has questions for your prover. `computed` means that `fair` works the goal out from the design alone, so there is nothing to ask.

- `--judged` adds the verdict of `fair`, so you can compare it with yours.
- `--known 1` prints test questions instead, made from up to one call of each function. Their answer is always yes. Run your prover on them first. If it answers no, it misreads the format.
- `--laws` prints the laws of the standard library that a question can rely on.

The [Lean model](../lean/README.md) defines what each question means. If Z3 is on your `PATH`, you need no program: `fair verify examples/refund/design --z3` asks it each goal that has questions and compares the answers.
