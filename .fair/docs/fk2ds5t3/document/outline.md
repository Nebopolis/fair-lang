## Ask and edit

```fair
pub opaque record DesignChange { written: DesignFiles, removed: set[path] } where sets.disjoint(
  sets.keys(written),
  removed
)
  pub op is_empty(self) → bool = self.written = {} ∧ self.removed = {}
  pub op onto(self, files: DesignFiles) → DesignFiles
    rule r_onto_writes_the_change_and_keeps_the_rest must then (
          ∀ p ∈ path · lookup(result, p) = text_after(self, files, p)
        )
```
tie: carries tg5w6s9t:src/edit.rs DesignChange
tie: carries tg5w6s9t:src/edit.rs DesignChange::file_writes
tie: carries tg5w6s9t:src/edit.rs DesignChange::files
tie: carries tg5w6s9t:src/edit.rs DesignChange::write_to
tie: carries tg5w6s9t:src/edit.rs DesignChange::is_empty
tie: carries tg5w6s9t:src/edit.rs DesignChange::onto
```fair
pub record Compared { refused: list[Finding], notes: list[Finding], cleared: list[Finding] }
```
tie: carries tg5w6s9t:src/edit.rs Compared
```fair
pub opaque record Edit { was: Design, now: Design }
  pub op after(self) → Design = self.now
  pub op change(self) → DesignChange = change_between(self.was.files, self.now.files)
  pub op compared(self) → Compared = self.was.compared(self.now)
  pub op checked(self) → bool = self.compared().refused = []
```
tie: carries tg5w6s9t:src/edit.rs Edit
tie: carries tg5w6s9t:src/edit.rs Edit::of
tie: carries tg5w6s9t:src/edit.rs Edit::summary
tie: carries tg5w6s9t:src/edit.rs EditSummary
tie: carries tg5w6s9t:src/edit.rs Edit::after
tie: carries tg5w6s9t:src/edit.rs Edit::files
tie: carries tg5w6s9t:src/edit.rs Edit::change
tie: carries tg5w6s9t:src/edit.rs Edit::diff
tie: carries tg5w6s9t:src/edit.rs Edit::into_change
tie: carries tg5w6s9t:src/edit.rs Edit::compared
tie: carries tg5w6s9t:src/edit.rs Edit::checked
```fair
pub enum Taken = edit { edit: Edit } | refused { why: Untaken }
```
tie: carries tg5w6s9t:src/edit.rs Taken
```fair
pub enum Query =
| show { node: text }
| refs { node: text }
| grants { node: text }
| explain { node: text }
| `interface` { folders: list[text], as_view: bool }
| render { nodes: list[text], is_review: bool }
| shape { region: Region? }
| untyped
| open
| profile { filter: text? }
| diff { after: Design }
```
tie: carries tg5w6s9t:src/ask.rs Query
tie: carries tg5w6s9t:src/ask.rs Query::needs_notes
tie: carries tg5w6s9t:src/design.rs Design::profile
tie: carries tg5w6s9t:src/found.rs ProfileRow
tie: carries tg5w6s9t:src/found.rs matches_filter
tie: carries tg5w6s9t:src/found.rs profile_row
tie: carries tg5w6s9t:src/notes.rs Notes
tie: carries tg5w6s9t:src/notes.rs Notes::add_under
tie: carries tg5w6s9t:src/notes.rs Notes::under
tie: carries tg5w6s9t:src/notes.rs Section
tie: carries tg5w6s9t:src/notes.rs Section::parts
tie: carries tg5w6s9t:src/profile.rs ProfileOptions
tie: carries tg5w6s9t:src/profile.rs fmt_ms
tie: carries tg5w6s9t:src/profile.rs render
tie: carries tg5w6s9t:src/profile.rs row_cost
tie: carries tg5w6s9t:src/profile.rs write_attempt_searches
tie: carries tg5w6s9t:src/profile.rs write_row
tie: carries tg5w6s9t:src/profile.rs write_summary
tie: carries tg5w6s9t:src/views.rs <Attribute as fmt::Display>::fmt
tie: carries tg5w6s9t:src/views.rs <ReviewBrief as fmt::Display>::fmt
tie: carries tg5w6s9t:src/views.rs Attribute
tie: carries tg5w6s9t:src/views.rs AttributeSource
tie: carries tg5w6s9t:src/views.rs Brief
tie: carries tg5w6s9t:src/views.rs Brief::names
tie: carries tg5w6s9t:src/views.rs Brief::new
tie: carries tg5w6s9t:src/views.rs Brief::restate
tie: carries tg5w6s9t:src/views.rs Brief::restated
tie: carries tg5w6s9t:src/views.rs Design::attributes
tie: carries tg5w6s9t:src/views.rs Design::head
tie: carries tg5w6s9t:src/views.rs Design::kind_of
tie: carries tg5w6s9t:src/views.rs Design::review
tie: carries tg5w6s9t:src/views.rs Design::spreads
tie: carries tg5w6s9t:src/views.rs Design::tile
tie: carries tg5w6s9t:src/views.rs Design::types_named
tie: carries tg5w6s9t:src/views.rs Design::whole
tie: carries tg5w6s9t:src/views.rs Design::written
tie: carries tg5w6s9t:src/views.rs ReviewBrief
```fair
pub opaque record ReadAnswer { pub text: text, pub unfound: list[text] }
```
tie: carries tg5w6s9t:src/ask.rs <ReadAnswer as fmt::Display>::fmt
tie: carries tg5w6s9t:src/ask.rs ReadAnswer
tie: carries tg5w6s9t:src/ask.rs ReadAnswer::unfound

## Check a design

```fair
pub opaque record NoDesign { folder: path, lack: Lack }
  pub op missing(folder: path) → NoDesign = NoDesign { folder, lack = Lack.no_folder }
  pub op `of`(folder: path, files: set[path]) → NoDesign? = (
      match lack_of(folder, files) | none → none | @lack → NoDesign { folder, lack }
    )
  pub op takes_a_design(self) → bool = ¬ (self.lack is is_project)
```
tie: carries tg5w6s9t:src/no_design.rs <NoDesign as fair_base::Fails>::failure
tie: carries tg5w6s9t:src/no_design.rs NoDesign
tie: carries tg5w6s9t:src/no_design.rs NoDesign::missing
tie: carries tg5w6s9t:src/no_design.rs NoDesign::takes_a_design

## Check results

