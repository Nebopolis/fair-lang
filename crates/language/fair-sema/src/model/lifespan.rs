//! Lifespans and their end steps: what lives in a lifespan, what outlives it,
//! the clean end and mid-step cut steps each lifespan takes, and which rules
//! and refinements are asked across each end.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, MapParts, Reported};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ComponentId, Group as _, Holder, MachineId, ModuleId, OfHolder as _, RecordId, RuleId, Sym,
    ValueId, VarId, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{Atom, CallRef, Constructed, FieldSource, Form, Operation};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::Value;

use super::Modelled;
use super::applied::{Applied, HasAttrs as _};
use super::declared::{Any, Declared, kind};
use super::effects::Site;
use super::every::{
    AskedRefinement, AskedRule, Everywhere, Keeps, NotHere, StepAsk, Unmachined, asks_written,
    before_rules, every_rule, keep_every,
};
use super::flow;
use super::handles::{MachineRef, StepRef, WrittenRefinement, field_ty};
use super::lone::Lone;
use super::machine::{
    Event, Frame, Home, NamedStep, StepId, Within, clock, kept_reads, said_by, stood,
};
use super::place::{Place, PlaceAt, Reach, Root};
use crate::elaborated::{HasTerms, lifespan_attr_events};
use crate::form::{AttrSite, Valued};
use crate::route::held_when;
use crate::std_items::Keeping;

/// One attribute type carrying `via lifespan { ends, cuts }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct LifespanKind {
    pub(crate) attr: RecordId,
    pub(crate) ends: VariantId,
    pub(crate) cuts: Option<VariantId>,
}

impl LifespanKind {
    fn matches(self, variant: VariantId, is_cut: bool) -> bool {
        variant == self.ends || (is_cut && self.cuts == Some(variant))
    }
}

/// The node that states a lifespan attribute: a component or a folder.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub enum LifespanRoot {
    /// A component carrying a lifespan attribute.
    Component(ComponentId),
    /// A folder carrying a lifespan attribute.
    Folder(ModuleId),
}

impl LifespanRoot {
    /// The symbol of the root node.
    #[must_use]
    pub fn sym(self) -> Sym {
        match self {
            LifespanRoot::Component(id) => id.symbol(),
            LifespanRoot::Folder(id) => id.symbol(),
        }
    }
}

/// A lifespan end step as a finding names it, each node held as `P`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, MapParts)]
pub struct NamedEnd<P> {
    pub(crate) lifespan: P,
    pub(crate) by: NamedEndBy<P>,
}

/// What makes a lifespan end step, as a finding names it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, MapParts)]
pub(crate) enum NamedEndBy<P> {
    Clean,
    CutMachine { of: NamedStep<P>, call: u32 },
    CutLone { of: P, call: u32 },
}

impl<P: fair_base::Word> fair_base::Word for NamedEndBy<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| match self {
            NamedEndBy::Clean => f.write_str("end"),
            NamedEndBy::CutMachine { of, call } => write!(f, "cut~{}~{}", of.word(), call.word()),
            NamedEndBy::CutLone { of, call } => write!(f, "cut_lone~{}~{}", of.word(), call.word()),
        })
    }
}

impl<P: fair_base::Word> fair_base::Word for NamedEnd<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| write!(f, "{}~{}", self.lifespan.word(), self.by.word()))
    }
}

/// Which existing step a mid-step cut interrupts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CutOf {
    Machine(MachineId, StepId),
    Lone(usize),
}

/// A mid-step cut: the step it interrupts and the 0-indexed call it stops after.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Cut {
    of: CutOf,
    call: u32,
}

/// Handle to the step interrupted by a mid-step cut of a lifespan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CutStep<'m> {
    /// A machine's step.
    Machine(StepRef<'m>),
    /// A step no machine takes.
    Lone(Lone<'m>),
}

/// One end step of a lifespan: clean between steps, or cutting a step after a call.
#[derive(Debug)]
pub(crate) struct LifespanEnd {
    cut: Option<Cut>,
    writes_before: Reach,
    says: Vec<RuleId>,
    allows: Vec<RuleId>,
    stated: Reach,
    keeps: Vec<Keeps>,
    before: Vec<(RuleId, Option<MachineId>)>,
    asks: Vec<(Place, TyId, Ask)>,
}

/// One lifespan declared in the design.
#[derive(Debug)]
pub(crate) struct Lifespan {
    pub(crate) root: LifespanRoot,
    at: NodeRef,
    pub(crate) kind: LifespanKind,
    pub(crate) machines: Box<[MachineId]>,
    pub(crate) holds: Reach,
    pub(crate) starts: Reach,
    pub(crate) ends: Vec<LifespanEnd>,
}

/// A component or folder that lives in no lifespan yet has a step writing what outlives memory.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnlifespannedWrite {
    /// The component or folder node where the finding stands.
    pub at: NodeRef,
    /// The component or folder's symbol.
    pub home: Sym,
    /// Whether `home` is a folder (true) or a component (false).
    pub is_folder: bool,
}

/// A start-outcome rule (`:=` / `:∈`) that targets a place not starting anew in its lifespan.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BadStartTarget {
    /// The rule.
    pub rule: RuleId,
    /// Where the `:=` / `:∈` stands.
    pub at: NodeRef,
    /// The place written.
    pub place: Place,
    /// The lifespan root.
    pub lifespan: Sym,
}

/// All lifespans of a design, their end steps, and structural lifespan findings.
#[derive(Debug)]
pub(crate) struct Lifespans {
    kinds: BTreeMap<RecordId, LifespanKind>,
    events: BTreeSet<VariantId>,
    entries: Vec<Lifespan>,
    by_root: BTreeMap<LifespanRoot, usize>,
    held_rules: BTreeSet<RuleId>,
    start_outcome_rules: BTreeSet<RuleId>,
    unlifespanned: Vec<UnlifespannedWrite>,
    bad_start_targets: Vec<BadStartTarget>,
    unheld_event_rules: Vec<(RuleId, Vec<VariantId>)>,
    unread_logs: Vec<(ValueId, NodeRef)>,
}

/// Handle to one end step of a lifespan.
#[derive(Clone, Copy, Debug)]
pub struct EndStep<'m> {
    model: &'m Modelled,
    lifespan: &'m Lifespan,
    end: &'m LifespanEnd,
}

impl PartialEq for EndStep<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.end, other.end)
    }
}

impl Eq for EndStep<'_> {}

impl<'m> Unmachined<'m> for EndStep<'m> {
    fn model(&self) -> &'m Modelled {
        self.model
    }

    fn at(&self) -> NodeRef {
        EndStep::at(self)
    }
}

/// A rule asked across one end step of a lifespan.
pub type EndRule<'m> = AskedRule<'m, EndStep<'m>>;

/// A refinement or record `where` asked across one end step of a lifespan.
pub type EndRefinement<'m> = AskedRefinement<'m, EndStep<'m>>;

