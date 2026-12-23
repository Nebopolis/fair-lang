# The questions of a design in Lean

`fair questions` writes every question the checks ask of a design as JSON. This library gives that JSON its meaning in Lean 4, so a question can be proved for good.

| File | What it holds |
|---|---|
| `FairCore/Value.lean`, `Syntax.lean` | Values, sorts, terms and questions |
| `FairCore/Prim.lean`, `Eval.lean` | What each operation and each form of a term means |
| `FairCore/Model.lean` | What a question states, and `Design.Yes`, that every answer is yes |
| `FairCore/Decode.lean`, `Load.lean` | The JSON reader, and the command `load_questions` |
| `FairCore/Proof.lean`, `Path.lean` | Lemmas every proof uses, and the tactic `fair` |
| `FairCore/Std.lean` | A proof of each law of std in `std.json` |
| `Cases.lean` | `faircases`, which runs known calls and compares them with the evaluator's values |

`lake build` checks it all. It needs no package but Lean, whose version `lean-toolchain` names.

## What is trusted

- The meaning in `Prim.lean`, `Eval.lean` and `Model.lean`. `faircases` holds it to what the evaluator gives of thousands of calls.
- The JSON reader, which is the same for `faircases` and for a proof.
- Lean's kernel, with the axioms `propext`, `Classical.choice` and `Quot.sound`.
- `std.assumed`: what std states of functions with no body.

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
