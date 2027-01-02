import FairCore.Load
import FairCore.Texts
import FairCore.Answers
/-!
What std states of functions with no body, each shown of what the operations mean,
and of an answer for each function that no operation stands for.
-/

namespace FairCore
set_option maxRecDepth 100000
load_questions std "std.json"

namespace std
variable {D : Design} {F : Fns} {ρ : Env}

theorem one_sort {ps : List String} {tys : List Ty} (h : tys.length = ps.length)
    (e : ps.length = 1) : ∃ t, tys = [t] := List.length_eq_one_iff.1 (h.trans e)
theorem ofTy_bool {b : Bool} : ofTy D .truth (.bool b) = true := ofTy_truth.2 ⟨b, rfl⟩

/-! What the body of each function gives, once for any functions it calls. -/

theorem distinct_body {θ : TyEnv} {xs : List Value} {t : Term}
    (e : fn.«std.sets.distinct».body = some t) :
    den (semOf D F) θ t (envOf fn.«std.sets.distinct».takes [.list xs]) =
      .bool (decide xs.Nodup) := by
  cases e
  fair [lengthV, members?]
  norm_cast
  simp [length_canon_eq]

open Classical in
theorem precedes_body {θ : TyEnv} {xs : List Value} {v w : Value} (hv : v ≠ .bad) (hw : w ≠ .bad)
    {t : Term} (e : fn.«std.sets.precedes».body = some t) :
    den (semOf D F) θ t (envOf fn.«std.sets.precedes».takes [.list xs, v, w]) =
      .bool (decide (Before xs v w)) := by
  cases e
  unfold Before
  cases e1 : xs.findIdx? (· = v) <;> cases e2 : xs.findIdx? (· = w) <;>
    fair [optV, hv.symm, hw.symm, e1, e2]
  norm_cast

open Classical in
theorem in_order_of_body {s : Ty} {xs ys : List Value} (hx : ∀ x ∈ xs, ofTy D s x = true)
    (hF : ∀ zs, zs = xs ∨ zs = ys → ∀ v ∈ xs, ∀ w ∈ xs,
      F "std.sets.precedes" [s] [.list zs, v, w] = .bool (decide (Before zs v w)))
    {t : Term} (e : fn.«std.sets.in_order_of».body = some t) :
    den (semOf D F) (fn.«std.sets.in_order_of».sorts.zip [s]) t
        (envOf fn.«std.sets.in_order_of».takes [.list xs, .list ys]) =
      .bool (decide (∀ v ∈ xs, ∀ w ∈ xs, Before xs v w ↔ Before ys v w)) := by
  cases e
  refine (den_every_two_is (vs := xs) (p := fun v w => decide (Before xs v w ↔ Before ys v w))
    (by fair [members?]) fun v hv w hw => ?_).trans ?_
  · fair [Ne.symm (not_bad (hx v hv)), Ne.symm (not_bad (hx w hw)), hF xs (.inl rfl) v hv w hw,
      hF ys (.inr rfl) v hv w hw, iffV]
  · rw [Value.bool.injEq, Bool.eq_iff_iff]; simp

theorem is_whole_body {θ : TyEnv} {q : Rat} (hF : F "std.num.floor" [] [.num q] = int q.floor)
    {t : Term} (e : fn.«std.num.is_whole».body = some t) :
    den (semOf D F) θ t (envOf fn.«std.num.is_whole».takes [.num q]) =
      .bool (decide ((q.floor : Rat) = q)) := by
  cases e; fair [hF, int]

theorem byte_body {θ : TyEnv} {q : Rat} {t : Term}
    (e : fn.«n such that c6968f6fbc3775a2».body = some t) :
    den (semOf D F) θ t (envOf fn.«n such that c6968f6fbc3775a2».takes [.num q]) =
      .bool (decide (0 ≤ q ∧ q ≤ 255)) := by
  cases e
  fair [show mkRat 0 1 = 0 by decide, show mkRat 255 1 = 255 by decide]

/-- Whether each of a list is a byte. -/
def bytes (ns : List Value) : Bool :=
  ns.all fun | .num n => decide (0 ≤ n ∧ n ≤ 255) | _ => false

theorem bytes_body {θ : TyEnv} {ns : List Value} (hn : ∀ v ∈ ns, ofTy D .int v = true)
    (hF : ∀ n : Int, F "n such that c6968f6fbc3775a2" [] [.num n] =
      .bool (decide (0 ≤ (n : Rat) ∧ (n : Rat) ≤ 255)))
    {t : Term} (e : fn.«list such that 4a6a9dae6600f52e».body = some t) :
    den (semOf D F) θ t (envOf fn.«list such that 4a6a9dae6600f52e».takes [.list ns]) =
      .bool (bytes ns) := by
  cases e
  refine den_every_is (by fair [members?]) fun v hv => ?_
  obtain ⟨n, rfl⟩ := ofTy_int.1 (hn v hv)
  fair [hF]

theorem some_text_body {θ : TyEnv} {s : String} {t : Term}
    (e : fn.«text such that 7ba28aae057e6e87».body = some t) :
    den (semOf D F) θ t (envOf fn.«text such that 7ba28aae057e6e87».takes [.text s]) =
      .bool (decide (s ≠ "")) := by
  cases e; fair []

theorem texts_ty {ls : List (List Char)} : ofTy D (.list .text) (texts ls) = true :=
  ofTy_list.2 ⟨_, rfl, by simp [ofChars, ofTy_text]⟩

/-- Every list of texts is one of characters. -/
theorem texts_of {v : Value} (h : ofTy D (.list .text) v = true) : ∃ ls, v = texts ls := by
  obtain ⟨xs, rfl, hx⟩ := ofTy_list.1 h
  clear h
  induction xs with
  | nil => exact ⟨[], rfl⟩
  | cons x xs ih =>
    obtain ⟨s, rfl⟩ := ofTy_text.1 (hx _ (List.mem_cons_self ..))
    obtain ⟨ls, e⟩ := ih fun x h => hx x (by simp [h])
    simp only [texts, Value.list.injEq] at e
    exact ⟨s.toList :: ls, by simp [texts, ofChars, e]⟩