impl<'m> EndStep<'m> {
    /// The model it belongs to.
    #[must_use]
    pub const fn model(&self) -> &'m Modelled {
        self.model
    }

    /// The step this cut interrupts and the number of calls (`call + 1`) after which
    /// it stops; none for a clean end between steps.
    #[must_use]
    pub fn cut(&self) -> Option<(CutStep<'m>, usize)> {
        let cut = self.end.cut?;
        let stops = usize::try_from(cut.call).unwrap_or(usize::MAX) + 1;
        let step = match cut.of {
            CutOf::Machine(machine, step) => CutStep::Machine(self.model.step_of(machine, step)?),
            CutOf::Lone(idx) => CutStep::Lone(self.model.lone_at(idx)?),
        };
        Some((step, stops))
    }

    /// Where the step is reported: the cut step's node, or the lifespan attribute's node.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        match self.cut() {
            None => self.lifespan.at,
            Some((CutStep::Machine(step), _)) => step.at(),
            Some((CutStep::Lone(lone), _)) => lone.at(),
        }
    }

    /// The lifespan root node.
    #[must_use]
    pub fn lifespan_declared(&self) -> Declared<'m, Any> {
        Declared::of(self.model, self.lifespan.root.sym())
    }

    /// The primary event variant for this end step (`cuts` when cut, else `ends`).
    #[must_use]
    pub fn event(&self) -> Event {
        let variant = self
            .end
            .cut
            .and(self.lifespan.kind.cuts)
            .unwrap_or(self.lifespan.kind.ends);
        Event::Variant(variant)
    }

    /// Every modelled machine living in this lifespan.
    pub fn machines(&self) -> impl Iterator<Item = MachineRef<'m>> + use<'m> {
        let model = self.model;
        self.lifespan
            .machines
            .iter()
            .filter_map(move |id| model.machine(*id)?.ok())
    }

    /// Places that start anew when this lifespan ends.
    #[must_use]
    pub const fn starts(&self) -> &'m Reach {
        &self.lifespan.starts
    }

    /// Places stated by start-outcome rules (`:=` / `:∈`) for this end step.
    #[must_use]
    pub const fn stated(&self) -> &'m Reach {
        &self.end.stated
    }

    /// What calls before a cut write (`Reach::NOTHING` for a clean end).
    #[must_use]
    pub const fn writes_before(&self) -> &'m Reach {
        &self.end.writes_before
    }

    /// Start-outcome rules (`must`/`should`) stating what this end sets.
    #[must_use]
    pub fn says(&self) -> &'m [RuleId] {
        &self.end.says
    }

    /// Start-outcome rules graded `may` stating allowed outcomes of this end.
    #[must_use]
    pub fn allows(&self) -> &'m [RuleId] {
        &self.end.allows
    }

    /// Whether this end step has start-outcome rules to check with `CanTake`.
    #[must_use]
    pub fn has_start_rules(&self) -> bool {
        !self.end.says.is_empty() || !self.end.allows.is_empty()
    }

    /// State rules assumed before this end step.
    pub fn before(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        self.end.before.iter().map(|(rule, _)| *rule)
    }

    /// The machine of whose many instances `rule` is given before this step of every one.
    #[must_use]
    pub fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let (_, many) = self.end.before.iter().find(|(one, _)| *one == rule)?;
        self.model.machine((*many)?)?.ok()
    }

    /// The machine of whose many instances `rule` is given before this step of any one.
    #[must_use]
    pub fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let of = self.given_of_every(rule)?;
        let member = self.cut_machine().filter(|m| m.collection().is_some());
        (member != Some(of)).then_some(of)
    }

    /// The machine whose instance is stepping in a cut, if any.
    #[must_use]
    pub fn cut_machine(&self) -> Option<MachineRef<'m>> {
        match self.cut()? {
            (CutStep::Machine(step), _) => Some(step.machine()),
            (CutStep::Lone(lone), _) => lone.member(),
        }
    }

    /// Whether this end step or cut may change any place in `reads`.
    #[must_use]
    pub(super) fn writes_any(&self, reads: &Reach) -> bool {
        self.end.writes_before.meets(reads) || self.starts().meets(reads)
    }

    /// The places read by this end step's cut step and start-outcome rules.
    #[must_use]
    pub(super) fn reads(&self) -> Reach {
        let mut read = match self.cut() {
            Some((CutStep::Machine(step), _)) => {
                let mut r = step.reads().raw().clone();
                r.add(step.machine().state().clone());
                r
            }
            Some((CutStep::Lone(lone), _)) => lone.reads().clone(),
            None => Reach::NOTHING,
        };
        let effects = &self.model.model().effects;
        for &rule in self.says() {
            let Some(viewed) = self.model.bodies().view(rule) else {
                continue;
            };
            let doer = viewed
                .parts()
                .parts
                .machine()
                .map_or_else(Place::doer, |m| Place::instance(self.model, m));
            read.join(kept_reads(self.model, effects, viewed, &doer));
        }
        read
    }

    /// The send and op-call crossings made before a cut of a machine transition case.
    pub(super) fn crossings(&self) -> Vec<super::lines::Crossing<'m>> {
        let Some((CutStep::Machine(step), stops)) = self.cut() else {
            return Vec::new();
        };
        step.crossings_cut(stops)
    }

    /// The failure a cut's underlying step holds, if any.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        match self.cut()? {
            (CutStep::Machine(step), _) => step.failure(),
            (CutStep::Lone(lone), _) => lone.failure(),
        }
    }

    /// Rules asked across this end step.
    pub fn rules(&self) -> impl Iterator<Item = EndRule<'m>> + use<'m> {
        let step = *self;
        step.end
            .keeps
            .iter()
            .map(move |keeps| AskedRule { step, keeps })
    }

    /// Refinements asked across this end step.
    pub fn refinements(&self) -> impl Iterator<Item = EndRefinement<'m>> + use<'m> {
        let step = *self;
        step.end.asks.iter().map(move |(place, ty, ask)| {
            let stated_by = step.model.stated_by(ask);
            let written = WrittenRefinement::new((place.clone(), *ty), ask.clone(), stated_by);
            AskedRefinement { step, written }
        })
    }

    /// This end step as a finding key names it.
    #[must_use]
    pub fn named(&self) -> NamedEnd<NodeRef> {
        let by = match (self.end.cut, self.cut()) {
            (None, _) => NamedEndBy::Clean,
            (Some(cut), Some((CutStep::Machine(step), _))) => NamedEndBy::CutMachine {
                of: step.named(),
                call: cut.call,
            },
            (Some(cut), Some((CutStep::Lone(lone), _))) => NamedEndBy::CutLone {
                of: lone.at(),
                call: cut.call,
            },
            (Some(cut), None) => NamedEndBy::CutLone {
                of: self.lifespan.at,
                call: cut.call,
            },
        };
        NamedEnd {
            lifespan: self.lifespan.at,
            by,
        }
    }

    /// This end step in words, citing the event and lifespan root (and cut step when cut).
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        let Some((cut, stops)) = self.cut() else {
            return CitedText::new()
                .cite(symbols.path(self.lifespan.kind.ends.symbol()))
                .text(" of ")
                .cite(symbols.path(self.lifespan.root.sym()));
        };
        let event = self.lifespan.kind.cuts.unwrap_or(self.lifespan.kind.ends);
        let of = match cut {
            CutStep::Machine(step) => step.said_of_machine(),
            CutStep::Lone(lone) => lone.said(),
        };
        CitedText::new()
            .cite(symbols.path(event.symbol()))
            .text(&format!(" after call {stops} of "))
            .then(&of)
    }
}

