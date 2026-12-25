//! What a check is. A check reads a model, and is split by what it may
//! write: a computing check writes findings through a [`Report`], and an
//! asking check writes goals through an [`Asked`](crate::oblige::Asked).

use fair_base::{Cited, CitedText, DeclaredCode, NodePath, Severity};
use fair_deliver::FindingWords;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Span;
use fair_syntax::NodeRef;

use crate::at::{FoundAt, PlacesOf};
use crate::awaiting::Awaits;
use crate::cost::CommandCost;
use crate::finding::{Findings, Found, ModelFinding, ModelKey, ModelOpen, OpenItems, Payload};
use crate::ledger::{Became, BecameKind, Ledger, Outcome, Row};
use crate::oblige::About;
use crate::within::Subject;

/// The sink a computing check is handed: it puts each finding the check
/// computes under the code its value answers.
#[derive(Debug)]
pub(crate) struct Report<'a, 'm> {
    findings: &'a mut Findings<'m>,
}

impl<'a, 'm> Report<'a, 'm> {
    /// The sink that puts findings into `findings`.
    pub(crate) fn into(findings: &'a mut Findings<'m>) -> Report<'a, 'm> {
        todo!()
    }

    /// Puts what the check computed and `found`, at `node` and about
    /// `subject` there, under the code the variant answers.
    pub(crate) fn say(&mut self, (node, subject): (NodeRef, Subject), found: &impl Found) {
        todo!()
    }

    /// Puts what the check computed and `found` at the byte span `span`,
    /// for file-level findings not attached to a single AST node.
    pub(crate) fn say_at(&mut self, span: Span, found: &impl Found) {
        todo!()
    }
}

/// What the checks run over: a design that holds its interpretation. Each
/// finding, open item and row of a check borrows the design it was found in
/// and is shown and placed against it alone.
pub trait HoldsModel {
    /// The design's model through every stage, with std's natives and the
    /// design's deliverables.
    fn interpreted(&self) -> &Interpreted;
}

/// An interpretation holds itself.
impl HoldsModel for Interpreted {
    fn interpreted(&self) -> &Interpreted {
        todo!()
    }
}

/// What [`crate::check`] runs over: a design that holds its post-modelling
/// [`fair_deliver::DeliveredDesign`], so checks read the interpretation,
/// deliverables and selections through one owner.
pub trait HoldsDelivered: HoldsModel {
    /// The design's post-modelling stage.
    fn delivered(&self) -> &fair_deliver::DeliveredDesign;
}

impl HoldsModel for fair_deliver::DeliveredDesign {
    fn interpreted(&self) -> &Interpreted {
        todo!()
    }
}

impl HoldsDelivered for fair_deliver::DeliveredDesign {
    fn delivered(&self) -> &fair_deliver::DeliveredDesign {
        todo!()
    }
}

/// The findings of one design, which they borrow: each is shown against
/// that design alone, so none can be shown or placed with another's names
/// or places.
pub struct ModelFindings<'m, D: ?Sized> {
    design: &'m D,
    findings: Findings<'m>,
}

impl<'m, D: HoldsModel + ?Sized> ModelFindings<'m, D> {
    /// `findings`, found of `design`.
    pub(crate) const fn of(design: &'m D, findings: Findings<'m>) -> ModelFindings<'m, D> {
        todo!()
    }

    /// Each finding, in key order.
    pub fn iter(&self) -> impl Iterator<Item = ShownFinding<'m, '_, D>> {
        todo!()
    }
}

/// What the checks give for one design, which it borrows: its findings,
/// its open items and its ledger, each shown against that design alone.
pub struct ModelCheck<'m, D: ?Sized> {
    pub(crate) findings: ModelFindings<'m, D>,
    pub(crate) open: OpenItems<'m>,
    pub(crate) ledger: Ledger<'m>,
    pub(crate) costs: Vec<CommandCost>,
}

impl<'m, D: HoldsModel + ?Sized> ModelCheck<'m, D> {
    /// What each command `via cost.budget` reads, as the cost check weighs it.
    #[must_use]
    pub fn costs(&self) -> &[CommandCost] {
        todo!()
    }

    /// Each finding, in key order.
    pub fn findings(&self) -> impl Iterator<Item = ShownFinding<'m, '_, D>> {
        todo!()
    }

