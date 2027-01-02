//! Lifespans and their end steps: what lives in a lifespan, what outlives it,
//! the clean end and mid-step cut steps each lifespan takes, and which rules
//! and refinements are asked across each end.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, MapParts, Reported};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ComponentId, FieldId, Group as _, Holder, MachineId, ModuleId, OfHolder as _, RecordId, RuleId,
    Sym, ValueId, VarId, VariantId,
};
use fair_syntax::{CollectionKind, NodeRef};
use fair_terms::CallRef;
use fair_types::asks::Ask;
use fair_types::kind::{TyForm, TyId};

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
use crate::form::AttrSite;
use crate::route::held_when;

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

/// The shape of a collection whose members outlive a lifespan by a kept `via unique` field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeptCollectionKind {
    /// `list[R]`: members and kept fields stay; list order is not guaranteed.
    List {
        /// The element record type `R`.
        member: TyId,
    },
    /// `set[R]`: members and kept fields stay.
    Set {
        /// The element record type `R`.
        member: TyId,
    },
    /// `map[K, R]`: keys and kept fields of each value stay.
    Map {
        /// The map key type `K`.
        key: TyId,
        /// The value record type `R`.
        member: TyId,
    },
}

/// A collection place in a lifespan whose member record carries a `via unique` field
/// that outlives the lifespan, and that still has parts changing on end (non-kept
/// fields or list order).
#[derive(Clone, Debug)]
pub struct KeptCollection {
    /// The place holding the collection (`var`, field, etc.).
    pub place: Place,
    /// The collection's type (`list[R]`, `set[R]`, or `map[K, R]`, possibly refined).
    pub ty: TyId,
    /// Whether it is a list, set, or map, with its element/key types.
    pub kind: KeptCollectionKind,
    /// `via unique` fields of the member record that outlive the lifespan.
    pub kept_unique: Box<[FieldId]>,
    /// Field paths inside the member record that outlive the lifespan.
    pub kept_fields: Box<[Box<[FieldId]>]>,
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
    pub(crate) kept_collections: Vec<KeptCollection>,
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

/// A start-outcome rule (`:=` / `:∈`) for a per-instance machine whose collection
/// starts anew that reads an unprimed field of its instance not outliving the lifespan.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BadStartRead {
    /// The rule.
    pub rule: RuleId,
    /// Where the unprimed read stands.
    pub at: NodeRef,
    /// The instance place read.
    pub place: Place,
    /// The collection that starts anew.
    pub collection: Place,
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
    bad_start_reads: Vec<BadStartRead>,
    unheld_event_rules: Vec<(RuleId, Vec<VariantId>)>,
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

    /// Modelled machines in this lifespan whose state starts anew when it ends.
    pub fn starting_machines(&self) -> impl Iterator<Item = MachineRef<'m>> + use<'m> {
        let starts = self.starts();
        self.machines()
            .filter(move |machine| matches!(starts.frame(machine.state()), Frame::Written))
    }

