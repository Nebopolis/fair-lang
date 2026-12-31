# Using the `fair` command

`fair` reads a design, which is a folder of `.fair` files, and each command answers one question about it. Use this page to look up what a command takes, prints, writes and exits with. If you have not written a design yet, start with [Getting started](getting-started.md).

## Commands by purpose

| Purpose | Command | What it does |
|---|---|---|
| Check and format | [`fair check`](#fair-check-dir-scope) | Checks the whole design and prints what is wrong. With an option, it also compares the design with [traces and probes](#compare-the-design-with-traces-and-probes) |
| | [`fair fmt`](#fair-fmt-dir) | Puts the files in their standard form and gives each new node a key |
| Ask why | [`fair explain`](#ask-why) | Prints how the check decided one rule, step by step |
| | [`fair profile`](#ask-why) | Prints which goals took the most work |
| | [`fair audit`](#ask-why) | Counts the rules that are proved, not shown, about what calls do, assumed and failed |
| | [`fair open`](#ask-why) | Lists what the design leaves open |
| | [`fair costs`](#ask-why) | Lists the functions that have a cost budget, costliest first |
| | [`fair untyped`](#ask-why) | Counts the expressions that have no type |
| Work with a program | [`fair write-traces`](#fair-write-traces-dir-out) | Writes example runs of the state machines |
| | [`fair view`](#fair-view-view-output) | Compares the output of a program with a layout the design declares |
| Compare and test the design | [`fair same`](#fair-same-dir---base-dir) | Says which changed nodes still mean the same as before |
| | [`fair poke`](#fair-poke-dir-scope) | Makes small changes and lists those that no rule notices |
| | [`fair blind`](#fair-blind-dir-out) | Writes a copy of the design with meaningless names |
| Read a design | [`fair walk`](#read-a-design) | Shows the design from its entrypoints down |
| | [`fair map`](#fair-map-dir) | Prints the whole design as JSON, for a program that shows it |
| | [`fair show`](#read-a-design) | Shows one node |
| | [`fair refs`](#read-a-design) | Lists where a node is used |
| | [`fair render`](#read-a-design) | Prints the text of one or more nodes |
| | [`fair interface`](#read-a-design) | Shows what a folder exports |
| | [`fair grants`](#read-a-design) | Lists the operations a component may call |
| | [`fair shape`](#read-a-design) | Counts nodes by how the rest of the design reaches them |
| | [`fair surface`](#read-a-design) | Prints every declaration without its body |
| | [`fair obligations`](#read-a-design) | Lists every statement the design makes |
| Look things up | [`fair reference`](#look-things-up) | Prints the grammar, the finding codes or the standard library |
| | [`fair questions`](#look-things-up) | Prints the goals of the check as JSON, for another prover |
| | [`fair version`](#look-things-up) | Prints the version of `fair` and of the language |

`fair COMMAND --help` prints the options of one command.

Five words come up in most sections:

- A **node** is one named declaration in the design, such as a function, a record, a rule or a state machine.
- A **rule** is a statement that must hold. A `may` rule is different: it only allows something.
- The **prover** is the part of `fair` that shows whether a rule is true for every input.
- A **goal** is one question the check asks the prover. A rule can need several goals.
- A **finding** is one problem or note that `check` prints. See [Read a finding](#read-a-finding).

The runs on this page start in a scratch folder that holds a copy of the repository's [examples](../examples/), which [Worked examples](examples.md) explains. To make one, run this at the top of a checkout:

```bash
mkdir ~/fair-scratch
cp -r examples ~/fair-scratch/
cd ~/fair-scratch
```

## Name the design and a part of it

`DIR` is the folder that holds the `.fair` files, not the project folder above it. Without `DIR`, a command reads the folder `design` below the current folder. If you give the project folder by mistake, the error names the design folder inside it.

`show`, `refs`, `render`, `interface`, `grants`, `explain`, `profile` and `view` take the folder as `--dir DIR`. Every other command that reads a design takes `DIR` as its first word.

`check`, `poke`, `walk`, `costs` and `shape` take a second word, the scope. It picks one part of the design: a folder, a section or a node.

- One word alone is always `DIR`. To give a scope, write both words: `fair check design limits`.
- Join the steps of a scope with dots, as in `search.shown`, not with slashes.
- `.` is the whole design.
- The name of a file is not a scope. Name a node or a section inside the file.
- `check` and `poke` include the folders inside the folder you name. `shape` leaves them out, also where you give `.`.

Commands that take a node accept its name, its full path or its key. If two nodes have the same name, give the full path, such as `search.shown`. A key is a short code, such as `80wc3b1s`, that stays with a node when you rename it. Run `fair fmt` after a rename and before you change the node further, or the node gets a new key.

## Check and format

Run `fair fmt` after you write or change a design, then `fair check`. A new node has no key before `fmt` gives it one, and `check` reports a node without a key as an error.

### `fair check [DIR] [SCOPE]`

`check` reads the whole design, looks for faults in it and tries to prove its rules.

| Option | Default | Effect |
|---|---|---|
| `--json` | off | Prints one JSON object in place of lines |
| `--fresh` | off | Asks every goal, whatever an earlier check showed, and keeps nothing |
| `--part NTH/COUNT` | off | Asks one part of the goals, such as `1/4` for the first of four, and keeps nothing. The design passes its check where each of the four passes, so four machines can share one check |
| `--unanswered` | off | Lists each function with no body for which no answer is shown to meet all that is stated of it, with the reason |
| `--work-limit N` | 20000000 | The work the prover may spend each time it asks one goal. It asks a goal that stays open several times |
| `--timeline-limit N` | 2048 | How many points in time the check may follow from one start, for rules about what happens later |
| `--strict-deliverables` | off | A design can declare outputs for another tool with `via deliver.KIND`. This makes a kind that `fair` does not know an error, in place of a note |

It prints one line for each finding, then a summary:

```console
$ fair check examples/notes/design
note[flows.unserved] notes.fair:11: Notes.List flows to store, which takes it in no transition, rule or machine
note[flows.unserved] notes.fair:11: Notes.Remove flows to store, which takes it in no transition, rule or machine
summary: 0 errors, 0 warnings, 2 notes in 2 .fair files
```

`check` exits 0 when there is no error and no warning. Notes do not fail it.

A function with no body states what its answer has to meet. `check` asks whether some answer meets all of it for every input. Where it finds an input for which none does, that is an error. Where functions state their answers in terms of each other, `check` also asks whether all of them can be met together, and it is an error where they cannot. Where it cannot tell, it counts the function on a line after the summary:

```console
unanswered: 313 functions with no body, where no answer is shown to meet all that is stated (`--unanswered` lists them)
```

With `--part`, the line counts those among the goals of that part, and is there also when the count is 0. The counts of all parts add up to that of the whole check.

These do not fail the check. Either the design leaves something out, or `fair` cannot find the answer. Read each one to know which. If you know an answer, state it under the function, for example `via met_by { answer = min p ∈ prices by p }`. `check` then asks whether that answer meets all that is stated, for every input. If it does not, that is an error.

The JSON object has the fields `ok`, `files`, `errors`, `warnings`, `notes`, `unanswered` and `findings`. `unanswered` is left out for a check of a scope or with a limit of its own. Each finding has a `severity`, a `code`, the place in `at`, and a `message`.

`check` keeps what it shows, so the next check of the design takes less time. It asks again each goal that a change since reaches, each goal that broke or that a finding says was not decided, and each goal that evaluation alone decides. Whether some value meets a contract is not asked again where the check could not decide it, since no finding tells it. The findings are the same as those of a check that asks every goal. When it takes answers from an earlier check, it says how many on standard error:

```console
2570 of 2726 goals stand as an earlier check found (`--fresh` asks every one)
```

The answers are in `fair/checks` in your cache folder, `$XDG_CACHE_HOME` or `~/.cache`. A copy of the design in another folder uses them too, because `fair` finds them by the text of the files. It keeps the last 16 checks. Each build of `fair` reads only its own. You can remove the folder at any time. A check with `--work-limit` or `--timeline-limit` asks every goal and keeps nothing.

#### Compare the design with traces and probes

`check` can also compare the design with the steps a program took and with facts about the computer. An option asks for each comparison:

| Option | Default | Effect |
|---|---|---|
| `--traces FILE` | none | Compares a [trace](#check-a-trace-your-own-program-wrote), which lists the steps a program took, with the machines |
| `--probes` | off | Runs the probes in `verify/probes`, next to the design folder |
| `--probes-dir DIR` | none | Runs the probes in `DIR`. You do not need `--probes` with it |
| `--write-probes` | off | Runs the probes and replaces `meta/probes.tsv` and `meta/sizes.tsv` in the design with the results. `sizes.tsv` gets the probes that set `table = "sizes"` |
| `--require-coverage` | off | Fails when the trace misses a state or transition of a machine it names, or when no probe that ran covers a node marked `via observed`, which the text below explains. Without `--traces` or one of the probe options, it is refused with exit code 2 |

`check` prints the comparison after the findings and the summary. A step or a fact that departs from the design is not a finding, and the summary does not count it, because the program or the computer may be what is wrong. It fails the run with exit code 1. Find out which side is wrong, then correct that one.

A scope picks the findings only. The comparison always takes the whole design. You cannot use these options with `--json`.

`check` compares nothing while the design has an error that hides what it says, such as a line that does not parse, a name that stands for nothing or a type that does not fit. It then says so and exits 1. When there is nothing to compare, such as a trace without a step or a design without a state machine, it exits 2 before it checks the design.

Some functions and rules state a fact that the design cannot prove, such as the version of a tool. The marks `via observed` and `via observed.fact` say so, and `fair reference std.observed` explains them. A probe tests such a fact. It is a `.toml` file that names a program and the output you expect. This is `examples/todo/verify/probes/01_toolchain_version.toml`:

```toml
name = "rustc_version"
node = "toolchain"
source = "https://www.rust-lang.org/"
metric = "rustc_version"
unit = "version"
command = "rustc"
args = ["--version"]
expect_contains = "rustc 1."
```

A probe can also expect `expect_equals`, `expect_not_contains`, `expect_min` or `expect_max`. It stops after `timeout_secs`, 10 by default. With `allow_unavailable = true`, a program that is missing or exits with an error does not fail the run. Such a probe covers no node, so `--require-coverage` can still fail.

> [!WARNING]
> A probe runs any program its file names, in the folder above the design. Read the probes of a design you did not write before you run them.

### `fair fmt [DIR]`

`fmt` rewrites the `.fair` files in their standard form and keeps the keys in `meta/ids.tsv`. Commit that table with the design.

| Option | Default | Effect |
|---|---|---|
| `--check` | off | Writes nothing and prints each file that would change. It exits 1 if there is one, or if a node is left without a key, as described below |

`fmt` writes nothing while a file or a row of `meta/ids.tsv` does not parse, and exits 1. `fair check` names the bad row. Put it right by hand or restore the table from your version control, because a node that loses its row gets a new key. The same happens when a merge leaves a conflict marker in the table.

A node keeps its key when you rename it, move it or edit it, if you run `fair fmt` after each of these steps. A copy gets a new key, and the original keeps its own. If the original is gone and two copies have the same name and text, `fmt` cannot tell which of them it was. Each copy then gets a new key.

If the design has a table `meta/ties.tsv`, which links nodes to code, a new key would lose those links. So `fmt` leaves such nodes without a key, prints `names.row_ambiguous` for each and exits 1. To choose the node that keeps the key:

1. Change the text of each of the other nodes, such as a number in it.
2. Run `fair fmt`. The node you left alone takes the old key, and the others get new ones.
3. Change the text back and run `fair fmt` again. Each node keeps the key it has now.

## Ask why

| Command | Options and defaults | What it prints |
|---|---|---|
| `explain RULE` | `--dir design`, `--work-limit`, `--timeline-limit` | A line for each goal of the rule: `holds`, `breaks` with the values that break it or another reason, `undecided`, `not shown` or `not asked` with the reason. It exits 2 for a rule that has no goal of its own |
| `profile [FILTER]` | `--dir design`, `--top 20`, `--all`, `--undecided`, `--min-ms 0`, `--work-limit`, `--timeline-limit` | The goals that took the most work |
| `audit [DIR]` | none | Counts of rules and machines, and the names of the rules that are not proved |
| `open [DIR]` | none | Each hole, debt and question, the most used first. It prints nothing when nothing is open |
| `costs [DIR] [SCOPE]` | `--json` | Each function with a `cost.budget`, and the product that costs it most |
| `untyped [DIR]` | `--list` | How many expressions have no type, by finding code. `--list` prints each one |

A hole is a value the design leaves undecided, written `?`. A debt is a rule that a test, a person or a proof outside `fair` must still show. The two limits have the same defaults as in `check`.

In `profile`, `FILTER` is part of a file place or of a node path. `--all` prints every goal in place of the top 20. `--undecided` keeps the goals the prover did not decide. `--min-ms` hides the detail of a decided goal that took less time. It has no effect with a `FILTER`.

```console
$ fair explain --dir examples/refund/design refund.never_more_than_was_paid
refund.fair:9 holds
$ fair open examples/notes/design
hole keep_removed notes.fair:13 ?; 1 nodes rest on it, 0 of them must rules
```

The message of the hole counts the nodes that use the value, and those of them that are `must` rules. `explain` exits 0 even when the rule breaks, so use `check` to pass or fail a build.

## Work with a program

### `fair write-traces DIR OUT`

`write-traces` writes example runs of the design's state machines into the file `OUT`, as a [trace](#check-a-trace-your-own-program-wrote). Together the runs take every transition, so you can test a program against them or see what a full trace looks like. If `fair` finds no run that takes some transition, it names that transition, writes the others and exits 1. It exits 2 for a design with no state machine, or with an error that hides what the design says.

```console
$ fair write-traces examples/door/design all.jsonl
wrote 5 events into all.jsonl
```

### `fair view VIEW OUTPUT`

A view is a layout that the design declares for the output of a program. `OUTPUT` is a file that holds the output, or `-` for standard input. `view` takes `--dir`. It prints each line that does not fit and exits 1, or prints nothing and exits 0.

```console
$ fair view listed examples/notes/listed-wrong.txt --dir examples/notes/design
line 2: the value of `words` does not start at its column
```

## Compare and test the design

### `fair same [DIR] --base DIR`

`--base` is required. It names the design before the change, such as the one in another checkout. Run `fair fmt` on both designs first, since `same` finds each node by its key.

`same` prints a line for each node that changed. A node also counts as changed when a name in it now stands for something else, for example because a `use` line takes the name from another folder. The line starts with one of these words:

| Word | Meaning |
|---|---|
| `same` | Only names changed, or the check shows the old and new node equal for every input |
| `look` | The check does not show them equal. The line gives the reason. Read this node yourself |
| `new` | The node is only in the new design |
| `gone` | The node is only in the old design |

To see two of them, copy an example with `cp -r examples/refund changed`. In `changed/design/refund.fair`, write `= 0 + p.paid - p.refunded` in place of `= p.paid - p.refunded`, and `refunded = p.refunded }` in place of `refunded = p.refunded + asked }`:

```console
$ fair same changed/design --base examples/refund/design
look refund: it says something else where `same_all_0` breaks it for `same_all_0.p` = `payment` { `payment.paid` = 2, `payment.refunded` = 1 }, `same_all_0.asked` = 1
same refundable: shown equal for every input
summary: 2 nodes changed: 1 same, 1 to look at, 0 new, 0 gone
```

The values after `for` are an input for which the two designs differ.

### `fair poke [DIR] [SCOPE]`

`poke` makes one small change at a time and checks the design again. If nothing notices a change, no rule rests on what it changed. Add a rule there, or accept that the design leaves it free.

```console
$ fair poke examples/refund/design
refund.fair refund: 2 of 4 changes go unnoticed
  7: with `<` for `≤` in `match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p`
  7: with `p` for `payment { ...p, refunded = p.refunded + asked }` in `match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p`
8 changes: 6 break a rule or a type, 0 leave a goal undecided, 0 are refused before any goal is asked, 2 go unnoticed, 0 of them where no goal reads
```

The last of the two changes shows a real gap. With `p` in that place, a refund pays nothing back, and still every rule holds. In the summary, each of the 8 changes counts once, and those that go unnoticed are the ones to read. `poke` does not change rules or attributes. It runs a check for each change, so give a scope in a large design.

### `fair blind DIR OUT`

`blind` needs both folders. It writes a copy of the design into `OUT` with meaningless names and no comments. Give the copy to a reader to find out how much the rules say without the names. `OUT` must be new or empty, and outside the design. `blind` prints each new name, the old name and where it stands.

## Read a design

| Command | Options | What it prints |
|---|---|---|
| `walk [DIR] [SCOPE]` | none | A folder: its nodes in layers, first those that no other node reads. A node: its text, its rules, the assumptions it rests on and what to read next |
| `show NODE` | `--dir` | The node with its kind, key, place and the attributes in effect |
| `refs NODE` | `--dir` | Each place that names the node |
| `render NODE...` | `--dir`, `--annotated` | The text of the nodes. `--annotated` adds their marks and attributes |
| `interface [FOLDER...]` | `--dir`, `--view` | What each folder exports. Without a folder, the top one. `--view` leaves out kinds, keys and places |
| `grants COMPONENT` | `--dir` | The operations that the flows of the design let the component call |
| `shape [DIR] [SCOPE]` | `--list off_path`, `--list unreferenced` | Counts of nodes by how others reach them, and the size of each file. `--list` names the nodes of one count |
| `surface [DIR]` | none | Each declaration without its body |
| `obligations [DIR]` | none | A table of every statement with its kind and condition, then a count by kind |

```console
$ fair show --dir examples/refund/design refundable
fn refundable 80wc3b1s refund.fair:5
fn refundable(p: payment) → cents = p.paid - p.refunded
```

The first line gives the kind of the node, its name, its key and its place.

### `fair map [DIR]`

Prints the design as one JSON object, for a program that shows it. `--unproved` asks the prover nothing. A large design then prints in seconds, and no rule has a standing.

| Field | What it holds |
|---|---|
| `format`, `version` | `fair-map` and `1`. A later form of the object has another number |
| `asked` | Whether the prover was asked |
| `files` | The path and text of each file, with the names written in it. A name has its span in bytes, and the key of the node that declares it or its path in the standard library |
| `nodes` | Each node with its key, name, kind, file, line and span, the node and section it sits in, and the keys of the nodes it reads. A fact of the outside world has its source |
| `machines` | The states and steps of each state machine |
| `findings` | What `fair check` prints |
| `open` | What the design leaves open, with how many nodes rest on it |
| `deliverables` | What the design delivers, the path of each and the parts it covers. `choices` has the word that each field holds that takes one of a few, such as `kind` on a page, and `texts` the text that each field holds that takes one |

The `standing` of a rule is one of these words. `unshown` lists each goal of a node that is not shown, and `by` the facts and laws that its proofs used.

| Standing | What it means |
|---|---|
| `proven` | The prover shows it from the rest of the design |
| `broken` | It does not hold, or something it rests on is wrong |
| `undecided` | The prover does not show it |
| `given` | It says what a call does, so only the code can show it |
| `outside` | It is a fact of the outside world, so it is as right as its source |

## Look things up

`fair reference [TOPIC]` lists the topics when you give none. The topics are `grammar`, `kinds` for the finding codes, `std` for the standard library, and `std.MODULE` for one module, such as `std.view`. The [language reference](../crates/language/fair-lang/LANGUAGE.md) explains the language in full.

`fair questions [DIR]` prints the goals of a design as JSON, for a prover outside `fair`:

| Option | Effect |
|---|---|
| `--judged` | Adds what the check decides of each goal |
| `--known CALLS` | Prints questions whose answer is known to be yes, from up to that many calls of each function. Use them to test a prover |
| `--std` | With `--known`, also calls the functions of the standard library |
| `--laws` | Prints the laws of the standard library that a question may use, and the library's other statements that `lean/` proves |

Use only one of `--judged`, `--known` and `--laws`.

`fair version` prints the version of the program and of the language. `fair --version` prints only the first.

## Read a finding

To see an error, copy the todo example with `cp -r examples/todo broken`. Then open `broken/design/items.fair` and remove `do clear_blocker` from line 24, so that it reads:

```fair
  blocked on unblock → active
```

Check the rule that this breaks:

```console
$ fair check broken/design item_lifecycle.r_others_unblocked
error[steps.breaks] items.fair:35 item_lifecycle.r_others_unblocked: step item_state.blocked on item_event.unblock → item_state.active of item_lifecycle breaks item_lifecycle.r_others_unblocked when item.state = item_state.blocked, item.state' = item_state.active, item.blocker = "", item.blocker' = ""
summary: 1 errors, 0 warnings, 0 notes in 4 .fair files
```

A finding has these parts, in this order:

| Part | Here | Meaning |
|---|---|---|
| Severity | `error` | `error` and `warning` fail the check. `note`, `gap` and `expected` do not. A `gap` is something the check could not show, and the summary does not count it |
| Code | `steps.breaks` | The kind of finding. `fair reference kinds` explains each code |
| Place | `items.fair:35` | The file, from the design folder, and the line |
| Node | `item_lifecycle.r_others_unblocked` | The node it is about. Some findings name none |
| Message | the rest | What is wrong, with values that show it |

A name with `'` is the value after the step. The same name without it is the value before. Here the item leaves `blocked`, but its blocker is still the text `""`, not `none`.

These words say how far the check came with a rule:

| Word | Where you see it | Meaning | Exit code |
|---|---|---|---|
| `holds`, proved | `explain`, `audit` | The rule is true for every input | 0 |
| `breaks`, failed | `check`, `explain`, `audit` | The rule is false for the values shown, no run can start with the rule, or the rule itself has an error. For such an error, `explain` prints `not asked` | `check` and `audit` exit 1 |
| undecided | `check`, `explain`, `profile` | The prover stopped without an answer. The rule may be true or false | `check` exits 1, since this is an error |
| not shown | `audit`, `explain` | The check gives no proof. The list below gives the causes | `audit` exits 0 |
| of what calls do | `audit` | The rule says what an effect, an operation or a function without a body does. Other rules rest on it, and only the code can show that it is true | `audit` exits 0 |
| assumption | `audit` | The design takes the rule as true, without proof | `audit` exits 0 |

`audit` calls a rule not shown when the rule:

- is undecided
- is checked only up to a size
- stands alone and states what a function without a body gives
- is a `may` rule
- is asked of no step, which the warning `steps.unasked` reports

So `audit` can exit 0 for a design that `check` fails.

To act on a finding, look up its code with `fair reference kinds`. For a rule, run `fair explain RULE` to see which step breaks. Correct the rule or the rest of the design, then run `fair fmt` and `fair check` again.

A finding that ends in `so no run starts` shows no values. No state in which its machine can start meets the rule, or meets it together with the rules that the finding names. Correct one of these rules, or the `initial` state of the machine. Until then, `check` can also leave steps of that machine undecided.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | The command did its work and found nothing wrong |
| 1 | It found something wrong, or it answered without a file that does not parse |
| 2 | It could not do its work, or there was nothing to do. A wrong command line also exits 2 |

Some commands only report. `same`, `poke`, `explain`, `profile`, `open`, `untyped`, `shape` and `costs` exit 0 whatever they list, as long as every file parses. For a rule that has no goal of its own, `explain` exits 2. `write-traces`, `walk`, `same` and `blind` need every file to parse, and exit 2 if one does not. `write-traces` also exits 2 for any other error of the design that `fair` finds without a proof, and `same` when it cannot tell which key a node has.

`check --traces` can exit 0 without a full answer, so read its output. When it cannot check every part of a trace, it prints `no mismatch, but not all is checked` and a line for each part.

## Which commands write files

| Command | What it writes |
|---|---|
| `fmt` | The `.fair` files and `meta/ids.tsv` |
| `blind DIR OUT` | The copy in `OUT` |
| `write-traces DIR OUT` | The traces in `OUT` |
| `check --write-probes` | `meta/probes.tsv` and `meta/sizes.tsv` in the design |

No other command writes a file, and neither does `fmt --check`. A probe runs a program, which can write what it likes.

## Common tasks

### Check one folder only

Give the folder as the [scope](#name-the-design-and-a-part-of-it):

```console
$ fair check examples/notes/design search
summary: 0 errors, 0 warnings, 0 notes in 2 .fair files
```

`fair` still checks the whole design and prints only the findings of that folder and of the folders inside it. The run also fails when any file of the design does not parse, and names that file.

### Make CI fail

Run these as separate steps. Each one fails the job when it exits 1 or 2.

```bash
fair fmt --check design
fair check design
```

Add `--probes` to `fair check` if the design has probes, and `--traces FILE` if your tests write a trace.

### Find out why a command exits 2

The line that starts with `error:` gives the reason:

| Message | What to do |
|---|---|
| `no design in ...` | Give the folder that holds the `.fair` files |
| `... names no node or folder of the design` | Check the name, and use dots, not slashes. `fair walk DIR` lists the nodes |
| `invalid scope path ...` | Use dots, not slashes |
| `... says nothing that a small change can make say something else` | `poke` has nothing to change in this scope. Name a larger one |
| `the following required arguments were not provided` with `--require-coverage` | Name what to compare the design with, such as `--traces FILE` |
| `... declares no state machine` | Leave out `--traces`. `write-traces` has nothing to write for this design |
| `no trace is written while the design has an error` | Correct the errors that the lines above this one name |
| `no trace event in ...` | The trace holds no step. Check that your program wrote it |
| `no probe in ...` | Put a `.toml` file in the folder, or give another with `--probes-dir` |
| `... holds a node with no row in its ids table` | Run `fair fmt` on that design |
| `... holds a node whose row in the ids table is in doubt ...` | Run `fair fmt` on that design. If `fmt` then prints `names.row_ambiguous`, choose the node that keeps the key, as [`fair fmt`](#fair-fmt-dir) describes. The `settle` in the message is an edit of the [Rust library](api.md#ask-and-edit), not a command of `fair` |

### Give the prover more work

A finding with the code `steps.undecided` or `types.undecided` says why the prover has no answer. If it says `no run starts`, correct the rules it names, since more work does not help. If it says that the rule rests on an error, correct that error first. If it names the limit on work, give `--work-limit` a number above the default of 20000000. If it names the timeline, raise `--timeline-limit`. To try one rule, use `fair explain RULE --work-limit N`.

If the message tells you to state what it rests on as a rule under each function it turns on, first check that the rule is true. An edit elsewhere can make it false, for example a stricter type. If it is true, find the functions that make it true. Under each, state a rule on what it gives, for example `rule never_below_the_fee must then result ≥ fee(order)` under `total`. Then name those rules under the first one, for example `via holds_by { rules = { total.never_below_the_fee } }`. `check` then reads each named rule in place of the body of its function, which takes less work, and it checks each named rule on its own. If the message says that what `via holds_by` names does not show it, name a rule of a function that is missing, or state more in one that is there.

The code `attrs.no_reason` says that a rule cannot be named there, and why. The code `attrs.no_answer` says the same of an answer that `via met_by` states.

No option raises the other limits, such as the limit on members of a set or a list. Change what the rule asks, or accept a check up to a size, as the next paragraph describes. If the finding says that a type grows each time, `fair` cannot check a rule about that type, so change the type.

If the message says that the rule holds up to a size, you can accept a check up to that size. Write the size that the message names under the rule, for example `via upto { size = 3 }`. If you ask for a larger size, the check can run out of work and leave the rule undecided. `check` then prints a `gap` in place of the error, and passes. This is not a proof.

If the code is `machines.end_undecided`, a run of the machine may stay in the states that the message names. If that is right, write `via rests { at = { STATE } }` under the machine. If it is not, add a transition that leaves the state whatever the machine holds.

An error whose message starts with `not checked`, such as `levels.undecided` or `journeys.undecided`, is not about the prover. The check needed a value that the design does not give, for example because it is still a hole. Write that value.

### Check a trace your own program wrote

A trace is a file with one line for each step a program took. The example `examples/door/door.py` writes one:

```console
$ python3 examples/door/door.py
$ cat door.jsonl
# fair-trace 1
{"machine": "door_life", "instance": "front", "state": "closed", "event": "INIT", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "unlatch", "next": "open"}
{"machine": "door_life", "instance": "front", "state": "open", "event": "shut", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "bolt", "next": "locked"}
```

The first line gives the version of the format. Each other line is a JSON object:

| Field | Needed | Meaning |
|---|---|---|
| `machine` | yes | The state machine. Its last name is enough if no other machine has it. Otherwise give the full path |
| `state` | yes | The state before the step |
| `event` | yes | The event, as `bolt` or `door_event.bolt`. `INIT` states the first state and takes no transition. You can leave the `INIT` line out |
| `next` | yes | The state after the step |
| `instance` | no | Which door, order or session this is. Each step of an instance must start where its last one ended |
| `fields` | no | The values of the state record's fields after the step. `check` reports a field that the record does not have. For a `bool` or an enum that a step or a rule of the machine uses, it also reports a value that the step cannot give |
| `inputs` | no | The values the event brought, by the name the event gives each. `check` reports a step whose guard is false of them, or whose effects set a field from them otherwise |
| `actions` | no | The calls the step made. `check` reports a call that the transition does not declare |
| `span_ms` | no | How long the step took, in milliseconds |

```console
$ fair check examples/door/design --traces door.jsonl
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
[trace] door.jsonl: conformant (4 events, states 3/3, transitions 3/3)
  door_life: states 3/3, transitions 3/3
```

Now change `"next": "closed"` to `"next": "locked"` in the `shut` line, and `check` exits 1. The design itself is still right, and the summary says so:

```console
$ fair check examples/door/design --traces door.jsonl
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
[trace] line 4: machine `door_life` has no transition `open` on `shut` → `locked`
[trace] line 5: machine `door_life` instance `front` jumped from `locked` to `closed` before `bolt`
[trace] door_life: uncovered reachable transition `open --(door_event.shut)--> closed`
[trace] door.jsonl: departs from the design on 2 lines (4 events). The code, its trace or the design may be what is wrong
```

A trace that takes only some transitions passes, and `check` lists the others. Add `--require-coverage` to make it fail.

## What `fair` needs

`fair` is one program and needs nothing else. [The README](../README.md) says how to install it. It lists the systems with a prebuilt program and what a build from source needs.

Only the probe options of `check` start other programs, those that the probes name. If one of them is not on your `PATH`, its probe fails, unless it sets `allow_unavailable = true`.
