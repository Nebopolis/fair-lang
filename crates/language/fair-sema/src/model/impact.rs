//! Semantic impact closure over a [`Modelled`] design.
//!
//! Answers which declarations can be affected by an edit to a seed set of
//! symbols, which symbols directly or transitively reflect on the design, and
//! which callee rules a step or writing definition can reach.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use fair_lang_base::{FileId, Id, Span};
use fair_names::layer::DeclaredFiles;
use fair_names::layout::LaidOut as _;
use fair_names::symbols::{
    AliasId, AnswerId, ComponentId, ConstId, EffectId, FieldId, FieldOwner, FnId, Group as _,
    Holder, InterfaceId, LineAt, MachineId, MethodId, ModuleId, OpId, ParamId, RecordId, Routine,
    RuleId, SectionId, SubsetId, Sym, Symbols, VarId, VariantId,
};
use fair_syntax::{FlowDecl, NodeId, NodeRef};
use fair_terms::{Callee, TermRef, Terms};
use fair_types::StateSet;
use fair_types::kind::TyId;

use super::HasMachines as _;
use super::applied::{AttrType, HasAttrs as _};
use super::flow::{DataFlow, HasFlows as _};
use super::handles::MachineRef;
use super::machine::Home;
use super::place::Place;
use super::{
    Modelled,
    declared::{Any, kind},
};
use crate::elaborated::{
    HasTerms as _, calls_reading_design, declared_type, enum_named, reads_nodes,
};
use crate::flow::FlowItem;
use crate::form::{AttrSite, BodyKey, StepLine, StepOn};

/// Per-file span entries sorted by `(start, Reverse(end))` with a binary
/// max-end segment tree for `O(depth * log N)` innermost lookup (skipping all
/// non-containing siblings) and `O(log N + matches)` containment queries.
#[derive(Debug)]
struct FileSpans<T> {
    entries: Vec<(u32, u32, T)>,
    cap: usize,
    max_end: Vec<u32>,
}

impl<T> Default for FileSpans<T> {
    fn default() -> FileSpans<T> {
        FileSpans {
            entries: Vec::new(),
            cap: 0,
            max_end: Vec::new(),
        }
    }
}

impl<T> FileSpans<T> {
    fn finish(&mut self) {
        self.entries
            .sort_by_key(|(start, end, _)| (*start, Reverse(*end)));
        let n = self.entries.len();
        if n == 0 {
            self.cap = 0;
            self.max_end.clear();
            return;
        }
        let cap = n.next_power_of_two();
        let mut max_end = vec![0u32; cap * 2];
        for (idx, &(_, end, _)) in self.entries.iter().enumerate() {
            max_end[cap + idx] = end;
        }
        for idx in (1..cap).rev() {
            max_end[idx] = max_end[idx * 2].max(max_end[idx * 2 + 1]);
        }
        self.cap = cap;
        self.max_end = max_end;
    }

    fn innermost(&self, start: u32, end: u32) -> Option<&T> {
        let before = self.entries.partition_point(|(s, ..)| *s <= start);
        if before == 0 || self.cap == 0 {
            return None;
        }
        let mut best: Option<(u32, &T)> = None;
        self.visit_innermost(1, 0, self.cap, before, end, &mut best);
        best.map(|(_, item)| item)
    }

    fn visit_innermost<'a>(
        &'a self,
        node: usize,
        lo: usize,
        hi: usize,
        before: usize,
        end: u32,
        best: &mut Option<(u32, &'a T)>,
    ) {
        if lo >= before || self.max_end[node] < end {
            return;
        }
        if node >= self.cap {
            let (entry_start, entry_end, item) = &self.entries[node - self.cap];
            let width = entry_end.saturating_sub(*entry_start);
            if best.is_none_or(|(best_width, _)| width < best_width) {
                *best = Some((width, item));
            }
            return;
        }
        let mid = lo + (hi - lo) / 2;
        if mid < before {
            self.visit_innermost(node * 2 + 1, mid, hi, before, end, best);
        }
        self.visit_innermost(node * 2, lo, mid, before, end, best);
    }
}

/// Per-file span index supporting `O(depth * log N)` innermost lookup and
/// `O(log N + matches)` containment queries.
#[derive(Debug)]
struct SpanBuckets<T> {
    by_file: BTreeMap<FileId, FileSpans<T>>,
}

impl<T> Default for SpanBuckets<T> {
    fn default() -> SpanBuckets<T> {
        SpanBuckets {
            by_file: BTreeMap::new(),
        }
    }
}

impl<T> SpanBuckets<T> {
    fn push(&mut self, span: Span, item: T) {
        self.by_file
            .entry(span.file())
            .or_default()
            .entries
            .push((span.start(), span.end(), item));
    }

    fn finish(&mut self) {
        for bucket in self.by_file.values_mut() {
            bucket.finish();
        }
    }

    fn innermost(&self, span: Span) -> Option<&T> {
        self.by_file
            .get(&span.file())?
            .innermost(span.start(), span.end())
    }

    fn in_span(&self, outer: Span) -> impl Iterator<Item = &T> {
        let slice = self.by_file.get(&outer.file()).map_or(&[][..], |bucket| {
            let entries = &bucket.entries;
            let lo = entries.partition_point(|(start, ..)| *start < outer.start());
            let hi = entries.partition_point(|(start, ..)| *start <= outer.end());
            &entries[lo..hi]
        });
        slice
            .iter()
            .filter(move |(_, end, _)| *end <= outer.end())
            .map(|(_, _, item)| item)
    }
}

/// Coalesced per-file span set answering whether any outer span covers a query
/// span's start byte in `O(log N)` (matching `NodeSpans::innermost`).
#[derive(Default, Debug)]
pub struct SpanSet {
    by_file: BTreeMap<FileId, Vec<(u32, u32)>>,
}

impl SpanSet {
    /// Builds a coalesced span index from `spans`.
    #[must_use]
    pub fn from_spans(spans: &BTreeSet<Span>) -> SpanSet {
        let mut by_file: BTreeMap<FileId, Vec<(u32, u32)>> = BTreeMap::new();
        for &span in spans {
            by_file
                .entry(span.file())
                .or_default()
                .push((span.start(), span.end()));
        }
        for intervals in by_file.values_mut() {
            intervals.sort_unstable();
            let mut merged: Vec<(u32, u32)> = Vec::with_capacity(intervals.len());
            for (start, end) in intervals.drain(..) {
                if let Some(last) = merged.last_mut()
                    && start <= last.1
                {
                    last.1 = last.1.max(end);
                } else {
                    merged.push((start, end));
                }
            }
            *intervals = merged;
        }
        SpanSet { by_file }
    }

    /// Whether any indexed span covers `inner.start()`.
    #[must_use]
    pub fn contains_start(&self, inner: Span) -> bool {
        let Some(intervals) = self.by_file.get(&inner.file()) else {
            return false;
        };
        let at = inner.start();
        let before = intervals.partition_point(|&(start, _)| start <= at);
        let Some(&(_, end)) = before.checked_sub(1).and_then(|idx| intervals.get(idx)) else {
            return false;
        };
        at < end || (at == inner.end() && at == end)
    }
}

