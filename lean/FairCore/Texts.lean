import FairCore.Path
/-!
What is true of texts, read as lists of characters.
-/

namespace FairCore

theorem ofList_eq {s : String} {cs : List Char} : String.ofList cs = s ↔ cs = s.toList := by
  constructor
  · rintro rfl; simp
  · rintro rfl; simp

/-! ### Trimmed texts -/

theorem trimStartC_len (cs : List Char) : (trimStartC cs).length ≤ cs.length :=
  (List.dropWhile_sublist _).length_le

theorem trimEndC_len (cs : List Char) : (trimEndC cs).length ≤ cs.length := by
  unfold trimEndC
  simpa using (List.dropWhile_sublist (l := cs.reverse) isSpace).length_le

/-- Trimming the end of a longer text stops at a start of it that ends in no space. -/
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

/-- A start that trimming leaves as it is stays the start of a trimmed text. -/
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

/-! ### Texts cut and joined -/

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

/-- A character that a text does not have is not found in it. -/
theorem cutC_absent {d : Char} {cs : List Char} (h : d ∉ cs) : cutC [d] cs = none := by
  simpa using mt cutC_one.1 h

theorem joinC_cons (sep l : List Char) {ls : List (List Char)} (h : ls ≠ []) :
    joinC sep (l :: ls) = l ++ sep ++ joinC sep ls := by
  cases ls <;> simp_all [joinC]

theorem joinC_chars (cs : List Char) : joinC [] (cs.map fun c => [c]) = cs := by
  induction cs with
  | nil => rfl
  | cons c cs ih =>
    cases cs with
    | nil => rfl
    | cons d ds =>
      rw [List.map_cons, joinC_cons _ _ (by simp), ih]; simp

