# Getting started

In this tutorial you write two small designs, a refund and a door, and check both with `fair`. A design is a folder of `.fair` files that state what a program must do. `fair` finds where those statements contradict each other, such as a function that breaks a rule, before you write the program.

You need `fair` on your `PATH`. The [README](../README.md) shows how to install it. The two sections about traces also use Python 3. Check that `fair` runs:

```bash
fair version
```

```text
fair 1.0.0 (language 1.0)
```

## Write your first design

Start in an empty folder. Make a folder for the refund and one named `design` inside it, then go into `refund`:

```bash
mkdir -p refund/design
cd refund
```

`fair` reads the folder `design` of the folder you run it in. Save this text as `design/refund.fair`:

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

Copy the text instead of typing it. The symbols `≥`, `≤` and `→` belong to the language, and `fair` refuses `>=`, `<=` and `->`. The indent matters too: the two rules belong to `refund` because they stand under it.

From top to bottom, the file says:

- `# fair 1.0` is the header, with the version of the language. A design has no other `#` comments.
- `type cents` is a whole number that is never negative. The condition after `where` is a refinement: it limits which values the type has. `self` is the value itself.
- `record payment` groups two amounts. Its refinement says that nobody gets back more than they paid.
- `fn refundable` is a function. It takes a payment and gives the amount that is left to refund.
- `fn refund` takes a payment and the amount asked for. `match` tests a condition, and each `|` starts a case. In the `true` case, the function gives a payment with a higher `refunded`, and `...p` copies its other fields from `p`. In the `false` case, it gives `p` unchanged.
- Each `rule` has a name and a condition that must always hold. The condition follows `must then`. Under a function, `result` is the value the function gives.

The first rule says that the total refunded never exceeds what was paid. The second says that a refund never lowers what was already refunded.

## Format and check it

Run the formatter in the folder `refund`:

```bash
fair fmt
```

```text
read 1 .fair files, 1 files written
```

`fair fmt` puts each file into one standard layout. It also gives each node a key. A node is one part of a design that `fair` tracks, such as a type, a function or a rule. A key is a short random id that identifies the node. The one file it wrote here is new. It holds those keys, in the folder `design/meta`. Your `refund.fair` already had the standard layout, so it did not change. Commit that folder together with your design.

Run `fair fmt` after each change to a design. If you add a node and skip this step, `fair check` reports the error `names.no_row`.

Now check the design:

```bash
fair check
```

```text
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
```

The check does more than read the file. It proved both rules for every possible payment and every amount. A test tries only the values you pick. `fair audit` counts the rules and says how many are proved:

```bash
fair audit
```

```text
rules: 2 total (2 proved, 0 not shown, 0 of what calls do, 0 assumptions, 0 failed)
machines: 0 total (0 transitions)
```

## Break a rule

Now make a mistake that is easy to make in real code. The function will compare the amount with what was paid and ignore the earlier refunds. In `design/refund.fair`, replace `refundable(p)` on line 7 with `p.paid`, so that the line reads:

```fair
  match asked ≤ p.paid | true → payment { ...p, refunded = p.refunded + asked } | false → p
```

Check the design again:

```bash
fair check
```

```text
error[steps.breaks] refund.fair:9 refund.never_more_than_was_paid: refund breaks it for refund.p = payment { payment.paid = 1, payment.refunded = 1 }, refund.asked = 1, where it gives payment { payment.paid = 1, payment.refunded = 2 }
error[types.refinement] refund.fair:7 refund: payment { payment.paid = 1, payment.refunded = 2 } where refund.asked = 1 breaks the refinement payment states, which every payment asks
summary: 2 errors, 0 warnings, 0 notes in 1 .fair files
```

The command exits with code 1, as it does for any error or warning.

## Read the counterexample

Each line above the summary is a finding. The first one has these parts:

| Part | Meaning |
|---|---|
| `error[steps.breaks]` | How serious the finding is, and its code. |
| `refund.fair:9` | The file and the line of the rule. |
| `refund.never_more_than_was_paid` | The name of the rule, after the function it stands under. |
| The rest of the line | A counterexample: values for which the rule does not hold. |

Read the counterexample as a small story:

1. A payment of 1 cent is already refunded in full: `paid` is 1 and `refunded` is 1.
2. Somebody asks for 1 cent more.
3. The function compares 1 with `paid`, finds that it fits, and pays again.
4. Now `refunded` is 2 and `paid` is still 1, which the rule forbids.

The second finding has the same cause. The result is not a valid `payment`, because the refinement on line 3 forbids a `refunded` higher than `paid`.

## Repair it

Put `refundable(p)` back on line 7:

```fair
  match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
```

```bash
fair check
```

```text
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
```

To ask about one rule only, give its name to `fair explain`:

