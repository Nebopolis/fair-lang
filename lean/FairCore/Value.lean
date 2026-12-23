/-!
The values a question is of, and the one order that makes equal sets and maps
the same value: a set is held as its members in order, each once.
-/

namespace FairCore

/-- A value. `bad` is what a term with no value has. -/
inductive Value where
  | bad
  | bool (v : Bool)
  | num (n : Rat)
  | text (v : String)
  /-- A value of a family of data: its arm, by its place and name, and parts. -/
  | make (nth : Nat) (arm : String) (parts : List Value)
  | list (items : List Value)
  | set (items : List Value)
  | map (keys : List Value) (vals : List Value)
  | atom (of : String) (id : String)
  deriving Repr, Inhabited

/-- One token of a value written out. -/
structure Tok where
  n : Nat
  q : Rat
  s : String
  deriving DecidableEq

def ratCmp (a b : Rat) : Ordering := compareOfLessAndEq a b

def Tok.cmp (a b : Tok) : Ordering :=
  (compare a.n b.n).then ((ratCmp a.q b.q).then (compare a.s b.s))

private def k (n : Nat) : Tok := ⟨n, 0, ""⟩

mutual
/-- A value written out. No value's tokens start another's, so the order of
the tokens is an order of the values. -/
def Value.toks : Value → List Tok
  | .bad => [k 0]
  | .bool v => [k (if v then 2 else 1)]
  | .num q => [⟨3, q, ""⟩]
  | .text s => [⟨4, 0, s⟩]
  | .make i a vs => k 5 :: ⟨i, 0, a⟩ :: toksL vs
  | .list xs => k 6 :: toksL xs
  | .set xs => k 7 :: toksL xs
  | .map ks vs => k 8 :: (toksL ks ++ toksL vs)
  | .atom o i => [⟨9, 0, o⟩, ⟨0, 0, i⟩]
def toksL : List Value → List Tok
  | [] => [k 0]
  | v :: vs => k 1 :: (v.toks ++ toksL vs)
end

