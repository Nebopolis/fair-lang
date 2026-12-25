//! Semantic impact closure over a [`Modelled`] design.
//!
//! Answers which declarations can be affected by an edit to a seed set of
//! symbols, which symbols directly or transitively reflect on the design, and
//! which callee rules a step or writing definition can reach.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use fair_lang_base::{FileId, Id, Span};
use fair_names::language::{OwnEnum as _, ProcessEvent};
use fair_names::layer::DeclaredFiles;
use fair_names::layout::LaidOut as _;
use fair_names::symbols::{
    AliasId, AnswerId, ComponentId, ConstId, EffectId, EnumId, FieldId, FieldOwner, FnId,
    Group as _, Holder, InterfaceId, LineAt, MachineId, MethodId, ModuleId, OpId, ParamId,
    RecordId, Routine, RuleId, SectionId, SubsetId, Sym, Symbols, ValueId, VarId, VariantId,
};
use fair_syntax::{FlowDecl, NodeId, NodeRef};
use fair_terms::{CallRef, Callee, Form, LocalRef, Operation, TermRef, Terms};
use fair_types::StateSet;
use fair_types::fit::Coercion;
use fair_types::kind::TyId;

use super::HasMachines as _;
use super::applied::{AttrType, HasAttrs as _};
use super::flow::{DataFlow, HasFlows as _};
use super::handles::MachineRef;
use super::machine::{Across, Event, Home};
use super::place::Place;
use super::{Modelled, declared::kind};
use crate::elaborated::{HasTerms as _, calls_reading_design, reads_nodes};
use crate::flow::FlowItem;
use crate::form::{AttrSite, BodyKey, StepLine, StepOn};
use crate::std_items::GivenFn;
use crate::std_items::role::ModelFn;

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
        todo!()
    }
}

impl<T> FileSpans<T> {
    fn finish(&mut self) {
        todo!()
    }

    fn innermost(&self, start: u32, end: u32) -> Option<&T> {
        todo!()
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
        todo!()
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
        todo!()
    }
}

impl<T> SpanBuckets<T> {
    fn push(&mut self, span: Span, item: T) {
        todo!()
    }

    fn finish(&mut self) {
        todo!()
    }

    fn innermost(&self, span: Span) -> Option<&T> {
        todo!()
    }

    fn in_span(&self, outer: Span) -> impl Iterator<Item = &T> {
        todo!()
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
        todo!()
    }

    /// Whether any indexed span covers `inner.start()`.
    #[must_use]
    pub fn contains_start(&self, inner: Span) -> bool {
        todo!()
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
    /// The rules each machine takes as holding because no step changes what they read.
    at_rest: BTreeMap<Sym, Box<[Sym]>>,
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
        todo!()
    }

    /// Innermost declaration or transition owner covering `span`.
    #[must_use]
    pub fn sym_around(&self, span: Span) -> Option<Sym> {
        todo!()
    }

    /// Every declaration or transition owner whose indexed span lies inside `span`.
    #[must_use]
    pub fn syms_in_span(&self, span: Span) -> Vec<Sym> {
        todo!()
    }

    /// Every declaration, attribute holder, or flow target seeded by editing `span`.
    #[must_use]
    pub fn seeds_in_span(&self, span: Span) -> Vec<Sym> {
        todo!()
    }

    /// Symbols seeded by every flow line covering or lying inside `span`.
    fn flow_line_seeds_in(&self, span: Span) -> Vec<Sym> {
        todo!()
    }

    /// Semantic targets of the innermost flow line covering `span`, if any.
    #[must_use]
    pub fn flow_line_targets_around(&self, span: Span) -> &[Sym] {
        todo!()
    }

    /// Whether any symbol in `syms` is a design `via law` function.
    #[must_use]
    pub fn contains_design_law(&self, syms: &BTreeSet<Sym>) -> bool {
        todo!()
    }

    /// Holder targets of every `via` attribute whose record path lies inside `span`.
    fn attr_holders_in(&self, span: Span) -> Vec<Sym> {
        todo!()
    }

    /// Whether `sym` carries a reaching `via` attribute in this model.
    #[must_use]
    pub fn has_reaching_attr(&self, sym: Sym) -> bool {
        todo!()
    }

