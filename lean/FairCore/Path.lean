import FairCore.Prim
/-!
What the operations on paths give, as statements about lists of characters.
-/

namespace FairCore

/-! ### Slashes at the end -/

theorem dropSlashes_append (cs : List Char) :
    ∃ n, cs = dropSlashes cs ++ List.replicate n '/' := by
  refine ⟨(cs.reverse.takeWhile (· = '/')).length, ?_⟩
  have h := List.takeWhile_append_dropWhile (p := fun c : Char => decide (c = '/')) (l := cs.reverse)
  have t : cs.reverse.takeWhile (fun c : Char => decide (c = '/'))
      = List.replicate (cs.reverse.takeWhile (fun c : Char => decide (c = '/'))).length '/' := by
    refine List.eq_replicate_iff.2 ⟨rfl, fun b hb => ?_⟩
    simpa using List.all_eq_true.1 List.all_takeWhile b hb
  have := congrArg List.reverse h
  rw [List.reverse_append, List.reverse_reverse, t, List.reverse_replicate] at this
  simpa [dropSlashes] using this.symm

theorem dropSlashes_of {cs : List Char} (h : cs.getLast? ≠ some '/') : dropSlashes cs = cs := by
  unfold dropSlashes
  cases e : cs.reverse with
  | nil => simp_all
  | cons c r =>
    have hc : c ≠ '/' := by
      rintro rfl
      apply h
      rw [← List.head?_reverse, e]; rfl
    rw [List.dropWhile_cons_of_neg (by simpa using hc), ← e, List.reverse_reverse]

theorem head_dropSlashes {cs : List Char} (h : dropSlashes cs ≠ []) :
    (dropSlashes cs).head? = cs.head? := by
  obtain ⟨n, e⟩ := dropSlashes_append cs
  cases h' : dropSlashes cs with
  | nil => exact absurd h' h
  | cons c r => rw [h'] at e; rw [e]; simp

theorem head_of_slashes {cs : List Char} (h : dropSlashes cs = []) (hc : cs ≠ []) :
    cs.head? = some '/' := by
  obtain ⟨n, e⟩ := dropSlashes_append cs
  rw [h, List.nil_append] at e
  cases n with
  | zero => exact absurd e hc
  | succ n => rw [e]; rfl

/-! ### Under -/

/-- Whether the steps of `p` start with those of `q`. -/
theorem underC_iff {p q : List Char} : underC p q = true ↔
    (q = [] ∧ p = []) ∨ (q ≠ [] ∧ dropSlashes q = [] ∧ p.head? = some '/') ∨
    (dropSlashes q ≠ [] ∧ ∃ t, dropSlashes p = dropSlashes q ++ t ∧ (t = [] ∨ t.head? = some '/')) := by
  unfold underC
  split
  · rename_i h; subst h
    have : dropSlashes [] = [] := rfl
    simp [this]
  · rename_i h
    split
    · rename_i h'; simp [h, h']
    · rename_i h'
      simp only [Bool.and_eq_true, List.isPrefixOf_iff_prefix, h, h', false_and, and_false, false_or,
        ne_eq, not_false_eq_true, true_and]
      constructor
      · rintro ⟨⟨t, e⟩, hd⟩
        refine ⟨t, e.symm, ?_⟩
        rw [← e, List.drop_left] at hd
        cases t <;> simp_all
      · rintro ⟨t, e, ht⟩
        refine ⟨⟨t, e.symm⟩, ?_⟩
        rw [e, List.drop_left]
        cases t <;> simp_all

