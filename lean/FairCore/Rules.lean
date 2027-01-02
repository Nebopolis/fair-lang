import FairCore.Promises
/-!
Rules under functions of std, each shown for every input.
-/

namespace FairCore
set_option maxRecDepth 100000

namespace std

/-- The two values of a question of two texts. -/
theorem two_texts {D : Design} {args : List Value} (h : ofTyZ D [.text, .text] args = true) :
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

theorem texts_one {ls : List (List Char)} {t : String} :
    texts ls = .list [.text t] ↔ ls = [t.toList] := by
  constructor
  · intro h
    simp only [texts, Value.list.injEq] at h
    obtain ⟨l, rfl, h⟩ := List.map_eq_singleton_iff.1 h
    have h : String.ofList l = t := by simpa [ofChars] using h
    rw [ofList_eq.1 h]
  · rintro rfl; simp [texts, ofChars]

theorem path_arg {F : Fns} (gives : ∀ f ∈ design.functions, Gives design F f) :
    (∀ s, F "std.paths.path_text" [] [.make 0 "std.paths.path" [.text s]] = .text s) ∧
    (∀ s, F "std.paths.parent" [] [.make 0 "std.paths.path" [.text s]] =
      .make 0 "std.paths.path" [.text (String.ofList (parentC s.toList))]) ∧
    (∀ s, F "std.paths.base_name" [] [.make 0 "std.paths.path" [.text s]] =
      .make 0 "std.paths.path" [.text (String.ofList (lastStep s.toList))]) ∧
    (∀ p q, F "std.paths.join_path" []
      [.make 0 "std.paths.path" [.text p], .make 0 "std.paths.path" [.text q]] =
      .make 0 "std.paths.path" [.text (String.ofList (joinPathC p.toList q.toList))]) ∧
    (∀ s, F "std.paths.plain" [] [.make 0 "std.paths.path" [.text s]] =
      .bool ((splitC '/' s.toList).all (fun p => p ≠ [] && p.head? ≠ some '.'))) := by
  have h1 (s : String) : Typed design [] fn.«std.paths.path_text».takes [pathV s] :=
    ofTyZ_cons.2 ⟨_, _, rfl, (path_ty fun _ _ h => h).2 ⟨s, rfl⟩, ofTyZ_nil.2 rfl⟩
  have h2 (p q : String) : Typed design [] fn.«std.paths.join_path».takes [pathV p, pathV q] :=
    ofTyZ_cons.2 ⟨_, _, rfl, (path_ty fun _ _ h => h).2 ⟨p, rfl⟩,
      ofTyZ_cons.2 ⟨_, _, rfl, (path_ty fun _ _ h => h).2 ⟨q, rfl⟩, ofTyZ_nil.2 rfl⟩⟩
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · intro s
    refine (gives _ fn_mem.«std.paths.path_text»).eq rfl [] _ rfl (h1 s) ?_ (by simp)
    fair [pathV]
  · intro s
    exact (gives _ fn_mem.«std.paths.parent»).comp rfl [] _ rfl (h1 s) (by simp [computed, pathOp, pathV])
  · intro s
    exact (gives _ fn_mem.«std.paths.base_name»).comp rfl [] _ rfl (h1 s) (by simp [computed, pathOp, pathV])
  · intro p q
    exact (gives _ fn_mem.«std.paths.join_path»).comp rfl [] _ rfl (h2 p q) (by simp [computed, pathOp2, pathV])
  · intro s
    exact (gives _ fn_mem.«std.paths.plain»).comp rfl [] _ rfl (h1 s) (by simp [computed, pathOp])

theorem folder_of_is_plain_too :
    ask.«std.strings.folder_of.is_plain_too».Yes design := by
  show Question.Always _ _
  intro F gives args typed _
  have ⟨_, hpar, _, _, hpl⟩ := path_arg (fun f hf => gives f (List.mem_append_left _ hf))
  obtain ⟨_, ws, rfl, hp, hw⟩ := ofTyZ_cons.1 typed
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨p, rfl⟩ := (path_ty fun _ _ h => h).1 hp
  fair [pathV, hpar, hpl, partV, ofList_eq, plain_iff]
  by_cases h : Plain p.toList ∧ parentC p.toList ≠ []
  · exact .inr (parent_plain h.1 h.2)
  · grind

theorem in_folder_lies_right_in_it :
    ask.«std.strings.in_folder.lies_right_in_it».Yes design := by
  show Question.Always _ _
  intro F gives args typed _
  have ⟨_, hpar, hbase, hjoin, hpl⟩ := path_arg (fun f hf => gives f (List.mem_append_left _ hf))
  obtain ⟨_, _, rfl, hf, hw⟩ := ofTyZ_cons.1 typed
  obtain ⟨_, _, rfl, hn, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨f, rfl⟩ := (path_ty fun _ _ h => h).1 hf
  obtain ⟨n, rfl⟩ := (path_ty fun _ _ h => h).1 hn
  fair [pathV, hpar, hbase, hjoin, hpl, partV, ofList_eq, plain_iff]
  by_cases h : Plain f.toList ∧ Plain n.toList ∧ parentC n.toList = []
  · exact .inr (lies_in h.1 h.2.1 h.2.2)
  · grind