theorem join_body {θ : TyEnv} {sep : String} {ls : List (List Char)}
    (hF : ∀ l ms, ls = l :: ms → F "std.strings.join" [] [texts ms, .text sep] =
      ofChars (joinC sep.toList ms))
    {t : Term} (e : fn.«std.strings.join».body = some t) :
    den (semOf D F) θ t (envOf fn.«std.strings.join».takes [texts ls, .text sep]) =
      ofChars (joinC sep.toList ls) := by
  cases e
  have i0 : int? (.num 0) = some 0 := rfl
  have c1 : count? (.num 1) = some 1 := rfl
  match ls with
  | [] => fair [lengthV, members?, joinC, ofChars, texts]
  | [l] => fair [lengthV, members?, joinC, ofChars, texts, i0, mkRat_one, optV]
  | l :: m :: ls =>
    have n0 : ¬ ((ls.length : Rat) + 1 + 1 = 0) := by norm_cast
    have n1 : ¬ ((ls.length : Rat) + 1 + 1 = 1) := by norm_cast; omega
    have n2 : (1 : Rat) ≤ (ls.length : Rat) + 1 + 1 := by norm_cast; omega
    have hF : F "std.strings.join" [] [.list (.text (String.ofList m) :: ls.map ofChars), .text sep] =
      .text (String.ofList (joinC sep.toList (m :: ls))) := hF _ _ rfl
    fair [lengthV, members?, joinC, ofChars, texts, i0, c1, mkRat_one, n0, n1, n2, optV, hF,
      String.append_assoc]

theorem made_of_body {θ : TyEnv} {s l : String} {t : Term}
    (e : fn.«std.strings.made_of».body = some t) :
    den (semOf D F) θ t (envOf fn.«std.strings.made_of».takes [.text s, .text l]) =
      .bool (decide (∀ c ∈ s.toList, c ∈ l.toList)) := by
  cases e
  refine (den_every_is (vs := s.toList.map fun c => .text (String.singleton c))
    (p := fun | .text s => decide (∀ c ∈ s.toList, c ∈ l.toList) | _ => false)
    (by fair [members?, textOp, ofChars]) fun v hv => ?_).trans ?_
  · obtain ⟨c, -, rfl⟩ := List.mem_map.1 hv
    have hc : (cutC [c] l.toList).isSome = decide (c ∈ l.toList) :=
      Bool.eq_iff_iff.2 (cutC_one.trans (by simp))
    fair [textOp2, lengthV, hc, mkRat_one]
  · rw [Value.bool.injEq, Bool.eq_iff_iff]; simp

/-! Which answers these are, as functions that give every body what it says. -/

/-- The functions that the promises shown here read. -/
noncomputable def reads : List Fn :=
  [fn.«std.num.floor», fn.«std.num.denominator», fn.«std.num.is_whole», fn.«std.sets.rank»,
    fn.«std.sets.distinct», fn.«std.sets.precedes», fn.«std.sets.in_order_of»,
    fn.«std.formats.stored», fn.«std.formats.read_stored», fn.«n such that c6968f6fbc3775a2»,
    fn.«list such that 4a6a9dae6600f52e», fn.«text such that 7ba28aae057e6e87»,
    fn.«std.strings.join», fn.«std.strings.made_of», fn.«std.strings.path_of», fn.«std.strings.hex_of»,
    fn.«std.graph.reach», fn.«std.paths.path_text», fn.«std.paths.absolute», fn.«std.paths.parent»,
    fn.«std.paths.base_name», fn.«std.paths.join_path», fn.«std.paths.plain», fn.«std.paths.under»]

/-- What the functions with no body give here, where `F` gives what std's bodies say. -/
structure Answers (D : Design) (F : Fns) : Prop where
  families : ∀ n f, design.family n = some f → D.family n = some f
  gives : ∀ f ∈ reads, Gives D F f
  floor : ∀ q, F "std.num.floor" [] [.num q] = int q.floor
  denominator : ∀ q, F "std.num.denominator" [] [.num q] = natV q.den
  rank : ∀ t v, F "std.sets.rank" [t] [v] = natV v.number
  stored : ∀ t v, F "std.formats.stored" [t] [v] = storedV v
  read_stored : ∀ t b, F "std.formats.read_stored" [t] [b] = readV D t b
  path_of : ∀ s, F "std.strings.path_of" [] [.text s] = pathV s
  hex_of : ∀ s, F "std.strings.hex_of" [] [.text s] = ofChars (hexOf s.toList)
  reach : ∀ t es s, F "std.graph.reach" [t] [es, s] = reachV es s

open Classical in
/-- What each function that a promise here reads gives. -/
noncomputable def answer (D : Design) : Fns := fun name tys args => match name, tys, args with
  | "std.num.floor", _, [.num q] => int q.floor
  | "std.num.denominator", _, [.num q] => natV q.den
  | "std.num.is_whole", _, [.num q] => .bool (decide ((q.floor : Rat) = q))
  | "std.sets.rank", _, [v] => natV v.number
  | "std.sets.distinct", _, [.list xs] => .bool (decide xs.Nodup)
  | "std.sets.precedes", _, [.list xs, v, w] => .bool (decide (Before xs v w))
  | "std.sets.in_order_of", _, [.list xs, .list ys] =>
    .bool (decide (∀ v ∈ xs, ∀ w ∈ xs, Before xs v w ↔ Before ys v w))
  | "std.formats.stored", _, [v] => storedV v
  | "std.formats.read_stored", [t], [b] => readV D t b
  | "n such that c6968f6fbc3775a2", _, [.num q] => .bool (decide (0 ≤ q ∧ q ≤ 255))
  | "list such that 4a6a9dae6600f52e", _, [.list ns] => .bool (bytes ns)
  | "text such that 7ba28aae057e6e87", _, [.text s] => .bool (decide (s ≠ ""))
  | "std.strings.join", _, [.list ls, .text sep] =>
    ofChars (joinC sep.toList (ls.map fun | .text s => s.toList | _ => []))
  | "std.strings.made_of", _, [.text s, .text l] => .bool (decide (∀ c ∈ s.toList, c ∈ l.toList))
  | "std.strings.path_of", _, [.text s] => pathV s
  | "std.strings.hex_of", _, [.text s] => ofChars (hexOf s.toList)
  | "std.paths.path_text", _, [.make 0 "std.paths.path" [.text s]] => .text s
  | "std.paths.absolute", _, [.make 0 "std.paths.path" [.text s]] =>
    .bool (s.toList.head? = some '/')
  | name, _, args => computed name args