theorem under_refl (p : List Char) : underC p p = true := by
  rw [underC_iff]
  by_cases h : p = []
  · exact .inl ⟨h, h⟩
  · by_cases h' : dropSlashes p = []
    · exact .inr (.inl ⟨h, h', head_of_slashes h' h⟩)
    · exact .inr (.inr ⟨h', [], by simp, .inl rfl⟩)

theorem under_trans {p q r : List Char} (h1 : underC p q = true) (h2 : underC q r = true) :
    underC p r = true := by
  have nil : dropSlashes [] = [] := rfl
  rw [underC_iff] at h1 h2 ⊢
  rcases h2 with ⟨rfl, rfl⟩ | ⟨hr, hr', hq⟩ | ⟨hr, t, e, ht⟩
  · simpa [nil] using h1
  · refine .inr (.inl ⟨hr, hr', ?_⟩)
    rcases h1 with ⟨rfl, _⟩ | ⟨_, _, hp⟩ | ⟨hq', u, e, _⟩
    · simp at hq
    · exact hp
    · have hp' : dropSlashes p ≠ [] := by rw [e]; simp [hq']
      rw [← head_dropSlashes hp', e, List.head?_append, head_dropSlashes hq', hq]; rfl
  · refine .inr (.inr ⟨hr, ?_⟩)
    have hq' : dropSlashes q ≠ [] := by rw [e]; simp [hr]
    rcases h1 with ⟨rfl, _⟩ | ⟨_, h, _⟩ | ⟨_, u, e', hu⟩
    · exact absurd nil hq'
    · exact absurd h hq'
    · refine ⟨t ++ u, by rw [e', e, List.append_assoc], ?_⟩
      cases t with
      | nil => simpa using hu
      | cons c t => simpa using ht

/-! ### Cuts at the last of a mark -/

theorem rcutC_none {sep : Char} {cs : List Char} (h : sep ∉ cs) : rcutC sep cs = none := by
  have hc : ∀ x ∈ cs.reverse, decide (x ≠ sep) = true := by
    intro x hx
    simp only [decide_eq_true_eq]
    rintro rfl; exact h (List.mem_reverse.1 hx)
  have : cs.reverse.dropWhile (fun c => decide (c ≠ sep)) = [] := by
    simpa using List.dropWhile_append_of_pos (l₂ := []) hc
  simp only [rcutC, this]

theorem rcutC_some {sep : Char} {a b : List Char} (h : sep ∉ b) :
    rcutC sep (a ++ sep :: b) = some (a, b) := by
  have hb : ∀ x ∈ b.reverse, decide (x ≠ sep) = true := by
    intro x hx
    simp only [decide_eq_true_eq]
    rintro rfl; exact h (List.mem_reverse.1 hx)
  have e : (a ++ sep :: b).reverse = b.reverse ++ sep :: a.reverse := by simp
  have t : (b.reverse ++ sep :: a.reverse).takeWhile (fun c => decide (c ≠ sep)) = b.reverse := by
    rw [List.takeWhile_append_of_pos hb]; simp
  have d : (b.reverse ++ sep :: a.reverse).dropWhile (fun c => decide (c ≠ sep)) = sep :: a.reverse := by
    rw [List.dropWhile_append_of_pos hb]; simp
  simp only [rcutC, e, t, d, List.reverse_reverse]

/-- A list either has no `sep` or is cut at its last. -/
theorem cut_last (sep : Char) (cs : List Char) :
    sep ∉ cs ∨ ∃ a b, cs = a ++ sep :: b ∧ sep ∉ b := by
  induction cs with
  | nil => simp
  | cons c cs ih =>
    rcases ih with h | ⟨a, b, rfl, h⟩
    · by_cases e : c = sep
      · subst e; exact .inr ⟨[], cs, rfl, h⟩
      · exact .inl (by simp [h, Ne.symm e])
    · exact .inr ⟨c :: a, b, rfl, h⟩

/-! ### Steps -/

theorem splitC_append (sep : Char) (a b : List Char) :
    splitC sep (a ++ sep :: b) = splitC sep a ++ splitC sep b := by
  induction a with
  | nil => simp [splitC]
  | cons c a ih =>
    simp only [List.cons_append, splitC]
    split
    · rw [ih]; rfl
    · rw [ih]
      cases h : splitC sep a with
      | nil => cases a <;> simp [splitC] at h <;> (split at h <;> try split at h) <;> simp at h
      | cons p ps => rfl

theorem splitC_ne (sep : Char) (a : List Char) : splitC sep a ≠ [] := by
  cases a with
  | nil => simp [splitC]
  | cons c a =>
    simp only [splitC]
    split
    · simp
    · split <;> simp

theorem splitC_one {sep : Char} {a : List Char} (h : sep ∉ a) : splitC sep a = [a] := by
  induction a with
  | nil => rfl
  | cons c a ih =>
    simp only [List.mem_cons, not_or] at h
    simp [splitC, Ne.symm h.1, ih h.2]

/-- That each step of a path is a name, and none starts with a dot. -/
def Plain (cs : List Char) : Prop := ∀ p ∈ splitC '/' cs, p ≠ [] ∧ p.head? ≠ some '.'

theorem Plain.of_append {a b : List Char} (h : Plain (a ++ '/' :: b)) : Plain a ∧ Plain b := by
  unfold Plain at h ⊢
  rw [splitC_append] at h
  exact ⟨fun p hp => h p (List.mem_append_left _ hp), fun p hp => h p (List.mem_append_right _ hp)⟩

theorem not_plain_nil : ¬ Plain [] := by
  intro h; exact (h [] (by simp [splitC])).1 rfl

theorem Plain.ne {cs : List Char} (h : Plain cs) : cs ≠ [] := by
  rintro rfl; exact not_plain_nil h

theorem Plain.last {cs : List Char} (h : Plain cs) : cs.getLast? ≠ some '/' := by
  intro e
  obtain ⟨a, rfl⟩ := List.getLast?_eq_some_iff.1 e
  exact not_plain_nil h.of_append.2

theorem Plain.head {cs : List Char} (h : Plain cs) : cs.head? ≠ some '/' := by
  intro e
  cases cs with
  | nil => simp at e
  | cons c cs =>
    simp only [List.head?_cons, Option.some.injEq] at e; subst e
    exact not_plain_nil (Plain.of_append (a := []) (by simpa using h)).1

theorem Plain.dropSlashes {cs : List Char} (h : Plain cs) : dropSlashes cs = cs :=
  dropSlashes_of h.last

/-- One step that is a name is not the step up. -/
theorem Plain.not_up {b : List Char} (h : Plain b) (hb : '/' ∉ b) : b ≠ ['.', '.'] := by
  rintro rfl
  exact (h ['.', '.'] (by rw [splitC_one hb]; simp)).2 rfl

/-- The last step of a path, of its own cut. -/
theorem lastStep_cut {a b : List Char} (hb : '/' ∉ b) (hn : b ≠ []) :
    lastStep (a ++ '/' :: b) = if b = ['.', '.'] then [] else b := by
  have hl : (a ++ '/' :: b).getLast? ≠ some '/' := by
    intro e
    have : b.getLast? = some '/' := by
      cases b with
      | nil => exact absurd rfl hn
      | cons c b => simpa [List.getLast?_append, List.getLast?_cons_cons] using e
    exact hb (List.mem_of_getLast? this)
  simp only [lastStep, dropSlashes_of hl, rcutC_some hb]

theorem lastStep_one {b : List Char} (hb : '/' ∉ b) :
    lastStep b = if b = ['.', '.'] then [] else b := by
  have hl : b.getLast? ≠ some '/' := fun e => hb (List.mem_of_getLast? e)
  simp only [lastStep, dropSlashes_of hl, rcutC_none hb]

theorem slash_lastStep (cs : List Char) : '/' ∉ lastStep cs := by
  rcases cut_last '/' (dropSlashes cs) with h | ⟨a, b, e, h⟩
  · simp only [lastStep, rcutC_none h]; split <;> simp [h]
  · simp only [lastStep, e, rcutC_some h]; split <;> simp [h]

theorem parent_of_one {b : List Char} (hb : '/' ∉ b) : parentC b = [] := by
  have hl : b.getLast? ≠ some '/' := fun e => hb (List.mem_of_getLast? e)
  simp only [parentC, dropSlashes_of hl, rcutC_none hb]

theorem parent_lastStep (cs : List Char) : parentC (lastStep cs) = [] :=
  parent_of_one (slash_lastStep cs)

/-! ### Joins -/

theorem joinPathC_of {p q : List Char} (hq : q.head? ≠ some '/') (hp : p ≠ []) :
    joinPathC p q = dropSlashes p ++ '/' :: q := by
  simp [joinPathC, hq, hp]

theorem join_parent_lastStep {p : List Char} (h : Plain p) :
    joinPathC (parentC p) (lastStep p) = p := by
  rcases cut_last '/' p with hp | ⟨a, b, rfl, hb⟩
  · rw [parent_of_one hp, lastStep_one hp, ite_eq_right (h.not_up hp)]
    simp [joinPathC]
  · have hs := h.of_append
    have ha : parentC (a ++ '/' :: b) = a := by
      simp only [parentC, h.dropSlashes, rcutC_some hb]
      cases a with
      | nil => exact absurd rfl hs.1.ne
      | cons => rfl
    rw [ha, lastStep_cut hb hs.2.ne, ite_eq_right (hs.2.not_up hb), joinPathC_of hs.2.head hs.1.ne,
      hs.1.dropSlashes]

theorem lastStep_join {p q : List Char} (h : Plain q) :
    lastStep (joinPathC p q) = lastStep q := by
  by_cases hp : p = []
  · simp [joinPathC, hp]
  · rw [joinPathC_of h.head hp]
    rcases cut_last '/' q with hq | ⟨a, b, rfl, hb⟩
    · rw [lastStep_cut hq h.ne, lastStep_one hq]
    · have hs := h.of_append
      rw [show dropSlashes p ++ '/' :: (a ++ '/' :: b) = (dropSlashes p ++ '/' :: a) ++ '/' :: b by simp,
        lastStep_cut hb hs.2.ne, lastStep_cut hb hs.2.ne]

theorem under_join {p q : List Char} (hp : p ≠ []) (h : Plain q) :
    underC (joinPathC p q) p = true := by
  rw [joinPathC_of h.head hp, underC_iff]
  have hl : (dropSlashes p ++ '/' :: q).getLast? ≠ some '/' := by
    intro e
    apply h.last
    cases q with
    | nil => exact absurd rfl h.ne
    | cons c b => simpa [List.getLast?_append, List.getLast?_cons_cons] using e
  by_cases h' : dropSlashes p = []
  · exact .inr (.inl ⟨hp, h', by simp [h']⟩)
  · exact .inr (.inr ⟨h', '/' :: q, dropSlashes_of hl, .inr rfl⟩)

/-- What `plain` says of the characters of a path. -/
theorem plain_iff {q : String} :
    (∃ x, x ∈ splitC '/' q.toList ∧ (¬x = [] → x.head? = some '.')) ↔ ¬ Plain q.toList := by
  unfold Plain; grind

/-! ### Folders and names -/

theorem parent_cut {x b : List Char} (hb : '/' ∉ b) (hn : b ≠ []) :
    parentC (x ++ '/' :: b) = if x = [] then ['/'] else x := by
  have h : dropSlashes (x ++ '/' :: b) = x ++ '/' :: b := by
    apply dropSlashes_of
    obtain ⟨c, r, rfl⟩ := List.exists_cons_of_ne_nil hn
    rw [List.getLast?_append]
    simp only [List.getLast?_cons_cons]
    intro e
    have := List.mem_of_getLast? (l := c :: r) (a := '/') (by
      cases h : (c :: r).getLast? with
      | none => simp at h
      | some d => simpa [h] using e)
    exact hb this
  unfold parentC
  rw [h, rcutC_some hb]
  cases x <;> simp

/-- A name made longer by what holds no step keeps the folder it lies in. -/
theorem parent_longer {p e : List Char} (he : '/' ∉ e) (hb : lastStep p ≠ [])
    (hj : joinPathC (parentC p) (lastStep p) = p) : parentC (p ++ e) = parentC p := by
  have hs := slash_lastStep p
  by_cases ha : parentC p = []
  · rw [ha, joinPathC] at hj
    simp only [or_true, ite_true] at hj
    rw [ha, parent_of_one]
    rw [← hj]; simp [hs, he]
  · rw [joinPathC_of (fun h => hs (List.mem_of_head? h)) ha] at hj
    generalize dropSlashes (parentC p) = x at hj
    generalize lastStep p = b at *
    subst hj
    rw [List.append_assoc, List.cons_append, parent_cut hs hb,
      parent_cut (by simp [hs, he]) (by simp [hb])]

theorem parent_plain {p : List Char} (h : Plain p) (hn : parentC p ≠ []) : Plain (parentC p) := by
  rcases cut_last '/' p with hs | ⟨a, b, rfl, hb⟩
  · exact absurd (parent_of_one hs) hn
  · have ⟨pa, pb⟩ := h.of_append
    rw [parent_cut hb pb.ne, ite_eq_right pa.ne]; exact pa

theorem one_step {n : List Char} (h : Plain n) (hp : parentC n = []) : '/' ∉ n := by
  rcases cut_last '/' n with hs | ⟨a, b, rfl, hb⟩
  · exact hs
  · have ⟨pa, pb⟩ := h.of_append
    rw [parent_cut hb pb.ne, ite_eq_right pa.ne] at hp
    exact absurd hp pa.ne

theorem lies_in {f n : List Char} (hf : Plain f) (hn : Plain n) (hp : parentC n = []) :
    parentC (joinPathC f n) = f ∧ lastStep (joinPathC f n) = n := by
  have hs := one_step hn hp
  refine ⟨?_, ?_⟩
  · rw [joinPathC_of hn.head hf.ne, hf.dropSlashes, parent_cut hs hn.ne, ite_eq_right hf.ne]
  · rw [lastStep_join hn, lastStep_one hs]
    simp [hn.not_up hs]

theorem plain_one {t : List Char} (hn : t ≠ []) (hs : '/' ∉ t) (hd : t.head? ≠ some '.') :
    Plain t := by
  intro p hp
  rw [splitC_one hs] at hp
  obtain rfl := List.mem_singleton.1 hp
  exact ⟨hn, hd⟩

theorem under_nil_left {q : List Char} : underC [] q = true ↔ q = [] := by
  rw [underC_iff]
  have nil : dropSlashes [] = [] := rfl
  by_cases h : q = []
  · simp [h, nil]
  · simp only [h, false_and, false_or, List.head?_nil, reduceCtorEq, and_false, nil, iff_false]
    rintro ⟨hq, t, e, -⟩
    have : (dropSlashes q ++ t).length = 0 := by rw [← e]; rfl
    simp only [List.length_append, Nat.add_eq_zero_iff, List.length_eq_zero_iff] at this
    exact hq this.1

theorem under_nil_right {p : List Char} : underC p [] = true ↔ p = [] := by
  simp [underC]

theorem parent_snoc_slash (cs : List Char) : parentC (cs ++ ['/']) = parentC cs := by
  have h : dropSlashes (cs ++ ['/']) = dropSlashes cs := by simp [dropSlashes]
  simp only [parentC, h]

theorem parent_shorter {cs : List Char} (h0 : cs ≠ []) (h1 : cs ≠ ['/']) :
    (parentC cs).length < cs.length := by
  obtain ⟨n, e⟩ := dropSlashes_append cs
  have hlen : (dropSlashes cs).length + n = cs.length := by
    have := congrArg List.length e; simpa using this.symm
  rcases cut_last '/' (dropSlashes cs) with hs | ⟨a, b, hab, hb⟩
  · simp only [parentC, rcutC_none hs, List.length_nil]
    cases cs with
    | nil => exact absurd rfl h0
    | cons _ _ => simp
  · simp only [parentC, hab, rcutC_some hb]
    have hd : a.length + 1 + b.length = (dropSlashes cs).length := by
      have := congrArg List.length hab; simp at this; omega
    cases a with
    | nil =>
      cases b with
      | nil =>
        cases n with
        | zero => simp [hab] at e; exact absurd e h1
        | succ n => simp at hlen hd ⊢; omega
      | cons _ _ => simp at hlen hd ⊢; omega
    | cons _ _ => simp at hlen hd ⊢; omega

theorem parent_prefix (cs : List Char) : (parentC cs).IsPrefix cs := by
  obtain ⟨n, e⟩ := dropSlashes_append cs
  rcases cut_last '/' (dropSlashes cs) with hs | ⟨a, b, hab, hb⟩
  · simp only [parentC, rcutC_none hs]; exact List.nil_prefix
  · simp only [parentC, hab, rcutC_some hb]
    cases a with
    | nil =>
      refine ⟨b ++ List.replicate n '/', ?_⟩
      simpa [hab] using e.symm
    | cons c a =>
      refine ⟨'/' :: b ++ List.replicate n '/', ?_⟩
      simpa [hab, List.append_assoc] using e.symm

theorem parent_longer_prefix {cs e : List Char} (he : '/' ∉ e) :
    (parentC (cs ++ e)).IsPrefix cs := by
  cases e with
  | nil => simpa using parent_prefix cs
  | cons c r =>
    rcases cut_last '/' cs with hs | ⟨a, b, rfl, hb⟩
    · rw [parent_of_one (by simp [hs, he])]; exact List.nil_prefix
    · rw [List.append_assoc, List.cons_append, parent_cut (by simp [hb, he]) (by simp)]
      cases a with
      | nil => exact ⟨b, by simp⟩
      | cons _ _ => exact ⟨'/' :: b, by simp⟩

theorem parent_longer_shorter {cs e : List Char} (he : '/' ∉ e)
    (h0 : cs ≠ []) (h1 : cs ≠ ['/']) : (parentC (cs ++ e)).length < cs.length := by
  cases e with
  | nil => simpa using parent_shorter h0 h1
  | cons c r =>
    rcases cut_last '/' cs with hs | ⟨a, b, rfl, hb⟩
    · rw [parent_of_one (by simp [hs, he]), List.length_nil]
      cases cs with
      | nil => exact absurd rfl h0
      | cons _ _ => simp
    · rw [List.append_assoc, List.cons_append, parent_cut (by simp [hb, he]) (by simp)]
      cases a with
      | nil =>
        cases b with
        | nil => exact absurd rfl h1
        | cons _ _ => simp
      | cons _ _ => simp

end FairCore