    /// Places that start anew when this lifespan ends.
    #[must_use]
    pub const fn starts(&self) -> &'m Reach {
        &self.lifespan.starts
    }

    /// Collection places in this lifespan whose members stay by a kept `via unique`
    /// field while non-kept fields (or list order) start anew.
    #[must_use]
    pub fn kept_collections(&self) -> &'m [KeptCollection] {
        &self.lifespan.kept_collections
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
        self.end.writes_before.meets(reads)
            || self.starts().meets(reads)
            || self
                .kept_collections()
                .iter()
                .any(|col| reads.touches(|one| one.meets(&col.place)))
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
        let (effects, held) = (&self.model.model().effects, &self.model.model().held);
        for &rule in self.says() {
            let Some(viewed) = self.model.bodies().view(rule) else {
                continue;
            };
            let doer = viewed
                .parts()
                .parts
                .machine()
                .map_or_else(Place::doer, |m| Place::instance(self.model, m));
            read.join(kept_reads(self.model, held, effects, viewed, &doer));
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
                kept_reads(
                    model,
                    &model.model().held,
                    &model.model().effects,
                    viewed,
                    &doer,
                )
            } else {
                super::machine::primed(viewed, &doer, &said_by(parts))
            };
            let machine_states: Vec<&Place> =
                self.step.starting_machines().map(|m| m.state()).collect();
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

    /// Lifespan end steps whose start-outcome rules state `machine`'s state or collection.
    pub fn start_ends_of<'m>(
        &'m self,
        machine: MachineRef<'m>,
    ) -> impl Iterator<Item = EndStep<'m>> + use<'m> {
        self.lifespan_ends().filter(move |end| {
            end.has_start_rules()
                && end.starting_machines().any(|m| m == machine)
                && (end.stated().touches(|p| p.meets(machine.state()))
                    || machine
                        .collection()
                        .is_some_and(|each| end.stated().touches(|p| p.meets(each))))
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

    /// Start-outcome rules (`:=` / `:∈`) for a per-instance machine whose collection starts anew
    /// that read an unprimed field of the instance not outliving the lifespan.
    #[must_use]
    pub fn bad_start_reads(&self) -> &[BadStartRead] {
        &self.lifespans().bad_start_reads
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
        self.lifespans().entries.iter().any(|one| {
            one.starts.touches(|s| s.meets(place))
                || one.kept_collections.iter().any(|c| c.place.meets(place))
        })
    }

    /// Whether `reads` touches any place that lives in no lifespan and is not
    /// kept (excluding `std.core.now`), or reaches every place.
    #[must_use]
    pub fn has_unlifespanned_place(&self, reads: &Reach) -> bool {
        let Some(places) = reads.places() else {
            return true;
        };
        let clock_var = self.vocab().now();
        let outlives = Outlives {
            layer: self,
            attrs: self.applied(),
        };
        places.iter().any(|place| {
            if matches!(place.root().state_place(), Some(StatePlace::Var(v)) if v == clock_var) {
                return false;
            }
            !self.resets_in_lifespan(place) && !outlives.outlives_whole(place)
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
    unprimed_instance_reads: Vec<(NodeRef, Place)>,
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
        populate_lifespan_places(model, &lookup, &mut lifespans);

        let everywhere = every_rule(model);
        let event_rules = collect_event_rules(model, &lookup, &events);
        let cut_sources = collect_cuts(model, &lookup, &lifespans);
        let mut held_rules = BTreeSet::new();
        let mut start_outcome_rules = BTreeSet::new();
        let mut bad_start_targets = Vec::new();
        let mut bad_start_reads = Vec::new();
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
            let bad_read_rules = check_start_outcome_rules(
                model,
                idx,
                lifespan,
                &event_rules,
                &mut start_outcome_rules,
                &mut held_rules,
                &mut bad_start_targets,
                &mut bad_start_reads,
            );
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
                    &bad_read_rules,
                );
                held_rules.extend(end.keeps.iter().map(|k| k.rule));
                for &rule in end.says.iter().chain(&end.allows) {
                    held_rules.insert(rule);
                    start_outcome_rules.insert(rule);
                }
                lifespan.ends.push(end);
            }
        }

        let unlifespanned = find_unlifespanned_writes(model, &lookup);
        let unheld_event_rules = find_unheld_event_rules(model, &event_rules, &supported);
        Lifespans {
            kinds,
            events,
            entries: lifespans,
            by_root,
            held_rules,
            start_outcome_rules,
            unlifespanned,
            bad_start_targets,
            bad_start_reads,
            unheld_event_rules,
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

/// Checks start-outcome rules attaching to `lifespan` for invalid targets (`steps.start_place`)
/// and unprimed reads of reset instance fields on unkept collections (`steps.start_was`),
/// returning the rules rejected for bad reads.
#[expect(
    clippy::too_many_arguments,
    reason = "records start-outcome rule findings into Lifespans::of accumulators"
)]
fn check_start_outcome_rules(
    model: &Modelled,
    idx: usize,
    lifespan: &Lifespan,
    event_rules: &[EventRule],
    start_outcome_rules: &mut BTreeSet<RuleId>,
    held_rules: &mut BTreeSet<RuleId>,
    bad_start_targets: &mut Vec<BadStartTarget>,
    bad_start_reads: &mut Vec<BadStartRead>,
) -> BTreeSet<RuleId> {
    let mut bad_read_rules = BTreeSet::new();
    for info in event_rules {
        if info.stated_places.is_empty()
            || !info
                .named_events
                .iter()
                .any(|ev| lifespan.kind.matches(*ev, true))
            || !event_rule_attaches(info, idx, lifespan, &Reach::NOTHING)
        {
            continue;
        }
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
        let unkept_collection = info
            .machine
            .and_then(|m| model.machine(m)?.ok()?.collection().cloned())
            .filter(|col| lifespan.starts.touches(|one| one.holds(col)));
        if let Some(collection) = unkept_collection {
            let mut has_bad_read = false;
            for (at, place) in &info.unprimed_instance_reads {
                if lifespan.starts.touches(|one| one.meets(place)) {
                    has_bad_read = true;
                    bad_start_reads.push(BadStartRead {
                        rule: info.rule,
                        at: *at,
                        place: place.clone(),
                        collection: collection.clone(),
                        lifespan: lifespan.root.sym(),
                    });
                }
            }
            if has_bad_read {
                bad_read_rules.insert(info.rule);
            }
        }
    }
    bad_read_rules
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
            kept_collections: Vec::new(),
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
) {
    let (symbols, sigs) = (model.signed().names().symbols(), model.signed().sigs());
    let outlives = Outlives {
        layer: model,
        attrs: model.applied(),
    };
    for var in symbols.design_ids().filter_map(VarId::of) {
        let Some(idx) = lookup.of_sym(Some(var.symbol())) else {
            continue;
        };
        let place = Place::at(Root::of(StatePlace::Var(var)), &[]);
        if !outlives.outlives(&place) {
            outlives.resets(
                place.clone(),
                sigs.of(var).ok().copied(),
                &mut lifespans[idx].starts,
                &mut lifespans[idx].kept_collections,
            );
        }
        lifespans[idx].holds.add(place);
    }
    for value in symbols.design_ids().filter_map(ValueId::of) {
        if !model.is_held_value(value) {
            continue;
        }
        let Some(idx) = lookup.of_sym(Some(value.symbol())) else {
            continue;
        };
        let place = Place::of_store(value);
        if !outlives.outlives(&place) {
            lifespans[idx].starts.add(place.clone());
        }
        lifespans[idx].holds.add(place);
    }
    let mut by_lifespan: Vec<Vec<MachineId>> = vec![Vec::new(); lifespans.len()];
    for machine in symbols.design_ids().filter_map(MachineId::of) {
        let Some(idx) = lookup.of_home(flow::home(model, machine)) else {
            continue;
        };
        by_lifespan[idx].push(machine);
        let modelled = model.machine(machine).and_then(Result::ok);
        let is_many = modelled.is_some_and(|m| m.collection().is_some());
        let instance = Place::instance(model, machine);
        let ty = sigs.of(machine).ok().and_then(|sig| sig.instance);
        if !outlives.outlives(&instance) {
            if is_many {
                let mut ignored = Vec::new();
                outlives.resets(
                    instance.clone(),
                    ty,
                    &mut lifespans[idx].starts,
                    &mut ignored,
                );
            } else {
                outlives.resets(
                    instance.clone(),
                    ty,
                    &mut lifespans[idx].starts,
                    &mut lifespans[idx].kept_collections,
                );
            }
        }
        lifespans[idx].holds.add(instance);
        if let Some(modelled) = modelled {
            let state = modelled.state().clone();
            if !outlives.outlives(&state) {
                lifespans[idx].starts.add(state.clone());
            }
            lifespans[idx].holds.add(state);
            if let Some(each) = modelled.collection() {
                if !outlives.outlives(each) {
                    let each_ty = each
                        .root()
                        .ty(sigs, None)
                        .and_then(|root_ty| field_ty(model, root_ty, each.path()));
                    outlives.resets(
                        each.clone(),
                        each_ty,
                        &mut lifespans[idx].starts,
                        &mut lifespans[idx].kept_collections,
                    );
                }
                lifespans[idx].holds.add(each.clone());
            }
        }
    }
    for (lifespan, machines) in lifespans.iter_mut().zip(by_lifespan) {
        lifespan.machines = machines.into_boxed_slice();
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
    let (effects, held, signed) = (&model.model().effects, &model.model().held, model.signed());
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
            for stop in effects.stops_of_site(model, held, &site) {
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
    let (effects, held) = (&model.model().effects, &model.model().held);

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
                        for stop in effects.stops(model, held, body, ours, call) {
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
            for stop in effects.stops_of_site(model, held, &site) {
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
        let mut unprimed_instance_reads = Vec::new();
        if !stated_places.is_empty() && machine.is_some() {
            for term_id in parts.when.into_iter().chain([parts.then]) {
                collect_unprimed_instance_reads(
                    opened.terms.term(term_id),
                    &doer,
                    &mut unprimed_instance_reads,
                );
            }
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
            unprimed_instance_reads,
            named_events,
            reads: kept_reads(
                model,
                &model.model().held,
                &model.model().effects,
                viewed,
                &doer,
            ),
        });
    }
    out
}

/// Collects every unprimed read of the machine's instance (or any field of it)
/// under `term`, skipping primed places.
fn collect_unprimed_instance_reads(
    term: fair_terms::TermRef<'_>,
    doer: &Place,
    out: &mut Vec<(NodeRef, Place)>,
) {
    if let Some(place_ref) = term.place() {
        if let Some(place) = Place::of(&place_ref, doer)
            && place.root() == doer.root()
        {
            out.push((place_ref.at, place));
        }
        return;
    }
    if matches!(term.form(), fair_terms::Form::Primed(_)) {
        return;
    }
    for child in term.children() {
        collect_unprimed_instance_reads(child, doer, out);
    }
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
#[expect(
    clippy::too_many_arguments,
    reason = "gathers rules and refinements for one lifespan end step"
)]
fn build_end_step(
    model: &Modelled,
    idx: usize,
    lifespan: &Lifespan,
    cut: Option<Cut>,
    writes_before: Reach,
    everywhere: &[Everywhere],
    event_rules: &[EventRule],
    bad_read_rules: &BTreeSet<RuleId>,
) -> LifespanEnd {
    let is_cut = cut.is_some();
    let clk = clock(model);
    let mut changed = lifespan.starts.clone();
    for col in &lifespan.kept_collections {
        changed.add(col.place.clone());
    }
    changed.join(writes_before.clone());

    let (mut says, mut allows, mut keeps) = (Vec::new(), Vec::new(), Vec::new());
    let mut stated = Reach::NOTHING;
    let mut read = changed.clone();

    // 1. Start-outcome rules (`:=` / `:∈`) and explicit event rules.
    for info in event_rules {
        if bad_read_rules.contains(&info.rule) {
            continue;
        }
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
    keep_end_everywhere(
        model,
        lifespan,
        cut_step,
        (&changed, &clk),
        everywhere,
        (&mut keeps, &mut read),
    );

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

/// Gathers unnamed design-wide rules asked across an end step (clean end or cut).
fn keep_end_everywhere(
    model: &Modelled,
    lifespan: &Lifespan,
    cut_step: Option<CutStep<'_>>,
    (changed, clk): (&Reach, &Reach),
    everywhere: &[Everywhere],
    (keeps, read): (&mut Vec<Keeps>, &mut Reach),
) {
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
        if !held.is_state
            && held
                .many
                .as_ref()
                .is_some_and(|(_, col)| lifespan.starts.touches(|one| one.holds(col)))
        {
            continue;
        }
        let mut effective = held.reads.clone();
        if let Some((_, col)) = &held.many {
            effective.add(col.clone());
        }
        if matches!(
            end_every_ask(&effective, &lifespan.starts, changed, clk),
            StepAsk::Asked
        ) {
            keep_every(held, cut_member, each.as_ref(), keeps, read);
            // On a cut of a per-instance machine, the lifespan end also resets every other
            // member of its collection, so check all kept members as well as the stepping one.
            if let Some((many, _)) = &held.many
                && cut_member == Some(*many)
                && !keeps.iter().any(|k| {
                    k.rule == held.rule && k.is_state == held.is_state && k.any == Some(*many)
                })
            {
                keeps.push(Keeps {
                    rule: held.rule,
                    is_state: held.is_state,
                    any: Some(*many),
                });
            }
        }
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
    let (sigs, effects, held) = (
        model.signed().sigs(),
        &model.model().effects,
        &model.model().held,
    );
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
            place.under_fields(&fields)
        });
        if let Some(opened) = model.bodies().sound(ask.refine) {
            let ext = effects.reads_of(
                model,
                held,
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
) -> Vec<UnlifespannedWrite> {
    let symbols = model.signed().names().symbols();
    let outlives = Outlives {
        layer: model,
        attrs: model.applied(),
    };
    let mut seen: BTreeMap<Home, NodeRef> = BTreeMap::new();
    let mut check = |home: Home, writes: &Reach, fallback_at: NodeRef| {
        if !writes.is_unread()
            && !seen.contains_key(&home)
            && lookup.of_home(home).is_none()
            && writes_outliving(model, &outlives, lookup, writes)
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
            if step.moves() {
                let mut writes = step.step.writes.clone();
                writes.add(machine.state().clone());
                check(home, &writes, step.at());
            } else {
                check(home, &step.step.writes, step.at());
            }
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

/// Whether `writes` writes any place that outlives memory: what carries or is
/// declared by a record marked `via outlives`, or a place in a lifespan.
fn writes_outliving(
    model: &Modelled,
    outlives: &Outlives<'_, Modelled>,
    lookup: &LifespanLookup<'_>,
    writes: &Reach,
) -> bool {
    let Some(places) = writes.places() else {
        return false;
    };
    let (sigs, clock_var) = (model.signed().sigs(), model.vocab().now());
    let mut writes_any = false;
    for place in places {
        match place.root().state_place() {
            Some(StatePlace::Var(v)) if v == clock_var => continue,
            Some(StatePlace::Store(val)) => {
                if outlives.outlives(place) || lookup.of_sym(Some(val.symbol())).is_some() {
                    writes_any = true;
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
        let mut kept_sink = Vec::new();
        if outlives.outlives(place)
            || outlives.resets(place.clone(), ty, &mut sink, &mut kept_sink)
            || matches!(
                place.root().state_place(),
                Some(StatePlace::Var(var)) if lookup.of_sym(Some(var.symbol())).is_some()
            )
        {
            writes_any = true;
        }
    }
    writes_any
}

/// How a collection place outlives a lifespan by a kept `via unique` field on its member record.
enum CollectionOutlives {
    /// No `via unique` field of the member record outlives: the collection starts anew.
    None,
    /// A `set[R]` or `map[K, R]` whose every member field outlives (closed record): stays equal.
    Whole,
    /// Members and kept fields stay; non-kept fields or list order start anew.
    Members(KeptCollection),
}

/// Which places stay as they were when their lifespan ends: what carries an
/// attribute whose record carries `std.core.outlives`, is declared by a record
/// carrying `std.core.outlives`, or is a collection whose member record has a
/// `via unique` field that outlives.
struct Outlives<'a, L: ?Sized> {
    layer: &'a L,
    attrs: &'a Applied,
}

impl<L: HasTerms + ?Sized> Outlives<'_, L> {
    fn record_outlives(&self, rec: RecordId) -> bool {
        self.layer
            .vocab()
            .outlives
            .is_some_and(|mark| self.attrs.carries(Holder::Decl(rec.symbol()), mark))
    }

    fn carries_outliving(&self, of: Sym) -> bool {
        self.attrs
            .effects(Holder::Decl(of))
            .iter()
            .any(|effect| self.record_outlives(effect.record))
    }

    fn store_outlives(&self, val: ValueId) -> bool {
        if self.carries_outliving(val.symbol()) {
            return true;
        }
        let signed = self.layer.signed();
        signed
            .sigs()
            .value(val)
            .and_then(|ty| signed.types().ty(ty).laid_out_by())
            .is_some_and(|rec| self.record_outlives(rec))
    }

    fn outlives_direct(&self, place: &Place) -> bool {
        match place.root().state_place() {
            Some(StatePlace::Store(val)) => {
                return self.store_outlives(val)
                    || place
                        .path()
                        .iter()
                        .any(|part| self.carries_outliving(part.symbol()));
            }
            Some(StatePlace::Var(var)) if self.carries_outliving(var.symbol()) => return true,
            _ => {}
        }
        place
            .path()
            .iter()
            .any(|part| self.carries_outliving(part.symbol()))
    }

    fn outlives(&self, place: &Place) -> bool {
        if self.outlives_direct(place) {
            return true;
        }
        place
            .root()
            .machine_instance()
            .and_then(|machine| super::machine::runs_for_each(self.layer, machine))
            .is_some_and(|each| self.outlives_direct(&each))
    }

    fn field_fully_outlives(&self, field: FieldId, ty: TyId, seen: &mut Vec<RecordId>) -> bool {
        if self.carries_outliving(field.symbol()) {
            return true;
        }
        self.record_fully_outlives(ty, seen)
    }

    fn record_fully_outlives(&self, ty: TyId, seen: &mut Vec<RecordId>) -> bool {
        let signed = self.layer.signed();
        let Some(rec) = signed.types().ty(ty).laid_out_by() else {
            return false;
        };
        if seen.contains(&rec) {
            return false;
        }
        if self.record_outlives(rec) {
            return true;
        }
        let Some(Ok(fields)) = signed.fields(rec) else {
            return false;
        };
        if fields.is_empty() {
            return false;
        }
        let is_open = signed
            .names()
            .symbols()
            .node(rec.symbol())
            .is_some_and(|node| signed.names().is_open(node));
        if is_open {
            return false;
        }
        seen.push(rec);
        let all = fields
            .into_iter()
            .all(|(f, f_ty)| self.field_fully_outlives(f, f_ty, seen));
        seen.pop();
        all
    }

    fn kept_field_paths(&self, ty: TyId, prefix: &mut Vec<FieldId>, out: &mut Vec<Box<[FieldId]>>) {
        let signed = self.layer.signed();
        let Some(fields) = signed
            .types()
            .ty(ty)
            .laid_out_by()
            .and_then(|rec| signed.fields(rec)?.ok())
        else {
            return;
        };
        for (field, field_ty) in fields {
            if prefix.contains(&field) {
                continue;
            }
            prefix.push(field);
            let outlives = self.carries_outliving(field.symbol())
                || signed
                    .types()
                    .ty(field_ty)
                    .laid_out_by()
                    .is_some_and(|rec| self.record_outlives(rec));
            if outlives {
                out.push(prefix.as_slice().into());
            } else {
                self.kept_field_paths(field_ty, prefix, out);
            }
            prefix.pop();
        }
    }

    fn collection_outliving(&self, place: &Place, ty: TyId) -> CollectionOutlives {
        let signed = self.layer.signed();
        let types = signed.types();
        let kind = match types.kind(types.unrefined(ty)) {
            TyForm::Listed(listed) => match listed.kind {
                CollectionKind::List => KeptCollectionKind::List { member: listed.of },
                CollectionKind::Set => KeptCollectionKind::Set { member: listed.of },
            },
            TyForm::Map(map) => KeptCollectionKind::Map {
                key: map.key,
                member: map.value,
            },
            _ => return CollectionOutlives::None,
        };
        let member = match kind {
            KeptCollectionKind::List { member }
            | KeptCollectionKind::Set { member }
            | KeptCollectionKind::Map { member, .. } => member,
        };
        let Some(fields) = types
            .ty(member)
            .laid_out_by()
            .and_then(|rec| signed.fields(rec)?.ok())
        else {
            return CollectionOutlives::None;
        };
        let shapes = signed.shapes();
        let mut seen = Vec::new();
        let kept_unique: Vec<FieldId> = fields
            .iter()
            .filter(|&&(field, field_ty)| {
                shapes.is_unique(field) && self.field_fully_outlives(field, field_ty, &mut seen)
            })
            .map(|&(field, _)| field)
            .collect();
        if kept_unique.is_empty() {
            return CollectionOutlives::None;
        }
        if matches!(
            kind,
            KeptCollectionKind::Set { .. } | KeptCollectionKind::Map { .. }
        ) && self.record_fully_outlives(member, &mut seen)
        {
            return CollectionOutlives::Whole;
        }
        let mut kept_fields = Vec::new();
        self.kept_field_paths(member, &mut Vec::new(), &mut kept_fields);
        CollectionOutlives::Members(KeptCollection {
            place: place.clone(),
            ty,
            kind,
            kept_unique: kept_unique.into_boxed_slice(),
            kept_fields: kept_fields.into_boxed_slice(),
        })
    }

    /// Adds to `out` what a start sets of `place` (each part not outliving),
    /// and to `kept_collections` any collection whose members outlive by a kept `via unique` field.
    fn resets(
        &self,
        place: Place,
        ty: Option<TyId>,
        out: &mut Reach,
        kept_collections: &mut Vec<KeptCollection>,
    ) -> bool {
        if let Some(ty) = ty {
            match self.collection_outliving(&place, ty) {
                CollectionOutlives::Whole => return true,
                CollectionOutlives::Members(col) => {
                    if !kept_collections
                        .iter()
                        .any(|existing| existing.place == col.place)
                    {
                        kept_collections.push(col);
                    }
                    return true;
                }
                CollectionOutlives::None => {}
            }
        }
        let signed = self.layer.signed();
        let fields = ty
            .and_then(|ty| signed.types().ty(ty).laid_out_by())
            .and_then(|rec| signed.fields(rec)?.ok());
        let (mut set, mut keeps) = (Reach::NOTHING, false);
        for (field, ty) in fields.into_iter().flatten() {
            let at = place.under_fields(&[field]);
            if at != place {
                keeps |= self.carries_outliving(field.symbol())
                    || self.resets(at, Some(ty), &mut set, kept_collections);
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

impl Outlives<'_, Modelled> {
    /// Whether `place` outlives directly or as a wholly-kept `set`/`map` collection.
    fn outlives_whole(&self, place: &Place) -> bool {
        if self.outlives(place) {
            return true;
        }
        let signed = self.layer.signed();
        let Some(ty) = place
            .root()
            .ty(signed.sigs(), None)
            .and_then(|root_ty| field_ty(self.layer, root_ty, place.path()))
        else {
            return false;
        };
        matches!(
            self.collection_outliving(place, ty),
            CollectionOutlives::Whole
        )
    }
}
