import FairCore.Proof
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

end FairCore
