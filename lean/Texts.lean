import FairCore
namespace FairCore

/-! ### Letters of a text -/

/-- A text holds a text of one letter where that is one of its letters. -/
theorem cutC_one {c : Char} {cs : List Char} : (cutC [c] cs).isSome = true ↔ c ∈ cs := by
  induction cs with
  | nil => simp [cutC]
  | cons d cs ih =>
    simp only [cutC]
    split
    · rename_i h
      simp_all [List.isPrefixOf]
    · rename_i h
      have h : c ≠ d := by simpa [List.isPrefixOf] using h
      simp [ih, h]

/-! ### Trimmed texts -/

theorem trimEndC_append {s x : List Char} (h : ∀ c, s.getLast? = some c → isSpace c = false)
    (hs : s ≠ []) : s <+: trimEndC (s ++ x) := by
  obtain ⟨d, r, e⟩ := List.exists_cons_of_ne_nil (mt List.reverse_eq_nil_iff.1 hs)
  have hd : isSpace d = false := h d (by rw [← List.head?_reverse, e]; rfl)
  have back : s = r.reverse ++ [d] := by rw [← List.reverse_reverse s, e]; simp
  unfold trimEndC
  rw [List.reverse_append, e, List.dropWhile_append]
  split
  · simp [hd, back]
  · rw [List.reverse_append, back]; simp

theorem trimStartC_len (cs : List Char) : (trimStartC cs).length ≤ cs.length :=
  (List.dropWhile_sublist _).length_le
theorem trimEndC_len (cs : List Char) : (trimEndC cs).length ≤ cs.length := by
  unfold trimEndC
  simpa using (List.dropWhile_sublist (l := cs.reverse) isSpace).length_le

/-- A text that trimming its end leaves as it is ends in no space. -/
theorem last_of_trimEnd {cs : List Char} (h : trimEndC cs = cs) :
    ∀ c, cs.getLast? = some c → isSpace c = false := by
  intro c hc
  rw [← List.head?_reverse] at hc
  unfold trimEndC at h
  have h := congrArg List.reverse h
  rw [List.reverse_reverse] at h
  cases e : cs.reverse with
  | nil => simp [e] at hc
  | cons d r =>
    rw [e] at h hc
    obtain rfl : d = c := by simpa using hc
    cases hs : isSpace d with
    | false => rfl
    | true =>
      have := (List.dropWhile_sublist (l := r) isSpace).length_le
      have h := congrArg List.length h
      simp [hs] at h
      omega

/-- A text that trimming leaves as it is begins with no space, and ends in none. -/
theorem ends_of_trim {cs : List Char} (h : trimEndC (trimStartC cs) = cs) :
    trimStartC cs = cs ∧ trimEndC cs = cs := by
  have h1 : trimStartC cs = cs := by
    refine (List.dropWhile_sublist _).eq_of_length_le ?_
    have := trimEndC_len (trimStartC cs)
    rw [h] at this; exact this
  exact ⟨h1, by rwa [h1] at h⟩

theorem trim_keeps_start {s t : List Char} (hs : s ≠ []) (h : trimEndC (trimStartC s) = s)
    (hp : s <+: t) : s <+: trimEndC (trimStartC t) := by
  obtain ⟨x, rfl⟩ := hp
  obtain ⟨h1, h2⟩ := ends_of_trim h
  obtain ⟨c, r, rfl⟩ := List.exists_cons_of_ne_nil hs
  have hc : isSpace c = false := by
    cases e : isSpace c with
    | false => rfl
    | true =>
      have := trimStartC_len r
      have h1 := congrArg List.length h1
      simp only [trimStartC, List.dropWhile_cons, e, ite_true, List.length_cons] at h1 this
      omega
  have : trimStartC (c :: r ++ x) = c :: r ++ x := by simp [trimStartC, hc]
  rw [this]
  exact trimEndC_append (last_of_trimEnd h2) hs

