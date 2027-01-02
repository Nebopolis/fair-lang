# Rust API reference

The crates of fair-lang let a Rust program read, check and edit `.fair` designs without running the `fair` command. This page is for a developer who calls them. For the command itself, read [Usage](usage.md). For the language, read the [language reference](../crates/language/fair-lang/LANGUAGE.md).

## Add the crates

The crates are not on crates.io. Depend on the git repository in your `Cargo.toml`:

```toml
[package]
name = "check-design"
version = "0.1.0"
edition = "2024"

[dependencies]
fair-base = { git = "https://github.com/Nebopolis/fair-lang" }
fair-lang = { git = "https://github.com/Nebopolis/fair-lang" }
fair-model = { git = "https://github.com/Nebopolis/fair-lang" }
fair-os = { git = "https://github.com/Nebopolis/fair-lang" }
fair-solve = { git = "https://github.com/Nebopolis/fair-lang" }
```

Take every crate from the same revision, because the crates use each other's types. They build with the current stable Rust. Your `Cargo.lock` keeps the revision that cargo first resolved. To choose one yourself, add the same `rev = "..."` to each line.

## Which crate to call

The check turns the rules of a design into goals, which are questions such as whether a rule holds for every input. The prover answers them.

| You want to | Crate | Start with |
|---|---|---|
| Read, check, format or edit a design | `fair-lang` | `Design` |
| Read a design from disk, or run a program with a time limit | `fair-os` | `WorkingTree`, `Run` |
| Check a trace, which is a record of the steps a program took | `fair-model` | `trace_report` |
| Run a probe, which is a file that names a command to run and what its output must say | `fair-model` | `run_probe` |
| Hand the goals to a prover of your own | `fair-core` | `question::Questions` |
| Declare a kind of deliverable of your own | `fair-deliver` | `KindDecl`, `Kinds` |
| Prove a statement that belongs to no design | `fair-solve` | `Engine` |

A deliverable is something a project ships and its design declares, such as a crate or a page. You also need `fair-base` for the values the other crates share, such as paths, names, severities and the findings your own program adds.

`fair-core` and `fair-deliver` are not in the `Cargo.toml` above. Add them the same way if you need them. The other crates of the repository are parts of `fair-lang`, and you do not call them.

## Check a design

This program reads the design in a project folder, checks it and prints each finding. A finding is one report of the check, such as an error or a note, with its place in the design. The program is the whole `src/main.rs` of the package above.

```rust
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fair_lang::{Declarations, Design, Kinds, NoDesign, Std};
use fair_os::WorkingTree;

/// Reads the design in `project/design`.
fn read(project: &Path) -> Result<Design, Box<dyn Error>> {
    // No kinds of deliverable and no finding codes of your own.
    let declarations = Declarations::new(Kinds::new(Vec::new())?, Vec::new())?;
    let std = Std::load(&declarations)?;

    let tree = WorkingTree::at(project.to_path_buf());
    let design = Design::read(&std, &tree)?;

    // A folder that is missing or holds no .fair file reads as an empty design.
    match NoDesign::of(&project.join("design"), design.files().paths()) {
        Some(why) => Err(why.into()),
        None => Ok(design),
    }
}

/// Prints each finding, and answers whether none of them fails the check.
fn check(project: &Path) -> Result<bool, Box<dyn Error>> {
    let design = read(project)?;
    let checked = design.check(Vec::new());
    for finding in checked.findings() {
        println!("{finding}");
    }
    let failing = checked
        .findings()
        .iter()
        .filter(|finding| finding.severity().fails());
    let failing = failing.count();
    println!(
        "{} files read, {failing} findings that fail",
        checked.files_read()
    );
    Ok(failing == 0)
}

fn main() -> ExitCode {
    let project = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    match check(&project) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::from(2)
        }
    }
}
```

Clone the repository and copy its folder [`examples/refund`](../examples/refund/) into the folder of your package, beside `Cargo.toml`. Run every command on this page from that folder.

```text
$ cargo run -q --bin check-design refund
1 files read, 0 findings that fail
```

The program exits with code 0. Now copy `refund` to a second folder and break its function, so that a refund may be larger than the amount that is left:

```sh
cp -r refund broken
sed -i 's/asked ≤ refundable(p)/asked ≤ p.paid/' broken/design/refund.fair
```

```text
$ cargo run -q --bin check-design broken
error[steps.breaks] refund.fair:9 refund.never_more_than_was_paid: refund breaks it for refund.p = payment { payment.paid = 1, payment.refunded = 1 }, refund.asked = 1, where it gives payment { payment.paid = 1, payment.refunded = 2 }
error[types.refinement] refund.fair:7 refund: payment { payment.paid = 1, payment.refunded = 2 } where refund.asked = 1 breaks the refinement payment states, which every payment asks
1 files read, 2 findings that fail
```

