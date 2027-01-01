# The table

Each cell of the table takes three parts: something a design states, a kind of step, and a kind of place that holds a value. It puts them together into small designs. In some of them the statement is true, and in others the step makes it false.

A part is one file in `statements/`, `steps/` or `places/`. No cell is written by hand, so a new part adds a whole row or column.

Each part says two things apart from each other:

- its text in `.fair`
- what that text means, as a formula in the syntax of Z3

Z3 reads the formulas alone and says of each design whether the statement is true in it. The checker reads the text alone and has to say the same. A formula comes from the guide, `crates/language/fair-lang/LANGUAGE.md`, and never from what the checker says. Where the checker says otherwise, the part stays as the guide has it, and the cell is a finding.

## Run it

```sh
cargo test -p fair-model --test table -- --nocapture --include-ignored
```

It prints each design of which the checker and Z3 do not say the same, and holds them to `known_cells.tsv` and `known_pairs.tsv`. A difference those do not list fails the test, and so does one they list that is no more. So a change to the checker that mends a cell takes its line out.

The run asks each cell that has the statement `state`, the step `transition` or the place `var`. `TABLE=all` asks every cell, which takes many times as long. `TABLE_PART=2/5` asks the second of five parts of them, as CI does in five jobs at once. To see cells whole, name them by any of their words:

```sh
TABLE="state folder transition var" cargo test -p fair-model --test table -- --nocapture --include-ignored
```

The test reads the parts as it runs, so a change to one needs no build. Each line of a list is the start of a line that the run prints, up to what the checker says. The first field of both is one of these:

| Word | What the checker says |
|---|---|
| `false-but-silent` | nothing, of what is false |
| `true-but-breaks` | that what is true breaks |
| `false-but-undecided`, `true-but-undecided` | that it cannot tell |
| `false-for-another-reason` | that it is false, as no step writes what it reads, where one does |
| `other-breaks` | that something else is false, which the design does not state wrongly |
| `refused` | that it is no design to ask |
| `guide-unclear` | something else than the part, which has `unclear` |

`unclear` stands in a step or a pair where the guide can also be read another way, or does not say that the wrong design is wrong. It gives what the guide does say. So each other line is a fault of the checker, and each of these is a question to the language.

## Values

A place has a type and two values of it, `a` and `b`. Formulas speak of these names:

| Name | What it is |
|---|---|
| `a`, `b` | the two values, which are never the same |
| `now`, `next` | what the place holds before the step and after it |
| `value` | what the step writes in this design: `a`, `b`, or `now` |
| `kept` | whether a lifespan end leaves the place as it was |
| `names_end` | whether the statement names the lifespan end or cut event in its `when` |
| `by_target` | whether the target of a transition writes the place, and no call |
| `(idle now)`, `(idle next)` | where the place is the state of the machine, that the state is `idle`. Else it is true |
| `(put x)` | what the call leaves where it found `x`: the `value`, or `x` where it writes what the place holds |
| `(typed x)` | where the statement is the type of the place or the condition of its record, that `x` meets it. Else it is true. It is for a value that no rule states, of which only the type is known |

Nothing else is known of a value. So a formula may not rest on a third value, or on the order of two.

## Holes

`{name}` is a hole that another part fills. A `{` of a design itself has a blank after it. A hole alone on its line may be filled by several lines, which stand at its indent, and the line goes where nothing fills it.

## A statement

```toml
says = "A rule of a state, which holds after every step."
guide = "13, Scope: a state rule is asked after every step that writes a place the rule reads"
stands = ["folder", "component", "machine"]
over = "state"
text = "rule r must then {each}{now} ≠ {b}"
claim = "(distinct now b)"
writes = ["a", "b"]
```

- `stands` lists each place the text may stand at. Each is a row of its own.

  | It stands at | What it is |
  |---|---|
  | `folder`, `component`, `machine` | a rule there |
  | `call` | a rule under the effect or the definition that writes |
  | `record` | the condition after `where` of the record that holds the place |
  | `type` | the whole type of the place |

- `over` is `state` where the claim speaks of one state, which it then calls `now`. It is taken to hold before the step. `over` is `step` where the claim speaks of `now` and `next`.
- `writes` lists what the step writes, a design for each: `a`, `b`, `now` for what the place holds, or `nothing` where no rule says what it becomes. Give one that keeps the claim true at a plain `transition`, and one that makes it false there.
- A rule is named `r`. Keep one rule to a statement.
- `beside` gives lines that stand beside the text, such as a function the rule calls. Where the rule stands under the machine, they stand under the component and read the place as the component does.
- `folder` gives lines that always stand at the top of the folder, such as a const or a type.

