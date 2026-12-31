import FairCore.Path
import FairCore.Promises
/-!
The laws of std a question may be given, each shown once of what the operations mean,
for every design, and rules under functions of std. `std.json` holds them, and what
`Promises.lean` shows, as `fair questions --laws` writes them.
-/

namespace FairCore
set_option maxRecDepth 100000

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

theorem quotient_share : fact.«law(std.num.quotient_share)».Holds D F ρ := by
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
  have h1 := Rat.mul_nonneg (a := q - p) (b := q⁻¹) (by grind) (Rat.le_of_lt (Rat.inv_pos.2 h.1))
  have h2 := Rat.mul_inv_cancel q q0
  have h3 : p * q⁻¹ ≤ 1 := by grind
  simpa [show mkRat 1 1 = 1 by decide] using h3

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

/-- Two lists of one length that differ have unlike values at some place. -/
theorem unlike_pair {xs ys : List Value} (hl : xs.length = ys.length) (h : xs ≠ ys) :
    ∃ p ∈ xs.zip ys, p.1 ≠ p.2 := by
  induction xs generalizing ys with
  | nil => cases ys <;> simp_all
  | cons x xs ih =>
    cases ys with
    | nil => simp at hl
    | cons y ys =>
      by_cases e : x = y
      · obtain ⟨p, hp, hn⟩ := ih (by simpa using hl) (by simpa [e] using h)
        exact ⟨p, by simp [hp], hn⟩
      · exact ⟨(x, y), by simp, e⟩

theorem unlike_lists_have_an_unlike_pair :
    fact.«law(std.core.unlike_lists_have_an_unlike_pair)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, hx⟩
  right
  rintro _ ⟨ys, rfl, hy⟩
  right
  have hx : ∀ v ∈ xs, v ≠ .bad := fun v hv => not_bad (hx v hv)
  have hy : ∀ v ∈ ys, v ≠ .bad := fun v hv => not_bad (hy v hv)
  fair [lengthV, members?]
  apply impliesV_of
  intro h
  obtain ⟨hl, hn⟩ : xs.length = ys.length ∧ xs ≠ ys := by simpa using h
  obtain ⟨⟨a, b⟩, hp, hne⟩ := unlike_pair hl hn
  have ha := (List.of_mem_zip hp).1
  have hb := (List.of_mem_zip hp).2
  simp only [den, denL, denOver, allN, Range.all]
  have hz : members? (prim Prim.zip
      [Env.get (("list2", Value.list ys) :: ("list1", Value.list xs) :: ρ) "list1",
        Env.get (("list2", Value.list ys) :: ("list1", Value.list xs) :: ρ) "list2"]) =
      some ((xs.zip ys).map (fun p => pairV p.1 p.2)) := by
    simp [prim, members?]
  rw [hz]
  simp only [Option.elim]
  rw [notV_tt, allV_ff]
  refine ⟨_, List.mem_map.2 ⟨pairV a b, List.mem_map.2 ⟨(a, b), hp, rfl⟩, rfl⟩, ?_⟩
  simp [prim, members?, strict, eqV, (hx a ha).symm, (hy b hb).symm, ha, hb, hne]

/-! ### Texts and paths -/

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

/-! ### Rules under functions -/

/-- The two values of a question of two texts. -/
theorem two_texts {args : List Value} (h : ofTyZ D [.text, .text] args = true) :
    ∃ s t, args = [.text s, .text t] := by
  obtain ⟨_, _, rfl, hs, hw⟩ := ofTyZ_cons.1 h
  obtain ⟨_, _, rfl, ht, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨s, rfl⟩ := ofTy_text.1 hs
  obtain ⟨t, rfl⟩ := ofTy_text.1 ht
  exact ⟨s, t, rfl⟩

theorem opens_with_is_so_where_it_starts_with_it :
    ask.«std.strings.opens_with.is_so_where_it_starts_with_it».Yes design := by
  show Question.Always _ _
  intro F _ args typed _
  obtain ⟨t, s, rfl⟩ := two_texts typed
  fair [textOp, textOp2, ofChars, ofList_eq]
  by_cases h : s ≠ "" ∧ trimEndC (trimStartC s.toList) = s.toList ∧ s.toList <+: t.toList
  · exact .inr (trim_keeps_start (by simpa using h.1) h.2.1 h.2.2)
  · left
    rw [← Bool.not_eq_true, List.isPrefixOf_iff_prefix]
    grind

