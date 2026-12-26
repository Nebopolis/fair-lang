import FairCore.Load
import FairCore.Proof
import FairCore.Path
/-!
The laws of std a question may be given, each shown once of what the operations
mean, for every design. `std.json` holds them as `fair questions --laws` writes
them.
-/

namespace FairCore
set_option maxRecDepth 100000
load_questions std "std.json"

namespace std
variable {D : Design} {F : Fns} {ρ : Env}

/-! ### Numbers -/

theorem abs_bounds : fact.«law(std.num.abs_bounds)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨q, rfl⟩
  right
  fair []
  split <;> grind

theorem product_negatives : fact.«law(std.num.product_negatives)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair []
  have := Rat.mul_nonneg (a := -p) (b := -q)
  grind

theorem product_opposite : fact.«law(std.num.product_opposite)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair []
  have := Rat.mul_nonneg (a := -p) (b := q)
  grind

theorem product_le {p q r s : Rat} (hp : 0 ≤ p) (hr : p ≤ r) (hq : 0 ≤ q) (hs : q ≤ s) :
    p * q ≤ r * s := by
  have h1 := Rat.mul_nonneg (a := r - p) (b := q) (by grind) hq
  have h2 := Rat.mul_nonneg (a := r) (b := s - q) (by grind) (by grind)
  grind

theorem product_order : fact.«law(std.num.product_order)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨r, rfl⟩
  right
  rintro _ ⟨s, rfl⟩
  right
  fair []
  have := @product_le p q r s
  grind

theorem product_positive : fact.«law(std.num.product_positive)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair []
  have := @Rat.mul_pos p q
  grind

theorem quotient_order : fact.«law(std.num.quotient_order)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨r, rfl⟩
  right
  rintro _ ⟨s, rfl⟩
  right
  fair []
  refine impliesV_of (fun h => ?_)
  simp only [Bool.and_eq_true, decide_eq_true_eq] at h
  obtain ⟨⟨⟨hp, hr⟩, hs⟩, hq⟩ := h
  have q0 : q ≠ 0 := by grind
  have s0 : s ≠ 0 := by grind
  have qi := Rat.le_of_lt (Rat.inv_pos.2 (show 0 < q by grind))
  have si := Rat.le_of_lt (Rat.inv_pos.2 hs)
  have h := Rat.mul_nonneg (Rat.mul_nonneg (a := q - s) (by grind) qi) si
  have e : (q - s) * q⁻¹ * s⁻¹ = s⁻¹ * (q * q⁻¹) - q⁻¹ * (s * s⁻¹) := by grind
  rw [e, Rat.mul_inv_cancel q q0, Rat.mul_inv_cancel s s0] at h
  have h1 := Rat.mul_nonneg (a := r - p) (b := q⁻¹) (by grind) qi
  have h2 := Rat.mul_nonneg (a := r) (b := s⁻¹ - q⁻¹) (by grind) (by grind)
  simp only [q0, s0, ite_false, leV_num, Rat.div_def]
  simp; grind

theorem quotient_sign : fact.«law(std.num.quotient_sign)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair []
  refine impliesV_of (fun h => ?_)
  simp only [Bool.and_eq_true, decide_eq_true_eq] at h
  have q0 : q ≠ 0 := by grind
  simp only [q0, ite_false, leV_num, Rat.div_def]
  simpa using Rat.mul_nonneg h.1 (Rat.le_of_lt (Rat.inv_pos.2 h.2))

/-! ### Sets and maps -/

theorem inter_bounds : fact.«law(std.sets.inter_bounds)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_set]
  rintro _ ⟨xs, rfl, hx, -⟩
  right
  rintro _ ⟨ys, rfl, hy, -⟩
  right
  fair [lengthV, setsV, members?]
  norm_cast
  refine ⟨⟨fun x h _ => h, length_le (sorted_canon _) (by simp; grind)⟩,
    length_le (sorted_canon _) (by simp)⟩

theorem union_bounds : fact.«law(std.sets.union_bounds)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_set]
  rintro _ ⟨xs, rfl, hx, -⟩
  right
  rintro _ ⟨ys, rfl, hy, -⟩
  right
  fair [lengthV, setsV, members?]
  norm_cast
  exact ⟨⟨fun x h => .inl h, fun x h => .inr h⟩, by simpa using length_canon (xs := xs ++ ys)⟩

theorem without_bounds : fact.«law(std.sets.without_bounds)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_set]
  rintro _ ⟨xs, rfl, hx, -⟩
  right
  rintro _ ⟨ys, rfl, hy, -⟩
  right
  fair [lengthV, setsV, members?]
  norm_cast
  refine ⟨⟨fun x h _ => h, canon_ext.2 (by simp)⟩, length_le (sorted_canon _) (by simp; grind)⟩

