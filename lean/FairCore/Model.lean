import FairCore.Eval
/-!
What a question states, and what a yes to it says. Functions are the design's
where each with a body gives what its body says, and each gives a value of its
sort. A question that asks that its claim always holds is so where it does over
every such functions, at every value of the question's, wherever no fact it is
given fails.
-/

namespace FairCore

/-- What functions give: a function's name, the sorts it is called at and its
arguments. -/
abbrev Fns := String → List Ty → List Value → Value

def Design.family (D : Design) (n : String) : Option Family := D.families.find? (·.name = n)

/-- What `parameter 0` and on stand for in a family at the sorts `args`. -/
def famEnv (args : List Ty) : TyEnv :=
  args.zipIdx.map (fun (ty, i) => ("parameter " ++ toString i, ty))

mutual
/-- Whether a value is of the sort `ty`. -/
def ofTy (D : Design) (ty : Ty) (v : Value) : Bool :=
  match ty, v with
  | .truth, .bool _ => true
  | .int, .num q => q.den = 1
  | .ratio, .num _ => true
  | .text, .text _ => true
  | .list t, .list xs => ofTyL D t xs
  | .set t, .set xs => decide (Sorted xs) && ofTyL D t xs
  | .map a b, .map ks vs =>
    decide (Sorted ks) && ks.length = vs.length && ofTyL D a ks && ofTyL D b vs
  | .data n args, .make i a vs => match (D.family n).bind (·.arms[i]?) with
    | some arm => a = arm.name && ofTyZ D (arm.parts.map (fun p => p.2.subst (famEnv args))) vs
    | none => false
  | .opaque n, .atom o _ => n = o
  | _, _ => false
termination_by sizeOf v
def ofTyL (D : Design) (ty : Ty) (vs : List Value) : Bool :=
  match vs with
  | [] => true
  | v :: vs => ofTy D ty v && ofTyL D ty vs
termination_by sizeOf vs
/-- Whether each of `vs` is of the sort at its place. -/
def ofTyZ (D : Design) (tys : List Ty) (vs : List Value) : Bool :=
  match tys, vs with
  | [], [] => true
  | t :: ts, v :: vs => ofTy D t v && ofTyZ D ts vs
  | _, _ => false
termination_by sizeOf vs
end

/-- Whether `args` are of the sorts of `ns`, at the sorts `θ`. -/
def Typed (D : Design) (θ : TyEnv) (ns : List Named) (args : List Value) : Prop :=
  ofTyZ D (ns.map (fun n => n.2.subst θ)) args = true

def envOf (ns : List Named) (args : List Value) : Env := (ns.map (·.1)).zip args

open Classical in
/-- What terms are read over, given what the functions give. -/
noncomputable def semOf (D : Design) (F : Fns) : Sem where
  fn := F
  all ty f :=
    if ∃ v, ofTy D ty v ∧ f v = ff then ff
    else if ∀ v, ofTy D ty v → f v = tt then tt else .bad

/-- That `F` gives what `f` says it does. A body with no value says nothing. -/
def Gives (D : Design) (F : Fns) (f : Fn) : Prop :=
  ∀ tys args, tys.length = f.sorts.length → Typed D (f.sorts.zip tys) f.takes args →
    ofTy D (f.gives.subst (f.sorts.zip tys)) (F f.name tys args) = true ∧
    (∀ t, f.body = some t →
      den (semOf D F) (f.sorts.zip tys) t (envOf f.takes args) ≠ .bad →
      F f.name tys args = den (semOf D F) (f.sorts.zip tys) t (envOf f.takes args)) ∧
    (f.body = none → computed f.name args ≠ .bad → F f.name tys args = computed f.name args)

/-- That the fact `f` does not fail at any sorts. One with no value says
nothing. -/
def Fact.ok (D : Design) (F : Fns) (ρ : Env) (f : Fact) : Prop :=
  ∀ tys, tys.length = f.sorts.length → den (semOf D F) (f.sorts.zip tys) f.holds ρ ≠ ff