impl<'m> EndRule<'m> {
    /// Places this rule reads after the end that the lifespan resets (excluding machine states).
    pub fn reads_of_a_start(&self) -> impl Iterator<Item = PlaceAt<'m>> + use<'m> {
        let model = self.step.model;
        let (starts, stated) = (self.step.starts(), self.step.stated());
        let mut out = Vec::new();
        if let Some(viewed) = model.bodies().view(self.keeps.rule) {
            let parts = &viewed.parts().parts;
            let doer = (parts.machine()).map_or_else(Place::doer, |of| Place::instance(model, of));
            let reads = if self.keeps.is_state {
                kept_reads(model, &model.model().effects, viewed, &doer)
            } else {
                super::machine::primed(viewed, &doer, &said_by(parts))
            };
            let machine_states: Vec<&Place> = self.step.machines().map(|m| m.state()).collect();
            for place in reads.places().into_iter().flatten() {
                if !machine_states.iter().any(|s| s.holds(place))
                    && starts.touches(|one| one.meets(place))
                    && !stated.touches(|one| one.holds(place))
                {
                    out.push(PlaceAt::new(model, place.clone()));
                }
            }
        }
        out.into_iter()
    }
}

impl Modelled {
    /// The lifespans of this design, built once on first ask.
    pub(crate) fn lifespans(&self) -> &Lifespans {
        self.lifespans.get_or_init(|| Lifespans::of(self))
    }

    /// Every end step of every lifespan of this design.
    pub fn lifespan_ends(&self) -> impl Iterator<Item = EndStep<'_>> {
        self.lifespans().entries.iter().flat_map(move |lifespan| {
            lifespan.ends.iter().map(move |end| EndStep {
                model: self,
                lifespan,
                end,
            })
        })
    }

    /// Components and folders that live in no lifespan yet have a step writing what outlives memory.
    #[must_use]
    pub fn unlifespanned_writes(&self) -> &[UnlifespannedWrite] {
        &self.lifespans().unlifespanned
    }

    /// Start-outcome rules (`:=` / `:∈`) that target a place not starting anew in their lifespan.
    #[must_use]
    pub fn bad_start_targets(&self) -> &[BadStartTarget] {
        &self.lifespans().bad_start_targets
    }

    /// `store.log` values whose `kept` field had no known value where lifespans read it.
    pub fn unread_log_keepings(
        &self,
    ) -> impl Iterator<Item = (Declared<'_, Any>, NodeRef, super::value::ModelNoValue<'_>)> {
        self.lifespans().unread_logs.iter().map(move |&(id, at)| {
            (
                Declared::of(self, id.symbol()),
                at,
                super::value::ModelNoValue::new(self, fair_value::NoValue::Undecided(at)),
            )
        })
    }

    /// Whether `variant` is the `ends` or `cuts` event of any `via lifespan` attribute type.
    #[must_use]
    pub fn is_lifespan_event(&self, variant: VariantId) -> bool {
        self.lifespans().events.contains(&variant)
    }

    /// Lifespan end/cut events named in `rule`'s `when` (directly or through a subset), if any.
    #[must_use]
    pub fn lifespan_events_of(&self, rule: RuleId) -> Vec<Declared<'_, kind::Variant>> {
        let Some(viewed) = self.bodies().view(rule) else {
            return Vec::new();
        };
        let events = &self.lifespans().events;
        let mut found: Vec<VariantId> = occasion_variants(self, &viewed.parts().parts)
            .into_iter()
            .filter(|ev| events.contains(ev))
            .collect();
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|ev| Declared::of(self, ev.symbol()))
            .collect()
    }

    /// Design rules whose `when` names lifespan event(s) that no attached lifespan supports.
    pub fn unheld_lifespan_rules(
        &self,
    ) -> impl Iterator<Item = (Declared<'_, kind::Rule>, Vec<Declared<'_, kind::Variant>>)> {
        self.lifespans()
            .unheld_event_rules
            .iter()
            .map(|(rule, evs)| {
                let evs = evs
                    .iter()
                    .map(|ev| Declared::of(self, ev.symbol()))
                    .collect();
                (Declared::of(self, rule.symbol()), evs)
            })
    }

    /// Whether `rule` is a start-outcome rule (`:=` / `:∈`) attached to some lifespan.
    #[must_use]
    pub fn is_start_outcome_rule(&self, rule: RuleId) -> bool {
        self.lifespans().start_outcome_rules.contains(&rule)
    }

    /// All rules held by or stating an outcome for any lifespan end step.
    pub(super) fn kept_by_lifespans(&self) -> impl Iterator<Item = RuleId> + '_ {
        self.lifespans().held_rules.iter().copied()
    }

    /// Whether any lifespan end step changes `place`.
    pub(super) fn resets_in_lifespan(&self, place: &Place) -> bool {
        self.lifespans()
            .entries
            .iter()
            .any(|one| one.starts.touches(|s| s.meets(place)))
    }

    /// Whether `reads` touches any place that lives in no lifespan and is not
    /// kept (excluding `std.core.now`), or reaches every place.
    #[must_use]
    pub fn has_unlifespanned_place(&self, reads: &Reach) -> bool {
        let Some(places) = reads.places() else {
            return true;
        };
        let clock_var = self.vocab().now();
        let kept = Kept {
            layer: self,
            attrs: self.applied(),
        };
        places.iter().any(|place| {
            match place.root().state_place() {
                Some(StatePlace::Var(v)) if v == clock_var => return false,
                Some(StatePlace::Store(value)) => {
                    return match read_log_keeping(self, value) {
                        LogKeeping::NotLog | LogKeeping::Known(Keeping::Disk) => false,
                        LogKeeping::Known(Keeping::Memory)
                        | LogKeeping::Uncomputed(_)
                        | LogKeeping::Failed => !self.resets_in_lifespan(place),
                    };
                }
                _ => {}
            }
            !self.resets_in_lifespan(place) && !kept.is_kept(place)
        })
    }

    /// Locates `(rule, call, local_stops)` for the 0-indexed cut `target_call`
    /// across the calls named in `rules`'s `then` clauses.
    pub fn served_cut_call(
        &self,
        rules: impl IntoIterator<Item = RuleId>,
        doer: &Place,
        target_call: usize,
    ) -> Option<(RuleId, CallRef<'_>, usize)> {
        let mut found = None;
        visit_served_cuts(self, rules, doer, |call_idx, rule, call, ended, _| {
            if usize::try_from(call_idx).ok() == Some(target_call) {
                found = Some((rule, call, usize::try_from(ended).unwrap_or(usize::MAX)));
            }
        });
        found
    }
}

/// A rule whose `when` names one or more lifespan events (`ends` or `cuts`).
struct EventRule {
    rule: RuleId,
    stands_in: Option<usize>,
    machine: Option<MachineId>,
    is_may: bool,
    stated_places: Vec<(NodeRef, Place)>,
    named_events: Vec<VariantId>,
    reads: Reach,
}

