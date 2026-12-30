import FairCore
import Texts
open FairCore
load_questions Q "strings/rules.json"
load_questions T "strings/trimming.json"

theorem String.eq_ofList {s : String} {cs : List Char} : String.ofList cs = s ↔ cs = s.toList := by
  constructor
  · rintro rfl; simp
  · rintro rfl; simp

/-- The two values of a question of two texts. -/
theorem two_texts {D : Design} {args : List Value} (h : ofTyZ D [.text, .text] args = true) :
    ∃ s t, args = [.text s, .text t] := by
  obtain ⟨_, ws, rfl, hs, hw⟩ := ofTyZ_cons.1 h
  obtain ⟨_, ws, rfl, ht, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨s, rfl⟩ := ofTy_text.1 hs
  obtain ⟨t, rfl⟩ := ofTy_text.1 ht
  exact ⟨s, t, rfl⟩

theorem opens_with : Q.ask.«opens_with».Yes Q.design := by
  show Question.Always _ _
  intro F _ args typed _
  obtain ⟨t, s, rfl⟩ := two_texts typed
  fair [textOp, textOp2, ofChars, String.eq_ofList]
  by_cases h : s ≠ "" ∧ trimEndC (trimStartC s.toList) = s.toList ∧ s.toList <+: t.toList
  · exact .inr (trim_keeps_start (by simpa using h.1) h.2.1 h.2.2)
  · left
    rw [← Bool.not_eq_true, List.isPrefixOf_iff_prefix]
    grind

/-- What a loop over the members of a list asks, where each member says. -/
theorem den_all {S : Sem} {θ : TyEnv} {ρ : Env} {x : String} {t b : Term} {vs : List Value}
    {p : Value → Bool} (hm : den S θ t ρ = .list vs)
    (h : ∀ v ∈ vs, den S θ b ((x, v) :: ρ) = .bool (p v)) :
    den S θ (.loop .every [x] (.members t) [] [b] []) ρ = .bool (vs.all p) := by
  simp only [den, denL, denOver, hm, members?, Option.elim, allN, Range.all, List.headD]
  exact all_of (fun v hv => by simp [h v hv])

theorem texts_one {ls : List (List Char)} {t : String} :
    texts ls = .list [.text t] ↔ ls = [t.toList] := by
  constructor
  · intro h
    simp only [texts, Value.list.injEq] at h
    obtain ⟨l, rfl, h⟩ := List.map_eq_singleton_iff.1 h
    have h : String.ofList l = t := by simpa [ofChars] using h
    rw [String.eq_ofList.1 h]
  · rintro rfl; simp [texts, ofChars]

theorem folder_of : Q.ask.«folder_of».Yes Q.design := by
  show Question.Always _ _
  intro F _ args typed _
  obtain ⟨_, ws, rfl, hp, hw⟩ := ofTyZ_cons.1 typed
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨p, rfl⟩ := ofTy_text.1 hp
  fair [textOp, textOp2, ofChars, String.eq_ofList, std.plain_iff]
  by_cases h : Plain p.toList ∧ parentC p.toList ≠ []
  · exact .inr (parent_plain h.1 h.2)
  · grind

theorem in_folder : Q.ask.«in_folder».Yes Q.design := by
  show Question.Always _ _
  intro F _ args typed _
  obtain ⟨f, n, rfl⟩ := two_texts typed
  fair [textOp, textOp2, ofChars, String.eq_ofList, std.plain_iff]
  by_cases h : Plain f.toList ∧ Plain n.toList ∧ parentC n.toList = []
  · exact .inr (lies_in h.1 h.2.1 h.2.2)
  · grind

theorem path_of : Q.ask.«path_of».Yes Q.design := by
  show Question.Always _ _
  intro F _ args typed ok
  obtain ⟨p, t, rfl⟩ := two_texts typed
  have same := ok _ (List.mem_append_left _ (List.mem_singleton.2 rfl)) [] rfl
  revert same
  fair [textOp, textOp2, ofChars, String.eq_ofList, std.plain_iff]
  rintro rfl
  by_cases h : p ≠ "" ∧ '/' ∉ p.toList ∧ p.toList.head? ≠ some '.'
  · exact .inr (plain_one (by simpa using h.1) h.2.1 h.2.2)
  · left
    rw [cutC_one]
    cases e : p.toList with
    | nil => simp_all
    | cons c cs => rw [e] at h; simp at h ⊢; grind

