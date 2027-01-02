import FairCore.Path
import FairCore.Rules
/-!
The laws of std a question may be given, each shown once of what the operations mean,
for every design, and that all `std.json` holds is shown here, in `Promises.lean` or in
`Rules.lean`, but for what `assumed` lists. `fair questions --laws` writes that file.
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

theorem under_itself (a : Answers D F) : fact.«law(std.paths.under_itself)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  fair [under_gives a, under_refl]

theorem under_passes_on (a : Answers D F) : fact.«law(std.paths.under_passes_on)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨r, rfl⟩
  right
  fair [under_gives a]
  have := @under_trans p.toList q.toList r.toList
  grind

theorem under_empty (a : Answers D F) : fact.«law(std.paths.under_empty)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [under_gives a, iffV]
  by_cases hp : p = ""
  · subst hp
    right
    by_cases hq : q = ""
    · subst hq; simp [underC]
    · have hne : q.toList ≠ [] := by simpa using hq
      have hf : underC [] q.toList = false := by
        cases e : underC [] q.toList
        · rfl
        · exact absurd (under_nil_left.1 e) hne
      simpa [hq] using hf
  · exact .inl hp

theorem empty_holds_itself_alone (a : Answers D F) :
    fact.«law(std.paths.empty_holds_itself_alone)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [under_gives a, iffV]
  by_cases hq : q = ""
  · subst hq
    right
    by_cases hp : p = ""
    · subst hp; simp [underC]
    · have hne : p.toList ≠ [] := by simpa using hp
      have hf : underC p.toList [] = false := by
        cases e : underC p.toList []
        · rfl
        · exact absurd (under_nil_right.1 e) hne
      simpa [hp] using hf
  · exact .inl hq

theorem under_descendant (a : Answers D F) : fact.«law(std.paths.under_descendant)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨r, rfl⟩
  right
  fair [under_gives a]
  have := @under_trans p.toList q.toList r.toList
  grind

theorem join_keeps_absolute (a : Answers D F) :
    fact.«law(std.paths.join_keeps_absolute)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [absolute_gives a, join_path_gives a]
  by_cases h : q.toList.head? = some '/' ∨ p = ""
  · right; rcases h with h | rfl <;> simp [joinPathC, *]
  · left; simpa using h

theorem base_is_one_step (a : Answers D F) : fact.«law(std.paths.base_is_one_step)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨b, rfl⟩
  right
  fair [base_name_gives a, parent_gives a]
  by_cases h : b = String.ofList (lastStep p.toList)
  · right; subst h; simp [parent_lastStep]
  · exact .inl h

theorem parent_and_base_join (a : Answers D F) :
    fact.«law(std.paths.parent_and_base_join)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨pa, rfl⟩
  right
  rintro _ ⟨b, rfl⟩
  right
  fair [parent_gives a, base_name_gives a, join_path_gives a, plain_gives a, plain_iff]
  by_cases h : pa = String.ofList (parentC p.toList) ∧ b = String.ofList (lastStep p.toList) ∧ Plain p.toList
  · obtain ⟨rfl, rfl, h⟩ := h
    right; simp [join_parent_lastStep h]
  · left; grind

theorem join_ends_in_base (a : Answers D F) : fact.«law(std.paths.join_ends_in_base)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [base_name_gives a, join_path_gives a, plain_gives a, plain_iff]
  by_cases h : Plain q.toList
  · right; rw [lastStep_join h]
  · exact .inl h

theorem join_lies_under (a : Answers D F) : fact.«law(std.paths.join_lies_under)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [join_path_gives a, plain_gives a, under_gives a, plain_iff]
  by_cases h : p ≠ "" ∧ Plain q.toList
  · right; exact under_join (by simpa using h.1) h.2
  · left; grind

theorem parent_is_shorter (a : Answers D F) : fact.«law(std.paths.parent_is_shorter)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  fair [parent_gives a, lengthV, members?]
  by_cases h : p = "" ∨ p = "/"
  · left; rcases h with rfl | rfl <;> decide
  · right
    simp only [not_or] at h
    have hlt := parent_shorter (cs := p.toList) (by simpa using h.1) (by
      intro e; exact h.2 (by rw [← String.ofList_toList (s := p), e]))
    exact_mod_cast hlt

theorem parent_ignores_trailing_slash (a : Answers D F) :
    fact.«law(std.paths.parent_ignores_trailing_slash)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families]
  rintro _ ⟨p, rfl⟩
  right
  rintro _ ⟨q, rfl⟩
  right
  fair [parent_gives a]
  by_cases h : q = p ++ "/"
  · left
    subst h
    have e : (p ++ "/").toList = p.toList ++ ['/'] := by simp
    rw [e, parent_snoc_slash]
  · exact .inr h