```fair
pub record FindingKey { code: DeclaredCode, place: FindingPlace, subject: text }
```
tie: carries tg5w6s9t:src/checked.rs <Escaped as Word>::word
tie: carries tg5w6s9t:src/checked.rs <FindingKey as Word>::word
tie: carries tg5w6s9t:src/checked.rs <SubjectKey as Word>::word
tie: carries tg5w6s9t:src/checked.rs ESCAPED
tie: carries tg5w6s9t:src/checked.rs Escaped
tie: carries tg5w6s9t:src/checked.rs FindingKey
tie: carries tg5w6s9t:src/checked.rs FindingKey::is_stated_row
tie: carries tg5w6s9t:src/checked.rs FindingKey::without_line
tie: carries tg5w6s9t:src/checked.rs PARTED
tie: carries tg5w6s9t:src/checked.rs SEPARATOR
tie: carries tg5w6s9t:src/checked.rs SubjectKey
tie: carries tg5w6s9t:src/checked.rs SubjectKey::ROW
tie: carries tg5w6s9t:src/checked.rs SubjectKey::WHOLE
tie: carries tg5w6s9t:src/checked.rs SubjectKey::found
tie: carries tg5w6s9t:src/checked.rs SubjectKey::stated
tie: carries tg5w6s9t:src/checked.rs Subjects
tie: carries tg5w6s9t:src/checked.rs escape
```fair
pub opaque record Finding {
  pub key: FindingKey,
  pub severity: Severity,
  file: path?,
  pub text: text
}
  pub op fails(self) → bool = self.severity.fails()
```
tie: carries tg5w6s9t:src/checked.rs <Bare as fair_base::Render<R>>::reference
tie: carries tg5w6s9t:src/checked.rs <Bare as fair_base::Render<R>>::text
tie: carries tg5w6s9t:src/checked.rs <Finding as fair_base::TypedText>::Ref
tie: carries tg5w6s9t:src/checked.rs <Finding as fair_base::TypedText>::render
tie: carries tg5w6s9t:src/checked.rs <Finding as fmt::Display>::fmt
tie: carries tg5w6s9t:src/checked.rs Bare
tie: carries tg5w6s9t:src/checked.rs Finding
tie: carries tg5w6s9t:src/checked.rs Finding::at
tie: carries tg5w6s9t:src/checked.rs Finding::core
tie: carries tg5w6s9t:src/checked.rs Finding::design_file
tie: carries tg5w6s9t:src/checked.rs Finding::key
tie: carries tg5w6s9t:src/checked.rs Finding::line
tie: carries tg5w6s9t:src/checked.rs Finding::node
tie: carries tg5w6s9t:src/checked.rs Finding::on
tie: carries tg5w6s9t:src/checked.rs Finding::render_line
tie: carries tg5w6s9t:src/checked.rs Finding::repository_path
tie: carries tg5w6s9t:src/checked.rs Finding::severity
tie: carries tg5w6s9t:src/checked.rs Finding::std_fault
tie: carries tg5w6s9t:src/checked.rs Finding::text
tie: carries tg5w6s9t:src/checked.rs Finding::ungraded
tie: carries tg5w6s9t:src/checked.rs Finding::unplaced
tie: carries tg5w6s9t:src/checked.rs Finding::unplaced::<Unplaced as fmt::Display>::fmt
tie: carries tg5w6s9t:src/checked.rs Finding::unplaced::Unplaced
tie: carries tg5w6s9t:src/checked.rs Finding::unregistered_deliverable
tie: carries tg5w6s9t:src/wherein.rs <Whereabouts as fmt::Display>::fmt
tie: carries tg5w6s9t:src/wherein.rs Where
tie: carries tg5w6s9t:src/wherein.rs Whereabouts
tie: carries tg5w6s9t:src/wherein.rs Whereabouts::as_design
```fair
pub opaque record Checked { design: Design, pub findings: list[Finding] }
  pub op passes(self) → bool = ¬ (∃ f ∈ self.findings · f.fails())
  pub op scope(self, words: text) → Result[Scoped, Error] = (
      match (is_path_of_names(words), region_of(self.design, words))
      | (true, Result.ok { value = @region }) → Result.ok { value = scoped(self, region) }
      | (true, Result.err { @error }) → Result.err { error }
      | _ → Result.err { error = Error.no_region { words } }
    )
```
tie: carries tg5w6s9t:src/checked.rs Checked
tie: carries tg5w6s9t:src/checked.rs Checked::scope

## Compare with Z3

```fair
pub record Z3 { seconds: (int where self ≥ 0), std: bool, at_once: (int where self ≥ 1) }
  pub op cross(self, judged: list[JudgedGoal]) → Result[Crossing, text]
  via observed { of = z3 }
    rule r_each_goal_is_asked_or_counted_as_not_asked must then (
          match result
          | Result.err { etc } → true
          | Result.ok { @value } → (
            length(value.goals) + (sum n ∈ sets.values(value.unasked) · n) ≥ length(judged)
            ∧ (∀ g ∈ value.goals · g.verdict = law_taken ∨ (∃ j ∈ judged · j.verdict = g.verdict))
          )
        )
```
tie: carries m18fgyva:src/cross.rs Z3

## Designs

