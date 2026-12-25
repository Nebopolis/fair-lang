//! Sound semantic comparison of two designs' findings.
//!
//! Uses [`fair_sema::model::impact::ImpactGraph`] and
//! [`fair_check::GoalSelection`] so edits prove only goals whose verdicts or
//! finding keys can differ between `before` and `after`, while returning the
//! exact [`Compared`] of full [`Design::check`].

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignPath, NodeKey, PartKey, Severity, TextFile};
use fair_check::{GoalSelection, ImpactSelection};
use fair_edit::{DesignTexts as _, OutlineAt};
use fair_lang_base::Span;
use fair_names::symbols::{Group as _, ModuleId, RuleId, SectionId, Sym, SymbolKind};
use fair_sema::model::impact::ImpactGraph;
use fair_syntax::{NodeId, Spot};

use super::edit::{Compared, DesignChange};
use super::found;
use super::{Design, Finding};

/// Which comparison path [`Design::compared`] took.
#[cfg(feature = "fixture")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComparePath {
    /// Both designs had identical files, `Std`, and deliverables.
    Unchanged,
    /// Only `ids.tsv` changed with identical `.fair` text and deliverables.
    PlacesOnly,
    /// Deliverables changed with identical `.fair` text.
    Deliverables,
    /// Incremental semantic impact closure ran on `.fair` edits.
    Impact,
    /// Fell back to full check on both designs.
    Full,
}

#[cfg(feature = "fixture")]
impl ComparePath {
    const fn unchanged() -> ComparePath {
        todo!()
    }

    const fn places_only() -> ComparePath {
        todo!()
    }

    const fn deliverables() -> ComparePath {
        todo!()
    }

    const fn impact() -> ComparePath {
        todo!()
    }

    const fn full() -> ComparePath {
        todo!()
    }
}

#[cfg(not(feature = "fixture"))]
#[derive(Clone, Copy)]
struct ComparePath;

#[cfg(not(feature = "fixture"))]
impl ComparePath {
    const fn unchanged() -> ComparePath {
        todo!()
    }

    const fn places_only() -> ComparePath {
        todo!()
    }

    const fn deliverables() -> ComparePath {
        todo!()
    }

    const fn impact() -> ComparePath {
        todo!()
    }

    const fn full() -> ComparePath {
        todo!()
    }
}

/// Compares `before` and `after`, returning added errors, added notes, and
/// cleared findings keyed identically to full `Design::check`.
pub(crate) fn compare(before: &Design, after: &Design) -> Compared {
    todo!()
}

#[cfg(feature = "fixture")]
pub(crate) fn compare_with_path(before: &Design, after: &Design) -> (Compared, ComparePath) {
    todo!()
}

fn compare_inner(before: &Design, after: &Design) -> (Compared, ComparePath) {
    todo!()
}

/// What of `after` an edit from `before` can change the answers of, where the
/// two differ in the text of their `.fair` files alone. None where it can
/// change any.
pub(crate) fn impact(before: &Design, after: &Design) -> Option<ImpactSelection> {
    todo!()
}

fn full_compare(before: &Design, after: &Design) -> Compared {
    todo!()
}

fn diff_findings(was: &[Finding], now: &[Finding]) -> Compared {
    todo!()
}

/// Internal scoped impact outputs before building [`ImpactSelection`].
struct ImpactParts {
    affected_syms: BTreeSet<Sym>,
    asked_beside: BTreeSet<Sym>,
    reflecting_syms: BTreeSet<Sym>,
    can_take_roots: BTreeSet<Sym>,
    call_rules: BTreeSet<Sym>,
    start_rules: BTreeSet<Sym>,
    changed_spans: BTreeSet<Span>,
}

impl ImpactParts {
    fn into_selection(self) -> ImpactSelection {
        todo!()
    }
}

