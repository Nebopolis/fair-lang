import FairCore.Model
/-!
What a proof about any design uses: what the operations say as propositions,
what a value of each sort is, what each form of a term means, and what a
function with a body gives.
-/

namespace FairCore

variable {D : Design} {F : Fns}

@[simp] theorem semOf_fn : (semOf D F).fn = F := rfl

@[simp] theorem Env.get_cons (x y : String) (v : Value) (ρ : Env) :
    Env.get ((y, v) :: ρ) x = if x = y then v else ρ.get x := by
  simp only [Env.get, List.lookup]
  by_cases h : x = y
  · simp [h]
  · simp [h, beq_eq_false_iff_ne.2 h]

/-! ### Truths -/

@[simp] theorem strict_nil (v : Value) : strict [] v = v := by simp [strict]
theorem strict_of {vs : List Value} (v : Value) (h : Value.bad ∉ vs) : strict vs v = v := by
  simp [strict, h]

@[simp] theorem notV_bool {a : Bool} : notV (.bool a) = .bool (!a) := rfl
@[simp] theorem andV_bool {a b : Bool} : andV (.bool a) (.bool b) = .bool (a && b) := by
  cases a <;> cases b <;> simp [andV]
@[simp] theorem orV_bool {a b : Bool} : orV (.bool a) (.bool b) = .bool (a || b) := by
  cases a <;> cases b <;> simp [orV, notV, andV]
@[simp] theorem impliesV_bool {a b : Bool} : impliesV (.bool a) (.bool b) = .bool (!a || b) := by
  simp [impliesV, notV]
@[simp] theorem impliesV_ff {b : Value} : impliesV ff b = tt := by
  simp [impliesV, orV, notV, andV]

theorem notV_tt {a : Value} : notV a = tt ↔ a = ff := by cases a <;> simp [notV]
theorem notV_ff {a : Value} : notV a = ff ↔ a = tt := by cases a <;> simp [notV]
theorem andV_tt {a b : Value} : andV a b = tt ↔ a = tt ∧ b = tt := by
  unfold andV; split
  · simp_all; grind
  · split <;> simp_all
theorem andV_ff {a b : Value} : andV a b = ff ↔ a = ff ∨ b = ff := by
  unfold andV; split
  · simp_all
  · split <;> simp_all
theorem orV_tt {a b : Value} : orV a b = tt ↔ a = tt ∨ b = tt := by
  simp [orV, notV_tt, notV_ff, andV_ff]
theorem impliesV_tt {a b : Value} : impliesV a b = tt ↔ a = ff ∨ b = tt := by
  simp [impliesV, orV_tt, notV_tt]
theorem impliesV_of {p : Bool} {b : Value} (h : p = true → b = tt) : impliesV (.bool p) b = tt := by
  cases p with
  | false => simp
  | true => simp [h]

theorem eqV_of {a b : Value} (ha : a ≠ .bad) (hb : b ≠ .bad) : eqV a b = .bool (a = b) := by
  simp [eqV, strict, Ne.symm ha, Ne.symm hb]
theorem eqV_tt {a b : Value} : eqV a b = tt ↔ a = b ∧ a ≠ .bad := by
  unfold eqV strict
  by_cases ha : a = .bad
  · simp [ha]
  · by_cases hb : b = .bad
    · subst hb; simp [ha]
    · simp [Ne.symm ha, Ne.symm hb, ha]

/-! ### Numbers -/

@[simp] theorem leV_num {a b : Rat} : leV (.num a) (.num b) = .bool (a ≤ b) := rfl
@[simp] theorem ltV_num {a b : Rat} : ltV (.num a) (.num b) = .bool (a < b) := rfl
@[simp] theorem arithV_num {f : Rat → Rat → Rat} {a b : Rat} :
    arithV f (.num a) (.num b) = .num (f a b) := rfl
@[simp] theorem natV_eq {n : Nat} : natV n = .num (n : Rat) := rfl

/-! ### What holds of many -/

theorem allV_tt {vs : List Value} : allV vs = tt ↔ ∀ v ∈ vs, v = tt := by
  induction vs with
  | nil => simp [allV]
  | cons v vs ih => simp only [allV, List.foldr_cons] at ih ⊢; simp [andV_tt, ih]