```fair
pub opaque record Design { std: Std, files: DesignFiles }
  pub op load(std: Std, files: DesignFiles) → Design = Design { std, files }
  pub op load_allowing_unregistered(std: Std, files: DesignFiles) → Result[Design, Error] = (
      match std.with_unregistered(unknown_kinds(std, files))
      | Result.ok { value = @open } → Result.ok { value = Design { std = open, files } }
      | Result.err { @error } → Result.err { error }
    )
  pub op texts(self) → DesignFiles = self.files
  pub op unregistered_deliverables(self) → list[text] = self.std.unregistered_kinds()
  pub op unread(self) → set[path] = (
      each p ∈ fair_files(self.files) where ¬ text_reads(self.files, p) · p
    )
  pub op fmt(self, since: Design?) → Result[DesignChange, Error] = (
      match files_in_the_way(self)
      | @paths when paths ≠ {} → Result.err { error = Error.unread { paths } }
      | _ → Result.ok { value = change_between(self.files, formatted(self.files, since)) }
    )
  pub op check(self, base: Design?, stated: list[StatedFinding]) → Checked = Checked {
      design = self,
      findings = (
        shown_of(self, own_findings(self) ++ interface_findings(self, base)) ++ placed(self, stated)
      )
    }
  pub op check_with_limits(
      self,
      base: Design?,
      stated: list[StatedFinding],
      limits: ProverLimits
    ) → Checked
    rule r_the_limits_change_only_what_is_decided must then (
          result.design = self
          ∧ (limits = default_limits ⇒ result = self.check(base, stated))
          ∧ (self.unread() ≠ {} ⇒ ¬ result.passes())
        )
  pub op compared(self, after: Design) → Compared = impact_compared(self, after)
  pub op edit(self, request: EditRequest) → Result[Edit, Error]
    rule r_an_edit_is_of_this_design must then (
          match result
          | Result.ok { @value } → (
            value.was = self
            ∧ value.now.std = self.std
            ∧ value.now.unread() ⊆ self.unread()
            ∧ (
              ∀ p ∈ path
              · (
                p ≠ ids_table ∧ p ∉ files_asked(self, request)
                ⇒ lookup(value.now.files, p) = lookup(self.files, p)
              )
            )
          )
          | _ → true
        )
  pub op taken(self, written: WrittenText) → Result[Taken, Error] = taken_text(self, written)
  pub op region(self, words: text) → Result[Region, Error] = region_of(self, words)
  pub op ask(self, query: Query) → Result[ReadAnswer, Error] = answered(self, query)
  pub op poking(self, region: Region?) → list[Poked]
    rule r_a_scope_leaves_the_lines_outside_it_as_they_are must then (
          ∀ one ∈ result · match region | none → true | @r → in_region(self, r, one.file, one.node)
        )
  pub op sameness(self, base: Design) → Result[list[SameNode], Error] = same_nodes(self, base)
  pub op reach(self, base: Design) → set[NodeKey]
    rule r_a_change_reaches_itself_and_all_that_reads_it must then (
          changed_nodes(self, base) ⊆ result ∧ (∀ n ∈ result · readers_of(self, n) ⊆ result)
        )
  pub op open(self) → list[OpenItem]
    rule r_the_most_reached_comes_first must then (
          ∀ a, b ∈ result · sets.precedes(result, a, b) ⇒ a.nodes ≥ b.nodes
        )
  pub op statements(self, scope: set[NodeKey]) → list[DerivedObligation]
    rule r_an_empty_scope_is_the_whole_design must then (
          ∀ s ∈ result · scope = {} ∨ (match s.key | none → false | @key → key ∈ scope)
        )
  pub op eval_exprs_in(self, folder: path, exprs: list[text]) → list[Result[text, text]]
    rule r_each_expression_has_its_own_answer must then length(result) = length(exprs)
  pub op view_output(self, view: text, output: text) → Result[list[OutputMisfit], Error]
    rule r_a_view_that_is_not_there_is_refused must then (
          node_named(self, view) = none ⇒ result is err
        )
  pub op trace(self, key: NodeKey) → list[TracedStep]
    rule r_a_trace_breaks_only_where_no_rule_reads_the_node must then (
          result ≠ [] ∧ (∀ step ∈ result · step.holds ∨ (result = [step] ∧ step.subject = key))
        )
  pub op walk_from(self, region: Region?) → Walk
    rule r_a_walk_reads_each_node_in_one_layer must then sets.distinct(flatten(result.layers))
  pub op blinded(self) → Result[Blinded, Error]
    rule r_a_copy_is_whole_and_its_names_are_told_once must then (
          match result
          | Result.err { etc } → true
          | Result.ok { @value } → (
            self.unread() = {}
            ∧ value.copy.removed = {}
            ∧ sets.distinct(each one ∈ value.key · one.name)
            ∧ sets.distinct(each one ∈ value.key · one.word)
          )
        )
  pub op deliverables(self) → list[Deliverable]
    rule r_a_deliverable_is_of_a_kind_the_language_was_loaded_over must then (
          ∀ d ∈ result · d.kind ∈ self.std.kinds.names
        )
  pub op judged_questions(self) → Result[list[JudgedGoal], Error]
    rule r_each_goal_carries_what_the_checker_decided must then (
          match result
          | Result.err { @error } → error is std_broken ∨ error = Error.no_row
          | Result.ok { @value } → (∀ g ∈ value · g.verdict = verdict_word(g.outcome))
        )
  pub op costs(self, region: Region?) → list[CostEntry]
    rule r_the_costliest_command_comes_first must then (
          ∀ a, b ∈ result · sets.precedes(result, a, b) ⇒ a.rank ≤ b.rank
        )
  pub op covered_items(self, covers: set[NodeKey], excluded: set[NodeKey]) → Result[
      list[NodeKey],
      Error
    ]
    rule r_a_page_holds_nothing_it_leaves_out must then (
          match result
          | Result.err { etc } → true
          | Result.ok { @value } → sets.disjoint(sets.set_of(value), excluded)
        )
  pub op synthesize_vectors(self) → list[SynthesizedVector]
    rule r_a_vector_is_of_a_public_node must then ∀ v ∈ result · v.node ∈ public_nodes(self)
  pub op known_questions(self, with_std: bool, most: (int where self ≥ 0)) → list[KnownCall]
    rule r_no_function_is_asked_past_the_most must then (
          ∀ k ∈ result · length(each o ∈ result where o.function = k.function · o) ≤ most
        )
  pub op observed_nodes(self) → list[text]
    rule r_a_world_fact_is_listed_once must then sets.distinct(result)
  pub op scope_hygiene(self, nodes: set[NodeKey], read_outside: set[NodeKey]) → ScopeHygiene
    rule r_an_export_read_outside_is_used must then (
          sets.disjoint(result.unused_exports, read_outside)
          ∧ result.unused_exports ⊆ public_nodes(self)
        )
  pub op project_surface(self) → text ∈ text where starts_with(self, "# derived surface view\n")
```
tie: carries tg5w6s9t:src/design.rs <Design as fmt::Debug>::fmt
tie: carries tg5w6s9t:src/design.rs Design
tie: carries tg5w6s9t:src/design.rs Design::bare_interpreted
tie: carries tg5w6s9t:src/design.rs Design::declares
tie: carries tg5w6s9t:src/design.rs Design::designed
tie: carries tg5w6s9t:src/design.rs Design::interpreted
tie: carries tg5w6s9t:src/design.rs Design::is_modelled
tie: carries tg5w6s9t:src/design.rs Design::modelled
tie: carries tg5w6s9t:src/design.rs Design::load
tie: carries tg5w6s9t:src/design.rs Design::load_again
tie: carries tg5w6s9t:src/design.rs Design::of
tie: carries tg5w6s9t:src/design.rs Design::read
tie: carries tg5w6s9t:src/design.rs Design::read_in
tie: carries tg5w6s9t:src/design.rs Design::reload
tie: carries tg5w6s9t:src/design.rs Design::load_allowing_unregistered
tie: carries tg5w6s9t:src/design.rs Design::read_in_allowing_unregistered
tie: tests tg5w6s9t:src/design.rs tests::standalone_mode_checks_unregistered_deliverables_with_notes
tie: carries tg5w6s9t:src/design.rs Design::files
tie: carries tg5w6s9t:src/design.rs Design::sheets
tie: carries tg5w6s9t:src/design.rs Design::unregistered_deliverables
tie: carries tg5w6s9t:src/design.rs Design::unread
tie: carries tg5w6s9t:src/design.rs Design::fmt
tie: carries tg5w6s9t:src/design.rs Design::fmt_known
tie: carries tg5w6s9t:src/checked.rs Checked::files_read
tie: carries tg5w6s9t:src/checked.rs Checked::findings
tie: carries tg5w6s9t:src/checked.rs Checked::open
tie: carries tg5w6s9t:src/checked.rs Unjoined
tie: carries tg5w6s9t:src/checked.rs Unjoined::add
tie: carries tg5w6s9t:src/checked.rs Unjoined::findings
tie: carries tg5w6s9t:src/checked.rs Unjoined::findings_slice
tie: carries tg5w6s9t:src/checked.rs Unjoined::joined
tie: carries tg5w6s9t:src/checked.rs Unjoined::new
tie: carries tg5w6s9t:src/checked.rs Unjoined::open
tie: carries tg5w6s9t:src/design.rs Design::check
tie: carries tg5w6s9t:src/design.rs Design::check_with_limits
tie: carries tg5w6s9t:src/edit.rs Design::compared
tie: carries tg5w6s9t:src/edit.rs Design::compared_with_path
tie: carries tg5w6s9t:src/edit.rs Design::add_lines
tie: carries tg5w6s9t:src/edit.rs Design::edit
tie: tests tg5w6s9t:tests/edits.rs a_rename_keeps_the_key_and_rewrites_every_name_of_the_node
tie: carries tg5w6s9t:src/poke.rs <Pokes as fmt::Display>::fmt
tie: carries tg5w6s9t:src/poke.rs Design::poking
tie: carries tg5w6s9t:src/poke.rs OfNode
tie: carries tg5w6s9t:src/poke.rs OfNode::count
tie: carries tg5w6s9t:src/poke.rs Pokes
tie: carries tg5w6s9t:src/poke.rs Poking
tie: carries tg5w6s9t:src/poke.rs Poking::count
tie: carries tg5w6s9t:src/poke.rs Poking::poke
tie: carries tg5w6s9t:src/poke.rs Poking::reported
tie: carries tg5w6s9t:src/poke.rs one_line
tie: carries tg5w6s9t:src/poke.rs std_fault
tie: carries tg5w6s9t:src/same.rs Design::sameness
tie: carries tg5w6s9t:src/edit.rs Design::reach
tie: carries tg5w6s9t:src/edit.rs Design::resting_on
tie: carries tg5w6s9t:src/edit.rs EditReach
tie: carries tg5w6s9t:src/uses.rs closure
tie: tests tg5w6s9t:tests/edits.rs a_changed_case_reaches_its_function_and_each_function_that_rests_on_it
tie: carries tg5w6s9t:src/design.rs Design::holes
tie: carries tg5w6s9t:src/design.rs Design::open
tie: carries tg5w6s9t:src/design.rs Design::resting
tie: carries tg5w6s9t:src/uses.rs Uses::reaching
tie: carries tg5w6s9t:src/ask.rs Design::node_cost_budget
tie: carries tg5w6s9t:src/ask.rs Design::node_has_cost_table
tie: carries tg5w6s9t:src/obligations.rs Cut
tie: carries tg5w6s9t:src/obligations.rs Design::arm_leaves
tie: carries tg5w6s9t:src/obligations.rs Design::arm_pieces
tie: carries tg5w6s9t:src/obligations.rs Design::asked_obligations
tie: carries tg5w6s9t:src/obligations.rs Design::attr_target_node
tie: carries tg5w6s9t:src/obligations.rs Design::callable_statement
tie: carries tg5w6s9t:src/obligations.rs Design::collect_callable_statements
tie: carries tg5w6s9t:src/obligations.rs Design::collect_const_value_statements
tie: carries tg5w6s9t:src/obligations.rs Design::collect_invariant_statements
tie: carries tg5w6s9t:src/obligations.rs Design::collect_refinement_statements
tie: carries tg5w6s9t:src/obligations.rs Design::collect_rule_statements
tie: carries tg5w6s9t:src/obligations.rs Design::collect_std_attr_obligations
tie: carries tg5w6s9t:src/obligations.rs Design::constant_sides
tie: carries tg5w6s9t:src/obligations.rs Design::derived_obligations
tie: carries tg5w6s9t:src/obligations.rs Design::leaves
tie: carries tg5w6s9t:src/obligations.rs Design::obligations_in
tie: carries tg5w6s9t:src/obligations.rs Design::owes
tie: carries tg5w6s9t:src/obligations.rs Design::record_invariants
tie: carries tg5w6s9t:src/obligations.rs Design::refinement_statement
tie: carries tg5w6s9t:src/obligations.rs Design::rule_statement
tie: carries tg5w6s9t:src/obligations.rs Design::said
tie: carries tg5w6s9t:src/obligations.rs Design::split
tie: carries tg5w6s9t:src/obligations.rs Design::statement_key
tie: carries tg5w6s9t:src/obligations.rs Design::statement_terms
tie: carries tg5w6s9t:src/obligations.rs Leaf
tie: carries tg5w6s9t:src/obligations.rs Owes
tie: carries tg5w6s9t:src/obligations.rs RULE
tie: carries tg5w6s9t:src/obligations.rs Region
tie: carries tg5w6s9t:src/obligations.rs Region::whole
tie: carries tg5w6s9t:src/obligations.rs Set
tie: carries tg5w6s9t:src/obligations.rs Stated
tie: carries tg5w6s9t:src/obligations.rs Step
tie: carries tg5w6s9t:src/obligations.rs Term
tie: carries tg5w6s9t:src/obligations.rs Transition
tie: carries tg5w6s9t:src/obligations.rs collapse_ws
tie: carries tg5w6s9t:src/obligations.rs decl_is_outside_code
tie: carries tg5w6s9t:src/obligations.rs in_scope
tie: carries tg5w6s9t:src/obligations.rs invariant_id
tie: carries tg5w6s9t:src/obligations.rs matches_in
tie: carries tg5w6s9t:src/obligations.rs part_said
tie: carries tg5w6s9t:src/obligations.rs peel
tie: carries tg5w6s9t:src/obligations.rs put
tie: carries tg5w6s9t:src/obligations.rs put_sides
tie: carries tg5w6s9t:src/obligations.rs put_stated
tie: carries tg5w6s9t:src/obligations.rs refinement_id
tie: carries tg5w6s9t:src/obligations.rs rule_read
tie: carries tg5w6s9t:src/obligations.rs rule_statement_id
tie: carries tg5w6s9t:src/obligations.rs whole_id
tie: carries tg5w6s9t:src/obligations.rs written
tie: carries tg5w6s9t:src/obligations/inventory.rs <RuleDecision as fmt::Display>::fmt
tie: carries tg5w6s9t:src/obligations/inventory.rs <RuleInventory as fmt::Display>::fmt
tie: carries tg5w6s9t:src/obligations/inventory.rs Choice
tie: carries tg5w6s9t:src/obligations/inventory.rs Design::rule_decision
tie: carries tg5w6s9t:src/obligations/inventory.rs Exclusion
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleDecision
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleInventory
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleInventory::finish
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleInventory::record
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleLeaf
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleSource
tie: carries tg5w6s9t:src/obligations/inventory.rs RuleSource::retain_clauses
tie: carries tg5w6s9t:src/obligations/inventory.rs leaf_id
tie: carries tg5w6s9t:src/design.rs <ConstLiteral as fmt::Display>::fmt
tie: carries tg5w6s9t:src/design.rs <ConstStated as fair_base::TypedText>::Ref
tie: carries tg5w6s9t:src/design.rs <ConstStated as fair_base::TypedText>::render
tie: carries tg5w6s9t:src/design.rs <ConstStated as fmt::Display>::fmt
tie: carries tg5w6s9t:src/design.rs ConstLiteral
tie: carries tg5w6s9t:src/design.rs ConstStated
tie: carries tg5w6s9t:src/design.rs Design::const_evaluated
tie: carries tg5w6s9t:src/design.rs Design::const_stated
tie: carries tg5w6s9t:src/design.rs Design::eval_expr_in
tie: carries tg5w6s9t:src/design.rs Design::eval_exprs_in
tie: carries tg5w6s9t:src/design.rs Design::fixed_value
tie: carries tg5w6s9t:src/probes.rs Design::probed
tie: carries tg5w6s9t:src/probes.rs Probe
tie: carries tg5w6s9t:src/probes.rs ProbeGroup
tie: carries tg5w6s9t:src/probes.rs Probed
tie: carries tg5w6s9t:src/probes.rs Probed::probe
tie: carries tg5w6s9t:src/probes.rs Probed::with_expr
tie: carries tg5w6s9t:src/design.rs Design::view_output
tie: carries tg5w6s9t:src/output.rs <CommandOutput as Format>::Fault
tie: carries tg5w6s9t:src/output.rs <CommandOutput as Format>::read
tie: carries tg5w6s9t:src/output.rs CommandOutput
tie: tests tg5w6s9t:tests/view_output.rs a_view_with_a_layout_compares_the_output_and_a_view_with_none_is_an_error
tie: carries tg5w6s9t:src/trace.rs <Rests as fmt::Display>::fmt
tie: carries tg5w6s9t:src/trace.rs <Traced as fmt::Display>::fmt
tie: carries tg5w6s9t:src/trace.rs <TracedStep as fmt::Display>::fmt
tie: carries tg5w6s9t:src/trace.rs Design::discharged
tie: carries tg5w6s9t:src/trace.rs Design::shown_by
tie: carries tg5w6s9t:src/trace.rs Design::trace
tie: carries tg5w6s9t:src/trace.rs Rests
tie: carries tg5w6s9t:src/trace.rs Traced
tie: carries tg5w6s9t:src/trace.rs TracedRule
tie: carries tg5w6s9t:src/trace.rs TracedStep
tie: carries tg5w6s9t:src/walk.rs <Headed as fmt::Display>::fmt
tie: carries tg5w6s9t:src/walk.rs <Trust as fmt::Display>::fmt
tie: carries tg5w6s9t:src/walk.rs Design::headed
tie: carries tg5w6s9t:src/walk.rs Design::is_kind
tie: carries tg5w6s9t:src/walk.rs Design::layer
tie: carries tg5w6s9t:src/walk.rs Design::layers
tie: carries tg5w6s9t:src/walk.rs Design::opened
tie: carries tg5w6s9t:src/walk.rs Design::read_from
tie: carries tg5w6s9t:src/walk.rs Design::read_with
tie: carries tg5w6s9t:src/walk.rs Design::top_of
tie: carries tg5w6s9t:src/walk.rs Design::trust
tie: carries tg5w6s9t:src/walk.rs Design::walk_from
tie: carries tg5w6s9t:src/walk.rs Headed
tie: carries tg5w6s9t:src/walk.rs Layer
tie: carries tg5w6s9t:src/walk.rs Layers
tie: carries tg5w6s9t:src/walk.rs Reads
tie: carries tg5w6s9t:src/walk.rs Reads::above
tie: carries tg5w6s9t:src/walk.rs Reads::add
tie: carries tg5w6s9t:src/walk.rs Trust
tie: carries tg5w6s9t:src/walk.rs Walked
tie: carries tg5w6s9t:src/walk.rs listed
tie: carries tg5w6s9t:src/walk.rs reached
tie: tests tg5w6s9t:tests/walk.rs the_layers_start_at_what_no_other_reads
tie: carries tg5w6s9t:src/blind.rs Design::blinded
tie: carries tg5w6s9t:src/blind.rs Design::changed_by
tie: carries tg5w6s9t:src/blind.rs LETTERS
tie: carries tg5w6s9t:src/blind.rs Words
tie: carries tg5w6s9t:src/blind.rs Words::of
tie: carries tg5w6s9t:src/blind.rs lettered
tie: tests tg5w6s9t:tests/blind.rs the_key_gives_each_word_back_once
tie: carries tg5w6s9t:src/declares.rs DeclaredValue
tie: carries tg5w6s9t:src/declares.rs Declares
tie: carries tg5w6s9t:src/declares.rs Declares::each
tie: carries tg5w6s9t:src/declares.rs Declares::placed
tie: carries tg5w6s9t:src/declares.rs Declares::unread
tie: carries tg5w6s9t:src/delivered.rs <PartKeys as PartsOf>::part
tie: carries tg5w6s9t:src/delivered.rs Declares::checks
tie: carries tg5w6s9t:src/delivered.rs Declares::delivery
tie: carries tg5w6s9t:src/delivered.rs Declares::read
tie: carries tg5w6s9t:src/delivered.rs Declares::unread_field
tie: carries tg5w6s9t:src/delivered.rs Declares::unread_value
tie: carries tg5w6s9t:src/delivered.rs Declares::via_line
tie: carries tg5w6s9t:src/delivered.rs PartKeys
tie: carries tg5w6s9t:src/design.rs <Design as fair_check::HoldsDelivered>::delivered
tie: carries tg5w6s9t:src/design.rs Design::deliverables
tie: carries tg5w6s9t:src/design.rs Design::delivered
tie: carries tg5w6s9t:src/design.rs Design::imports
tie: carries tg5w6s9t:src/design.rs Design::judged_questions
tie: carries tg5w6s9t:src/design.rs Design::questions
tie: carries tg5w6s9t:src/design.rs Design::recorded_questions
tie: carries tg5w6s9t:src/design.rs Design::std_law_questions
tie: carries tg5w6s9t:src/costs.rs <Costs as Serialize>::serialize
tie: carries tg5w6s9t:src/costs.rs <Costs as fmt::Display>::fmt
tie: carries tg5w6s9t:src/costs.rs CostEntry
tie: carries tg5w6s9t:src/costs.rs Costs
tie: carries tg5w6s9t:src/costs.rs Costs::entries
tie: carries tg5w6s9t:src/costs.rs Design::costs
tie: carries tg5w6s9t:src/costs.rs Other
tie: carries tg5w6s9t:src/costs.rs Placed
tie: carries tg5w6s9t:src/costs.rs Row
tie: carries tg5w6s9t:src/costs.rs WeighedCost
tie: carries tg5w6s9t:src/costs.rs placed
tie: carries tg5w6s9t:src/design.rs Design::costed
tie: carries tg5w6s9t:src/docs.rs Design::build_doc_item
tie: carries tg5w6s9t:src/docs.rs Design::collect_visible_doc_nodes
tie: carries tg5w6s9t:src/docs.rs Design::covered_items
tie: carries tg5w6s9t:src/docs.rs Design::doc_diagrams
tie: carries tg5w6s9t:src/docs.rs Design::doc_display_name
tie: carries tg5w6s9t:src/docs.rs Design::extract_flow_edges
tie: carries tg5w6s9t:src/docs.rs Design::extract_type_relations
tie: carries tg5w6s9t:src/docs.rs Design::group_doc_members
tie: carries tg5w6s9t:src/docs.rs Design::is_excluded_doc_part
tie: carries tg5w6s9t:src/docs.rs DocConst
tie: carries tg5w6s9t:src/docs.rs DocDiagrams
tie: carries tg5w6s9t:src/docs.rs DocFlowEdge
tie: carries tg5w6s9t:src/docs.rs DocItem
tie: carries tg5w6s9t:src/docs.rs DocMachine
tie: carries tg5w6s9t:src/docs.rs DocTypeRelation
tie: carries tg5w6s9t:src/views.rs Design::facts
tie: carries tg5w6s9t:src/views.rs Design::folder_lines
tie: carries tg5w6s9t:src/views.rs Design::runs
tie: carries tg5w6s9t:src/views.rs Design::sections
tie: carries tg5w6s9t:src/views.rs Run
tie: carries tg5w6s9t:src/views.rs strip_fair_comments
tie: carries tg5w6s9t:src/vectors.rs <DesignVectorHooks as VectorHooks>::expression
tie: carries tg5w6s9t:src/vectors.rs <DesignVectorHooks as VectorHooks>::is_trivial_const_fn
tie: carries tg5w6s9t:src/vectors.rs <DesignVectorHooks as VectorHooks>::keyed
tie: carries tg5w6s9t:src/vectors.rs <DesignVectorHooks as VectorHooks>::reads_under
tie: carries tg5w6s9t:src/vectors.rs <DesignVectorHooks as VectorHooks>::whole_source
tie: carries tg5w6s9t:src/vectors.rs Design::synthesize_vectors
tie: carries tg5w6s9t:src/vectors.rs DesignVectorHooks
tie: carries tg5w6s9t:src/design.rs Design::known_questions
tie: carries tg5w6s9t:src/samples.rs Choices
tie: carries tg5w6s9t:src/samples.rs Choices::of
tie: carries tg5w6s9t:src/samples.rs DEEP
tie: carries tg5w6s9t:src/samples.rs KEPT
tie: carries tg5w6s9t:src/samples.rs Making
tie: carries tg5w6s9t:src/samples.rs Making::fields
tie: carries tg5w6s9t:src/samples.rs Making::fresh
tie: carries tg5w6s9t:src/samples.rs Making::keep
tie: carries tg5w6s9t:src/samples.rs Making::many
tie: carries tg5w6s9t:src/samples.rs Making::value
tie: carries tg5w6s9t:src/samples.rs TEXTS
tie: carries tg5w6s9t:src/samples.rs questions
tie: carries tg5w6s9t:src/ask.rs Design::observed_nodes
tie: carries tg5w6s9t:src/ask.rs Design::duplicate_store_files_in
tie: carries tg5w6s9t:src/ask.rs Design::duplicate_store_files_in::field_of
tie: carries tg5w6s9t:src/ask.rs Design::external_uses
tie: carries tg5w6s9t:src/ask.rs Design::holds_part
tie: carries tg5w6s9t:src/ask.rs Design::scope_hygiene
tie: carries tg5w6s9t:src/ask.rs Design::unused_exports_in
tie: carries tg5w6s9t:src/ask.rs DuplicateStoreFile
tie: carries tg5w6s9t:src/ask.rs ScopeHygiene
tie: carries tg5w6s9t:src/ask.rs join_store_steps
tie: carries tg5w6s9t:src/ask.rs read_store_step
tie: carries tg5w6s9t:src/surface.rs Design::project_surface
tie: carries tg5w6s9t:src/surface.rs FileProjector
tie: carries tg5w6s9t:src/surface.rs FileProjector::advance_multiline
tie: carries tg5w6s9t:src/surface.rs FileProjector::new
tie: carries tg5w6s9t:src/surface.rs FileProjector::push_line
tie: carries tg5w6s9t:src/surface.rs FileProjector::push_top
tie: carries tg5w6s9t:src/surface.rs TopBlock
tie: carries tg5w6s9t:src/surface.rs classify_top
tie: carries tg5w6s9t:src/surface.rs fn_signature
tie: carries tg5w6s9t:src/surface.rs head_keyword
tie: carries tg5w6s9t:src/surface.rs keep_child
tie: carries tg5w6s9t:src/surface.rs paren_delta
tie: carries tg5w6s9t:src/surface.rs project_file