impl Lifespans {
    fn of(model: &Modelled) -> Lifespans {
        let kinds = read_lifespan_kinds(model);
        let events: BTreeSet<VariantId> = kinds
            .values()
            .flat_map(|k| std::iter::once(k.ends).chain(k.cuts))
            .collect();
        let (mut lifespans, by_root) = collect_lifespans(model, &kinds);
        let lookup = LifespanLookup {
            symbols: model.signed().names().symbols(),
            by_root: &by_root,
        };
        let mut unread_logs = BTreeMap::new();
        populate_lifespan_places(model, &lookup, &mut lifespans, &mut unread_logs);

        let everywhere = every_rule(model);
        let event_rules = collect_event_rules(model, &lookup, &events);
        let cut_sources = collect_cuts(model, &lookup, &lifespans);
        let mut held_rules = BTreeSet::new();
        let mut start_outcome_rules = BTreeSet::new();
        let mut bad_start_targets = Vec::new();
        let mut supported: Vec<BTreeSet<VariantId>> = vec![BTreeSet::new(); event_rules.len()];

        for (idx, lifespan) in lifespans.iter_mut().enumerate() {
            record_supported(
                &event_rules,
                idx,
                lifespan,
                true,
                &Reach::NOTHING,
                &mut supported,
            );
            for info in &event_rules {
                if !info.stated_places.is_empty()
                    && info
                        .named_events
                        .iter()
                        .any(|ev| lifespan.kind.matches(*ev, true))
                    && event_rule_attaches(info, idx, lifespan, &Reach::NOTHING)
                {
                    start_outcome_rules.insert(info.rule);
                    held_rules.insert(info.rule);
                    for (at, place) in &info.stated_places {
                        if !lifespan.starts.touches(|one| one.holds(place)) {
                            bad_start_targets.push(BadStartTarget {
                                rule: info.rule,
                                at: *at,
                                place: place.clone(),
                                lifespan: lifespan.root.sym(),
                            });
                        }
                    }
                }
            }
            let cuts = (lifespan.kind.cuts.is_some())
                .then(|| cut_sources.get(&idx))
                .flatten()
                .into_iter()
                .flatten()
                .cloned();
            for (cut, writes_before) in std::iter::once((None, Reach::NOTHING)).chain(cuts) {
                record_supported(
                    &event_rules,
                    idx,
                    lifespan,
                    cut.is_some(),
                    &writes_before,
                    &mut supported,
                );
                let end = build_end_step(
                    model,
                    idx,
                    lifespan,
                    cut,
                    writes_before,
                    &everywhere,
                    &event_rules,
                );
                held_rules.extend(end.keeps.iter().map(|k| k.rule));
                for &rule in end.says.iter().chain(&end.allows) {
                    held_rules.insert(rule);
                    start_outcome_rules.insert(rule);
                }
                lifespan.ends.push(end);
            }
        }

        let unheld_event_rules = find_unheld_event_rules(model, &event_rules, &supported);
        let unlifespanned = find_unlifespanned_writes(model, &lookup, &mut unread_logs);
        Lifespans {
            kinds,
            events,
            entries: lifespans,
            by_root,
            held_rules,
            start_outcome_rules,
            unlifespanned,
            bad_start_targets,
            unheld_event_rules,
            unread_logs: unread_logs.into_iter().collect(),
        }
    }

    pub(crate) fn each_lifespan(&self) -> impl Iterator<Item = &Lifespan> {
        self.entries.iter()
    }

    pub(crate) fn kinds(&self) -> &BTreeMap<RecordId, LifespanKind> {
        &self.kinds
    }

    pub(crate) fn root_of(&self, model: &Modelled, sym: Sym) -> Option<LifespanRoot> {
        let lookup = LifespanLookup {
            symbols: model.signed().names().symbols(),
            by_root: &self.by_root,
        };
        Some(self.entries[lookup.of_sym(Some(sym))?].root)
    }
}

impl LifespanEnd {
    pub(crate) fn kept_rules(&self) -> impl Iterator<Item = RuleId> + '_ {
        self.keeps.iter().map(|k| k.rule)
    }

    pub(crate) fn outcome_rules(&self) -> impl Iterator<Item = RuleId> + '_ {
        self.says.iter().chain(&self.allows).copied()
    }
}

/// Walks parent declarations to find the nearest enclosing lifespan root.
struct LifespanLookup<'a> {
    symbols: &'a fair_names::symbols::Symbols,
    by_root: &'a BTreeMap<LifespanRoot, usize>,
}

impl LifespanLookup<'_> {
    fn of_sym(&self, mut cur: Option<Sym>) -> Option<usize> {
        while let Some(at) = cur {
            let root = ComponentId::of(at)
                .map(LifespanRoot::Component)
                .or_else(|| ModuleId::of(at).map(LifespanRoot::Folder));
            if let Some(&idx) = root.and_then(|r| self.by_root.get(&r)) {
                return Some(idx);
            }
            cur = Holder::Decl(at).parent(self.symbols);
        }
        None
    }

    fn of_home(&self, home: Home) -> Option<usize> {
        match home {
            Home::Component(comp) => self.of_sym(Some(comp.symbol())),
            Home::Folder(folder) => self.of_sym(Some(folder)),
        }
    }
}

/// Reads every record carrying `via lifespan` in std or the design.
fn read_lifespan_kinds(model: &Modelled) -> BTreeMap<RecordId, LifespanKind> {
    let mut kinds = BTreeMap::new();
    let (vocab, applied) = (model.vocab(), model.applied());
    for (site, viewed) in model.bodies().every::<AttrSite>() {
        let (Some(attr), Ok(opened)) = (RecordId::of_holder(site.on), viewed.opened()) else {
            continue;
        };
        if let Some((ends, cuts)) =
            lifespan_attr_events(opened.terms, opened.parts, model.signed(), vocab)
            && applied
                .own(site.on)
                .iter()
                .any(|id| applied.get(*id).site == site)
        {
            kinds.insert(attr, LifespanKind { attr, ends, cuts });
        }
    }
    kinds
}

/// Collects every design component or folder that directly carries a lifespan attribute.
fn collect_lifespans(
    model: &Modelled,
    kinds: &BTreeMap<RecordId, LifespanKind>,
) -> (Vec<Lifespan>, BTreeMap<LifespanRoot, usize>) {
    let mut lifespans = Vec::new();
    let mut by_root = BTreeMap::new();
    let (applied, symbols) = (model.applied(), model.signed().names().symbols());
    for id in symbols.design_ids() {
        let Some(root) = ComponentId::of(id)
            .map(LifespanRoot::Component)
            .or_else(|| ModuleId::of(id).map(LifespanRoot::Folder))
        else {
            continue;
        };
        let found = applied.own(Holder::Decl(id)).iter().find_map(|wid| {
            let written = applied.get(*wid);
            Some((written.site.at, *kinds.get(&written.record)?))
        });
        let Some((at, kind)) = found else { continue };
        by_root.insert(root, lifespans.len());
        lifespans.push(Lifespan {
            root,
            at,
            kind,
            machines: Box::default(),
            holds: Reach::NOTHING,
            starts: Reach::NOTHING,
            ends: Vec::new(),
        });
    }
    (lifespans, by_root)
}

