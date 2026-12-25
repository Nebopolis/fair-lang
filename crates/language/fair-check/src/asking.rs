//! The goals the checks ask of one design, before any is decided, for a caller
//! that decides which to ask and when it knows enough.

use std::collections::BTreeMap;
use std::ops::ControlFlow;

use fair_base::{Cited, CitedText};
use fair_lang_base::Span;
use fair_names::standard::StdError;
use fair_prove::{Goal, Prover, ProverLimits};
use fair_syntax::NodeRef;

use crate::any_size::AnySize;
use crate::check::{HoldsDelivered, ModelCheck, ModelFindings, ShownRow};
use crate::cost::CommandCost;
use crate::deliver::Deliver;
use crate::finding::{Findings, OpenItems};
use crate::items::CheckRoles;
use crate::layer::Cx;
use crate::ledger::{Ledger, Row};
use crate::oblige::{Entry, GoalDraft};
use crate::run::{ImpactSelection, Reach};
use crate::suite;

/// What the checks of one design find by themselves, and the goals they ask.
pub struct Asking<'m, D: ?Sized> {
    design: &'m D,
    findings: ModelFindings<'m, D>,
    entries: Vec<Entry<'m>>,
    costs: Vec<CommandCost>,
}

/// What decides each goal of one check alone, so a caller may decide several
/// at once.
pub struct Decider<'m>(Prover<'m>);

/// What became of one goal of a check, by the place of its row.
pub struct Answered<'m>(usize, Row<'m>);

/// One goal the checks ask of a design, which nothing has decided.
#[derive(Debug)]
pub struct AskedGoal<'c, 'm> {
    /// The goal.
    pub goal: &'c Goal<'m>,
    /// The place of its row in the ledger of its design.
    pub row: usize,
    /// The node it is about.
    pub node: NodeRef,
    /// The bytes of that node, in its design's files.
    pub span: Span,
    /// The step it is asked across, or the start it is asked of, in words, where
    /// it is of one.
    pub step: Option<CitedText<Cited>>,
}

impl<'m, D: HoldsDelivered + ?Sized> Asking<'m, D> {
    /// Runs the checks of `design` and decides no goal.
    ///
    /// # Errors
    /// The model's std marks no declaration for a role the checks read, which
    /// the load of std rules out.
    pub fn of(design: &'m D) -> Result<Asking<'m, D>, StdError> {
        let stage = design.delivered();
        let within = stage.interpreted();
        let roles = CheckRoles::find(within.model())?;
        let deliver = Some(Deliver {
            delivered: stage.deliverables(),
        });
        let mut draft = GoalDraft::default();
        let mut findings = Findings::staged(within.model());
        let costs = suite::run(&Cx::of(within, roles), deliver, &mut findings, &mut draft);
        Ok(Asking {
            design,
            findings: ModelFindings::of(design, findings),
            entries: draft.entries,
            costs,
        })
    }

    /// How many rows the ledger of the check has.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.entries.len()
    }

    /// What decides the goals, with work and timeline `limits` for each.
    #[must_use]
    pub fn decider(&self, limits: ProverLimits) -> Decider<'m> {
        let within = self.design.interpreted();
        Decider((Prover::over(within).with_limits(limits)).shown_by(AnySize::over(within)))
    }

    /// What `by` decides of the goal of the ledger's row `nth`, none past the
    /// last row.
    #[must_use]
    pub fn answer(&self, by: &Decider<'m>, nth: usize) -> Option<Answered<'m>> {
        let entry = self.entries.get(nth)?;
        Some(Answered(nth, Row::prove(entry.clone(), &by.0)))
    }

    /// The whole check, with each of `answers` its row. `by` decides each goal
    /// they leave out.
    #[must_use]
    pub fn checked(self, by: &Decider<'m>, answers: Vec<Answered<'m>>) -> ModelCheck<'m, D> {
        let mut answers: BTreeMap<usize, Row<'m>> = (answers.into_iter())
            .map(|Answered(nth, row)| (nth, row))
            .collect();
        let rows = (self.entries.into_iter().enumerate())
            .map(|(nth, entry)| match answers.remove(&nth) {
                Some(row) => row,
                None => Row::prove(entry, &by.0),
            })
            .collect();
        let ledger = Ledger::of(rows);
        let (mut findings, mut open) = (self.findings, OpenItems::default());
        ledger.render(&mut findings.findings, &mut open);
        ModelCheck {
            findings,
            open,
            ledger,
            costs: self.costs,
        }
    }

    /// What the stages and the checks found with no goal decided.
    #[must_use]
    pub const fn findings(&self) -> &ModelFindings<'m, D> {
        &self.findings
    }

    /// Each goal, in the order the checks ask them.
    pub fn goals(&self) -> impl Iterator<Item = AskedGoal<'_, 'm>> {
        self.asked(|_| true)
    }

    /// Each goal that reads what `impact` is of, in that order.
    pub fn reached<'a>(
        &'a self,
        impact: &'a ImpactSelection,
    ) -> impl Iterator<Item = AskedGoal<'a, 'm>> {
        let mut reach = Reach::of(self.design.interpreted().model(), impact);
        self.asked(move |entry| reach.reads(entry))
    }

    fn asked<'a>(
        &'a self,
        mut keep: impl FnMut(&Entry<'m>) -> bool + 'a,
    ) -> impl Iterator<Item = AskedGoal<'a, 'm>> {
        let model = self.design.interpreted().model();
        (self.entries.iter().enumerate())
            .filter(move |(_, entry)| keep(entry))
            .filter_map(move |(row, entry)| {
                let node = entry.meta.about.node;
                let goal = &entry.asked.as_ref().ok()?.goal;
                let step = entry.meta.step.map(|step| step.said_of_machine());
                Some(AskedGoal {
                    goal,
                    row,
                    node,
                    span: model.span(node),
                    step: step.or_else(|| goal.start()),
                })
            })
    }

    /// Decides the goals of the ledger's `rows` in turn, with work and timeline
    /// `limits` for each, until `read` breaks off.
    pub fn decide(
        &self,
        limits: ProverLimits,
        rows: impl IntoIterator<Item = usize>,
        mut read: impl FnMut(&ShownRow<'m, '_, D>) -> ControlFlow<()>,
    ) {
        let within = self.design.interpreted();
        let prover =
            (Prover::profiling(within).with_limits(limits)).shown_by(AnySize::over(within));
        for nth in rows {
            let Some(entry) = self.entries.get(nth) else {
                continue;
            };
            let row = Row::prove(entry.clone(), &prover);
            let shown = ShownRow::of(self.design, &row);
            if read(&shown).is_break() {
                return;
            }
        }
    }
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
    Asking::of(design)?.goals().for_each(read);
    Ok(())
}