## Errors

```fair
pub enum Error =
| std_broken { why: text }
| two_codes { code: DeclaredCode }
| language_word { code: DeclaredCode }
| two_words { code: DeclaredCode }
| unread { paths: (set[path] where self ≠ {}) }
| no_region { words: text }
| no_topic { word: text }
| none_named
| base_not_keyed
| row_in_doubt { of: Compares }
| no_row
| refused { why: text }
```
tie: carries tg5w6s9t:src/error.rs <Error as fair_base::Fails>::failure
tie: carries tg5w6s9t:src/error.rs Error
tie: carries tg5w6s9t:src/error.rs Error::edit
tie: carries tg5w6s9t:src/error.rs Failed
```fair
pub enum TableError =
| version_mismatch { found: text }
| malformed_row { line: (int where self ≥ 2) }
| io
```
tie: carries m18fgyva:src/probes/tables.rs <TableError as fmt::Display>::fmt
tie: carries m18fgyva:src/probes/tables.rs TableError
```fair
pub enum TraceFileFault = unreadable | not_text | missing
```
tie: carries m18fgyva:src/trace.rs <PlainText as Format>::Fault
tie: carries m18fgyva:src/trace.rs <PlainText as Format>::read
tie: carries m18fgyva:src/trace.rs <PlainText as Print>::print
tie: carries m18fgyva:src/trace.rs <TraceFileFault as std::fmt::Display>::fmt
tie: carries m18fgyva:src/trace.rs PlainText
tie: carries m18fgyva:src/trace.rs TraceFileFault