Holes of a text:

| Hole | What fills it |
|---|---|
| `{now}`, `{next}` | the place, before the step and after it |
| `{a}`, `{b}`, `{type}` | the values and the type of the place |
| `{occasion}` | the step, as a `when` names it. The rule is then asked of that step alone |
| `{for}` | ` for MACHINE`, right after the name of a rule that has `{occasion}`, where it needs one |
| `{each}` | the binder before a condition that has no `{next}`, for a place that is one of many |

## A place

```toml
says = "A field of the record of a var that a machine runs over."
guide = "11, The header: the machine's fields and the var's fields are one place"
kept = false
path = "work.p"
holder = "work"

[fills]
fields = ", p: {type}"
where = "{where}"
under = "{under}"

[read]
folder = "worker.work.p{'}"
component = "work.p{'}"
machine = "p{'}"
call = "work.p{'}"
record = "p{'}"
```

- `kept` says whether a start of the process leaves it as it was.
- `path` is what the `writes` of a call names.
- `read` says how each place to stand reads it. `{'}` is where the prime goes.
- `lacks` gives the reason for each place to stand that `read` leaves out. It has `type` where nothing in `fills` has `{type}`.
- `type`, `a` and `b` are `int`, `1` and `2` where they are left out. `only_two = true` says that the type has no other value.
- `fills` gives what the place adds to a step's design, by hole. In it, `{type}` is the type. The record that holds the place ends its line with `{where}`, and has `{under}` on a line of its own below. Where that record is `job`, the place fills the holes `where` and `under` of the step with them. Where it is a record of the place's own, they stand in that record's lines under `folder`, and `job` gets neither.
- `holder` is how a transition reads that record. A place that no record holds has none.
- `each` stands before a condition over a place that is one of many, as `∀ t ∈ tasks · `.
- `sets` gives, for `call`, `component` and `folder`, what says that the place becomes `{value}`, where that is not `{next} := {value}`. An entry of a map is set by a rule that states the whole map. `stays` gives what says that it stays as it was, where `sets` cannot say so.
- A place that is written through a parameter fills `params`, `args`, and `forward`, which is how an effect passes its own parameter on.
- `by_target` marks a place that a transition's target writes. It is what the calls state instead.

## A step

```toml
says = "A case of a transition that a condition guards."
guide = "11, Transitions take cases"
occasion = "go"
machine = "turning"
does = "(and (idle now) (or (= next value) (= next a)))"
design = """
# fair
{uses}
enum phase = idle | busy | shut
enum event = go | tick
{folder}
record job { state: {states}, other: int{fields} }{where}
  {under}
component worker
  var work: job
  {component}
  var ready: bool
  effect put{params} writes {path}
    {set}
    {at call}
  effect put_a{params} writes {path}
    {set a}
  machine turning over {over} on event initial idle{runs}
    idle on go
      | ready → {to} do put{args}
      | else → {to a} do put_a{args}
    {at machine}
  {at component}
{at folder}
"""
```

- `design` is a whole design with the step in it. Let no other step write the `value`, and let no rule but the statement speak of the place. Keep the names `worker`, `work`, `job`, `phase` and `put`, since places read through them.
- `occasion` is how a `when` names the step. `machine` is the machine that a rule outside it is written `for`, where the occasion is an event.
- `does` says what the place holds after the step that the occasion names. Where that step has several outcomes, it allows each. A step that leaves a machine in `idle` has `(idle now)`.
- `others` lists the same for each other step of the design. A rule that names an occasion is not asked of them.
- A place that is the state of the machine is written by the target and by no call. So a step with two calls has `(ite by_target (= next value) (= next a))`, and one that stops before it reaches its target says `(or by_target ...)` of what the calls wrote.
- `beyond` lists the same for steps that a rule of every step asks nothing of where it stands deeper. Under `component` are those of the component's other machines, and under `folder` those of other components. A rule of a state is asked of them wherever it stands.
- `call` says what `put` does to the place, `(= next value)` where it is left out. `calls` lists the same for the design's other calls, where one leaves what the type of the place may forbid.
- `sets_at` is where the lines stand that say what the call writes: `call`, or `component` for an op that rules serve, or `folder` for a call of another component, or `record` for an op of the record that holds the place. `under` is then what stands under that record, and `before` is what stands before the place there, such as `self.`.
- `gives` is what the call writes, where that is not the value alone, such as `pick{forward}.result`. `{set}` and `{becomes}` then say that the place becomes this. With `is_any = true` they say that it becomes any value of the type that `gives` names.
- `lacks` gives the reason for each hole the design leaves out, and for `occasion` where nothing names the step. A cell that needs it then has no design, for that reason.

