import FairCore.Proof
/-!
What functions of std with no body give, as plain functions of lists, values and
ratios, with what is true of each.
-/

namespace FairCore

/-! ### Lists that hold each value once -/

theorem mem_onceEach {seen xs : List Value} {v : Value} :
    v ∈ onceEach seen xs ↔ v ∈ xs ∧ v ∉ seen := by
  induction xs generalizing seen with
  | nil => simp [onceEach]
  | cons x xs ih =>
    simp only [onceEach]
    split
    · rw [ih]; constructor
      · rintro ⟨h, h'⟩; exact ⟨by simp [h], h'⟩
      · rintro ⟨h, h'⟩
        rcases List.mem_cons.1 h with rfl | h
        · contradiction
        · exact ⟨h, h'⟩
    · rename_i hx
      simp only [List.mem_cons, ih, not_or]
      by_cases e : v = x
      · subst e; simp [hx]
      · simp [e]

theorem nodup_onceEach {seen xs : List Value} : (onceEach seen xs).Nodup := by
  induction xs generalizing seen with
  | nil => simp [onceEach]
  | cons x xs ih =>
    simp only [onceEach]
    split
    · exact ih
    · exact List.nodup_cons.2 ⟨by simp [mem_onceEach], ih⟩

theorem length_insertV_new {v : Value} {xs : List Value} (h : v ∉ xs) :
    (insertV v xs).length = xs.length + 1 := by
  induction xs with
  | nil => simp [insertV]
  | cons x xs ih =>
    simp only [List.mem_cons, not_or] at h
    simp only [insertV]
    split
    · simp
    · rename_i e; exact absurd (Value.cmp_eq.1 e) h.1
    · simp [ih h.2]

/-- A list has as many members as the set of them just where it holds each once. -/
theorem length_canon_eq {xs : List Value} : (canon xs).length = xs.length ↔ xs.Nodup := by
  induction xs with
  | nil => simp [canon]
  | cons x xs ih =>
    have e : canon (x :: xs) = insertV x (canon xs) := rfl
    have le := length_canon (xs := xs)
    rw [e, List.nodup_cons, ← ih]
    by_cases h : x ∈ xs
    · have : insertV x (canon xs) = canon xs :=
        sorted_ext (sorted_insertV (sorted_canon _)) (sorted_canon _) (by
          intro v; simp; rintro rfl; exact h)
      simp [this, h]; omega
    · rw [length_insertV_new (by simpa using h)]; simp [h]

/-- That `v` first stands in `xs` before `w` first does. -/
def Before (xs : List Value) (v w : Value) : Prop :=
  ∃ i j, xs.findIdx? (· = v) = some i ∧ xs.findIdx? (· = w) = some j ∧ i < j

theorem before_cons {x : Value} {xs : List Value} {v w : Value} :
    Before (x :: xs) v w ↔ x ≠ w ∧ (x = v ∧ w ∈ xs ∨ x ≠ v ∧ Before xs v w) := by
  have mem : ∀ w, (∃ j, xs.findIdx? (· = w) = some j) ↔ w ∈ xs := by
    intro w; simp [← Option.isSome_iff_exists]
  unfold Before
  by_cases h2 : x = w
  · subst h2; simp [List.findIdx?_cons]
  · by_cases h1 : x = v
    · subst h1
      simp only [List.findIdx?_cons, h2, ← mem w]
      cases xs.findIdx? (· = w) <;> simp [h2]
    · simp only [List.findIdx?_cons, h1, h2]
      cases xs.findIdx? (· = v) <;> cases xs.findIdx? (· = w) <;> simp [h1, h2]

/-- Taking each value once keeps which of two comes first. -/
theorem before_onceEach {seen xs : List Value} {v w : Value} (hv : v ∉ seen) (hw : w ∉ seen) :
    Before (onceEach seen xs) v w ↔ Before xs v w := by
  induction xs generalizing seen with
  | nil => simp [onceEach]
  | cons x xs ih =>
    simp only [onceEach]
    split
    · rename_i hx
      have h1 : x ≠ v := fun e => hv (e ▸ hx)
      have h2 : x ≠ w := fun e => hw (e ▸ hx)
      rw [ih hv hw, before_cons]; simp [h1, h2]
    · rw [before_cons, before_cons, mem_onceEach]
      by_cases h1 : x = v
      · subst h1; simp [hw]; grind
      · by_cases h2 : x = w
        · simp [h2]
        · rw [ih (by simp [hv, Ne.symm h1]) (by simp [hw, Ne.symm h2])]; simp [h1]