/// Semantic dependency graph over one [`Modelled`] design.
#[derive(Debug)]
pub struct ImpactGraph {
    /// Directed impact edges: if `key` changes, every symbol in `edges[key]` may change.
    edges: BTreeMap<Sym, BTreeSet<Sym>>,
    /// If `key` changes, the goals of each symbol in `asked_with[key]` are asked again, though it says
    /// what it said, so nothing that only reads it is.
    asked_with: BTreeMap<Sym, BTreeSet<Sym>>,
    /// The definitions of each op with a rule: a finding of one is keyed by that rule, as the others' are.
    answers_ruled: BTreeMap<Sym, BTreeSet<Sym>>,
    /// The rules that the goals of each declaration take as holding though its text does not name
    /// them: before a step, and where it gives a value that a type asks a condition of.
    takes_as_held: BTreeMap<Sym, BTreeSet<Sym>>,
    /// Direct children under each `Holder::parent` (`Module -> Section/Decl`, `Section -> Decl`, `Decl -> Decl`).
    holder_children: BTreeMap<Sym, Vec<Sym>>,
    /// Flow targets owned by each `Module` or `Section` holder so reaching attributes propagate to flows.
    holder_flow_targets: BTreeMap<Sym, Vec<Sym>>,
    /// Holders that carry an own `via` attribute whose effect reaches descendants (or did not compute).
    reaches_holders: BTreeSet<Sym>,
    /// Design `via law` functions, which apply globally across all goals.
    design_laws: BTreeSet<Sym>,
    /// Machines having a step whose write footprint is `Reach::Everything`.
    writes_everything: BTreeSet<Sym>,
    /// Per-file span index mapping source spans to their innermost declaration or transition owner.
    spans_by_file: SpanBuckets<Sym>,
    /// Per-file span index mapping flow line extents to their endpoints, machines, and carried items.
    flow_line_seeds_by_file: SpanBuckets<Vec<Sym>>,
    /// Per-file span index mapping `via` attribute record paths to their holder targets.
    attr_sites_by_file: SpanBuckets<Vec<Sym>>,
    /// Forward call graph (`caller -> callees`) for computing `CanTake` reachable call rules.
    forward_calls: BTreeMap<Sym, BTreeSet<Sym>>,
    /// Reverse call graph (`callee -> callers`) for on-demand `CanTake` reverse walks.
    reverse_calls: BTreeMap<Sym, BTreeSet<Sym>>,
    /// Rules directly attached to a callable or op (for `CanTake` call-rule redirection).
    callee_rules: BTreeMap<Sym, BTreeSet<RuleId>>,
    /// Reverse map (`rule -> owners`) for on-demand `CanTake` caller walks.
    rule_owners: BTreeMap<RuleId, BTreeSet<Sym>>,
    /// Union of all rules appearing in `callee_rules` for fast early-exit checks.
    all_callee_rules: BTreeSet<RuleId>,
    /// Design writing op definitions (`AnswerId`) that ask `CanTake` with `Subject::WHOLE`.
    can_take_answers: BTreeSet<Sym>,
    /// Design machines that ask `CanTake` with per-step `Subject::step`.
    can_take_machines: BTreeSet<Sym>,
    /// The owner of each body that reads more of the design than edges can name.
    reads_design: BTreeSet<Sym>,
}

impl ImpactGraph {
    /// Builds the semantic impact graph of `model`.
    #[must_use]
    pub(super) fn build(model: &Modelled) -> ImpactGraph {
        let mut graph = ImpactGraph {
            edges: BTreeMap::new(),
            asked_with: BTreeMap::new(),
            answers_ruled: BTreeMap::new(),
            takes_as_held: BTreeMap::new(),
            holder_children: BTreeMap::new(),
            holder_flow_targets: BTreeMap::new(),
            reaches_holders: BTreeSet::new(),
            design_laws: BTreeSet::new(),
            writes_everything: BTreeSet::new(),
            spans_by_file: SpanBuckets::default(),
            flow_line_seeds_by_file: SpanBuckets::default(),
            attr_sites_by_file: SpanBuckets::default(),
            forward_calls: BTreeMap::new(),
            reverse_calls: BTreeMap::new(),
            callee_rules: BTreeMap::new(),
            rule_owners: BTreeMap::new(),
            all_callee_rules: BTreeSet::new(),
            can_take_answers: BTreeSet::new(),
            can_take_machines: BTreeSet::new(),
            reads_design: BTreeSet::new(),
        };
        let flow_targets_by_node = build_flow_targets_index(model);
        graph.index_spans_and_hierarchy(model, &flow_targets_by_node);
        graph.index_layouts(model);
        graph.index_names_and_bodies(model);
        graph.index_unnamed_reads(model);
        graph.index_signatures(model);
        graph.index_attributes(model, &flow_targets_by_node);
        graph.index_machines(model);
        graph.index_given_rules(model);
        graph.index_flows(model, &flow_targets_by_node);
        graph.index_provisions_and_laws(model);
        graph.index_callee_rules(model);
        graph.attr_sites_by_file.finish();
        graph
    }

    /// Innermost declaration or transition owner covering `span`.
    #[must_use]
    pub fn sym_around(&self, span: Span) -> Option<Sym> {
        self.spans_by_file.innermost(span).copied()
    }

    /// Every declaration or transition owner whose indexed span lies inside `span`.
    #[must_use]
    pub fn syms_in_span(&self, span: Span) -> Vec<Sym> {
        self.spans_by_file.in_span(span).copied().collect()
    }

    /// Every declaration, attribute holder, or flow target seeded by editing `span`.
    #[must_use]
    pub fn seeds_in_span(&self, span: Span) -> Vec<Sym> {
        let mut seeds = Vec::new();
        if let Some(sym) = self.sym_around(span) {
            seeds.push(sym);
        }
        seeds.extend(self.spans_by_file.in_span(span).copied());
        seeds.extend(self.attr_holders_in(span));
        seeds.extend(self.flow_line_seeds_in(span));
        seeds
    }

    /// Symbols seeded by every flow line covering or lying inside `span`.
    fn flow_line_seeds_in(&self, span: Span) -> Vec<Sym> {
        let mut seeds = self.flow_line_targets_around(span).to_vec();
        seeds.extend(
            self.flow_line_seeds_by_file
                .in_span(span)
                .flat_map(|targets| targets.iter().copied()),
        );
        seeds
    }

    /// Semantic targets of the innermost flow line covering `span`, if any.
    #[must_use]
    pub fn flow_line_targets_around(&self, span: Span) -> &[Sym] {
        self.flow_line_seeds_by_file
            .innermost(span)
            .map_or(&[], Vec::as_slice)
    }

    /// Whether any symbol in `syms` is a design `via law` function.
    #[must_use]
    pub fn contains_design_law(&self, syms: &BTreeSet<Sym>) -> bool {
        self.design_laws.iter().any(|law| syms.contains(law))
    }

    /// Holder targets of every `via` attribute whose record path lies inside `span`.
    fn attr_holders_in(&self, span: Span) -> Vec<Sym> {
        self.attr_sites_by_file
            .in_span(span)
            .flat_map(|targets| targets.iter().copied())
            .collect()
    }

    /// Whether `sym` carries a reaching `via` attribute in this model.
    #[must_use]
    pub fn has_reaching_attr(&self, sym: Sym) -> bool {
        self.reaches_holders.contains(&sym)
    }

    /// Whether `sym` is a design writing op definition (`AnswerId`) that asks `CanTake`.
    #[must_use]
    pub fn is_can_take_answer(&self, sym: Sym) -> bool {
        self.can_take_answers.contains(&sym)
    }

    /// Whether `rule` is attached to any callable or op as a callee rule.
    #[must_use]
    pub fn has_callee_rule(&self, rule: RuleId) -> bool {
        self.all_callee_rules.contains(&rule)
    }

    /// Every `CanTake` root (writing `AnswerId`s, and `MachineId`s when
    /// `include_machines` is set) that can transitively reach `rule`.
    #[must_use]
    pub fn can_take_callers_of_rule(&self, rule: RuleId, include_machines: bool) -> Vec<Sym> {
        if !self.all_callee_rules.contains(&rule) {
            return Vec::new();
        }
        let start = Sym::from(rule);
        let mut visited = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut callers = Vec::new();
        while let Some(sym) = queue.pop_front() {
            if self.can_take_answers.contains(&sym)
                || (include_machines && self.can_take_machines.contains(&sym))
            {
                callers.push(sym);
            }
            if let Some(rule_id) = RuleId::of(sym)
                && let Some(owners) = self.rule_owners.get(&rule_id)
            {
                for &owner in owners {
                    if visited.insert(owner) {
                        queue.push_back(owner);
                    }
                }
            }
            if let Some(prevs) = self.reverse_calls.get(&sym) {
                for &prev in prevs {
                    if visited.insert(prev) {
                        queue.push_back(prev);
                    }
                }
            }
        }
        callers
    }