/// Populates `machines`, `holds`, and `starts` for every lifespan.
fn populate_lifespan_places(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    lifespans: &mut [Lifespan],
    unread_logs: &mut BTreeMap<ValueId, NodeRef>,
) {
    let (symbols, sigs) = (model.signed().names().symbols(), model.signed().sigs());
    let kept = Kept {
        layer: model,
        attrs: model.applied(),
    };
    for var in symbols.design_ids().filter_map(VarId::of) {
        let Some(idx) = lookup.of_sym(Some(var.symbol())) else {
            continue;
        };
        let place = Place::at(Root::of(StatePlace::Var(var)), &[]);
        if !kept.is_kept(&place) {
            kept.unkept(
                place.clone(),
                sigs.of(var).ok().copied(),
                &mut lifespans[idx].starts,
            );
        }
        lifespans[idx].holds.add(place);
    }
    for value in symbols.design_ids().filter_map(ValueId::of) {
        let Some(idx) = lookup.of_sym(Some(value.symbol())) else {
            continue;
        };
        match read_log_keeping(model, value) {
            LogKeeping::Known(Keeping::Memory) => {
                let place = Place::of_store(value);
                lifespans[idx].starts.add(place.clone());
                lifespans[idx].holds.add(place);
            }
            LogKeeping::Uncomputed(at) => {
                unread_logs.entry(value).or_insert(at);
            }
            LogKeeping::NotLog | LogKeeping::Known(Keeping::Disk) | LogKeeping::Failed => {}
        }
    }
    let mut by_lifespan: Vec<Vec<MachineId>> = vec![Vec::new(); lifespans.len()];
    for machine in symbols.design_ids().filter_map(MachineId::of) {
        let Some(idx) = lookup.of_home(flow::home(model, machine)) else {
            continue;
        };
        by_lifespan[idx].push(machine);
        let instance = Place::instance(model, machine);
        let ty = sigs.of(machine).ok().and_then(|sig| sig.instance);
        if !kept.is_kept(&instance) {
            kept.unkept(instance.clone(), ty, &mut lifespans[idx].starts);
        }
        lifespans[idx].holds.add(instance);
        if let Some(Ok(modelled)) = model.machine(machine) {
            let state = modelled.state().clone();
            lifespans[idx].starts.add(state.clone());
            lifespans[idx].holds.add(state);
            if let Some(each) = modelled.collection() {
                if !kept.is_kept(each) {
                    lifespans[idx].starts.add(each.clone());
                }
                lifespans[idx].holds.add(each.clone());
            }
        }
    }
    for (lifespan, machines) in lifespans.iter_mut().zip(by_lifespan) {
        lifespan.machines = machines.into_boxed_slice();
    }
}

/// Result of reading `std.store.log.kept` on a declared value.
enum LogKeeping {
    NotLog,
    Known(Keeping),
    Failed,
    Uncomputed(NodeRef),
}

/// Reads `std.store.log.kept` on `value` using std's declared default when omitted.
/// Never guesses when the field has no known value.
fn read_log_keeping(model: &Modelled, value: ValueId) -> LogKeeping {
    let vocab = model.vocab();
    let (Some(log_record), Some(log_kept), Some(keeping)) =
        (vocab.log, vocab.log_kept, vocab.keeping.as_ref())
    else {
        return LogKeeping::NotLog;
    };
    let signed = model.signed();
    if signed
        .sigs()
        .value(value)
        .and_then(|ty| signed.types().ty(ty).laid_out_by())
        != Some(log_record)
    {
        return LogKeeping::NotLog;
    }
    let bodies = model.bodies();
    let mut seen_vals = BTreeSet::from([value]);
    let mut cur_field = log_kept;
    let mut term = match bodies.open(Valued::Line(value)) {
        Ok(Some(opened)) => opened.root(),
        Ok(None) => return LogKeeping::Uncomputed(signed.names().symbols().at(value).into()),
        Err(_) => return LogKeeping::Failed,
    };
    // Resolve `log_kept` through `Make`, spreads, value aliases, and std's declared default.
    let field_term = loop {
        match term.form() {
            Form::Op(Operation::Make {
                of: Constructed::Record(made),
                spreads,
                fields,
            }) if made == log_record => {
                match fields
                    .iter()
                    .find(|(f, _)| *f == cur_field)
                    .map(|(_, s)| *s)
                {
                    Some(FieldSource::Given { term, .. }) => break term,
                    None | Some(FieldSource::Default) => {
                        match bodies.open(Valued::Default(cur_field)) {
                            Ok(Some(default)) => break default.root(),
                            Ok(None) => return LogKeeping::Uncomputed(term.at()),
                            Err(_) => return LogKeeping::Failed,
                        }
                    }
                    // Only an attribute inherits a field.
                    Some(FieldSource::Inherited(_)) => return LogKeeping::Uncomputed(term.at()),
                    Some(FieldSource::Spread { spread, field }) => {
                        let Some(&src) = spreads.get(spread) else {
                            return LogKeeping::Uncomputed(term.at());
                        };
                        term = src;
                        cur_field = field;
                    }
                }
            }
            Form::Atom(Atom::Value(other)) if seen_vals.insert(other) => {
                term = match bodies.open(Valued::Line(other)) {
                    Ok(Some(opened)) => opened.root(),
                    Ok(None) => return LogKeeping::Uncomputed(term.at()),
                    Err(_) => return LogKeeping::Failed,
                };
            }
            _ if term.first_error().is_some() => return LogKeeping::Failed,
            _ => return LogKeeping::Uncomputed(term.at()),
        }
    };
    // Evaluate to a known value, following `const` references.
    let mut eval = field_term;
    let mut seen_consts = BTreeSet::new();
    let val = loop {
        if let Some(val) = eval
            .written(signed.names(), signed)
            .and_then(|w| w.into_whole().ok())
        {
            break val;
        }
        if let Form::Atom(Atom::Const(c)) = eval.form()
            && seen_consts.insert(c)
        {
            eval = match bodies.open(Valued::Const(c)) {
                Ok(Some(opened)) => opened.root(),
                Ok(None) => return LogKeeping::Uncomputed(eval.at()),
                Err(_) => return LogKeeping::Failed,
            };
            continue;
        }
        return if eval.first_error().is_some() {
            LogKeeping::Failed
        } else {
            LogKeeping::Uncomputed(eval.at())
        };
    };
    match val {
        Value::Variant(v) => keeping
            .case(v.of())
            .map_or(LogKeeping::Uncomputed(eval.at()), LogKeeping::Known),
        _ => LogKeeping::Uncomputed(eval.at()),
    }
}