theorem path_of_is_plain_where_it_is_one_step :
    ask.«std.strings.path_of.is_plain_where_it_is_one_step».Yes design := by
  show Question.Always _ _
  intro F gives args typed ok
  have ⟨htxt, _, _, _, hpl⟩ := path_arg (fun f hf => gives f (List.mem_append_left _ hf))
  obtain ⟨_, _, rfl, hp, hw⟩ := ofTyZ_cons.1 typed
  obtain ⟨_, _, rfl, ht, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨p, rfl⟩ := (path_ty fun _ _ h => h).1 hp
  obtain ⟨t, rfl⟩ := ofTy_text.1 ht
  have same := ok _ (List.mem_append_left _ (List.mem_singleton.2 rfl)) [] rfl
  revert same
  fair [pathV, htxt, hpl, partV, textOp, textOp2, ofChars, ofList_eq, plain_iff]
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
    den S [] (.loop .every ["text1"] (.members (.op .chars [.var "`std.strings.made_of.t`"])) []
      [.op .and [.op .eq [.op .length [.make 0 "arm 0" [.var "text1"]], .lit (.num (mkRat 1 1))],
        .op .contains [.var "`std.strings.made_of.letters`", .var "text1"]]] [])
      [("`std.strings.made_of.t`", .text t), ("`std.strings.made_of.letters`", .text l)]
    = .bool (t.toList.all (· ∈ l.toList)) := by
  rw [den_every_is (vs := t.toList.map (fun c => ofChars [c]))
    (p := fun v => match v with | .text s => s.toList.all (· ∈ l.toList) | _ => false)]
  · simp [List.all_map, Function.comp_def, ofChars]
  · fair [textOp, members?]
  · intro v hv
    obtain ⟨c, _, rfl⟩ := List.mem_map.1 hv
    have hc : (cutC [c] l.toList).isSome = decide (c ∈ l.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    fair [textOp2, ofChars, lengthV, hc, mkRat_one]

theorem made_of_is_one_word_where_the_letters_are :
    ask.«std.strings.made_of.is_one_word_where_the_letters_are».Yes design := by
  show Question.Always _ _
  intro F gives args typed ok
  obtain ⟨t, l, rfl⟩ := two_texts typed
  have bad (cs) : ¬ Value.bad = texts (wordsC cs) := by simp [texts]
  fair [textOp, made_of_eq, bad, texts_one]
  by_cases h : (∀ c ∈ t.toList, c ∈ l.toList) ∧ t ≠ "" ∧ wordsC l.toList = [l.toList]
  · exact .inr (words_of_none (by simpa using h.2.1)
      (fun c hc => none_of_words h.2.2 c (h.1 c hc)))
  · grind

theorem made_of_needs_no_trimming_where_the_letters_are_one_word :
    ask.«std.strings.made_of.needs_no_trimming_where_the_letters_are_one_word».Yes design := by
  show Question.Always _ _
  intro F gives args typed ok
  obtain ⟨t, l, rfl⟩ := two_texts typed
  have bad (cs) : ¬ Value.bad = texts (wordsC cs) := by simp [texts]
  fair [textOp, made_of_eq, bad, texts_one, ofChars, ofList_eq]
  by_cases h : (∀ c ∈ t.toList, c ∈ l.toList) ∧ wordsC l.toList = [l.toList]
  · exact .inr (trim_of_none (fun c hc => none_of_words h.2 c (h.1 c hc)))
  · grind

theorem lengthened_lies_in_the_same_folder :
    ask.«std.strings.lengthened.lies_in_the_same_folder».Yes design := by
  show Question.Always _ _
  intro F gives args typed ok
  have ⟨htxt, hpar, hbase, hjoin, _⟩ := path_arg (fun f hf => gives f (List.mem_append_left _ hf))
  obtain ⟨_, _, rfl, hp, hw⟩ := ofTyZ_cons.1 typed
  obtain ⟨_, _, rfl, he, hw⟩ := ofTyZ_cons.1 hw
  obtain rfl := ofTyZ_nil.1 hw
  obtain ⟨p, rfl⟩ := (path_ty fun _ _ h => h).1 hp
  obtain ⟨e, rfl⟩ := ofTy_text.1 he
  have at_ : F "std.strings.path_of" [] [.text (p ++ e)] = pathV (p ++ e) := by
    have same := ok fact.«promise(std.strings.path_of)» (by simp [Question.rests, design, facts]) [] rfl
    have ty := (gives _ (List.mem_append_left _ (fn_mem.«std.strings.path_of»))).ty []
      [.text (p ++ e)] rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩)
    obtain ⟨q, hq⟩ := (path_ty fun _ _ h => h).1 ty
    rw [show fn.«std.strings.path_of».name = "std.strings.path_of" from rfl] at hq
    rw [hq]
    by_cases eq : q = p ++ e
    · rw [eq]
    · refine absurd ?_ same
      simp only [den, denL, denOver, allN, Range.all, List.headD, all_ff, Ty.subst]
      refine ⟨.text (p ++ e), ofTy_text.2 ⟨_, rfl⟩, ?_⟩
      fair [pathV, hq, htxt, eq]
  fair [pathV, htxt, hpar, hbase, hjoin, partV, textOp, textOp2, ofChars, ofList_eq, at_]
  by_cases h : '/' ∉ e.toList ∧ lastStep p.toList ≠ [] ∧
      joinPathC (parentC p.toList) (lastStep p.toList) = p.toList
  · exact .inr (parent_longer h.1 h.2.1 h.2.2)
  · left
    have hc := @cutC_one '/' e.toList
    grind only

