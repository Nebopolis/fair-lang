//! The checks run over a design, or over std's own text.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroUsize;
use std::str::FromStr;
use std::sync::OnceLock;

use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Span;
use fair_names::standard::StdError;
use fair_names::symbols::Sym;
use fair_prove::{Prover, ProverLimits};
use fair_sema::model::Modelled;
use fair_sema::model::impact::SpanSet;
use fair_syntax::NodeRef;

use crate::any_size::AnySize;
use crate::check::{HoldsDelivered, ModelCheck, ModelFindings};
use crate::cost::CommandCost;
use crate::deliver::Deliver;
use crate::finding::{Findings, OpenItems};
use crate::items::CheckRoles;
use crate::layer::Cx;
use crate::ledger::{HeldBy, Ledger, Row};
use crate::oblige::{Entry, GoalDraft};
use crate::suite;

/// Typed goal selection used when comparing two designs' findings.
#[derive(Clone, Debug)]
pub enum GoalSelection {
    /// Prove every goal (used on full-check fallbacks).
    All,
    /// Only `ids.tsv` changed (`.fair` text is byte-identical): retain only
    /// goals whose finding place, subject, step, or redirected `CanTake` call
    /// rule lies within these spans. When empty, no checks or prover goals run.
    PlacesOnly(BTreeSet<Span>),
    /// `.fair` files or deliverables changed: retain design-reflecting and
    /// fast-eval goals, goals touching affected symbols or changed spans, and
    /// symmetrically closed `CanTake` collision peers and call rules.
    Impact(ImpactSelection),
}

/// Scoped selection inputs for a `.fair` or deliverable edit.
#[derive(Clone, Debug, Default)]
pub struct ImpactSelection {
    affected_syms: BTreeSet<Sym>,
    asked_beside: BTreeSet<Sym>,
    reflecting_syms: BTreeSet<Sym>,
    can_take_roots: BTreeSet<Sym>,
    call_rules: BTreeSet<Sym>,
    start_rules: BTreeSet<Sym>,
    changed_spans: BTreeSet<Span>,
}

impl ImpactSelection {
    /// Starts an empty scoped selection.
    #[must_use]
    pub fn new() -> ImpactSelection {
        ImpactSelection::default()
    }

    /// Sets the declarations reachable from edited nodes under semantic impact edges.
    #[must_use]
    pub fn with_affected_syms(mut self, affected_syms: BTreeSet<Sym>) -> ImpactSelection {
        self.affected_syms = affected_syms;
        self
    }

    /// Sets the declarations that say what they said, and whose goals of their
    /// own rest on others that do not, or share a finding with theirs.
    #[must_use]
    pub fn with_asked_beside(mut self, asked_beside: BTreeSet<Sym>) -> ImpactSelection {
        self.asked_beside = asked_beside;
        self
    }

    /// Sets the declarations that directly or transitively reflect on the design.
    #[must_use]
    pub fn with_reflecting_syms(mut self, reflecting_syms: BTreeSet<Sym>) -> ImpactSelection {
        self.reflecting_syms = reflecting_syms;
        self
    }

    /// Sets the `CanTake` roots retained for peer-collision or redirected finding shifts.
    #[must_use]
    pub fn with_can_take_roots(mut self, can_take_roots: BTreeSet<Sym>) -> ImpactSelection {
        self.can_take_roots = can_take_roots;
        self
    }

    /// Sets the callee rules whose `ForInputs`/`Holds` goals can collide with `CanTake`.
    #[must_use]
    pub fn with_call_rules(mut self, call_rules: BTreeSet<Sym>) -> ImpactSelection {
        self.call_rules = call_rules;
        self
    }

    /// Sets the rules asked of the states a run starts in with rules that changed.
    #[must_use]
    pub fn with_start_rules(mut self, start_rules: BTreeSet<Sym>) -> ImpactSelection {
        self.start_rules = start_rules;
        self
    }

    /// Sets the source spans whose `FindingPlace` offsets or keys changed.
    #[must_use]
    pub fn with_changed_spans(mut self, changed_spans: BTreeSet<Span>) -> ImpactSelection {
        self.changed_spans = changed_spans;
        self
    }
}