/-- What a question is given: its own facts, of its values, and those it shares
with others, which read none. A law it is given is shown on its own. -/
def Question.rests (D : Design) (q : Question) : List Fact :=
  q.given ++ D.facts.filterMap (fun f => if f.1 ∈ q.shares then some f.2 else none)

/-- That the claim of `q` holds always: over any functions that are the
design's and the question's, at any values of its sorts, where no fact it rests
on fails. -/
def Question.Always (D : Design) (q : Question) : Prop :=
  ∀ F : Fns, (∀ f ∈ D.functions ++ q.functions, Gives D F f) →
    ∀ args, Typed D [] q.values args →
      (∀ f ∈ q.rests D, f.ok D F (envOf q.values args)) →
        den (semOf D F) [] q.claim (envOf q.values args) = tt

/-- That some functions and values make each of `facts` hold, and `claim` with
them. -/
def Question.Can (D : Design) (q : Question) (facts : List Fact) (claim : Term) : Prop :=
  ∃ F : Fns, (∀ f ∈ D.functions ++ q.functions, Gives D F f) ∧
    ∃ args, Typed D [] q.values args ∧
      (∀ f ∈ facts, ∀ tys, tys.length = f.sorts.length →
        den (semOf D F) (f.sorts.zip tys) f.holds (envOf q.values args) = tt) ∧
      den (semOf D F) [] claim (envOf q.values args) = tt

/-- That the answer to `q` is yes. -/
def Question.Yes (D : Design) (q : Question) : Prop :=
  match q.asks with
  | .always => q.Always D
  | .sometimes => q.Can D (q.rests D) q.claim
  -- What the design states of functions with no body follows from their
  -- contracts, or at least can hold with them.
  | .stated => q.Always D ∨ q.Can D (q.rests D) q.claim
  -- A value the step leaves keeps what its type asks wherever each does.
  | .kept => q.Always D
  -- The step can be taken, or cannot whatever its calls give.
  | .takes => q.Can D (q.rests D) (.lit tt) ∨ ¬ q.Can D ((q.rests D).filter (!·.ofCall)) (.lit tt)
  | .condition => False

/-- That the design asks something, and the answer to each question it asks is
yes. A goal with no question says nothing a proof can show. -/
def Design.Yes (D : Design) : Prop :=
  D.goals ≠ [] ∧ ∀ g ∈ D.goals, g.questions ≠ [] ∧ ∀ q ∈ g.questions, q.Yes D

/-! ### The functions that run -/

/-- The values of a sort, where its arms and their parts are few. -/
def listed (D : Design) : Nat → Ty → Option (List Value)
  | 0, _ => none
  | _ + 1, .truth => some [ff, tt]
  | fuel + 1, .data n args => do
    let family ← D.family n
    let each ← family.arms.zipIdx.mapM (fun (arm, i) => do
      let parts ← arm.parts.foldr (fun part rest => do
        let vs ← listed D fuel (part.2.subst (famEnv args))
        let rest ← rest
        if vs.length * rest.length > 4096 then none
        else some (vs.flatMap (fun v => rest.map (v :: ·)))) (some [[]])
      return parts.map (.make i arm.name))
    return each.flatten
  | _, _ => none

/-- A quantifier over a sort is run over its values, where they are few. -/
def runSem (D : Design) (F : Fns) : Sem where
  fn := F
  all ty f := (listed D 4 ty).elim .bad (fun vs => allV (vs.map f))

/-- What a call gives, run at most `fuel` calls deep. -/
def run (D : Design) : Nat → Fns
  | 0, _, _, _ => .bad
  | fuel + 1, f, tys, args => match D.functions.find? (·.name = f) with
    | some d => d.body.elim (computed f args) (fun t =>
        den (runSem D (run D fuel)) (d.sorts.zip tys) t (envOf d.takes args))
    | none => .bad

end FairCore
