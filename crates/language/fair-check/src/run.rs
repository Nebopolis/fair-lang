//! The checks run over a design, or over std's own text.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Span;
use fair_names::standard::StdError;
use fair_names::symbols::Sym;
use fair_prove::{Goal, Prover, ProverLimits};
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
use crate::ledger::Ledger;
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
    reflecting_syms: BTreeSet<Sym>,
    can_take_roots: BTreeSet<Sym>,
    call_rules: BTreeSet<Sym>,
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

    /// Sets the source spans whose `FindingPlace` offsets or keys changed.
    #[must_use]
    pub fn with_changed_spans(mut self, changed_spans: BTreeSet<Span>) -> ImpactSelection {
        self.changed_spans = changed_spans;
        self
    }
}

/// Internal policy governing which prover goals are retained in [`over_with`].
#[derive(Clone, Copy)]
enum GoalFilter<'a> {
    All,
    Span(&'a dyn Fn(Span) -> bool),
    Selection(&'a GoalSelection),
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
    check_with(design, false, ProverLimits::defaults(), GoalFilter::All)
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

/// One goal the checks ask of a design, which nothing has decided.
#[derive(Debug)]
pub struct AskedGoal<'c, 'm> {
    /// The goal.
    pub goal: &'c Goal<'m>,
    /// The place of its row in the ledger of its design.
    pub row: usize,
    /// The bytes of the node it is about, in its design's files.
    pub span: Span,
    /// The step it is asked across, in words, where it is a step goal.
    pub step: Option<CitedText<Cited>>,
}

/// Hands `read` each goal the checks ask of `design`, in the order they ask
/// them, and decides none.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn goals<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    read: &mut dyn FnMut(AskedGoal<'_, 'd>),
) -> Result<(), StdError> {
    let stage = design.delivered();
    let within = stage.interpreted();
    let model: &Modelled = within.model();
    let roles = CheckRoles::find(model)?;
    let deliver = Some(Deliver {
        delivered: stage.deliverables(),
    });
    let mut draft = GoalDraft::default();
    let mut findings = Findings::default();
    suite::run(&Cx::of(within, roles), deliver, &mut findings, &mut draft);
    for (row, Entry { meta, asked }) in draft.entries.iter().enumerate() {
        if let Ok(obliged) = asked {
            read(AskedGoal {
                goal: &obliged.goal,
                row,
                span: model.span(meta.about.node),
                step: meta.step.map(|step| step.said_of_machine()),
            });
        }
    }
    Ok(())
}

/// Runs the checks of `design` with custom prover work and timeline limits.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check_with_limits<D: HoldsDelivered + ?Sized>(
    design: &D,
    limits: ProverLimits,
) -> Result<ModelCheck<'_, D>, StdError> {
    check_with(design, false, limits, GoalFilter::All)
}

/// Runs the checks of `design`, proving only goals matched by `selection`, and
/// returns only the rendered findings without open-item, ledger, or cost tables.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn findings_selected<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    selection: &GoalSelection,
) -> Result<ModelFindings<'d, D>, StdError> {
    let filter = match selection {
        GoalSelection::All => GoalFilter::All,
        GoalSelection::PlacesOnly(_) | GoalSelection::Impact(_) => GoalFilter::Selection(selection),
    };
    let (findings, _, _, _) = run_check(design, false, ProverLimits::defaults(), filter)?;
    Ok(ModelFindings::of(design, findings))
}

/// Runs the checks of `design` with per-goal prover profiling enabled and
/// custom prover limits, proving only goals whose source span matches `keep`.
///
/// # Errors
/// The model's std marks no declaration for a role the checks read, which
/// the load of std rules out.
pub fn check_profiled<D: HoldsDelivered + ?Sized>(
    design: &D,
    limits: ProverLimits,
    keep: impl Fn(Span) -> bool,
) -> Result<ModelCheck<'_, D>, StdError> {
    check_with(design, true, limits, GoalFilter::Span(&keep))
}

fn check_with<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    profiling: bool,
    limits: ProverLimits,
    filter: GoalFilter<'_>,
) -> Result<ModelCheck<'d, D>, StdError> {
    let (findings, open, ledger, costs) = run_check(design, profiling, limits, filter)?;
    Ok(ModelCheck {
        findings: ModelFindings::of(design, findings),
        open,
        ledger,
        costs,
    })
}