theorem decimal_is_written_in_digits :
    ask.«std.strings.decimal.is_written_in_digits».Yes design := by
  show Question.Always _ _
  intro F gives args typed given
  obtain ⟨_, _, rfl, hs, hw⟩ := ofTyZ_cons.1 typed
  obtain ⟨_, _, rfl, hn, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨s, rfl⟩ := ofTy_text.1 hs
  obtain ⟨n, rfl⟩ := ofTy_int.1 hn
  have m (l : String) : F "std.strings.made_of" [] [.text s, .text l] =
      .bool (decide (∀ c ∈ s.toList, c ∈ l.toList)) :=
    (gives _ (List.mem_append_left _ fn_mem.«std.strings.made_of»)).eq rfl [] _ rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, hs, ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩⟩)
      (made_of_body rfl) (by simp)
  have g := given _ (List.mem_cons_self ..) [] rfl
  revert g
  fair [textOp, textOp2, optV, m]
  by_cases z : 0 ≤ n
  · cases p : parseDecimalC s.toList with
    | none => fair [z, noneV, andV]
    | some q =>
      fair [z, someV, andV]
      intro _ h _
      obtain ⟨dot, e, E, first⟩ := h (by exact_mod_cast z)
      have no {c : Char} (h : cutC [c] s.toList = none) : c ∉ s.toList := fun m => by
        simpa [h] using cutC_one.2 m
      have first : ∃ c ∈ s.toList.head?, c.isDigit = true := by
        cases l : s.toList with
        | nil => simp [l] at first
        | cons c cs =>
          simp only [l, List.isPrefixOf, Bool.and_true, beq_eq_false_iff_ne, List.cons_prefix_cons,
            List.nil_prefix, and_true] at first
          exact ⟨c, rfl, digit_cases.2 (by grind)⟩
      refine .inr ⟨?_, fun c m => digit_cases.1 (digits_of_read p ⟨no dot, no e, no E⟩ first c m)⟩
      rintro rfl; simp at first
  · intro _; left; exact_mod_cast z

/-! ### Every law -/

/-- What std says of functions no body gives, which nothing here shows. -/
def assumed : List String :=
  ["law(std.git.one_ref_per_branch)", "law(std.view.fields_lines)", "law(std.view.fields_none)",
    "law(std.view.table_lines)", "promise(std.git.branch_ref)"]

/-- Each law of std holds of every design, whatever its functions give, but for the laws
assumed. A promise holds where the functions give what `Answers` says, as those of `answer`
do. One the goal `std.promises` lists is never assumed. -/
theorem laws : ∀ f ∈ facts, (f.2.from_ ∈ assumed ∧ f.1 ∉ ask.«std.promises».shares) ∨
    ∀ D F ρ, (f.1 ∉ ask.«std».shares → Answers D F) → f.2.Holds D F ρ := by
  simp only [facts, List.forall_mem_cons]
  exact ⟨.inr fun _ _ _ _ => base_is_one_step, .inr fun _ _ _ _ => join_ends_in_base,
    .inr fun _ _ _ _ => join_keeps_absolute, .inr fun _ _ _ _ => join_lies_under,
    .inr fun _ _ _ _ => joined_starts_with, .inr fun _ _ _ _ => parent_and_base_join,
    .inr fun _ _ _ _ => under_itself, .inr fun _ _ _ _ => under_passes_on,
    .inr fun _ _ _ _ => unlike_lists_have_an_unlike_pair, .inl (by decide),
    .inr fun _ _ _ _ => abs_bounds, .inr fun _ _ _ _ => product_negatives,
    .inr fun _ _ _ _ => product_opposite, .inr fun _ _ _ _ => product_order,
    .inr fun _ _ _ _ => product_positive, .inr fun _ _ _ _ => quotient_order,
    .inr fun _ _ _ _ => quotient_share, .inr fun _ _ _ _ => quotient_sign,
    .inr fun _ _ _ _ => inter_bounds,
    .inr fun _ _ _ _ => key_member, .inr fun _ _ _ _ => member_key, .inr fun _ _ _ _ => set_of_size,
    .inr fun _ _ _ _ => union_bounds, .inr fun _ _ _ _ => without_bounds, .inl (by decide),
    .inl (by decide), .inl (by decide), .inr fun _ _ _ a => read_stored (a (by decide)),
    .inr fun _ _ _ a => stored (a (by decide)), .inl (by decide),
    .inr fun _ _ _ a => reach (a (by decide)), .inr fun _ _ _ a => denominator (a (by decide)),
    .inr fun _ _ _ a => floor (a (by decide)), .inr fun _ _ _ a => dedupe (a (by decide)),
    .inr fun _ _ _ _ => entries, .inr fun _ _ _ a => ordered_union (a (by decide)),
    .inr fun _ _ _ a => rank (a (by decide)), .inr fun _ _ _ _ => values,
    .inr fun _ _ _ a => chars (a (by decide)), .inr fun _ _ _ _ => decimal,
    .inr fun _ _ _ a => split (a (by decide)), by simp⟩

/-- The answer to each question of `std.json` is yes, so each rule it holds is shown. -/
theorem yes : design.Yes := by
  refine ⟨by simp [design], ?_⟩
  have given {q : Question} (a : q.asks = .always) (c : q.claim = .lit tt) : q.Yes design := by
    simp [Question.Yes, a, Question.Always, c, den_lit]
  simp only [design, List.forall_mem_cons]
  exact ⟨⟨by simp, given rfl rfl, by simp⟩, ⟨by simp, given rfl rfl, by simp⟩,
    ⟨by simp, opens_with_is_so_where_it_starts_with_it, by simp⟩,
    ⟨by simp, decimal_is_written_in_digits, by simp⟩, by simp⟩

end std
end FairCore

/-- info: 'FairCore.std.laws' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in
#print axioms FairCore.std.laws

/-- info: 'FairCore.std.yes' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in
#print axioms FairCore.std.yes

/-- info: 'FairCore.std.answers' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in
#print axioms FairCore.std.answers