/-- What `made_of` reads of two texts. -/
theorem made_of_eq {S : Sem} {t l : String} :
    den S [] (.loop .every ["text1"] (.members (.op .chars [.var "`made_of.t`"])) []
      [.op .and [.op .eq [.op .length [.make 0 "arm 0" [.var "text1"]], .lit (.num (mkRat 1 1))],
        .op .contains [.var "`made_of.letters`", .var "text1"]]] [])
      [("`made_of.t`", .text t), ("`made_of.letters`", .text l)]
    = .bool (t.toList.all (· ∈ l.toList)) := by
  rw [den_all (vs := t.toList.map (fun c => ofChars [c]))
    (p := fun v => match v with | .text s => s.toList.all (· ∈ l.toList) | _ => false)]
  · simp [List.all_map, Function.comp_def, ofChars]
  · fair [textOp]
  · intro v hv
    obtain ⟨c, _, rfl⟩ := List.mem_map.1 hv
    have hc : (cutC [c] l.toList).isSome = decide (c ∈ l.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    have one : mkRat 1 1 = 1 := by decide
    fair [textOp2, ofChars, lengthV, hc, one]

theorem one_word : Q.ask.«made_of».Yes Q.design := by
  show Question.Always _ _
  intro F gives args typed ok
  obtain ⟨t, l, rfl⟩ := two_texts typed
  have bad (cs) : ¬ Value.bad = texts (wordsC cs) := by simp [texts]
  fair [textOp, made_of_eq, bad, texts_one]
  by_cases h : (∀ c ∈ t.toList, c ∈ l.toList) ∧ t ≠ "" ∧ wordsC l.toList = [l.toList]
  · exact .inr (words_of_none (by simpa using h.2.1)
      (fun c hc => none_of_words h.2.2 c (h.1 c hc)))
  · grind

theorem no_trimming : T.ask.«made_of».Yes T.design := by
  show Question.Always _ _
  intro F gives args typed ok
  obtain ⟨t, l, rfl⟩ := two_texts typed
  have bad (cs) : ¬ Value.bad = texts (wordsC cs) := by simp [texts]
  fair [textOp, made_of_eq, bad, texts_one, ofChars, String.eq_ofList]
  by_cases h : (∀ c ∈ t.toList, c ∈ l.toList) ∧ wordsC l.toList = [l.toList]
  · exact .inr (trim_of_none (fun c hc => none_of_words h.2 c (h.1 c hc)))
  · grind

theorem lengthened : Q.ask.«lengthened».Yes Q.design := by
  show Question.Always _ _
  intro F gives args typed ok
  obtain ⟨p, e, rfl⟩ := two_texts typed
  have at_ : F "path_of" [] [.text (p ++ e)] = .text (p ++ e) := by
    have same := ok Q.fact.«promise(path_of)» (by simp [Question.rests, Q.design, Q.facts]) [] rfl
    have ty := (gives _ (List.mem_append_left _ (Q.fn_mem.«path_of»))).ty [] [.text (p ++ e)] rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩)
    obtain ⟨q, hq⟩ := ofTy_text.1 ty
    rw [show Q.fn.«path_of».name = "path_of" from rfl] at hq
    rw [hq]
    by_cases eq : q = p ++ e
    · rw [eq]
    · refine absurd ?_ same
      simp only [den, denL, denOver, allN, Range.all, List.headD, all_ff, Ty.subst]
      refine ⟨.text (p ++ e), ofTy_text.2 ⟨_, rfl⟩, ?_⟩
      fair [hq, eq]
  fair [textOp, textOp2, ofChars, String.eq_ofList, at_]
  by_cases h : '/' ∉ e.toList ∧ lastStep p.toList ≠ [] ∧
      joinPathC (parentC p.toList) (lastStep p.toList) = p.toList
  · exact .inr (parent_longer h.1 h.2.1 h.2.2)
  · left
    have hc := @cutC_one '/' e.toList
    grind only

theorem one : mkRat 1 1 = 1 := by decide