theorem allV_ff {vs : List Value} : allV vs = ff ↔ ∃ v ∈ vs, v = ff := by
  induction vs with
  | nil => simp [allV]
  | cons v vs ih =>
    simp only [allV, List.foldr_cons] at ih ⊢
    rw [andV_ff, ih]; simp only [List.mem_cons, exists_eq_or_imp]

/-- What is read of each value of a sort holds where it does of every one. -/
theorem all_tt {ty : Ty} {f : Value → Value} :
    (semOf D F).all ty f = tt ↔ ∀ v, ofTy D ty v = true → f v = tt := by
  simp only [semOf]
  split
  · rename_i h
    obtain ⟨v, hv, hf⟩ := h
    constructor
    · intro h; simp at h
    · intro h; rw [h v hv] at hf; simp at hf
  · split
    · rename_i h; exact ⟨fun _ => h, fun _ => rfl⟩
    · rename_i h; exact ⟨fun e => by simp at e, fun e => absurd e h⟩
theorem all_ff {ty : Ty} {f : Value → Value} :
    (semOf D F).all ty f = ff ↔ ∃ v, ofTy D ty v = true ∧ f v = ff := by
  simp only [semOf]
  split
  · rename_i h; exact ⟨fun _ => h, fun _ => rfl⟩
  · rename_i h; split <;> exact ⟨fun e => by simp at e, fun e => absurd e h⟩

/-! ### What a value of each sort is -/

theorem ofTy_truth {v : Value} : ofTy D .truth v = true ↔ ∃ b, v = .bool b := by
  cases v <;> simp [ofTy]
theorem ofTy_int {v : Value} : ofTy D .int v = true ↔ ∃ n : Int, v = .num n := by
  constructor
  · intro h
    cases v <;> simp [ofTy] at h
    rename_i q
    exact ⟨q.num, by congr 1; apply Rat.ext <;> simp [h]⟩
  · rintro ⟨n, rfl⟩; simp [ofTy]
theorem ofTy_ratio {v : Value} : ofTy D .ratio v = true ↔ ∃ q, v = .num q := by
  cases v <;> simp [ofTy]
theorem ofTy_text {v : Value} : ofTy D .text v = true ↔ ∃ s, v = .text s := by
  cases v <;> simp [ofTy]

theorem ofTyL_iff {t : Ty} {vs : List Value} :
    ofTyL D t vs = true ↔ ∀ v ∈ vs, ofTy D t v = true := by
  induction vs with
  | nil => simp [ofTyL]
  | cons v vs ih => simp [ofTyL, ih]
theorem ofTyZ_nil {vs : List Value} : ofTyZ D [] vs = true ↔ vs = [] := by
  cases vs <;> simp [ofTyZ]
theorem ofTyZ_cons {t : Ty} {ts : List Ty} {vs : List Value} : ofTyZ D (t :: ts) vs = true ↔
    ∃ v ws, vs = v :: ws ∧ ofTy D t v = true ∧ ofTyZ D ts ws = true := by
  cases vs with
  | nil => simp [ofTyZ]
  | cons v ws =>
    simp only [ofTyZ, Bool.and_eq_true, List.cons.injEq]
    exact ⟨fun h => ⟨v, ws, ⟨rfl, rfl⟩, h⟩, fun ⟨_, _, ⟨rfl, rfl⟩, h⟩ => h⟩

theorem ofTy_list {t : Ty} {v : Value} : ofTy D (.list t) v = true ↔
    ∃ xs, v = .list xs ∧ ∀ x ∈ xs, ofTy D t x = true := by
  cases v <;> simp [ofTy, ofTyL_iff]
theorem ofTy_set {t : Ty} {v : Value} : ofTy D (.set t) v = true ↔
    ∃ xs, v = .set xs ∧ Sorted xs ∧ ∀ x ∈ xs, ofTy D t x = true := by
  cases v <;> simp [ofTy, ofTyL_iff]
theorem ofTy_map {a b : Ty} {v : Value} : ofTy D (.map a b) v = true ↔
    ∃ ks vs, v = .map ks vs ∧ Sorted ks ∧ ks.length = vs.length ∧
      (∀ k ∈ ks, ofTy D a k = true) ∧ ∀ w ∈ vs, ofTy D b w = true := by
  cases v <;> simp [ofTy, ofTyL_iff, and_assoc]