fn run_check<'d, D: HoldsDelivered + ?Sized>(
    design: &'d D,
    profiling: bool,
    limits: ProverLimits,
    filter: GoalFilter<'_>,
) -> Result<(Findings<'d>, OpenItems<'d>, Ledger<'d>, Vec<CommandCost>), StdError> {
    if matches!(
        filter,
        GoalFilter::Selection(GoalSelection::PlacesOnly(changed_spans))
            if changed_spans.is_empty()
    ) {
        return Ok((
            Findings::default(),
            OpenItems::default(),
            Ledger::default(),
            Vec::new(),
        ));
    }
    let stage = design.delivered();
    let within = stage.interpreted();
    let model: &Modelled = within.model();
    let roles = CheckRoles::find(model)?;
    let deliver = Some(Deliver {
        delivered: stage.deliverables(),
    });
    let staged = Findings::staged(model);
    Ok(over_with(
        within, roles, deliver, staged, profiling, limits, filter,
    ))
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
    over_with(
        within,
        roles,
        design,
        findings,
        false,
        ProverLimits::defaults(),
        GoalFilter::All,
    )
}

fn over_with<'m>(
    within: &'m Interpreted,
    roles: CheckRoles<'m>,
    design: Option<Deliver<'_>>,
    mut findings: Findings<'m>,
    profiling: bool,
    limits: ProverLimits,
    filter: GoalFilter<'_>,
) -> (Findings<'m>, OpenItems<'m>, Ledger<'m>, Vec<CommandCost>) {
    let mut draft = GoalDraft::default();
    let costs = suite::run(&Cx::of(within, roles), design, &mut findings, &mut draft);
    apply_filter(&mut draft, within.model(), filter);
    let prover = if profiling {
        Prover::profiling(within)
    } else {
        Prover::over(within)
    };
    let prover = (prover.with_limits(limits)).shown_by(AnySize::over(within));
    let ledger = Ledger::prove(draft, &prover);
    let mut open = OpenItems::default();
    ledger.render(&mut findings, &mut open);
    (findings, open, ledger, costs)
}

fn apply_filter(draft: &mut GoalDraft<'_>, model: &Modelled, filter: GoalFilter<'_>) {
    match filter {
        GoalFilter::All | GoalFilter::Selection(GoalSelection::All) => {}
        GoalFilter::Span(keep) => {
            draft
                .entries
                .retain(|entry| keep(model.span(entry.meta.about.node)));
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
    let graph = model.impact_graph();
    let span_set = SpanSet::from_spans(&impact.changed_spans);
    let mut nodes_buf: Vec<NodeRef> = Vec::new();
    draft.entries.retain(|entry| {
        let Ok(obliged) = &entry.asked else {
            return true;
        };
        if obliged.goal.is_fast_eval() {
            return true;
        }
        if let Some(root) = obliged.goal.can_take_root()
            && impact.can_take_roots.contains(&root.sym())
        {
            return true;
        }
        if obliged
            .goal
            .direct_decls()
            .into_iter()
            .flatten()
            .any(|decl| {
                let sym = decl.sym();
                impact.reflecting_syms.contains(&sym)
                    || impact.affected_syms.contains(&sym)
                    || impact.call_rules.contains(&sym)
            })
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
        collect_entry_nodes(entry, &mut nodes_buf);
        let hits_sym = |sym: Sym| {
            impact.reflecting_syms.contains(&sym)
                || impact.affected_syms.contains(&sym)
                || impact.call_rules.contains(&sym)
        };
        nodes_buf.iter().any(|&node| {
            let span = model.span(node);
            span_set.contains_start(span)
                || graph.sym_around(span).is_some_and(hits_sym)
                || graph
                    .flow_line_targets_around(span)
                    .iter()
                    .copied()
                    .any(hits_sym)
        })
    });
}

fn collect_entry_nodes(entry: &Entry<'_>, out: &mut Vec<NodeRef>) {
    out.clear();
    out.push(entry.meta.about.node);
    entry.meta.about.subject.push_nodes(out);
    if let Some(step) = entry.meta.step {
        out.push(step.at());
    }
}
