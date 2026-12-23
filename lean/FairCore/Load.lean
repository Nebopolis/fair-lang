import Lean
import FairCore.Model
import FairCore.Decode
/-!
Makes the questions `fair questions` wrote constants of Lean. The reader is the
one the known calls run through, so what is proved is of what was compared.
-/

namespace FairCore
open Lean Elab Command Meta

instance : ToExpr Rat where
  toTypeExpr := mkConst ``Rat
  toExpr q := mkApp2 (mkConst ``mkRat) (toExpr q.num) (toExpr q.den)

deriving instance ToExpr for Value
deriving instance ToExpr for Ty
deriving instance ToExpr for Prim
deriving instance ToExpr for Agg

mutual
partial def termE : Term → Expr
  | .lit v => mkApp (mkConst ``Term.lit) (toExpr v)
  | .var x => mkApp (mkConst ``Term.var) (toExpr x)
  | .op p args => mkApp2 (mkConst ``Term.op) (toExpr p) (termsE args)
  | .make i a args => mkApp3 (mkConst ``Term.make) (toExpr i) (toExpr a) (termsE args)
  | .part i a n name t =>
    mkApp5 (mkConst ``Term.part) (toExpr i) (toExpr a) (toExpr n) (toExpr name) (termE t)
  | .is i a t => mkApp3 (mkConst ``Term.is) (toExpr i) (toExpr a) (termE t)
  | .choose cases => mkApp (mkConst ``Term.choose) (listE ``Case (cases.map caseE))
  | .call f tys args => mkApp3 (mkConst ``Term.call) (toExpr f) (toExpr tys) (termsE args)
  | .loop what xs over when_ then_ down => mkAppN (mkConst ``Term.loop)
      #[toExpr what, toExpr xs, overE over, termsE when_, termsE then_, toExpr down]
  | .let_ x v t => mkApp3 (mkConst ``Term.let_) (toExpr x) (termE v) (termE t)
partial def caseE : Case → Expr
  | .mk when_ then_ => mkApp2 (mkConst ``Case.mk) (termE when_) (termE then_)
partial def overE : Over → Expr
  | .members t => mkApp (mkConst ``Over.members) (termE t)
  | .values x ty holds => mkApp3 (mkConst ``Over.values) (toExpr x) (toExpr ty) (termE holds)
  | .range lo hi => mkApp2 (mkConst ``Over.range) (termE lo) (termE hi)
partial def termsE (ts : List Term) : Expr := listE ``Term (ts.map termE)
partial def listE (ty : Name) (es : List Expr) : Expr :=
  es.foldr (fun e rest => mkApp3 (mkConst ``List.cons [.zero]) (mkConst ty) e rest)
    (mkApp (mkConst ``List.nil [.zero]) (mkConst ty))
end

instance : ToExpr Term := ⟨termE, mkConst ``Term⟩
deriving instance ToExpr for Arm
deriving instance ToExpr for Family
deriving instance ToExpr for Fn
deriving instance ToExpr for Footing
deriving instance ToExpr for Fact
deriving instance ToExpr for Asks
deriving instance ToExpr for Question
deriving instance ToExpr for Goal

private def define (name : Name) (ty val : Expr) (opens : Bool) : CommandElabM Unit := liftCoreM do
  addDecl <| .defnDecl
    { name, levelParams := [], type := ty, value := val, safety := .safe
      hints := if opens then .abbrev else .regular 1 }
  if opens then setReducibleAttribute name
  enableRealizationsForConst name

/-- The answer of a design of one goal is yes where each of its questions' is. -/
theorem Design.yes_of {D : Design} {goal : Goal} {questions : List Question} (one : D.goals = [goal])
    (its : goal.questions = questions) (some : questions ≠ []) (yes : ∀ q ∈ questions, q.Yes D) :
    D.Yes := by
  subst its
  exact ⟨by simp [one], fun g h => by
    obtain rfl := List.mem_singleton.1 (one ▸ h)
    exact ⟨some, yes⟩⟩

private def listOf (ty : Expr) (each : List Expr) : Expr :=
  each.foldr (fun e rest => mkApp3 (mkConst ``List.cons [.zero]) ty e rest)
    (mkApp (mkConst ``List.nil [.zero]) ty)

/-- States `name` as `type`, which `proof` shows. -/
private def state (name : Name) (type proof : Expr) : MetaM Unit :=
  addDecl <| .thmDecl { name, levelParams := [], type, value := proof }

/-- That `one`, at place `nth` of the list `all`, is one of it. -/
private def isOne (ty all one : Expr) (nth : Nat) : MetaM Expr := do
  let found ← mkEqRefl (mkApp2 (mkConst ``Option.some [.zero]) ty one)
  mkAppOptM ``List.mem_of_getElem? #[ty, all, toExpr nth, one, found]