/// Walks every call named in `rules`'s `then` clauses and each of its cut points
/// in deterministic order, invoking `visit(call_index, rule, call, local_ended, writes)`.
fn visit_served_cuts<'m>(
    model: &'m Modelled,
    rules: impl IntoIterator<Item = RuleId>,
    doer: &Place,
    mut visit: impl FnMut(u32, RuleId, CallRef<'m>, u32, Reach),
) {
    let (effects, signed) = (&model.model().effects, model.signed());
    let mut next_call = 0u32;
    for rule_id in rules {
        let Some(viewed) = model.bodies().view(rule_id) else {
            continue;
        };
        let Ok(opened) = viewed.opened() else {
            continue;
        };
        let ours = (opened.terms.owner(), doer);
        let (calls, _) = opened
            .terms
            .term(viewed.parts().parts.then)
            .step_effects(signed);
        for call in calls {
            let Some(site) = Site::of(model, ours, call) else {
                continue;
            };
            for stop in effects.stops_of_site(model, &site) {
                if stop.ended == 0 {
                    continue;
                }
                visit(next_call, rule_id, call, stop.ended, stop.writes);
                next_call += 1;
            }
        }
    }
}

/// Collects every mid-step cut point for every lifespan whose `cuts` is `Some`.
fn collect_cuts(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    lifespans: &[Lifespan],
) -> BTreeMap<usize, Vec<(Option<Cut>, Reach)>> {
    let mut out: BTreeMap<usize, Vec<(Option<Cut>, Reach)>> = BTreeMap::new();
    let effects = &model.model().effects;

    // 1. Machine steps (transition cases and served ops).
    for (idx, lifespan) in lifespans.iter().enumerate() {
        if lifespan.kind.cuts.is_none() {
            continue;
        }
        let cuts = out.entry(idx).or_default();
        for &machine_id in &lifespan.machines {
            let Some(Ok(machine)) = model.machine(machine_id) else {
                continue;
            };
            let instance = Place::instance(model, machine_id);
            let ours = (machine_id.symbol(), &instance);
            for step_ref in machine.steps() {
                let target = CutOf::Machine(machine_id, step_ref.id);
                if step_ref.step.by.as_case().is_some()
                    && let Some(line) = &step_ref.step.line
                    && let Some(body) = model.bodies().view(line.step)
                {
                    let mut ended = 0u32;
                    for (nth, call) in step_ref.step.calls.iter().enumerate() {
                        let had = ended;
                        for stop in effects.stops(model, body, ours, call) {
                            ended = had + stop.ended;
                            let mut writes = Reach::NOTHING;
                            for prev in &step_ref.step.calls[..nth] {
                                writes.join(prev.writes().clone());
                            }
                            writes.join(stop.writes);
                            cuts.push((
                                Some(Cut {
                                    of: target,
                                    call: ended - 1,
                                }),
                                writes,
                            ));
                        }
                    }
                } else if step_ref.serves_op() {
                    visit_served_cuts(
                        model,
                        step_ref.serves().map(|r| r.id()),
                        &instance,
                        |call, _, _, _, writes| {
                            cuts.push((Some(Cut { of: target, call }), writes));
                        },
                    );
                }
            }
        }
    }

    // 2. Lone steps (uncalled `do` routines and served ops without a machine).
    for (lone_idx, lone) in model.lone_steps().enumerate() {
        if lone.is_promised() {
            continue;
        }
        let target = CutOf::Lone(lone_idx);
        if let Some(doer) = lone.doer() {
            let Some(idx) = lookup.of_sym(Some(doer.symbol())) else {
                continue;
            };
            if lone.is_asked_in_place()
                || lifespans[idx].kind.cuts.is_none()
                || !matches!(model.effect_calls(doer), super::EffectCalls::Calls(_))
            {
                continue;
            }
            let Some(site) = lone.site() else { continue };
            let cuts = out.entry(idx).or_default();
            for stop in effects.stops_of_site(model, &site) {
                if stop.ended > 0 {
                    cuts.push((
                        Some(Cut {
                            of: target,
                            call: stop.ended - 1,
                        }),
                        stop.writes,
                    ));
                }
            }
        } else if lone.op().is_some() {
            let idx = lone
                .home()
                .and_then(|home| lookup.of_home(home))
                .or_else(|| lookup.of_sym(lone.says().first().map(|r| r.symbol())));
            let Some(idx) = idx.filter(|&i| lifespans[i].kind.cuts.is_some()) else {
                continue;
            };
            let cuts = out.entry(idx).or_default();
            visit_served_cuts(
                model,
                lone.says().iter().copied(),
                &Place::doer(),
                |call, _, _, _, writes| {
                    cuts.push((Some(Cut { of: target, call }), writes));
                },
            );
        }
    }
    out
}

/// All event variants named in `parts.on`, expanding subsets.
fn occasion_variants(model: &Modelled, parts: &crate::form::RuleParts) -> Vec<VariantId> {
    let names = model.signed().names();
    parts
        .on
        .iter()
        .flat_map(|taken| {
            taken.occasion.events(|subset| {
                names
                    .layouts()
                    .held(names.symbols(), subset)
                    .map_or(&[][..], |(_, held)| held)
            })
        })
        .filter_map(|event| match event {
            Event::Variant(v) => Some(v),
            Event::Op(_) => None,
        })
        .collect()
}

/// Collects every rule of the design or std whose `when` names one or more lifespan
/// events (directly, via a subset, or alongside another event or op).
fn collect_event_rules(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    events: &BTreeSet<VariantId>,
) -> Vec<EventRule> {
    let mut out = Vec::new();
    for (rule, viewed) in model.bodies().every::<RuleId>() {
        let parts = &viewed.parts().parts;
        let Ok(opened) = viewed.opened() else {
            continue;
        };
        if !parts.names_steps() || !stood(parts.stands(), |_| true, || true, false) {
            continue;
        }
        let route = model.bodies().route(viewed);
        let Some(read) = route.held_depth() else {
            continue;
        };
        let mut named_events: Vec<VariantId> = occasion_variants(model, parts)
            .into_iter()
            .filter(|ev| events.contains(ev))
            .collect();
        named_events.sort_unstable();
        named_events.dedup();
        if named_events.is_empty() {
            continue;
        }
        let named = named_events.iter().copied().map(Event::Variant).collect();
        if held_when(read, Some(named)).is_none() {
            continue;
        }
        let is_may = route.asked().is_err_and(|not| not.allowed());
        let machine = parts.machine();
        let doer = machine.map_or_else(Place::doer, |of| Place::instance(model, of));
        let mut stated_places = Vec::new();
        for (after, _) in opened
            .terms
            .term(parts.then)
            .descendants()
            .into_iter()
            .filter_map(fair_terms::TermRef::outcome)
        {
            if let Some((place_ref, _)) = after.place_after()
                && let Some(place) = Place::of(&place_ref, &doer)
            {
                stated_places.push((after.at(), place));
            } else {
                for p in after.reads().after {
                    if let Some(place) = Place::of(&p, &doer) {
                        stated_places.push((after.at(), place));
                    }
                }
            }
        }
        if is_may && stated_places.is_empty() {
            continue;
        }
        let stands_in = machine
            .and_then(|m| lookup.of_sym(Some(m.symbol())))
            .or_else(|| lookup.of_sym(Some(rule.symbol())));
        out.push(EventRule {
            rule,
            stands_in,
            machine,
            is_may,
            stated_places,
            named_events,
            reads: kept_reads(model, &model.model().effects, viewed, &doer),
        });
    }
    out
}