theorem strung_eq {F : Fns} (gives : ∀ f ∈ design.functions, Gives design F f)
    (ls : List String) (m : String) :
    F "std.strings.strung" [] [.list (ls.map .text), .text m] =
      .text (String.ofList (joinC m.toList (ls.map String.toList))) := by
  have typed (ls : List String) : Typed design [] fn.«std.strings.strung».takes
      [.list (ls.map .text), .text m] :=
    ofTyZ_cons.2 ⟨_, _, rfl, ofTy_list.2 ⟨_, rfl, by simp [Ty.subst, ofTy]⟩,
      ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩⟩
  induction ls with
  | nil =>
    refine (gives _ fn_mem.«std.strings.strung»).eq rfl [] _ rfl (typed []) ?_ (by simp)
    fair [lengthV, members?, joinC]
  | cons l ls ih =>
    refine (gives _ fn_mem.«std.strings.strung»).eq rfl [] _ rfl (typed (l :: ls)) ?_ (by simp)
    cases ls with
    | nil => fair [lengthV, members?, joinC, int?, optV, mkRat_one]
    | cons k ls =>
      have join (a b c : String) :
          F "std.strings.joined" [] [.text a, .text b, .text c] = .text (a ++ b ++ c) := by
        refine (gives _ fn_mem.«std.strings.joined»).eq rfl [] _ rfl
          (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩,
            ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩⟩⟩) ?_ (by simp)
        fair []
      simp only [List.map_cons] at ih
      have two : ¬ (ls.length : Rat) + 1 + 1 = 0 := by norm_cast
      have more : ¬ (ls.length : Rat) + 1 + 1 = 1 := by norm_cast; omega
      have least : (1 : Rat) ≤ (ls.length : Rat) + 1 + 1 := by norm_cast; omega
      fair [lengthV, members?, joinC, int?, count?, optV, ih, join, mkRat_one, two, more, least,
        String.append_assoc]

theorem listing_reads_as_its_parts_line_by_line :
    ask.«std.strings.listing.reads_as_its_parts_line_by_line».Yes design := by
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
  have line (s : String) : F "std.strings.is_a_line" [] [.text s] =
      .bool (s ≠ "" ∧ '\n' ∉ s.toList ∧ trimEndC s.toList = s.toList) := by
    refine (gives _ fn_mem.«std.strings.is_a_line»).eq rfl [] _ rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩) ?_ (by simp)
    have hc : (cutC ['\n'] s.toList).isSome = decide ('\n' ∈ s.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    fair [textOp, textOp2, ofChars, ofList_eq, hc, Bool.and_assoc]
  have all := den_every_is (S := semOf design F) (θ := []) (x := "text1")
    (ρ := [("`std.strings.listing.parts`", .list (ls.map .text)),
      ("`std.strings.listing.mark`", .text m)])
    (t := .var "`std.strings.listing.parts`") (b := .call "std.strings.is_a_line" [] [.var "text1"])
    (vs := ls.map .text)
    (p := fun v => match v with
      | .text s => s ≠ "" ∧ '\n' ∉ s.toList ∧ trimEndC s.toList = s.toList | _ => false)
    (by fair [members?]) (by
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

theorem line_over_adds_its_line :
    ask.«std.tables.line_over.adds_its_line».Yes design := by
  show Question.Always _ _
  intro F gives args typed _
  obtain ⟨l, b, rfl⟩ := two_texts typed
  have line : F "std.tables.is_line" [] [.text l] =
      .bool ('\n' ∉ l.toList ∧ l.toList.getLast? ≠ some '\r') := by
    refine (gives _ (List.mem_append_left _ fn_mem.«std.tables.is_line»)).eq rfl [] _ rfl
      (ofTyZ_cons.2 ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, ofTyZ_nil.2 rfl⟩) ?_ (by simp)
    have hc : (cutC ['\n'] l.toList).isSome = decide ('\n' ∈ l.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    have he : ['\r'].isPrefixOf l.toList.reverse = decide (l.toList.getLast? = some '\r') :=
      Bool.eq_iff_iff.2 (ends_one.trans (by simp))
    fair [textOp2, hc, he]
  fair [line]
  refine impliesV_of (fun h => ?_)
  simp only [Bool.and_eq_true, Bool.not_eq_true', decide_eq_false_iff_not] at h
  have over := linesC_over (b := b.toList) h.1 h.2
  have text : (l ++ "\n" ++ b).toList = l.toList ++ '\n' :: b.toList := by simp
  simp [textOp, text, over, texts, ofChars]

end std
end FairCore