theorem ofTy_data {n : String} {args : List Ty} {v : Value} {f : Family} (hf : D.family n = some f) :
    ofTy D (.data n args) v = true ↔ ∃ i arm vs, f.arms[i]? = some arm ∧ v = .make i arm.name vs ∧
      ofTyZ D (arm.parts.map (fun p => p.2.subst (famEnv args))) vs = true := by
  constructor
  · intro h
    cases v <;> simp only [ofTy, hf, Option.bind_some, Bool.false_eq_true] at h
    rename_i i a vs
    split at h
    · rename_i arm e
      simp only [Bool.and_eq_true, decide_eq_true_eq] at h
      exact ⟨i, arm, vs, e, by rw [h.1], h.2⟩
    · simp at h
  · rintro ⟨i, arm, vs, e, rfl, h⟩
    simp only [ofTy, hf, Option.bind_some, e, h]; simp

theorem not_bad {ty : Ty} {v : Value} (h : ofTy D ty v = true) : v ≠ .bad := by
  rintro rfl; cases ty <;> simp [ofTy] at h
theorem not_bads {tys : List Ty} {vs : List Value} (h : ofTyZ D tys vs = true) : Value.bad ∉ vs := by
  induction tys generalizing vs with
  | nil => simp [ofTyZ_nil.1 h]
  | cons t ts ih =>
    obtain ⟨v, ws, rfl, hv, hw⟩ := ofTyZ_cons.1 h
    simp [Ne.symm (not_bad hv), ih hw]

/-! ### Terms, one form at a time -/

section
variable {S : Sem} {θ : TyEnv} {ρ : Env}

theorem den_lit {v} : den S θ (.lit v) ρ = v := by rw [den]
theorem den_var {x} : den S θ (.var x) ρ = ρ.get x := by rw [den]
theorem den_op {p args} : den S θ (.op p args) ρ = prim p (denL S θ args ρ) := by rw [den]
theorem den_make {i a args} : den S θ (.make i a args) ρ
    = strict (denL S θ args ρ) (.make i a (denL S θ args ρ)) := by rw [den]
/-- The part at place `n` of a value of the arm at place `i`. -/
def partV (i n : Nat) : Value → Value
  | .make j _ vs => if i = j then vs[n]?.getD .bad else .bad
  | _ => .bad
/-- Whether a value is of the arm at place `i`. -/
def isV (i : Nat) : Value → Value
  | .make j _ _ => .bool (i = j)
  | _ => .bad
@[simp] theorem partV_make {i n j a vs} :
    partV i n (.make j a vs) = if i = j then vs[n]?.getD .bad else .bad := rfl
@[simp] theorem isV_make {i j a vs} : isV i (.make j a vs) = .bool (i = j) := rfl
theorem den_part {i a n x t} : den S θ (.part i a n x t) ρ = partV i n (den S θ t ρ) := by
  rw [den]; cases den S θ t ρ <;> rfl
theorem den_is {i a t} : den S θ (.is i a t) ρ = isV i (den S θ t ρ) := by
  rw [den]; cases den S θ t ρ <;> rfl
theorem den_choose {cases} : den S θ (.choose cases) ρ = denCases S θ cases ρ := by rw [den]
theorem den_call {f tys args} : den S θ (.call f tys args) ρ
    = strict (denL S θ args ρ) (S.fn f (Ty.substL θ tys) (denL S θ args ρ)) := by rw [den]
theorem den_let {x v t} : den S θ (.let_ x v t) ρ = den S θ t ((x, den S θ v ρ) :: ρ) := by rw [den]
/-- What a case taken where `w` gives of `a`, and else `b`. -/
def ifV (w a b : Value) : Value := match w with
  | .bool true => a
  | .bool false => b
  | _ => .bad
@[simp] theorem ifV_tt {a b} : ifV tt a b = a := rfl
@[simp] theorem ifV_ff {a b} : ifV ff a b = b := rfl
@[simp] theorem ifV_bool {p : Bool} {a b} : ifV (.bool p) a b = if p then a else b := by cases p <;> rfl
theorem denCases_nil : denCases S θ [] ρ = .bad := by rw [denCases]
theorem denCases_cons {w t cases} : denCases S θ (.mk w t :: cases) ρ
    = ifV (den S θ w ρ) (den S θ t ρ) (denCases S θ cases ρ) := by
  rw [denCases]; unfold ifV; rfl