mutual
theorem Value.toks_inj (v w : Value) (r s : List Tok) :
    v.toks ++ r = w.toks ++ s → v = w ∧ r = s := by
  intro h
  cases v with
  | bad => cases w <;> simp [Value.toks, k] at h ⊢ <;> first | exact h | (split at h <;> simp at h)
  | bool a =>
    cases w <;> simp [Value.toks, k] at h ⊢ <;>
      (cases a <;> simp_all) <;> (first | (split at h <;> simp_all) | skip)
  | num q => cases w <;> simp [Value.toks, k] at h ⊢ <;> (first | simp_all | (split at h <;> simp at h))
  | text a => cases w <;> simp [Value.toks, k] at h ⊢ <;> (first | simp_all | (split at h <;> simp at h))
  | atom o i => cases w <;> simp [Value.toks, k] at h ⊢ <;> (first | simp_all | (split at h <;> simp at h))
  | make i a vs =>
    cases w with
    | make j b ws =>
      simp only [Value.toks, List.cons_append, List.cons.injEq, Tok.mk.injEq] at h
      obtain ⟨_, ⟨h1, _, h2⟩, h3⟩ := h
      have := toksL_inj vs ws r s h3
      exact ⟨by rw [h1, h2, this.1], this.2⟩
    | _ => simp [Value.toks, k] at h; first | done | (repeat' split at h) <;> simp_all
  | list xs =>
    cases w with
    | list ys => simp [Value.toks] at h ⊢; exact toksL_inj xs ys r s h
    | _ => simp [Value.toks, k] at h; first | done | (repeat' split at h) <;> simp_all
  | set xs =>
    cases w with
    | set ys => simp [Value.toks] at h ⊢; exact toksL_inj xs ys r s h
    | _ => simp [Value.toks, k] at h; first | done | (repeat' split at h) <;> simp_all
  | map ks vs =>
    cases w with
    | map ks' vs' =>
      simp [Value.toks] at h
      have h1 := toksL_inj ks ks' _ _ h
      have h2 := toksL_inj vs vs' r s h1.2
      exact ⟨by rw [h1.1, h2.1], h2.2⟩
    | _ => simp [Value.toks, k] at h; first | done | (repeat' split at h) <;> simp_all
theorem toksL_inj (vs ws : List Value) (r s : List Tok) :
    toksL vs ++ r = toksL ws ++ s → vs = ws ∧ r = s := by
  intro h
  cases vs with
  | nil => cases ws <;> simp [toksL, k] at h ⊢; exact h
  | cons v vs =>
    cases ws with
    | nil => simp [toksL, k] at h
    | cons w ws =>
      simp [toksL] at h
      have h1 := Value.toks_inj v w _ _ h
      have h2 := toksL_inj vs ws r s h1.2
      exact ⟨by rw [h1.1, h2.1], h2.2⟩
end

/-- The order of values: truths, then numbers, texts, data by its arm and then
its parts, lists, sets and maps, each kind in its own order. -/
def Value.cmp (a b : Value) : Ordering := List.compareLex Tok.cmp a.toks b.toks

instance : Std.TransCmp ratCmp :=
  Std.TransOrd.compareOfLessAndEq_of_antisymm_of_trans_of_total_of_not_le
    (α := Rat) Rat.le_antisymm Rat.le_trans (fun _ _ => Rat.le_total) Rat.not_le

instance : Std.LawfulEqCmp ratCmp where
  eq_of_compare {a b} h := by
    unfold ratCmp compareOfLessAndEq at h
    split at h
    · cases h
    · split at h
      · assumption
      · cases h

theorem Tok.cmp_eq : Tok.cmp = compareLex (compareOn Tok.n)
    (compareLex (fun a b => ratCmp a.q b.q) (compareOn Tok.s)) := rfl

instance : Std.TransCmp Tok.cmp where
  eq_swap {a b} := by
    simp only [Tok.cmp, Ordering.swap_then]
    rw [Std.OrientedCmp.eq_swap (cmp := compare) (a := a.n),
      Std.OrientedCmp.eq_swap (cmp := ratCmp) (a := a.q),
      Std.OrientedCmp.eq_swap (cmp := compare) (a := a.s)]
  isLE_trans {a b c} h1 h2 := by
    have q : Std.TransCmp (fun a b : Tok => ratCmp a.q b.q) :=
      { eq_swap := Std.OrientedCmp.eq_swap (cmp := ratCmp)
        isLE_trans := Std.TransCmp.isLE_trans (cmp := ratCmp) }
    rw [Tok.cmp_eq] at h1 h2 ⊢
    exact Std.TransCmp.isLE_trans h1 h2

instance : Std.LawfulEqCmp Tok.cmp where
  eq_of_compare {a b} h := by
    simp only [Tok.cmp, Ordering.then_eq_eq] at h
    cases a; cases b
    simp only [Tok.mk.injEq]
    exact ⟨Std.LawfulEqCmp.eq_of_compare h.1, Std.LawfulEqCmp.eq_of_compare h.2.1,
      Std.LawfulEqCmp.eq_of_compare h.2.2⟩

theorem Value.cmp_swap (a b : Value) : a.cmp b = (b.cmp a).swap :=
  Std.OrientedCmp.eq_swap (cmp := List.compareLex Tok.cmp)

theorem Value.cmp_eq {a b : Value} : a.cmp b = .eq ↔ a = b := by
  constructor
  · intro h
    have h := Std.LawfulEqCmp.eq_of_compare (cmp := List.compareLex Tok.cmp) h
    exact (Value.toks_inj a b [] [] (by simpa using h)).1
  · rintro rfl
    exact Std.ReflCmp.compare_self (cmp := List.compareLex Tok.cmp)

theorem Value.lt_trans {a b c : Value} (h1 : a.cmp b = .lt) (h2 : b.cmp c = .lt) :
    a.cmp c = .lt := Std.TransCmp.lt_trans (cmp := List.compareLex Tok.cmp) h1 h2

theorem Value.lt_irrefl (a : Value) : a.cmp a ≠ .lt := by
  rw [Value.cmp_eq.2 rfl]; simp

instance : DecidableEq Value := fun _ _ => decidable_of_iff _ Value.cmp_eq

/-! ### Sets -/

/-- Each member after the one before it. -/
def Sorted (xs : List Value) : Prop := xs.Pairwise (fun a b => a.cmp b = .lt)

instance (xs : List Value) : Decidable (Sorted xs) := inferInstanceAs (Decidable (xs.Pairwise _))

def insertV (v : Value) : List Value → List Value
  | [] => [v]
  | x :: xs => match v.cmp x with
    | .lt => v :: x :: xs
    | .eq => x :: xs
    | .gt => x :: insertV v xs

/-- The members of `xs` in order, each once. -/
def canon (xs : List Value) : List Value := xs.foldr insertV []

@[simp] theorem mem_insertV {v w : Value} {xs : List Value} :
    w ∈ insertV v xs ↔ w = v ∨ w ∈ xs := by
  induction xs with
  | nil => simp [insertV]
  | cons x xs ih =>
    simp only [insertV]
    split
    · simp
    · rename_i h; rw [Value.cmp_eq] at h; subst h; simp
    · simp [ih]; constructor <;> rintro (h | h | h) <;> simp [h]

@[simp] theorem mem_canon {v : Value} {xs : List Value} : v ∈ canon xs ↔ v ∈ xs := by
  induction xs with
  | nil => simp [canon]
  | cons x xs ih => simp only [canon, List.foldr_cons] at ih ⊢; simp [ih]

theorem sorted_insertV {v : Value} {xs : List Value} (h : Sorted xs) : Sorted (insertV v xs) := by
  induction xs with
  | nil => simp [insertV, Sorted]
  | cons x xs ih =>
    have hx := List.pairwise_cons.1 h
    simp only [insertV]
    split
    · rename_i hv
      refine List.pairwise_cons.2 ⟨?_, h⟩
      intro a ha
      rcases List.mem_cons.1 ha with rfl | ha
      · exact hv
      · exact Value.lt_trans hv (hx.1 a ha)
    · exact h
    · rename_i hv
      refine List.pairwise_cons.2 ⟨?_, ih hx.2⟩
      intro a ha
      rcases mem_insertV.1 ha with rfl | ha
      · rw [Value.cmp_swap, hv]; rfl
      · exact hx.1 a ha

@[simp] theorem sorted_canon (xs : List Value) : Sorted (canon xs) := by
  induction xs with
  | nil => simp [canon, Sorted]
  | cons x xs ih => exact sorted_insertV ih

/-- Two lists in order with the same members are one. -/
theorem sorted_ext {xs ys : List Value} (hx : Sorted xs) (hy : Sorted ys)
    (h : ∀ v, v ∈ xs ↔ v ∈ ys) : xs = ys := by
  induction xs generalizing ys with
  | nil =>
    cases ys with
    | nil => rfl
    | cons y ys => exact absurd ((h y).2 (by simp)) (by simp)
  | cons x xs ih =>
    cases ys with
    | nil => exact absurd ((h x).1 (by simp)) (by simp)
    | cons y ys =>
      have hx' := List.pairwise_cons.1 hx
      have hy' := List.pairwise_cons.1 hy
      have hxy : x = y := by
        rcases List.mem_cons.1 ((h x).1 (by simp)) with e | e
        · exact e
        · rcases List.mem_cons.1 ((h y).2 (by simp)) with e' | e'
          · exact e'.symm
          · exact absurd (Value.lt_trans (hx'.1 y e') (hy'.1 x e)) (Value.lt_irrefl x)
      subst hxy
      congr 1
      refine ih hx'.2 hy'.2 (fun v => ?_)
      constructor
      · intro hv
        rcases List.mem_cons.1 ((h v).1 (by simp [hv])) with e | e
        · exact absurd (hx'.1 v hv) (by rw [e]; exact Value.lt_irrefl x)
        · exact e
      · intro hv
        rcases List.mem_cons.1 ((h v).2 (by simp [hv])) with e | e
        · exact absurd (hy'.1 v hv) (by rw [e]; exact Value.lt_irrefl x)
        · exact e

theorem canon_ext {xs ys : List Value} : canon xs = canon ys ↔ ∀ v, v ∈ xs ↔ v ∈ ys := by
  constructor
  · intro h v; rw [← mem_canon, h, mem_canon]
  · intro h; exact sorted_ext (sorted_canon _) (sorted_canon _) (by simpa using h)

theorem canon_of_sorted {xs : List Value} (h : Sorted xs) : canon xs = xs :=
  sorted_ext (sorted_canon _) h (by simp)

/-! ### Maps -/

/-- What the keys `ks`, with the values `vs`, hold at `k`. -/
def lookupV (k : Value) : List Value → List Value → Option Value
  | x :: ks, v :: vs => if k = x then some v else lookupV k ks vs
  | _, _ => none

/-- `ks` with `vs`, holding `v` at `k`. -/
def insertKV (k v : Value) : List Value → List Value → List Value × List Value
  | x :: ks, w :: vs => match k.cmp x with
    | .lt => (k :: x :: ks, v :: w :: vs)
    | .eq => (k :: ks, v :: vs)
    | .gt => let r := insertKV k v ks vs; (x :: r.1, w :: r.2)
  | _, _ => ([k], [v])

/-- The map of the pairs `kvs`, a later one in place of an earlier. -/
def mapOf (kvs : List (Value × Value)) : Value :=
  let r := kvs.foldl (fun m kv => insertKV kv.1 kv.2 m.1 m.2) ([], [])
  .map r.1 r.2

/-- Two maps with keys in order that hold the same at each key are one. -/
theorem map_ext {ks vs ls ws : List Value} (h1 : ks.length = vs.length)
    (h2 : ls.length = ws.length) (hk : Sorted ks) (hl : Sorted ls)
    (h : ∀ k, lookupV k ks vs = lookupV k ls ws) : ks = ls ∧ vs = ws := by
  have mem : ∀ (ks vs : List Value), ks.length = vs.length → ∀ k,
      k ∈ ks ↔ lookupV k ks vs ≠ none := by
    intro ks
    induction ks with
    | nil => intro vs _ k; simp [lookupV]
    | cons x ks ih =>
      intro vs hl k
      cases vs with
      | nil => simp at hl
      | cons v vs =>
        simp only [lookupV, List.mem_cons]
        split
        · simp_all
        · rename_i hne; simp [hne, ih vs (by simpa using hl)]
  have hks : ks = ls := sorted_ext hk hl (fun k => by rw [mem ks vs h1, mem ls ws h2, h])
  subst hks
  refine ⟨rfl, ?_⟩
  clear hl mem
  induction ks generalizing vs ws with
  | nil => cases vs <;> cases ws <;> simp_all
  | cons x ks ih =>
    cases vs with
    | nil => simp at h1
    | cons v vs =>
      cases ws with
      | nil => simp at h2
      | cons w ws =>
        have hx := List.pairwise_cons.1 hk
        have h0 := h x
        simp [lookupV] at h0
        subst h0
        congr 1
        refine ih (by simpa using h1) hx.2 (by simpa using h2) (fun k => ?_)
        have := h k
        simp only [lookupV] at this
        split at this
        · rename_i e
          subst e
          have no : k ∉ ks := fun m => Value.lt_irrefl k (hx.1 k m)
          have none : ∀ vs, lookupV k ks vs = none := by
            intro vs
            clear h h1 h2 ih hx hk this
            induction ks generalizing vs with
            | nil => simp [lookupV]
            | cons y ks ih =>
              cases vs with
              | nil => simp [lookupV]
              | cons v vs =>
                simp only [List.mem_cons, not_or] at no
                simp [lookupV, no.1, ih no.2]
          rw [none, none]
        · exact this

/-! ### Optionals and tuples, which are families of data -/

@[reducible] def noneV : Value := .make 0 "none" []
@[reducible] def someV (v : Value) : Value := .make 1 "some" [v]
@[reducible] def pairV (a b : Value) : Value := .make 0 "tuple" [a, b]

def optV : Option Value → Value
  | none => noneV
  | some v => someV v

end FairCore
