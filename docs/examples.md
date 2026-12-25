# Worked examples

Learn to read what `fair` prints by breaking six small examples. Each section starts with an example that passes, changes one thing, and explains what `fair` then reports.

## Choose an example

The examples go from the smallest to the largest. Each one works on its own, so you can start with the one you need.

| Example | What it teaches | What finds the mistake |
|---|---|---|
| [refund](#refund-a-value-that-cannot-be-wrong) | A value that cannot be wrong | `fair check` |
| [door](#door-a-state-machine-and-its-traces) | A state machine and the traces a program writes | `fair verify --traces` |
| [login](#login-an-answer-within-a-time) | An answer within a time | `fair check` |
| [statement](#statement-a-read-that-stays-small) | A read that stays small | `fair check` and `fair costs` |
| [notes](#notes-what-is-open-and-who-may-call-what) | What is still open, who may call what, and what a command prints | `fair check` and `fair view` |
| [todo](#todo-a-whole-small-project) | A whole small project | `fair check` |

## Before you start

You need `fair` on your `PATH`. The [README](../README.md) says how to install it. The door example also needs `python3`.

Start at the top of a clone of `github.com/Nebopolis/fair-lang` and copy the examples, so that the originals stay as they are:

```bash
cp -R examples fair-examples
cd fair-examples
```

Each section starts in `fair-examples` with a `cd` into its own folder. Run `cd ..` when you finish a section.

### How to read a finding

A design is a folder of `.fair` files. The first line of each file, such as `# fair 1.0`, says that it holds a design. The folder is always named `design` here, and a command that names no folder reads `design` in the folder where you run it.

`fair check design` prints one line for each finding:

```text
error[cost.blowup] statement.fair:14 spent_by_card: spent_by_card reads account.cards more than once in one product: account.cards^2 × card.purchases
```

From left to right, you see:

1. The severity: `error`, `warning` or `note`.
2. The code of the finding, in brackets.
3. The file and the line.
4. The node. A node is one declaration of the design, such as a type, a function or a rule.
5. The reason.

An error or a warning makes `fair check` exit with code 1. A note does not.

### After you change a design

When you write or change a design of your own, run `fair fmt design`. It puts the files in their standard form. It also gives each new node a key, a short id that it stores in the `meta` folder of the design. A new node has no key before that, and `fair check` reports it as `names.no_row`.

You do not need to run `fair fmt` after the changes that break the examples below.

## Refund: a value that cannot be wrong

This example teaches you to state what must be true of a value, and to let `fair` look for an input that breaks it. The design is [`refund/design/refund.fair`](../examples/refund/design/refund.fair):

```fair
# fair 1.0
type cents = int where self ≥ 0
record payment { paid: cents, refunded: cents } where refunded ≤ paid

fn refundable(p: payment) → cents = p.paid - p.refunded
fn refund(p: payment, asked: cents) → payment = (
  match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
)
  rule never_more_than_was_paid must then result.refunded ≤ p.paid
  rule never_takes_a_refund_back must then p.refunded ≤ result.refunded
```

- `where` states a condition on every value of a type. An amount of `cents` is never negative, and no `payment` has more refunded than paid.
- `match` picks a case. When enough is left to refund, the part after `true →` adds the amount to `refunded`. Otherwise the part after `false →` gives the payment back unchanged. `...p` copies the fields that the line does not name.
- The two rules belong to `refund`. After `then` stands what must be true of each call, and `result` is the value that `refund` gives. `must` makes a broken rule an error.

You write no test values. The prover inside `fair` looks for an input that breaks a rule, among all possible inputs. Each such question is called a goal. Check the design, then ask about one rule:

```console
$ cd refund
$ fair check design
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
$ fair explain never_more_than_was_paid
refund.fair:9 holds
```

`holds` means that no input breaks the rule.

Now make a mistake. In line 7 of `design/refund.fair`, compare the amount with everything that was paid, and forget the earlier refunds:

```diff
-  match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
+  match asked ≤ p.paid | true → payment { ...p, refunded = p.refunded + asked } | false → p
```

```console
$ fair check design
error[steps.breaks] refund.fair:9 refund.never_more_than_was_paid: refund breaks it for refund.p = payment { payment.paid = 1, payment.refunded = 1 }, refund.asked = 1, where it gives payment { payment.paid = 1, payment.refunded = 2 }
error[types.refinement] refund.fair:7 refund: payment { payment.paid = 1, payment.refunded = 2 } where refund.asked = 1 breaks the refinement payment states, which every payment asks
summary: 2 errors, 0 warnings, 0 notes in 1 .fair files
```

The first error gives a counterexample, an input that breaks the rule. One cent was paid, and that cent is already refunded. Somebody asks for one cent more. The function allows it, so the refunds come to two cents for a payment of one.

The second error is the same mistake seen from the type. The new `payment` breaks its own `where` condition, which `fair` calls a refinement. Put `refundable(p)` back and both errors go away.

## Door: a state machine and its traces

This example teaches you to describe a life cycle, and to compare a running program with it. The design is [`door/design/door.fair`](../examples/door/design/door.fair):

```fair
# fair 1.0
use std.observed { observed }

enum door_state = closed | open | locked
enum door_event = unlatch via observed | shut via observed | bolt via observed
record door { state: door_state }
var front: door

machine door_life over front.state on door_event initial closed terminal locked otherwise stay
  closed on unlatch → open
  closed on bolt → locked
  open on shut → closed
```

- `via` attaches extra information to a declaration. `via observed` says that the event is observed: it comes from outside the design, here from a person who moves the door. `use` loads a part of the standard library, such as `std.observed`.
- `front` is one door. The machine `door_life` changes `front.state` when a `door_event` happens. It starts at `closed` and ends at `locked`. Each line below it is a transition: a state, an event and the next state.
- `otherwise stay` covers every other pair of a state and an event. The door then stays as it is.

`fair verify` walks every state that the machine can reach:

```console
$ cd door
$ fair check design
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
$ fair verify design
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
checked 1 machines in 1 .fair files
```

`[builtin-bfs]` is the search built into `fair`. The diameter is the most steps that it needs to reach a state.

### Check what a program did

A trace is a file in which a program records each transition it makes. [`door.py`](../examples/door/door.py) is such a program. It ends with these lines:

```python
with open("door.jsonl", "w") as log:
    log.write("# fair-trace 1\n")
    front = Door(log, "front")
    front.unlatch()
    front.shut()
    front.bolt()
```

Run it and look at the trace. After the first line, each line is one JSON object. The `INIT` line gives the state in which the door starts.

```console
$ python3 door.py
$ cat door.jsonl
# fair-trace 1
{"machine": "door_life", "instance": "front", "state": "closed", "event": "INIT", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "unlatch", "next": "open"}
{"machine": "door_life", "instance": "front", "state": "open", "event": "shut", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "bolt", "next": "locked"}
```

Compare the trace with the design. `--require-coverage` also fails the run when the trace leaves out part of the machine.

```console
$ fair verify design --traces door.jsonl --require-coverage
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] door.jsonl: conformant (4 events, states 3/3, transitions 3/3)
  door_life: states 3/3, transitions 3/3
checked 1 machines in 1 .fair files
```

### Break the program

This time the design is right and the program is wrong. Delete one line near the end of `door.py`, so that the program bolts an open door:

```diff
     front.unlatch()
-    front.shut()
     front.bolt()
```

```console
$ python3 door.py
$ fair verify design --traces door.jsonl
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] line 4: machine `door_life` has no transition `open` on `bolt` → `locked`
[trace] door_life: uncovered reachable transition `closed --(door_event.bolt)--> locked`
[trace] door_life: uncovered reachable transition `open --(door_event.shut)--> closed`
checked 1 machines in 1 .fair files
```

The command exits with code 1. Read the output in this order:

1. The `[builtin-bfs]` line is about the design alone, and it still passes.
2. `line 4` is the fault. The fourth line of `door.jsonl` takes a transition that the design does not have.
3. The `uncovered` lines name the transitions that this trace never took. Without `--require-coverage` they do not fail the run.

Correct the program. If a real door may do this, add the line `  open on bolt → locked` to the design instead. Then run `fair fmt design`, because the new transition needs a key.

> [!NOTE]
> A trace may also record an event that leaves the door as it is, such as `shut` on a closed door. `otherwise stay` allows it. Give such a line the same `state` and `next`. It covers no transition.

The [integration guide](integration.md) shows how to write traces from a program of your own.

## Login: an answer within a time

This example teaches you to promise that something ends in time. The design is [`login/design/login.fair`](../examples/login/design/login.fair):

```fair
# fair 1.0
use std.clock
use std.observed

const patience: duration = 10s
enum login_state = signed_out | waiting | signed_in | failed
enum login_event =
  | submit via observed.observed
  | accepted via observed.observed
  | rejected via observed.observed
  | no_answer via clock.timer { after = 8s }
record session { state: login_state }
var login: session

machine login_flow over login.state on login_event initial signed_out terminal signed_in, failed
  signed_out on submit → waiting
  signed_out on accepted, rejected, no_answer → stay
  waiting on submit → stay
  waiting on accepted → signed_in
  waiting on rejected → failed
  waiting on no_answer → failed
  rule every_attempt_ends must when submit then ◇≤ patience · state ∈ { signed_in, failed }
```

- A timeout is an event like the others. `clock.timer { after = 8s }` brings `no_answer` when the login has waited for 8 seconds.
- `→ stay` names the events that change nothing in a state. The door used `otherwise stay` for all of them at once.
- In the rule, `when submit` says when the promise starts. Read `◇≤ patience ·` as "within `patience`, this becomes true". So every submitted login is `signed_in` or `failed` within 10 seconds.

```console
$ cd login
$ fair check design
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
$ fair explain every_attempt_ends
login.fair:22 holds
```

Now let the timer wait longer than the promise. Change line 11 of `design/login.fair`:

```diff
-  | no_answer via clock.timer { after = 8s }
+  | no_answer via clock.timer { after = 12s }
```

```console
$ fair check design
error[steps.breaks] login.fair:22 login_flow.every_attempt_ends: a run of login_flow the rule's occasion starts may not reach its target in time: the waits along a run from login_state.waiting may add to more than the bound
summary: 1 errors, 0 warnings, 0 notes in 1 .fair files
```

When no answer comes, the login stays in `login_state.waiting` for 12 seconds, and the rule allows 10. The finding has a name for each part of the rule. The occasion is `submit`, the target is `signed_in` or `failed`, and the bound is `patience`.

Shorten the timer or raise `patience`, whichever is wrong.

## Statement: a read that stays small

This example teaches you to find out, before you write any code, how much a function will read. The design is [`statement/design/statement.fair`](../examples/statement/design/statement.fair):

```fair
# fair 1.0
use std.cost

pub record account {
  cards: list[card],
  purchases: list[purchase] via cost.union { over = account.cards, of = card.purchases }
}
pub record card { account: account, purchases: list[purchase] }
pub record purchase { card: card, amount: int }
  via cost.table { keys = { card } }

fn spent_on(c: card) → int = sum p ∈ c.account.purchases where p.card = c · p.amount
pub fn spent_by_card(a: account) → list[int] = each c ∈ a.cards · spent_on(c)
  via cost.budget { within = account.purchases }
```

- `cost.union` says that the purchases of an account are the purchases of all its cards.
- `cost.table` says that purchases are rows of a table, and that you can look them up by `card`.
- `sum p ∈ ... where ... · p.amount` adds up `p.amount` for the purchases that pass the `where` filter. `each` makes a list with one value for each card.
- `cost.budget` sets the most that `spent_by_card` may read: the purchases of one account.

`fair costs` lists each function that has a budget, and calls it a command:

```console
$ cd statement
$ fair check design
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
$ fair costs design
rank grade       factors   ~10^  command at: worst product
   1 in_budget       2      -  spent_by_card statement.fair:13: `account.cards` × `card.purchases`
```

The last column is the most that the function reads: the cards of an account, times the purchases of one card. `factors` counts the collections in that product. `~10^` is an order of magnitude, and it is `-` because this design states no sizes.

Now drop the filter on the card in line 12 of `design/statement.fair`:

```diff
-fn spent_on(c: card) → int = sum p ∈ c.account.purchases where p.card = c · p.amount
+fn spent_on(c: card) → int = sum p ∈ c.account.purchases · p.amount
```

```console
$ fair check design
error[cost.blowup] statement.fair:14 spent_by_card: spent_by_card reads account.cards more than once in one product: account.cards^2 × card.purchases
summary: 1 errors, 0 warnings, 0 notes in 1 .fair files
$ fair costs design
rank grade       factors   ~10^  command at: worst product
   1 blowup       3      -  spent_by_card statement.fair:13: `account.cards`^2 × `card.purchases`
```

The finding points at the line of the budget, and `fair costs` points at the function above it. `account.cards^2` is the part to look for. The function goes through the cards, and for each card it now reads the purchases of every card. An account with 10 times the cards costs 100 times the reads.

The totals are wrong too, but no rule in this design says so. The cost alone shows the mistake. Put the filter back, and each card reads only its own rows again.

`fair costs` exits with code 0 even when it lists a `blowup`. Use `fair check` when a script must fail.

## Notes: what is open and who may call what

This example teaches you to write down a decision that nobody has made yet, and to state which part may call which. The design is [`notes/design/notes.fair`](../examples/notes/design/notes.fair):

```fair
# fair 1.0
use std.view

pub record note { title: text, words: int }
pub interface Notes
  op List() → list[note]
  op Remove(text)

component web
component store
flow web → store { Notes.List, Notes.Remove }

const keep_removed: duration = ? ∈ { 1d, 30d } interim 30d
fn is_gone(removed_for: duration) → bool = removed_for > keep_removed

view.view listed {
  of = note,
  at = command { program = "notes", words = ["list"], layout = view.line_layout.table },
  shows = [title, words]
}
```

- An `op` is a call that an interface offers. The `flow` line lets `web` call `List` and `Remove` on `store`.
- The `?` is a hole, a value that is not decided yet. The choice is between 1 day and 30 days. `interim 30d` is what the code does until somebody decides.
- `view.view` states which columns the command `notes list` prints.

```console
$ cd notes
$ fair check design
note[flows.unserved] notes.fair:11: Notes.List flows to store, which takes it in no transition, rule or machine
note[flows.unserved] notes.fair:11: Notes.Remove flows to store, which takes it in no transition, rule or machine
summary: 0 errors, 0 warnings, 2 notes in 2 .fair files
```

The two findings are notes, so the check passes. They say that nothing in the design states what `store` does when `web` calls it. The second file is `design/search/search.fair`, which you use at the end of this section.

Ask what is open, and what `web` may call:

```console
$ fair open design
hole keep_removed notes.fair:13 ?; 1 nodes rest on it, 0 of them must rules
$ fair grants web
Notes.List on store  # notes.fair:11
Notes.Remove on store  # notes.fair:11
```

One node, the function `is_gone`, rests on the open value.

Now remove the interim value from line 13 of `design/notes.fair`:

```diff
-const keep_removed: duration = ? ∈ { 1d, 30d } interim 30d
+const keep_removed: duration = ? ∈ { 1d, 30d }
```

```console
$ fair check design
note[flows.unserved] notes.fair:11: Notes.List flows to store, which takes it in no transition, rule or machine
note[flows.unserved] notes.fair:11: Notes.Remove flows to store, which takes it in no transition, rule or machine
error[open.interim] notes.fair:13 keep_removed: a hole chosen among a set names the `interim` the code implements
summary: 1 errors, 0 warnings, 2 notes in 2 .fair files
```

You may leave the choice open, but the code has to do something in the meantime. The error asks you to say what. Name an interim value, or decide and write `= 30d` in place of the hole.

### Compare printed output with a view

`fair view listed listed.txt` compares the text in `listed.txt` with the view `listed`. The `notes` folder has two samples of what `notes list` could print. In the second one, a title is too long for its column:

```console
$ cat listed.txt
title      words
some note  12
$ fair view listed listed.txt
$ cat listed-wrong.txt
title      words
some note long12
$ fair view listed listed-wrong.txt
line 2: the value of `words` does not start at its column
```

`fair view` prints nothing and exits with code 0 when the output fits the view. For the second file it names the line and exits with code 1.

### Check one folder

`design/search` is a folder inside the design. To see only the findings of that folder, put its name after `design` in the command:

```console
$ fair check design search
summary: 0 errors, 0 warnings, 0 notes in 2 .fair files
```

`search` is the scope here, the part of the design whose findings you ask for. The findings in `notes.fair` are outside it, so you do not see them. The summary still counts both files, because `fair` reads the whole design.

## Todo: a whole small project

This example teaches you how several files, a larger machine and its rules work together. The [todo walkthrough](../examples/todo/README.md) lists the files and leads you through a first mistake, traces that `fair` writes itself, and a probe. A probe is a small file that names a command to run and what its output must contain.

This section makes another mistake, an off-by-one error. These lines of [`todo/design/items.fair`](../examples/todo/design/items.fair) limit how often a finished item can be reopened. On this page, `...` on a line of its own stands for lines that are left out.

```fair
const max_reopens: int = 3
...
fn may_reopen = reopens < max_reopens
...
  done on reopen
    | may_reopen → active do count_reopen
    | else → stay
...
  rule r_reopens_bounded must then reopens ≤ max_reopens
```

`may_reopen` has no parameters, so it reads `reopens` from the item itself. The transition has two cases. When `may_reopen` is true, the item becomes `active`, and `do` runs `count_reopen`, which clears the finish time and adds one to `reopens`. Otherwise the item stays `done`.

```console
$ cd todo
$ fair check design
note[flows.unbrought] items.fair:21 item_lifecycle: nothing brings item_event.block: no flow from the outside, send or timer raises it, and it carries no `via observed`
...
summary: 0 errors, 0 warnings, 6 notes in 4 .fair files
```

The six notes, one for each event, say that the design does not state who sends the events. The check passes.

Now change `<` to `≤` in line 9 of `design/items.fair`:

```diff
-fn may_reopen = reopens < max_reopens
+fn may_reopen = reopens ≤ max_reopens
```

```console
$ fair check design
...
error[steps.breaks] items.fair:38 item_lifecycle.r_reopens_bounded: step item_state.done on item_event.reopen → item_state.active (case 1) of item_lifecycle breaks item_lifecycle.r_reopens_bounded when item.state = item_state.done, item.reopens = 3, item.finished after call 1 = none, item.reopens after call 2 = 4, item.reopens after call 1 = 3, item.state' = item_state.active, item.reopens after call 3 = 4, item.reopens' = 4
...
summary: 2 errors, 0 warnings, 6 notes in 4 .fair files
```

A long finding like this one has three parts:

1. The rule that breaks is `r_reopens_bounded`.
2. The step that breaks it is `done` on `reopen` to `active`. `(case 1)` is the first case of the transition, the one with `may_reopen`.
3. The values after `when` are the counterexample. A plain name is the value before the step, and a name with a prime mark, `'`, is the value after it.

So `item.reopens = 3` and `item.reopens' = 4` mean that an item that was reopened three times is reopened a fourth time. `count_reopen` changes the item in several calls, and the `after call` values show the fields between those calls. You can skip them on a first read.

The output above leaves out the second error, which has the same cause. It is about the rule `r_reopen_limit` at line 39, which says that an item at the limit stays `done`.

`fair verify` does not see this mistake:

```console
$ fair verify design
[builtin-bfs] item_lifecycle: passed (5 states, 25 transitions, diameter 2)
checked 1 machines in 4 .fair files
```

It follows only the states and events of the machine. It does not look at fields such as `reopens`, which `fair check` covers. Run both commands on your own designs.

## Where to go next

- The [usage guide](usage.md) describes every command and option.
- The [integration guide](integration.md) puts these checks into CI and into your own program.
- The [language reference](../crates/language/fair-lang/LANGUAGE.md) explains every form that a design can use.