/-- That every value of a sort for which a condition holds has the body hold. -/
theorem den_every_ty {x y : String} {ty : Ty} {c b : Term} :
    den (semOf D F) θ (.loop .every [x] (.values y ty c) [] [b] []) ρ = tt ↔
      ∀ v, ofTy D (ty.subst θ) v = true →
        den (semOf D F) θ c ((y, v) :: ρ) = ff ∨ den (semOf D F) θ b ((x, v) :: ρ) = tt := by
  simp only [den, denL, denOver, allN, Range.all, List.headD, all_tt, impliesV_tt, false_or,
    Value.bool.injEq, Bool.true_eq_false]
end

/-! ### Loops over members -/

/-- A loop that asks whether every member holds, where each says. -/
theorem all_of {vs : List Value} {f : Value → Value} {p : Value → Bool}
    (h : ∀ v ∈ vs, f v = .bool (p v)) : allV (vs.map f) = .bool (vs.all p) := by
  cases e : vs.all p with
  | true =>
    rw [allV_tt]
    intro w hw
    obtain ⟨v, hv, rfl⟩ := List.mem_map.1 hw
    rw [h v hv, List.all_eq_true.1 e v hv]
  | false =>
    rw [allV_ff]
    obtain ⟨v, hv, hp⟩ := List.all_eq_false.1 e
    exact ⟨_, List.mem_map.2 ⟨v, hv, rfl⟩, by rw [h v hv]; simpa using hp⟩

/-- A loop that asks whether some member holds, where each says. -/
theorem any_of {vs : List Value} {f : Value → Value} {p : Value → Bool}
    (h : ∀ v ∈ vs, f v = .bool (p v)) :
    notV (allV (vs.map (fun v => notV (f v)))) = .bool (vs.any p) := by
  rw [all_of (p := fun v => !p v) (fun v hv => by rw [h v hv]; rfl)]
  simp [List.any_eq_not_all_not]

/-- What a loop over one name reads, where each member says whether it is read
and what of it is. -/
theorem rows_of {vs : List Value} {x : String} {ρ : Env} {c : Env → Value} {t : Env → List Value}
    {p : Value → Bool} {g : Value → List Value}
    (hc : ∀ v ∈ vs, c ((x, v) :: ρ) = .bool (p v))
    (ht : ∀ v ∈ vs, p v = true → t ((x, v) :: ρ) = g v ∧ Value.bad ∉ g v) :
    rows c t (tuples vs [x] ρ) = some ((vs.filter p).map g) := by
  simp only [tuples]
  induction vs with
  | nil => simp [rows]
  | cons v vs ih =>
    have ih := ih (fun w hw => hc w (by simp [hw])) (fun w hw => ht w (by simp [hw]))
    simp only [List.flatMap_cons, List.cons_append, List.nil_append, rows]
    rw [hc v (by simp)]
    cases hp : p v with
    | true =>
      have := ht v (by simp) hp
      simp [this.1, this.2, hp, ih]
    | false => simp [hp, ih]

section
variable {S : Sem} {θ : TyEnv} {ρ : Env}

/-- That every member has the body hold. -/
theorem den_every_of {x : String} {t b : Term} {vs : List Value}
    (h : members? (den S θ t ρ) = some vs) :
    den S θ (.loop .every [x] (.members t) [] [b] []) ρ = tt ↔
      ∀ v ∈ vs, den S θ b ((x, v) :: ρ) = tt := by
  simp [den, denL, denOver, allN, h, Range.all, allV_tt, impliesV_tt]

/-- That some member has the body hold. -/
theorem den_some_of {x : String} {t b : Term} {vs : List Value}
    (h : members? (den S θ t ρ) = some vs) :
    den S θ (.loop .some [x] (.members t) [] [b] []) ρ = tt ↔
      ∃ v ∈ vs, den S θ b ((x, v) :: ρ) = tt := by
  simp [den, denL, denOver, allN, h, Range.all, notV_tt, allV_ff, notV_ff, andV_tt]