## Findings of your own

```fair
pub record StatedFinding { code: DeclaredCode, place: FindingPlace, row: text?, text: text }
```

## Machines that share events

```fair
pub fn check_interacting_products(machines: list[LoweredMachine], max_states: int) → list[
  (list[text], ProductOutcome)
] = (
  each cluster ∈ clusters(machines)
  · (each m ∈ cluster · m.source_name, check_product(cluster, max_states))
)
```
tie: carries m18fgyva:src/checker.rs check_interacting_products

## Probes

```fair
pub fn run_probe(spec: ProbeSpec, working_dir: path) → ProbeObservation = (
  match ended(spec, working_dir, timeout_of(spec)) | @end → observation(spec, end)
)
```
tie: carries m18fgyva:src/probes/runner.rs make_observation
tie: carries m18fgyva:src/probes/runner.rs run_probe
tie: carries m18fgyva:src/probes/runner.rs run_probes_dir

## Prover limits and goals

```fair
pub opaque record ProverLimits {
  work_budget: (int where self ≥ 1),
  timeline_points: (int where self ≥ 1)
}
  pub op with_work_budget(self, work_budget: (int where self ≥ 1)) → ProverLimits = _ {
      ...self,
      work_budget
    }
  pub op with_timeline_points(self, timeline_points: (int where self ≥ 1)) → ProverLimits = _ {
      ...self,
      timeline_points
    }
```
tie: carries har4b06b:src/prover.rs ProverLimits
tie: carries har4b06b:src/prover.rs ProverLimits::run_steps
tie: carries har4b06b:src/prover.rs ProverLimits::timeline_points
tie: carries har4b06b:src/prover.rs ProverLimits::work_budget
tie: carries har4b06b:src/prover.rs ProverLimits::with_work_budget
tie: carries har4b06b:src/prover.rs ProverLimits::with_timeline_points