/-- Defines each of `each` by its name under `ns`, the list of them as `all`,
and that each is one of them under `at_`. Gives the list. -/
private def table [ToExpr α] (ns at_ all : Name) (each : List (String × α)) : CommandElabM Expr := do
  let ty := toTypeExpr α
  for (name, one) in each do
    define (ns ++ .mkSimple name) ty (toExpr one) true
  let names := each.map (fun one => mkConst (ns ++ .mkSimple one.1))
  define all (mkApp (mkConst ``List [.zero]) ty) (listOf ty names) false
  for ((name, _), nth) in each.zipIdx do
    let one := mkConst (ns ++ .mkSimple name)
    liftTermElabM do
      state (at_ ++ .mkSimple name) (← mkAppM ``Membership.mem #[mkConst all, one])
        (← isOne ty (mkConst all) one nth)
  return mkConst all

/-- `load_questions ns "questions.json"` defines what the file, whose path is
from the folder `lake` runs in, holds under `ns`:

* `ns.family.«n»`, `ns.fn.«n»` and `ns.fact.«from»`, each family, function and
  shared fact by its name, and `ns.design`, the whole;
* `ns.family_at.«n»`, that the design finds the family by its name, and
  `ns.fn_mem.«n»`, that the function is one of `ns.functions`, the design's;
* `ns.ask.«goal»`, the first question of each goal by what the goal is about;
* where the file holds one goal, `ns.question1` and on, its questions,
  `ns.given1.«from»` and on, that each is given the fact, and `ns.yes`, that the
  design's answer is yes where each of theirs is. -/
elab "load_questions " ns:ident path:str : command => do
  let text ← IO.FS.readFile path.getString
  let D ← match Json.parse text >>= designOf with
    | .ok D => pure D
    | .error why => throwError "{path.getString}: {why}"
  let ns := (← getCurrNamespace) ++ ns.getId
  let families ← table (ns ++ `family) (ns ++ `family_mem) (ns ++ `families)
    (D.families.map (fun f => (f.name, f)))
  let functions ← table (ns ++ `fn) (ns ++ `fn_mem) (ns ++ `functions)
    (D.functions.map (fun f => (f.name, f)))
  -- A fact goes by what it is from, where no other is from that.
  let called (f : String × Fact) : String :=
    if (D.facts.filter (·.2.from_ = f.2.from_)).length = 1 then f.2.from_ else f.1
  let _ ← table (ns ++ `fact) (ns ++ `fact_mem) (ns ++ `factList)
    (D.facts.map (fun f => (called f, f.2)))
  let (question, fact) := (toTypeExpr Question, toTypeExpr Fact)
  let pair := mkApp2 (mkConst ``Prod [.zero, .zero]) (mkConst ``String) fact
  let facts := D.facts.map (fun f => mkApp4 (mkConst ``Prod.mk [.zero, .zero]) (mkConst ``String)
    fact (toExpr f.1) (mkConst (ns ++ `fact ++ .mkSimple (called f))))
  define (ns ++ `facts) (mkApp (mkConst ``List [.zero]) pair) (listOf pair facts) false
  let mut goals := []
  for goal in D.goals do
    let mut questions := []
    for (one, nth) in goal.questions.zipIdx do
      let name := if D.goals.length = 1 then ns ++ .mkSimple s!"question{nth + 1}"
        else ns ++ `ask ++ .mkSimple (if nth = 0 then goal.about else s!"{goal.about} {nth}")
      if (← getEnv).contains name then
        questions := questions ++ [toExpr one]
      else
        define name question (toExpr one) true
        questions := questions ++ [mkConst name]
      if D.goals.length = 1 ∧ nth = 0 then
        define (ns ++ `ask ++ .mkSimple goal.about) question (mkConst name) true
    goals := goals ++ [mkAppN (mkConst ``Goal.mk) #[toExpr goal.about, toExpr goal.place,
      toExpr goal.form, toExpr goal.step, listOf question questions]]
  let design := mkConst (ns ++ `design)
  define (ns ++ `design) (mkConst ``Design) (mkApp4 (mkConst ``Design.mk) families functions
    (mkConst (ns ++ `facts)) (listOf (toTypeExpr Goal) goals)) false
  for family in D.families do
    let one := mkConst (ns ++ `family ++ .mkSimple family.name)
    liftTermElabM do
      let one ← mkAppM ``Option.some #[one]
      let found := mkApp2 (mkConst ``Design.family) design (toExpr family.name)
      state (ns ++ `family_at ++ .mkSimple family.name) (← mkEq found one) (← mkEqRefl one)
  let [goal] := D.goals | return
  for (one, nth) in goal.questions.zipIdx do
    let rests := mkApp2 (mkConst ``Question.rests) design (mkConst (ns ++ .mkSimple s!"question{nth + 1}"))
    let own := one.given.map (fun f => (f.from_, toExpr f))
    let shared := (D.facts.filter (·.1 ∈ one.shares)).map (fun f =>
      (called f, mkConst (ns ++ `fact ++ .mkSimple (called f))))
    for ((from_, given), at_) in (own ++ shared).zipIdx do
      let under := ns ++ .mkSimple s!"given{nth + 1}"
      let name := under ++ .mkSimple from_
      let name := if (← getEnv).contains name then under ++ .mkSimple s!"{from_} {at_}" else name
      liftTermElabM do
        state name (← mkAppM ``Membership.mem #[rests, given]) (← isOne fact rests given at_)
  if goal.questions.isEmpty then return
  let yes := mkIdent (ns ++ `yes)
  let each ← (List.range goal.questions.length).mapM (fun nth => do
    let name := mkIdent (ns ++ .mkSimple s!"question{nth + 1}")
    return (mkIdent (.mkSimple s!"h{nth + 1}"), ← `(Question.Yes $(mkIdent (ns ++ `design)) $name)))
  let (names, types) := (each.map (·.1) |>.toArray, each.map (·.2) |>.toArray)
  let none ← `(fun _ h => absurd h List.not_mem_nil)
  let all ← each.foldrM (fun h rest => `(List.forall_mem_cons.2 ⟨$(h.1), $rest⟩)) none
  elabCommand <| ← `(theorem $yes $[($names : $types)]* : Design.Yes $(mkIdent (ns ++ `design)) :=
    Design.yes_of rfl rfl (List.cons_ne_nil _ _) $all)

end FairCore