    /// Starts an incremental semantic impact closure over this graph.
    #[must_use]
    pub const fn closure(&self) -> ImpactClosure<'_> {
        ImpactClosure {
            graph: self,
            affected: BTreeSet::new(),
            expanded: BTreeSet::new(),
            force_expand: BTreeSet::new(),
        }
    }

    /// Every callee rule transitively reachable from `root` through calls,
    /// `via step_of` effects, `Op -> Answer` dispatch, `StepBy::Served` rules,
    /// and calls written inside callee rules.
    #[must_use]
    pub fn reachable_call_rules(&self, root: Sym) -> BTreeSet<RuleId> {
        let mut visited = BTreeSet::from([root]);
        let mut queue = VecDeque::from([root]);
        let mut rules = BTreeSet::new();
        while let Some(sym) = queue.pop_front() {
            if let Some(direct) = self.callee_rules.get(&sym) {
                for &rule in direct {
                    rules.insert(rule);
                    let rule_sym = Sym::from(rule);
                    if visited.insert(rule_sym) {
                        queue.push_back(rule_sym);
                    }
                }
            }
            if let Some(callees) = self.forward_calls.get(&sym) {
                for &callee in callees {
                    if visited.insert(callee) {
                        queue.push_back(callee);
                    }
                }
            }
        }
        rules
    }

    fn enqueue_descendants(
        &self,
        holder: Sym,
        affected: &mut BTreeSet<Sym>,
        expanded: &mut BTreeSet<Sym>,
        added: &mut Vec<Sym>,
        queue: &mut VecDeque<Sym>,
    ) {
        if !expanded.insert(holder) {
            return;
        }
        let mut stack = vec![holder];
        while let Some(cur) = stack.pop() {
            if let Some(flow_targets) = self.holder_flow_targets.get(&cur) {
                for &target in flow_targets {
                    if affected.insert(target) {
                        added.push(target);
                        queue.push_back(target);
                    }
                }
            }
            let Some(children) = self.holder_children.get(&cur) else {
                continue;
            };
            for &child in children {
                if affected.insert(child) {
                    added.push(child);
                    queue.push_back(child);
                }
                if expanded.insert(child) {
                    stack.push(child);
                }
            }
        }
    }

    fn add_edge(&mut self, from: Sym, to: Sym) {
        if from != to {
            self.edges.entry(from).or_default().insert(to);
        }
    }

    fn add_bi_edge(&mut self, a: Sym, b: Sym) {
        self.add_edge(a, b);
        self.add_edge(b, a);
    }

    fn add_asked(&mut self, from: Sym, to: Sym) {
        self.asked_with.entry(from).or_default().insert(to);
    }

    /// Each declaration whose own goals are asked again when those of `affected`
    /// are, though it says what it said.
    pub fn asked_beside(&self, affected: impl Iterator<Item = Sym>) -> BTreeSet<Sym> {
        let direct = affected.filter_map(|sym| self.asked_with.get(&sym));
        let mut asked: BTreeSet<Sym> = direct.flatten().copied().collect();
        let shared = asked.iter().filter_map(|op| self.answers_ruled.get(op));
        let shared: Vec<Sym> = shared.flatten().copied().collect();
        asked.extend(shared);
        asked
    }

    /// Each declaration with the rules it takes as holding and does not name, which a
    /// change of any machine can change.
    pub fn takes_as_held(&self) -> impl Iterator<Item = (Sym, &BTreeSet<Sym>)> {
        self.takes_as_held.iter().map(|(of, rules)| (*of, rules))
    }

    /// The rules `of` takes as holding and does not name.
    #[must_use]
    pub fn held_for(&self, of: Sym) -> Option<&BTreeSet<Sym>> {
        self.takes_as_held.get(&of)
    }

    fn add_call_edge(&mut self, from: Sym, to: Sym) {
        self.forward_calls.entry(from).or_default().insert(to);
        self.reverse_calls.entry(to).or_default().insert(from);
    }

    fn record_callee_rule(&mut self, owner: Sym, rule: RuleId) {
        self.callee_rules.entry(owner).or_default().insert(rule);
        self.rule_owners.entry(rule).or_default().insert(owner);
        self.all_callee_rules.insert(rule);
    }

    fn index_spans_and_hierarchy(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        let symbols = model.signed().names().symbols();
        let sigs = model.signed().sigs();
        for sym in symbols.design_ids() {
            if let Some(node) = symbols.node(sym) {
                self.spans_by_file.push(model.span(node), sym);
            }
            if let Some(parent) = Holder::Decl(sym).parent(symbols) {
                self.holder_children.entry(parent).or_default().push(sym);
            }
            if MachineId::of(sym).is_some() {
                self.can_take_machines.insert(sym);
            } else if AnswerId::of(sym).is_some_and(|answer| sigs.stepped_op(answer).is_some()) {
                self.can_take_answers.insert(sym);
            }
            if let Some(owner) = sym.above(symbols)
                && ModuleId::of(owner).is_none()
                && SectionId::of(owner).is_none()
                && ComponentId::of(owner).is_none()
            {
                self.add_edge(owner, sym);
                // Independent members (`Method`, `Subset`) do not alter their
                // owning type's definition or unrelated callers of that type.
                if MethodId::of(sym).is_none() && SubsetId::of(sym).is_none() {
                    self.add_edge(sym, owner);
                }
            }
        }
        let mut transition_parents: BTreeMap<NodeRef, Sym> = BTreeMap::new();
        for line in symbols.lines() {
            match line {
                LineAt::Transition(at) | LineAt::Case(at, _) => {
                    if let Some(parent) = Holder::Line(line).parent(symbols) {
                        let node = NodeRef::from(at);
                        transition_parents.insert(node, parent);
                        self.spans_by_file.push(model.span(node), parent);
                    }
                }
                LineAt::Flow(at) => {
                    if let Some(parent) = Holder::Line(line).parent(symbols) {
                        let targets = holder_targets(
                            Holder::Line(LineAt::Flow(at)),
                            flow_targets_by_node,
                            symbols,
                        );
                        self.holder_flow_targets
                            .entry(parent)
                            .or_default()
                            .extend(targets);
                    }
                }
            }
        }
        // Index full outline extents (including `pub` and indented child lines) in
        // one bottom-up pass per file so non-body names on child lines (spreads,
        // includes, transition targets) and multi-line flow lines resolve in O(N).
        let mut flow_node_extents: BTreeMap<NodeId<Id<FlowDecl>>, Span> = BTreeMap::new();
        let mut indexer = OutlineIndexer {
            model,
            transition_parents: &transition_parents,
            spans_by_file: &mut self.spans_by_file,
            flow_node_extents: &mut flow_node_extents,
        };
        for (file_id, source) in model.parsed().sources() {
            let file = source.file();
            for (spot, line) in file.tops() {
                let _ = indexer.walk(file_id, file, spot, line);
            }
        }
        for (&flow_node, &span) in &flow_node_extents {
            let targets = holder_targets(
                Holder::Line(LineAt::Flow(flow_node)),
                flow_targets_by_node,
                symbols,
            );
            if !targets.is_empty() {
                self.flow_line_seeds_by_file.push(span, targets);
            }
        }
        for (&flow_node, targets) in flow_targets_by_node {
            if !flow_node_extents.contains_key(&flow_node) {
                let span = model.span(NodeRef::from(flow_node));
                self.flow_line_seeds_by_file.push(span, targets.clone());
            }
        }
        for (_, attr) in model.applied().written() {
            if let Some(holder_sym) = holder_sym(attr.site.on, symbols)
                && !matches!(attr.site.on, Holder::Line(LineAt::Flow(_)))
            {
                self.spans_by_file
                    .push(model.span(attr.site.at), holder_sym);
            }
        }
        // Finish `spans_by_file` and `flow_line_seeds_by_file` before
        // `index_names_and_bodies` queries them.
        self.spans_by_file.finish();
        self.flow_line_seeds_by_file.finish();
    }

    fn index_layouts(&mut self, model: &Modelled) {
        let names = model.signed().names();
        let symbols = names.symbols();
        let layouts = names.layouts();
        for sym in symbols.design_ids() {
            if let Some(record) = RecordId::of(sym)
                && let Some(Ok(laid)) = RecordId::found(layouts, record)
            {
                for taken in laid.takes() {
                    if taken.holder != record {
                        self.add_edge(Sym::from(taken.holder), sym);
                    }
                }
            } else if let Some(variant) = VariantId::of(sym)
                && let Some(Ok(laid)) = layouts.payload(variant)
            {
                for taken in laid.takes() {
                    if let FieldOwner::Record(record) = taken.holder {
                        self.add_edge(Sym::from(record), sym);
                    }
                }
            } else if let Some(interface) = InterfaceId::of(sym)
                && let Some(Ok(laid)) = InterfaceId::found(layouts, interface)
            {
                for taken in laid.takes() {
                    if taken.holder != interface {
                        self.add_edge(Sym::from(taken.holder), sym);
                    }
                }
            }
        }
    }

    fn index_names_and_bodies(&mut self, model: &Modelled) {
        let names = model.signed().names();
        let symbols = names.symbols();
        let mut written_refs = Vec::new();
        for (target, written) in names.names_written() {
            if written.declares {
                continue;
            }
            let span = model.span(written.node);
            if let Some(enclosing) = self.sym_around(span) {
                self.add_edge(target, enclosing);
                written_refs.push((enclosing, target));
            }
            let flow_targets = self.flow_line_targets_around(span).to_vec();
            for flow_target in flow_targets {
                self.add_edge(target, flow_target);
                written_refs.push((flow_target, target));
            }
        }
        let scope_sensitive = compute_scope_sensitive_routines(model, &written_refs);
        for (enclosing, target) in written_refs {
            if scope_sensitive.contains(&target) {
                self.add_edge(enclosing, target);
            }
        }
        // Scan both std and design bodies so std helpers calling reflecting ops
        // or callee rules propagate through `edges` and `forward_calls`.
        for (key, body) in model.bodies().every::<BodyKey>() {
            if matches!(key, BodyKey::Attribute(_)) {
                continue;
            }
            let owner = body_owner(key, body.built().owner(), symbols);
            for (node, _) in body.built().all_term_nodes() {
                if let Some(target) = names.symbol_at(node) {
                    self.add_edge(target, owner);
                }
            }
            for (callee, _) in body.built().calls_written() {
                let target = callee.symbol();
                self.add_edge(target, owner);
                // Routines that read reached instance/component scopes inherit
                // their field/component bindings from the callers that reach them.
                if scope_sensitive.contains(&target) {
                    self.add_edge(owner, target);
                }
                self.add_call_edge(owner, target);
            }
            for const_id in body.built().const_refs() {
                self.add_edge(Sym::from(const_id), owner);
            }
        }
        for (_, viewed) in model.bodies().each::<StepLine>() {
            let parts = viewed.parts();
            let machine = Sym::from(parts.machine);
            if let Ok(from) = &parts.from {
                for set in from {
                    self.link_state_set(set, machine);
                }
            }
            for case in &parts.cases {
                if let Ok(goes) = &case.to
                    && let Some(set) = goes.state()
                {
                    self.link_state_set(set, machine);
                }
            }
        }
        for sym in symbols.every_id() {
            if let Some(effect) = EffectId::of(sym)
                && let Some(step_of) = model
                    .try_signature(Callee::from(effect))
                    .and_then(super::effects::Footprint::step)
            {
                let machine = Sym::from(step_of.machine);
                self.add_edge(machine, sym);
                self.add_call_edge(sym, machine);
            }
        }
    }

    /// Links each body to what it reads with no name of it written, and marks
    /// each that reads the design whole.
    fn index_unnamed_reads(&mut self, model: &Modelled) {
        let symbols = model.signed().names().symbols();
        for (key, body) in model.bodies().every::<BodyKey>() {
            let terms = body.built();
            let owners = match key {
                BodyKey::Attribute(site) => self.attribute_targets(site, model),
                _ => vec![body_owner(key, terms.owner(), symbols)],
            };
            match unnamed_reads(terms, model) {
                Some(read) => {
                    for (&from, &owner) in
                        (read.iter()).flat_map(|from| owners.iter().map(move |owner| (from, owner)))
                    {
                        self.add_edge(from, owner);
                    }
                }
                None => self.reads_design.extend(owners),
            }
        }
    }

    /// What the attribute at `site` changes: its holder, the machine of its
    /// transition, or the ends of its flow line, its folder where they do not
    /// read.
    fn attribute_targets(&self, site: AttrSite, model: &Modelled) -> Vec<Sym> {
        let symbols = model.signed().names().symbols();
        match site.on {
            Holder::Decl(sym) => vec![sym],
            Holder::Line(LineAt::Transition(_) | LineAt::Case(..)) => {
                site.on.parent(symbols).into_iter().collect()
            }
            Holder::Line(LineAt::Flow(at)) => {
                let targets = self.flow_line_targets_around(model.span(NodeRef::from(at)));
                if targets.is_empty() {
                    (site.on.parent(symbols))
                        .map_or_default(|parent| vec![symbols.module_of(parent)])
                } else {
                    targets.to_vec()
                }
            }
        }
    }

    fn link_state_set(&mut self, set: &StateSet, machine: Sym) {
        if let StateSet::Choice(const_id, _) = set {
            self.add_edge(Sym::from(*const_id), machine);
        }
    }

    fn index_signatures(&mut self, model: &Modelled) {
        let symbols = model.signed().names().symbols();
        let types = model.signed().types();
        let sigs = model.signed().sigs();
        let link_ty = |graph: &mut Self, owner: Sym, ty: TyId| {
            for dep in types.ty(ty).referenced_syms() {
                graph.add_edge(dep, owner);
            }
        };
        for sym in symbols.design_ids() {
            if let Some(id) = FieldId::of(sym)
                && let Ok(&ty) = sigs.of(id)
            {
                link_ty(self, sym, ty);
            } else if let Some(id) = AliasId::of(sym)
                && let Ok(&ty) = sigs.of(id)
            {
                link_ty(self, sym, ty);
            } else if let Some(id) = ConstId::of(sym)
                && let Ok(&ty) = sigs.of(id)
            {
                link_ty(self, sym, ty);
            } else if let Some(id) = VarId::of(sym)
                && let Ok(&ty) = sigs.of(id)
            {
                link_ty(self, sym, ty);
            } else if let Some(id) = ParamId::of(sym)
                && let Ok(&ty) = sigs.of(id)
            {
                link_ty(self, sym, ty);
            } else if let Some(id) = FnId::of(sym)
                && let Ok(sig) = sigs.of(id)
                && let Some(res) = sig.result
            {
                link_ty(self, sym, res);
            } else if let Some(id) = MethodId::of(sym)
                && let Ok(sig) = sigs.of(id)
                && let Some(res) = sig.result
            {
                link_ty(self, sym, res);
            } else if let Some(id) = OpId::of(sym)
                && let Ok(sig) = sigs.of(id)
            {
                for input in &sig.inputs {
                    link_ty(self, sym, input.value.ty);
                }
                if let Some(res) = &sig.result {
                    link_ty(self, sym, res.ty);
                }
            } else if let Some(id) = MachineId::of(sym)
                && let Ok(sig) = sigs.of(id)
            {
                if let Some(on) = sig.on {
                    link_ty(self, sym, on);
                }
                if let Some(inst) = sig.instance {
                    link_ty(self, sym, inst);
                }
                if let Ok(states) = sig.states() {
                    self.add_edge(Sym::from(states), sym);
                }
            } else if let Some(id) = AnswerId::of(sym)
                && let Ok(sig) = sigs.of(id)
            {
                let op_sym = Sym::from(sig.op);
                // A caller that names a provider reaches this definition through its record.
                self.add_edge(op_sym, sym);
                self.add_asked(sym, op_sym);
                self.add_call_edge(op_sym, sym);
            }
        }
    }

    fn index_attributes(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        let symbols = model.signed().names().symbols();
        let applied = model.applied();
        for (_, attr) in applied.written() {
            let record_sym = Sym::from(attr.record);
            let targets = holder_targets(attr.site.on, flow_targets_by_node, symbols);
            let site_span = model.span(attr.site.at);
            self.attr_sites_by_file.push(site_span, targets.clone());
            let reaches = matches!(attr.site.on, Holder::Decl(_))
                && !matches!(
                    applied.type_of(attr.record),
                    Some(AttrType::Described(desc)) if !desc.reaches
                );
            for target in targets {
                self.add_edge(record_sym, target);
                if reaches {
                    self.reaches_holders.insert(target);
                }
            }
        }
        // Any symbol written inside a `via` body seeds the holder's semantic targets.
        for (site, body) in model.bodies().every::<AttrSite>() {
            let targets = holder_targets(site.on, flow_targets_by_node, symbols);
            let names = model.signed().names();
            for (node, _) in body.built().all_term_nodes() {
                if let Some(sym) = names.symbol_at(node) {
                    for &target in &targets {
                        self.add_edge(sym, target);
                    }
                }
            }
            for (callee, _) in body.built().calls_written() {
                for &target in &targets {
                    self.add_edge(callee.symbol(), target);
                }
            }
            for const_id in body.built().const_refs() {
                for &target in &targets {
                    self.add_edge(Sym::from(const_id), target);
                }
            }
        }
    }

    /// The rules of a state that are given where a type asks a condition of a value.
    fn index_given_rules(&mut self, model: &Modelled) {
        for owed in model.obligations() {
            let owner = owed.owner().sym();
            let rules = owed.given_in().rules;
            let rules = rules.iter().map(|given| Sym::from(given.rule));
            let held = self.takes_as_held.entry(owner).or_default();
            held.extend(rules.clone());
            for rule in rules {
                self.add_asked(rule, owner);
            }
        }
    }

    fn index_machines(&mut self, model: &Modelled) {
        let mut home_served_ops: BTreeMap<Home, BTreeSet<OpId>> = BTreeMap::new();
        let served_op_rules = self.index_synthesized_machine_rules(model, &mut home_served_ops);
        let vars_holding_record = build_vars_holding_record(model);
        let symbols = model.signed().names().symbols();
        // Count every declared machine (modelled or not) per home, matching `Servers::of`.
        let mut machines_by_home: BTreeMap<Home, Vec<Sym>> = BTreeMap::new();
        for machine in symbols.design_ids().filter_map(MachineId::of) {
            let home = super::flow::home(model, machine);
            machines_by_home
                .entry(home)
                .or_default()
                .push(Sym::from(machine));
        }
        for machine in model.modelled_machines() {
            let home = super::flow::home(model, machine.of.machine);
            for step in machine.steps() {
                if let Some(op) = step.step.by.served() {
                    home_served_ops.entry(home).or_default().insert(op);
                }
            }
            self.index_one_machine(model, machine, &served_op_rules, &vars_holding_record);
        }
        // Transitions that explicitly take an op can suppress or restore
        // untargeted `StepBy::Served` synthesis for sibling machines in the same home.
        for (_, viewed) in model.bodies().each::<StepLine>() {
            let parts = viewed.parts();
            let home = super::flow::home(model, parts.machine);
            for op in parts.on.iter().filter_map(StepOn::op) {
                if served_op_rules.contains_key(&op) {
                    home_served_ops.entry(home).or_default().insert(op);
                }
            }
        }
        // Connect each home's candidate machines through `op_sym` (two-hop via
        // `m_i <-> op_sym <-> m_j`, avoiding `O(K^2)` pairwise cliques).
        for (op, machines) in model.ambiguous_ops() {
            let op_sym = op.sym();
            for machine in machines {
                self.add_bi_edge(op_sym, machine.sym());
            }
        }
        for (home, ops) in home_served_ops {
            let Some(m_syms) = machines_by_home.get(&home) else {
                continue;
            };
            if m_syms.len() > 1 {
                for op in ops {
                    let op_sym = Sym::from(op);
                    for &m_sym in m_syms {
                        self.add_bi_edge(op_sym, m_sym);
                    }
                }
            }
        }
        self.index_lifespans(model);
    }

    /// Connects each lifespan's root, attribute record, machines, held/started
    /// places, start-outcome rules, and kept rules so edits to any part reach
    /// every lifespan end goal that depends on it.
    fn index_lifespans(&mut self, model: &Modelled) {
        let lifespans = model.lifespans();
        for lifespan in lifespans.each_lifespan() {
            let root_sym = lifespan.root.sym();
            self.add_bi_edge(root_sym, Sym::from(lifespan.kind.attr));
            for &m in &lifespan.machines {
                self.add_bi_edge(root_sym, Sym::from(m));
            }
            let places = lifespan
                .holds
                .places()
                .into_iter()
                .flatten()
                .chain(lifespan.starts.places().into_iter().flatten())
                .chain(lifespan.kept_collections.iter().map(|c| &c.place));
            for place in places {
                if let Some(p_sym) = place_root_sym(place) {
                    self.add_bi_edge(root_sym, p_sym);
                }
            }
            for end in &lifespan.ends {
                for rule in end.outcome_rules() {
                    let r_sym = Sym::from(rule);
                    self.add_bi_edge(root_sym, r_sym);
                    for &m in &lifespan.machines {
                        self.add_edge(r_sym, Sym::from(m));
                    }
                }
                for rule in end.kept_rules() {
                    let r_sym = Sym::from(rule);
                    self.add_edge(root_sym, r_sym);
                    self.add_asked(root_sym, r_sym);
                    for &m in &lifespan.machines {
                        self.add_asked(Sym::from(m), r_sym);
                    }
                }
            }
        }
        // Connect lifespan event rules to the attribute types whose events they name.
        for (rule_id, viewed) in model.bodies().every::<RuleId>() {
            let r_sym = Sym::from(rule_id);
            let parts = viewed.parts();
            for taken in &parts.parts.on {
                let Some(variant) = taken.occasion.as_event() else {
                    continue;
                };
                for kind in lifespans.kinds().values() {
                    if kind.ends == variant || kind.cuts == Some(variant) {
                        self.add_bi_edge(r_sym, Sym::from(kind.attr));
                        if let Some(root) = lifespans.root_of(model, r_sym) {
                            self.add_bi_edge(r_sym, root.sym());
                        }
                    }
                }
            }
        }
    }

    /// Links standalone rules that synthesize `StepBy::Served` steps back to
    /// the machines and ops they affect, records every candidate `(Home, OpId)`
    /// in `home_served_ops`, and returns untargeted op rules per op.
    fn index_synthesized_machine_rules(
        &mut self,
        model: &Modelled,
        home_served_ops: &mut BTreeMap<Home, BTreeSet<OpId>>,
    ) -> BTreeMap<OpId, Vec<RuleId>> {
        let mut served_op_rules: BTreeMap<OpId, Vec<RuleId>> = BTreeMap::new();
        for (rule_id, viewed) in model.bodies().every::<RuleId>() {
            let r_sym = Sym::from(rule_id);
            let parts = viewed.parts();
            let ops: Vec<OpId> = parts.parts.ops().collect();
            if ops.is_empty() {
                continue;
            }
            for &op in &ops {
                self.add_edge(r_sym, Sym::from(op));
                if parts.parts.machine().is_none() {
                    served_op_rules.entry(op).or_default().push(rule_id);
                }
            }
            if let Some(machine) = parts.parts.machine() {
                let m_sym = Sym::from(machine);
                let home = super::flow::home(model, machine);
                self.add_edge(r_sym, m_sym);
                self.record_callee_rule(m_sym, rule_id);
                home_served_ops.entry(home).or_default().extend(ops);
            } else {
                for home in
                    super::flow::served_by(model, &parts.parts, viewed.built().owner()).homes()
                {
                    home_served_ops
                        .entry(home)
                        .or_default()
                        .extend(ops.iter().copied());
                }
            }
        }
        served_op_rules
    }

    fn index_one_machine(
        &mut self,
        model: &Modelled,
        machine: MachineRef<'_>,
        served_op_rules: &BTreeMap<OpId, Vec<RuleId>>,
        vars_holding_record: &BTreeMap<RecordId, Vec<Sym>>,
    ) {
        let m_sym = machine.declared().sym();
        for rule_id in machine.state_rules() {
            self.add_edge(Sym::from(rule_id), m_sym);
            self.add_asked(m_sym, Sym::from(rule_id));
        }
        for held in &machine.of.rules {
            self.add_asked(m_sym, Sym::from(held.rule));
        }
        let at_rest = model.rules_at_rest(machine.of.machine).iter();
        let held = self.takes_as_held.entry(m_sym).or_default();
        held.extend(at_rest.copied().map(Sym::from));
        if let Some(root_sym) = place_root_sym(&machine.of.state) {
            self.add_edge(m_sym, root_sym);
        }
        if let Some(each) = &machine.of.each
            && let Some(root_sym) = place_root_sym(each)
        {
            self.add_edge(m_sym, root_sym);
        }
        if let Some(inst_ty) = machine.of.instance {
            for own in model.signed().types().records_reached(inst_ty) {
                if let Some(vars) = vars_holding_record.get(&own) {
                    for &var_sym in vars {
                        self.add_edge(m_sym, var_sym);
                    }
                }
            }
        }
        for step in machine.steps() {
            for rule in step.serves() {
                let rule_id = rule.id();
                self.add_edge(Sym::from(rule_id), m_sym);
                self.record_callee_rule(m_sym, rule_id);
            }
            if let Some(op) = step.step.by.served() {
                self.add_edge(Sym::from(op), m_sym);
                if let Some(rules) = served_op_rules.get(&op) {
                    for &rule_id in rules {
                        self.add_edge(Sym::from(rule_id), m_sym);
                        self.record_callee_rule(m_sym, rule_id);
                    }
                }
            }
            for refinement in step.refinements() {
                self.add_edge(refinement.stated_by().sym(), m_sym);
            }
            match step.step.writes.places() {
                Some(places) => {
                    for place in places {
                        if let Some(root_sym) = place_root_sym(place) {
                            self.add_edge(m_sym, root_sym);
                        }
                    }
                }
                None => {
                    self.writes_everything.insert(m_sym);
                }
            }
        }
    }

    fn index_flows(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        let names = model.signed().names();
        let symbols = names.symbols();
        let flows = model.flows();
        let mut folder_machines: BTreeMap<Sym, Vec<Sym>> = BTreeMap::new();
        for sym in symbols.design_ids() {
            if MachineId::of(sym).is_some() {
                folder_machines
                    .entry(symbols.module_of(sym))
                    .or_default()
                    .push(sym);
            }
        }
        for op in model.declared::<kind::Op>() {
            let op_sym = op.sym();
            for taker in op.takers() {
                self.add_edge(taker.machine().declared().sym(), op_sym);
            }
        }
        for (_, line) in model.model().elaborated.flow_lines().iter() {
            self.link_component_machines(flows, line.from);
            self.link_component_machines(flows, line.to);
            if let Some(targets) = flow_targets_by_node.get(&line.at) {
                let mut sources = vec![Sym::from(line.from), Sym::from(line.to)];
                for item_group in &line.items {
                    if let Some(named) = names.symbol_at(item_group.at) {
                        sources.push(named);
                    }
                    for &item in item_group.items() {
                        sources.push(flow_item_sym(item));
                    }
                }
                for source in sources {
                    for &target in targets {
                        self.add_edge(source, target);
                    }
                }
            }
        }
        for (_, sent) in flows.sent() {
            let mut senders = Vec::new();
            let made_in_owner = model
                .bodies()
                .owner_of_key(sent.made_in)
                .map(|owner| body_owner(sent.made_in, owner, symbols));
            if let Some(owner) = made_in_owner {
                senders.push(owner);
            }
            for &home in &sent.from {
                if let Home::Component(comp_id) = home
                    && let Some(owner) = made_in_owner
                {
                    self.add_edge(Sym::from(comp_id), owner);
                }
                collect_home_machines(flows, &folder_machines, home, &mut senders);
            }
            for landing in &sent.landings {
                let item_sym = flow_item_sym(landing.item);
                if let Home::Component(to_comp) = landing.to {
                    let to_sym = Sym::from(to_comp);
                    self.add_edge(to_sym, item_sym);
                    for &sender in &senders {
                        self.add_edge(to_sym, sender);
                    }
                }
                for &sender in &senders {
                    self.add_edge(sender, item_sym);
                }
                for &(taker_machine, _) in &landing.takers {
                    let taker_sym = Sym::from(taker_machine);
                    self.add_edge(taker_sym, item_sym);
                    for &sender in &senders {
                        self.add_edge(taker_sym, sender);
                    }
                }
            }
        }
    }

    fn link_component_machines(&mut self, flows: &DataFlow, component: ComponentId) {
        let comp_sym = Sym::from(component);
        let Some(comp) = flows.component(component) else {
            return;
        };
        for &machine in &comp.machines {
            self.add_edge(comp_sym, Sym::from(machine));
        }
    }

    fn index_provisions_and_laws(&mut self, model: &Modelled) {
        let symbols = model.signed().names().symbols();
        let types = model.signed().types();
        let sigs = model.signed().sigs();
        for provision in model.declared_by_design::<kind::Provision>() {
            let p_sym = provision.sym();
            if let Ok(sig) = sigs.of(provision.id()) {
                for iface_sym in types.ty(sig.interface).head_syms() {
                    self.add_edge(iface_sym, p_sym);
                    self.add_asked(p_sym, iface_sym);
                }
                for provider_sym in types.ty(sig.provider).head_syms() {
                    self.add_bi_edge(p_sym, provider_sym);
                }
            }
        }
        for rule in model.declared_by_design::<kind::Rule>() {
            if rule.given_law().is_some() {
                let r_sym = rule.sym();
                for open in rule.says_of() {
                    self.add_edge(r_sym, open);
                }
            }
        }
        for &law_fn in model.law_marked_fns() {
            if symbols.is_design(law_fn) {
                self.design_laws.insert(Sym::from(law_fn));
            }
        }
        // What a definition reads decides which types may show what reads its op.
        for answer in model.declared_by_design::<kind::Answer>() {
            for beside in model.circles().beside(answer.sym()) {
                self.add_asked(answer.sym(), *beside);
            }
        }
        // What names a rule decides which laws that rule may rest on.
        for of in model.declared_by_design::<Any>() {
            for rule in of.named_reasons() {
                self.add_asked(of.sym(), rule.sym());
            }
        }
    }

    fn index_callee_rules(&mut self, model: &Modelled) {
        let symbols = model.signed().names().symbols();
        for (&read_by, promises) in model.promises() {
            let target = Sym::from(read_by);
            for promise in promises {
                self.record_callee_rule(target, promise.rule);
                // Every call of `read_by` assumes its contract rules (including
                // top-level `rule r must when Op then ...` rules).
                self.add_edge(Sym::from(promise.rule), target);
            }
        }
        for rule in model.declared::<kind::Rule>() {
            if let Some(owner) = rule.sym().above(symbols) {
                self.record_callee_rule(owner, rule.id());
            }
        }
        // Direct calls to a concrete provider `Answer` still check its `Op`'s contract rules.
        let sigs = model.signed().sigs();
        for sym in symbols.every_id() {
            if let Some(answer) = AnswerId::of(sym)
                && let Ok(sig) = sigs.of(answer)
                && let Some(op_rules) = self.callee_rules.get(&Sym::from(sig.op)).cloned()
            {
                (self.answers_ruled.entry(Sym::from(sig.op)).or_default()).insert(sym);
                for rule in op_rules {
                    self.record_callee_rule(sym, rule);
                }
            }
        }
    }
}