theorem parent_of_longer (a : Answers D F) :
    fact.«law(std.paths.parent_of_longer)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, Ty.substL, path_ty a.families, ofTy_text]
  rintro _ ⟨q, rfl⟩
  right
  rintro _ ⟨base, rfl⟩
  right
  rintro _ ⟨ending, rfl⟩
  right
  fair [parent_gives a, textOp2, lengthV, members?]
  by_cases h : q = base ++ ending ∧ '/' ∉ ending.toList
  · obtain ⟨rfl, he⟩ := h
    right
    have hcat : (base ++ ending).toList = base.toList ++ ending.toList := by simp
    refine ⟨by rw [hcat]; exact parent_longer_prefix he, ?_⟩
    by_cases hb : base = "" ∨ base = "/"
    · exact .inl hb
    · right
      simp only [not_or] at hb
      rw [hcat]
      have hlt := parent_longer_shorter (cs := base.toList) he (by simpa using hb.1) (by
        intro e; exact hb.2 (by rw [← String.ofList_toList (s := base), e]))
      exact_mod_cast hlt
  · left
    by_cases hq : q = base ++ ending
    · right
      exact cutC_one.2 (by grind)
    · exact .inl hq

/-! ### Every law -/

/-- What std says of functions no body gives, which nothing here shows. -/
def assumed : List String :=
  ["law(std.git.one_ref_per_branch)", "promise(std.git.branch_ref)"]

/-- Each law of std holds of every design where `Answers D F` gives std's functions and
families, as `answer` does, but for the laws assumed. One the goal `std.promises` lists is
never assumed. -/
theorem laws : ∀ f ∈ facts, (f.2.from_ ∈ assumed ∧ f.1 ∉ ask.«std.promises».shares) ∨
    ∀ D F ρ, Answers D F → f.2.Holds D F ρ := by
  simp only [facts, List.forall_mem_cons]
  exact ⟨.inr fun _ _ _ _ => joined_starts_with,
    .inr fun _ _ _ _ => unlike_lists_have_an_unlike_pair, .inl (by decide),
    .inr fun _ _ _ _ => abs_bounds, .inr fun _ _ _ _ => product_negatives,
    .inr fun _ _ _ _ => product_opposite, .inr fun _ _ _ _ => product_order,
    .inr fun _ _ _ _ => product_positive, .inr fun _ _ _ _ => quotient_order,
    .inr fun _ _ _ _ => quotient_share, .inr fun _ _ _ _ => quotient_sign,
    .inr fun _ _ _ a => base_is_one_step a, .inr fun _ _ _ a => empty_holds_itself_alone a,
    .inr fun _ _ _ a => join_ends_in_base a, .inr fun _ _ _ a => join_keeps_absolute a,
    .inr fun _ _ _ a => join_lies_under a, .inr fun _ _ _ a => parent_and_base_join a,
    .inr fun _ _ _ a => parent_ignores_trailing_slash a, .inr fun _ _ _ a => parent_is_shorter a,
    .inr fun _ _ _ a => parent_of_longer a,
    .inr fun _ _ _ a => under_descendant a, .inr fun _ _ _ a => under_empty a,
    .inr fun _ _ _ a => under_itself a, .inr fun _ _ _ a => under_passes_on a,
    .inr fun _ _ _ _ => inter_bounds,
    .inr fun _ _ _ _ => key_member, .inr fun _ _ _ _ => member_key, .inr fun _ _ _ _ => set_of_size,
    .inr fun _ _ _ _ => union_bounds, .inr fun _ _ _ _ => without_bounds,
    .inr fun _ _ _ a => read_stored a,
    .inr fun _ _ _ a => stored a, .inl (by decide),
    .inr fun _ _ _ a => reach a, .inr fun _ _ _ a => denominator a,
    .inr fun _ _ _ a => floor a, .inr fun _ _ _ a => dedupe a,
    .inr fun _ _ _ _ => entries, .inr fun _ _ _ a => ordered_union a,
    .inr fun _ _ _ a => rank a, .inr fun _ _ _ _ => values,
    .inr fun _ _ _ a => chars a, .inr fun _ _ _ _ => decimal,
    .inr fun _ _ _ a => hex_of a,
    .inr fun _ _ _ a => split a, by simp⟩

/-- The answer to each question of `std.json` is yes, so each rule it holds is shown. -/
theorem yes : design.Yes := by
  refine ⟨by simp [design], ?_⟩
  have given {q : Question} (a : q.asks = .always) (c : q.claim = .lit tt) : q.Yes design := by
    simp [Question.Yes, a, Question.Always, c, den_lit]
  simp only [design, List.forall_mem_cons]
  exact ⟨⟨by simp, given rfl rfl, by simp⟩, ⟨by simp, given rfl rfl, by simp⟩,
    ⟨by simp, path_of_is_plain_where_it_is_one_step, by simp⟩,
    ⟨by simp, lengthened_lies_in_the_same_folder, by simp⟩,
    ⟨by simp, folder_of_is_plain_too, by simp⟩,
    ⟨by simp, in_folder_lies_right_in_it, by simp⟩,
    ⟨by simp, opens_with_is_so_where_it_starts_with_it, by simp⟩,
    ⟨by simp, made_of_is_one_word_where_the_letters_are, by simp⟩,
    ⟨by simp, made_of_needs_no_trimming_where_the_letters_are_one_word, by simp⟩,
    ⟨by simp, listing_reads_as_its_parts_line_by_line, by simp⟩,
    ⟨by simp, decimal_is_written_in_digits, by simp⟩,
    ⟨by simp, line_over_adds_its_line, by simp⟩, by simp⟩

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