theorem trim_of_none {cs : List Char} (h : ∀ c ∈ cs, isSpace c = false) :
    trimEndC (trimStartC cs) = cs := by
  have go : ∀ ds : List Char, (∀ c ∈ ds, isSpace c = false) → ds.dropWhile isSpace = ds := by
    intro ds hd
    cases ds with
    | nil => rfl
    | cons d ds => simp [hd d (by simp)]
  unfold trimEndC trimStartC
  rw [go cs h, go cs.reverse (by simpa using h), List.reverse_reverse]

/-! ### Words -/

theorem words_flatten (cs : List Char) : (wordsC cs).flatten = cs.filter (fun c => !isSpace c) := by
  have keep : ∀ ls : List (List Char), (ls.filter (· ≠ [])).flatten = ls.flatten := by
    intro ls
    induction ls with
    | nil => rfl
    | cons l ls ih => cases l <;> simp_all
  unfold wordsC
  rw [keep]
  induction cs with
  | nil => rfl
  | cons c cs ih =>
    simp only [List.foldr_cons, List.filter_cons]
    cases e : isSpace c with
    | true => simpa using ih
    | false =>
      simp only [Bool.false_eq_true, ite_false, Bool.not_false, ite_true]
      split <;> simp_all

/-- A text that is its own one word holds no space. -/
theorem none_of_words {cs : List Char} (h : wordsC cs = [cs]) : ∀ c ∈ cs, isSpace c = false := by
  have := words_flatten cs
  rw [h] at this
  simp only [List.flatten_cons, List.flatten_nil, List.append_nil] at this
  intro c hc
  simpa using List.filter_eq_self.1 this.symm c hc

/-- A text of some letters and no space is its own one word. -/
theorem words_of_none {cs : List Char} (hn : cs ≠ []) (h : ∀ c ∈ cs, isSpace c = false) :
    wordsC cs = [cs] := by
  have go : ∀ ds : List Char, (∀ c ∈ ds, isSpace c = false) →
      ds.foldr (fun (c : Char) (acc : List (List Char)) =>
        if isSpace c then [] :: acc else match acc with
          | w :: ws => (c :: w) :: ws
          | [] => [[c]]) [[]] = [ds] := by
    intro ds hd
    induction ds with
    | nil => rfl
    | cons d ds ih =>
      rw [List.foldr_cons, ih (fun c hc => hd c (by simp [hc]))]
      simp [hd d (by simp)]
  have := go cs h
  unfold wordsC
  simp only [ne_eq] at *
  rw [show ([cs] : List (List Char)) = [cs].filter (· ≠ []) by simp [hn]]
  exact congrArg _ this

/-! ### Paths -/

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

/-! ### Lines -/

/-- The lines of a text that a line stands above. -/
theorem linesC_over {l b : List Char} (h : '\n' ∉ l) (hr : l.getLast? ≠ some '\r') :
    linesC (l ++ '\n' :: b) = l :: linesC b := by
  have ne := splitC_ne '\n' b
  unfold linesC
  rw [splitC_append, splitC_one h]
  obtain ⟨p, ps, e⟩ := List.exists_cons_of_ne_nil ne
  rw [e]
  have last : ([l] ++ p :: ps).getLast? = (p :: ps).getLast? := by simp
  have front : ([l] ++ p :: ps).dropLast = l :: (p :: ps).dropLast := by simp
  simp only [last, front, List.map_cons, ite_eq_right hr]
  cases (p :: ps).getLast? with
  | none => rfl
  | some w => cases w <;> rfl

/-- Lines strung on newlines are read back as those lines. -/
theorem linesC_join {ls : List (List Char)}
    (h : ∀ l ∈ ls, l ≠ [] ∧ '\n' ∉ l ∧ l.getLast? ≠ some '\r') : linesC (joinC ['\n'] ls) = ls := by
  induction ls with
  | nil => simp [joinC, linesC, splitC]
  | cons l ls ih =>
    have ⟨hn, hl, hr⟩ := h l (by simp)
    cases ls with
    | nil =>
      simp only [joinC, linesC, splitC_one hl]
      cases l with
      | nil => exact absurd rfl hn
      | cons c cs => simp
    | cons m ls =>
      have := ih (fun l hl => h l (by simp [hl]))
      have over : joinC ['\n'] (l :: m :: ls) = l ++ '\n' :: joinC ['\n'] (m :: ls) := by
        simp [joinC]
      rw [over, linesC_over hl hr, this]