/// Each declaration that `terms` reads with no name of it written: the enum
/// of a value a model function reads by variant, and each value that a
/// `declared` gives it. None where it reads the design whole.
fn unnamed_reads(terms: &Terms, model: &Modelled) -> Option<BTreeSet<Sym>> {
    let (signed, vocab) = (model.signed(), model.vocab());
    if reads_nodes(terms, signed) {
        return None;
    }
    let mut read = BTreeSet::new();
    for call in calls_reading_design(terms, vocab) {
        if let Some(ty) = declared_type(call, vocab) {
            read.extend(signed.declared_of(ty));
        } else {
            read.insert(Sym::from(enum_named(call, signed, vocab)?));
        }
    }
    Some(read)
}

/// Every declaration that reads the design whole, by itself or through what it
/// reads, or under an attribute that does.
#[must_use]
pub(super) fn reflecting_syms(graph: &ImpactGraph) -> BTreeSet<Sym> {
    let mut reflecting = graph.reads_design.clone();
    let mut queue: VecDeque<Sym> = reflecting.iter().copied().collect();
    let mut expanded = BTreeSet::new();
    let mut ignored = Vec::new();
    while let Some(sym) = queue.pop_front() {
        if let Some(readers) = graph.edges.get(&sym) {
            for &reader in readers {
                if reflecting.insert(reader) {
                    queue.push_back(reader);
                }
            }
        }
        if graph.reaches_holders.contains(&sym) {
            graph.enqueue_descendants(
                sym,
                &mut reflecting,
                &mut expanded,
                &mut ignored,
                &mut queue,
            );
        }
    }
    reflecting
}

