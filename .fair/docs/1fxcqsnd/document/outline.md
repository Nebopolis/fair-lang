## The stages and their crates

```fair
pub enum Stage = foundation | reading | meaning | proving | facade | machines | command
```
```fair
pub enum Crate =
| fair_derive_names
| fair_derive
| fair_form
| fair_base
| fair_os
| fair_lang_derive
| fair_lang_base
| fair_syntax
| fair_core_ids
| fair_names
| fair_types
| fair_value
| fair_terms
| fair_sema
| fair_elab
| fair_interp
| fair_extra
| fair_std
| fair_solve
| fair_prove
| fair_core
| fair_compare
| fair_deliver
| fair_check
| fair_edit
| fair_lang
| fair_model
| fair_cli
```
```fair
pub fn stage_of(c: Crate) → Stage
  | fair_derive_names → Stage.foundation
  | fair_derive → Stage.foundation
  | fair_form → Stage.foundation
  | fair_base → Stage.foundation
  | fair_os → Stage.foundation
  | fair_lang_derive → Stage.reading
  | fair_lang_base → Stage.reading
  | fair_syntax → Stage.reading
  | fair_core_ids → Stage.reading
  | fair_names → Stage.reading
  | fair_edit → Stage.meaning
  | fair_types → Stage.meaning
  | fair_value → Stage.meaning
  | fair_terms → Stage.meaning
  | fair_sema → Stage.meaning
  | fair_elab → Stage.meaning
  | fair_interp → Stage.meaning
  | fair_extra → Stage.meaning
  | fair_std → Stage.meaning
  | fair_deliver → Stage.meaning
  | fair_solve → Stage.proving
  | fair_prove → Stage.proving
  | fair_core → Stage.proving
  | fair_compare → Stage.proving
  | fair_check → Stage.proving
  | fair_lang → Stage.facade
  | fair_model → Stage.machines
  | fair_cli → Stage.command
```
```fair
pub fn uses(c: Crate) → set[Crate]
  | fair_derive_names → {}
  | fair_derive → { Crate.fair_derive_names }
  | fair_form → {}
  | fair_base → { Crate.fair_derive, Crate.fair_derive_names, Crate.fair_form }
  | fair_os → { Crate.fair_base, Crate.fair_form }
  | fair_lang_derive → {}
  | fair_lang_base → { Crate.fair_base, Crate.fair_lang_derive }
  | fair_syntax → { Crate.fair_base, Crate.fair_lang_base, Crate.fair_lang_derive }
  | fair_core_ids → { Crate.fair_base, Crate.fair_lang_base, Crate.fair_syntax }
  | fair_names → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_core_ids,
      Crate.fair_lang_derive,
      Crate.fair_syntax
    }
  | fair_types → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_core_ids,
      Crate.fair_lang_derive,
      Crate.fair_names,
      Crate.fair_syntax
    }
  | fair_value → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_names,
      Crate.fair_types,
      Crate.fair_syntax
    }
  | fair_terms → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_core_ids,
      Crate.fair_lang_derive,
      Crate.fair_names,
      Crate.fair_syntax,
      Crate.fair_types,
      Crate.fair_value
    }
  | fair_sema → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_lang_derive,
      Crate.fair_core_ids,
      Crate.fair_names,
      Crate.fair_types,
      Crate.fair_value,
      Crate.fair_terms,
      Crate.fair_syntax
    }
  | fair_elab → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_core_ids,
      Crate.fair_lang_derive,
      Crate.fair_names,
      Crate.fair_sema,
      Crate.fair_syntax,
      Crate.fair_terms,
      Crate.fair_types,
      Crate.fair_value
    }
  | fair_interp → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_lang_derive,
      Crate.fair_names,
      Crate.fair_sema,
      Crate.fair_syntax,
      Crate.fair_terms,
      Crate.fair_types,
      Crate.fair_value
    }
  | fair_extra → { Crate.fair_base }
  | fair_std → {
      Crate.fair_elab,
      Crate.fair_extra,
      Crate.fair_interp,
      Crate.fair_sema,
      Crate.fair_value,
      Crate.fair_names,
      Crate.fair_syntax,
      Crate.fair_lang_derive,
      Crate.fair_base
    }
  | fair_solve → { Crate.fair_base, Crate.fair_lang_base }
  | fair_prove → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_sema,
      Crate.fair_interp,
      Crate.fair_terms,
      Crate.fair_value,
      Crate.fair_solve
    }
  | fair_core → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_names,
      Crate.fair_value,
      Crate.fair_terms,
      Crate.fair_sema,
      Crate.fair_interp,
      Crate.fair_prove
    }
  | fair_compare → { Crate.fair_lang_base, Crate.fair_core }
  | fair_deliver → {
      Crate.fair_base,
      Crate.fair_interp,
      Crate.fair_lang_base,
      Crate.fair_sema,
      Crate.fair_names,
      Crate.fair_std,
      Crate.fair_syntax,
      Crate.fair_lang_derive
    }
  | fair_check → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_syntax,
      Crate.fair_sema,
      Crate.fair_interp,
      Crate.fair_names,
      Crate.fair_types,
      Crate.fair_prove,
      Crate.fair_core,
      Crate.fair_compare,
      Crate.fair_deliver,
      Crate.fair_lang_derive
    }
  | fair_edit → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_form,
      Crate.fair_syntax,
      Crate.fair_sema,
      Crate.fair_names
    }
  | fair_lang → {
      Crate.fair_base,
      Crate.fair_lang_base,
      Crate.fair_syntax,
      Crate.fair_sema,
      Crate.fair_terms,
      Crate.fair_core,
      Crate.fair_interp,
      Crate.fair_elab,
      Crate.fair_names,
      Crate.fair_types,
      Crate.fair_value,
      Crate.fair_deliver,
      Crate.fair_std,
      Crate.fair_check,
      Crate.fair_prove,
      Crate.fair_edit,
      Crate.fair_form
    }
  | fair_model → { Crate.fair_core, Crate.fair_form, Crate.fair_lang, Crate.fair_os }
  | fair_cli → {
      Crate.fair_base,
      Crate.fair_form,
      Crate.fair_lang,
      Crate.fair_model,
      Crate.fair_os
    }
```
```fair
fn stage_uses → set[graph.edge[Stage]] = sets.union_all(
  each c ∈ Crate
  · (
    each u ∈ uses(c)
    where stage_of(u) ≠ stage_of(c)
    · graph.edge { from = stage_of(c), to = stage_of(u) }
  )
)
```
```fair
rule r_no_stage_uses_one_that_uses_it must then graph.acyclic(stage_uses())
```
```fair
rule r_only_the_command_stands_on_everything must then ∀ c ∈ Crate · Crate.fair_cli ∉ uses(c)
```

