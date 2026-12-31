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
use fair_names::symbols::{Generic, Group as _, ModuleId, RuleId, SectionId, Sym, SymbolKind};
use fair_sema::model::impact::ImpactGraph;
use fair_syntax::{NodeId, Spot};
use fair_types::kind::TyId;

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
        ComparePath::Unchanged
    }

    const fn places_only() -> ComparePath {
        ComparePath::PlacesOnly
    }

    const fn deliverables() -> ComparePath {
        ComparePath::Deliverables
    }

    const fn impact() -> ComparePath {
        ComparePath::Impact
    }

    const fn full() -> ComparePath {
        ComparePath::Full
    }
}

#[cfg(not(feature = "fixture"))]
#[derive(Clone, Copy)]
struct ComparePath;

#[cfg(not(feature = "fixture"))]
impl ComparePath {
    const fn unchanged() -> ComparePath {
        ComparePath
    }

    const fn places_only() -> ComparePath {
        ComparePath
    }

    const fn deliverables() -> ComparePath {
        ComparePath
    }

    const fn impact() -> ComparePath {
        ComparePath
    }

    const fn full() -> ComparePath {
        ComparePath
    }
}

/// Compares `before` and `after`, returning added errors, added notes, and
/// cleared findings keyed identically to full `Design::check`.
pub(crate) fn compare(before: &Design, after: &Design) -> Compared {
    compare_inner(before, after).0
}

#[cfg(feature = "fixture")]
pub(crate) fn compare_with_path(before: &Design, after: &Design) -> (Compared, ComparePath) {
    compare_inner(before, after)
}

fn compare_inner(before: &Design, after: &Design) -> (Compared, ComparePath) {
    if (before.has_found() && after.has_found()) || !before.same_std(after) {
        return (full_compare(before, after), ComparePath::full());
    }
    if before.has_version_mismatch()
        || after.has_version_mismatch()
        || before.unread() != after.unread()
    {
        return (full_compare(before, after), ComparePath::full());
    }
    let change = DesignChange::between(before.files(), after.files());
    if change.is_empty() {
        return (Compared::default(), ComparePath::unchanged());
    }
    let changed_fair: BTreeSet<DesignPath> = (change.files().keys())
        .filter_map(TextFile::as_fair)
        .cloned()
        .collect();
    if changed_fair
        .iter()
        .any(|path| before.unread().contains(path) || after.unread().contains(path))
    {
        return (full_compare(before, after), ComparePath::full());
    }
    if changed_fair.is_empty() {
        let (changed_spans_before, changed_spans_after) =
            unchanged_file_place_diffs(before, after, &changed_fair);
        if (changed_spans_before.is_empty() && changed_spans_after.is_empty())
            || before.deliverables().same_as(after.deliverables())
        {
            let [was, now] = Design::findings_selected([
                (before, &GoalSelection::PlacesOnly(changed_spans_before)),
                (after, &GoalSelection::PlacesOnly(changed_spans_after)),
            ]);
            return (
                diff_findings(was.as_slice(), now.as_slice()),
                ComparePath::places_only(),
            );
        }
        let Some((sel_before, sel_after)) = build_deliverables_impact(
            before,
            after,
            &changed_fair,
            changed_spans_before,
            changed_spans_after,
        ) else {
            return (full_compare(before, after), ComparePath::full());
        };
        let [was, now] = Design::findings_selected([
            (before, &GoalSelection::Impact(sel_before)),
            (after, &GoalSelection::Impact(sel_after)),
        ]);
        return (
            diff_findings(was.as_slice(), now.as_slice()),
            ComparePath::deliverables(),
        );
    }
    let Some((parts_before, parts_after)) = build_impact(before, after, &changed_fair) else {
        return (full_compare(before, after), ComparePath::full());
    };
    let [was, now] = Design::findings_selected([
        (
            before,
            &GoalSelection::Impact(parts_before.into_selection()),
        ),
        (after, &GoalSelection::Impact(parts_after.into_selection())),
    ]);
    (
        diff_findings(was.as_slice(), now.as_slice()),
        ComparePath::impact(),
    )
}

/// What of `after` an edit from `before` can change the answers of, where the
/// two differ in the text of their `.fair` files alone. None where it can
/// change any.
pub(crate) fn impact(before: &Design, after: &Design) -> Option<ImpactSelection> {
    let changed: BTreeSet<DesignPath> = (DesignChange::between(before.files(), after.files()))
        .files()
        .keys()
        .filter_map(TextFile::as_fair)
        .cloned()
        .collect();
    let (_, parts) = build_impact(before, after, &changed)?;
    Some(parts.into_selection())
}

fn full_compare(before: &Design, after: &Design) -> Compared {
    if !before.has_found() && !after.has_found() {
        let [was, now] =
            Design::findings_selected([before, after].map(|one| (one, &GoalSelection::All)));
        return diff_findings(was.as_slice(), now.as_slice());
    }
    let (was, now) = (before.unjoined(), after.unjoined());
    diff_findings(was.findings_slice(), now.findings_slice())
}