/// Maps each record `own` to every var whose type reaches a record that holds
/// `own` (at any field depth).
fn build_vars_holding_record(model: &Modelled) -> BTreeMap<RecordId, Vec<Sym>> {
    let signed = model.signed();
    let symbols = signed.names().symbols();
    let sigs = signed.sigs();
    let types = signed.types();
    let mut held_cache: BTreeMap<RecordId, BTreeSet<RecordId>> = BTreeMap::new();
    let mut vars_by_record: BTreeMap<RecordId, Vec<Sym>> = BTreeMap::new();
    for sym in symbols.every_id() {
        let Some(var) = VarId::of(sym) else {
            continue;
        };
        let Ok(&ty) = sigs.of(var) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        for element in types.records_reached(ty) {
            let held = held_cache
                .entry(element)
                .or_insert_with(|| super::handles::held_records(model, element));
            for &rec in held.iter() {
                if seen.insert(rec) {
                    vars_by_record.entry(rec).or_default().push(sym);
                }
            }
        }
    }
    vars_by_record
}

struct OutlineIndexer<'a> {
    model: &'a Modelled,
    transition_parents: &'a BTreeMap<NodeRef, Sym>,
    spans_by_file: &'a mut SpanBuckets<Sym>,
    flow_node_extents: &'a mut BTreeMap<NodeId<Id<FlowDecl>>, Span>,
}