## What a verdict says

```fair
pub enum EvidenceKind =
| computed
| vacuous
| proved
| satisfied
| unstated
| unwritten
| kept
| runs
| stated
| stated_undecided
| up_to
subset unshown = stated | stated_undecided | up_to
  pub op shows(self) → bool = self ∉ EvidenceKind.unshown
```
tie: carries har4b06b:src/verdict/ruling.rs <EvidenceKind as fmt::Display>::fmt
tie: carries har4b06b:src/verdict/ruling.rs EvidenceKind
tie: carries har4b06b:src/verdict/ruling.rs EvidenceKind::shows
```fair
pub opaque record Decided { pub goal: Goal, verdict: Verdict }
  pub op ruling(self) → Ruling = ruling_of(self.verdict)
  pub op decision(self) → Decision = self.ruling().decision()
  pub op laws(self) → set[Law] = laws_of(self.verdict)
  pub op unproved_law(self) → bool = (
      match (self.goal.law, self.ruling())
      | (none, _) → false
      | (_, Ruling.holds { @evidence }) → ¬ evidence.shows()
      | (_, _) → true
    )
  pub op undecided_call(self) → Claim? = (
      match self.verdict
      | Verdict.undecided { @why } when self.goal.form = GoalForm.can_take → why.call
      | _ → none
    )
```
tie: carries har4b06b:src/verdict.rs <Decided as PartialEq>::eq
tie: carries har4b06b:src/verdict.rs <Decided as std::fmt::Debug>::fmt
tie: carries har4b06b:src/verdict.rs Decided
tie: carries har4b06b:src/verdict.rs Decided::explanation
tie: carries har4b06b:src/verdict.rs Decided::goal
tie: carries har4b06b:src/verdict.rs Decided::of
tie: carries har4b06b:src/verdict.rs Decided::profile
tie: carries har4b06b:src/verdict.rs Decided::with_profile
tie: carries har4b06b:src/verdict.rs Decided::words
tie: carries har4b06b:src/verdict.rs against
tie: carries har4b06b:src/verdict.rs cited_list
tie: carries har4b06b:src/verdict.rs read_shown
tie: carries har4b06b:src/verdict.rs readable
tie: carries har4b06b:src/verdict/worded.rs Phrase
tie: carries har4b06b:src/verdict/worded.rs Phrase::map
tie: carries har4b06b:src/verdict.rs Decided::ruling
tie: tests har4b06b:src/prover/tests.rs decided_reports_evidence_and_blocker_kinds
tie: carries har4b06b:src/verdict.rs Decided::decision
tie: carries har4b06b:src/verdict.rs Decided::assumed
tie: carries har4b06b:src/verdict.rs Decided::laws
tie: carries har4b06b:src/verdict.rs Decided::stated_laws
tie: carries har4b06b:src/verdict.rs Decided::unproved_law
tie: carries har4b06b:src/verdict.rs Decided::undecided_call