## State machines

```fair
pub record MachineSpec {
  name: (text where self ≠ ""),
  states: list[text],
  initial: list[text],
  terminal: list[text],
  events: list[text],
  transitions: list[MachineTransition],
  exits: list[MachineCase],
  finite_fields: list[StateFieldSpec],
  defaults: map[text, text],
  inputs: list[StateFieldSpec],
  invariants: list[MachineInvariant],
  state_fields: list[text],
  phase_field: text?,
  refines: text?,
  losses: list[ModelLoss]
} where phase_field = none ∨ phase_field ∈ state_fields
  pub op stays(self) → list[MachinePair]
    rule r_a_pair_a_case_always_takes_is_no_stay must then (
          ∀ p ∈ result
          · (
            p.untaken = UntakenPair.stays
            ∧ ¬ (
              ∃ t ∈ self.transitions · t.from = p.state ∧ t.event = p.event ∧ t.binds ∧ t.guard = none
            )
            ∧ ¬ (∃ e ∈ self.exits · e.from = p.state ∧ e.event = p.event ∧ e.binds ∧ e.guard = none)
          )
        )
  pub op errors(self) → list[text] = flatten(
      each loss ∈ self.losses
      · match loss | ModelLoss.rests_on { @at, @error } → [at ++ ": " ++ error] | _ → []
    )
```
tie: carries tg5w6s9t:src/obligations.rs MachinePair
tie: carries tg5w6s9t:src/obligations.rs MachineRule
tie: carries tg5w6s9t:src/obligations.rs MachineSpec
tie: carries tg5w6s9t:src/obligations.rs MachineSpec::transition_ids
tie: carries tg5w6s9t:src/obligations.rs StateNodes
tie: carries tg5w6s9t:src/obligations.rs MachineSpec::stays
tie: carries tg5w6s9t:src/obligations.rs untaken
tie: carries tg5w6s9t:src/obligations.rs MachineSpec::errors
```fair
pub record LoweredMachine {
  source_name: (text where self ≠ ""),
  module_name: (text where is_tla_name(self)),
  states: list[text],
  initial: list[text],
  terminal: list[text],
  events: list[text],
  transitions: list[MachineTransition],
  exits: list[MachineCase],
  stays: list[MachinePair],
  finite_fields: list[StateFieldSpec],
  defaults: map[text, text],
  inputs: list[StateFieldSpec],
  invariants: list[MachineInvariant],
  state_fields: list[text],
  phase_field: text?,
  refines: text?,
  errors: list[text],
  tla: text,
  cfg: text
}
```
tie: carries m18fgyva:src/lower.rs LoweredMachine
```fair
pub interface ModelChecker
  op check(LoweredMachine) → CheckOutcome
```
tie: carries m18fgyva:src/checker.rs ModelChecker
tie: carries m18fgyva:src/checker.rs ModelChecker::check
tie: carries m18fgyva:src/checker.rs ModelChecker::name
```fair
pub enum CheckOutcome =
| passed {
    distinct_states: (int where self ≥ 0),
    unreachable_states: set[text],
    trap_cycles: set[set[text]],
    cut: Cut?
  }
| deadlock { state: text, trace: list[TraceStep] }
| violation { property: text, trace: list[TraceStep] }
| unavailable { reason: (text where self ≠ "") }
```
tie: carries m18fgyva:src/checker.rs CheckOutcome