/// One of the parts that the goals of a design's check are decided in, each by a
/// run of its own: the goal at `first`, and each `step` goals later. The parts
/// of one step ask each goal once between them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CheckPart {
    first: usize,
    step: NonZeroUsize,
}

impl CheckPart {
    /// Whether the goal at `turn`, counted from 0, is in it.
    fn holds(self, turn: usize) -> bool {
        turn % self.step == self.first
    }
}

/// Words that name no [`CheckPart`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoSuchPart;

impl fmt::Display for NoSuchPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a part is written `1/4`, the first of four")
    }
}

impl std::error::Error for NoSuchPart {}

impl FromStr for CheckPart {
    type Err = NoSuchPart;

    fn from_str(written: &str) -> Result<CheckPart, NoSuchPart> {
        let (nth, count) = written.split_once('/').ok_or(NoSuchPart)?;
        let number = |word: &str| word.parse::<NonZeroUsize>().map_err(|_| NoSuchPart);
        let (nth, step) = (number(nth)?, number(count)?);
        if nth > step {
            return Err(NoSuchPart);
        }
        Ok(CheckPart {
            first: nth.get() - 1,
            step,
        })
    }
}

/// Internal policy governing which prover goals are retained in [`Drafted::of`].
#[derive(Clone, Copy)]
pub(crate) enum GoalFilter<'a> {
    All,
    Part(CheckPart),
    /// The goals about a node that it keeps.
    About(&'a dyn Fn(NodeRef) -> bool),
    Selection(&'a GoalSelection),
}

/// Runs the work it is given for each number below a count, in any order and as
/// many at once as it likes, and returns when all have run. A goal reads no
/// other goal's answer, so what a check says is the same whichever it is.
pub type EachBelow = fn(usize, &(dyn Fn(usize) + Sync));

/// The [`EachBelow`] that runs one after another.
pub fn one_by_one(count: usize, one: &(dyn Fn(usize) + Sync)) {
    (0..count).for_each(one);
}

/// How the goals of a check are decided.
#[derive(Clone, Copy)]
pub(crate) struct Proving {
    profiled: bool,
    limits: ProverLimits,
    each: EachBelow,
}

impl Proving {
    pub(crate) const fn within(limits: ProverLimits, each: EachBelow) -> Proving {
        Proving {
            profiled: false,
            limits,
            each,
        }
    }
}

/// Shows every diagnostic the stages of `design`'s model hold, runs every
/// check of the language over its [`fair_deliver::DeliveredDesign`], proves
/// what the checks ask, and renders the ledger beside what they found, each
/// against `design`.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check<D: HoldsDelivered + ?Sized>(design: &D) -> Result<ModelCheck<'_, D>, StdError> {
    check_with_limits(design, ProverLimits::defaults(), one_by_one)
}

/// Runs only the cost check of `design`, skipping the full design check and
/// proof ledger.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn costs<D: HoldsDelivered + ?Sized>(design: &D) -> Result<Vec<CommandCost>, StdError> {
    let stage = design.delivered();
    let within = stage.interpreted();
    let roles = CheckRoles::find(within.model())?;
    let mut findings = Findings::default();
    let mut report = crate::check::Report::into(&mut findings);
    let (costs, _) = crate::cost::check(&Cx::of(within, roles), &mut report);
    Ok(costs)
}

/// Runs the checks of `design` with custom prover work and timeline limits,
/// its goals decided by `each`.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check_with_limits<D: HoldsDelivered + ?Sized>(
    design: &D,
    limits: ProverLimits,
    each: EachBelow,
) -> Result<ModelCheck<'_, D>, StdError> {
    check_with(design, Proving::within(limits, each), GoalFilter::All)
}

/// Runs the checks of `design` as [`check_with_limits`] does, and decides the
/// goals of `part` alone. What the checks find with no goal is found in every
/// part, so between them the parts find what the whole check does.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check_part<D: HoldsDelivered + ?Sized>(
    design: &D,
    limits: ProverLimits,
    each: EachBelow,
    part: CheckPart,
) -> Result<ModelCheck<'_, D>, StdError> {
    check_with(
        design,
        Proving::within(limits, each),
        GoalFilter::Part(part),
    )
}