theorem strung_eq {F : Fns} (gives : ∀ f ∈ Q.design.functions, Gives Q.design F f)
    (ls : List String) (m : String) :
    F "strung" [] [.list (ls.map .text), .text m] =
      .text (String.ofList (joinC m.toList (ls.map String.toList))) := by
  have typed (ls : List String) : Typed Q.design [] Q.fn.«strung».takes
      [.list (ls.map .text), .text m] :=
    ofTyZ_cons.2 ⟨_, _, rfl, ofTy_list.2 ⟨_, rfl, by simp [Ty.subst, ofTy]⟩,
      ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩⟩
  induction ls with
  | nil =>
    refine (gives _ Q.fn_mem.«strung»).eq rfl [] _ rfl (typed []) ?_ (by simp)
    fair [lengthV, members?, joinC]
  | cons l ls ih =>
    refine (gives _ Q.fn_mem.«strung»).eq rfl [] _ rfl (typed (l :: ls)) ?_ (by simp)
    cases ls with
    | nil => fair [lengthV, members?, joinC, int?, optV, one]
    | cons k ls =>
      have join (a b c : String) : F "joined" [] [.text a, .text b, .text c] = .text (a ++ b ++ c) := by
        refine (gives _ Q.fn_mem.«joined»).eq rfl [] _ rfl
          (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩,
            ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩⟩⟩) ?_ (by simp)
        fair []
      simp only [List.map_cons] at ih
      have two : ¬ (ls.length : Rat) + 1 + 1 = 0 := by
        have : (0 : Rat) ≤ ls.length := by exact_mod_cast Nat.zero_le _
        grind
      have more : ¬ (ls.length : Rat) + 1 + 1 = 1 := by
        have : (0 : Rat) ≤ ls.length := by exact_mod_cast Nat.zero_le _
        grind
      have least : (1 : Rat) ≤ (ls.length : Rat) + 1 + 1 := by
        have : (0 : Rat) ≤ ls.length := by exact_mod_cast Nat.zero_le _
        grind
      fair [lengthV, members?, joinC, int?, count?, optV, ih, join, one, two, more, least,
        String.append_assoc]

theorem lines : Q.ask.«listing».Yes Q.design := by
  show Question.Always _ _
  intro F gives args typed ok
  have gives := fun f hf => gives f (List.mem_append_left _ hf)
  obtain ⟨_, ws, rfl, hp, hw⟩ := ofTyZ_cons.1 typed
  obtain ⟨_, ws, rfl, hm, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨ps, rfl, hps⟩ := ofTy_list.1 hp
  obtain ⟨m, rfl⟩ := ofTy_text.1 hm
  obtain ⟨ls, rfl⟩ : ∃ ls : List String, ps = ls.map .text := by
    clear hp typed ok
    induction ps with
    | nil => exact ⟨[], rfl⟩
    | cons p ps ih =>
      obtain ⟨s, rfl⟩ := ofTy_text.1 (hps p (by simp))
      obtain ⟨ls, rfl⟩ := ih (fun x hx => hps x (by simp [hx]))
      exact ⟨s :: ls, rfl⟩
  have line (s : String) : F "is_a_line" [] [.text s] =
      .bool (s ≠ "" ∧ '\n' ∉ s.toList ∧ trimEndC s.toList = s.toList) := by
    refine (gives _ Q.fn_mem.«is_a_line»).eq rfl [] _ rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩) ?_ (by simp)
    have hc : (cutC ['\n'] s.toList).isSome = decide ('\n' ∈ s.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    fair [textOp, textOp2, ofChars, String.eq_ofList, hc, Bool.and_assoc]
  have all := den_all (S := semOf Q.design F) (θ := []) (x := "text1")
    (ρ := [("`listing.parts`", .list (ls.map .text)), ("`listing.mark`", .text m)])
    (t := .var "`listing.parts`") (b := .call "is_a_line" [] [.var "text1"]) (vs := ls.map .text)
    (p := fun v => match v with
      | .text s => s ≠ "" ∧ '\n' ∉ s.toList ∧ trimEndC s.toList = s.toList | _ => false)
    (by fair []) (by
      intro v hv
      obtain ⟨s, _, rfl⟩ := List.mem_map.1 hv
      fair [line])
  fair [all, strung_eq gives, textOp]
  have bad : ¬ Value.bad = texts (linesC (joinC m.toList (ls.map String.toList))) := by simp [texts]
  simp only [bad, ite_false]
  refine impliesV_of (fun h => ?_)
  simp only [Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true, Function.comp_apply,
    Bool.not_eq_true', decide_eq_false_iff_not] at h
  obtain ⟨rfl, h⟩ := h
  have read := linesC_join (ls := ls.map String.toList) (by
    intro l hl
    obtain ⟨s, hs, rfl⟩ := List.mem_map.1 hl
    obtain ⟨h1, h2, h3⟩ := h s hs
    refine ⟨by simpa using h1, h2, fun e => ?_⟩
    exact absurd (last_of_trimEnd h3 _ e) (by decide))
  have nl : "\n".toList = ['\n'] := by decide
  rw [nl, read]
  simp [texts, ofChars, Function.comp_def]

#print axioms opens_with
#print axioms folder_of
#print axioms in_folder
#print axioms path_of
#print axioms one_word
#print axioms no_trimming
#print axioms lengthened
#print axioms lines
#print axioms hex_of_has_an_answer