## The language and its standard library

```fair
pub opaque record Declarations { kinds: Kinds, codes: list[list[DeclaredCode]] }
  pub op new(kinds: Kinds, codes: list[list[DeclaredCode]]) → Result[Declarations, Error] = (
      match DeclaredCode.twice(language_kinds ++ kinds.codes ++ codes)
      | none → Result.ok { value = Declarations { kinds, codes } }
      | @clash → Result.err { error = clash_error(clash) }
    )
```
tie: carries tg5w6s9t:src/language.rs Declarations
tie: carries tg5w6s9t:src/language.rs Declarations::declared
tie: carries tg5w6s9t:src/language.rs Declarations::kinds
tie: carries tg5w6s9t:src/language.rs Declarations::new
```fair
pub opaque record Std {
  kinds: Kinds,
  declared: set[DeclaredCode],
  imports: map[text, DesignFiles],
  unregistered: list[text]
}
  pub op load(declarations: Declarations) → Result[Std, Error]
    rule r_std_holds_every_declared_code must then (
          match result
          | Result.ok { value = @std } → (
            std.kinds = declarations.kinds
            ∧ std.declared = codes_of(declarations.kinds.codes ++ declarations.codes)
            ∧ std.imports = {}
            ∧ std.unregistered = []
          )
          | Result.err { @error } → error is std_broken
        )
  pub op with_imports(self, imports: map[text, DesignFiles]) → Result[Std, Error]
    rule r_imports_replace_those_mounted must then (
          match result
          | Result.ok { value = @std } → std = Std { ...self, imports = imports }
          | Result.err { @error } → error is std_broken
        )
  pub op with_unregistered(self, kinds: list[text]) → Result[Std, Error]
    rule r_unregistered_kinds_are_added_alone must then (
          match result
          | Result.ok { value = @std } → (
            std = Std { ...self, unregistered = kinds_allowed(self, kinds) }
          )
          | Result.err { @error } → error is std_broken
        )
  pub op unregistered_kinds(self) → list[text] = self.unregistered
  pub op topic(self, word: TopicWord?) → Result[Topic, Error] = (
      match word
      | none → Result.ok { value = Topic.index }
      | TopicWord.module { @name } when name ∉ module_names(self) → Result.err {
        error = Error.no_topic { word = "std." ++ name }
      }
      | @known → Result.ok { value = Topic.named { word = known } }
    )
  pub op reference(self, topic: Topic) → text ∈ text where self ≠ ""
```
tie: carries tg5w6s9t:src/design.rs Design::same_std
tie: carries tg5w6s9t:src/design.rs Design::std
tie: carries tg5w6s9t:src/language.rs <Std as fmt::Debug>::fmt
tie: carries tg5w6s9t:src/language.rs Std
tie: carries tg5w6s9t:src/language.rs Std::codes
tie: carries tg5w6s9t:src/language.rs Std::kinds
tie: carries tg5w6s9t:src/language.rs Std::language
tie: carries tg5w6s9t:src/language.rs Std::loaded
tie: carries tg5w6s9t:src/language.rs Std::same
tie: carries tg5w6s9t:src/language.rs all_words
tie: carries tg5w6s9t:src/language.rs Std::load
tie: carries tg5w6s9t:src/language.rs Std::load_with
tie: carries tg5w6s9t:src/language.rs Std::with_imports
tie: carries tg5w6s9t:src/language.rs Std::with_unregistered
tie: carries tg5w6s9t:src/language.rs Std::unregistered
tie: carries tg5w6s9t:src/language.rs Std::topic
tie: carries tg5w6s9t:src/language.rs <ReferencePart as std::fmt::Display>::fmt
tie: carries tg5w6s9t:src/language.rs <StdModuleNames as fmt::Display>::fmt
tie: carries tg5w6s9t:src/language.rs REFERENCE_KINDS
tie: carries tg5w6s9t:src/language.rs ReferencePart
tie: carries tg5w6s9t:src/language.rs Std::names
tie: carries tg5w6s9t:src/language.rs Std::reference
tie: carries tg5w6s9t:src/language.rs StdModuleNames
tie: carries tg5w6s9t:src/language.rs StdModuleNames::declares
tie: carries tg5w6s9t:src/language.rs StdModuleNames::names

