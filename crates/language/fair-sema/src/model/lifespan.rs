//! Lifespans and their end steps: what lives in a lifespan, what outlives it,
//! the clean end and mid-step cut steps each lifespan takes, and which rules
//! and refinements are asked across each end.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, MapParts, Reported};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ComponentId, Doer, FieldId, Group as _, Holder, MachineId, ModuleId, OfHolder as _, OpId,
    RuleId, Sym, ValueId, VarId, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{Callee, Constructed, FieldSource, Form, Operation, Passed};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::Value;

use super::Modelled;
use super::applied::{Applied, HasAttrs as _};
use super::declared::{Any, Declared, kind};
use super::effects::{Site, StopsIn};
use super::flow;
use super::handles::{MachineRef, StepRef, WrittenRefinement, asked_of_each, field_ty};
use super::machine::{Event, Home, NamedCase, StepId, clock, kept_reads, said_by, stood};
use super::place::{Place, PlaceAt, Reach, Root};
use crate::elaborated::{HasTerms, lifespan_attr_events};
use crate::form::Valued;
use crate::route::held_when;
use crate::std_items::Keeping;
use crate::term::Viewed;

/// One attribute type carrying `via lifespan { ends, cuts }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct LifespanKind {
    pub(crate) attr: fair_names::symbols::RecordId,
    pub(crate) ends: VariantId,
    pub(crate) cuts: Option<VariantId>,
}

impl LifespanKind {
    fn matches_event(self, variant: VariantId, is_cut: bool) -> bool {
        variant == self.ends || (is_cut && self.cuts == Some(variant))
    }

    fn owns_event(self, variant: VariantId) -> bool {
        variant == self.ends || self.cuts == Some(variant)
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
    /// The `via` attribute node that declares the lifespan.
    pub(crate) lifespan: P,
    /// Whether it is a clean end or a cut after a call of a step.
    pub(crate) by: NamedEndBy<P>,
}

/// What makes a lifespan end step, as a finding names it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, MapParts)]
pub(crate) enum NamedEndBy<P> {
    /// An end between two steps.
    Clean,
    /// An end cutting a case of a machine's transition after a call.
    CutCase {
        /// The case's step.
        of: NamedCase<P>,
        /// The call that ends last, from 0.
        call: u32,
    },
    /// An end cutting an op served by rules after a call.
    CutServed {
        /// The op's declaration.
        op: P,
        /// The rule naming the call.
        rule: P,
        /// The call that ends last, from 0.
        call: u32,
    },
    /// An end cutting an uncalled effect, method or definition with a `do` list.
    CutLone {
        /// The routine's declaration.
        doer: P,
        /// The call that ends last, from 0.
        call: u32,
    },
}

impl<P: fair_base::Word> fair_base::Word for NamedEndBy<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| match self {
            NamedEndBy::Clean => f.write_str("end"),
            NamedEndBy::CutCase { of, call } => write!(f, "cut~{}~{}", of.word(), call.word()),
            NamedEndBy::CutServed { op, rule, call } => {
                write!(f, "cut_op~{}~{}~{}", op.word(), rule.word(), call.word())
            }
            NamedEndBy::CutLone { doer, call } => {
                write!(f, "cut_lone~{}~{}", doer.word(), call.word())
            }
        })
    }
}

impl<P: fair_base::Word> fair_base::Word for NamedEnd<P> {
    fn word(&self) -> impl std::fmt::Display + '_ {
        std::fmt::from_fn(move |f| write!(f, "{}~{}", self.lifespan.word(), self.by.word()))
    }
}

/// What step a mid-step cut of a lifespan interrupts.
#[derive(Clone, Debug)]
pub(crate) enum CutOf {
    /// A case of a machine's transition, stopped after `call` (0-indexed).
    Case {
        machine: MachineId,
        step: StepId,
        case: u32,
        call: u32,
        ended_top: usize,
        within: Box<[StopsIn]>,
    },
    /// An op served by rules, stopped after `call` (0-indexed) inside a call named by `rule`.
    Served {
        op: OpId,
        machine: Option<MachineId>,
        rule: RuleId,
        at: NodeRef,
        call_at: NodeRef,
        call: u32,
    },
    /// An uncalled effect, method or definition with a `do` list, stopped after `call`.
    Lone {
        doer: Doer,
        at: NodeRef,
        given: Vec<(Passed, Place)>,
        member: Option<MachineId>,
        call: u32,
    },
}

/// One end step of a lifespan: clean between steps, or cutting a step after a call.
#[derive(Debug)]
pub(crate) struct LifespanEnd {
    cut: Option<CutOf>,
    /// What calls before the cut write (`Reach::NOTHING` for a clean end).
    writes_before: Reach,
    /// Rules with `:=` / `:∈` stating what this end sets (must/should).
    says: Vec<RuleId>,
    /// Rules graded `may` stating an allowed start outcome.
    allows: Vec<RuleId>,
    /// Places stated by `says` / `allows`.
    stated: Reach,
    /// Rules asked across this end step.
    keeps: Vec<EndKeeps>,
    /// State rules given before this end step.
    before: Vec<(RuleId, Option<MachineId>)>,
    /// Refinements and record `where`s asked across this end step.
    asks: Vec<(Place, TyId, Ask)>,
}

/// A rule asked across a lifespan end step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct EndKeeps {
    rule: RuleId,
    /// Whether it is over one state (true) or across steps (false).
    is_state: bool,
    /// The machine of whose many instances it is asked of any one.
    any: Option<MachineId>,
}

/// One lifespan declared in the design.
#[derive(Debug)]
pub(crate) struct Lifespan {
    root: LifespanRoot,
    at: NodeRef,
    kind: LifespanKind,
    machines: Box<[MachineId]>,
    /// Every place declared inside this lifespan (kept or not).
    holds: Reach,
    /// Places that start anew when this lifespan ends.
    starts: Reach,
    /// End steps (clean end first, then cuts).
    ends: Vec<LifespanEnd>,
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
    /// Every attribute record carrying `via lifespan` in std or the design.
    kinds: BTreeMap<fair_names::symbols::RecordId, LifespanKind>,
    /// Every variant id named as `ends` or `cuts` by any `via lifespan` record.
    events: BTreeSet<VariantId>,
    /// Each lifespan in the design, in order.
    lifespans: Vec<Lifespan>,
    /// Root node -> index into `lifespans`.
    by_root: BTreeMap<LifespanRoot, usize>,
    /// Every rule asked across or stating an outcome for some lifespan end.
    held_rules: BTreeSet<RuleId>,
    /// Every start-outcome rule (`:=` / `:∈`) attached to some lifespan.
    start_outcome_rules: BTreeSet<RuleId>,
    /// Components/folders with no lifespan whose steps write what outlives memory.
    unlifespanned: Vec<UnlifespannedWrite>,
    /// Start-outcome rules targeting places outside their lifespan's `starts`.
    bad_start_targets: Vec<BadStartTarget>,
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

/// A rule asked across one end step of a lifespan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EndRule<'m> {
    step: EndStep<'m>,
    keeps: &'m EndKeeps,
}

