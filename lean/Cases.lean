import FairCore.Model
import FairCore.Decode
/-! Reads each file `fair questions --known` wrote, and runs each call in it:
one the language's own evaluator ran, with what that gave. -/
open FairCore
open Lean (Json)

def shown (v : Value) : String := (toString (repr v)).take 400 |>.toString

mutual
/-- The functions a term calls. -/
partial def called : Term → List String
  | .lit _ | .var _ => []
  | .op _ args | .make _ _ args => args.flatMap called
  | .part _ _ _ _ t | .is _ _ t => called t
  | .choose cases => cases.flatMap (fun | .mk w t => called w ++ called t)
  | .call f _ args => f :: args.flatMap called
  | .loop _ _ over w t _ => calledOver over ++ (w ++ t).flatMap called
  | .let_ _ v t => called v ++ called t
partial def calledOver : Over → List String
  | .members t => called t
  | .values _ _ t => called t
  | .range a b => called a ++ called b
end

/-- The functions no body gives, and those that call one. -/
def leftOpen (functions : List Fn) : List String := Id.run do
  let each := functions.map (fun f => (f.name, f.body.isNone, f.body.elim [] called))
  let mut out := each.filterMap (fun (n, c, _) => if c then some n else none)
  for _ in each do
    let more := each.filterMap (fun (n, _, cs) =>
      if !out.contains n && cs.any out.contains then some n else none)
    if more.isEmpty then break
    out := out ++ more
  return out

/-- Each claim a claim joins. -/
partial def joins : Term → List Term
  | .op .and [a, b] => joins a ++ joins b
  | t => [t]

def main (args : List String) : IO UInt32 := do
  let mut wrong := 0
  let mut ran := 0
  let mut rests := 0
  for path in args do
    let text ← IO.FS.readFile path
    match Json.parse text >>= designOf with
    | .error why => IO.println s!"{path}: {why}"; wrong := wrong + 1
    | .ok D =>
      let shared := leftOpen D.functions
      let S := runSem D (run D 60)
      for goal in D.goals do
        if goal.form ≠ "calls" then continue
        for q in goal.questions do
          let openFns := if q.functions.isEmpty then shared else leftOpen (D.functions ++ q.functions)
          -- A function that reads the state gives what that holds.
          unless q.values.isEmpty do
            rests := rests + (joins q.claim).length
            continue
          for claim in joins q.claim do
            let (got, want) := match claim with
              | .op _ [a, b] => (den S [] a [], den S [] b [])
              | t => (den S [] t [], tt)
            if got = .bad ∧ (called claim).any openFns.contains then
              rests := rests + 1
              continue
            ran := ran + 1
            if got ≠ want then
              wrong := wrong + 1
              let args := match claim with
                | .op _ [.call _ _ args, _] => args.map (fun a => shown (den S [] a []))
                | _ => []
              IO.println s!"{path}: {goal.about} of {args}\n  evaluator: {shown want}\n  here:      {shown got}"
  IO.println s!"{args.length} read, {ran} calls, {wrong} wrong, {rests} rest on the state or on a function with no body"
  return if wrong = 0 then 0 else 1