impl OutlineIndexer<'_> {
    fn walk(
        &mut self,
        file_id: FileId,
        file: &fair_syntax::File,
        spot: fair_syntax::Spot,
        line: fair_syntax::OwnLine,
    ) -> Option<Span> {
        let head = line.origin().span()?;
        let outline = file.outline(spot);
        let mut end = outline
            .own()
            .iter()
            .filter_map(|own| own.origin().span().map(Span::end))
            .fold(head.end(), u32::max);
        for &(child_spot, child_line) in outline.under() {
            if let Some(child_extent) = self.walk(file_id, file, child_spot, child_line) {
                end = end.max(child_extent.end());
            }
        }
        let extent = Span::between(head.file(), head.start(), end);
        if let Some(node) = (NodeId {
            file: file_id,
            slot: spot,
        })
        .node()
        {
            if let Some(flow_id) = node.slot.of::<FlowDecl>() {
                self.flow_node_extents.insert(
                    NodeId {
                        file: file_id,
                        slot: flow_id,
                    },
                    extent,
                );
            } else if let Some(sym) = self
                .model
                .declarations()
                .declared_at(node)
                .or_else(|| self.transition_parents.get(&node).copied())
            {
                self.spans_by_file.push(extent, sym);
            }
        } else if spot.kind() == fair_syntax::PartKind::Via
            && let Some(module) = self.model.signed().names().module_of_file(file_id)
        {
            self.spans_by_file.push(extent, Sym::from(module));
        }
        Some(extent)
    }
}