/-! ### A number for each value -/

theorem odd_part {a b x y : Nat} (h : 2 ^ a * (2 * x + 1) = 2 ^ b * (2 * y + 1)) : a = b ∧ x = y := by
  induction a generalizing b with
  | zero =>
    cases b with
    | zero => omega
    | succ b => rw [Nat.pow_succ, Nat.mul_right_comm] at h; omega
  | succ a ih =>
    cases b with
    | zero => rw [Nat.pow_succ, Nat.mul_right_comm] at h; omega
    | succ b =>
      rw [Nat.pow_succ, Nat.pow_succ, Nat.mul_right_comm, Nat.mul_right_comm (2 ^ b)] at h
      have := ih (b := b) (by omega)
      omega

/-- One number for each list of numbers. -/
def numberOf : List Nat → Nat
  | [] => 0
  | n :: ns => 2 ^ n * (2 * numberOf ns + 1)

theorem numberOf_pos (n : Nat) (ns : List Nat) : 0 < numberOf (n :: ns) :=
  Nat.mul_pos (Nat.two_pow_pos n) (Nat.succ_pos _)

theorem numberOf_inj {ns ms : List Nat} (h : numberOf ns = numberOf ms) : ns = ms := by
  induction ns generalizing ms with
  | nil =>
    cases ms with
    | nil => rfl
    | cons m ms => exact absurd h (Nat.ne_of_lt (numberOf_pos m ms))
  | cons n ns ih =>
    cases ms with
    | nil => exact absurd h.symm (Nat.ne_of_lt (numberOf_pos n ns))
    | cons m ms =>
      have := odd_part h
      rw [this.1, ih this.2]

def Tok.number (t : Tok) : Nat :=
  numberOf [t.n, t.q.num.toNat, (-t.q.num).toNat, t.q.den, numberOf (t.s.toList.map Char.toNat)]

theorem Tok.number_inj {a b : Tok} (h : a.number = b.number) : a = b := by
  have h := numberOf_inj h
  simp only [List.cons.injEq, and_true] at h
  obtain ⟨h1, h2, h3, h4, h5⟩ := h
  have hs := (List.map_inj_right (fun _ _ => Char.toNat_inj.1)).1 (numberOf_inj h5)
  cases a; cases b
  simp only [Tok.mk.injEq] at *
  exact ⟨h1, Rat.ext (by omega) h4, String.toList_inj.1 hs⟩

/-- One number for each value. -/
def Value.number (v : Value) : Nat := numberOf (v.toks.map Tok.number)

theorem Value.number_inj {v w : Value} (h : v.number = w.number) : v = w := by
  have h := (List.map_inj_right (fun _ _ => Tok.number_inj)).1 (numberOf_inj h)
  exact (Value.toks_inj v w [] [] (by simpa using h)).1

/-- The bytes a value is stored as: as many as its number says. -/
def storedV (v : Value) : Value := .list (List.replicate v.number (.num 0))

theorem storedV_inj {v w : Value} (h : storedV v = storedV w) : v = w := by
  have := congrArg (fun | .list xs => xs.length | _ => 0) h
  exact Value.number_inj (by simpa [storedV] using this)

open Classical in
/-- The value of the sort `t` that is stored as `b`, where there is one. -/
noncomputable def readV (D : Design) (t : Ty) (b : Value) : Value :=
  if h : ∃ v, ofTy D t v = true ∧ storedV v = b then someV h.choose else noneV

theorem readV_stored {t : Ty} {v : Value} (hv : ofTy D t v = true) :
    readV D t (storedV v) = someV v := by
  have h : ∃ w, ofTy D t w = true ∧ storedV w = storedV v := ⟨v, hv, rfl⟩
  rw [readV, dite_eq_left h, storedV_inj h.choose_spec.2]

/-! ### Ratios -/