    /// Whether `sym` is a design writing op definition (`AnswerId`) that asks `CanTake`.
    #[must_use]
    pub fn is_can_take_answer(&self, sym: Sym) -> bool {
        todo!()
    }

    /// Whether `rule` is attached to any callable or op as a callee rule.
    #[must_use]
    pub fn has_callee_rule(&self, rule: RuleId) -> bool {
        todo!()
    }

    /// Every `CanTake` root (writing `AnswerId`s, and `MachineId`s when
    /// `include_machines` is set) that can transitively reach `rule`.
    #[must_use]
    pub fn can_take_callers_of_rule(&self, rule: RuleId, include_machines: bool) -> Vec<Sym> {
        todo!()
    }

    /// Starts an incremental semantic impact closure over this graph.
    #[must_use]
    pub const fn closure(&self) -> ImpactClosure<'_> {
        todo!()
    }

    /// Every callee rule transitively reachable from `root` through calls,
    /// `via step_of` effects, `Op -> Answer` dispatch, `StepBy::Served` rules,
    /// and calls written inside callee rules.
    #[must_use]
    pub fn reachable_call_rules(&self, root: Sym) -> BTreeSet<RuleId> {
        todo!()
    }

    fn enqueue_descendants(
        &self,
        holder: Sym,
        affected: &mut BTreeSet<Sym>,
        expanded: &mut BTreeSet<Sym>,
        added: &mut Vec<Sym>,
        queue: &mut VecDeque<Sym>,
    ) {
        todo!()
    }

    fn add_edge(&mut self, from: Sym, to: Sym) {
        todo!()
    }

    fn add_bi_edge(&mut self, a: Sym, b: Sym) {
        todo!()
    }

    fn add_asked(&mut self, from: Sym, to: Sym) {
        todo!()
    }

    /// Each declaration whose own goals are asked again when those of `affected`
    /// are, though it says what it said.
    pub fn asked_beside(&self, affected: impl Iterator<Item = Sym>) -> BTreeSet<Sym> {
        todo!()
    }

    /// Each machine with the rules it takes as holding because no step changes
    /// what they read, which a change of any other machine can change.
    pub fn at_rest(&self) -> impl Iterator<Item = (Sym, &[Sym])> {
        todo!()
    }

    /// The rules `machine` takes as holding because no step changes what they read.
    #[must_use]
    pub fn at_rest_of(&self, machine: Sym) -> &[Sym] {
        todo!()
    }

    fn add_call_edge(&mut self, from: Sym, to: Sym) {
        todo!()
    }

    fn record_callee_rule(&mut self, owner: Sym, rule: RuleId) {
        todo!()
    }

    fn index_spans_and_hierarchy(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        todo!()
    }

    fn index_layouts(&mut self, model: &Modelled) {
        todo!()
    }

    fn index_names_and_bodies(&mut self, model: &Modelled) {
        todo!()
    }

    /// Links each body to what it reads with no name of it written, and marks
    /// each that reads the design whole.
    fn index_unnamed_reads(&mut self, model: &Modelled) {
        todo!()
    }

    /// What the attribute at `site` changes: its holder, the machine of its
    /// transition, or the ends of its flow line, its folder where they do not
    /// read.
    fn attribute_targets(&self, site: AttrSite, model: &Modelled) -> Vec<Sym> {
        todo!()
    }

    fn link_state_set(&mut self, set: &StateSet, machine: Sym) {
        todo!()
    }

    fn index_signatures(&mut self, model: &Modelled) {
        todo!()
    }

    fn index_attributes(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        todo!()
    }

    fn index_machines(&mut self, model: &Modelled) {
        todo!()
    }

    /// Links standalone rules that synthesize `StepBy::Served` or `Crash`/`Restart`
    /// steps back to the machines and ops they affect, records every candidate
    /// `(Home, OpId)` in `home_served_ops`, and returns untargeted op rules per op.
    fn index_synthesized_machine_rules(
        &mut self,
        model: &Modelled,
        home_served_ops: &mut BTreeMap<Home, BTreeSet<OpId>>,
    ) -> BTreeMap<OpId, Vec<RuleId>> {
        todo!()
    }

    fn index_one_machine(
        &mut self,
        model: &Modelled,
        machine: MachineRef<'_>,
        served_op_rules: &BTreeMap<OpId, Vec<RuleId>>,
        vars_holding_record: &BTreeMap<RecordId, Vec<Sym>>,
    ) {
        todo!()
    }

    fn index_flows(
        &mut self,
        model: &Modelled,
        flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    ) {
        todo!()
    }

    fn link_component_machines(&mut self, flows: &DataFlow, component: ComponentId) {
        todo!()
    }

    fn index_provisions_and_laws(&mut self, model: &Modelled) {
        todo!()
    }

    fn index_callee_rules(&mut self, model: &Modelled) {
        todo!()
    }
}