fn diff_findings(was: &[Finding], now: &[Finding]) -> Compared {
    let had: BTreeMap<&super::FindingKey, Severity> =
        was.iter().map(|f| (f.key(), f.severity())).collect();
    let has: BTreeSet<&super::FindingKey> = now.iter().map(Finding::key).collect();
    let added = now.iter().filter(|f| {
        had.get(f.key())
            .is_none_or(|was| f.severity().fails() && !was.fails())
    });
    let (refused, notes): (Vec<Finding>, Vec<Finding>) =
        added.cloned().partition(|f| f.severity().is_error());
    let cleared = was
        .iter()
        .filter(|f| !has.contains(f.key()))
        .cloned()
        .collect();
    Compared {
        refused,
        notes,
        cleared,
    }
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
        ImpactSelection::new()
            .with_affected_syms(self.affected_syms)
            .with_asked_beside(self.asked_beside)
            .with_reflecting_syms(self.reflecting_syms)
            .with_can_take_roots(self.can_take_roots)
            .with_call_rules(self.call_rules)
            .with_start_rules(self.start_rules)
            .with_changed_spans(self.changed_spans)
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
        let graph = design.modelled().impact_graph();
        Side {
            design,
            graph,
            unchanged_syms: OnceCell::new(),
            seeds: BTreeSet::new(),
            changed_spans,
        }
    }

    fn unchanged_syms(
        &self,
        changed_fair: &BTreeSet<DesignPath>,
    ) -> &BTreeMap<(DesignPath, u32, u32, SymbolKind), Sym> {
        self.unchanged_syms.get_or_init(|| {
            let keyed = self.design.keyed();
            let model = self.design.modelled();
            let symbols = model.signed().names().symbols();
            let mut map = BTreeMap::new();
            for sym in symbols.design_ids() {
                if let Some(node) = symbols.node(sym) {
                    let span = model.span(node);
                    if let Some(path) = keyed.path(span.file())
                        && !changed_fair.contains(path)
                    {
                        map.insert((path.clone(), span.start(), span.end(), sym.kind()), sym);
                    }
                }
            }
            map
        })
    }

    fn seed_initial_spans(&mut self) {
        let initial_spans: Vec<Span> = self.changed_spans.iter().copied().collect();
        for span in initial_spans {
            self.seed_span(span);
        }
    }

    fn mark_key_spans_changed(&mut self, key: NodeKey) {
        if let Some(at) = self.design.keyed().outline_of(key) {
            self.changed_spans.extend(at.own_spans().iter().copied());
        }
    }

    fn seed_key(&mut self, key: NodeKey) {
        if let Some(decl) = self.design.declared(key) {
            self.seeds.insert(decl.sym());
        } else {
            for anc in self.design.keyed().ancestors(key) {
                if let Some(decl) = self.design.declared(anc)
                    && ModuleId::of(decl.sym()).is_none()
                    && SectionId::of(decl.sym()).is_none()
                {
                    self.seeds.insert(decl.sym());
                    break;
                }
            }
        }
        if let Some(at) = self.design.keyed().outline_of(key) {
            for &span in at.own_spans() {
                self.seed_span(span);
            }
        }
    }

    fn seed_span(&mut self, span: Span) {
        self.seeds.extend(self.graph.seeds_in_span(span));
    }

    fn seed_unkeyed_in_changed(&mut self, changed_fair: &BTreeSet<DesignPath>) {
        let keyed = self.design.keyed();
        for path in changed_fair {
            for at in keyed.outline_in(path) {
                if keyed.key_at(at.at()).is_none() {
                    self.seed_outline_and_ancestors(at);
                }
            }
        }
    }

    fn seed_outline_and_ancestors(&mut self, at: OutlineAt<'_>) {
        for &span in at.own_spans() {
            self.changed_spans.insert(span);
            self.seed_span(span);
        }
        let mut cur = at.above();
        while let Some(node) = cur {
            for &span in node.own_spans() {
                self.changed_spans.insert(span);
                self.seed_span(span);
            }
            if self.design.keyed().key_at(node.at()).is_some()
                && node
                    .span()
                    .and_then(|span| self.graph.sym_around(span))
                    .is_some_and(|sym| ModuleId::of(sym).is_none() && SectionId::of(sym).is_none())
            {
                break;
            }
            cur = node.above();
        }
    }

    fn seed_all_in_file(&mut self, path: &DesignPath) {
        for at in self.design.keyed().outline_in(path) {
            if let Some(span) = at.span() {
                self.seed_span(span);
            }
        }
    }
}

fn build_deliverables_impact(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
    spans_before: BTreeSet<Span>,
    spans_after: BTreeSet<Span>,
) -> Option<(ImpactSelection, ImpactSelection)> {
    let before_graph = before.modelled().impact_graph();
    let after_graph = after.modelled().impact_graph();
    let refl_before = before.modelled().reflecting_syms();
    let refl_after = after.modelled().reflecting_syms();
    if before_graph.contains_design_law(refl_before) || after_graph.contains_design_law(refl_after)
    {
        return None;
    }
    let left = Side::new(before, spans_before);
    let right = Side::new(after, spans_after);
    let empty = BTreeSet::new();
    let (ct_before, rules_before, ct_after, rules_after) = close_can_take_collisions(
        &left,
        &right,
        &empty,
        &empty,
        refl_before,
        refl_after,
        changed_fair,
    );
    let (starts_before, starts_after) = changed_starts(
        (&left, &|sym| refl_before.contains(&sym)),
        (&right, &|sym| refl_after.contains(&sym)),
        changed_fair,
    );
    let (beside_before, beside_after) = asked_beside(
        (&left, &[refl_before]),
        (&right, &[refl_after]),
        changed_fair,
    );
    Some((
        ImpactSelection::new()
            .with_asked_beside(beside_before)
            .with_reflecting_syms(refl_before.clone())
            .with_can_take_roots(ct_before)
            .with_call_rules(rules_before)
            .with_start_rules(starts_before)
            .with_changed_spans(left.changed_spans),
        ImpactSelection::new()
            .with_asked_beside(beside_after)
            .with_reflecting_syms(refl_after.clone())
            .with_can_take_roots(ct_after)
            .with_call_rules(rules_after)
            .with_start_rules(starts_after)
            .with_changed_spans(right.changed_spans),
    ))
}