fn event_rule_attaches(
    info: &EventRule,
    idx: usize,
    lifespan: &Lifespan,
    writes_before: &Reach,
) -> bool {
    info.stands_in == Some(idx)
        || info.machine.is_some_and(|m| lifespan.machines.contains(&m))
        || info.reads.meets(&lifespan.holds)
        || info.reads.meets(writes_before)
}

fn record_supported(
    event_rules: &[EventRule],
    idx: usize,
    lifespan: &Lifespan,
    is_cut: bool,
    writes_before: &Reach,
    supported: &mut [BTreeSet<VariantId>],
) {
    for (info, matched) in event_rules.iter().zip(supported.iter_mut()) {
        if event_rule_attaches(info, idx, lifespan, writes_before) {
            for &ev in &info.named_events {
                if lifespan.kind.matches(ev, is_cut) {
                    matched.insert(ev);
                }
            }
        }
    }
}

fn find_unheld_event_rules(
    model: &Modelled,
    event_rules: &[EventRule],
    supported: &[BTreeSet<VariantId>],
) -> Vec<(RuleId, Vec<VariantId>)> {
    let symbols = model.signed().names().symbols();
    let mut out = Vec::new();
    for (info, matched) in event_rules.iter().zip(supported) {
        if !symbols.is_design(info.rule) {
            continue;
        }
        let missing: Vec<VariantId> = info
            .named_events
            .iter()
            .copied()
            .filter(|ev| !matched.contains(ev))
            .collect();
        if !missing.is_empty() {
            out.push((info.rule, missing));
        }
    }
    out
}

/// Whether an event rule `info` is asked across this end step, asked elsewhere,
/// or states a start outcome (`:=` / `:∈`).
fn end_event_ask(
    info: &EventRule,
    idx: usize,
    lifespan: &Lifespan,
    is_cut: bool,
    writes_before: &Reach,
) -> StepAsk {
    if !info
        .named_events
        .iter()
        .any(|ev| lifespan.kind.matches(*ev, is_cut))
    {
        return StepAsk::Elsewhere(NotHere::OtherOccasion);
    }
    if !event_rule_attaches(info, idx, lifespan, writes_before) {
        return StepAsk::Elsewhere(NotHere::OutOfScope);
    }
    if !info.stated_places.is_empty() {
        StepAsk::Elsewhere(NotHere::StartOutcome)
    } else if info.is_may {
        StepAsk::Elsewhere(NotHere::Allowed)
    } else {
        StepAsk::Asked
    }
}

/// Whether an unnamed design-wide rule reading `reads` is asked across an end step:
/// it must read a place the end leaves as it was (excluding `now`) and the end or calls
/// before it must change what it reads.
fn end_every_ask(reads: &Reach, starts: &Reach, changed: &Reach, clk: &Reach) -> StepAsk {
    let reads_kept = reads.touches(|place| {
        matches!(starts.frame(place), Frame::Kept) && !clk.touches(|one| one.meets(place))
    });
    if !reads_kept {
        StepAsk::Elsewhere(NotHere::OneLife)
    } else if !reads.meets(changed) {
        StepAsk::Elsewhere(NotHere::Unwritten)
    } else {
        StepAsk::Asked
    }
}

/// Point 4: a rule or refinement that names no event is asked across an end step where
/// it reads a place the end leaves as it was (excluding `now`) and the end or calls
/// before it change what it reads.
fn point_4_asks(reads: &Reach, starts: &Reach, changed: &Reach, clk: &Reach) -> bool {
    matches!(end_every_ask(reads, starts, changed, clk), StepAsk::Asked)
}

/// Builds one [`LifespanEnd`] step from design-wide rules (`everywhere`) and lifespan
/// event rules (`event_rules`).
fn build_end_step(
    model: &Modelled,
    idx: usize,
    lifespan: &Lifespan,
    cut: Option<Cut>,
    writes_before: Reach,
    everywhere: &[Everywhere],
    event_rules: &[EventRule],
) -> LifespanEnd {
    let is_cut = cut.is_some();
    let clk = clock(model);
    let mut changed = lifespan.starts.clone();
    changed.join(writes_before.clone());

    let (mut says, mut allows, mut keeps) = (Vec::new(), Vec::new(), Vec::new());
    let mut stated = Reach::NOTHING;
    let mut read = changed.clone();

    // 1. Start-outcome rules (`:=` / `:∈`) and explicit event rules.
    for info in event_rules {
        match end_event_ask(info, idx, lifespan, is_cut, &writes_before) {
            StepAsk::Asked => {
                if info.reads.places().is_some() {
                    read.join(info.reads.clone());
                }
                keeps.push(Keeps {
                    rule: info.rule,
                    is_state: false,
                    any: None,
                });
            }
            StepAsk::Elsewhere(NotHere::StartOutcome) => {
                if info.reads.places().is_some() {
                    read.join(info.reads.clone());
                }
                if info.is_may {
                    allows.push(info.rule);
                } else {
                    says.push(info.rule);
                }
                for (_, place) in &info.stated_places {
                    if lifespan.starts.touches(|one| one.holds(place)) {
                        stated.add(place.clone());
                    }
                }
            }
            StepAsk::Elsewhere(_) | StepAsk::Cannot(_) => {}
        }
    }

    // 2. Unnamed rules held at every step that meet point 4.
    let cut_step = cut.and_then(|c| match c.of {
        CutOf::Machine(machine, step) => Some(CutStep::Machine(model.step_of(machine, step)?)),
        CutOf::Lone(i) => Some(CutStep::Lone(model.lone_at(i)?)),
    });
    let cut_member = match cut_step {
        Some(CutStep::Machine(step)) => step
            .machine()
            .collection()
            .map(|_| step.machine().of.machine),
        Some(CutStep::Lone(lone)) => lone.member().map(|m| m.of.machine),
        None => None,
    };
    let each = cut_member
        .and_then(|m| model.machine(m)?.ok()?.collection().cloned())
        .map(|p| Reach::of_places(BTreeSet::from([p])));
    for held in everywhere {
        let mut effective = held.reads.clone();
        if let Some((_, col)) = &held.many {
            effective.add(col.clone());
        }
        match end_every_ask(&effective, &lifespan.starts, &changed, &clk) {
            StepAsk::Asked => {
                keep_every(held, cut_member, each.as_ref(), &mut keeps, &mut read);
            }
            StepAsk::Elsewhere(_) | StepAsk::Cannot(_) => {}
        }
    }

    // 3. Refinements and record `where`s (point 4 + stated places).
    let asks = collect_end_refinements(model, lifespan, &changed, &stated, &clk, &mut read);

    // 4. Reads of the cut step itself.
    match cut_step {
        Some(CutStep::Machine(step)) => {
            if step.reads().raw().places().is_some() {
                read.join(step.reads().raw().clone());
            }
            read.add(step.machine().state().clone());
        }
        Some(CutStep::Lone(lone)) if lone.reads().places().is_some() => {
            read.join(lone.reads().clone());
        }
        Some(CutStep::Lone(_)) | None => {}
    }

    // 5. State rules given before this end step.
    let before = before_rules(everywhere, &keeps, &mut read);
    LifespanEnd {
        cut,
        writes_before,
        says,
        allows,
        stated,
        keeps,
        before,
        asks,
    }
}