fn build_flow_targets_index(model: &Modelled) -> BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>> {
    let flows = model.flows();
    let mut by_node = BTreeMap::new();
    for (_, line) in model.model().elaborated.flow_lines().iter() {
        let mut targets = Vec::new();
        targets.push(Sym::from(line.from));
        targets.push(Sym::from(line.to));
        if let Some(comp) = flows.component(line.from) {
            targets.extend(comp.machines.iter().copied().map(Sym::from));
        }
        if let Some(comp) = flows.component(line.to) {
            targets.extend(comp.machines.iter().copied().map(Sym::from));
        }
        for item_group in &line.items {
            for &item in item_group.items() {
                targets.push(flow_item_sym(item));
            }
        }
        by_node.insert(line.at, targets);
    }
    by_node
}

fn holder_sym(holder: Holder, symbols: &Symbols) -> Option<Sym> {
    match holder {
        Holder::Decl(sym) => Some(sym),
        Holder::Line(line) => Holder::Line(line).parent(symbols),
    }
}

fn holder_targets(
    holder: Holder,
    flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    symbols: &Symbols,
) -> Vec<Sym> {
    match holder {
        Holder::Decl(sym) => vec![sym],
        Holder::Line(line @ (LineAt::Transition(_) | LineAt::Case(..))) => {
            Holder::Line(line).parent(symbols).into_iter().collect()
        }
        Holder::Line(LineAt::Flow(at)) => {
            flow_targets_by_node.get(&at).cloned().unwrap_or_else(|| {
                Holder::Line(LineAt::Flow(at))
                    .parent(symbols)
                    .map_or_default(|parent| vec![symbols.module_of(parent)])
            })
        }
    }
}

fn body_owner(key: BodyKey, fallback: Sym, symbols: &Symbols) -> Sym {
    match key {
        BodyKey::Attribute(site) => holder_sym(site.on, symbols).unwrap_or(fallback),
        BodyKey::Fn(_)
        | BodyKey::Method(_)
        | BodyKey::Definition(_)
        | BodyKey::Refinement(_)
        | BodyKey::Value(_)
        | BodyKey::Rule(_)
        | BodyKey::Effect(_)
        | BodyKey::MethodFrame(_)
        | BodyKey::Frame(_)
        | BodyKey::Transition(_) => fallback,
    }
}

fn place_root_sym(place: &Place) -> Option<Sym> {
    let root = place.root();
    root.held()
        .map(Sym::from)
        .or_else(|| root.store().map(Sym::from))
}

fn flow_item_sym(item: FlowItem) -> Sym {
    match item {
        FlowItem::Op(op) => Sym::from(op),
        FlowItem::Event(ev) => Sym::from(ev),
        FlowItem::Data(rec) => Sym::from(rec),
    }
}

/// Incremental semantic impact closure over an [`ImpactGraph`].
#[derive(Debug)]
pub struct ImpactClosure<'g> {
    graph: &'g ImpactGraph,
    affected: BTreeSet<Sym>,
    expanded: BTreeSet<Sym>,
    force_expand: BTreeSet<Sym>,
}

