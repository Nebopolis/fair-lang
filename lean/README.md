# The questions of a design in Lean

`fair questions` writes every question the checks ask of a design as JSON. This library gives that JSON its meaning in Lean 4, so a question can be proved for good.

| File | What it holds |
|---|---|
| `FairCore/Value.lean`, `Syntax.lean` | Values, sorts, terms and questions |
| `FairCore/Prim.lean`, `Eval.lean` | What each operation and each form of a term means |
| `FairCore/Model.lean` | What a question states, and `Design.Yes`, that every answer is yes |
| `FairCore/Decode.lean`, `Load.lean` | The JSON reader, and the command `load_questions` |
| `FairCore/Proof.lean`, `Path.lean` | Lemmas every proof uses, and the tactic `fair` |
| `FairCore/Texts.lean` | Lemmas about texts |
| `FairCore/Answers.lean` | Lemmas about lists, graphs and ratios, and values that functions of std with no body can give |
| `FairCore/Promises.lean` | A proof of what std states of functions with no body, and that some functions give all those answers at once |
| `FairCore/Rules.lean` | A proof of rules under functions |
| `FairCore/Std.lean` | A proof of the laws of std, and that all `std.json` holds is proved, but for what `assumed` lists |
| `Cases.lean` | `faircases`, which runs known calls and compares them with the evaluator's values |

`lake build` checks it all. It needs no package but Lean, whose version `lean-toolchain` names.

## What is trusted

- The meaning in `Prim.lean`, `Eval.lean` and `Model.lean`. `faircases` holds it to what the evaluator gives of thousands of calls.
- The JSON reader, which is the same for `faircases` and for a proof.
- Lean's kernel, with the axioms `propext`, `Classical.choice` and `Quot.sound`.
- `std.assumed`: laws that nothing here proves, and what those read.

## Proving a question

```lean
import FairCore
open FairCore
load_questions Q "question.json"

theorem proved : Q.design.Yes := by
  refine Q.yes ?_
  -- `Q.question1.Yes Q.design`
```

`load_questions` defines each function, family, fact and question by its name, with what a proof looks up of it. Its own comment lists them.

A question that asks `always` is `Question.Always`: over any functions `F` that give what the design's bodies say, and any arguments of the question's sorts, the claim is true wherever no given fact is false. A `stated` one, which the design says of functions with no body, is answered by showing the same.

- `Gives.eq` replaces a call by what its body gives.
- `ofTy_data`, `ofTy_map` and the like say what a value of a sort is, and `not_bad` that it is a value.
- `den_every_ty` reads a claim about every value of a sort, and `rows_of`, `all_of` and `any_of` a loop over members.
- `fair [h, ...]` reads a term over its names, all but its loops.
- `std.laws` and each theorem beside it give std's laws.

## Settling what std states

A function of std with no body is settled where some value meets all that std states of it. A rule under a function is settled where it holds at every input. Use Lean where plain `.fair` does not show that.

1. Add the path of the function or the rule to `SHOWN_IN_LEAN` in `crates/language/fair-core/src/record.rs`.
2. Run `fair questions examples/todo/design --laws > lean/std.json`.
3. Prove what the file now holds:
   - Of a function, the fact `promise(PATH)`, at every sort of the function's type parameters, in `Promises.lean`. An operation of `Prim.lean` stands in it for a function that the checker computes. For any other, say in `answer` what it gives, and add the functions that its fact calls to `reads`. Add the proof to `std.laws`.
   - Of a rule, the question `std.ask.«PATH»`, as the check asks it, in `Rules.lean`. Add the proof to `std.yes`.

The tests in `crates/language/fair-check/src/tests/std_text.rs` fail where anything std states is not settled. They take a path as settled in Lean only while `std.json` is what std states today. `cargo nextest` checks that without Lean. The CI job `z3-lean` fails where a proof is missing or wrong.