/// Refinements and record `where`s asked across an end step (point 4 + stated places).
fn collect_end_refinements(
    model: &Modelled,
    lifespan: &Lifespan,
    changed: &Reach,
    stated: &Reach,
    clk: &Reach,
    read: &mut Reach,
) -> Vec<(Place, TyId, Ask)> {
    let (sigs, effects) = (model.signed().sigs(), &model.model().effects);
    let place_ty = |place: &Place| -> Option<TyId> {
        let machine_ty = place
            .root()
            .machine_instance()
            .and_then(|m| model.machine(m)?.ok()?.instance_ty());
        field_ty(model, place.root().ty(sigs, machine_ty)?, place.path())
    };
    let mut kept = Vec::new();
    for (place, ty, ask) in asks_written(model, changed, None, place_ty) {
        let mut ask_reads = Reach::NOTHING;
        let fields = ask.fields_read();
        ask_reads.add(if fields.is_empty() {
            place.clone()
        } else {
            place.under(&fields)
        });
        if let Some(opened) = model.bodies().sound(ask.refine) {
            let ext = effects.reads_of(
                model,
                (opened.terms.owner(), &Place::doer()),
                opened.roots(),
            );
            ask_reads.join(ext);
        }
        if stated.meets(&ask_reads) || point_4_asks(&ask_reads, &lifespan.starts, changed, clk) {
            if ask_reads.places().is_some() {
                read.join(ask_reads);
            }
            kept.push((place, ty, ask));
        }
    }
    kept
}

/// Finds every component or folder living in no lifespan whose steps write what outlives memory.
fn find_unlifespanned_writes(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    unread_logs: &mut BTreeMap<ValueId, NodeRef>,
) -> Vec<UnlifespannedWrite> {
    let symbols = model.signed().names().symbols();
    let kept = Kept {
        layer: model,
        attrs: model.applied(),
    };
    let mut seen: BTreeMap<Home, NodeRef> = BTreeMap::new();
    let mut check = |home: Home, writes: &Reach, fallback_at: NodeRef| {
        if !writes.is_unread()
            && !seen.contains_key(&home)
            && lookup.of_home(home).is_none()
            && writes_outliving(model, &kept, lookup, writes, unread_logs)
        {
            let at = match home {
                Home::Component(comp) => symbols.node(comp.symbol()).unwrap_or(fallback_at),
                Home::Folder(_) => fallback_at,
            };
            seen.insert(home, at);
        }
    };
    for (machine_id, _) in model.model().machines.modelled(Within::Own) {
        let (true, Some(Ok(machine))) = (symbols.is_design(machine_id), model.machine(machine_id))
        else {
            continue;
        };
        let home = flow::home(model, machine_id);
        for step in machine.steps() {
            check(home, &step.step.writes, step.at());
        }
    }
    for lone in model.lone_steps().filter(|l| !l.is_promised()) {
        let Some(sym) = lone
            .doer()
            .map(fair_names::symbols::Group::symbol)
            .or_else(|| lone.says().first().map(|r| r.symbol()))
            .filter(|&s| symbols.is_design(s))
        else {
            continue;
        };
        let home = lone.home().unwrap_or_else(|| {
            symbols
                .component_of(sym)
                .map_or_else(|| Home::Folder(symbols.module_of(sym)), Home::Component)
        });
        check(home, lone.writes(), lone.at());
    }
    seen.into_iter()
        .map(|(home, at)| match home {
            Home::Component(comp) => UnlifespannedWrite {
                at,
                home: comp.symbol(),
                is_folder: false,
            },
            Home::Folder(folder) => UnlifespannedWrite {
                at,
                home: folder,
                is_folder: true,
            },
        })
        .collect()
}

/// Whether `writes` writes any place that outlives memory: `via store.kept`,
/// `store.file` / `store.dir` / `store.log` with `kept = disk`, or a place in a lifespan.
fn writes_outliving(
    model: &Modelled,
    kept: &Kept<'_, Modelled>,
    lookup: &LifespanLookup<'_>,
    writes: &Reach,
    unread_logs: &mut BTreeMap<ValueId, NodeRef>,
) -> bool {
    let Some(places) = writes.places() else {
        return false;
    };
    let (sigs, clock_var) = (model.signed().sigs(), model.vocab().now());
    let mut outlives = false;
    for place in places {
        match place.root().state_place() {
            Some(StatePlace::Var(v)) if v == clock_var => continue,
            Some(StatePlace::Store(value)) => {
                match read_log_keeping(model, value) {
                    LogKeeping::NotLog | LogKeeping::Known(Keeping::Disk) => outlives = true,
                    LogKeeping::Uncomputed(at) => {
                        unread_logs.entry(value).or_insert(at);
                    }
                    LogKeeping::Known(Keeping::Memory) | LogKeeping::Failed => {}
                }
                continue;
            }
            _ => {}
        }
        let ty = place
            .root()
            .ty(sigs, None)
            .and_then(|root_ty| field_ty(model, root_ty, place.path()));
        let mut sink = Reach::NOTHING;
        if kept.is_kept(place)
            || kept.unkept(place.clone(), ty, &mut sink)
            || matches!(
                place.root().state_place(),
                Some(StatePlace::Var(var)) if lookup.of_sym(Some(var.symbol())).is_some()
            )
        {
            outlives = true;
        }
    }
    outlives
}

/// Which places carry `store.kept`.
struct Kept<'a, L: ?Sized> {
    layer: &'a L,
    attrs: &'a Applied,
}

impl<L: HasTerms + ?Sized> Kept<'_, L> {
    fn carries(&self, of: Sym) -> bool {
        self.layer
            .vocab()
            .kept
            .is_some_and(|kept| self.attrs.carries(Holder::Decl(of), kept))
    }

    fn is_kept(&self, place: &Place) -> bool {
        let var = match place.root().state_place() {
            Some(StatePlace::Var(var)) => Some(var.symbol()),
            _ => None,
        };
        var.into_iter()
            .chain(place.path().iter().map(|f| f.symbol()))
            .any(|of| self.carries(of))
    }

    /// Adds to `out` what a start sets of `place` (each part not kept).
    fn unkept(&self, place: Place, ty: Option<TyId>, out: &mut Reach) -> bool {
        let signed = self.layer.signed();
        let fields = ty
            .and_then(|ty| signed.types().ty(ty).laid_out_by())
            .and_then(|rec| signed.fields(rec)?.ok());
        let (mut set, mut keeps) = (Reach::NOTHING, false);
        for (field, ty) in fields.into_iter().flatten() {
            let at = place.under(&[field]);
            if at != place {
                keeps |= self.carries(field.symbol()) || self.unkept(at, Some(ty), &mut set);
            }
        }
        if keeps {
            out.join(set);
        } else {
            out.add(place);
        }
        keeps
    }
}
