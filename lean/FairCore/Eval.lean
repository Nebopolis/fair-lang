import FairCore.Prim
/-!
What a term means: one definition, over what the functions it calls give and
what holds of every value of a sort. A proof reads it over any functions that
keep the design, and a test over the ones that run.
-/

namespace FairCore

abbrev Env := List (String × Value)
abbrev TyEnv := List (String × Ty)

def Env.get (ρ : Env) (x : String) : Value := (List.lookup x ρ).getD .bad

mutual
/-- `t` with the sort `θ` gives in place of each sort it names. -/
def Ty.subst (θ : TyEnv) : Ty → Ty
  | .opaque n => (List.lookup n θ).getD (.opaque n)
  | .list t => .list (t.subst θ)
  | .set t => .set (t.subst θ)
  | .map a b => .map (a.subst θ) (b.subst θ)
  | .data n ts => .data n (Ty.substL θ ts)
  | t => t
def Ty.substL (θ : TyEnv) : List Ty → List Ty
  | [] => []
  | t :: ts => t.subst θ :: Ty.substL θ ts
end

/-- What a term is read over. -/
structure Sem where
  /-- What a call of a function gives, at the sorts it is called at. -/
  fn : String → List Ty → List Value → Value
  /-- That what is read of each value of a sort holds. -/
  all : Ty → (Value → Value) → Value

/-- That each of `vs` holds: no where one does not, whatever the others. -/
def allV (vs : List Value) : Value := vs.foldr andV tt

/-- What a loop ranges over, read. -/
inductive Range where
  | over (vs : List Value)
  /-- The values of a sort for which a condition holds. -/
  | ofTy (ty : Ty) (holds : Value → Value)
  | bad

def Range.all (S : Sem) (r : Range) (f : Value → Value) : Value :=
  match r with
  | .over vs => allV (vs.map f)
  | .ofTy ty holds => S.all ty (fun v => impliesV (holds v) (f v))
  | .bad => .bad

/-- That `f` holds with each of `xs` bound to each member of `r`. -/
def allN (S : Sem) (r : Range) : List String → Env → (Env → Value) → Value
  | [], ρ, f => f ρ
  | x :: xs, ρ, f => r.all S (fun v => allN S r xs ((x, v) :: ρ) f)

/-- Each way to bind `xs` to members of `vs`, the first name slowest. -/
def tuples (vs : List Value) : List String → Env → List Env
  | [], ρ => [ρ]
  | x :: xs, ρ => vs.flatMap (fun v => tuples vs xs ((x, v) :: ρ))

/-- What `then_` reads of each binding `when_` holds of; none where one has no
value. -/
def rows (when_ : Env → Value) (then_ : Env → List Value) : List Env → Option (List (List Value))
  | [] => some []
  | ρ :: ρs => match when_ ρ with
    | .bool true => if .bad ∈ then_ ρ then none else (rows when_ then_ ρs).map (then_ ρ :: ·)
    | .bool false => rows when_ then_ ρs
    | _ => none

/-- Whether the keys `a` come before `b`, each key by its own order. -/
def keysLt : List Bool → List Value → List Value → Bool
  | d :: ds, a :: as, b :: bs => match (if d then b.cmp a else a.cmp b) with
    | .lt => true
    | .eq => keysLt ds as bs
    | .gt => false
  | _, _, _ => false

/-- The first value of the rows no other row comes before by the rest of it:
none where there is no row, or where two such rows have two values, as then no
rule says which it is. -/
def firstBy (lt : List Value → List Value → Bool) (rows : List (List Value)) : Value :=
  let least := rows.filter (fun r => rows.all (fun s => !lt s.tail r.tail))
  match least.map (·.headD .bad) with
  | [] => .bad
  | v :: vs => if vs.all (· = v) then v else .bad

/-- What a loop that is no truth makes of what it read. -/
def aggregate (what : Agg) (down : List Bool) (rows : List (List Value)) : Value :=
  let ones := rows.map (fun r => r.headD .bad)
  match what with
  | .count => if ones.all (fun v => v = tt ∨ v = ff) then natV (ones.filter (· = tt)).length else .bad
  | .sum => ones.foldl (arithV (· + ·)) (.num 0)
  | .list => .list ones
  | .set => .set (canon ones)
  | .least => firstBy (keysLt [false]) (ones.map (fun v => [v, v]))
  | .greatest => firstBy (keysLt [true]) (ones.map (fun v => [v, v]))
  | .first => firstBy (keysLt down) rows
  | .last => firstBy (fun a b => keysLt down b a) rows
  | _ => .bad

mutual
/-- What a term means with the sorts `θ` and the names `ρ`. -/
def den (S : Sem) (θ : TyEnv) : Term → Env → Value
  | .lit v, _ => v
  | .var x, ρ => ρ.get x
  | .op p args, ρ => prim p (denL S θ args ρ)
  | .make i a args, ρ => let vs := denL S θ args ρ; strict vs (.make i a vs)
  | .part i _ n _ t, ρ => match den S θ t ρ with
    | .make j _ vs => if i = j then vs[n]?.getD .bad else .bad
    | _ => .bad
  | .is i _ t, ρ => match den S θ t ρ with
    | .make j _ _ => .bool (i = j)
    | _ => .bad
  | .choose cases, ρ => denCases S θ cases ρ
  | .call f tys args, ρ => let vs := denL S θ args ρ; strict vs (S.fn f (Ty.substL θ tys) vs)
  | .loop what xs over when_ then_ down, ρ =>
    let cond := fun ρ => (denL S θ when_ ρ).headD tt
    let body := fun ρ => denL S θ then_ ρ
    match what with
    | .every => allN S (denOver S θ over ρ) xs ρ (fun ρ => impliesV (cond ρ) ((body ρ).headD .bad))
    | .some => notV (allN S (denOver S θ over ρ) xs ρ
        (fun ρ => notV (andV (cond ρ) ((body ρ).headD .bad))))
    | what => match denOver S θ over ρ with
      | .over vs =>
        -- A member with its keys is the member and then the keys.
        let read := fun ρ => match what with
          | .first | .last => ρ.get (xs.headD "") :: body ρ
          | _ => body ρ
        (rows cond read (tuples vs xs ρ)).elim .bad (aggregate what down)
      | _ => .bad
  | .let_ x v t, ρ => den S θ t ((x, den S θ v ρ) :: ρ)
def denL (S : Sem) (θ : TyEnv) : List Term → Env → List Value
  | [], _ => []
  | t :: ts, ρ => den S θ t ρ :: denL S θ ts ρ
/-- The value of the first case that is taken. -/
def denCases (S : Sem) (θ : TyEnv) : List Case → Env → Value
  | [], _ => .bad
  | .mk when_ then_ :: cases, ρ => match den S θ when_ ρ with
    | .bool true => den S θ then_ ρ
    | .bool false => denCases S θ cases ρ
    | _ => .bad
def denOver (S : Sem) (θ : TyEnv) : Over → Env → Range
  | .members t, ρ => (members? (den S θ t ρ)).elim .bad .over
  | .values x ty holds, ρ => .ofTy (ty.subst θ) (fun v => den S θ holds ((x, v) :: ρ))
  | .range lo hi, ρ => match den S θ lo ρ, den S θ hi ρ with
    | .num lo, .num hi => .over (ints lo.ceil hi.floor)
    | _, _ => .bad
end

end FairCore