theorem set_of_size : fact.«law(std.sets.set_of_size)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, -⟩
  right
  fair [lengthV, members?]
  norm_cast
  exact length_canon

theorem key_member : fact.«law(std.sets.key_member)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_map]
  rintro _ ⟨ks, vs, rfl, hs, hl, -⟩
  right
  intro k hk
  right
  fair [members?, not_bad hk, (not_bad hk).symm]
  have := lookupV_none (k := k) hl
  cases h : lookupV k ks vs <;> simp_all [optV]

theorem member_key : fact.«law(std.sets.member_key)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_map]
  rintro _ ⟨ks, vs, rfl, hs, hl, -⟩
  right
  intro k hk
  right
  fair [members?, not_bad hk, (not_bad hk).symm]
  have := lookupV_none (k := k) hl
  cases h : lookupV k ks vs <;> simp_all [optV]

theorem keys_values : fact.«law(std.sets.keys_values)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_map]
  rintro _ ⟨ks, vs, rfl, hs, hl, -⟩
  right
  fair [lengthV, members?, hl]

/-! ### Lists -/

theorem zip_is_as_long_as_the_shorter :
    fact.«law(std.core.zip_is_as_long_as_the_shorter)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, -⟩
  right
  rintro _ ⟨ys, rfl, -⟩
  right
  fair [lengthV, members?]
  norm_cast
  omega

theorem zip_takes_from_both : fact.«law(std.core.zip_takes_from_both)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, hx⟩
  right
  rintro _ ⟨ys, rfl, hy⟩
  right
  simp [den, denL, denOver, allN, Range.all, allV_tt, members?, prim, strict, pairV]
  rintro _ x y hp rfl
  obtain ⟨h1, h2⟩ := List.of_mem_zip hp
  simp [Ne.symm (not_bad (hx x h1)), Ne.symm (not_bad (hy y h2)), h1, h2]

/-- One less than a count, as a whole number. -/
theorem less_one {n : Nat} : (n : Rat) - mkRat 1 1 = (((n : Int) - 1 : Int) : Rat) := by
  push_cast; rfl

/-- What stands at each place from the first to one before `n`. -/
theorem mem_ints {v : Value} {n : Nat} (h : v ∈ ints (Rat.ceil 0) ((n : Rat) - mkRat 1 1).floor) :
    ∃ k : Nat, k < n ∧ v = int k := by
  have c : Rat.ceil 0 = 0 := by decide
  rw [less_one, Rat.floor_intCast, c] at h
  simp only [ints, List.mem_map, List.mem_range] at h
  obtain ⟨k, hk, rfl⟩ := h
  exact ⟨k, by omega, by simp⟩

theorem zip_pairs_by_place : fact.«law(std.core.zip_pairs_by_place)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, hx⟩
  right
  rintro _ ⟨ys, rfl, hy⟩
  right
  simp [den, denL, denOver, denCases, allN, Range.all, allV_tt, members?, prim, strict, pairV,
    lengthV]
  intro v hv
  obtain ⟨k, hk, rfl⟩ := mem_ints hv
  have kx : k < xs.length := by omega
  have ky : k < ys.length := by omega
  have nx := not_bad (hx _ (List.getElem_mem kx))
  have ny := not_bad (hy _ (List.getElem_mem ky))
  have ik : int? (int k) = some (k : Int) := by simp [int?, int]
  have kn : ¬ (k : Int) < 0 := by omega
  have kz : (xs.zip ys)[k]? = some (xs[k], ys[k]) := by simp [List.getElem?_zip_eq_some, kx, ky]
  simp [ik, kn, kz, optV, kx, ky, eqV, strict, nx.symm, ny.symm]

/-! ### Texts and paths -/

/-- One less than a count above 0, read as a count. -/
theorem count_less {n : Nat} (h : 0 < n) :
    count? (.num ((n : Rat) - mkRat 1 1)) = some (n - 1) := by
  rw [less_one]
  simp only [count?, int?, Rat.den_intCast, Rat.num_intCast, ite_true, Option.map_some,
    Option.some.injEq]
  omega

theorem split_once_cuts_at_the_first :
    fact.«law(std.strings.split_once_cuts_at_the_first)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨t, rfl⟩
  right
  rintro _ ⟨s, rfl⟩
  right
  cases hc : cutC s.toList t.toList with
  | none => fair [textOp2, hc, optV]
  | some p =>
    obtain ⟨a, b⟩ := p
    obtain ⟨whole, start, first⟩ := cutC_some hc
    by_cases hs : s = ""
    · subst hs
      have ha := start (by simp)
      subst ha
      have hc : cutC [] t.toList = some ([], b) := by simpa using hc
      have whole : String.ofList b = t := by simpa using congrArg String.ofList whole
      fair [textOp2, hc, optV, pairV, ofChars, whole]
    · have ne : s.toList ≠ [] := by simpa using hs
      have cut := first ne
      have joined : String.ofList a ++ s ++ String.ofList b = t := by
        apply String.toList_inj.1; simp [← whole]
      have less : count? (.num ((s.toList.length : Rat) - mkRat 1 1)) = some (s.toList.length - 1) :=
        count_less (List.length_pos_iff.2 ne)
      fair [textOp2, hc, optV, pairV, ofChars, hs, lengthV, joined, less, cut]