/-- The list a loop makes of what it reads of each member. -/
theorem den_list_of {x : String} {t b : Term} {down : List Bool} {vs : List Value}
    {g : Value → Value} (h : members? (den S θ t ρ) = some vs)
    (hb : ∀ v ∈ vs, den S θ b ((x, v) :: ρ) = g v ∧ g v ≠ .bad) :
    den S θ (.loop .list [x] (.members t) [] [b] down) ρ = .list (vs.map g) := by
  have r := rows_of (ρ := ρ) (x := x) (c := fun _ => tt) (t := fun ρ => [den S θ b ρ])
    (p := fun _ => true) (g := fun v => [g v]) (vs := vs) (fun _ _ => rfl)
    (fun v hv _ => by simp [hb v hv, Ne.symm (hb v hv).2])
  rw [List.filter_eq_self.2 (by simp)] at r
  simp only [den, denL, denOver, h, Option.elim, List.headD_nil] at r ⊢
  simp [r, aggregate, Function.comp_def]

/-- Whether every member has the body hold, where it is a truth of each. -/
theorem den_every_is {x : String} {t b : Term} {vs : List Value}
    {p : Value → Bool} (h : members? (den S θ t ρ) = some vs)
    (hb : ∀ v ∈ vs, den S θ b ((x, v) :: ρ) = .bool (p v)) :
    den S θ (.loop .every [x] (.members t) [] [b] []) ρ = .bool (vs.all p) := by
  simp only [den, denL, denOver, allN, h, Range.all, Option.elim, List.headD]
  clear h
  induction vs with
  | nil => rfl
  | cons v vs ih =>
    have := ih fun v hv => hb v (by simp [hv])
    simp only [allV, List.map_cons, List.foldr_cons] at this ⊢
    rw [this, hb v (by simp)]
    simp

/-- Whether every two members have the body hold, where it is a truth of each two. -/
theorem den_every_two_is {x y : String} {t b : Term} {vs : List Value}
    {p : Value → Value → Bool} (h : members? (den S θ t ρ) = some vs)
    (hb : ∀ v ∈ vs, ∀ w ∈ vs, den S θ b ((y, w) :: (x, v) :: ρ) = .bool (p v w)) :
    den S θ (.loop .every [x, y] (.members t) [] [b] []) ρ = .bool (vs.all fun v => vs.all (p v)) := by
  have two {f : Value → Value} {p : Value → Bool} : ∀ {vs : List Value}, (∀ v ∈ vs, f v = .bool (p v)) →
      allV (vs.map f) = .bool (vs.all p) := by
    intro vs h
    induction vs with
    | nil => rfl
    | cons v vs ih =>
      have := ih fun v hv => h v (by simp [hv])
      simp only [allV, List.map_cons, List.foldr_cons] at this ⊢
      rw [this, h v (by simp)]; simp
  simp only [den, denL, denOver, allN, h, Range.all, Option.elim, List.headD]
  refine two fun v hv => two fun w hw => ?_
  rw [hb v hv w hw]; simp

/-- The set a loop makes of what it reads of each member. -/
theorem den_set_of {x : String} {t b : Term} {down : List Bool} {vs : List Value}
    {g : Value → Value} (h : members? (den S θ t ρ) = some vs)
    (hb : ∀ v ∈ vs, den S θ b ((x, v) :: ρ) = g v ∧ g v ≠ .bad) :
    den S θ (.loop .set [x] (.members t) [] [b] down) ρ = .set (canon (vs.map g)) := by
  have r := rows_of (ρ := ρ) (x := x) (c := fun _ => tt) (t := fun ρ => [den S θ b ρ])
    (p := fun _ => true) (g := fun v => [g v]) (vs := vs) (fun _ _ => rfl)
    (fun v hv _ => by simp [hb v hv, Ne.symm (hb v hv).2])
  rw [List.filter_eq_self.2 (by simp)] at r
  simp only [den, denL, denOver, h, Option.elim, List.headD_nil] at r ⊢
  simp [r, aggregate, Function.comp_def]
end

/-! ### Collections -/