The program exits with code 1. A folder without a design gives an error and exit code 2:

```text
$ cargo run -q --bin check-design nowhere
error: no design in nowhere/design: it holds no .fair file
```

The program takes four steps:

1. `Declarations::new` says what your program adds to the language. Two empty lists add nothing.
2. `Std::load` makes the language and its standard library ready.
3. `Design::read` reads the `.fair` files in the folder `design` of the tree.
4. `Design::check` runs every check and gives the findings.

> [!IMPORTANT]
> A missing or empty folder reads as an empty design, and an empty design passes. Call `NoDesign::of` after each read.

## The language and its standard library

`Declarations` holds what your program adds to the language: the kinds of deliverable and the lists of finding codes. `Declarations::new` refuses a code or a word that is declared twice.

`Std` is the language and its standard library, loaded over those declarations. Load it once and pass it to each design. A clone shares the loaded library.

| Method of `Std` | What it gives |
|---|---|
| `load(&declarations)` | A `Std` ready to read designs |
| `with_imports(imports)` | A copy that also holds the designs of other projects, under `extra.NAME` |
| `with_unregistered(&names)` | A copy that accepts deliverable kinds of these names although you did not declare them |
| `keeping_checks(kept)` | A copy whose designs [start each check from the nearest one kept](#start-from-an-earlier-check), and keep theirs |
| `kinds()` | The deliverable kinds it was loaded with |
| `topic(word)`, then `reference(&topic)` | A part of the language reference as text. `word` is `None` for the list of parts, or a parsed word such as `grammar`, `kinds` or `std.core` |

## Designs

A `Design` is the `.fair` files of one project, read over a `Std`. It is a value: an edit gives a second design and leaves the first as it is. It keeps the result of a check with default limits, so a second one is cheap.

A node is one declaration of a design, such as a type, a function or a rule. `fair fmt` gives each node a key, a short id that stays the same when you rename the node. The keys lie in the file `ids.tsv`, in the folder `meta` of the design. A new node has no key until then, and the check reports `names.no_row` for it. After you write or change a design by hand, run `fair fmt`, or call `Design::fmt(None)` and write the change it gives.

| Method of `Design` | What it does |
|---|---|
| `read(&std, &files)` | Reads the folder `design` of a tree of files |
| `read_in(&std, &files, &dir)` | Reads the design in the folder `dir` of the tree |
| `read_in_allowing_unregistered(&std, &files, &dir)` | Reads like `read_in`, and gives a note for a deliverable kind you did not declare, as `fair check` does. It returns a result inside a result, so write `??` |
| `load(&std, files)` | Makes a design of `DesignFiles` you already hold |
| `reload(&files)` | Reads the folder `design` again after a change |
| `files()` | The files it was read from |
| `unread()` | The files with a line that does not read |
| `parts()` | Its nodes and folders |
| `node(key)` | The node with this key |
| `resolve(&name)` | The key of the node with this name |
| `check(stated)` | Runs every check |
| `check_with_limits(stated, limits)` | Runs every check with your own prover limits |
| `check_since(&shown)` | Makes the check from [what an earlier one showed](#start-from-an-earlier-check) |
| `check_on(&path, stated)` | Runs every check for the findings on one node or folder, and decides no other goal |
| `ledger()` | The answer to each [goal](#prover-limits-and-goals) |
| `ask(&query, &notes)` | Answers one question about the design |
| `edit(&request)` | Makes one edit in memory, such as a rename |
| `taken(&written)` | Takes in text that a person or a program wrote |
| `fmt(since)` | Formats the design and gives each new node a key. `since` is an older version, or `None` |
| `changes(&before)` | The parts whose text differs from an older version |
| `changed_nodes(&before)` | The keys of the changed nodes, also of those that are gone. A node also counts as changed when a name in it now stands for something else, for example because a `use` line takes the name from another folder |
| `sameness(&before)` | Each changed node, with whether it still says the same, as [`fair same`](usage.md#fair-same-dir---base-dir) prints it |
| `compared(&after)` | The findings a newer version adds and takes away |
| `costs(region)` | The cost of each command that has a cost budget. `region` is `None` for the whole design, or what `Design::region(words)` gives for a folder or a node |
| `machines()` | Each state machine as a `MachineSpec` |
| `questions()` | The goals of the check as data |
| `judged_questions()` | The same goals with the prover's answers, to compare with those of a prover of your own |

If the folder you have is itself the design folder, mount it before you read it. `top` names the design folder, and `folder` is where it lies on disk:

```rust
let top = RepoDir::from(&FolderPath::top());
let tree = WorkingTree::mounted(None, top.clone(), folder.clone());
let design = Design::read_in(&std, &tree, &top)?;
```

`RepoDir` and `FolderPath` come from `fair-base`. Then call `NoDesign::of(&folder, design.files().paths())` with the same `folder`.

`reload` always reads the folder `design`. Read a design from another folder again with `read_in`.

The argument of `check` holds [findings of your own](#findings-of-your-own).

## Check results

`Design::check` gives a `Checked`. `findings()` lists every finding. `files_read()` counts the `.fair` files. `open()` lists what the design does not know yet, such as a hole, written `?`, which stands for a value nobody has decided. `scope(&path)` gives a `Scoped`, whose field `findings` holds the findings on one folder and the folders inside it, or on one node and what it reads. A row of `ids.tsv` that does not read is in every scope.

A `Finding` prints as one report line. Its parts are:

| Method of `Finding` | What it gives |
|---|---|
| `severity()` | A `Severity` of `fair-base`, described below |
| `key()` | Its `FindingKey` |
| `design_file()`, `line()` | Its file and line, or `None` for a finding in the standard library |
| `node()` | The key of the node it is on, if any |
| `text()` | What is wrong, for a person. Print it with `fair_base::Plainly(finding.text())` |

| `Severity` | Meaning | `fails()` |
|---|---|---|
| `Error` | The design is wrong | true |
| `Warning` | Somebody must look at it | true |
| `Note` | Information | false |
| `Expected` | A finding the design says it gives, in an `expect` line | false |
| `Gap` | Something no check covers | false |

`fair check` passes where no finding fails. Use `fails()` for the same rule.

A `FindingKey` tells one finding from another. Compare findings of two runs by their keys, since the text may change. The field `code` is the kind of finding, such as `steps.breaks`.

### Prover limits and goals

If a goal stays undecided, give the prover more work with `ProverLimits` of `fair-lang`:

```rust
let limits = ProverLimits::defaults().with_work_budget(NonZeroU64::new(50_000_000).unwrap());
let checked = design.check_with_limits(Vec::new(), limits);
```

The default work budget is 20,000,000 for each goal. `with_timeline_points` takes a `NonZeroUsize` and sets the other limit, for rules about progress over time. Its default is 2,048.

`design.ledger().rows()` has one row for each goal, and `outcome()` of a row is a `RowOutcome`:

| `RowOutcome` | Meaning |
|---|---|
| `Holds(kind)` | The goal is true |
| `Breaks` | Some input makes it false |
| `Undecided(blocker)` | The prover gave no answer, for the reason in `blocker` |
| `Faulted` | The prover itself failed |
| `Assumed` | The design states it without proof |
| `NotAsked` | It was not asked, for example because of another error |

The `kind` of `Holds` is an `EvidenceKind`. Its `shows()` is false where the goal is only stated, or was tried up to a certain size. Do not report such a goal as proved.

`ledger()` always uses the default limits, even after `check_with_limits`. To see the goals of one rule under other limits, ask `Query::Explain`.

### Goals on several threads

fair-lang starts no thread, so it decides one goal after another on the thread that calls it. To use more cores, give the `Std` what runs the goals:

```rust
let std = Std::load(&declarations)?.deciding_by(fair_os::on_each_core);
```

Each design you load over this `Std` then decides its goals that way, in a check, in what an edit adds and clears, and in `same`. `on_each_core` of `fair-os` decides one goal on each core, up to 16 at once. You can also write your own: it is a function that takes a count and a piece of work, and runs the work for each number below the count.

A check gives the same findings in the same order however its goals are run. Each goal decided at once adds to the memory the check needs. `fair` uses `on_each_core`.

### Start from an earlier check

`check_shown()` gives the text of the design and the goals that hold in its check. It is a `Shown`, which `serde` writes and reads. Give it to the changed design before you check that one:

```rust
let shown = design.check_shown();
let taken = shown.map_or(0, |shown| changed.check_since(&shown));
let checked = changed.check(Vec::new());
```

`check_since` asks only the goals that did not hold there and those that the change reaches. It returns how many goals it took from `shown`. The findings, `open()` and `ledger()` are those of a check that asks every goal. Read a `Shown` only with the build that wrote it. `check_shown` gives `None` when a file of the design does not parse, or its language version is not the one this build reads.

To do this for every design you read, give the `Std` a place that keeps checks. `KeptChecks` of the crate `fair-kept` is the one `fair check` uses, in the user's cache folder:

```rust
let std = Std::load(&declarations)?;
let std = match fair_kept::KeptChecks::of_user()? {
    Some(kept) => std.keeping_checks(Arc::new(kept)),
    None => std,
};
```

Whatever first asks a design for what its check says, such as `check`, `open()` or `ledger()`, then starts from the nearest check that is kept, and its own check is kept in turn. The design an edit would make starts from a kept check too, and its own is not kept. `of_user` and `in_dir` give what this one program file kept, so a new build of your program starts with nothing. Where you can name the fair-lang commit that your program is built with, `KeptChecks::of_source(dir, commit)` gives what each build with that commit kept. To keep checks elsewhere, implement the trait `KeepsChecks`.

## Findings of your own

Your program can add checks to a design. Declare the codes of your findings as an enum, give the list to `Declarations::new`, and pass your findings to `Design::check`, each as a `StatedFinding`. This program warns about long names. Save it as `src/bin/state.rs`.

```rust
use std::error::Error;
use std::path::PathBuf;

use fair_base::{Codes, StatedAt, StatedFinding, StatedSubject};
use fair_lang::{Declarations, Design, FindingCites, Kinds, Part, Std};
use fair_os::WorkingTree;

/// The findings of a check of names.
#[derive(Clone, Copy, Codes)]
#[codes(word = "naming")]
enum NamingCode {
    /// A name longer than 20 characters.
    #[codes(code = "long", severity = Warning)]
    Long,
}

/// One finding for each node whose own name is too long.
fn long_names(design: &Design) -> Vec<StatedFinding<FindingCites>> {
    let nodes = design.parts().iter().filter_map(Part::as_node);
    let long = nodes.filter_map(|node| {
        let path = node.name().to_string();
        let length = path.rsplit('.').next()?.chars().count();
        (length > 20).then(|| {
            StatedFinding::new(
                NamingCode::Long.declared(),
                StatedAt::Node(node.key),
                StatedSubject::WHOLE,
                fair_base::said!(format!("the name has {length} characters").as_str()),
            )
        })
    });
    long.collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let project = std::env::args().nth(1).ok_or("usage: state PROJECT")?;
    let declarations = Declarations::new(Kinds::new(Vec::new())?, vec![NamingCode::DECLARED])?;
    let std = Std::load(&declarations)?;
    let design = Design::read(&std, &WorkingTree::at(PathBuf::from(project)))?;
    for finding in design.check(long_names(&design)).findings() {
        println!("{finding}");
    }
    Ok(())
}
```

```text
$ cargo run -q --bin state refund
warning[naming.long] refund.fair:9 refund.never_more_than_was_paid: the name has 24 characters
warning[naming.long] refund.fair:10 refund.never_takes_a_refund_back: the name has 25 characters
```

The line numbers and names come from the design, since the finding names a node by its key. Use `StatedAt::At` for a file or a line that belongs to no node. The author of a design can accept one of your findings with an `accept` line, as with a finding of the language. If you did not declare the code of a finding, the check reports `std.undeclared` instead.

## Ask and edit

This program prints every use of a node, renames the node and writes the files. Save it as `src/bin/rename.rs`.

```rust
use std::error::Error;
use std::path::PathBuf;

use fair_lang::{Declarations, Design, EditRequest, Kinds, Notes, Query, Std};
use fair_os::WorkingTree;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(project), Some(node), Some(to)) = (args.next(), args.next(), args.next()) else {
        return Err("usage: rename PROJECT NODE NAME".into());
    };
    let std = Std::load(&Declarations::new(Kinds::new(Vec::new())?, Vec::new())?)?;
    let tree = WorkingTree::at(PathBuf::from(project));
    let design = Design::read(&std, &tree)?;

    // Every place that names the node.
    println!(
        "{}\n",
        design.ask(&Query::Refs(node.parse()?), &Notes::default())?
    );

    // The edit is made in memory, and checked against the design it edits.
    let edit = design.edit(&EditRequest::Rename {
        node: node.parse()?,
        to: to.parse()?,
    })?;
    print!("{}", edit.diff());
    if !edit.checked() {
        for finding in &edit.compared().refused {
            println!("{finding}");
        }
        return Err("the edit adds an error, so nothing is written".into());
    }
    edit.change().write_to(&tree)?;
    Ok(())
}
```

```text
$ cargo run -q --bin rename refund refundable can_refund
fn refundable 80wc3b1s refund.fair:5: 1 references
refund.fair:7 refund refundable

--- a/refund.fair
+++ b/refund.fair
@@ -2,9 +2,9 @@
 type cents = int where self ≥ 0
 record payment { paid: cents, refunded: cents } where refunded ≤ paid
 
-fn refundable(p: payment) → cents = p.paid - p.refunded
+fn can_refund(p: payment) → cents = p.paid - p.refunded
 fn refund(p: payment, asked: cents) → payment = (
-  match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
+  match asked ≤ can_refund(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
 )
   rule never_more_than_was_paid must then result.refunded ≤ p.paid
   rule never_takes_a_refund_back must then p.refunded ≤ result.refunded
```

`Design::ask` takes a `Query` and a `Notes`. `Notes` adds lines of your own to some views, with `add_under(key, line)`, and `Notes::default()` adds none. The answer is a `ReadAnswer`, which prints as text.

| `Query` | Answers |
|---|---|
| `Show(node)` | The node as written, with its attributes |
| `Refs(node)` | Every place that names it |
| `Interface { .. }` | What folders export |
| `Grants(node)` | The operations a component may call |
| `Shape { .. }` | How connected the design is, and how many functions and effects nothing states |
| `Untyped { .. }` | Expressions without a type |
| `Diff(after)` | What changed from this design to another |
| `Open` | What the design leaves open |
| `Explain { rule, limits }` | What the prover said of a rule |
| `Profile { .. }` | What the prover spent its work on |
| `Render { .. }` | Nodes laid out for one kind of reader |

For `Query::Render`, `unfound()` gives an error for each node you asked for that the design does not have. The [language reference](../crates/language/fair-lang/LANGUAGE.md) explains components, attributes and exports.

`Design::edit` takes an `EditRequest`: `Rename`, `Move`, `Add`, `Export`, `Unexport`, `Resolve`, `Set`, `SplitFile`, `SplitAt`, `MergeFiles`, `MergeSections`, `Remove` or `Settle`. `Resolve` fills a hole with a value. `Settle` gives a key to a node that `fmt` left without one, because several nodes could own the key. The check reports such a node as `names.row_ambiguous`. `Design::doubted` takes its file and line, such as `"a/x.fair:3".parse()?`, and gives the `file` and the `line` for `Settle`. Set `row` to the key, or to `None` for a new one. `Settle` refuses if another node beside it has the same text and would take the key instead. Settle that node, or change the text of one of them first. `edit` gives an `Edit` and writes nothing.

A `Move` takes along the `use` lines its node needs, and writes each name of the node in the rest of the design for where it then stands. It refuses if a name would mean something else after the move.

`Design::bring` takes nodes of another design, such as one that imports this design. A `Bringing` names that design, the nodes, the file that takes them, and the name by which that design imports this one. The nodes go to the end of the file, with the `use` lines they need. The answer is a `Brought`: `edit` is an `Edit`, and `nodes` pairs the key each node had with the key it has now. An `Unbrought` says why the nodes do not go:

| `Unbrought` | Why |
|---|---|
| `NoNode(name)` | The other design has no such node |
| `NotTopLevel(name)` | The node is a section, or stands under another node |
| `Stays(paths)` | The nodes name others that you did not ask for |
| `NoLibrary(names)` | They name libraries that this design does not import |
| `NameTaken(path)` | The folder holds something of that name |
| `Rebound(names)` | Names would mean something else. Each `Rebound` has the node that writes the name, what it meant and what it would mean |
| `Edit(error)` | The result does not read |

| Method of `Edit` | What it gives |
|---|---|
| `checked()` | Whether the edit adds no error. It may add warnings, which do fail a check |
| `compared()` | A `Compared`: `refused` holds the errors it adds, `notes` the other findings it adds, and `cleared` the findings it takes away |
| `diff()` | The change as a unified diff |
| `after()` | The design it makes |
| `change()` | The `DesignChange` to write |

A `DesignChange` holds the new text of each file, or `None` for a file it removes. `files()` lists them, `is_empty()` is true where there is nothing to write, and `write_to(&tree)` writes them. `Design::fmt` gives a `DesignChange` too.

Use `Design::taken` for text that a person or another program wrote. Read each file with `Disk::read::<DesignText>`, and collect the texts in a `WrittenText` with `fair(path, Some(text))`. If the writer changed `ids.tsv` too, add it with `ids(over, text)`, where `over` is the table before that change. Both are `None` where there is no table. The answer is a `Taken`. `Taken::Edit` holds an `Edit` in the language's own spelling, with a key for each new node. `Taken::Refused` holds the reason, such as a file or a row of `ids.tsv` that does not read. Then no file is taken, not even a correct one.

## State machines

A machine is a set of states and the steps between them. `Design::machines` gives each machine as a `MachineSpec`, with its states, the fields of its state record and its transitions. A `MachineTransition` is one case the design writes, for one state it leaves, one event and one state it goes to. Several cases can have the same states and event, for example with different guards (the conditions they need). `nth` tells them apart, from 1 in the order the design writes them.

`Design::check` decides whether the steps of a machine keep its rules and whether it can get stuck. The rest of this section compares a machine with the steps a program took.

`Design::errors` gives each error of the design that is found without a proof, such as a line that does not parse, a name that stands for nothing or a type that does not fit. An error can hide part of any machine, so each machine of a design with an error rests on all of them. `Design::machines` still gives these machines, with only what could be read, and `errors` of `MachineSpec` lists the errors as text. Then `trace_report` gives an `UnknownMachine` for each step, and `covering_traces` gives no run and lists each transition as `untaken`.

This program lists each machine. It then writes a trace and compares it with the machine, as [Traces](#traces) explains. Copy [`examples/door`](../examples/door/) beside `refund`, and save the program as `src/bin/verify.rs`.

```rust
use std::error::Error;
use std::path::PathBuf;

use fair_lang::{Declarations, Design, Kinds, Std};
use fair_model::{TraceActions, TraceEvent, covering_traces, format_jsonl_trace, trace_report};
use fair_os::WorkingTree;

fn main() -> Result<(), Box<dyn Error>> {
    let project = std::env::args().nth(1).ok_or("usage: verify PROJECT")?;
    let std = Std::load(&Declarations::new(Kinds::new(Vec::new())?, Vec::new())?)?;
    let tree = WorkingTree::at(PathBuf::from(project));
    let design = Design::read(&std, &tree)?;

    // Holds recorded steps against every machine of the design.
    let judge = design.judge(|_| true);
    for machine in judge.machines() {
        let (states, transitions) = (machine.states.len(), machine.transitions.len());
        println!("{}: {states} states, {transitions} transitions", machine.name);
    }

    // Runs that together take each transition, as a trace a test can replay.
    let mut runs: Vec<TraceEvent> = Vec::new();
    for nth in 0..judge.machines().count() {
        let traces = covering_traces(&judge, nth);
        for left in &traces.untaken {
            println!("no run takes `{left}`");
        }
        runs.extend(traces.runs.into_iter().flatten());
    }
    let trace = format_jsonl_trace(&runs)?;
    print!("{trace}");
    let report = trace_report(&judge, &trace, TraceActions::Observed);
    println!(
        "{} events, complete: {}",
        report.events_checked,
        report.is_complete()
    );

    // A step the machine does not have.
    let wrong = TraceEvent::step("door_life", Some("d1"), "locked", "unlatch", "open");
    let report = trace_report(
        &judge,
        &format_jsonl_trace(&[wrong])?,
        TraceActions::Observed,
    );
    for mismatch in &report.mismatches {
        println!(
            "line {}: {:?}: {}",
            mismatch.line, mismatch.kind, mismatch.message
        );
    }
    Ok(())
}
```

```text
$ cargo run -q --bin verify door
door_life: 3 states, 3 transitions
# fair-trace 1
{"machine":"door_life","instance":"witness-1","state":"closed","event":"INIT","next":"closed"}
{"machine":"door_life","instance":"witness-1","state":"closed","event":"door_event.bolt","next":"locked"}
{"machine":"door_life","instance":"witness-2","state":"closed","event":"INIT","next":"closed"}
{"machine":"door_life","instance":"witness-2","state":"closed","event":"door_event.unlatch","next":"open"}
{"machine":"door_life","instance":"witness-2","state":"open","event":"door_event.shut","next":"closed"}
5 events, complete: true
line 2: InvalidInitial: machine `door_life` first step left `locked`, which is not an initial state (["closed"])
line 2: IllegalTransition: machine `door_life` has no transition `locked` on `unlatch` → `open`
```

The last two lines are about the wrong step, which has two faults. Its run does not start in an initial state, and `locked` has no transition on `unlatch`.

## Traces

A trace has one JSON object a line, one for each step a program took. The header line `# fair-trace 1` before them names the version of the format, and you can leave it out. Compare a trace with the machine to see whether the program follows its design.

`design.judge(picks)` of `fair-lang` gives a `Judge`, which holds recorded steps against the machines that `picks` accepts. It decides each step with the prover that `Design::check` uses. `judge.machines()` lists the machines, and `nth` below is the place of one in that list.

| Function | What it does |
|---|---|
| `covering_traces(&judge, nth)` | Makes `runs` of one machine that together take its transitions, and lists each transition that no run is found to take in `untaken` |
| `format_jsonl_trace(&events)` | Writes events as trace text |
| `trace_report(&judge, text, actions)` | Compares trace text with the machines |
| `verify_jsonl_trace_file_report(&judge, path)` | Does the same for a file |

Build an event with `TraceEvent::step(machine, instance, state, event, next)`. The event `INIT` states the first state of a run, which must be an initial state. Without it, the first step must leave an initial state. Steps with the same `instance` must follow on from each other. Give the full path of the machine, such as `FOLDER.MACHINE`. The last name is enough while only one machine has it. If machines in two folders have it, it names neither, and the step is an `UnknownMachine`.

A step on which the machine stays as it is, by `otherwise stay`, is allowed. It has the same `state` and `next`, it leaves each recorded field as it was, and it covers no transition. The recorded values must not make the guard of a transition true.

`with_field(name, value)` records a field of the machine's state record as it is after the step. `with_input(name, value)` records a value the step took in: one its event brings, by the name the event gives it, or a function the design leaves to the world, by its path. A `TraceFieldValue` holds a `bool`, a whole number, a text or the name of an enum variant without fields. `Null` stands for `none`.

The report compares all that is recorded around a step with all the design says of it: the guard, what the effects write, the rules they keep and the bounds of the record. A step is a mismatch where no value of what the trace leaves out makes the design allow it. The values that the step before left count too, for each field that nothing but steps of this machine may write.

A step can also list its actions, the operations and effects of the design that the program ran. Add them with `with_actions`. `TraceActions::Observed` compares the actions a step lists, and accepts a step that lists none. `TraceActions::ExplicitAdapter` also requires each operation and effect that the design declares for the step.

A `TraceReport` has `events_checked`, `mismatches`, `gaps` and `coverage`. `is_complete()` is true where nothing mismatches and the trace covers every state and transition. It does not look at the gaps.

A mismatch is a value in the report and not an error. It has a `line`, a `message`, a `kind` and a `step`. The `step` is the recorded event, with the full path of its machine. It is `None` for the first three kinds below, where the line gives no step of a machine.

| `TraceMismatchKind` | Meaning |
|---|---|
| `VersionMismatch` | The header line names another version of the format. The report reads no further. |
| `MalformedJson` | The line is not an event in JSON. |
| `UnknownMachine` | The design has no machine of that name, several machines have that last name, or the design has an error. |
| `InvalidInitial` | The run does not start in an initial state. |
| `StateDiscontinuity { left }` | The step does not start in `left`, where the last step of the instance ended. |
| `IllegalTransition` | The machine has no such transition and does not stay as it is there. With `ExplicitAdapter`, also a step whose actions do not name each operation and effect that the design declares, each by a name that fits only one. |
| `UnknownField { field }` | The machine's record has no such field. |
| `WrongField { field, recorded, allowed }` | The step does not give `field` the value `recorded`, or no input `field` has that value. `allowed` lists the values that the design allows there. For a field with many values, such as a number, it holds one of them. |
| `FalseGuard { held }` | The design does not take the transition from the recorded values `held`. |
| `UnmodeledAction { action }` | The design declares no `action` for the step. |

A gap names something that the trace does not say, with its `machine`, its `reason` and the number of `steps` it concerns. The design allows each of those steps for some value of it. A trace with a gap is not shown to follow the design. The `kind` of a gap is a `TraceGapKind`. It is `NotRecorded { field }` where a fuller trace can close the gap. Record that field or input in each step, and give each step an `instance`, since the fields of steps without one are not compared with each other. It is `NotDecided` where no trace can close the gap.

## Probes

A probe tests a fact that the design takes from the outside world, which a design marks as observed. It is a TOML file that names a command and what its output must say. The [todo example](../examples/todo/README.md) has one in `verify/probes`:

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

This program runs the probes of a project and records what they saw. Copy [`examples/todo`](../examples/todo/README.md) beside `refund`, and save the program as `src/bin/probe.rs`. The version in the output is that of your own `rustc`.

```rust
use std::error::Error;
use std::path::Path;

use fair_model::{carry_back_observations, load_probes_dir, run_probe};

fn main() -> Result<(), Box<dyn Error>> {
    let project = std::env::args().nth(1).ok_or("usage: probe PROJECT")?;
    let project = Path::new(&project);
    let specs = load_probes_dir(&project.join("verify/probes"))?;
    let seen: Vec<_> = specs.iter().map(|spec| run_probe(spec, project)).collect();
    for one in &seen {
        println!("{one}");
    }
    let (probes, sizes) =
        carry_back_observations(&project.join("design"), &seen).map_err(|why| why.to_string())?;
    println!("wrote {probes} probe rows and {sizes} size rows");
    Ok(())
}
```

```text
$ cargo run -q --bin probe todo
[verified] rustc_version (toolchain rustc_version) = `rustc 1.100.1 (20ddd0171 2026-11-25)` version [source: https://www.rust-lang.org/]
wrote 1 probe rows and 0 size rows
```

> [!WARNING]
> `run_probe` runs the command that the probe file names. Run only probes you trust.

`run_probe(&spec, folder)` runs the command in `folder` and always gives a `ProbeObservation`. A command may run for 10 seconds, or for the `timeout_secs` of its file. The `status` of the observation is one of these:

| `ProbeStatus` | Meaning | `is_failure()` | `grounds()` |
|---|---|---|---|
| `Verified` | The output is as expected | false | true |
| `Measured` | The file has no `expect_...` field, so the value is only recorded | false | true |
| `Contradicted` | The output is not as expected | true | false |
| `Unavailable` | The command failed as for `Failed`, but the file sets `allow_unavailable = true` | false | false |
| `Failed` | The command did not start, ran out of time or gave an error code | true | false |

`grounds()` is true where the probe ran and showed what it states. `probe_coverage(&observed, &seen)` takes the names of the observed nodes and the observations, and gives the nodes that some observation grounds as `covered` and the others as `uncovered`. `Design::observed_nodes` gives the paths of those nodes. Turn each into a `String` first.

`carry_back_observations` writes `probes.tsv` and `sizes.tsv` in the folder `meta` of the design. It replaces each table it writes, so pass the observations of every probe together. A probe with `table = "sizes"` goes into `sizes.tsv`, and every other probe into `probes.tsv`.

## Prove a statement without a design

`fair-solve` is the solver by itself. This program asks whether two whole numbers above 0 add up to at least 2. Save it as `src/bin/solve.rs`.

```rust
use fair_solve::{Answer, Engine, IntS, NotBuilt};

fn main() -> Result<(), NotBuilt> {
    Engine::<&'static str>::with(|e, asks| {
        let (x, y) = (e.var(IntS, "x"), e.var(IntS, "y"));
        let (zero, two) = (e.int(0), e.int(2));
        let (x_positive, y_positive) = (e.lt(zero, x)?, e.lt(zero, y)?);
        let sum = e.add(x, y)?;
        let at_least_two = e.le(two, sum)?;
        let givens = [e.closed(x_positive)?, e.closed(y_positive)?];
        let goal = e.closed(at_least_two)?;
        match e.prove(&asks, &givens, goal, &mut ()) {
            Answer::Proved(used) => println!("proved from givens {used:?}"),
            Answer::Refuted(_) => println!("refuted"),
            Answer::Unanswered(why) => println!("no answer: {why:?}"),
        }
        Ok(())
    })
}
```

```text
$ cargo run -q --bin solve
proved from givens [0, 1]
```

`Engine::with` opens a workspace for terms and gives `asks`, the right to put goals to it. `closed` turns a term into a statement you can ask about. The last argument of `prove` is for functions your program computes, and `&mut ()` means none.

`Answer::Proved` lists the givens the proof used, by position. `Answer::Refuted` holds a model, which is a set of values that breaks the goal. `Answer::Unanswered` is no verdict. It holds the limit that stopped the search, or a fault of the solver.

## Errors

Each error of `fair-lang`, `fair-base`, `fair-os` and `fair-model` prints a sentence with `{}`. A `main` that returns an error prints its `Debug` form instead, so print the error yourself, as `src/main.rs` above does. The shorter programs on this page do not, to stay short.

| Error | Crate | When you meet it |
|---|---|---|
| `Error` | `fair-lang` | The standard library does not load, two codes clash, a name matches no node, a query does not fit its node, an edit or `fmt` cannot be made, or `sameness` cannot compare the designs. That is so if a file does not read, if several nodes could own one key, or if a node of the older version has no key |
| `KindError` | `fair-lang` | `Kinds::new` gets two kinds with one name, or a kind that names one field twice |
| `NoDesign` | `fair-lang` | You asked `NoDesign::of`, and the folder holds no design |
| `Untaken` | `fair-lang` | `Design::taken` refuses text. It is the value in `Taken::Refused` |
| `Unparsed` | `fair-base` | `parse()` gets text that is no name, key or path |
| `Unreadable` | `fair-base` | `Design::read` meets a file that is not UTF-8, or the disk fails |
| `Unwritten` | `fair-base` | `write_to` cannot write a file |
| `OsError` | `fair-os` | `Run` cannot start a program, or `Disk` cannot make, remove or list a folder |
| `TableError` | `fair-model` | A probe table has another version (`VersionMismatch`), a row lacks columns (`MalformedRow`), or the disk fails (`Io`) |
| `TraceFileFault` | `fair-model` | A trace file is not there (`Missing`), is not UTF-8 (`NotText`) or cannot be read (`Unreadable`) |
| `String` | `fair-model` | `load_probes_dir` or `format_jsonl_trace` fails |
| `NotBuilt` | `fair-solve` | A term is built from parts that do not fit, or a number is out of range. It has only a `Debug` form |

You cannot match on the cases of `fair_lang::Error`. Show it to the person who gave the input. These are some of its messages:

```text
`nobody` names no node of the design
`nobody` names no node or folder of the design
the check's ledger holds no row of `payment`
the node is named `refund` already
fmt writes nothing while a file does not read: `design/a.fair`
the design after the change holds a node whose row in the ids table is in doubt: say which row it takes with settle first
```

Note three more things:

- A `.fair` file with a syntax error still gives a `Design`. The check reports a `parse` finding, and `Design::unread` lists the file.
- `TableError` does not implement `std::error::Error`. Turn it into text before you use `?`, as the probe program does.
- `read_probes_table` and `read_sizes_table` read a table that is not there as one without rows, and `load_probes_dir` gives no probes for a folder that is not there.