/// Runs the checks of each design of `asked`, all their goals decided by one
/// run of `each`, proving only goals matched by its selection, and gives only
/// the rendered findings without open-item, ledger, or cost tables.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn findings_selected<'d, D: HoldsDelivered + Sync + ?Sized, const N: usize>(
    asked: [(&'d D, &GoalSelection); N],
    each: EachBelow,
) -> [Result<ModelFindings<'d, D>, StdError>; N] {
    let proving = Proving::within(ProverLimits::defaults(), each);
    let drafts = [const { OnceLock::new() }; N];
    let draft = |nth: usize| {
        let (Some((design, selection)), Some(draft)) = (asked.get(nth), drafts.get(nth)) else {
            return;
        };
        draft.get_or_init(|| match selection {
            GoalSelection::PlacesOnly(spans) if spans.is_empty() => Ok(None),
            _ => drafted(*design, proving, GoalFilter::Selection(selection)).map(Some),
        });
    };
    each(N, &draft);
    (0..N).for_each(draft);
    let goals: Vec<(&Drafted<'d>, usize)> = (drafts.iter())
        .filter_map(|draft| draft.get()?.as_ref().ok()?.as_ref())
        .flat_map(|draft| (0..draft.entries.len()).map(move |nth| (draft, nth)))
        .collect();
    each(goals.len(), &|at| {
        if let Some((draft, nth)) = goals.get(at) {
            draft.decide(*nth);
        }
    });
    let mut designs = asked.into_iter().map(|(design, _)| design);
    drafts.map(|draft| {
        let (Some(design), Some(draft)) = (designs.next(), draft.into_inner()) else {
            unreachable!("each design was drafted above")
        };
        let findings = draft?.map_or_else(Findings::default, |draft| draft.proved().0);
        Ok(ModelFindings::of(design, findings))
    })
}

/// What the stages below the checks hold against `design`, found with no check run and no goal
/// asked.
pub fn staged<D: HoldsDelivered + ?Sized>(design: &D) -> ModelFindings<'_, D> {
    let model = design.delivered().interpreted().model();
    ModelFindings::of(design, Findings::staged(model))
}

/// Runs the checks of `design` with per-goal prover profiling enabled and
/// custom prover limits, proving only goals whose source span matches `keep`,
/// decided by `each`.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check_profiled<D: HoldsDelivered + ?Sized>(
    design: &D,
    limits: ProverLimits,
    each: EachBelow,
    keep: impl Fn(Span) -> bool,
) -> Result<ModelCheck<'_, D>, StdError> {
    let proving = Proving {
        profiled: true,
        ..Proving::within(limits, each)
    };
    let model = design.delivered().interpreted().model();
    let about = |node| keep(model.span(node));
    check_with(design, proving, GoalFilter::About(&about))
}

fn check_with<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    proving: Proving,
    filter: GoalFilter<'_>,
) -> Result<ModelCheck<'d, D>, StdError> {
    Ok(drafted(design, proving, filter)?.checked(design, proving.each))
}

fn drafted<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    proving: Proving,
    filter: GoalFilter<'_>,
) -> Result<Drafted<'d>, StdError> {
    let stage = design.delivered();
    let within = stage.interpreted();
    let model: &Modelled = within.model();
    let roles = CheckRoles::find(model)?;
    let deliver = Some(Deliver {
        delivered: stage.deliverables(),
    });
    let staged = Findings::staged(model);
    Ok(Drafted::of(within, roles, deliver, staged, proving, filter))
}

/// Runs every check over std's own text, which `within` interprets, and gives
/// the ledger of the goals they ask about a node that `keep` keeps.
#[cfg(test)]
pub(crate) fn over_std<'m>(
    within: &'m Interpreted,
    roles: CheckRoles<'m>,
    keep: &dyn Fn(NodeRef) -> bool,
) -> Ledger<'m> {
    let proving = Proving::within(ProverLimits::defaults(), one_by_one);
    let (kept, none) = (GoalFilter::About(keep), Findings::default());
    let (_, _, ledger, _) = Drafted::of(within, roles, None, none, proving, kept).proved();
    ledger
}