theorem mul_den (q : Rat) : q * (q.den : Rat) = (q.num : Rat) := by
  have hd : (q.den : Rat) ≠ 0 := by exact_mod_cast q.den_nz
  have e : (q.num : Rat) / (q.den : Rat) = q := by
    have := Rat.mkRat_self q
    rwa [Rat.mkRat_eq_div] at this
  have i := Rat.mul_inv_cancel (q.den : Rat) hd
  rw [Rat.div_def] at e
  calc q * (q.den : Rat) = (q.num : Rat) * (q.den : Rat)⁻¹ * (q.den : Rat) := by rw [e]
    _ = (q.num : Rat) * ((q.den : Rat) * (q.den : Rat)⁻¹) := by grind
    _ = (q.num : Rat) := by rw [i, Rat.mul_one]

/-- A ratio times a count is whole only where its denominator divides that. -/
theorem den_dvd_of_whole {q : Rat} {k : Nat} {m : Int} (h : q * (k : Rat) = (m : Rat)) : q.den ∣ k := by
  have hd : (q.den : Rat) ≠ 0 := by exact_mod_cast q.den_nz
  have e : (q.num : Rat) * (k : Rat) = (m : Rat) * (q.den : Rat) := by
    have hq : q * (q.den : Rat) = (q.num : Rat) := mul_den q
    grind
  have e : q.num * (k : Int) = m * (q.den : Int) := by exact_mod_cast e
  have d : (q.den : Int) ∣ q.num * (k : Int) := ⟨m, by rw [e, Int.mul_comm]⟩
  have d : q.den ∣ q.num.natAbs * k := by
    have := Int.natAbs_dvd_natAbs.2 d
    simpa [Int.natAbs_mul] using this
  exact Nat.Coprime.dvd_of_dvd_mul_left q.reduced.symm d

/-! ### What edges lead to -/

theorem reachL_from {n : Nat} {es : List (Value × Value)} {s : List Value} {v : Value} (h : v ∈ s) :
    v ∈ reachL n es s := by
  induction n generalizing es s with
  | zero => exact h
  | succ n ih =>
    simp only [reachL]
    split
    · exact h
    · exact ih (by simp [h])

theorem reachL_closed {n : Nat} {es : List (Value × Value)} {s : List Value} (hn : es.length ≤ n)
    {e : Value × Value} (he : e ∈ es) (h : e.1 ∈ reachL n es s) : e.2 ∈ reachL n es s := by
  induction n generalizing es s with
  | zero => simp [List.length_eq_zero_iff.1 (Nat.le_zero.1 hn)] at he
  | succ n ih =>
    simp only [reachL] at h ⊢
    split at h
    · rename_i no
      have := List.find?_eq_none.1 no e he
      simp [h] at this
    · rename_i d hd
      have md := List.mem_of_find?_eq_some hd
      by_cases c : e = d
      · subst c; exact reachL_from (by simp)
      · exact ih (by rw [List.length_erase_of_mem md]; omega) ((List.mem_erase_of_ne c).2 he) h

theorem reachL_least {n : Nat} {es : List (Value × Value)} {s t : List Value}
    (hs : ∀ v ∈ s, v ∈ t) (ht : ∀ e ∈ es, e.1 ∈ t → e.2 ∈ t) : ∀ v ∈ reachL n es s, v ∈ t := by
  induction n generalizing es s with
  | zero => exact hs
  | succ n ih =>
    simp only [reachL]
    split
    · exact hs
    · rename_i d hd
      have md := List.mem_of_find?_eq_some hd
      have hd := List.find?_some hd
      refine ih ?_ (fun e he => ht e (List.mem_of_mem_erase he))
      intro v hv
      rcases List.mem_cons.1 hv with rfl | hv
      · exact ht d md (hs _ (by simpa using hd))
      · exact hs v hv

theorem reachL_ends {P : Value → Prop} {n : Nat} {es : List (Value × Value)} {s : List Value}
    (hs : ∀ v ∈ s, P v) (he : ∀ e ∈ es, P e.2) : ∀ v ∈ reachL n es s, P v := by
  induction n generalizing es s with
  | zero => exact hs
  | succ n ih =>
    simp only [reachL]
    split
    · exact hs
    · rename_i d hd
      refine ih ?_ (fun e h => he e (List.mem_of_mem_erase h))
      intro v hv
      rcases List.mem_cons.1 hv with rfl | hv
      · exact he d (List.mem_of_find?_eq_some hd)
      · exact hs v hv

end FairCore