```bash
fair explain refund.never_more_than_was_paid
```

```text
refund.fair:9 holds
```

The answer is `holds` for a rule that is proved and `breaks` for one with a counterexample. An answer of `undecided` means that `fair` found neither a proof nor a counterexample.

## Add a state machine

The refund is one calculation. A door is different: it has a state, and events change that state. You describe this with a state machine.

Make a second design beside the first, and go into its folder:

```bash
cd ..
mkdir -p door/design
cd door
```

Save this text as `design/door.fair`:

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

The new forms are:

- `use` brings in a name from another module. `std` is the library that comes with `fair`.
- `enum` lists the values a type can have. Here one enum lists the states and one lists the events.
- `via observed` marks an event that comes from outside the design. A person unlatches the door, and the design only sees it happen. The name `observed` comes from the `use` line.
- `var front` is a door whose value changes over time.
- `machine door_life` says how `front.state` changes on each `door_event`. `initial closed` is the state it starts in. `terminal locked` is a final state, which no transition may leave.
- Each indented line is a transition: a state, the event, and the state that follows.
- `otherwise stay` answers every other event. If you bolt an open door, nothing changes. Without these two words, `fair check` warns about each event that `closed` or `open` has no transition for.

Format and check the design:

```bash
fair fmt
fair check
```

```text
read 1 .fair files, 1 files written
summary: 0 errors, 0 warnings, 0 notes in 1 .fair files
```

## Verify the machine

`fair check` proves the rules of a design. `fair verify` explores its machines. It starts each one in its initial state, follows every transition, and reports which states it can reach.

```bash
fair verify
```

```text
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
checked 1 machines in 1 .fair files
```

The machine can reach all 3 states and take all 3 transitions. The diameter is the number of steps to the farthest state. Here `open` and `locked` are both one step from `closed`.

## Check a trace of a program

So far you checked the design alone. You can also check a program against it. The program writes a trace, a file with one line for each step it takes, and `fair` compares that file with the design.

This program is a door that writes a trace. Save it as `door.py` in the folder `door`, beside `design`:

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

Run it, then look at the trace it wrote:

```bash
python3 door.py
cat door.jsonl
```

```text
# fair-trace 1
{"machine": "door_life", "instance": "front", "state": "closed", "event": "INIT", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "unlatch", "next": "open"}
{"machine": "door_life", "instance": "front", "state": "open", "event": "shut", "next": "closed"}
{"machine": "door_life", "instance": "front", "state": "closed", "event": "bolt", "next": "locked"}
```

The first line is the header of every trace. Each line after it is one JSON object with these fields:

| Field | Meaning |
|---|---|
| `machine` | The machine of the design that the step belongs to. |
| `instance` | The name of the door that took the step. `fair` uses it to check that each step of a door starts where its last step ended. |
| `state` | The state before the event. |
| `event` | The event. `INIT` records the state a door starts in. |
| `next` | The state after the event. |

A program in any language can write such a file. Check the trace against the design:

```bash
fair verify --traces door.jsonl
```

```text
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] door.jsonl: conformant (4 events, states 3/3, transitions 3/3)
  door_life: states 3/3, transitions 3/3
checked 1 machines in 1 .fair files
```

`conformant` means that the design allows every step of the trace. `states 3/3` and `transitions 3/3` say how much of the machine the trace covers.

## Catch a program that departs from its design

Delete the line `front.shut()` near the end of `door.py`. The program now bolts the door while it is open. Run it and check the new trace:

```bash
python3 door.py
fair verify --traces door.jsonl
```

```text
[builtin-bfs] door_life: passed (3 states, 3 transitions, diameter 1)
[trace] line 4: machine `door_life` has no transition `open` on `bolt` → `locked`
[trace] door_life: uncovered reachable transition `closed --(door_event.bolt)--> locked`
[trace] door_life: uncovered reachable transition `open --(door_event.shut)--> closed`
checked 1 machines in 1 .fair files
```

The first line still says `passed`, because the design did not change. The next line names the fault: line 4 of `door.jsonl` locks an open door. The design has no such transition, since `otherwise stay` keeps an open door open when you bolt it. The two `uncovered` lines name transitions of the design that this trace never takes. They are no faults. The wrong step on line 4 makes the command exit with code 1.

Put `front.shut()` back between `front.unlatch()` and `front.bolt()`, and run both commands again. The trace is `conformant` once more.

## Where to go next

- [Examples](examples.md) explains the designs in this repository. The [todo walkthrough](../examples/todo/README.md) takes a larger machine through the same steps.
- [Usage](usage.md) says what every `fair` command does, and how to read its findings.
- [Integration](integration.md) shows how to run the checks in CI.
- The [language reference](../crates/language/fair-lang/LANGUAGE.md) describes every form you can write in a design.