/// Each value the design or std declares of each std record, by that record:
/// what listing its values reads.
fn declared_values(model: &Modelled) -> BTreeMap<RecordId, Vec<Sym>> {
    todo!()
}

/// Each declaration the body `key` reads with no name of it written: the enum
/// of a value whose case it names by `name_of`, and each of the values
/// `declared` of a std record it lists. None where it reads the design whole.
fn unnamed_reads(
    key: BodyKey,
    terms: &Terms,
    model: &Modelled,
    declared: &BTreeMap<RecordId, Vec<Sym>>,
) -> Option<BTreeSet<Sym>> {
    todo!()
}

/// The enum whose variants alone `call` can name: a `name_of` of a value of
/// one enum. None for every other call, and for a `name_of` of a node.
fn enum_named(call: CallRef<'_>, model: &Modelled) -> Option<Sym> {
    todo!()
}

/// Every declaration that reads the design whole, by itself or through what it
/// reads, or under an attribute that does.
#[must_use]
pub(super) fn reflecting_syms(graph: &ImpactGraph) -> BTreeSet<Sym> {
    todo!()
}

/// Maps each record `own` to every var whose type reaches a record that holds
/// `own` (at any field depth), matching `StepRef::changes_var` / `instance_holds`.
fn build_vars_holding_record(model: &Modelled) -> BTreeMap<RecordId, Vec<Sym>> {
    todo!()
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
        todo!()
    }
}

fn build_flow_targets_index(model: &Modelled) -> BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>> {
    todo!()
}

fn holder_sym(holder: Holder, symbols: &Symbols) -> Option<Sym> {
    todo!()
}

fn holder_targets(
    holder: Holder,
    flow_targets_by_node: &BTreeMap<NodeId<Id<FlowDecl>>, Vec<Sym>>,
    symbols: &Symbols,
) -> Vec<Sym> {
    todo!()
}

fn body_owner(key: BodyKey, fallback: Sym, symbols: &Symbols) -> Sym {
    todo!()
}

fn place_root_sym(place: &Place) -> Option<Sym> {
    todo!()
}

fn flow_item_sym(item: FlowItem) -> Sym {
    todo!()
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
        todo!()
    }

    /// Whether `sym` has been reached by this closure.
    #[must_use]
    pub fn contains(&self, sym: Sym) -> bool {
        todo!()
    }

    /// Whether `holder` has already been marked for forced descendant expansion.
    #[must_use]
    pub fn is_force_expanded(&self, holder: Sym) -> bool {
        todo!()
    }

    /// Consumes the closure and returns the set of affected symbols.
    #[must_use]
    pub fn into_affected(self) -> BTreeSet<Sym> {
        todo!()
    }
}

/// Every `Routine` whose typing or body can observe reached machine instance or
/// component scopes (`ReachedScopes`), closed backwards along routine calls.
fn compute_scope_sensitive_routines(
    model: &Modelled,
    written_refs: &[(Sym, Sym)],
) -> BTreeSet<Sym> {
    todo!()
}

fn owning_routine(key: BodyKey, fallback: Sym, symbols: &Symbols) -> Option<Sym> {
    todo!()
}

fn routine_body_observes_scope(routine: Sym, terms: &Terms, names: &DeclaredFiles) -> bool {
    todo!()
}

fn collect_home_machines(
    flows: &DataFlow,
    folder_machines: &BTreeMap<Sym, Vec<Sym>>,
    home: Home,
    out: &mut Vec<Sym>,
) {
    todo!()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fair_lang_base::{FileId, Span};

    use super::{SpanBuckets, SpanSet};

    #[test]
    fn span_set_coalesces_adjacent_nested_and_empty_spans() {
        todo!()
    }

    #[test]
    fn span_buckets_innermost_handles_wide_container_and_overlapping_spans() {
        todo!()
    }
}