theorem joined_starts_with : fact.«law(std.core.joined_starts_with)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [textOp2]

/-- What `plain` says of the characters of a path. -/
theorem plain_iff {q : String} :
    (∃ x, x ∈ splitC '/' q.toList ∧ (¬x = [] → x.head? = some '.')) ↔ ¬ Plain q.toList := by
  unfold Plain; grind

theorem under_itself : fact.«law(std.core.under_itself)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  fair [textOp2, under_refl]

theorem under_passes_on : fact.«law(std.core.under_passes_on)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨r, rfl⟩
  right
  fair [textOp2]
  have := @under_trans p.toList q.toList r.toList
  grind

theorem join_keeps_absolute : fact.«law(std.core.join_keeps_absolute)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [textOp, textOp2, ofChars]
  by_cases h : q.toList.head? = some '/' ∨ p = ""
  · right; rcases h with h | rfl <;> simp [joinPathC, *]
  · left; simpa using h

theorem base_is_one_step : fact.«law(std.core.base_is_one_step)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨b, rfl⟩
  right
  fair [textOp, textOp2, ofChars]
  by_cases h : b = String.ofList (lastStep p.toList)
  · right; subst h; simp [parent_lastStep]
  · exact .inl h

theorem parent_and_base_join : fact.«law(std.core.parent_and_base_join)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨a, rfl⟩
  right
  rintro _ ⟨b, rfl⟩
  right
  fair [textOp, textOp2, ofChars, plain_iff]
  by_cases h : a = String.ofList (parentC p.toList) ∧ b = String.ofList (lastStep p.toList) ∧ Plain p.toList
  · obtain ⟨rfl, rfl, h⟩ := h
    right; simp [join_parent_lastStep h]
  · left; grind

theorem join_ends_in_base : fact.«law(std.core.join_ends_in_base)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [textOp, textOp2, ofChars, plain_iff]
  by_cases h : Plain q.toList
  · right; rw [lastStep_join h]
  · exact .inl h

theorem join_lies_under : fact.«law(std.core.join_lies_under)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [textOp, textOp2, ofChars, plain_iff]
  by_cases h : p ≠ "" ∧ Plain q.toList
  · right; exact under_join (by simpa using h.1) h.2
  · left; grind

/-! ### Every law -/

/-- What std says of functions no body gives, which nothing can show. -/
def assumed : List String :=
  ["law(std.git.one_ref_per_branch)", "law(std.view.fields_lines)", "law(std.view.fields_none)",
    "law(std.view.table_lines)", "promise(std.git.branch_ref)"]

/-- Each law of std holds of every design, but for those assumed. -/
theorem laws : ∀ f ∈ facts, f.2.from_ ∈ assumed ∨ ∀ D F ρ, f.2.Holds D F ρ := by
  simp only [facts, List.forall_mem_cons]
  exact ⟨.inr fun _ _ _ => base_is_one_step, .inr fun _ _ _ => join_ends_in_base,
    .inr fun _ _ _ => join_keeps_absolute, .inr fun _ _ _ => join_lies_under,
    .inr fun _ _ _ => joined_starts_with, .inr fun _ _ _ => parent_and_base_join,
    .inr fun _ _ _ => under_itself, .inr fun _ _ _ => under_passes_on,
    .inr fun _ _ _ => zip_is_as_long_as_the_shorter, .inr fun _ _ _ => zip_pairs_by_place,
    .inr fun _ _ _ => zip_takes_from_both, .inl (by decide),
    .inr fun _ _ _ => abs_bounds, .inr fun _ _ _ => product_negatives,
    .inr fun _ _ _ => product_opposite, .inr fun _ _ _ => product_order,
    .inr fun _ _ _ => product_positive, .inr fun _ _ _ => quotient_order,
    .inr fun _ _ _ => quotient_sign, .inr fun _ _ _ => inter_bounds,
    .inr fun _ _ _ => key_member, .inr fun _ _ _ => keys_values, .inr fun _ _ _ => member_key,
    .inr fun _ _ _ => set_of_size, .inr fun _ _ _ => union_bounds,
    .inr fun _ _ _ => without_bounds, .inr fun _ _ _ => split_once_cuts_at_the_first,
    .inl (by decide), .inl (by decide), .inl (by decide), .inl (by decide), by simp⟩

end std
end FairCore

/-- info: 'FairCore.std.laws' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in
#print axioms FairCore.std.laws