| Hole | What fills it | Where nothing does |
|---|---|---|
| `{uses}`, `{folder}` | `use` lines, and declarations of the folder. Every design has both | no line |
| `{component}` | declarations of the component | no line |
| `{fields}`, `{where}`, `{under}` | more fields of `job`, its condition, and what stands under it | nothing |
| `{states}` | the type of `job.state` | `phase` |
| `{over}`, `{runs}` | what the machine runs over, and for each of what | `work.state`, nothing |
| `{path}` | the `path` of the place | |
| `{params}`, `{args}` | the parameters of `put`, and what its call gives. Every effect and call whose name begins with `put` has them | nothing |
| `{forward}` | what an effect with `{params}` gives a call that it makes | `()` |
| `{now}`, `{next}`, `{type}`, `{a}`, `{b}`, `{value}` | the place as the call reads it, its type and values, and the `value`, for a call that says what it writes in a form of its own | |
| `{holder}` | how a transition reads the record that holds the place | |
| `{set}` | a rule that says that the place becomes the `value` | no line |
| `{becomes}` | the same as a condition, as `p' := 1`, for a rule that says more | `true` |
| `{to}` | the state the transition goes to | `busy` |
| `{at folder}`, `{at component}`, `{at machine}`, `{at call}` | the statement, where it stands there | no line |

`{set a}`, `{becomes a}` and `{to a}` are for a second call or case, which writes `a` whatever the `value` is. `b` and `now` go there too.

Only the steps named `restart` and `crash` put the design in `std.process.runs` so that starts and cuts are asked there. Designs whose place is kept in another step get a clean-only lifespan (`cuts = none`) so writing what outlives memory is valid without adding cuts to every row.

## Parts that do not go together

`cannot.toml` lists parts that no design has together where no hole shows it. Each entry leaves cells out of the table, so each gives the guide's words for it.

## Pairs

Some of what a design says is of no one step and no one place, such as a budget, a visibility or an attribute. Each such part of the language has a file in `pairs/`, with two designs that differ in one thing. In the right one all that it states is true. In the wrong one something is false, and the checker has to find it.

```toml
of = "unit: [\"=\" QUANTITY]"
says = "The rule compares two units, and one of them is another size than the rule needs."
guide = "6, Units"

[both]
"b.fair" = """
# fair
unit penny
rule r must then 2pound = 200penny
"""

[right]
"a.fair" = """
# fair
unit pound = 100penny
"""

[wrong]
"a.fair" = """
# fair
unit pound = 90penny
"""
```

- `of` is the part of the grammar or the attribute, and for an attribute the field too: `cost.budget within`.
- `says` says what is false in the wrong design, and `guide` where the guide says so.
- `both`, `right` and `wrong` give files by their paths. `both` may be left out.
- The right design has no error. The wrong one has a finding that the right one has not. That is an error or a warning where something is false, and a note where the guide calls it an open question.
- The two differ in that one part alone, and nothing else in the designs rests on it.

`nothing.toml` lists each part with which a design says nothing that can be false, with the guide's words for it.

Each part of the grammar stands in a design of the table. The test compares the designs with the grammar that the parser reads by, so a new form of the language fails it until a pair or a cell has the form. `grammar.toml` lists the parts that no design has, and why.

## Is a part right?

1. Its formula comes from the guide, at the place `guide` names. Write it before you run the checker.
2. Each of its designs is one the checker can ask. "No design to ask" is a fault of the part, or a gap of the language, and "something else breaks" is most often a second fault in the design.
3. Read one of its designs whole, and say of it in words whether the statement is true. Z3 has to say the same.
4. Where the checker then differs, look at the design by the guide. Where the guide is on your side, leave the part as it is. That cell is what the table is for.
5. Where the guide does not say, give the part `unclear`. Do not choose.