## What is built once and kept

```fair
machine found_stage over stage.state on StageAsk initial unasked terminal built
  unasked on asked { @limits }
    | limits = default_limits → built do keep_what_was_found
    | else → stay
  built on asked → stay
  rule r_only_the_default_limits_give_the_answer_kept must then (
      kept_from = none ∨ kept_from = default_limits
    )
  rule r_an_answer_is_kept_once_built must then state = StageState.built ⇒ kept_from ≠ none
```
tie: carries tg5w6s9t:src/design.rs BareDesign
tie: carries tg5w6s9t:src/design.rs Design::compute_found
tie: carries tg5w6s9t:src/design.rs Design::found
tie: carries tg5w6s9t:src/design.rs Design::has_found
tie: carries tg5w6s9t:src/design.rs Design::ledger_with_limits
tie: carries tg5w6s9t:src/design.rs DesignRead

## What the list of findings guarantees

```fair
fn own_findings(design: Design) → list[Finding] ∈ list[Finding] where (
  (ids_are_single(design.files) ⇒ sets.distinct(each f ∈ self · f.key))
  ∧ (∀ f ∈ self · f.key.code ∈ codes_of(language_kinds) ∪ design.std.declared)
  ∧ (
    ∀ f ∈ self
    · match f.key.code.weight | Weight.fixed { @severity } → f.severity = severity | _ → true
  )
  ∧ (
    ∀ p ∈ design.unread()
    · ∃ f ∈ self · f.file = p ∧ f.key.code.kind.spelled = parse_word ∧ f.fails()
  )
  ∧ (
    ∀ name ∈ must_rules(design)
    · RowOutcome.breaks ∈ rows_about(design, name) ⇒ (∃ f ∈ self · f.severity = Severity.error)
  )
)
```
tie: carries tg5w6s9t:src/checked.rs LanguageFindings
tie: carries tg5w6s9t:src/checked.rs LanguageFindings::as_slice
tie: carries tg5w6s9t:src/design.rs <Design as fair_check::HoldsModel>::interpreted
tie: carries tg5w6s9t:src/design.rs Design::finalize_findings
tie: carries tg5w6s9t:src/design.rs Design::findings_selected
tie: carries tg5w6s9t:src/design.rs Design::unjoined
tie: carries tg5w6s9t:src/found.rs finding
tie: carries tg5w6s9t:src/found.rs followed
tie: carries tg5w6s9t:src/imported.rs Design::findings_on
tie: tests tg5w6s9t:src/design.rs tests::each_finding_shows_itself_under_a_key_of_its_own

## What the solver answers

```fair
pub enum Answer =
| proved { used: set[int] }
| refuted { model: Model }
| unanswered { why: Unanswered }
```
tie: carries 3w7e0emq:src/answer.rs Answer

## Where Z3 and Lean stand

```fair
pub record Questions {
  families: list[Family],
  functions: list[Function],
  facts: list[Shared],
  clashes: list[text],
  machines: list[Machine],
  goals: list[Goal]
}
  pub op script(self, question: Question, aim: Aim) → Result[Script, text] = write_script(
      self,
      question,
      aim
    )
```
tie: carries fpyqczw9:src/question.rs Questions
tie: carries fpyqczw9:src/record.rs Recorder::recorded
tie: carries fpyqczw9:src/smt.rs Questions::script
```fair
fn stands_of(verdict: Verdict, found: Found) → Stands
  | Verdict.left, Found.open { etc } → Stands.neither
  | Verdict.left, _ → Stands.further
  | _, Found.open { etc } → Stands.unmatched
  | Verdict.shown, Found.holds → Stands.same
  | Verdict.along_runs, Found.holds → Stands.same
  | Verdict.along_runs, Found.breaks → Stands.unmatched
  | Verdict.broken, Found.breaks → Stands.same
  | _, _ → Stands.otherwise_said
```
tie: carries m18fgyva:src/cross.rs CrossedGoal::stands