## Traces

```fair
pub fn trace_report(
  lowered: list[LoweredMachine],
  version: text?,
  events: list[TraceEvent],
  unread_lines: (int where self ≥ 0),
  owed: TraceActions
) → TraceReport ∈ TraceReport where (
  (
    match is_current(version)
    | true → self.events_checked = length(events) + unread_lines
    | false → self.events_checked = 0
  )
  ∧ (each c ∈ self.coverage · c.machine) = (each m ∈ lowered · m.source_name)
  ∧ (∀ g ∈ self.gaps · ∃ m ∈ lowered · g.machine = m.source_name)
  ∧ (
    ∀ wrong ∈ self.mismatches
    · match wrong.step | none → true | @step → (∃ m ∈ lowered · step.machine = m.source_name)
  )
  ∧ (
    self.mismatches = []
    ⇔ (
      is_current(version)
      ∧ unread_lines = 0
      ∧ (
        ∀ i ∈ 0 .. length(events) - 1
        · (
          match nth(events, i)
          | none → true
          | @ev → (
            match machine_named(lowered, ev.machine)
            | none → false
            | @m → (
              event_faults(
                m,
                state_before(lowered, events, i),
                fields_before(lowered, events, i),
                ev,
                owed
              )
              = {}
            )
          )
        )
      )
    )
  )
  ∧ (
    ∀ c ∈ self.coverage
    · (
      ∀ m ∈ lowered
      · (
        c.machine = m.source_name
        ⇒ (
          (
            ∀ t ∈ m.transitions
            · (
              ¬ (∃ ev ∈ took_part(lowered, events, m) · t ∈ steps_taken(m, ev))
              ⇒ t ∈ c.uncovered_transitions
            )
          )
          ∧ (
            ∀ state ∈ m.states
            · (
              ¬ (∃ ev ∈ took_part(lowered, events, m) · ev.state = state ∨ ev.next = state)
              ⇒ state ∈ c.uncovered_states
            )
          )
          ∧ (
            is_current(version)
            ⇒ (
              ∀ i ∈ 0 .. length(events) - 1
              · (
                match nth(events, i)
                | none → true
                | @ev → (
                  machine_named(lowered, ev.machine) = m
                  ∧ (
                    steps_allowed(m, fields_before(lowered, events, i), ev) ≠ []
                    ∨ stays_on(m, fields_before(lowered, events, i), ev)
                  )
                  ⇒ c.observed
                )
              )
            )
          )
        )
      )
    )
  )
)
```
tie: carries m18fgyva:src/trace.rs TraceState::build_coverage
tie: carries m18fgyva:src/trace.rs trace_report
tie: carries m18fgyva:src/trace.rs verify_jsonl_trace_file
tie: carries m18fgyva:src/trace.rs verify_jsonl_trace_file_report
tie: carries m18fgyva:src/trace.rs verify_jsonl_trace_report

## Which crate to call

```fair
pub enum Need =
| read_check_format_and_edit_a_design
| read_files_from_disk
| run_a_machine_or_check_a_trace
| run_a_probe
| ask_another_prover
| declare_a_deliverable_of_your_own
| prove_a_goal_that_is_no_design
```
```fair
pub fn crate_for(need: Need) → Crate
  | read_check_format_and_edit_a_design → Crate.fair_lang
  | read_files_from_disk → Crate.fair_os
  | run_a_machine_or_check_a_trace → Crate.fair_model
  | run_a_probe → Crate.fair_model
  | ask_another_prover → Crate.fair_core
  | declare_a_deliverable_of_your_own → Crate.fair_deliver
  | prove_a_goal_that_is_no_design → Crate.fair_solve
```
```fair
rule r_nobody_needs_the_crates_that_only_give_meaning must then (
  ∀ n ∈ Need · stage_of(crate_for(n)) = Stage.meaning ⇒ crate_for(n) = Crate.fair_deliver
)
```