    /// Each open item, in key order.
    pub fn open(&self) -> impl Iterator<Item = ShownOpen<'m, '_, D>> {
        todo!()
    }

    /// One row for each goal the checks asked or did not ask, in the
    /// order the checks wrote them.
    pub fn rows(&self) -> impl Iterator<Item = ShownRow<'m, '_, D>> {
        todo!()
    }
}

/// A finding of one design's check, shown against that design.
pub struct ShownFinding<'m, 'c, D: ?Sized> {
    design: &'m D,
    key: &'c ModelKey,
    finding: &'c ModelFinding<'m>,
}

impl<'m, D: HoldsModel + ?Sized> ShownFinding<'m, '_, D> {
    /// The design it was found in, the one it is placed in.
    #[must_use]
    pub const fn design(&self) -> &'m D {
        todo!()
    }

    /// Its code.
    #[must_use]
    pub const fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    /// Where it is, and what within it, as `places` places them.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> (Q, Subject<Q>) {
        todo!()
    }

    /// How much it matters.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        todo!()
    }

    /// The bytes it is at in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        todo!()
    }

    /// Its sentence, in its design's names, in the check's words.
    #[must_use]
    pub fn message(&self) -> FindingWords {
        todo!()
    }
}

/// Its key and its parts, not its design.
impl<D: ?Sized> std::fmt::Debug for ShownFinding<'_, '_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// An open item of one design's check, shown against that design.
pub struct ShownOpen<'m, 'c, D: ?Sized> {
    design: &'m D,
    key: &'c ModelKey,
    item: &'c ModelOpen<'m>,
}

impl<'m, D: HoldsModel + ?Sized> ShownOpen<'m, '_, D> {
    /// The design it was found in, the one it is placed in.
    #[must_use]
    pub const fn design(&self) -> &'m D {
        todo!()
    }

    /// Its code.
    #[must_use]
    pub const fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    /// Where it is, and what within it, as `places` places them.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> (Q, Subject<Q>) {
        todo!()
    }

    /// What it is shown as waiting on: the first of its waits that is no
    /// decision, else a decision.
    #[must_use]
    pub fn awaits(&self) -> Awaits {
        todo!()
    }

    /// The bytes it is at in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        todo!()
    }

    /// Its sentence, in its design's names.
    #[must_use]
    pub fn message(&self) -> FindingWords {
        todo!()
    }
}

/// A row of one design's ledger, read against that design.
pub struct ShownRow<'m, 'c, D: ?Sized> {
    design: &'m D,
    row: &'c Row<'m>,
}

impl<'m, 'c, D: HoldsModel + ?Sized> ShownRow<'m, 'c, D> {
    /// `row`, a row of the ledger of `design`.
    pub(crate) const fn of(design: &'m D, row: &'c Row<'m>) -> ShownRow<'m, 'c, D> {
        todo!()
    }

    /// The design its goal was asked of, the one it is placed in.
    #[must_use]
    pub const fn design(&self) -> &'m D {
        todo!()
    }

    /// The bytes of the node it is about, its goal's or the call rule that
    /// blocked it, written in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        todo!()
    }

    /// The step the goal is asked across, or the start it is asked of, in words,
    /// where it is of one.
    #[must_use]
    pub fn step(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// What became of the goal.
    #[must_use]
    pub fn became(&self) -> Became {
        todo!()
    }

    /// The laws and assumed rules a proof of its goal used.
    #[must_use]
    pub fn laws(&self) -> Vec<NodePath> {
        todo!()
    }

    /// The rules by assumption a proof of its goal used.
    #[must_use]
    pub fn assumed(&self) -> Vec<NodePath> {
        todo!()
    }

    /// Profile data collected for this goal when run via [`crate::check_profiled`].
    #[must_use]
    pub fn profile(&self) -> Option<&fair_prove::GoalProfile> {
        todo!()
    }

    /// The prover's verdict sentence for this goal when it was asked.
    #[must_use]
    pub fn verdict_words(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// Where the node it is about is, as `places` places it.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> Q {
        todo!()
    }

    /// Why this goal is not shown, broke, stayed undecided, or faulted, without
    /// repeating the verdict label; `None` when it is shown to hold or was not asked.
    #[must_use]
    pub fn explanation(&self) -> Option<CitedText<Cited>> {
        todo!()
    }
}