/// What the checks of one design found by themselves, with the goals they ask
/// and the row of each that is decided.
pub(crate) struct Drafted<'m> {
    findings: Findings<'m>,
    costs: Vec<CommandCost>,
    prover: Prover<'m>,
    entries: Vec<Entry<'m>>,
    rows: Vec<OnceLock<Row<'m>>>,
}

impl<'m> Drafted<'m> {
    fn of(
        within: &'m Interpreted,
        roles: CheckRoles<'m>,
        design: Option<Deliver<'_>>,
        mut findings: Findings<'m>,
        proving: Proving,
        filter: GoalFilter<'_>,
    ) -> Drafted<'m> {
        let mut draft = GoalDraft::default();
        let costs = suite::run(&Cx::of(within, roles), design, &mut findings, &mut draft);
        apply_filter(&mut draft, within.model(), filter);
        Drafted::over(within, proving, (findings, costs), draft.entries)
    }

    /// What was found with the goals `entries`, none of them decided.
    pub(crate) fn over(
        within: &'m Interpreted,
        proving: Proving,
        (findings, costs): (Findings<'m>, Vec<CommandCost>),
        entries: Vec<Entry<'m>>,
    ) -> Drafted<'m> {
        let prover = if proving.profiled {
            Prover::profiling(within)
        } else {
            Prover::over(within)
        };
        Drafted {
            findings,
            costs,
            prover: (prover.with_limits(proving.limits)).shown_by(AnySize::over(within)),
            rows: entries.iter().map(|_| OnceLock::new()).collect(),
            entries,
        }
    }

    /// Takes the goal `nth` to hold `by` this, as an earlier check found it.
    pub(crate) fn stands(&mut self, nth: usize, by: HeldBy) {
        if let (Some(entry), Some(row)) = (self.entries.get(nth), self.rows.get_mut(nth)) {
            *row = OnceLock::from(Row::asked_before(entry.clone(), by));
        }
    }

    /// The check of `design` that they make, each goal decided by `each`.
    pub(crate) fn checked<D: HoldsDelivered + ?Sized>(
        self,
        design: &'m D,
        each: EachBelow,
    ) -> ModelCheck<'m, D> {
        each(self.entries.len(), &|nth| self.decide(nth));
        let (findings, open, ledger, costs) = self.proved();
        ModelCheck {
            findings: ModelFindings::of(design, findings),
            open,
            ledger,
            costs,
        }
    }

    /// Decides the goal `nth`, alone.
    fn decide(&self, nth: usize) {
        if let (Some(entry), Some(row)) = (self.entries.get(nth), self.rows.get(nth)) {
            row.get_or_init(|| Row::prove(entry.clone(), &self.prover));
        }
    }

    /// The findings, open items and ledger with every goal decided.
    fn proved(self) -> (Findings<'m>, OpenItems<'m>, Ledger<'m>, Vec<CommandCost>) {
        let rows = (self.entries.into_iter().zip(self.rows)).map(|(entry, row)| {
            (row.into_inner()).unwrap_or_else(|| Row::prove(entry, &self.prover))
        });
        let ledger = Ledger::of(rows.collect());
        let (mut findings, mut open) = (self.findings, OpenItems::default());
        ledger.render(&mut findings, &mut open);
        (findings, open, ledger, self.costs)
    }
}

pub(crate) fn apply_filter(draft: &mut GoalDraft<'_>, model: &Modelled, filter: GoalFilter<'_>) {
    match filter {
        GoalFilter::All | GoalFilter::Selection(GoalSelection::All) => {}
        GoalFilter::Part(part) => {
            let mut turns = 0..;
            (draft.entries).retain(|_| turns.next().is_some_and(|turn| part.holds(turn)));
        }
        GoalFilter::About(keep) => {
            draft.entries.retain(|entry| keep(entry.meta.about.node));
        }
        GoalFilter::Selection(GoalSelection::PlacesOnly(changed_spans)) => {
            filter_places_only(draft, model, changed_spans);
        }
        GoalFilter::Selection(GoalSelection::Impact(impact)) => {
            filter_by_impact(draft, model, impact);
        }
    }
}