impl ImpactClosure<'_> {
    /// Expands this closure with `new_seeds` and `new_force_expand`, returning
    /// `None` when a globally coupled declaration is reached, or the newly
    /// discovered symbols otherwise.
    pub fn expand(
        &mut self,
        new_seeds: impl IntoIterator<Item = Sym>,
        new_force_expand: impl IntoIterator<Item = Sym>,
    ) -> Option<Vec<Sym>> {
        let mut queue = VecDeque::new();
        let mut added = Vec::new();
        for sym in new_seeds {
            if self.affected.insert(sym) {
                added.push(sym);
                queue.push_back(sym);
            }
        }
        for holder in new_force_expand {
            if self.force_expand.insert(holder) && self.affected.contains(&holder) {
                self.graph.enqueue_descendants(
                    holder,
                    &mut self.affected,
                    &mut self.expanded,
                    &mut added,
                    &mut queue,
                );
            }
        }
        while let Some(sym) = queue.pop_front() {
            if self.graph.design_laws.contains(&sym) || self.graph.writes_everything.contains(&sym)
            {
                return None;
            }
            if let Some(next) = self.graph.edges.get(&sym) {
                for &target in next {
                    if self.affected.insert(target) {
                        added.push(target);
                        queue.push_back(target);
                    }
                }
            }
            if self.graph.reaches_holders.contains(&sym) || self.force_expand.contains(&sym) {
                self.graph.enqueue_descendants(
                    sym,
                    &mut self.affected,
                    &mut self.expanded,
                    &mut added,
                    &mut queue,
                );
            }
        }
        Some(added)
    }

    /// Whether `sym` has been reached by this closure.
    #[must_use]
    pub fn contains(&self, sym: Sym) -> bool {
        self.affected.contains(&sym)
    }

    /// Whether `holder` has already been marked for forced descendant expansion.
    #[must_use]
    pub fn is_force_expanded(&self, holder: Sym) -> bool {
        self.force_expand.contains(&holder)
    }

    /// Consumes the closure and returns the set of affected symbols.
    #[must_use]
    pub fn into_affected(self) -> BTreeSet<Sym> {
        self.affected
    }
}

/// Every `Routine` whose typing or body can observe reached machine instance or
/// component scopes (`ReachedScopes`), closed backwards along routine calls.
fn compute_scope_sensitive_routines(
    model: &Modelled,
    written_refs: &[(Sym, Sym)],
) -> BTreeSet<Sym> {
    let names = model.signed().names();
    let symbols = names.symbols();
    let mut sensitive: BTreeSet<Sym> = symbols
        .every_id()
        .filter(|&sym| EffectId::of(sym).is_some())
        .collect();
    let mut routine_callers: BTreeMap<Sym, Vec<Sym>> = BTreeMap::new();
    for &(enclosing, target) in written_refs {
        if Routine::of(enclosing).is_some() && Routine::of(target).is_some() {
            routine_callers.entry(target).or_default().push(enclosing);
        }
    }
    for (key, body) in model.bodies().every::<BodyKey>() {
        let terms = body.built();
        let Some(routine) = owning_routine(key, terms.owner(), symbols) else {
            continue;
        };
        for (callee, _) in terms.calls_written() {
            let target = callee.symbol();
            if Routine::of(target).is_some() {
                routine_callers.entry(target).or_default().push(routine);
            }
        }
        if !sensitive.contains(&routine) && routine_body_observes_scope(routine, terms, names) {
            sensitive.insert(routine);
        }
    }
    let mut queue: VecDeque<Sym> = sensitive.iter().copied().collect();
    while let Some(callee) = queue.pop_front() {
        let Some(callers) = routine_callers.get(&callee) else {
            continue;
        };
        for &caller in callers {
            if sensitive.insert(caller) {
                queue.push_back(caller);
            }
        }
    }
    sensitive
}

fn owning_routine(key: BodyKey, fallback: Sym, symbols: &Symbols) -> Option<Sym> {
    match key {
        BodyKey::Attribute(site) => {
            holder_sym(site.on, symbols).filter(|&sym| Routine::of(sym).is_some())
        }
        BodyKey::Rule(_) => fallback
            .above(symbols)
            .filter(|&parent| Routine::of(parent).is_some()),
        _ => Routine::of(fallback).map(|_| fallback),
    }
}

fn routine_body_observes_scope(routine: Sym, terms: &Terms, names: &DeclaredFiles) -> bool {
    if terms.error().is_some()
        || terms.locals().any(fair_terms::LocalRef::binds_instance)
        || terms.roots().any(TermRef::reads_state)
    {
        return true;
    }
    let symbols = names.symbols();
    let own_comp = symbols.component_of(routine);
    terms
        .all_term_nodes()
        .filter_map(|(node, _)| names.symbol_at(node))
        .chain(terms.const_refs().map(Sym::from))
        .any(|sym| {
            symbols
                .component_of(sym)
                .is_some_and(|c| Some(c) != own_comp)
        })
}

fn collect_home_machines(
    flows: &DataFlow,
    folder_machines: &BTreeMap<Sym, Vec<Sym>>,
    home: Home,
    out: &mut Vec<Sym>,
) {
    match home {
        Home::Component(comp_id) => {
            out.push(Sym::from(comp_id));
            if let Some(comp) = flows.component(comp_id) {
                out.extend(comp.machines.iter().copied().map(Sym::from));
            }
        }
        Home::Folder(folder) => {
            if let Some(machines) = folder_machines.get(&folder) {
                out.extend(machines.iter().copied());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fair_lang_base::{FileId, Span};

    use super::{SpanBuckets, SpanSet};

    #[test]
    fn span_set_coalesces_adjacent_nested_and_empty_spans() {
        let file = FileId::of_design(0);
        let spans = BTreeSet::from([
            Span::between(file, 10, 20),
            Span::between(file, 12, 15),
            Span::between(file, 20, 30),
            Span::point(file, 40),
            Span::between(file, 50, 60),
            Span::point(file, 60),
        ]);
        let set = SpanSet::from_spans(&spans);
        assert!(!set.contains_start(Span::between(file, 9, 10)));
        assert!(set.contains_start(Span::between(file, 10, 11)));
        assert!(set.contains_start(Span::between(file, 20, 21)));
        assert!(set.contains_start(Span::point(file, 30)));
        assert!(!set.contains_start(Span::between(file, 30, 31)));
        assert!(set.contains_start(Span::point(file, 40)));
        assert!(!set.contains_start(Span::between(file, 40, 41)));
        assert!(set.contains_start(Span::point(file, 60)));
        assert!(!set.contains_start(Span::between(file, 60, 61)));
    }

    #[test]
    fn span_buckets_innermost_handles_wide_container_and_overlapping_spans() {
        let file = FileId::of_design(0);
        let mut buckets = SpanBuckets::default();
        let sibling_count = 2_000u32;
        let container_end = (sibling_count + 1) * 10;
        buckets.push(Span::between(file, 0, container_end), "outer");
        for idx in 0..sibling_count {
            let start = idx * 10 + 1;
            buckets.push(Span::between(file, start, start + 8), "sibling");
        }
        buckets.push(
            Span::between(file, container_end + 10, container_end + 40),
            "narrow",
        );
        buckets.push(
            Span::between(file, container_end + 20, container_end + 60),
            "wide",
        );
        buckets.finish();

        let last_start = (sibling_count - 1) * 10 + 1;
        assert_eq!(
            buckets.innermost(Span::between(file, last_start + 1, last_start + 5)),
            Some(&"sibling")
        );
        assert_eq!(
            buckets.innermost(Span::between(file, last_start + 9, last_start + 10)),
            Some(&"outer")
        );
        assert_eq!(
            buckets.innermost(Span::between(file, container_end + 25, container_end + 30)),
            Some(&"narrow")
        );
    }
}