/// A refinement or record `where` asked across one end step of a lifespan.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EndRefinement<'m> {
    step: EndStep<'m>,
    written: WrittenRefinement<'m>,
}

impl<'m> EndStep<'m> {
    /// The model it belongs to.
    #[must_use]
    pub const fn model(&self) -> &'m Modelled {
        self.model
    }

    /// Where the step is reported: the cut step's node, or the lifespan attribute's node.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        match &self.end.cut {
            None => self.lifespan.at,
            Some(CutOf::Case { machine, step, .. }) => self
                .model
                .step_of(*machine, *step)
                .map_or(self.lifespan.at, |step| step.at()),
            Some(CutOf::Served { at, .. } | CutOf::Lone { at, .. }) => *at,
        }
    }

    /// The lifespan root node.
    #[must_use]
    pub fn lifespan_declared(&self) -> Declared<'m, Any> {
        Declared::of(self.model, self.lifespan.root.sym())
    }

    /// The `ends` event variant of this lifespan.
    #[must_use]
    pub const fn ends_event(&self) -> VariantId {
        self.lifespan.kind.ends
    }

    /// The `cuts` event variant of this lifespan, if any.
    #[must_use]
    pub const fn cuts_event(&self) -> Option<VariantId> {
        self.lifespan.kind.cuts
    }

    /// Whether this end step is a mid-step cut (true) or a clean end between steps (false).
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.end.cut.is_some()
    }

    /// The events this end step is taken on: `[ends]` for a clean end, `[ends, cuts]` for a cut.
    #[must_use]
    pub fn taken_events(&self) -> Vec<Event> {
        let mut out = vec![Event::Variant(self.lifespan.kind.ends)];
        if self.end.cut.is_some()
            && let Some(cuts) = self.lifespan.kind.cuts
        {
            out.push(Event::Variant(cuts));
        }
        out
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
        (self.cut_member() != Some(of)).then_some(of)
    }

    /// The machine whose instance is stepping in a cut, if any.
    #[must_use]
    pub fn cut_machine(&self) -> Option<MachineRef<'m>> {
        match &self.end.cut {
            Some(CutOf::Case { machine, .. }) => self.model.machine(*machine)?.ok(),
            Some(CutOf::Served { machine, .. }) => self.model.machine((*machine)?)?.ok(),
            Some(CutOf::Lone { member, .. }) => self.model.machine((*member)?)?.ok(),
            None => None,
        }
    }

    /// The machine whose member instance a cut changes, if it runs many instances.
    #[must_use]
    pub fn cut_member(&self) -> Option<MachineRef<'m>> {
        let of = self.cut_machine()?;
        of.collection().map(|_| of)
    }

    /// Whether this cut changes `var` before ending (either directly in its
    /// pre-cut writes or by writing a field of an instance holding `element`).
    #[must_use]
    pub fn changes_var(
        &self,
        var: Declared<'_, kind::Var>,
        element: Declared<'_, kind::Record>,
    ) -> bool {
        if !self.end.writes_before.changes(&var.place()).kept() {
            return true;
        }
        let Some((step, _)) = self.cut_case() else {
            return false;
        };
        step.machine().instance_holds(element)
            && !self.end.writes_before.changes(&step.machine().doer()).kept()
    }

    /// Whether a cut of a machine transition case makes a send of `record`
    /// before ending.
    ///
    /// # Errors
    /// A body of the cut step or a send's value does not read.
    pub fn sends(&self, record: Declared<'_, kind::Record>) -> Result<bool, &'m Reported> {
        let Some(CutOf::Case {
            machine,
            step,
            ended_top,
            within,
            ..
        }) = &self.end.cut
        else {
            return Ok(false);
        };
        let Some(step) = self.model.step_of(*machine, *step) else {
            return Ok(false);
        };
        step.sends_cut(record, *ended_top, within)
    }

    /// If this is a cut of a machine transition case, returns `(step, stops_after)`.
    #[must_use]
    pub fn cut_case(&self) -> Option<(StepRef<'m>, usize)> {
        let Some(CutOf::Case {
            machine,
            step,
            call,
            ..
        }) = &self.end.cut
        else {
            return None;
        };
        let step = self.model.step_of(*machine, *step)?;
        Some((step, usize::try_from(*call).unwrap_or(usize::MAX) + 1))
    }

    /// If this is a cut of a served-op rule's call, returns `(op, rule, call_at, stops_after)`.
    #[must_use]
    pub fn cut_served(&self) -> Option<(OpId, RuleId, NodeRef, usize)> {
        let Some(CutOf::Served {
            op,
            rule,
            call_at,
            call,
            ..
        }) = &self.end.cut
        else {
            return None;
        };
        Some((
            *op,
            *rule,
            *call_at,
            usize::try_from(*call).unwrap_or(usize::MAX) + 1,
        ))
    }

    /// If this is a cut of an uncalled `do` effect, returns `(doer, at, given, stops_after)`.
    #[must_use]
    pub fn cut_lone(&self) -> Option<(Doer, NodeRef, &'m [(Passed, Place)], usize)> {
        let Some(CutOf::Lone {
            doer,
            at,
            given,
            call,
            ..
        }) = &self.end.cut
        else {
            return None;
        };
        Some((
            *doer,
            *at,
            given.as_slice(),
            usize::try_from(*call).unwrap_or(usize::MAX) + 1,
        ))
    }

    /// The failure a cut's underlying step holds, if any.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        match &self.end.cut {
            None => None,
            Some(CutOf::Case { machine, step, .. }) => {
                self.model.step_of(*machine, *step)?.failure()
            }
            Some(CutOf::Served { rule, .. }) => self.model.bodies().open(*rule).err(),
            Some(CutOf::Lone { doer, .. }) => self.model.bodies().open(*doer).err(),
        }
    }

    /// Rules asked across this end step.
    pub fn rules(&self) -> impl Iterator<Item = EndRule<'m>> + use<'m> {
        let step = *self;
        step.end
            .keeps
            .iter()
            .map(move |keeps| EndRule { step, keeps })
    }

    /// Refinements asked across this end step.
    pub fn refinements(&self) -> impl Iterator<Item = EndRefinement<'m>> + use<'m> {
        let step = *self;
        step.end.asks.iter().map(move |(place, ty, ask)| {
            let stated_by = step.model.stated_by(ask);
            let written = WrittenRefinement::new((place.clone(), *ty), ask.clone(), stated_by);
            EndRefinement { step, written }
        })
    }

    /// This end step as a finding key names it.
    #[must_use]
    pub fn named(&self) -> NamedEnd<NodeRef> {
        let symbols = self.model.signed().names().symbols();
        let by = match &self.end.cut {
            None => NamedEndBy::Clean,
            Some(CutOf::Case {
                machine,
                step,
                case,
                call,
                ..
            }) => {
                let of = self.model.step_of(*machine, *step).map_or(
                    NamedCase {
                        transition: self.lifespan.at,
                        case: *case,
                        on: 0,
                    },
                    |step_ref| {
                        let before = (step_ref.machine().steps())
                            .take_while(|other| other.id != *step)
                            .filter(|other| {
                                other.step.at == step_ref.step.at
                                    && other.step.by == step_ref.step.by
                            });
                        NamedCase {
                            transition: step_ref.step.at,
                            case: *case,
                            on: u32::try_from(before.count()).unwrap_or(u32::MAX),
                        }
                    },
                );
                NamedEndBy::CutCase { of, call: *call }
            }
            Some(CutOf::Served { op, rule, call, .. }) => NamedEndBy::CutServed {
                op: symbols.at(*op).into(),
                rule: symbols.at(*rule).into(),
                call: *call,
            },
            Some(CutOf::Lone { doer, call, .. }) => NamedEndBy::CutLone {
                doer: symbols.node(doer.symbol()).unwrap_or(self.lifespan.at),
                call: *call,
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
        let root_path = symbols.path(self.lifespan.root.sym());
        match &self.end.cut {
            None => CitedText::new()
                .cite(symbols.path(self.lifespan.kind.ends.symbol()))
                .text(" of ")
                .cite(root_path),
            Some(CutOf::Case {
                machine,
                step,
                call,
                ..
            }) => {
                let event = self.lifespan.kind.cuts.unwrap_or(self.lifespan.kind.ends);
                let of = self.model.step_of(*machine, *step);
                let mut said = CitedText::new()
                    .cite(symbols.path(event.symbol()))
                    .text(&format!(" after call {} of ", call + 1));
                if let Some(step) = of {
                    said = said.then(&step.said_of_machine());
                } else {
                    said = said.cite(root_path);
                }
                said
            }
            Some(CutOf::Served { op, call, .. }) => {
                let event = self.lifespan.kind.cuts.unwrap_or(self.lifespan.kind.ends);
                CitedText::new()
                    .cite(symbols.path(event.symbol()))
                    .text(&format!(" after call {} of ", call + 1))
                    .cite(symbols.path(op.symbol()))
            }
            Some(CutOf::Lone { doer, call, .. }) => {
                let event = self.lifespan.kind.cuts.unwrap_or(self.lifespan.kind.ends);
                CitedText::new()
                    .cite(symbols.path(event.symbol()))
                    .text(&format!(" after call {} of ", call + 1))
                    .cite(symbols.path(doer.symbol()))
            }
        }
    }
}

impl<'m> EndRule<'m> {
    /// The end step it is asked across.
    #[must_use]
    pub const fn step(&self) -> EndStep<'m> {
        self.step
    }

    /// The rule.
    #[must_use]
    pub fn rule(&self) -> Declared<'m, kind::Rule> {
        Declared::of(self.step.model, self.keeps.rule.symbol())
    }

    /// Whether it is over one state (true) or across steps (false).
    #[must_use]
    pub const fn is_state(&self) -> bool {
        self.keeps.is_state
    }

    /// The machine of whose many instances it is asked of any one.
    #[must_use]
    pub fn any(&self) -> Option<MachineRef<'m>> {
        self.step.model.machine(self.keeps.any?)?.ok()
    }

    /// Places this rule reads after the end that the lifespan resets (excluding machine states).
    pub fn reads_of_a_start(&self) -> impl Iterator<Item = PlaceAt<'m>> + use<'m> {
        let model = self.step.model;
        let starts = self.step.starts();
        let stated = self.step.stated();
        let mut out = Vec::new();
        if let Some(viewed) = model.bodies().view(self.keeps.rule) {
            let parts = &viewed.parts().parts;
            let doer =
                (parts.machine()).map_or_else(Place::doer, |of| Place::instance(model, of));
            let terms = said_by(parts);
            let reads = if self.keeps.is_state {
                kept_reads(model, &model.model().effects, viewed, &doer)
            } else {
                super::machine::primed(viewed, &doer, &terms)
            };
            let machine_states: Vec<&Place> = self
                .step
                .machines()
                .map(|m| m.state())
                .collect();
            for place in reads.places().into_iter().flatten() {
                let is_state = machine_states.iter().any(|s| s.holds(place));
                if !is_state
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

impl<'m> EndRefinement<'m> {
    /// The end step it is asked across.
    #[must_use]
    pub const fn step(&self) -> EndStep<'m> {
        self.step
    }

    /// The refinement, of the place whose type asks it.
    #[must_use]
    pub const fn written(&self) -> &WrittenRefinement<'m> {
        &self.written
    }
}

impl Modelled {
    /// The lifespans of this design, built once on first ask.
    pub(crate) fn lifespans(&self) -> &Lifespans {
        self.lifespans.get_or_init(|| Lifespans::of(self))
    }

    /// Every end step of every lifespan of this design.
    pub fn lifespan_ends(&self) -> impl Iterator<Item = EndStep<'_>> {
        let lifespans = self.lifespans();
        lifespans.lifespans.iter().flat_map(move |lifespan| {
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

    /// Whether `variant` is the `ends` or `cuts` event of any `via lifespan` attribute type.
    #[must_use]
    pub fn is_lifespan_event(&self, variant: VariantId) -> bool {
        self.lifespans().events.contains(&variant)
    }

    /// Lifespan end/cut events named in `rule`'s `when`, if any.
    #[must_use]
    pub fn lifespan_events_of(&self, rule: RuleId) -> Vec<Declared<'_, kind::Variant>> {
        let Some(viewed) = self.bodies().view(rule) else {
            return Vec::new();
        };
        let events = &self.lifespans().events;
        viewed
            .parts()
            .parts
            .on
            .iter()
            .filter_map(|taken| taken.occasion.as_event())
            .filter(|ev| events.contains(ev))
            .map(|ev| Declared::of(self, ev.symbol()))
            .collect()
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

    /// Whether any lifespan end step changes `place` (i.e., `place` lives in a lifespan and resets).
    pub(super) fn resets_in_lifespan(&self, place: &Place) -> bool {
        self.lifespans()
            .lifespans
            .iter()
            .any(|one| one.starts.touches(|s| s.meets(place)))
    }
}

/// Information about a rule gathered once while building all lifespan end steps.
struct RuleInfo {
    rule: RuleId,
    stands_in: Option<usize>,
    machine: Option<MachineId>,
    is_state: bool,
    is_may: bool,
    is_start_outcome: bool,
    stated_places: Vec<(NodeRef, Place)>,
    named_events: Vec<VariantId>,
    reads: Reach,
    many: Option<(MachineId, Place)>,
}

/// A place of the design that holds a value of a type.
struct Holding {
    place: Place,
}

impl Lifespans {
    fn of(model: &Modelled) -> Lifespans {
        let kinds = read_lifespan_kinds(model);
        let mut events = BTreeSet::new();
        for kind in kinds.values() {
            events.insert(kind.ends);
            events.extend(kind.cuts);
        }
        let (mut lifespans, by_root) = collect_lifespans(model, &kinds);
        let lookup = LifespanLookup {
            symbols: model.signed().names().symbols(),
            by_root: &by_root,
        };
        populate_lifespan_places(model, &lookup, &mut lifespans);

        let rules = collect_rules(model, &lookup, &events);
        let holdings = collect_holdings(model);
        let mut held_rules = BTreeSet::new();
        let mut start_outcome_rules = BTreeSet::new();
        let mut bad_start_targets = Vec::new();

        // Build clean end + cuts for each lifespan.
        let cut_sources = collect_cuts(model, &lookup, &lifespans);
        for (idx, lifespan) in lifespans.iter_mut().enumerate() {
            let mut candidates: Vec<(Option<CutOf>, Reach)> = vec![(None, Reach::NOTHING)];
            if lifespan.kind.cuts.is_some()
                && let Some(cuts) = cut_sources.get(&idx)
            {
                candidates.extend(cuts.iter().cloned());
            }

            // Validate start-outcome rules attached to this lifespan once per lifespan.
            for info in &rules {
                if !info.is_start_outcome || !rule_attaches(info, idx, lifespan, &Reach::NOTHING) {
                    continue;
                }
                let matches_any = info
                    .named_events
                    .iter()
                    .any(|ev| lifespan.kind.owns_event(*ev));
                if !matches_any {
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
            }

            for (cut, writes_before) in candidates {
                let end = build_end_step(
                    model,
                    idx,
                    lifespan,
                    cut,
                    writes_before,
                    &rules,
                    &holdings,
                );
                for kept in &end.keeps {
                    held_rules.insert(kept.rule);
                }
                for &rule in end.says.iter().chain(&end.allows) {
                    held_rules.insert(rule);
                    start_outcome_rules.insert(rule);
                }
                lifespan.ends.push(end);
            }
        }

        let unlifespanned = find_unlifespanned_writes(model, &lookup);

        Lifespans {
            kinds,
            events,
            lifespans,
            by_root,
            held_rules,
            start_outcome_rules,
            unlifespanned,
            bad_start_targets,
        }
    }

    /// Lifespan root indices for impact graph indexing.
    pub(crate) fn each_lifespan(
        &self,
    ) -> impl Iterator<Item = (LifespanRoot, fair_names::symbols::RecordId, &[MachineId], &Reach, &Reach, &[LifespanEnd])>
    {
        self.lifespans.iter().map(|l| {
            (
                l.root,
                l.kind.attr,
                &*l.machines,
                &l.holds,
                &l.starts,
                l.ends.as_slice(),
            )
        })
    }

    /// All lifespan attribute records and their `(ends, cuts)` events, for impact indexing.
    pub(crate) fn kinds(&self) -> &BTreeMap<fair_names::symbols::RecordId, LifespanKind> {
        &self.kinds
    }

    /// Lifespan root that `sym` lives in, if any.
    pub(crate) fn root_of(&self, model: &Modelled, sym: Sym) -> Option<LifespanRoot> {
        let lookup = LifespanLookup {
            symbols: model.signed().names().symbols(),
            by_root: &self.by_root,
        };
        let idx = lookup.of_sym(sym)?;
        Some(self.lifespans[idx].root)
    }
}

impl LifespanEnd {
    /// Rules asked across this end step, for impact indexing.
    pub(crate) fn kept_rules(&self) -> impl Iterator<Item = RuleId> + '_ {
        self.keeps.iter().map(|k| k.rule)
    }

    /// Start-outcome rules of this end step, for impact indexing.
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
    fn of_sym(&self, sym: Sym) -> Option<usize> {
        let mut cur = Some(sym);
        while let Some(at) = cur {
            if let Some(comp) = ComponentId::of(at)
                && let Some(&idx) = self.by_root.get(&LifespanRoot::Component(comp))
            {
                return Some(idx);
            }
            if let Some(module) = ModuleId::of(at)
                && let Some(&idx) = self.by_root.get(&LifespanRoot::Folder(module))
            {
                return Some(idx);
            }
            cur = Holder::Decl(at).parent(self.symbols);
        }
        None
    }

    fn of_home(&self, home: Home) -> Option<usize> {
        match home {
            Home::Component(comp) => self.of_sym(comp.symbol()),
            Home::Folder(folder) => self.of_sym(folder),
        }
    }
}

/// Reads every record carrying `via lifespan` in std or the design.
fn read_lifespan_kinds(
    model: &Modelled,
) -> BTreeMap<fair_names::symbols::RecordId, LifespanKind> {
    let mut kinds = BTreeMap::new();
    let vocab = model.vocab();
    let applied = model.applied();
    for (site, viewed) in model.bodies().every::<crate::form::AttrSite>() {
        let Some(record) = fair_names::symbols::RecordId::of_holder(site.on) else {
            continue;
        };
        let Ok(opened) = viewed.opened() else {
            continue;
        };
        if let Some((ends, cuts)) =
            lifespan_attr_events(opened.terms, opened.parts, model.signed(), vocab)
        {
            // Only treat records that are attribute types (or carry `via lifespan` directly).
            if applied.own(site.on).iter().any(|id| applied.get(*id).site == site) {
                kinds.insert(record, LifespanKind { attr: record, ends, cuts });
            }
        }
    }
    kinds
}

/// Collects every design component or folder that directly carries a lifespan attribute.
fn collect_lifespans(
    model: &Modelled,
    kinds: &BTreeMap<fair_names::symbols::RecordId, LifespanKind>,
) -> (Vec<Lifespan>, BTreeMap<LifespanRoot, usize>) {
    let mut lifespans = Vec::new();
    let mut by_root = BTreeMap::new();
    let applied = model.applied();
    let symbols = model.signed().names().symbols();
    for id in symbols.design_ids() {
        let root = if let Some(comp) = ComponentId::of(id) {
            LifespanRoot::Component(comp)
        } else if let Some(module) = ModuleId::of(id) {
            LifespanRoot::Folder(module)
        } else {
            continue;
        };
        let found = applied.own(Holder::Decl(id)).iter().find_map(|written_id| {
            let written = applied.get(*written_id);
            let kind = kinds.get(&written.record).copied()?;
            Some((written.site.at, kind))
        });
        let Some((at, kind)) = found else {
            continue;
        };
        let idx = lifespans.len();
        by_root.insert(root, idx);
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
) {
    let symbols = model.signed().names().symbols();
    let sigs = model.signed().sigs();
    let kept = Kept {
        layer: model,
        attrs: model.applied(),
    };

    // 1. Vars declared in each lifespan.
    for var in symbols.design_ids().filter_map(VarId::of) {
        let Some(idx) = lookup.of_sym(var.symbol()) else {
            continue;
        };
        let ty = sigs.of(var).ok().copied();
        let place = Place::at(Root::of(StatePlace::Var(var)), &[]);
        if !kept.is_kept(&place) {
            kept.unkept(place.clone(), ty, &mut lifespans[idx].starts);
        }
        lifespans[idx].holds.add(place);
    }

    // 2. Store logs with `kept = memory` declared in each lifespan.
    for value in symbols.design_ids().filter_map(ValueId::of) {
        let Some(idx) = lookup.of_sym(value.symbol()) else {
            continue;
        };
        if is_memory_log(model, value) {
            let place = Place::of_store(value);
            lifespans[idx].starts.add(place.clone());
            lifespans[idx].holds.add(place);
        }
    }

    // 3. Machines living in each lifespan (including `machine m of C` declared at folder level).
    let mut machines_by_lifespan: Vec<Vec<MachineId>> = vec![Vec::new(); lifespans.len()];
    for machine in symbols.design_ids().filter_map(MachineId::of) {
        let Some(idx) = lookup.of_home(flow::home(model, machine)) else {
            continue;
        };
        machines_by_lifespan[idx].push(machine);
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
    for (lifespan, machines) in lifespans.iter_mut().zip(machines_by_lifespan) {
        lifespan.machines = machines.into_boxed_slice();
    }
}

/// Whether `value` is a `std.store.log` whose `kept` field is `memory` (or omitted, defaulting
/// to `memory`). Files, dirs, and `kept = disk` logs return `false`.
pub(crate) fn is_memory_log(model: &Modelled, value: ValueId) -> bool {
    let vocab = model.vocab();
    let (Some(log_record), Some(log_kept), Some(keeping)) =
        (vocab.log, vocab.log_kept, vocab.keeping.as_ref())
    else {
        return false;
    };
    let Some(ty) = model.signed().sigs().value(value) else {
        return false;
    };
    if model.signed().types().ty(ty).laid_out_by() != Some(log_record) {
        return false;
    }
    let Some(opened) = model.bodies().sound(Valued::Line(value)) else {
        return false;
    };
    let Form::Op(Operation::Make {
        of: Constructed::Record(record),
        fields,
        ..
    }) = opened.root().form()
    else {
        return false;
    };
    if record != log_record {
        return false;
    }
    let Some((_, kept_source)) = fields.iter().find(|(field, _)| *field == log_kept) else {
        // Default value in `std.store.log` is `memory`.
        return true;
    };
    let FieldSource::Given {
        term: kept_term, ..
    } = kept_source
    else {
        return true;
    };
    let names = model.signed().names();
    let Some(val) = kept_term
        .written(names, model.signed())
        .and_then(|w| w.into_whole().ok())
    else {
        return true;
    };
    let Value::Variant(variant) = val else {
        return false;
    };
    keeping.case(variant.of()) == Some(Keeping::Memory)
}

/// Collects every mid-step cut point for every lifespan whose `cuts` is `Some`.
fn collect_cuts(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    lifespans: &[Lifespan],
) -> BTreeMap<usize, Vec<(Option<CutOf>, Reach)>> {
    let mut out: BTreeMap<usize, Vec<(Option<CutOf>, Reach)>> = BTreeMap::new();
    let effects = &model.model().effects;

    // 1. Machine transition case steps and machine served-op steps.
    let mut transitions: BTreeMap<MachineId, BTreeMap<crate::form::StepLine, Viewed<'_, crate::form::StepParts>>> =
        BTreeMap::new();
    for (line, viewed) in model.bodies().each::<crate::form::StepLine>() {
        transitions
            .entry(viewed.parts().machine)
            .or_default()
            .insert(line, viewed);
    }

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
                if let (Some(nth_case), Some(line)) = (step_ref.step.by.as_case(), &step_ref.step.line)
                    && let Some(body) = transitions
                        .get(&machine_id)
                        .and_then(|map| map.get(&line.step))
                {
                    let mut ended: u32 = 0;
                    for (nth, call) in step_ref.step.calls.iter().enumerate() {
                        let had = ended;
                        for stop in effects.stops(model, *body, ours, call) {
                            ended = had + stop.ended;
                            let mut writes = Reach::NOTHING;
                            for c in &step_ref.step.calls[..nth] {
                                writes.join(c.writes().clone());
                            }
                            writes.join(stop.writes);
                            let ended_top = if stop.within.is_empty() { nth + 1 } else { nth };
                            cuts.push((
                                Some(CutOf::Case {
                                    machine: machine_id,
                                    step: step_ref.id,
                                    case: nth_case,
                                    call: ended - 1,
                                    ended_top,
                                    within: stop.within.into_boxed_slice(),
                                }),
                                writes,
                            ));
                        }
                    }
                } else if let Some(op) = step_ref.step.by.served() {
                    collect_served_cuts(model, op, Some(machine_id), step_ref.serves(), cuts);
                }
            }
        }
    }

    // 2. Lone steps: served ops (on components/folders without a machine) and uncalled `do` effects.
    for lone in model.lone_steps() {
        if let Some(doer) = lone.doer() {
            if lone.is_asked_in_place() || lone.is_promised() {
                continue;
            }
            let Some(idx) = lookup.of_sym(doer.symbol()) else {
                continue;
            };
            if lifespans[idx].kind.cuts.is_none() {
                continue;
            }
            // Only cut effects/methods/definitions that actually have a `do` list.
            let crate::model::EffectCalls::Calls(_) = model.effect_calls(doer) else {
                continue;
            };
            let Some(site) = lone.site() else {
                continue;
            };
            let stops = effects.stops_of_site(model, &site);
            // Skip the final stop if there is only one call (no inner calls to split), wait:
            // "after each call of each step that makes calls, at any depth": include all stops!
            let cuts = out.entry(idx).or_default();
            let given: Vec<(Passed, Place)> = lone
                .given()
                .map(|(passed, place)| (passed, place.clone()))
                .collect();
            let member = lone.member().map(|m| m.of.machine);
            for stop in stops {
                if stop.ended == 0 {
                    continue;
                }
                cuts.push((
                    Some(CutOf::Lone {
                        doer,
                        at: lone.at(),
                        given: given.clone(),
                        member,
                        call: stop.ended - 1,
                    }),
                    stop.writes,
                ));
            }
        } else if let Some(op) = lone.op()
            && !lone.is_promised()
        {
            // Served op with no machine: find its serving rules' lifespan(s).
            for &rule_id in lone.says() {
                let Some(idx) = lookup.of_sym(rule_id.symbol()) else {
                    continue;
                };
                if lifespans[idx].kind.cuts.is_none() {
                    continue;
                }
                let cuts = out.entry(idx).or_default();
                let rule_decl = Declared::<kind::Rule>::of(model, rule_id.symbol());
                collect_served_cuts(model, op, None, std::iter::once(rule_decl), cuts);
            }
        }
    }

    out
}

/// Collects cut points from every call made in the `then` of serving rules for `op`.
fn collect_served_cuts<'m>(
    model: &'m Modelled,
    op: OpId,
    machine: Option<MachineId>,
    rules: impl Iterator<Item = Declared<'m, kind::Rule>>,
    cuts: &mut Vec<(Option<CutOf>, Reach)>,
) {
    let effects = &model.model().effects;
    let signed = model.signed();
    let doer = machine.map_or_else(Place::doer, |m| Place::instance(model, m));
    for rule in rules {
        let rule_id = rule.id();
        let Some(viewed) = model.bodies().view(rule_id) else {
            continue;
        };
        let Ok(opened) = viewed.opened() else {
            continue;
        };
        let parts = &viewed.parts().parts;
        let ours = (opened.terms.owner(), &doer);
        let at = rule.at().unwrap_or_else(|| {
            model
                .signed()
                .names()
                .symbols()
                .at(rule_id)
                .into()
        });
        let (calls, _) = opened.terms.term(parts.then).step_effects(signed);
        for call in calls {
            let Some(site) = Site::of(model, ours, call) else {
                continue;
            };
            for stop in effects.stops_of_site(model, &site) {
                if stop.ended == 0 {
                    continue;
                }
                cuts.push((
                    Some(CutOf::Served {
                        op,
                        machine,
                        rule: rule_id,
                        at,
                        call_at: call.term.at(),
                        call: stop.ended - 1,
                    }),
                    stop.writes,
                ));
            }
        }
    }
}

/// Collects information about every rule of the design and std that may bear on a lifespan end.
fn collect_rules(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
    events: &BTreeSet<VariantId>,
) -> Vec<RuleInfo> {
    let mut out = Vec::new();
    for (rule, viewed) in model.bodies().every::<RuleId>() {
        let parts = &viewed.parts().parts;
        let route = model.bodies().route(viewed);
        let is_held = stood(parts.stands(), |_| true, || true, false);
        if !is_held || viewed.opened().is_err() {
            continue;
        }
        let is_may = route.asked().is_err_and(|not| not.allowed());
        let Some(read) = route.held_depth() else {
            continue;
        };
        let named_events: Vec<VariantId> = parts
            .on
            .iter()
            .filter_map(|taken| taken.occasion.as_event())
            .collect();
        let names_non_lifespan = parts.ops().next().is_some()
            || parts.on.iter().any(|taken| {
                taken
                    .occasion
                    .as_event()
                    .is_none_or(|ev| !events.contains(&ev))
            });
        // A rule on a non-lifespan event or an op is never asked across a lifespan end.
        if names_non_lifespan {
            continue;
        }
        let named = parts.names_steps().then(|| {
            named_events
                .iter()
                .copied()
                .map(Event::Variant)
                .collect::<Vec<_>>()
                .into()
        });
        let Some(over) = held_when(read, named) else {
            continue;
        };
        let is_state = over.is_state();
        let machine = parts.machine();
        let doer = machine.map_or_else(Place::doer, |of| Place::instance(model, of));
        let reads = kept_reads(model, &model.model().effects, viewed, &doer);

        // Check for stated outcomes (`:=` / `:∈`) on a lifespan event rule.
        let mut stated_places = Vec::new();
        if !named_events.is_empty()
            && let Ok(opened) = viewed.opened()
        {
            let then = opened.terms.term(parts.then);
            for (after, _) in then.descendants().into_iter().filter_map(|t| t.outcome()) {
                if let Some((place_ref, _)) = after.place_after()
                    && let Some(place) = Place::of(&place_ref, &doer)
                {
                    stated_places.push((after.at(), place));
                } else {
                    // Fallback: inspect primed places inside `after` (e.g. `store.read(f') := ...`).
                    for p in after.reads().after {
                        if let Some(place) = Place::of(&p, &doer) {
                            stated_places.push((after.at(), place));
                        }
                    }
                }
            }
        }
        let is_start_outcome = !stated_places.is_empty();
        // A `may` rule that is not a start-outcome rule is never asked.
        if is_may && !is_start_outcome {
            continue;
        }
        // A rule that reads no place and names no lifespan event is a law, not asked on ends.
        if named_events.is_empty() && reads.places().is_some_and(BTreeSet::is_empty) {
            continue;
        }
        let reads_one = reads.touches(|read| read.meets(&doer));
        let many = machine.filter(|_| reads_one).and_then(|of| {
            let each = model.machine(of)?.ok()?.collection()?.clone();
            Some((of, each))
        });
        let stands_in = machine
            .and_then(|m| lookup.of_sym(m.symbol()))
            .or_else(|| lookup.of_sym(rule.symbol()));
        out.push(RuleInfo {
            rule,
            stands_in,
            machine,
            is_state,
            is_may,
            is_start_outcome,
            stated_places,
            named_events,
            reads,
            many,
        });
    }
    out
}

/// Whether a rule naming a lifespan event attaches to `lifespan` (index `idx`).
fn rule_attaches(
    info: &RuleInfo,
    idx: usize,
    lifespan: &Lifespan,
    writes_before: &Reach,
) -> bool {
    if info.stands_in == Some(idx) {
        return true;
    }
    if let Some(machine) = info.machine {
        return lifespan.machines.contains(&machine);
    }
    info.reads.meets(&lifespan.holds) || info.reads.meets(writes_before)
}

/// Collects every place of the design that holds a value of a type.
fn collect_holdings(model: &Modelled) -> Vec<Holding> {
    let mut every = Vec::new();
    let symbols = model.signed().names().symbols();
    for var in symbols.design_ids().filter_map(VarId::of) {
        if let Ok(ty) = model.signed().sigs().of(var) {
            let place = Place::at(Root::of(StatePlace::Var(var)), &[]);
            fields_of(model, (&place, *ty), &mut Vec::new(), &mut every);
        }
    }
    for (id, _) in model
        .model()
        .machines
        .modelled(super::machine::Within::Own)
    {
        if let Some(Ok(machine)) = model.machine(id) {
            let doer = machine.doer();
            if let Some(ty) = machine.instance_ty().filter(|_| doer.root().is_instance()) {
                fields_of(model, (&doer, ty), &mut Vec::new(), &mut every);
            }
        }
    }
    every
}

fn fields_of(
    model: &Modelled,
    (place, ty): (&Place, TyId),
    within: &mut Vec<TyId>,
    every: &mut Vec<Holding>,
) {
    let signed = model.signed();
    let ty = signed.types().unrefined(ty);
    if within.contains(&ty) {
        return;
    }
    every.push(Holding {
        place: place.clone(),
    });
    let Some(record) = signed.types().ty(ty).laid_out_by() else {
        return;
    };
    let Some(Ok(fields)) = signed.names().layouts().fields_of(record) else {
        return;
    };
    let fields: Vec<FieldId> = fields.collect();
    within.push(ty);
    for field in fields {
        if let Some(of_field) = field_ty(model, ty, &[field]) {
            fields_of(model, (&place.under(&[field]), of_field), within, every);
        }
    }
    within.pop();
}

/// Decides point 4 for any set of read places across an end step of `lifespan`.
///
/// A rule or refinement is asked where it reads at least one place that the end
/// leaves as it was (`!starts.frame(p)` and not `now`), AND the end or the calls
/// before it (`writes_before ∪ starts`) change what it reads.
fn point_4_asks(reads: &Reach, starts: &Reach, changed: &Reach, clk: &Reach) -> bool {
    let reads_left_as_was = reads.touches(|place| {
        matches!(starts.frame(place), super::machine::Frame::Kept)
            && !clk.touches(|one| one.meets(place))
    });
    reads_left_as_was && reads.meets(changed)
}

/// Builds one [`LifespanEnd`] step, deciding its start-outcome rules, kept rules (point 4),
/// refinements (point 4), and assumed state rules before the step.
fn build_end_step(
    model: &Modelled,
    idx: usize,
    lifespan: &Lifespan,
    cut: Option<CutOf>,
    writes_before: Reach,
    rules: &[RuleInfo],
    holdings: &[Holding],
) -> LifespanEnd {
    let is_cut = cut.is_some();
    let clk = clock(model);
    let mut changed = lifespan.starts.clone();
    changed.join(writes_before.clone());

    // 1. Collect start-outcome rules (`:=` / `:∈`) that apply to this end step.
    let mut says = Vec::new();
    let mut allows = Vec::new();
    let mut stated = Reach::NOTHING;
    let mut read = changed.clone();
    for info in rules {
        if !info.is_start_outcome {
            continue;
        }
        let matches = info
            .named_events
            .iter()
            .any(|ev| lifespan.kind.matches_event(*ev, is_cut));
        if !matches || !rule_attaches(info, idx, lifespan, &writes_before) {
            continue;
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
        if info.reads.places().is_some() {
            read.join(info.reads.clone());
        }
    }

    // 2. Decide which rules are asked across this end step (point 4).
    let mut keeps = Vec::new();
    let cut_member = match &cut {
        Some(CutOf::Case { machine, .. }) => model
            .machine(*machine)
            .and_then(Result::ok)
            .filter(|m| m.collection().is_some())
            .map(|_| *machine),
        Some(CutOf::Lone { member, .. }) => *member,
        Some(CutOf::Served { machine, .. }) => (*machine).filter(|m| {
            model
                .machine(*m)
                .and_then(Result::ok)
                .is_some_and(|m| m.collection().is_some())
        }),
        None => None,
    };

    for info in rules {
        if info.is_start_outcome || info.is_may {
            continue;
        }
        let asked = if !info.named_events.is_empty() {
            // A rule whose occasion names the end (or cut) is always asked there.
            let matches = info
                .named_events
                .iter()
                .any(|ev| lifespan.kind.matches_event(*ev, is_cut));
            matches && rule_attaches(info, idx, lifespan, &writes_before)
        } else {
            // Point 4: reads a place left as it was AND changed by the end or calls before it.
            let mut effective_reads = info.reads.clone();
            if let Some((_, each)) = &info.many {
                effective_reads.add(each.clone());
            }
            point_4_asks(&effective_reads, &lifespan.starts, &changed, &clk)
        };
        if !asked {
            continue;
        }
        if info.reads.places().is_some() {
            read.join(info.reads.clone());
        }
        let many = info.many.as_ref().map(|(of, _)| *of);
        let is_own = many.is_some() && many == cut_member;
        if is_own || many.is_none() || !info.named_events.is_empty() {
            keeps.push(EndKeeps {
                rule: info.rule,
                is_state: info.is_state,
                any: None,
            });
        }
        if many.is_some() && !is_own && info.named_events.is_empty() {
            keeps.push(EndKeeps {
                rule: info.rule,
                is_state: info.is_state,
                any: many,
            });
        }
    }

    // 3. Decide which refinements and record `where`s are asked across this end step (point 4).
    let asks = collect_end_refinements(
        model,
        lifespan,
        &writes_before,
        &changed,
        &stated,
        &clk,
        holdings,
        &mut read,
    );

    // 4. Add reads of the cut's own guard and calls.
    match &cut {
        Some(CutOf::Case { machine, step, .. }) => {
            if let Some(step_ref) = model.step_of(*machine, *step) {
                if step_ref.step.reads.places().is_some() {
                    read.join(step_ref.step.reads.clone());
                }
                read.add(step_ref.machine().state().clone());
            }
        }
        Some(CutOf::Served { rule, .. }) => {
            if let Some(viewed) = model.bodies().view(*rule) {
                let parts = &viewed.parts().parts;
                let terms = said_by(parts);
                let r = model.model().effects.reads(
                    model,
                    viewed,
                    (viewed.built().owner(), &Place::doer()),
                    &terms,
                );
                if r.places().is_some() {
                    read.join(r);
                }
            }
        }
        Some(CutOf::Lone { doer, at, given, .. }) => {
            if let Some(footprint) = model.model().effects.try_signature(Callee::from(*doer)) {
                let args = given
                    .iter()
                    .map(|(p, place)| (*p, Some(place.clone())))
                    .collect();
                let site = Site::given((Callee::from(*doer), *at), Place::doer(), args);
                let r = site.carry(footprint.reads(), false);
                if r.places().is_some() {
                    read.join(r);
                }
            }
        }
        None => {}
    }

    // 5. Gather state rules assumed before this end step (same transitive gather as lone.rs).
    let state_rules = rules.iter().filter(|info| info.is_state && !info.is_may);
    let (told, every): (Vec<_>, Vec<_>) =
        state_rules.partition(|info| info.reads.places().is_some());
    let is_kept = |info: &&RuleInfo| keeps.iter().any(|k| k.rule == info.rule);
    let every = every.into_iter().filter(is_kept);
    let gathered = every.chain(read.gather(told, |info| &info.reads));
    let mut before: Vec<(RuleId, Option<MachineId>)> = gathered
        .map(|info| (info.rule, info.many.as_ref().map(|(of, _)| *of)))
        .collect();
    before.sort_unstable();
    before.dedup();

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

/// Refinements and record `where`s asked across an end step (point 4 + point 5 stated places).
#[expect(
    clippy::too_many_arguments,
    reason = "carries the lifespan end step's reaches and holdings during construction"
)]
fn collect_end_refinements(
    model: &Modelled,
    lifespan: &Lifespan,
    writes_before: &Reach,
    changed: &Reach,
    stated: &Reach,
    clk: &Reach,
    holdings: &[Holding],
    read: &mut Reach,
) -> Vec<(Place, TyId, Ask)> {
    let mut candidate_places: Vec<&Place> = Vec::new();
    for h in holdings {
        if changed.touches(|one| one.meets(&h.place)) {
            candidate_places.push(&h.place);
        }
    }
    if let Some(places) = writes_before.places() {
        for p in places {
            if !candidate_places.contains(&p) {
                candidate_places.push(p);
            }
        }
    }
    let sigs = model.signed().sigs();
    let place_ty = |place: &Place| -> Option<TyId> {
        let machine_ty = place
            .root()
            .machine_instance()
            .and_then(|m| model.machine(m)?.ok()?.instance_ty());
        let root_ty = place.root().ty(sigs, machine_ty)?;
        field_ty(model, root_ty, place.path())
    };
    let all_asked = asked_of_each(model, &candidate_places, None, place_ty);
    let effects = &model.model().effects;
    let mut kept = Vec::new();
    for (place, ty, ask) in all_asked {
        let mut ask_reads = Reach::NOTHING;
        let fields = ask.fields_read();
        if fields.is_empty() {
            ask_reads.add(place.clone());
        } else {
            for field in &fields {
                ask_reads.add(place.under(&[*field]));
            }
        }
        // Also include any external vars read by the refinement predicate itself.
        if let Some(opened) = model.bodies().sound(ask.refine) {
            let ext = effects.reads_of(
                model,
                (opened.terms.owner(), &Place::doer()),
                opened.roots(),
            );
            ask_reads.join(ext);
        }
        let is_stated = stated.meets(&ask_reads);
        if is_stated || point_4_asks(&ask_reads, &lifespan.starts, changed, clk) {
            if ask_reads.places().is_some() {
                read.join(ask_reads);
            }
            kept.push((place, ty, ask));
        }
    }
    kept
}

/// Finds every component or folder living in no lifespan whose steps write a place that outlives
/// memory (point 6): one finding per component or folder.
fn find_unlifespanned_writes(
    model: &Modelled,
    lookup: &LifespanLookup<'_>,
) -> Vec<UnlifespannedWrite> {
    let symbols = model.signed().names().symbols();
    let kept = Kept {
        layer: model,
        attrs: model.applied(),
    };
    let mut seen: BTreeMap<Home, NodeRef> = BTreeMap::new();

    let mut check_writes = |home: Home, writes: &Reach, fallback_at: NodeRef| {
        if seen.contains_key(&home) || lookup.of_home(home).is_some() {
            return;
        }
        if writes_outliving(model, &kept, lookup, writes) {
            let at = match home {
                Home::Component(comp) => symbols.node(comp.symbol()).unwrap_or(fallback_at),
                Home::Folder(_) => fallback_at,
            };
            seen.insert(home, at);
        }
    };

    // 1. Machine steps (design machines only).
    for (machine_id, _) in model
        .model()
        .machines
        .modelled(super::machine::Within::Own)
    {
        if !symbols.is_design(machine_id) {
            continue;
        }
        let Some(Ok(machine)) = model.machine(machine_id) else {
            continue;
        };
        let home = flow::home(model, machine_id);
        for step in machine.steps() {
            if !step.step.writes.is_unread() {
                check_writes(home, &step.step.writes, step.at());
            }
        }
    }

    // 2. Lone steps (uncalled effects/methods/definitions and served ops without machines).
    for lone in model.lone_steps() {
        if lone.is_promised() {
            continue;
        }
        let sym = if let Some(doer) = lone.doer() {
            doer.symbol()
        } else if let Some(&first_rule) = lone.says().first() {
            first_rule.symbol()
        } else {
            continue;
        };
        if !symbols.is_design(sym) {
            continue;
        }
        let home = match symbols.component_of(sym) {
            Some(comp) => Home::Component(comp),
            None => Home::Folder(symbols.module_of(sym)),
        };
        if !lone.writes().is_unread() {
            check_writes(home, lone.writes(), lone.at());
        }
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

/// Whether `writes` writes any place that outlives memory:
/// - a place carrying `via store.kept` (or containing a `store.kept` field),
/// - a `store.file`, `store.dir`, or `store.log` with `kept = disk`, or
/// - a place living in some lifespan.
fn writes_outliving(
    model: &Modelled,
    kept: &Kept<'_, Modelled>,
    lookup: &LifespanLookup<'_>,
    writes: &Reach,
) -> bool {
    let Some(places) = writes.places() else {
        return false;
    };
    let sigs = model.signed().sigs();
    let clock_var = model.vocab().now();
    places.iter().any(|place| {
        if let Some(StatePlace::Var(v)) = place.root().state_place()
            && v == clock_var
        {
            return false;
        }
        if let Some(StatePlace::Store(value)) = place.root().state_place() {
            return !is_memory_log(model, value);
        }
        if kept.is_kept(place) {
            return true;
        }
        // Writing a whole record that contains a `store.kept` field writes that kept field too.
        let ty = place.root().ty(sigs, None).and_then(|root_ty| field_ty(model, root_ty, place.path()));
        if kept.contains_kept(place.clone(), ty) {
            return true;
        }
        // Writing a var that lives in a lifespan from outside any lifespan.
        if let Some(StatePlace::Var(var)) = place.root().state_place()
            && lookup.of_sym(var.symbol()).is_some()
        {
            return true;
        }
        false
    })
}

/// Which places carry `store.kept`.
struct Kept<'a, L: ?Sized> {
    layer: &'a L,
    attrs: &'a Applied,
}

impl<L: HasTerms + ?Sized> Kept<'_, L> {
    /// Whether the declaration `of` carries `store.kept`.
    fn carries(&self, of: Sym) -> bool {
        let kept = self.layer.vocab().kept;
        kept.is_some_and(|kept| self.attrs.carries(Holder::Decl(of), kept))
    }

    /// Whether `place` stands in one that carries `store.kept`, or does itself.
    fn is_kept(&self, place: &Place) -> bool {
        let var = match place.root().state_place() {
            Some(StatePlace::Var(var)) => Some(var.symbol()),
            _ => None,
        };
        let fields = place.path().iter().map(|field| field.symbol());
        var.into_iter().chain(fields).any(|of| self.carries(of))
    }

    /// Whether `place` or any field below it carries `store.kept`.
    fn contains_kept(&self, place: Place, ty: Option<TyId>) -> bool {
        let mut sink = Reach::NOTHING;
        self.unkept(place, ty, &mut sink)
    }

    /// Adds to `out` what a start sets of `place`, of the type `ty`: each part of it
    /// that is not kept, which is the whole of it where none is. Returns whether any part is kept.
    fn unkept(&self, place: Place, ty: Option<TyId>, out: &mut Reach) -> bool {
        let signed = self.layer.signed();
        let record = ty.and_then(|ty| signed.types().ty(ty).laid_out_by());
        let fields = record.and_then(|record| signed.fields(record)?.ok());
        let mut set = Reach::NOTHING;
        let mut keeps = false;
        for (field, ty) in fields.into_iter().flatten() {
            let at = place.under(&[field]);
            // A record that holds itself is an error of its own.
            if at == place {
                continue;
            }
            keeps |= self.carries(field.symbol()) || self.unkept(at, Some(ty), &mut set);
        }
        if keeps {
            out.join(set);
        } else {
            out.add(place);
        }
        keeps
    }
}