fn filter_places_only(draft: &mut GoalDraft<'_>, model: &Modelled, changed_spans: &BTreeSet<Span>) {
    let span_set = SpanSet::from_spans(changed_spans);
    let symbols = model.signed().names().symbols();
    let mut can_take_hits_cache: BTreeMap<Sym, bool> = BTreeMap::new();
    let mut nodes_buf: Vec<NodeRef> = Vec::new();
    draft.entries.retain(|entry| {
        let Ok(obliged) = &entry.asked else {
            return true;
        };
        if obliged.goal.is_fast_eval() {
            return true;
        }
        collect_entry_nodes(entry, &mut nodes_buf);
        if nodes_buf
            .iter()
            .any(|&node| span_set.contains_start(model.span(node)))
        {
            return true;
        }
        let Some(root) = obliged.goal.can_take_root().map(|decl| decl.sym()) else {
            return false;
        };
        if let Some(&hits) = can_take_hits_cache.get(&root) {
            return hits;
        }
        let hits = model
            .impact_graph()
            .reachable_call_rules(root)
            .into_iter()
            .any(|rule| {
                symbols
                    .node(Sym::from(rule))
                    .is_some_and(|node| span_set.contains_start(model.span(node)))
            });
        can_take_hits_cache.insert(root, hits);
        hits
    });
}

fn filter_by_impact(draft: &mut GoalDraft<'_>, model: &Modelled, impact: &ImpactSelection) {
    let mut reach = Reach::of(model, impact);
    draft.entries.retain(|entry| {
        let is_quick = (entry.asked.as_ref()).map_or(true, |obliged| obliged.goal.is_fast_eval());
        is_quick || reach.reads(entry)
    });
}

/// Which goals an impact reaches.
pub(crate) struct Reach<'a> {
    model: &'a Modelled,
    impact: &'a ImpactSelection,
    spans: SpanSet,
    nodes: Vec<NodeRef>,
}

impl<'a> Reach<'a> {
    pub(crate) fn of(model: &'a Modelled, impact: &'a ImpactSelection) -> Reach<'a> {
        Reach {
            model,
            impact,
            spans: SpanSet::from_spans(&impact.changed_spans),
            nodes: Vec::new(),
        }
    }

    /// Whether the goal of `entry` reads what the impact is of. One that is not
    /// asked reads nothing.
    pub(crate) fn reads(&mut self, entry: &Entry<'_>) -> bool {
        let impact = self.impact;
        let Ok(obliged) = &entry.asked else {
            return false;
        };
        if let Some(root) = obliged.goal.can_take_root()
            && impact.can_take_roots.contains(&root.sym())
        {
            return true;
        }
        // A goal across a step reads the step's own machine, and its finding names it.
        let is_own = entry.meta.step.is_none();
        let hits_sym = |sym: Sym| {
            impact.reflecting_syms.contains(&sym)
                || impact.affected_syms.contains(&sym)
                || impact.call_rules.contains(&sym)
                || (is_own && impact.asked_beside.contains(&sym))
        };
        let mut direct = obliged.goal.direct_decls().into_iter().flatten();
        if direct.any(|decl| hits_sym(decl.sym())) {
            return true;
        }
        if let Some(rule) = obliged.goal.rule_at_start()
            && impact.start_rules.contains(&rule.sym())
        {
            return true;
        }
        if let Some(step) = entry.meta.step {
            let machine = step.machine().declared().sym();
            if impact.reflecting_syms.contains(&machine) || impact.affected_syms.contains(&machine)
            {
                return true;
            }
        }
        let graph = self.model.impact_graph();
        collect_entry_nodes(entry, &mut self.nodes);
        self.nodes.iter().any(|&node| {
            let span = self.model.span(node);
            self.spans.contains_start(span)
                || graph.sym_around(span).is_some_and(hits_sym)
                || graph
                    .flow_line_targets_around(span)
                    .iter()
                    .copied()
                    .any(hits_sym)
        })
    }
}

fn collect_entry_nodes(entry: &Entry<'_>, out: &mut Vec<NodeRef>) {
    out.clear();
    out.push(entry.meta.about.node);
    entry.meta.about.subject.push_nodes(out);
    if let Some(step) = entry.meta.step {
        out.push(step.at());
    }
}