/-! ### A text of its own in hex digits for each text -/

def digit (n : Nat) : Char := "0123456789abcdef".toList.getD (n % 16) '0'
/-- The number of a letter in eight hex digits, the last first. -/
def eight (n : Nat) : List Char := (List.range 8).map (fun i => digit (n / 16 ^ i))
def hexOf (t : List Char) : List Char := t.flatMap (fun c => eight c.toNat)

theorem digit_mem (n : Nat) : digit n ∈ "0123456789abcdef".toList := by
  have all : ∀ a : Fin 16, "0123456789abcdef".toList.getD a.1 '0' ∈ "0123456789abcdef".toList := by
    decide
  exact all ⟨_, Nat.mod_lt _ (by decide)⟩

theorem digit_inj {m n : Nat} (h : digit m = digit n) : m % 16 = n % 16 := by
  have hm : m % 16 < 16 := Nat.mod_lt _ (by decide)
  have hn : n % 16 < 16 := Nat.mod_lt _ (by decide)
  have all : ∀ a b : Fin 16, "0123456789abcdef".toList.getD a.1 '0' =
      "0123456789abcdef".toList.getD b.1 '0' → a = b := by decide
  exact congrArg Fin.val (all ⟨_, hm⟩ ⟨_, hn⟩ h)

theorem eight_inj {m n : Nat} (hm : m < 16 ^ 8) (hn : n < 16 ^ 8) (h : eight m = eight n) :
    m = n := by
  simp only [eight, List.range, List.range.loop, List.map_cons, List.map_nil, List.cons.injEq,
    and_true] at h
  obtain ⟨h0, h1, h2, h3, h4, h5, h6, h7⟩ := h
  have h0 := digit_inj h0; have h1 := digit_inj h1; have h2 := digit_inj h2
  have h3 := digit_inj h3; have h4 := digit_inj h4; have h5 := digit_inj h5
  have h6 := digit_inj h6; have h7 := digit_inj h7
  simp only [Nat.reducePow, Nat.div_one] at *
  omega

theorem char_small (c : Char) : c.toNat < 16 ^ 8 := by
  have := c.valid
  simp only [UInt32.isValidChar, Nat.isValidChar] at this
  show c.val.toNat < _
  omega

theorem hexOf_inj {s t : List Char} (h : hexOf s = hexOf t) : s = t := by
  have len : ∀ n, (eight n).length = 8 := by simp [eight]
  induction s generalizing t with
  | nil =>
    cases t with
    | nil => rfl
    | cons d t =>
      have := congrArg List.length h
      simp only [hexOf, List.flatMap_nil, List.flatMap_cons, List.length_nil, List.length_append,
        len] at this
      omega
  | cons c s ih =>
    cases t with
    | nil =>
      have := congrArg List.length h
      simp only [hexOf, List.flatMap_nil, List.flatMap_cons, List.length_nil, List.length_append,
        len] at this
      omega
    | cons d t =>
      simp only [hexOf, List.flatMap_cons] at h
      have ⟨h1, h2⟩ := List.append_inj h (by simp [len])
      have := eight_inj (char_small c) (char_small d) h1
      rw [ih h2, Char.toNat_inj.1 this]

/-- Both rules of `hex_of` hold of one function. -/
theorem hex_of_has_an_answer : ∃ f : List Char → List Char,
    (∀ t, ∀ c ∈ f t, c ∈ "0123456789abcdef".toList) ∧ ∀ s t, f s = f t → s = t := by
  refine ⟨hexOf, fun t c hc => ?_, fun s t => hexOf_inj⟩
  simp only [hexOf, List.mem_flatMap, eight, List.mem_map] at hc
  obtain ⟨_, _, _, _, rfl⟩ := hc
  exact digit_mem _

end FairCore