theorem lookupV_mem {k v : Value} {ks vs : List Value} (h : lookupV k ks vs = some v) :
    k ∈ ks ∧ v ∈ vs := by
  induction ks generalizing vs with
  | nil => simp [lookupV] at h
  | cons x ks ih =>
    cases vs with
    | nil => simp [lookupV] at h
    | cons w vs =>
      simp only [lookupV] at h
      split at h
      · simp_all
      · have := ih h; simp [this]
theorem lookupV_none {k : Value} {ks vs : List Value} (hl : ks.length = vs.length) :
    lookupV k ks vs = none ↔ k ∉ ks := by
  induction ks generalizing vs with
  | nil => simp [lookupV]
  | cons x ks ih =>
    cases vs with
    | nil => simp at hl
    | cons w vs =>
      simp only [lookupV, List.mem_cons, not_or]
      split
      · simp_all
      · rename_i h; simp [h, ih (vs := vs) (by simpa using hl)]
/-- A value a map holds is what it holds at some key. -/
theorem lookupV_of {ks vs : List Value} (hs : Sorted ks) (hl : ks.length = vs.length) {v : Value}
    (h : v ∈ vs) : ∃ k ∈ ks, lookupV k ks vs = some v := by
  induction ks generalizing vs with
  | nil => cases vs <;> simp_all
  | cons x ks ih =>
    cases vs with
    | nil => simp at h
    | cons w vs =>
      have hx := List.pairwise_cons.1 hs
      rcases List.mem_cons.1 h with rfl | h
      · exact ⟨x, by simp, by simp [lookupV]⟩
      · obtain ⟨k, hk, e⟩ := ih hx.2 (by simpa using hl) h
        refine ⟨k, by simp [hk], ?_⟩
        have : k ≠ x := fun e => Value.lt_irrefl x (by simpa [e] using hx.1 k hk)
        simp [lookupV, this, e]
/-- A map pairs a key with the value it finds for it. -/
theorem lookupV_zip {ks vs : List Value} (hs : Sorted ks) (hl : ks.length = vs.length) {k v : Value} :
    (k, v) ∈ ks.zip vs ↔ lookupV k ks vs = some v := by
  induction ks generalizing vs with
  | nil => simp [lookupV]
  | cons x ks ih =>
    cases vs with
    | nil => simp at hl
    | cons w vs =>
      have hx := List.pairwise_cons.1 hs
      simp only [List.zip_cons_cons, List.mem_cons, Prod.mk.injEq, lookupV,
        ih hx.2 (by simpa using hl)]
      split
      · rename_i e; subst e
        have : k ∉ ks := fun m => Value.lt_irrefl k (hx.1 k m)
        simp [(lookupV_none (by simpa using hl)).2 this, eq_comm]
      · rename_i e; simp [e]

theorem length_insertV {v : Value} {xs : List Value} : (insertV v xs).length ≤ xs.length + 1 := by
  induction xs with
  | nil => simp [insertV]
  | cons x xs ih => simp only [insertV]; split <;> simp; omega
theorem length_canon {xs : List Value} : (canon xs).length ≤ xs.length := by
  induction xs with
  | nil => simp [canon]
  | cons x xs ih =>
    simp only [canon, List.foldr_cons, List.length_cons] at ih ⊢
    exact Nat.le_trans length_insertV (Nat.succ_le_succ ih)
/-- A set whose members another list holds is no longer than that. -/
theorem length_le {xs ys : List Value} (hx : Sorted xs) (h : ∀ v ∈ xs, v ∈ ys) :
    xs.length ≤ ys.length := by
  have e : canon (ys.filter (· ∈ xs)) = xs :=
    sorted_ext (sorted_canon _) hx (fun v => by simp; exact fun hv => h v hv)
  calc xs.length = (canon (ys.filter (· ∈ xs))).length := by rw [e]
    _ ≤ (ys.filter (· ∈ xs)).length := length_canon
    _ ≤ ys.length := List.length_filter_le _ _

/-! ### Functions -/

/-- What a function with a body gives of arguments of its sorts, where its
body has a value there. -/
theorem Gives.eq {f : Fn} (h : Gives D F f) {t : Term} (hb : f.body = some t) (tys : List Ty)
    (args : List Value) {v : Value} (ht : tys.length = f.sorts.length)
    (ha : Typed D (f.sorts.zip tys) f.takes args)
    (hv : den (semOf D F) (f.sorts.zip tys) t (envOf f.takes args) = v) (hn : v ≠ .bad) :
    F f.name tys args = v := by
  rw [(h tys args ht ha).2.1 t hb (by rw [hv]; exact hn), hv]