/// Paired per-design state threaded through impact seeding and symmetric closure.
struct Side<'a> {
    design: &'a Design,
    graph: &'a ImpactGraph,
    unchanged_syms: OnceCell<BTreeMap<(DesignPath, u32, u32, SymbolKind), Sym>>,
    seeds: BTreeSet<Sym>,
    changed_spans: BTreeSet<Span>,
}

impl<'a> Side<'a> {
    fn new(design: &'a Design, changed_spans: BTreeSet<Span>) -> Side<'a> {
        todo!()
    }

    fn unchanged_syms(
        &self,
        changed_fair: &BTreeSet<DesignPath>,
    ) -> &BTreeMap<(DesignPath, u32, u32, SymbolKind), Sym> {
        todo!()
    }

    fn seed_initial_spans(&mut self) {
        todo!()
    }

    fn mark_key_spans_changed(&mut self, key: NodeKey) {
        todo!()
    }

    fn seed_key(&mut self, key: NodeKey) {
        todo!()
    }

    fn seed_span(&mut self, span: Span) {
        todo!()
    }

    fn seed_unkeyed_in_changed(&mut self, changed_fair: &BTreeSet<DesignPath>) {
        todo!()
    }

    fn seed_outline_and_ancestors(&mut self, at: OutlineAt<'_>) {
        todo!()
    }

    fn seed_all_in_file(&mut self, path: &DesignPath) {
        todo!()
    }
}

fn build_deliverables_impact(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
    spans_before: BTreeSet<Span>,
    spans_after: BTreeSet<Span>,
) -> Option<(ImpactSelection, ImpactSelection)> {
    todo!()
}

/// Each rule asked of the states a run starts in, on each side, where a change
/// reaches a part of what it is asked with, or where the two sides ask it with
/// other parts. The closure beside each side says what a change reaches.
fn changed_starts(
    (before, hits_before): (&Side<'_>, &dyn Fn(Sym) -> bool),
    (after, hits_after): (&Side<'_>, &dyn Fn(Sym) -> bool),
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Sym>, BTreeSet<Sym>) {
    todo!()
}

fn build_impact(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<(ImpactParts, ImpactParts)> {
    todo!()
}

fn symmetric_closure(
    before: &Side<'_>,
    after: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<(BTreeSet<Sym>, BTreeSet<Sym>)> {
    todo!()
}

/// What is asked again beside the declarations asked for themselves on each
/// side, on both.
fn asked_beside(
    (before, asked_before): (&Side<'_>, &[&BTreeSet<Sym>]),
    (after, asked_after): (&Side<'_>, &[&BTreeSet<Sym>]),
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Sym>, BTreeSet<Sym>) {
    todo!()
}

/// Seeds each machine that takes other rules as holding before its steps in
/// one design than in the other: what a step of any machine writes decides
/// which rules those are.
fn seed_rest_diffs(
    before: &mut Side<'_>,
    after: &mut Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) {
    todo!()
}

/// Symmetrically closes `CanTake` collision peers (`AnswerId`s with `Subject::WHOLE`),
/// `ForInputs`/`Holds` on reachable callee rules, and `CanTake` roots (including machines)
/// whose redirected callee rule lies in `changed_spans` — walking only touched components.
fn close_can_take_collisions(
    before: &Side<'_>,
    after: &Side<'_>,
    aff_before: &BTreeSet<Sym>,
    aff_after: &BTreeSet<Sym>,
    refl_before: &BTreeSet<Sym>,
    refl_after: &BTreeSet<Sym>,
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Sym>, BTreeSet<Sym>, BTreeSet<Sym>, BTreeSet<Sym>) {
    todo!()
}

/// Per-side bipartite worklist expanding `AnswerId` `CanTake` collision peers and
/// their reachable callee rules over only the touched connected component.
struct CanTakeWork<'a> {
    graph: &'a ImpactGraph,
    ct: BTreeSet<Sym>,
    rules: BTreeSet<Sym>,
    pending_ans: Vec<Sym>,
    pending_rules: Vec<RuleId>,
    expanded_ans: BTreeSet<Sym>,
    expanded_rules: BTreeSet<RuleId>,
}

impl<'a> CanTakeWork<'a> {
    fn new(graph: &'a ImpactGraph, ct: BTreeSet<Sym>, rules: BTreeSet<Sym>) -> CanTakeWork<'a> {
        todo!()
    }

    const fn has_pending(&self) -> bool {
        todo!()
    }

    fn enqueue_answer(&mut self, sym: Sym) {
        todo!()
    }

    fn enqueue_rule(&mut self, sym: Sym) {
        todo!()
    }

    fn expand(&mut self) -> (Vec<Sym>, Vec<Sym>) {
        todo!()
    }
}

fn seed_answer_roots(
    side: &Side<'_>,
    affected: &BTreeSet<Sym>,
    reflecting: &BTreeSet<Sym>,
) -> BTreeSet<Sym> {
    todo!()
}

fn changed_span_rules(side: &Side<'_>) -> BTreeSet<RuleId> {
    todo!()
}

fn seed_call_rules(
    affected: &BTreeSet<Sym>,
    reflecting: &BTreeSet<Sym>,
    span_rules: &BTreeSet<RuleId>,
) -> BTreeSet<Sym> {
    todo!()
}

fn mirror_list(
    source: &[Sym],
    from: &Side<'_>,
    to: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
    target: &mut BTreeSet<Sym>,
) -> Vec<Sym> {
    todo!()
}

fn counterpart_sym(
    sym: Sym,
    from: &Side<'_>,
    to: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<Sym> {
    todo!()
}

fn unchanged_file_place_diffs(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Span>, BTreeSet<Span>) {
    todo!()
}

fn seed_order_section_use_and_layout_diffs(
    before: &mut Side<'_>,
    after: &mut Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) {
    todo!()
}

/// Every key surviving in both `before` and `after` that participated in a
/// relative order inversion, computed in `O(N log N)`.
fn reordered_keys(before: &[NodeKey], after: &[NodeKey]) -> Vec<NodeKey> {
    todo!()
}

fn top_keys(design: &Design, path: &DesignPath) -> Vec<NodeKey> {
    todo!()
}

fn raw_own_lines_shifted(
    before: &Design,
    at_b: OutlineAt<'_>,
    after: &Design,
    at_a: OutlineAt<'_>,
) -> bool {
    todo!()
}

fn child_keys(design: &Design, key: NodeKey) -> Vec<NodeKey> {
    todo!()
}

fn raw_uses_in_file<'d>(design: &'d Design, path: &DesignPath) -> Vec<&'d str> {
    todo!()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fair_base::{DesignFile, DesignPath};
    use fair_edit::DesignText;
    use fair_form::Format as _;
    use fair_names::symbols::Sym;
    use fair_sema::model::impact::SpanSet;

    use super::build_impact;
    use crate::{Declarations, Design, Std};

    fn design_text(text: &str) -> DesignText {
        todo!()
    }

    fn loaded_std() -> Std {
        todo!()
    }

    fn load(std: &Std, files: &[(&str, &str)]) -> Design {
        todo!()
    }

    fn path(text: &str) -> DesignPath {
        todo!()
    }

    fn sym_named(design: &Design, name: &str) -> Sym {
        todo!()
    }

    fn keyed(std: &Std, files: &[(&str, &str)]) -> Design {
        todo!()
    }

    fn apply_fair(base: &Design, file: &str, text: &str) -> Design {
        todo!()
    }

    #[test]
    fn scoped_edit_excludes_unrelated_symbols_and_method_does_not_pull_owner_record() {
        todo!()
    }

    #[test]
    fn adding_or_deleting_method_excludes_owner_record_and_sibling_methods() {
        todo!()
    }

    #[test]
    fn section_and_folder_reaching_via_expand_only_descendants_into_affected_syms() {
        todo!()
    }

    #[test]
    fn via_law_edit_falls_back_to_full_check() {
        todo!()
    }

    #[test]
    fn writes_everything_machine_falls_back_to_full_check() {
        todo!()
    }
}