/// Each rule asked of the states a run starts in, on each side, where a change
/// reaches a part of what it is asked with, or where the two sides ask it with
/// other parts. The closure beside each side says what a change reaches.
fn changed_starts(
    (before, hits_before): (&Side<'_>, &dyn Fn(Sym) -> bool),
    (after, hits_after): (&Side<'_>, &dyn Fn(Sym) -> bool),
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Sym>, BTreeSet<Sym>) {
    let starts = |side: &Side<'_>| -> BTreeMap<Sym, Vec<(Sym, [bool; 2])>> {
        let each = side.design.modelled().starts();
        each.map(|(rule, start)| (rule.sym(), start.parts().collect()))
            .collect()
    };
    let (was, now) = (starts(before), starts(after));
    let is_hit = |parts: &[(Sym, [bool; 2])], hits: &dyn Fn(Sym) -> bool| {
        parts.iter().any(|(part, _)| hits(*part))
    };
    let (mut left, mut same) = (BTreeSet::new(), BTreeSet::new());
    for (rule, parts) in &was {
        let to = |sym| counterpart_sym(sym, before, after, changed_fair);
        let there: Option<Vec<_>> = (parts.iter())
            .map(|(part, how)| Some((to(*part)?, *how)))
            .collect();
        let other = to(*rule).and_then(|rule| now.get_key_value(&rule));
        match other {
            Some((other, now))
                if there.as_ref() == Some(now)
                    && !is_hit(parts, hits_before)
                    && !is_hit(now, hits_after) =>
            {
                same.insert(*other);
            }
            _ => {
                left.insert(*rule);
            }
        }
    }
    let right = now.into_keys().filter(|rule| !same.contains(rule));
    (left, right.collect())
}

fn build_impact(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<(ImpactParts, ImpactParts)> {
    let (spans_before, spans_after) = unchanged_file_place_diffs(before, after, changed_fair);
    let mut left = Side::new(before, spans_before);
    let mut right = Side::new(after, spans_after);
    left.seed_initial_spans();
    right.seed_initial_spans();

    for key in after.changed_nodes(before) {
        left.seed_key(key);
        right.seed_key(key);
    }

    left.seed_unkeyed_in_changed(changed_fair);
    right.seed_unkeyed_in_changed(changed_fair);
    seed_order_section_use_and_layout_diffs(&mut left, &mut right, changed_fair);
    seed_held_diffs(&mut left, &mut right, changed_fair);
    seed_shared_diffs(&mut left, &mut right, changed_fair);

    let (aff_before, aff_after) = symmetric_closure(&left, &right, changed_fair)?;
    let refl_before = before.modelled().reflecting_syms();
    let refl_after = after.modelled().reflecting_syms();
    if left.graph.contains_design_law(refl_before) || right.graph.contains_design_law(refl_after) {
        return None;
    }
    let (beside_before, beside_after) = asked_beside(
        (&left, &[&aff_before, refl_before]),
        (&right, &[&aff_after, refl_after]),
        changed_fair,
    );
    let (ct_before, rules_before, ct_after, rules_after) = close_can_take_collisions(
        &left,
        &right,
        &aff_before,
        &aff_after,
        refl_before,
        refl_after,
        changed_fair,
    );
    let (starts_before, starts_after) = changed_starts(
        (&left, &|sym| {
            aff_before.contains(&sym) || refl_before.contains(&sym)
        }),
        (&right, &|sym| {
            aff_after.contains(&sym) || refl_after.contains(&sym)
        }),
        changed_fair,
    );

    Some((
        ImpactParts {
            affected_syms: aff_before,
            asked_beside: beside_before,
            reflecting_syms: refl_before.clone(),
            can_take_roots: ct_before,
            call_rules: rules_before,
            start_rules: starts_before,
            changed_spans: left.changed_spans,
        },
        ImpactParts {
            affected_syms: aff_after,
            asked_beside: beside_after,
            reflecting_syms: refl_after.clone(),
            can_take_roots: ct_after,
            call_rules: rules_after,
            start_rules: starts_after,
            changed_spans: right.changed_spans,
        },
    ))
}

fn symmetric_closure(
    before: &Side<'_>,
    after: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<(BTreeSet<Sym>, BTreeSet<Sym>)> {
    let mut close_before = before.graph.closure();
    let mut close_after = after.graph.closure();

    let mut pending_seeds_before: Vec<Sym> = before.seeds.iter().copied().collect();
    let mut pending_seeds_after: Vec<Sym> = after.seeds.iter().copied().collect();
    let mut pending_force_before: Vec<Sym> = Vec::new();
    let mut pending_force_after: Vec<Sym> = Vec::new();

    while !pending_seeds_before.is_empty()
        || !pending_seeds_after.is_empty()
        || !pending_force_before.is_empty()
        || !pending_force_after.is_empty()
    {
        let added_before = close_before.expand(
            std::mem::take(&mut pending_seeds_before),
            std::mem::take(&mut pending_force_before),
        )?;
        let added_after = close_after.expand(
            std::mem::take(&mut pending_seeds_after),
            std::mem::take(&mut pending_force_after),
        )?;
        for sym in added_before {
            if let Some(other) = counterpart_sym(sym, before, after, changed_fair) {
                if !close_after.contains(other) {
                    pending_seeds_after.push(other);
                }
                if before.graph.has_reaching_attr(sym) && !close_after.is_force_expanded(other) {
                    pending_force_after.push(other);
                }
            }
        }
        for sym in added_after {
            if let Some(other) = counterpart_sym(sym, after, before, changed_fair) {
                if !close_before.contains(other) {
                    pending_seeds_before.push(other);
                }
                if after.graph.has_reaching_attr(sym) && !close_before.is_force_expanded(other) {
                    pending_force_before.push(other);
                }
            }
        }
    }
    Some((close_before.into_affected(), close_after.into_affected()))
}

/// What is asked again beside the declarations asked for themselves on each
/// side, on both.
fn asked_beside(
    (before, asked_before): (&Side<'_>, &[&BTreeSet<Sym>]),
    (after, asked_after): (&Side<'_>, &[&BTreeSet<Sym>]),
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Sym>, BTreeSet<Sym>) {
    let beside = |side: &Side<'_>, asked: &[&BTreeSet<Sym>]| {
        (side.graph).asked_beside(asked.iter().copied().flatten().copied())
    };
    let (mut was, mut now) = (beside(before, asked_before), beside(after, asked_after));
    let there = |asked: &BTreeSet<Sym>, from: &Side<'_>, to: &Side<'_>| -> Vec<Sym> {
        (asked.iter())
            .filter_map(|&sym| counterpart_sym(sym, from, to, changed_fair))
            .collect()
    };
    let (from_was, from_now) = (there(&was, before, after), there(&now, after, before));
    was.extend(from_now);
    now.extend(from_was);
    (was, now)
}

/// Seeds each declaration that takes other rules as holding in one design than
/// in the other, though it names none of them: what a step of any machine
/// writes decides which rules those are.
fn seed_held_diffs(
    before: &mut Side<'_>,
    after: &mut Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) {
    let mut differ = Vec::new();
    let none = BTreeSet::new();
    for (of, was) in before.graph.takes_as_held() {
        let Some(other) = counterpart_sym(of, before, after, changed_fair) else {
            continue;
        };
        let now = after.graph.held_for(other).unwrap_or(&none);
        let kept = |rule: &Sym| {
            counterpart_sym(*rule, before, after, changed_fair)
                .is_some_and(|rule| now.contains(&rule))
        };
        if was.len() != now.len() || !was.iter().all(kept) {
            differ.push((of, other));
        }
    }
    for (of, other) in differ {
        before.seeds.insert(of);
        after.seeds.insert(other);
    }
}

/// Seeds each declaration with a type parameter that the two designs tell apart from different
/// types, or with some that one call gives together types that share a value with those in one
/// design alone, and each interface whose promises one design alone withholds. The calls and
/// the providers that decide this stand elsewhere, and no line of it names them.
fn seed_shared_diffs(
    before: &mut Side<'_>,
    after: &mut Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) {
    type Told = (Option<String>, Vec<BTreeSet<String>>, BTreeSet<Vec<String>>);
    let read = |side: &Side<'_>| -> BTreeMap<Sym, Told> {
        let model = side.design.modelled();
        let symbols = model.signed().names().symbols();
        let types = model.signed().types();
        let said = |ty: TyId| fair_base::Plainly(&types.said(ty, symbols)).to_string();
        let each = symbols.every_id().filter_map(Generic::of).map(|of| {
            let unkept = match of {
                Generic::Interface(of) => model.unkept(of),
                _ => None,
            };
            let own = symbols.type_params_of(of).into_iter();
            let apart = own.map(|param| model.told_apart(param).map(said).collect());
            // Each stands for a sum that its own name is in.
            let given = model.given_shared(of);
            let given = given.map(|run| run.iter().map(|(_, with)| said(*with)).collect());
            let unkept = unkept.map(|(_, told)| said(told));
            (of.symbol(), (unkept, apart.collect(), given.collect()))
        });
        each.collect()
    };
    let now = read(after);
    for (of, was) in read(before) {
        if let Some(other) = counterpart_sym(of, before, after, changed_fair)
            && now.get(&other) != Some(&was)
        {
            before.seeds.insert(of);
            after.seeds.insert(other);
        }
    }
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
    let mut ct_before = seed_answer_roots(before, aff_before, refl_before);
    let mut ct_after = seed_answer_roots(after, aff_after, refl_after);
    let span_rules_b = changed_span_rules(before);
    let span_rules_a = changed_span_rules(after);
    let mut rules_before = seed_call_rules(aff_before, refl_before, &span_rules_b);
    let mut rules_after = seed_call_rules(aff_after, refl_after, &span_rules_a);

    // Any `CanTake` root (machine or answer) whose redirected callee rule shifted
    // span/key must be retained on both sides so its finding place updates.
    for &rule in &span_rules_b {
        ct_before.extend(before.graph.can_take_callers_of_rule(rule, true));
    }
    for &rule in &span_rules_a {
        ct_after.extend(after.graph.can_take_callers_of_rule(rule, true));
    }

    let _ = mirror_list(
        &ct_before.iter().copied().collect::<Vec<_>>(),
        before,
        after,
        changed_fair,
        &mut ct_after,
    );
    let _ = mirror_list(
        &ct_after.iter().copied().collect::<Vec<_>>(),
        after,
        before,
        changed_fair,
        &mut ct_before,
    );
    let _ = mirror_list(
        &rules_before.iter().copied().collect::<Vec<_>>(),
        before,
        after,
        changed_fair,
        &mut rules_after,
    );
    let _ = mirror_list(
        &rules_after.iter().copied().collect::<Vec<_>>(),
        after,
        before,
        changed_fair,
        &mut rules_before,
    );

    let mut work_b = CanTakeWork::new(before.graph, ct_before, rules_before);
    let mut work_a = CanTakeWork::new(after.graph, ct_after, rules_after);

    while work_b.has_pending() || work_a.has_pending() {
        let (added_ans_b, added_rules_b) = work_b.expand();
        let (added_ans_a, added_rules_a) = work_a.expand();
        for other in mirror_list(&added_ans_b, before, after, changed_fair, &mut work_a.ct) {
            work_a.enqueue_answer(other);
        }
        for other in mirror_list(&added_ans_a, after, before, changed_fair, &mut work_b.ct) {
            work_b.enqueue_answer(other);
        }
        for other in mirror_list(
            &added_rules_b,
            before,
            after,
            changed_fair,
            &mut work_a.rules,
        ) {
            work_a.enqueue_rule(other);
        }
        for other in mirror_list(
            &added_rules_a,
            after,
            before,
            changed_fair,
            &mut work_b.rules,
        ) {
            work_b.enqueue_rule(other);
        }
    }
    (work_b.ct, work_b.rules, work_a.ct, work_a.rules)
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
        let pending_ans = ct
            .iter()
            .copied()
            .filter(|&sym| graph.is_can_take_answer(sym))
            .collect();
        let pending_rules = rules
            .iter()
            .copied()
            .filter_map(RuleId::of)
            .filter(|&rule| graph.has_callee_rule(rule))
            .collect();
        CanTakeWork {
            graph,
            ct,
            rules,
            pending_ans,
            pending_rules,
            expanded_ans: BTreeSet::new(),
            expanded_rules: BTreeSet::new(),
        }
    }

    const fn has_pending(&self) -> bool {
        !self.pending_ans.is_empty() || !self.pending_rules.is_empty()
    }

    fn enqueue_answer(&mut self, sym: Sym) {
        if self.graph.is_can_take_answer(sym) && !self.expanded_ans.contains(&sym) {
            self.pending_ans.push(sym);
        }
    }

    fn enqueue_rule(&mut self, sym: Sym) {
        if let Some(rule) = RuleId::of(sym)
            && self.graph.has_callee_rule(rule)
            && !self.expanded_rules.contains(&rule)
        {
            self.pending_rules.push(rule);
        }
    }

    fn expand(&mut self) -> (Vec<Sym>, Vec<Sym>) {
        let mut added_ans = Vec::new();
        let mut added_rules = Vec::new();
        while self.has_pending() {
            while let Some(ans) = self.pending_ans.pop() {
                if !self.expanded_ans.insert(ans) {
                    continue;
                }
                for rule in self.graph.reachable_call_rules(ans) {
                    let rule_sym = Sym::from(rule);
                    if self.rules.insert(rule_sym) {
                        added_rules.push(rule_sym);
                    }
                    if self.graph.has_callee_rule(rule) && !self.expanded_rules.contains(&rule) {
                        self.pending_rules.push(rule);
                    }
                }
            }
            while let Some(rule) = self.pending_rules.pop() {
                if !self.expanded_rules.insert(rule) {
                    continue;
                }
                for ans in self.graph.can_take_callers_of_rule(rule, false) {
                    if self.ct.insert(ans) {
                        added_ans.push(ans);
                    }
                    if !self.expanded_ans.contains(&ans) {
                        self.pending_ans.push(ans);
                    }
                }
            }
        }
        (added_ans, added_rules)
    }
}

fn seed_answer_roots(
    side: &Side<'_>,
    affected: &BTreeSet<Sym>,
    reflecting: &BTreeSet<Sym>,
) -> BTreeSet<Sym> {
    let mut seeded = BTreeSet::new();
    for &sym in affected.iter().chain(reflecting) {
        if side.graph.is_can_take_answer(sym) {
            seeded.insert(sym);
        }
    }
    for &span in &side.changed_spans {
        if let Some(sym) = side.graph.sym_around(span)
            && side.graph.is_can_take_answer(sym)
        {
            seeded.insert(sym);
        }
        for sym in side.graph.syms_in_span(span) {
            if side.graph.is_can_take_answer(sym) {
                seeded.insert(sym);
            }
        }
    }
    seeded
}

fn changed_span_rules(side: &Side<'_>) -> BTreeSet<RuleId> {
    let mut rules = BTreeSet::new();
    for &span in &side.changed_spans {
        if let Some(sym) = side.graph.sym_around(span)
            && let Some(rule) = RuleId::of(sym)
        {
            rules.insert(rule);
        }
        for sym in side.graph.syms_in_span(span) {
            if let Some(rule) = RuleId::of(sym) {
                rules.insert(rule);
            }
        }
    }
    rules
}

fn seed_call_rules(
    affected: &BTreeSet<Sym>,
    reflecting: &BTreeSet<Sym>,
    span_rules: &BTreeSet<RuleId>,
) -> BTreeSet<Sym> {
    let mut rules: BTreeSet<Sym> = affected
        .iter()
        .chain(reflecting)
        .copied()
        .filter(|&sym| RuleId::of(sym).is_some())
        .collect();
    rules.extend(span_rules.iter().copied().map(Sym::from));
    rules
}

fn mirror_list(
    source: &[Sym],
    from: &Side<'_>,
    to: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
    target: &mut BTreeSet<Sym>,
) -> Vec<Sym> {
    let mut added = Vec::new();
    for &sym in source {
        if let Some(other) = counterpart_sym(sym, from, to, changed_fair)
            && target.insert(other)
        {
            added.push(other);
        }
    }
    added
}

fn counterpart_sym(
    sym: Sym,
    from: &Side<'_>,
    to: &Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) -> Option<Sym> {
    let from_model = from.design.modelled();
    let from_names = from_model.signed().names();
    let from_symbols = from_names.symbols();
    if !from_symbols.is_design(sym) {
        return Some(sym);
    }
    if let Some(module_id) = ModuleId::of(sym) {
        let folder = from_names.folder_of(module_id)?;
        return to
            .design
            .modelled()
            .signed()
            .names()
            .module_at(&folder)
            .map(Sym::from);
    }
    let node = from_symbols.node(sym)?;
    if let Some(key) = from.design.keyed().key_of(node) {
        if let Some(to_decl) = to.design.declared(key) {
            return Some(to_decl.sym());
        }
        if let Some(to_span) = to.design.keyed().outline_of(key).and_then(OutlineAt::span) {
            return to
                .graph
                .sym_around(to_span)
                .or_else(|| to.graph.syms_in_span(to_span).into_iter().next());
        }
    }
    let span = from_model.span(node);
    let path = from.design.keyed().path(span.file())?;
    if !changed_fair.contains(path) {
        return to
            .unchanged_syms(changed_fair)
            .get(&(path.clone(), span.start(), span.end(), sym.kind()))
            .copied();
    }
    None
}

fn unchanged_file_place_diffs(
    before: &Design,
    after: &Design,
    changed_fair: &BTreeSet<DesignPath>,
) -> (BTreeSet<Span>, BTreeSet<Span>) {
    if changed_fair.is_empty() && before.files().ids() == after.files().ids() {
        return (BTreeSet::new(), BTreeSet::new());
    }
    let keyed_b = before.keyed();
    let keyed_a = after.keyed();
    let mut spans_before = BTreeSet::new();
    let mut spans_after = BTreeSet::new();
    for path in before.files().paths() {
        if changed_fair.contains(path) {
            continue;
        }
        let mut changed_ancestors: BTreeSet<NodeId<Spot>> = BTreeSet::new();
        for (at_b, at_a) in keyed_b.outline_in(path).zip(keyed_a.outline_in(path)) {
            let key_b = keyed_b.key_at(at_b.at());
            let key_a = keyed_a.key_at(at_a.at());
            let parent_changed = at_b
                .above()
                .is_some_and(|up| changed_ancestors.contains(&up.at()));
            if key_b == key_a && !parent_changed {
                continue;
            }
            if key_b != key_a || (parent_changed && key_b.is_none()) {
                changed_ancestors.insert(at_b.at());
            }
            if found::spot(keyed_b, at_b) != found::spot(keyed_a, at_a) {
                spans_before.extend(at_b.own_spans().iter().copied());
                spans_after.extend(at_a.own_spans().iter().copied());
            }
        }
    }
    (spans_before, spans_after)
}

fn seed_order_section_use_and_layout_diffs(
    before: &mut Side<'_>,
    after: &mut Side<'_>,
    changed_fair: &BTreeSet<DesignPath>,
) {
    for path in changed_fair {
        if raw_uses_in_file(before.design, path) != raw_uses_in_file(after.design, path) {
            before.seed_all_in_file(path);
            after.seed_all_in_file(path);
        }
        // Detect relative order swaps among top-level keyed nodes (e.g. served-op
        // rules shifting `Step::at`, or repeated top-level `via` lines).
        let b_tops = top_keys(before.design, path);
        let a_tops = top_keys(after.design, path);
        for key in reordered_keys(&b_tops, &a_tops) {
            before.seed_key(key);
            after.seed_key(key);
            before.mark_key_spans_changed(key);
            after.mark_key_spans_changed(key);
        }
        let keys_in_file: BTreeSet<NodeKey> = before
            .design
            .parts_in(path)
            .iter()
            .chain(after.design.parts_in(path))
            .filter_map(|part| part.as_node().map(|n| n.key))
            .collect();
        for key in keys_in_file {
            if before.design.keyed().section_of(key) != after.design.keyed().section_of(key) {
                before.seed_key(key);
                after.seed_key(key);
            }
            let b_children = child_keys(before.design, key);
            let a_children = child_keys(after.design, key);
            if b_children != a_children {
                let b_set: BTreeSet<NodeKey> = b_children.iter().copied().collect();
                let a_set: BTreeSet<NodeKey> = a_children.iter().copied().collect();
                for child in b_set.symmetric_difference(&a_set).copied() {
                    before.seed_key(child);
                    after.seed_key(child);
                }
                let moved = reordered_keys(&b_children, &a_children);
                if !moved.is_empty() {
                    before.seed_key(key);
                    after.seed_key(key);
                    for child in moved {
                        before.seed_key(child);
                        after.seed_key(child);
                    }
                }
            }
            // Comment, blank-line, or indentation edits on a keyed node's own
            // lines can shift `FindingPlace::Spanned` offsets without changing
            // its digest. Comparing only own lines avoids polluting sibling
            // children inside edited containers.
            if let (Some(at_b), Some(at_a)) = (
                before.design.keyed().outline_of(key),
                after.design.keyed().outline_of(key),
            ) && raw_own_lines_shifted(before.design, at_b, after.design, at_a)
            {
                before
                    .changed_spans
                    .extend(at_b.own_spans().iter().copied());
                after.changed_spans.extend(at_a.own_spans().iter().copied());
            }
        }
    }
}

/// Every key surviving in both `before` and `after` that participated in a
/// relative order inversion, computed in `O(N log N)`.
fn reordered_keys(before: &[NodeKey], after: &[NodeKey]) -> Vec<NodeKey> {
    let b_set: BTreeSet<NodeKey> = before.iter().copied().collect();
    let a_pos: BTreeMap<NodeKey, usize> = after
        .iter()
        .copied()
        .filter(|key| b_set.contains(key))
        .enumerate()
        .map(|(idx, key)| (key, idx))
        .collect();
    let indexed: Vec<(NodeKey, usize)> = before
        .iter()
        .copied()
        .filter_map(|key| a_pos.get(&key).map(|&pos| (key, pos)))
        .collect();
    if indexed
        .iter()
        .enumerate()
        .all(|(idx, &(_, pos))| idx == pos)
    {
        return Vec::new();
    }
    let mut marked = vec![false; indexed.len()];
    let mut max_so_far = 0usize;
    for (idx, &(_, pos)) in indexed.iter().enumerate() {
        if idx > 0 && pos < max_so_far {
            marked[idx] = true;
        }
        max_so_far = max_so_far.max(pos);
    }
    let mut min_so_far = usize::MAX;
    for (idx, &(_, pos)) in indexed.iter().enumerate().rev() {
        if pos > min_so_far {
            marked[idx] = true;
        }
        min_so_far = min_so_far.min(pos);
    }
    indexed
        .into_iter()
        .zip(marked)
        .filter_map(|((key, _), moved)| moved.then_some(key))
        .collect()
}

fn top_keys(design: &Design, path: &DesignPath) -> Vec<NodeKey> {
    let keyed = design.keyed();
    keyed
        .outline_in(path)
        .filter(|at| at.above().is_none())
        .filter_map(|at| keyed.key_at(at.at()))
        .collect()
}

fn raw_own_lines_shifted(
    before: &Design,
    at_b: OutlineAt<'_>,
    after: &Design,
    at_a: OutlineAt<'_>,
) -> bool {
    let own_b = at_b.own_spans();
    let own_a = at_a.own_spans();
    if own_b.len() != own_a.len() {
        return true;
    }
    let (Some(&first_b), Some(&first_a)) = (own_b.first(), own_a.first()) else {
        return false;
    };
    let (Some(sheet_b), Some(sheet_a)) = (
        before.keyed().sheet(first_b.file()),
        after.keyed().sheet(first_a.file()),
    ) else {
        return true;
    };
    let base_line_b = sheet_b.line(first_b.start() as usize).get();
    let base_line_a = sheet_a.line(first_a.start() as usize).get();
    own_b.iter().zip(own_a.iter()).any(|(&sb, &sa)| {
        let rel_b = sheet_b
            .line(sb.start() as usize)
            .get()
            .saturating_sub(base_line_b);
        let rel_a = sheet_a
            .line(sa.start() as usize)
            .get()
            .saturating_sub(base_line_a);
        rel_b != rel_a
            || sheet_b.column(sb.start() as usize) != sheet_a.column(sa.start() as usize)
            || sheet_b.text_over(sb) != sheet_a.text_over(sa)
    })
}

fn child_keys(design: &Design, key: NodeKey) -> Vec<NodeKey> {
    if design.part(&PartKey::Section(key)).is_none() {
        return Vec::new();
    }
    design
        .keyed()
        .children(key)
        .into_iter()
        .filter_map(|part| part.as_node().map(|n| n.key))
        .collect()
}

fn raw_uses_in_file<'d>(design: &'d Design, path: &DesignPath) -> Vec<&'d str> {
    design
        .keyed()
        .sheet_of(path)
        .map_or_else(Vec::new, |sheet| sheet.use_texts())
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
        DesignText::read_bytes(text.as_bytes()).unwrap_or_else(|why| panic!("{why}"))
    }

    fn loaded_std() -> Std {
        let kinds = fair_deliver::fixture::kinds().unwrap_or_else(|why| panic!("{why:?}"));
        let declarations =
            Declarations::new(kinds, Vec::new()).unwrap_or_else(|why| panic!("{why:?}"));
        Std::load(&declarations).unwrap_or_else(|why| panic!("{why}"))
    }

    fn load(std: &Std, files: &[(&str, &str)]) -> Design {
        let map = files
            .iter()
            .map(|(path, text)| {
                let path = path
                    .parse::<DesignPath>()
                    .unwrap_or_else(|why| panic!("{path}: {why}"));
                (DesignFile::fair(path), design_text(text))
            })
            .collect();
        Design::load(std, map)
    }

    fn path(text: &str) -> DesignPath {
        text.parse::<DesignPath>()
            .unwrap_or_else(|why| panic!("{text}: {why}"))
    }

    fn sym_named(design: &Design, name: &str) -> Sym {
        let symbols = design.modelled().signed().names().symbols();
        symbols
            .design_ids()
            .find(|&sym| symbols.get(sym).name().as_str() == name)
            .unwrap_or_else(|| panic!("missing symbol {name}"))
    }

    fn keyed(std: &Std, files: &[(&str, &str)]) -> Design {
        load(std, files)
            .keyed_whole(None)
            .unwrap_or_else(|why| panic!("fmt: {why}"))
            .unwrap_or_else(|| panic!("mint keys"))
    }

    fn apply_fair(base: &Design, file: &str, text: &str) -> Design {
        let mut written = crate::WrittenText::default();
        written.fair(path(file), Some(design_text(text)));
        let crate::Taken::Edit(edit) = base
            .taken(&written)
            .unwrap_or_else(|why| panic!("taken: {why}"))
        else {
            panic!("expected edit");
        };
        edit.after().clone()
    }

    #[test]
    fn scoped_edit_excludes_unrelated_symbols_and_method_does_not_pull_owner_record() {
        let std = loaded_std();
        let a_before = "\
# fair
record Boxed { x: int }
  op double() → int = self.x + self.x
  op unrelated_op() → int = self.x
";
        let a_after = "\
# fair
record Boxed { x: int }
  op double() → int = self.x + self.x + 1
  op unrelated_op() → int = self.x
";
        let b = "# fair\nrule r_unrelated must then 1 > 2\n";
        let before = keyed(&std, &[("a/a.fair", a_before), ("b/b.fair", b)]);
        let after = apply_fair(&before, "a/a.fair", a_after);
        let changed = BTreeSet::from([path("a/a.fair")]);

        let (parts_before, parts_after) = build_impact(&before, &after, &changed)
            .unwrap_or_else(|| panic!("scoped edit must not fall back to full check"));

        let unrelated_b = sym_named(&before, "r_unrelated");
        let unrelated_a = sym_named(&after, "r_unrelated");
        let other_op_b = sym_named(&before, "unrelated_op");
        let other_op_a = sym_named(&after, "unrelated_op");
        let other_op_span_b = before.modelled().span(
            before
                .modelled()
                .signed()
                .names()
                .symbols()
                .node(other_op_b)
                .unwrap_or_else(|| panic!("node before")),
        );
        let other_op_span_a = after.modelled().span(
            after
                .modelled()
                .signed()
                .names()
                .symbols()
                .node(other_op_a)
                .unwrap_or_else(|| panic!("node after")),
        );

        let spans_b = SpanSet::from_spans(&parts_before.changed_spans);
        assert!(
            !parts_before.affected_syms.contains(&unrelated_b),
            "unrelated rule must stay excluded before"
        );
        assert!(
            !parts_before.affected_syms.contains(&other_op_b),
            "editing one method must not pull sibling methods through its owning record"
        );
        assert!(
            !spans_b.contains_start(other_op_span_b),
            "editing one method must not put its owning container's extent into changed_spans before"
        );

        let spans_a = SpanSet::from_spans(&parts_after.changed_spans);
        assert!(
            !parts_after.affected_syms.contains(&unrelated_a),
            "unrelated rule must stay excluded after"
        );
        assert!(
            !parts_after.affected_syms.contains(&other_op_a),
            "editing one method must not pull sibling methods through its owning record"
        );
        assert!(
            !spans_a.contains_start(other_op_span_a),
            "editing one method must not put its owning container's extent into changed_spans after"
        );
    }

    #[test]
    fn adding_or_deleting_method_excludes_owner_record_and_sibling_methods() {
        let std = loaded_std();
        let a_two = "\
# fair
record Boxed { x: int }
  op double() → int = self.x + self.x
  op unrelated_op() → int = self.x
";
        let a_three = "\
# fair
record Boxed { x: int }
  op double() → int = self.x + self.x
  op unrelated_op() → int = self.x
  op triple() → int = self.x + self.x + self.x
";
        let base = keyed(&std, &[("a/a.fair", a_two)]);
        let with_third = apply_fair(&base, "a/a.fair", a_three);
        let changed = BTreeSet::from([path("a/a.fair")]);

        for (label, lhs, rhs) in [
            ("add method", &base, &with_third),
            ("delete method", &with_third, &base),
        ] {
            let (parts_l, parts_r) = build_impact(lhs, rhs, &changed)
                .unwrap_or_else(|| panic!("{label} must stay scoped"));
            let boxed_l = sym_named(lhs, "Boxed");
            let boxed_r = sym_named(rhs, "Boxed");
            let other_l = sym_named(lhs, "unrelated_op");
            let other_r = sym_named(rhs, "unrelated_op");
            assert!(
                !parts_l.affected_syms.contains(&boxed_l)
                    && !parts_r.affected_syms.contains(&boxed_r),
                "{label} must not seed owning record Boxed"
            );
            assert!(
                !parts_l.affected_syms.contains(&other_l)
                    && !parts_r.affected_syms.contains(&other_r),
                "{label} must not seed sibling method unrelated_op"
            );
            let other_span_l = lhs.modelled().span(
                lhs.modelled()
                    .signed()
                    .names()
                    .symbols()
                    .node(other_l)
                    .unwrap_or_else(|| panic!("node lhs")),
            );
            let other_span_r = rhs.modelled().span(
                rhs.modelled()
                    .signed()
                    .names()
                    .symbols()
                    .node(other_r)
                    .unwrap_or_else(|| panic!("node rhs")),
            );
            assert!(
                !SpanSet::from_spans(&parts_l.changed_spans).contains_start(other_span_l)
                    && !SpanSet::from_spans(&parts_r.changed_spans).contains_start(other_span_r),
                "{label} must not cover sibling method in changed_spans"
            );
        }
    }

    #[test]
    fn section_and_folder_reaching_via_expand_only_descendants_into_affected_syms() {
        let std = loaded_std();
        let attrs_src = "\
# fair
pub enum tag = a | b
pub record allow { only: set[tag] }
  via attr { on = { folder, `section`, `record` } }
";
        let sec_with = "\
# fair
use attrs { tag, allow }
record outside { x: int }
section s
  via allow { only = { tag.a } }
record inside { x: int }
";
        let sec_without = "\
# fair
use attrs { tag, allow }
record outside { x: int }
section s
record inside { x: int }
";
        let before = keyed(
            &std,
            &[("attrs/attrs.fair", attrs_src), ("sec/sec.fair", sec_with)],
        );
        let after = apply_fair(&before, "sec/sec.fair", sec_without);
        let changed = BTreeSet::from([path("sec/sec.fair")]);
        let (parts_b, parts_a) = build_impact(&before, &after, &changed)
            .unwrap_or_else(|| panic!("section via removal must stay scoped"));
        assert!(
            parts_b
                .affected_syms
                .contains(&sym_named(&before, "inside"))
                && parts_a.affected_syms.contains(&sym_named(&after, "inside")),
            "removing reaching via on section must expand section descendants symmetrically"
        );
        assert!(
            !parts_b
                .affected_syms
                .contains(&sym_named(&before, "outside"))
                && !parts_a
                    .affected_syms
                    .contains(&sym_named(&after, "outside")),
            "removing reaching via on section must not pull records outside the section"
        );
    }

    #[test]
    fn via_law_edit_falls_back_to_full_check() {
        let std = loaded_std();
        let a_before = "# fair\npub const k: int = 1\n";
        let a_after = "# fair\npub const k: int = 2\n";
        let law = "\
# fair
use cfg { k }
fn check_law(x: int) = x + k = x + 1
  via law
";
        let before = keyed(&std, &[("cfg/cfg.fair", a_before), ("laws/laws.fair", law)]);
        let after = apply_fair(&before, "cfg/cfg.fair", a_after);
        let changed = BTreeSet::from([path("cfg/cfg.fair")]);
        assert!(
            build_impact(&before, &after, &changed).is_none(),
            "reaching a via law function must trigger full fallback",
        );
    }

    #[test]
    fn writes_everything_machine_falls_back_to_full_check() {
        let std = loaded_std();
        let a_before = "# fair\npub const k: int = 1\n";
        let a_after = "# fair\npub const k: int = 2\n";
        let m = "\
# fair
use cfg { k }
enum st = idle | done
enum ev = go
var s: st
machine runner over s on ev initial idle otherwise stay
  idle on go when k > 0 → done do unwind
";
        let before = keyed(&std, &[("cfg/cfg.fair", a_before), ("m/m.fair", m)]);
        let after = apply_fair(&before, "cfg/cfg.fair", a_after);
        let changed = BTreeSet::from([path("cfg/cfg.fair")]);

        assert!(
            build_impact(&before, &after, &changed).is_none(),
            "reaching a writes-everything machine must trigger full fallback"
        );
    }
}