/-- What a computed function with no body gives of arguments of its sorts. -/
theorem Gives.comp {f : Fn} (h : Gives D F f) (hb : f.body = none) (tys : List Ty)
    (args : List Value) (ht : tys.length = f.sorts.length)
    (ha : Typed D (f.sorts.zip tys) f.takes args) (hn : computed f.name args ≠ .bad) :
    F f.name tys args = computed f.name args := (h tys args ht ha).2.2 hb hn
/-- What a function gives is of its sort. -/
theorem Gives.ty {f : Fn} (h : Gives D F f) (tys : List Ty) (args : List Value)
    (ht : tys.length = f.sorts.length) (ha : Typed D (f.sorts.zip tys) f.takes args) :
    ofTy D (f.gives.subst (f.sorts.zip tys)) (F f.name tys args) = true := (h tys args ht ha).1

/-- A function no body gives need only give a value of its sort. -/
theorem Gives.of_open {f : Fn} (hb : f.body = none)
    (nc : ∀ args, computed f.name args = .bad)
    (ty : ∀ tys args, tys.length = f.sorts.length → Typed D (f.sorts.zip tys) f.takes args →
      ofTy D (f.gives.subst (f.sorts.zip tys)) (F f.name tys args) = true) : Gives D F f :=
  fun tys args ht ha => ⟨ty tys args ht ha, fun t e => by simp [hb] at e,
    fun _ h => absurd (nc args) h⟩

/-- A computed function with no body gives what `computed` says. -/
theorem Gives.of_computed {f : Fn} (hb : f.body = none)
    (eq : ∀ tys args, tys.length = f.sorts.length → Typed D (f.sorts.zip tys) f.takes args →
      F f.name tys args = computed f.name args)
    (ty : ∀ tys args, tys.length = f.sorts.length → Typed D (f.sorts.zip tys) f.takes args →
      ofTy D (f.gives.subst (f.sorts.zip tys)) (F f.name tys args) = true) : Gives D F f :=
  fun tys args ht ha => ⟨ty tys args ht ha, fun t e => by simp [hb] at e,
    fun _ _ => eq tys args ht ha⟩

/-- One with a body gives what that says. -/
theorem Gives.of_body {f : Fn} {t : Term} (hb : f.body = some t)
    (H : ∀ tys args, tys.length = f.sorts.length → Typed D (f.sorts.zip tys) f.takes args →
      ofTy D (f.gives.subst (f.sorts.zip tys)) (F f.name tys args) = true ∧
      den (semOf D F) (f.sorts.zip tys) t (envOf f.takes args) = F f.name tys args) : Gives D F f :=
  fun tys args ht ha => ⟨(H tys args ht ha).1, fun u e _ => by
    rw [hb] at e; cases e; exact (H tys args ht ha).2.symm, fun h _ => by simp [hb] at h⟩

/-- That a fact holds at every sorts, which is more than that it does not
fail. -/
def Fact.Holds (D : Design) (F : Fns) (ρ : Env) (f : Fact) : Prop :=
  ∀ tys, tys.length = f.sorts.length → den (semOf D F) (f.sorts.zip tys) f.holds ρ = tt
theorem Fact.Holds.ok {ρ : Env} {f : Fact} (h : f.Holds D F ρ) : f.ok D F ρ := by
  intro tys ht; rw [h tys ht]; simp

theorem mkRat_one : mkRat 1 1 = 1 := rfl

open Lean.Parser.Tactic in
/-- Reads a term over its names, but for its loops. -/
macro "fair" "[" ls:(simpStar <|> simpErase <|> simpLemma),* "]" : tactic => do
  let ls : Lean.Syntax.TSepArray [``simpStar, ``simpErase, ``simpLemma] "," := ⟨ls.elemsAndSeps⟩
  `(tactic| simp [den_lit, den_var, den_op, den_make, den_part, den_is, den_choose, den_call, den_let,
      denCases_nil, denCases_cons, denL, envOf, prim, eqV, strict, Ty.subst, Ty.substL,
      List.lookup_cons, $ls,*])

end FairCore