theorem cutC_join {sep cs a b : List Char} (h : cutC sep cs = some (a, b)) : a ++ sep ++ b = cs := by
  induction cs generalizing a b with
  | nil => simp only [cutC] at h; split at h <;> simp_all
  | cons c cs ih =>
    simp only [cutC] at h
    split at h
    · rename_i p
      obtain ⟨t, e⟩ := List.isPrefixOf_iff_prefix.1 p
      simp only [Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      simp [← e]
    · cases e : cutC sep cs with
      | none => simp [e] at h
      | some r =>
        simp only [e, Option.map_some, Option.some.injEq, Prod.mk.injEq] at h
        obtain ⟨rfl, rfl⟩ := h
        simp [← ih e]

/-- Nothing before the first `sep` holds it. -/
theorem cutC_first {sep cs a b : List Char} (hs : sep ≠ []) (h : cutC sep cs = some (a, b)) :
    cutC sep a = none := by
  induction cs generalizing a b with
  | nil => simp [cutC, hs] at h
  | cons c cs ih =>
    have j := cutC_join h
    simp only [cutC] at h
    split at h
    · simp only [Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      simp [cutC, hs]
    · rename_i p
      cases e : cutC sep cs with
      | none => simp [e] at h
      | some r =>
        simp only [e, Option.map_some, Option.some.injEq, Prod.mk.injEq] at h
        obtain ⟨rfl, rfl⟩ := h
        have q : ¬ sep.isPrefixOf (c :: r.1) = true := by
          intro q
          apply p
          rw [List.isPrefixOf_iff_prefix] at q ⊢
          rw [← j]
          exact q.trans (by simp [List.append_assoc])
        simp [cutC, q, ih e]

theorem partsC_ne {sep cs : List Char} {n : Nat} : partsC sep n cs ≠ [] := by
  cases n with
  | zero => simp [partsC]
  | succ n => simp only [partsC]; split <;> simp

theorem joinC_parts (sep : List Char) (n : Nat) (cs : List Char) : joinC sep (partsC sep n cs) = cs := by
  induction n generalizing cs with
  | zero => rfl
  | succ n ih =>
    simp only [partsC]
    split
    · rename_i e
      rw [joinC_cons _ _ partsC_ne, ih, cutC_join e]
    · rfl

theorem cutC_shorter {sep cs a b : List Char} (hs : sep ≠ []) (h : cutC sep cs = some (a, b)) :
    b.length < cs.length := by
  have := congrArg List.length (cutC_join h)
  have := List.length_pos_iff.2 hs
  simp at *; omega

/-- More cuts than there are characters change nothing. -/
theorem partsC_enough {sep : List Char} (hs : sep ≠ []) {n m : Nat} {cs : List Char}
    (hn : cs.length ≤ n) (hm : cs.length ≤ m) : partsC sep n cs = partsC sep m cs := by
  induction n generalizing m cs with
  | zero =>
    have : cs = [] := List.length_eq_zero_iff.1 (by omega)
    subst this
    cases m <;> simp [partsC, cutC, hs]
  | succ n ih =>
    cases m with
    | zero =>
      have : cs = [] := List.length_eq_zero_iff.1 (by omega)
      subst this
      simp [partsC, cutC, hs]
    | succ m =>
      simp only [partsC]
      split
      · rename_i e
        have := cutC_shorter hs e
        rw [ih (m := m) (by omega) (by omega)]
      · rfl

theorem partsC_free {sep : List Char} (hs : sep ≠ []) {n : Nat} {cs p : List Char}
    (hn : cs.length ≤ n) (h : p ∈ partsC sep n cs) : cutC sep p = none := by
  induction n generalizing cs with
  | zero =>
    have : cs = [] := List.length_eq_zero_iff.1 (by omega)
    subst this
    simp only [partsC, List.mem_singleton] at h
    subst h; simp [cutC, hs]
  | succ n ih =>
    simp only [partsC] at h
    split at h
    · rename_i e
      have := cutC_shorter hs e
      rcases List.mem_cons.1 h with rfl | h
      · exact cutC_first hs e
      · exact ih (by omega) h
    · rename_i e
      simp only [List.mem_singleton] at h
      subst h; exact e

/-- How a split goes on after its first cut. -/
theorem partsC_step {sep : List Char} (hs : sep ≠ []) (cs : List Char) :
    partsC sep cs.length cs = match cutC sep cs with
      | some (a, b) => a :: partsC sep b.length b
      | none => [cs] := by
  cases cs with
  | nil => simp [partsC, cutC, hs]
  | cons c cs =>
    simp only [List.length_cons, partsC]
    split
    · rename_i e
      have := cutC_shorter hs e
      simp only [List.length_cons] at this
      rw [partsC_enough hs (n := cs.length) (Nat.le_of_lt_succ this) (Nat.le_refl _), e]
    · rename_i e; rw [e]

/-! ### Whole numbers written and read back -/

theorem digit_cases {c : Char} : c.isDigit = true ↔ c = '0' ∨ c = '1' ∨ c = '2' ∨ c = '3' ∨
    c = '4' ∨ c = '5' ∨ c = '6' ∨ c = '7' ∨ c = '8' ∨ c = '9' := by
  refine ⟨fun h => ?_, by
    rintro (rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl) <;> rfl⟩
  have each : ∀ n, 48 ≤ n → n ≤ 57 → Char.ofNat n = '0' ∨ Char.ofNat n = '1' ∨ Char.ofNat n = '2' ∨
      Char.ofNat n = '3' ∨ Char.ofNat n = '4' ∨ Char.ofNat n = '5' ∨ Char.ofNat n = '6' ∨
      Char.ofNat n = '7' ∨ Char.ofNat n = '8' ∨ Char.ofNat n = '9' := by
    intro n h1 h2
    obtain rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl : n = 48 ∨ n = 49 ∨ n = 50 ∨
      n = 51 ∨ n = 52 ∨ n = 53 ∨ n = 54 ∨ n = 55 ∨ n = 56 ∨ n = 57 := by omega
    all_goals simp
  simp only [Char.isDigit, ge_iff_le, Bool.and_eq_true, decide_eq_true_eq] at h
  simpa using each c.toNat h.1 h.2

/-- A whole number from 0 up is written in at least one character, and each is a digit. -/
theorem decimal_digits {n : Int} (h : 0 ≤ n) :
    n.repr.toList ≠ [] ∧ ∀ c ∈ n.repr.toList, c.isDigit = true := by
  have e : n.repr.toList = Nat.toDigits 10 n.toNat := by
    rw [Int.repr_eq_ite]; simp [h, Nat.toList_repr]
  rw [e]
  exact ⟨Nat.toDigits_ne_nil, fun _ m => Nat.isDigit_of_mem_toDigits (by decide) (by decide) m⟩

theorem takeWhile_all {p : Char → Bool} {cs : List Char} (h : ∀ c ∈ cs, p c = true) :
    cs.takeWhile p = cs ∧ cs.dropWhile p = [] := by
  induction cs <;> simp_all

/-- The digits of a count, read back. -/
theorem digits_back {cs : List Char} (h0 : cs ≠ []) (h : ∀ c ∈ cs, c.isDigit = true) :
    digits? cs = some (Nat.ofDigitChars 10 cs 0) := by
  rw [digits?, ite_eq_right (by simp [h0]; exact h), Nat.ofDigitChars_eq_foldl]
  congr 2
  funext n c
  have : '0'.toNat = 48 := rfl
  rw [this, Nat.mul_comm]

theorem digit_not {c d : Char} (h : c.isDigit = true) (hd : d.isDigit = false) : c ≠ d := by
  rintro rfl; simp [h] at hd

theorem parse_digits {cs : List Char} (h0 : cs ≠ []) (h : ∀ c ∈ cs, c.isDigit = true) (neg : Bool) :
    parseDecimalC (if neg then '-' :: cs else cs) =
      some (if neg then -(Nat.ofDigitChars 10 cs 0 : Rat) else (Nat.ofDigitChars 10 cs 0 : Rat)) := by
  have s : signed (if neg then '-' :: cs else cs) = (neg, cs) := by
    cases neg with
    | true => rfl
    | false =>
      cases cs with
      | nil => rfl
      | cons c cs =>
        have hc := h c (by simp)
        have a := digit_not (d := '-') hc rfl
        have b := digit_not (d := '+') hc rfl
        simp only [Bool.false_eq_true, ite_false]
        unfold signed
        split <;> simp_all
  have e : ∀ c ∈ cs, (c ≠ 'e' && c ≠ 'E') = true := fun c hc => by
    have := digit_not (d := 'e') (h c hc) rfl
    have := digit_not (d := 'E') (h c hc) rfl
    simp [*]
  have p : ∀ c ∈ cs, (decide (c ≠ '.')) = true := fun c hc => by
    have := digit_not (d := '.') (h c hc) rfl
    simp [*]
  obtain ⟨t1, d1⟩ := takeWhile_all e
  obtain ⟨t2, d2⟩ := takeWhile_all p
  unfold parseDecimalC
  simp only [s, t1, d1, t2, d2]
  have z (q : Rat) : q + 0 / 1 = q := by grind
  simp [h0, digits_back h0 h, z]

/-- A text that reads as a number, has no dot and no exponent, and starts with a digit is
all digits. -/
theorem digits_of_read {cs : List Char} {q : Rat} (h : parseDecimalC cs = some q)
    (no : '.' ∉ cs ∧ 'e' ∉ cs ∧ 'E' ∉ cs) (first : ∃ c ∈ cs.head?, c.isDigit = true) :
    ∀ c ∈ cs, c.isDigit = true := by
  obtain ⟨c, hc, d⟩ := first
  obtain ⟨cs, rfl⟩ : ∃ r, cs = c :: r := by cases cs <;> simp_all
  have s : signed (c :: cs) = (false, c :: cs) := by
    have a := digit_not (d := '-') d rfl
    have b := digit_not (d := '+') d rfl
    unfold signed
    split <;> simp_all
  have e : ∀ x ∈ c :: cs, (x ≠ 'e' && x ≠ 'E') = true := fun x hx => by
    have : x ≠ 'e' := fun e => no.2.1 (e ▸ hx)
    have : x ≠ 'E' := fun e => no.2.2 (e ▸ hx)
    simp [*]
  have p : ∀ x ∈ c :: cs, (decide (x ≠ '.')) = true := fun x hx => by
    have : x ≠ '.' := fun e => no.1 (e ▸ hx)
    simp [*]
  obtain ⟨t1, d1⟩ := takeWhile_all e
  obtain ⟨t2, d2⟩ := takeWhile_all p
  unfold parseDecimalC at h
  simp only [s, t1, d1, t2, d2] at h
  by_cases a : ∀ x ∈ c :: cs, x.isDigit = true
  · exact a
  · have : digits? (c :: cs) = none := by
      rw [digits?, ite_eq_left (.inr (by simpa [d] using a))]
    simp [this] at h

theorem digits_of (n : Nat) : Nat.toDigits 10 n ≠ [] ∧ (∀ c ∈ Nat.toDigits 10 n, c.isDigit = true) ∧
    Nat.ofDigitChars 10 (Nat.toDigits 10 n) 0 = n :=
  ⟨Nat.toDigits_ne_nil, fun _ h => Nat.isDigit_of_mem_toDigits (by decide) (by decide) h, Nat.ofDigitChars_ten_toDigits⟩

theorem decimal_chars (n : Int) :
    (toString n).toList = if n < 0 then '-' :: Nat.toDigits 10 n.natAbs else Nat.toDigits 10 n.natAbs := by
  rw [Int.toString_eq_repr, Int.repr_eq_ite]
  by_cases h : 0 ≤ n
  · have : n.toNat = n.natAbs := by omega
    simp [h, Int.not_lt.2 h, this]
  · have : (-n).toNat = n.natAbs := by omega
    simp [h, Int.not_le.1 h, this]

theorem parse_decimal_back (n : Int) : parseDecimalC (toString n).toList = some (n : Rat) := by
  obtain ⟨a, b, c⟩ := digits_of n.natAbs
  have := parse_digits a b (decide (n < 0))
  rw [c] at this
  rw [decimal_chars]
  simp only [decide_eq_true_eq] at this
  rw [this]
  congr 1
  split
  · have : n = -(n.natAbs : Int) := by omega
    conv => rhs; rw [this]
    norm_cast
  · have : n = (n.natAbs : Int) := by omega
    conv => rhs; rw [this]
    norm_cast

/-! ### Lines -/

/-- A text ends with a text of one letter where that is its last. -/
theorem ends_one {c : Char} {cs : List Char} :
    [c].isPrefixOf cs.reverse = true ↔ cs.getLast? = some c := by
  rw [← List.head?_reverse]
  cases cs.reverse with
  | nil => simp
  | cons d rs => simp only [List.isPrefixOf, List.head?_cons]; grind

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

theorem hexOf_digits {t : List Char} {c : Char} (h : c ∈ hexOf t) :
    c ∈ "0123456789abcdef".toList := by
  simp only [hexOf, List.mem_flatMap, eight, List.mem_map] at h
  obtain ⟨_, _, _, _, rfl⟩ := h
  exact digit_mem _

end FairCore