@[simp] theorem pathV_ne_bad (s : String) : pathV s ≠ .bad := by simp [pathV]
@[simp] theorem bad_ne_pathV (s : String) : .bad ≠ pathV s := by simp [pathV]
@[simp] theorem pathV_inj {a b : String} : pathV a = pathV b ↔ a = b := by simp [pathV]
@[simp] theorem partV_pathV (s : String) : partV 0 0 (pathV s) = .text s := rfl

theorem path_ty (hD : ∀ n f, design.family n = some f → D.family n = some f) {v : Value} :
    ofTy D (.data "std.paths.path" []) v = true ↔ ∃ s, v = pathV s := by
  rw [ofTy_data (hD "std.paths.path" _ rfl)]
  constructor
  · rintro ⟨i, arm, vs, ha, rfl, h⟩
    match i, ha with
    | 0, ha =>
      cases ha
      simp only [List.map, ofTyZ_cons, ofTyZ_nil] at h
      obtain ⟨a, _, rfl, h1, rfl⟩ := h
      obtain ⟨s, rfl⟩ := ofTy_text.1 h1
      exact ⟨s, rfl⟩
  · rintro ⟨s, rfl⟩
    refine ⟨0, _, _, rfl, rfl, ?_⟩
    simp only [List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨.text s, [], rfl, ofTy_text.2 ⟨s, rfl⟩, rfl⟩

theorem path_text_gives (a : Answers D F) {s : String} :
    F "std.paths.path_text" [] [pathV s] = .text s := by
  refine (a.gives fn.«std.paths.path_text» (by simp [reads])).eq rfl [] _ rfl ?_ ?_ (by simp)
  · simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨pathV s, [], rfl, (path_ty a.families).2 ⟨s, rfl⟩, rfl⟩
  · fair [pathV]

theorem absolute_gives (a : Answers D F) {s : String} :
    F "std.paths.absolute" [] [pathV s] = .bool (s.toList.head? = some '/') := by
  refine (a.gives fn.«std.paths.absolute» (by simp [reads])).eq rfl [] _ rfl ?_ ?_ (by simp)
  · simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨pathV s, [], rfl, (path_ty a.families).2 ⟨s, rfl⟩, rfl⟩
  · fair [pathV, textOp2]
    cases s.toList with
    | nil => rfl
    | cons c _ => by_cases h : c = '/' <;> simp [h, List.isPrefixOf, Ne.symm]

theorem parent_gives (a : Answers D F) {s : String} :
    F "std.paths.parent" [] [pathV s] = pathV (String.ofList (parentC s.toList)) := by
  refine (a.gives fn.«std.paths.parent» (by simp [reads])).comp rfl [] _ rfl ?_ (by simp [computed, pathOp, pathV])
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨pathV s, [], rfl, (path_ty a.families).2 ⟨s, rfl⟩, rfl⟩

theorem base_name_gives (a : Answers D F) {s : String} :
    F "std.paths.base_name" [] [pathV s] = pathV (String.ofList (lastStep s.toList)) := by
  refine (a.gives fn.«std.paths.base_name» (by simp [reads])).comp rfl [] _ rfl ?_ (by simp [computed, pathOp, pathV])
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨pathV s, [], rfl, (path_ty a.families).2 ⟨s, rfl⟩, rfl⟩

theorem join_path_gives (a : Answers D F) {p q : String} :
    F "std.paths.join_path" [] [pathV p, pathV q] = pathV (String.ofList (joinPathC p.toList q.toList)) := by
  refine (a.gives fn.«std.paths.join_path» (by simp [reads])).comp rfl [] _ rfl ?_ (by simp [computed, pathOp2, pathV])
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨pathV p, _, rfl, (path_ty a.families).2 ⟨p, rfl⟩, pathV q, [], rfl,
    (path_ty a.families).2 ⟨q, rfl⟩, rfl⟩

theorem plain_gives (a : Answers D F) {s : String} :
    F "std.paths.plain" [] [pathV s] =
      .bool ((splitC '/' s.toList).all (fun p => p ≠ [] && p.head? ≠ some '.')) := by
  refine (a.gives fn.«std.paths.plain» (by simp [reads])).comp rfl [] _ rfl ?_ (by simp [computed, pathOp, pathV])
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨pathV s, [], rfl, (path_ty a.families).2 ⟨s, rfl⟩, rfl⟩

theorem under_gives (a : Answers D F) {p q : String} :
    F "std.paths.under" [] [pathV p, pathV q] = .bool (underC p.toList q.toList) := by
  refine (a.gives fn.«std.paths.under» (by simp [reads])).comp rfl [] _ rfl ?_ (by simp [computed, pathOp2, pathV])
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨pathV p, _, rfl, (path_ty a.families).2 ⟨p, rfl⟩, pathV q, [], rfl,
    (path_ty a.families).2 ⟨q, rfl⟩, rfl⟩

theorem edge_ty (hD : ∀ n f, design.family n = some f → D.family n = some f) {t : Ty} {v : Value} :
    ofTy D (.data "std.graph.edge" [t]) v = true ↔
      ∃ a b, v = .make 0 "std.graph.edge" [a, b] ∧ ofTy D t a = true ∧ ofTy D t b = true := by
  rw [ofTy_data (hD "std.graph.edge" _ rfl)]
  constructor
  · rintro ⟨i, arm, vs, ha, rfl, h⟩
    match i, ha with
    | 0, ha =>
      cases ha
      simp only [List.map, ofTyZ_cons, ofTyZ_nil] at h
      obtain ⟨a, _, rfl, h1, b, _, rfl, h2, rfl⟩ := h
      exact ⟨a, b, rfl, h1, h2⟩
  · rintro ⟨a, b, rfl, h1, h2⟩
    refine ⟨0, _, _, rfl, rfl, ?_⟩
    simp only [List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨a, _, rfl, h1, b, _, rfl, h2, rfl⟩

theorem reach_ty (hD : ∀ n f, design.family n = some f → D.family n = some f) {t : Ty} {es s : Value}
    (he : ofTy D (.set (.data "std.graph.edge" [t])) es = true) (hs : ofTy D (.set t) s = true) :
    ofTy D (.set t) (reachV es s) = true := by
  obtain ⟨es, rfl, -, he⟩ := ofTy_set.1 he
  obtain ⟨s, rfl, -, hs⟩ := ofTy_set.1 hs
  refine ofTy_set.2 ⟨_, rfl, sorted_canon _, fun v h => ?_⟩
  refine reachL_ends hs (fun e m => ?_) v (by simpa using h)
  obtain ⟨x, hx, ex⟩ := List.mem_filterMap.1 m
  obtain ⟨a, b, rfl, -, hb⟩ := (edge_ty hD).1 (he x hx)
  cases ex; exact hb

theorem read_ty (hD : ∀ n f, design.family n = some f → D.family n = some f) {t : Ty} {b : Value} :
    ofTy D (.data "optional" [t]) (readV D t b) = true := by
  rw [ofTy_data (hD "optional" _ rfl), readV]
  split
  · rename_i h
    refine ⟨1, _, _, rfl, rfl, ?_⟩
    simp only [List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, h.choose_spec.1, rfl⟩
  · exact ⟨0, _, _, rfl, rfl, by simp [ofTyZ]⟩

/-- Some functions give all that is said here of them. -/
theorem answers (hD : ∀ n f, design.family n = some f → D.family n = some f) :
    Answers D (answer D) := by
  refine ⟨hD, ?_, fun _ => rfl, fun _ => rfl, fun _ _ => rfl, fun _ _ => rfl, fun _ _ => rfl,
    fun _ => rfl, fun _ => rfl, fun _ _ _ => rfl⟩
  simp only [reads, List.forall_mem_cons]
  refine ⟨?floor, ?denominator, ?whole, ?rank, ?distinct, ?precedes, ?order, ?stored, ?read, ?byte,
    ?bytes, ?some_text, ?join, ?made_of, ?path_of, ?hex_of, ?reach,
    ?path_text, ?absolute, ?parent, ?base_name, ?join_path, ?plain, ?under, by simp⟩
  case floor | denominator =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨q, rfl⟩ := ofTy_ratio.1 h
    first | exact ofTy_int.2 ⟨q.floor, rfl⟩ | exact ofTy_int.2 ⟨q.den, rfl⟩
  case rank =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    exact ofTy_ratio.2 ⟨_, rfl⟩
  case stored =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    exact ofTy_list.2 ⟨_, rfl, fun x h => by
      rw [List.eq_of_mem_replicate h]; exact ofTy_int.2 ⟨0, rfl⟩⟩
  case read =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    obtain ⟨t, rfl⟩ := one_sort ht rfl
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    exact read_ty hD
  case reach =>
    refine .of_computed rfl (fun _ _ _ _ => rfl) fun tys args ht ha => ?_
    obtain ⟨t, rfl⟩ := one_sort ht rfl
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    exact reach_ty hD h1 h2
  case path_text =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := (path_ty hD).1 h
    exact ⟨ofTy_text.2 ⟨s, rfl⟩, by fair [answer, pathV]⟩
  case absolute =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := (path_ty hD).1 h
    refine ⟨ofTy_bool, ?_⟩
    fair [answer, pathV, textOp2]
    cases s.toList with
    | nil => rfl
    | cons c _ => by_cases h : c = '/' <;> simp [h, List.isPrefixOf, Ne.symm]
  case parent | base_name =>
    refine .of_computed rfl (fun _ _ _ _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := (path_ty hD).1 h
    exact (path_ty hD).2 ⟨_, rfl⟩
  case join_path =>
    refine .of_computed rfl (fun _ _ _ _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    obtain ⟨p, rfl⟩ := (path_ty hD).1 h1
    obtain ⟨q, rfl⟩ := (path_ty hD).1 h2
    exact (path_ty hD).2 ⟨_, rfl⟩
  case plain =>
    refine .of_computed rfl (fun _ _ _ _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := (path_ty hD).1 h
    exact ofTy_bool
  case under =>
    refine .of_computed rfl (fun _ _ _ _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    obtain ⟨p, rfl⟩ := (path_ty hD).1 h1
    obtain ⟨q, rfl⟩ := (path_ty hD).1 h2
    exact ofTy_bool
  case whole =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨q, rfl⟩ := ofTy_ratio.1 h
    exact ⟨ofTy_bool, is_whole_body rfl rfl⟩
  case some_text =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := ofTy_text.1 h
    exact ⟨ofTy_bool, some_text_body rfl⟩
  case byte =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨n, rfl⟩ := ofTy_int.1 h
    exact ⟨ofTy_bool, byte_body rfl⟩
  case bytes =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨xs, rfl, hx⟩ := ofTy_list.1 h
    exact ⟨ofTy_bool, bytes_body hx (fun _ => rfl) rfl⟩
  case distinct =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨xs, rfl, -⟩ := ofTy_list.1 h
    exact ⟨ofTy_bool, distinct_body rfl⟩
  case precedes =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, v, _, rfl, hv, w, _, rfl, hw, rfl⟩ := ha
    obtain ⟨xs, rfl, -⟩ := ofTy_list.1 h
    exact ⟨ofTy_bool, precedes_body (not_bad hv) (not_bad hw) rfl⟩
  case order =>
    refine .of_body rfl fun tys args ht ha => ?_
    obtain ⟨t, rfl⟩ := one_sort ht rfl
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    obtain ⟨xs, rfl, hx⟩ := ofTy_list.1 h1
    obtain ⟨ys, rfl, -⟩ := ofTy_list.1 h2
    exact ⟨ofTy_bool, in_order_of_body (by simpa [Ty.subst] using hx)
      (fun _ _ _ _ _ _ => rfl) rfl⟩
  case join =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    obtain ⟨ls, rfl⟩ := texts_of h1
    obtain ⟨sep, rfl⟩ := ofTy_text.1 h2
    have e (ls tys) : answer D "std.strings.join" tys [texts ls, .text sep] =
        ofChars (joinC sep.toList ls) := by simp [answer, texts, ofChars, Function.comp_def]
    rw [show fn.«std.strings.join».name = "std.strings.join" from rfl, e]
    exact ⟨ofTy_text.2 ⟨_, rfl⟩, join_body (fun _ ms _ => e ms _) rfl⟩

  case path_of =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := ofTy_text.1 h
    exact (path_ty hD).2 ⟨s, rfl⟩
  case hex_of =>
    refine .of_open rfl (fun _ => rfl) fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := ofTy_text.1 h
    exact ofTy_text.2 ⟨_, rfl⟩
  case made_of =>
    refine .of_body rfl fun tys args ht ha => ?_
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil] at ha
    obtain ⟨_, _, rfl, h1, _, _, rfl, h2, rfl⟩ := ha
    obtain ⟨s, rfl⟩ := ofTy_text.1 h1
    obtain ⟨l, rfl⟩ := ofTy_text.1 h2
    exact ⟨ofTy_bool, made_of_body rfl⟩

/-! What each promise says of those answers. -/

theorem distinct_gives (a : Answers D F) {t : Ty} {xs : List Value}
    (hx : ∀ x ∈ xs, ofTy D t x = true) :
    F "std.sets.distinct" [t] [.list xs] = .bool (decide xs.Nodup) := by
  refine (a.gives _ (by simp [reads])).eq rfl [t] _ rfl ?_ (distinct_body rfl) (by simp)
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨_, _, rfl, ofTy_list.2 ⟨xs, rfl, by simpa [Ty.subst] using hx⟩, rfl⟩

open Classical in
theorem precedes_gives (a : Answers D F) {t : Ty} {xs : List Value} {v w : Value}
    (hx : ∀ x ∈ xs, ofTy D t x = true) (hv : ofTy D t v = true) (hw : ofTy D t w = true) :
    F "std.sets.precedes" [t] [.list xs, v, w] = .bool (decide (Before xs v w)) := by
  refine (a.gives _ (by simp [reads])).eq rfl [t] _ rfl ?_
    (precedes_body (not_bad hv) (not_bad hw) rfl) (by simp)
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  refine ⟨_, _, rfl, ofTy_list.2 ⟨xs, rfl, by simpa [Ty.subst] using hx⟩, _, _, rfl, ?_, _, _,
    rfl, ?_, rfl⟩ <;> simpa [Ty.subst, List.lookup]

theorem in_order_of_gives (a : Answers D F) {t : Ty} {xs ys : List Value}
    (hx : ∀ x ∈ xs, ofTy D t x = true) (hy : ∀ y ∈ ys, ofTy D t y = true)
    (e : ∀ v ∈ xs, ∀ w ∈ xs, Before xs v w ↔ Before ys v w) :
    F "std.sets.in_order_of" [t] [.list xs, .list ys] = tt := by
  refine ((a.gives _ (by simp [reads])).eq rfl [t] _ rfl ?_
    (in_order_of_body hx (fun zs hz v hv w hw => ?_) rfl) (by simp)).trans (by simpa using e)
  · simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, ofTy_list.2 ⟨xs, rfl, by simpa [Ty.subst] using hx⟩,
      _, _, rfl, ofTy_list.2 ⟨ys, rfl, by simpa [Ty.subst] using hy⟩, rfl⟩
  · rcases hz with rfl | rfl
    · exact precedes_gives a hx (hx v hv) (hx w hw)
    · exact precedes_gives a hy (hx v hv) (hx w hw)

theorem is_whole_gives (a : Answers D F) (q : Rat) :
    F "std.num.is_whole" [] [.num q] = .bool (decide ((q.floor : Rat) = q)) := by
  refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_ (is_whole_body (a.floor q) rfl)
    (by simp)
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨_, _, rfl, ofTy_ratio.2 ⟨q, rfl⟩, rfl⟩

theorem bytes_gives (a : Answers D F) {ns : List Value} (hn : ∀ v ∈ ns, ofTy D .int v = true) :
    F "list such that 4a6a9dae6600f52e" [] [.list ns] = .bool (bytes ns) := by
  refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_
    (bytes_body hn (fun n => ?_) rfl) (by simp)
  · simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, ofTy_list.2 ⟨_, rfl, hn⟩, rfl⟩
  · refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_ (byte_body rfl)
      (by simp)
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, ofTy_int.2 ⟨n, rfl⟩, rfl⟩

theorem stored_bytes (a : Answers D F) {v : Value} :
    F "list such that 4a6a9dae6600f52e" [] [storedV v] = tt := by
  refine (bytes_gives a fun x h => ?_).trans (by simp [bytes]; exact .inr (by decide))
  rw [List.eq_of_mem_replicate h]; exact ofTy_int.2 ⟨0, rfl⟩

theorem some_text_gives (a : Answers D F) (s : String) :
    F "text such that 7ba28aae057e6e87" [] [.text s] = .bool (decide (s ≠ "")) := by
  refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_
    (some_text_body rfl) (by simp)
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, rfl⟩

theorem join_gives (a : Answers D F) (sep : String) (ls : List (List Char)) :
    F "std.strings.join" [] [texts ls, .text sep] = ofChars (joinC sep.toList ls) := by
  induction ls with
  | nil =>
    refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_
      (join_body (fun _ _ h => by simp at h) rfl) (by simp [ofChars])
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, texts_ty, _, _, rfl, ofTy_text.2 ⟨_, rfl⟩, rfl⟩
  | cons l ls ih =>
    refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_
      (join_body (fun _ _ h => by cases h; exact ih) rfl) (by simp [ofChars])
    simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
    exact ⟨_, _, rfl, texts_ty, _, _, rfl, ofTy_text.2 ⟨_, rfl⟩, rfl⟩

theorem made_of_gives (a : Answers D F) (s l : String) :
    F "std.strings.made_of" [] [.text s, .text l] =
      .bool (decide (∀ c ∈ s.toList, c ∈ l.toList)) := by
  refine (a.gives _ (by simp [reads])).eq rfl [] _ rfl ?_ (made_of_body rfl) (by simp)
  simp only [Typed, List.map, ofTyZ_cons, ofTyZ_nil]
  exact ⟨_, _, rfl, ofTy_text.2 ⟨_, rfl⟩, _, _, rfl, ofTy_text.2 ⟨_, rfl⟩, rfl⟩

theorem values : fact.«promise(std.sets.values)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_map]
  rintro _ ⟨ks, vs, rfl, hs, hl, hk, hv⟩
  right
  have hk : ∀ k ∈ ks, k ≠ .bad := fun k h => not_bad (hk k h)
  have hv : ∀ v ∈ vs, v ≠ .bad := fun v h => not_bad (hv v h)
  fair [lengthV, members?, andV_tt]
  refine ⟨⟨hl.symm, ?_⟩, ?_⟩
  · rw [den_every_of (vs := ks) (by fair [members?])]
    intro k h
    obtain ⟨v, e⟩ : ∃ v, lookupV k ks vs = some v :=
      Option.ne_none_iff_exists'.1 (fun e => (lookupV_none hl).1 e h)
    fair [members?, e, optV, Ne.symm (hk k h)]
    rw [den_list_of (vs := vs) (g := someV) (by fair [members?])
      (fun v h => by fair [Ne.symm (hv v h)])]
    simpa [members?] using (lookupV_mem e).2
  · rw [den_every_of (vs := vs) (by fair [members?])]
    intro v h
    rw [den_some_of (vs := ks) (by fair [members?])]
    obtain ⟨k, m, e⟩ := lookupV_of hs hl h
    exact ⟨k, m, by fair [e, optV, Ne.symm (hk k m), Ne.symm (hv v h)]⟩

theorem dedupe (a : Answers D F) :
    fact.«promise(std.sets.dedupe)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, hx⟩
  right
  have hx : ∀ x ∈ xs, ofTy D t x = true := by simpa using hx
  have hd : ∀ x ∈ onceEach [] xs, ofTy D t x = true := fun x h => hx x (mem_onceEach.1 h).1
  have e := in_order_of_gives a hd hx (fun v _ w _ => before_onceEach (by simp) (by simp))
  fair [andV_tt, distinct_gives a hd, e, nodup_onceEach, canon_ext, mem_onceEach]

theorem count_nat {n : Nat} : count? (.num (n : Rat)) = some n := by simp [count?, int?]

theorem ordered_union (a : Answers D F) :
    fact.«promise(std.sets.ordered_union)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  simp only [den_every_ty, Ty.subst, ofTy_list]
  rintro _ ⟨xs, rfl, hx⟩
  right
  rintro _ ⟨ys, rfl, hy⟩
  right
  have hx : ∀ x ∈ xs, ofTy D t x = true := by simpa using hx
  have hy : ∀ y ∈ ys, ofTy D t y = true := by simpa using hy
  have hd : ∀ x ∈ onceEach xs ys, ofTy D t x = true := fun x h => hy x (mem_onceEach.1 h).1
  have e := in_order_of_gives a hd hy
    (fun v hv w hw => before_onceEach (mem_onceEach.1 hv).2 (mem_onceEach.1 hw).2)
  fair [andV_tt, lengthV, members?, count_nat, distinct_gives a hd, e, nodup_onceEach, setsV,
    canon_ext, mem_onceEach]

theorem entries : fact.«promise(std.sets.entries)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_map]
  rintro _ ⟨ks, vs, rfl, hs, hl, hk, hv⟩
  right
  have hk : ∀ k ∈ ks, .bad ≠ k := fun k h => Ne.symm (not_bad (hk k h))
  have hv : ∀ v ∈ vs, .bad ≠ v := fun v h => Ne.symm (not_bad (hv v h))
  let es := canon ((ks.zip vs).map (fun p => pairV p.1 p.2))
  have hes : ∀ e ∈ es, ∃ k v, e = pairV k v ∧ k ∈ ks ∧ v ∈ vs ∧ lookupV k ks vs = some v := by
    intro e he
    obtain ⟨⟨k, v⟩, hp, rfl⟩ := List.mem_map.1 (mem_canon.1 he)
    exact ⟨k, v, rfl, (List.of_mem_zip hp).1, (List.of_mem_zip hp).2, (lookupV_zip hs hl).1 hp⟩
  fair [andV_tt]
  refine ⟨?_, ?_⟩
  · rw [den_every_of (vs := es) (by fair [members?, es])]
    intro e he
    obtain ⟨k, v, rfl, mk, mv, e⟩ := hes e he
    fair [e, optV, hk k mk, hv v mv, partV]
  · rw [den_every_of (vs := ks) (by fair [members?])]
    intro k mk
    obtain ⟨v, e⟩ : ∃ v, lookupV k ks vs = some v :=
      Option.ne_none_iff_exists'.1 (fun e => (lookupV_none hl).1 e mk)
    have he : pairV k v ∈ es :=
      mem_canon.2 (List.mem_map.2 ⟨(k, v), (lookupV_zip hs hl).2 e, rfl⟩)
    let g : Value → Value := fun e => pairV (partV 0 0 e) (someV (partV 0 1 e))
    have hg : ∀ e ∈ es, _ := fun e he => hes e he
    fair [e, optV, hk k mk, members?, hv v (lookupV_mem e).2]
    rw [den_set_of (vs := es) (g := g) (by fair [members?, es]) (by
      intro e he
      obtain ⟨k, v, rfl, mk, mv, e⟩ := hes e he
      fair [g, partV, hk k mk, hv v mv])]
    simp only [mem_canon, List.mem_map]
    simp
    exact ⟨_, he, by simp [g, partV]⟩

theorem rank (a : Answers D F) :
    fact.«promise(std.sets.rank)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  rw [den_every_ty]
  intro v hv
  right
  rw [den_every_ty]
  intro w hw
  right
  have nv := Ne.symm (not_bad hv)
  have nw := Ne.symm (not_bad hw)
  fair [nv, nw, a.rank]
  exact (Decidable.em _).symm.imp id Value.number_inj

theorem floor (a : Answers D F) :
    fact.«promise(std.num.floor)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨q, rfl⟩
  right
  fair [a.floor, int, andV_tt]
  exact ⟨Rat.floor_le q, Rat.lt_floor⟩

theorem denominator (a : Answers D F) :
    fact.«promise(std.num.denominator)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_ratio]
  rintro _ ⟨q, rfl⟩
  right
  have e : q * (q.den : Rat) = (q.num : Rat) := mul_den q
  fair [a.denominator, is_whole_gives a, andV_tt, e, Rat.floor_intCast]
  refine ⟨⟨by exact_mod_cast q.den_pos, ?_⟩, ?_⟩
  · by_cases w : (q.floor : Rat) = q
    · right; rw [← w]; rfl
    · exact .inl w
  · rw [den_every_ty]
    rintro _ hv
    obtain ⟨n, rfl⟩ := ofTy_int.1 hv
    right
    fair [a.denominator, is_whole_gives a]
    by_cases p : 0 < n ∧ n < (q.den : Int)
    · right
      intro w
      obtain ⟨k, rfl⟩ := Int.eq_ofNat_of_zero_le (Int.le_of_lt p.1)
      have := Nat.le_of_dvd (by omega) (den_dvd_of_whole (k := k)
        (m := (q * ((k : Int) : Rat)).floor) (by exact_mod_cast w.symm))
      omega
    · left
      by_cases z : 0 < n
      · exact .inr fun l => p ⟨z, by exact_mod_cast l⟩
      · exact .inl fun l => z (by exact_mod_cast l)

theorem reach (a : Answers D F) :
    fact.«promise(std.graph.reach)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  simp only [den_every_ty, Ty.subst, ofTy_set]
  rintro _ ⟨es, rfl, so, he⟩
  right
  rintro _ ⟨s, rfl, ss, hs⟩
  right
  change den (semOf D F) [("parameter 0 of std.graph.reach", t)] _ _ = tt
  have hs : ∀ x ∈ s, ofTy D t x = true := hs
  have he : ∀ x ∈ es, ofTy D (.data "std.graph.edge" [t]) x = true := he
  have ends {e : Value} (h : e ∈ es) : ∃ a b, e = .make 0 "std.graph.edge" [a, b] ∧
      .bad ≠ a ∧ .bad ≠ b ∧ (a, b) ∈ es.filterMap edge? := by
    obtain ⟨a, b, rfl, ha, hb⟩ := (edge_ty a.families).1 (he e h)
    exact ⟨a, b, rfl, Ne.symm (not_bad ha), Ne.symm (not_bad hb), List.mem_filterMap.2 ⟨_, h, rfl⟩⟩
  have hl : (es.filterMap edge?).length ≤ es.length := List.length_filterMap_le ..
  have hr : F "std.graph.reach" [t] [.set es, .set s] =
      .set (canon (reachL es.length (es.filterMap edge?) s)) := by rw [a.reach]; rfl
  fair [andV_tt, hr, setsV, members?]
  refine ⟨⟨fun v h => reachL_from h, ?_⟩, ?_⟩
  · rw [den_every_of (vs := es) (by fair [members?])]
    intro e h
    obtain ⟨a, b, rfl, na, nb, m⟩ := ends h
    fair [hr, na, nb, members?]
    exact Decidable.or_iff_not_imp_left.2 fun h => reachL_closed hl m (by simpa using h)
  · rw [den_every_ty]
    intro v hv
    obtain ⟨c, rfl, -, -⟩ := ofTy_set.1 hv
    right
    have l : den (semOf D F) [("parameter 0 of std.graph.reach", t)]
        (.loop .every ["edge8"] (.members (.var "set2")) []
          [.op .implies [.op .member [.part 0 "std.graph.edge" 0 "from" (.var "edge8"), .var "set7"],
            .op .member [.part 0 "std.graph.edge" 1 "to" (.var "edge8"), .var "set7"]]] [])
        (("set7", .set c) :: ("set4", .set s) :: ("set2", .set es) :: ρ) =
        .bool (es.all fun e => (edge? e).all fun e => !decide (e.1 ∈ c) || decide (e.2 ∈ c)) := by
      refine den_every_is (by fair [members?]) fun e h => ?_
      obtain ⟨a, b, rfl, na, nb, m⟩ := ends h
      fair [na, nb, members?, edge?]
    fair [hr, l, setsV, members?, -List.all_eq_true]
    by_cases h : (∀ v ∈ s, v ∈ c) ∧ ∀ e ∈ es.filterMap edge?, e.1 ∈ c → e.2 ∈ c
    · exact .inr (by simpa using reachL_least h.1 h.2)
    · left
      by_cases hc : ∀ v ∈ s, v ∈ c
      · right
        obtain ⟨e, m, h1, h2⟩ : ∃ e ∈ es.filterMap edge?, e.1 ∈ c ∧ e.2 ∉ c :=
          Classical.byContradiction fun no => h ⟨hc, fun e m h1 =>
            Classical.byContradiction fun h2 => no ⟨e, m, h1, h2⟩⟩
        obtain ⟨x, hx, ex⟩ := List.mem_filterMap.1 m
        exact ⟨x, hx, by simp [ex, h1, h2]⟩
      · left; simpa using hc

theorem stored (a : Answers D F) :
    fact.«promise(std.formats.stored)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  rw [den_every_ty]
  intro v hv
  right
  have nv := Ne.symm (not_bad hv)
  have hv : ofTy D t v = true := by simpa [Ty.subst] using hv
  fair [nv, a.stored, a.read_stored, stored_bytes a, andV_tt, readV_stored hv]
  simp [storedV]

theorem read_stored (a : Answers D F) :
    fact.«promise(std.formats.read_stored)».Holds D F ρ := by
  intro tys ht
  obtain ⟨t, rfl⟩ : ∃ t, tys = [t] := List.length_eq_one_iff.1 ht
  rw [den_every_ty]
  intro b hb
  right
  have nb := Ne.symm (not_bad hb)
  by_cases e : ∃ v, ofTy D t v = true ∧ storedV v = b
  · have r : readV D t b = someV e.choose := by rw [readV, dite_eq_left e]
    have w := e.choose_spec.2
    have nc := Ne.symm (not_bad e.choose_spec.1)
    fair [nb, a.stored, a.read_stored, r, w, nc]
  · have r : readV D t b = noneV := by rw [readV, dite_eq_right e]
    fair [nb, a.read_stored, r]

theorem chars (a : Answers D F) :
    fact.«promise(std.strings.chars)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨s, rfl⟩
  right
  have j : F "std.strings.join" [] [.list (s.toList.map fun c => .text (String.singleton c)), .text ""] =
      .text s := by
    have := join_gives a "" (s.toList.map fun c => [c])
    simpa [texts, Function.comp_def, ofChars, joinC_chars] using this
  fair [textOp, lengthV, members?, andV_tt, j, ofChars]
  rw [den_every_of (vs := s.toList.map fun c => .text (String.singleton c))
    (by fair [members?, textOp, ofChars])]
  intro v hv
  obtain ⟨c, -, rfl⟩ := List.mem_map.1 hv
  fair [lengthV]
  rfl

theorem decimal : fact.«promise(std.strings.decimal)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_int]
  rintro _ ⟨n, rfl⟩
  right
  have i : int? (.num (n : Rat)) = some n := by simp [int?]
  have p : parseDecimalC n.repr.toList = some (n : Rat) := parse_decimal_back n
  fair [i, textOp, textOp2, p, optV, andV_tt]
  by_cases z : 0 ≤ n
  · right
    obtain ⟨ne, digits⟩ := decimal_digits z
    have no {c : Char} (h : c.isDigit = false) : cutC [c] n.repr.toList = none :=
      cutC_absent fun m => by simp [digits _ m] at h
    refine ⟨⟨⟨no rfl, no rfl⟩, no rfl⟩, ?_⟩
    cases h : n.repr.toList with
    | nil => exact absurd h ne
    | cons c cs =>
      have := digit_cases.1 (digits c (by simp [h]))
      simp only [List.cons_prefix_cons, List.nil_prefix, and_true]
      grind
  · left; norm_cast

theorem path_of (a : Answers D F) :
    fact.«promise(std.strings.path_of)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨s, rfl⟩
  right
  fair [a.path_of, path_text_gives a]

theorem hex_of (a : Answers D F) :
    fact.«promise(std.strings.hex_of)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨s, rfl⟩
  right
  fair [a.hex_of, ofChars, made_of_gives a, andV_tt]
  refine ⟨fun c m => by simpa using hexOf_digits m, ?_⟩
  rw [den_every_ty]
  rintro _ h
  obtain ⟨o, rfl⟩ := ofTy_text.1 h
  right
  fair [a.hex_of, ofChars]
  by_cases e : hexOf o.toList = hexOf s.toList
  · exact .inr (String.toList_inj.1 (hexOf_inj e))
  · exact .inl fun h => e (by simpa using congrArg String.toList h)

theorem split (a : Answers D F) :
    fact.«promise(std.strings.split)».Holds D F ρ := by
  intro tys _
  simp only [den_every_ty, Ty.subst, ofTy_text]
  rintro _ ⟨s, rfl⟩
  right
  rintro _ ⟨sep, rfl⟩
  by_cases z : sep = ""
  · left; fair [some_text_gives a, z]
  right
  have hs : sep.toList ≠ [] := by simpa using z
  have g : F "std.strings.join" [] [.list ((partsC sep.toList s.toList.length s.toList).map ofChars),
      .text sep] = .text s := by
    have := join_gives a sep (partsC sep.toList s.toList.length s.toList)
    rw [joinC_parts] at this
    simpa [texts, ofChars] using this
  have p := partsC_step hs s.toList
  have l : den (semOf D F) [] (.loop .every ["text5"]
      (.members (.op .split [.var "text2", .var "text4"])) []
      [.op .not [.op .contains [.var "text5", .var "text4"]]] [])
      (("text4", .text sep) :: ("text2", .text s) :: ρ) = tt := by
    rw [den_every_of (vs := (partsC sep.toList s.toList.length s.toList).map ofChars)
      (by fair [members?, textOp2, z, texts])]
    intro v hv
    obtain ⟨c, hc, rfl⟩ := List.mem_map.1 hv
    fair [textOp2, ofChars, partsC_free hs (Nat.le_refl _) hc]
  cases e : cutC sep.toList s.toList with
  | none =>
    rw [e] at p
    rw [p] at g
    simp only [List.map_cons, List.map_nil, ofChars, String.ofList_toList] at g
    fair [textOp2, z, texts, g, l, e, p, andV_tt, optV, ofChars, some_text_gives a]
  | some r =>
    rw [e] at p
    rw [p] at g
    simp only [List.map_cons, ofChars] at g
    fair [textOp2, z, texts, g, l, e, p, andV_tt, optV, ofChars, some_text_gives a]

end std
end FairCore
