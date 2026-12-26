//! The checks run over a design, or over std's own text.

use std::collections::{BTreeMap, BTreeSet};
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
use crate::ledger::{Ledger, Row};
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
        todo!()
    }

    /// Sets the declarations reachable from edited nodes under semantic impact edges.
    #[must_use]
    pub fn with_affected_syms(mut self, affected_syms: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the declarations that say what they said, and whose goals of their
    /// own rest on others that do not, or share a finding with theirs.
    #[must_use]
    pub fn with_asked_beside(mut self, asked_beside: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the declarations that directly or transitively reflect on the design.
    #[must_use]
    pub fn with_reflecting_syms(mut self, reflecting_syms: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the `CanTake` roots retained for peer-collision or redirected finding shifts.
    #[must_use]
    pub fn with_can_take_roots(mut self, can_take_roots: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the callee rules whose `ForInputs`/`Holds` goals can collide with `CanTake`.
    #[must_use]
    pub fn with_call_rules(mut self, call_rules: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the rules asked of the states a run starts in with rules that changed.
    #[must_use]
    pub fn with_start_rules(mut self, start_rules: BTreeSet<Sym>) -> ImpactSelection {
        todo!()
    }

    /// Sets the source spans whose `FindingPlace` offsets or keys changed.
    #[must_use]
    pub fn with_changed_spans(mut self, changed_spans: BTreeSet<Span>) -> ImpactSelection {
        todo!()
    }
}

/// Internal policy governing which prover goals are retained in [`Drafted::of`].
#[derive(Clone, Copy)]
pub(crate) enum GoalFilter<'a> {
    All,
    Span(&'a dyn Fn(Span) -> bool),
    Selection(&'a GoalSelection),
}

/// Runs the work it is given for each number below a count, in any order and as
/// many at once as it likes, and returns when all have run. A goal reads no
/// other goal's answer, so what a check says is the same whichever it is.
pub type EachBelow = fn(usize, &(dyn Fn(usize) + Sync));

/// The [`EachBelow`] that runs one after another.
pub fn one_by_one(count: usize, one: &(dyn Fn(usize) + Sync)) {
    todo!()
}

/// How the goals of a check are decided.
#[derive(Clone, Copy)]
pub(crate) struct Proving {
    profiled: bool,
    limits: ProverLimits,
    each: EachBelow,
}

impl Proving {
    const fn within(limits: ProverLimits, each: EachBelow) -> Proving {
        todo!()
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
    todo!()
}

/// Runs only the cost check of `design`, skipping the full design check and
/// proof ledger.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn costs<D: HoldsDelivered + ?Sized>(design: &D) -> Result<Vec<CommandCost>, StdError> {
    todo!()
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
    todo!()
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
    todo!()
}

/// What the stages below the checks hold against `design`, found with no check run and no goal
/// asked.
pub fn staged<D: HoldsDelivered + ?Sized>(design: &D) -> ModelFindings<'_, D> {
    todo!()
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
    todo!()
}

fn check_with<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    proving: Proving,
    filter: GoalFilter<'_>,
) -> Result<ModelCheck<'d, D>, StdError> {
    todo!()
}

fn drafted<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    proving: Proving,
    filter: GoalFilter<'_>,
) -> Result<Drafted<'d>, StdError> {
    todo!()
}

/// Runs every check over the own text of the model `within` interprets
/// beside `findings`, proves what they ask, and renders the ledger into
/// findings and open items: a design's, against its `design` deliverables,
/// or std's, with none. What each budgeted command reads comes last.
#[cfg(test)]
pub(crate) fn over<'m>(
    within: &'m Interpreted,
    roles: CheckRoles<'m>,
    design: Option<Deliver<'_>>,
    findings: Findings<'m>,
) -> (Findings<'m>, OpenItems<'m>, Ledger<'m>, Vec<CommandCost>) {
    todo!()
}

/// What the checks of one design found by themselves, with the goals they ask
/// and the row of each that is decided.
struct Drafted<'m> {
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
        todo!()
    }

    /// Decides the goal `nth`, alone.
    fn decide(&self, nth: usize) {
        todo!()
    }

    /// The findings, open items and ledger with every goal decided.
    fn proved(self) -> (Findings<'m>, OpenItems<'m>, Ledger<'m>, Vec<CommandCost>) {
        todo!()
    }
}

pub(crate) fn apply_filter(draft: &mut GoalDraft<'_>, model: &Modelled, filter: GoalFilter<'_>) {
    todo!()
}

fn filter_places_only(draft: &mut GoalDraft<'_>, model: &Modelled, changed_spans: &BTreeSet<Span>) {
    todo!()
}

fn filter_by_impact(draft: &mut GoalDraft<'_>, model: &Modelled, impact: &ImpactSelection) {
    todo!()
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
        todo!()
    }

    /// Whether the goal of `entry` reads what the impact is of. One that is not
    /// asked reads nothing.
    pub(crate) fn reads(&mut self, entry: &Entry<'_>) -> bool {
        todo!()
    }
}

fn collect_entry_nodes(entry: &Entry<'_>, out: &mut Vec<NodeRef>) {
    todo!()
}
