//! What a check is. A check reads a model, and is split by what it may
//! write: a computing check writes findings through a [`Report`], and an
//! asking check writes goals through an [`Asked`](crate::oblige::Asked).

use fair_base::{Cited, CitedText, DeclaredCode, Severity};
use fair_deliver::FindingWords;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Span;
use fair_prove::Ruling;
use fair_syntax::NodeRef;

use crate::at::{FoundAt, PlacesOf};
use crate::awaiting::Awaits;
use crate::cost::CommandCost;
use crate::finding::{Findings, Found, ModelFinding, ModelKey, ModelOpen, OpenItems, Payload};
use crate::ledger::{Became, BecameKind, HeldBy, Ledger, LeftOpen, Outcome, Row};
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
        Report { findings }
    }

    /// Puts what the check computed and `found`, at `node` and about
    /// `subject` there, under the code the variant answers.
    pub(crate) fn say(&mut self, (node, subject): (NodeRef, Subject), found: &impl Found) {
        let code = found.code();
        let key = ModelKey {
            code,
            at: FoundAt::Node(About { node, subject }),
        };
        let payload = Payload::Computed(CitedText::new().then(found));
        let said = ModelFinding::new(code, found.grade(), payload);
        self.findings.put(key, said);
    }

    /// Puts what the check computed and `found` at the byte span `span`,
    /// for file-level findings not attached to a single AST node.
    pub(crate) fn say_at(&mut self, span: Span, found: &impl Found) {
        let code = found.code();
        let key = ModelKey {
            code,
            at: FoundAt::Staged(span),
        };
        let payload = Payload::Computed(CitedText::new().then(found));
        let said = ModelFinding::new(code, found.grade(), payload);
        self.findings.put(key, said);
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
        self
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
        self.interpreted()
    }
}

impl HoldsDelivered for fair_deliver::DeliveredDesign {
    fn delivered(&self) -> &fair_deliver::DeliveredDesign {
        self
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
        ModelFindings { design, findings }
    }

    /// Them, of no design.
    pub(crate) fn into_found(self) -> Findings<'m> {
        self.findings
    }

    /// Each finding, in key order.
    pub fn iter(&self) -> impl Iterator<Item = ShownFinding<'m, '_, D>> {
        let design = self.design;
        (self.findings.iter()).map(move |(key, finding)| ShownFinding {
            design,
            key,
            finding,
        })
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
        &self.costs
    }

    /// Each finding, in key order.
    pub fn findings(&self) -> impl Iterator<Item = ShownFinding<'m, '_, D>> {
        self.findings.iter()
    }

    /// Each open item, in key order.
    pub fn open(&self) -> impl Iterator<Item = ShownOpen<'m, '_, D>> {
        let design = self.findings.design;
        (self.open.iter()).map(move |(key, item)| ShownOpen { design, key, item })
    }

    /// One row for each goal the checks asked or did not ask, in the
    /// order the checks wrote them.
    pub fn rows(&self) -> impl Iterator<Item = ShownRow<'m, '_, D>> {
        let design = self.findings.design;
        (self.ledger.rows().iter()).map(move |row| ShownRow::of(design, row))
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
        self.design
    }

    /// Its code.
    #[must_use]
    pub const fn code(&self) -> &'static DeclaredCode {
        self.key.code
    }

    /// Where it is, and what within it, as `places` places them.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> (Q, Subject<Q>) {
        self.key.at.placed(places)
    }

    /// How much it matters.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.finding.severity()
    }

    /// The bytes it is at in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        self.key.at.span(self.design.interpreted().model())
    }

    /// Its sentence, in its design's names, in the check's words.
    #[must_use]
    pub fn message(&self) -> FindingWords {
        self.finding.message()
    }
}

/// Its key and its parts, not its design.
impl<D: ?Sized> std::fmt::Debug for ShownFinding<'_, '_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (f.debug_struct("ShownFinding").field("key", self.key))
            .field("finding", self.finding)
            .finish_non_exhaustive()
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
        self.design
    }

    /// Its code.
    #[must_use]
    pub const fn code(&self) -> &'static DeclaredCode {
        self.key.code
    }

    /// Where it is, and what within it, as `places` places them.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> (Q, Subject<Q>) {
        self.key.at.placed(places)
    }

    /// What it is shown as waiting on: the first of its waits that is no
    /// decision, else a decision.
    #[must_use]
    pub fn awaits(&self) -> Awaits {
        self.item.awaits()
    }

    /// The bytes it is at in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        self.key.at.span(self.design.interpreted().model())
    }

    /// Its sentence, in its design's names.
    #[must_use]
    pub fn message(&self) -> FindingWords {
        fair_base::said!(&self.item.message())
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
        ShownRow { design, row }
    }

    /// The design its goal was asked of, the one it is placed in.
    #[must_use]
    pub const fn design(&self) -> &'m D {
        self.design
    }

    /// The bytes of the node it is about, its goal's or the call rule that
    /// blocked it, written in its design's files.
    #[must_use]
    pub fn span(&self) -> Span {
        self.design
            .interpreted()
            .model()
            .span(self.row.about().node)
    }

    /// The step the goal is asked across, or the start it is asked of, in words,
    /// where it is of one.
    #[must_use]
    pub fn step(&self) -> Option<CitedText<Cited>> {
        let step = self.row.meta.step.map(|step| step.said_of_machine());
        step.or_else(|| match &self.row.outcome {
            Outcome::Asked { decided, .. } => decided.goal().start(),
            Outcome::Held { start, .. } => start.clone(),
            Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
        })
    }

    /// What became of the goal.
    #[must_use]
    pub fn became(&self) -> Became {
        Became(match &self.row.outcome {
            Outcome::Asked { decided, .. } => BecameKind::Asked(decided.ruling()),
            Outcome::Held { by, .. } => BecameKind::Asked(Ruling::Holds(by.evidence)),
            Outcome::LeftOpen(open) => {
                BecameKind::Asked(open.by.map_or(Ruling::Faulted, Ruling::Undecided))
            }
            Outcome::NotAsked(why) => BecameKind::NotAsked(why.clone()),
        })
    }

    /// What its goal holds by, none where it does not hold.
    #[must_use]
    pub fn holds_by(&self) -> Option<HeldBy> {
        self.row.holds_by()
    }

    /// Why it is not known whether some value meets the contract the goal asks of, none where
    /// that is known or it asks anything else.
    #[must_use]
    pub fn left_open(&self) -> Option<LeftOpen> {
        self.row.left_open()
    }

    /// Profile data collected for this goal when run via [`crate::check_profiled`].
    #[must_use]
    pub fn profile(&self) -> Option<&fair_prove::GoalProfile> {
        let Outcome::Asked { decided, .. } = &self.row.outcome else {
            return None;
        };
        decided.profile()
    }

    /// The prover's verdict sentence for this goal when this check asked it.
    #[must_use]
    pub fn verdict_words(&self) -> Option<CitedText<Cited>> {
        let Outcome::Asked { decided, .. } = &self.row.outcome else {
            return None;
        };
        Some(decided.words())
    }

    /// Where the node it is about is, as `places` places it.
    #[must_use]
    pub fn placed<Q>(&self, places: &mut impl PlacesOf<Q>) -> Q {
        places.node(self.row.about().node)
    }

    /// Why this goal is not shown, broke, stayed undecided, or faulted, without
    /// repeating the verdict label; `None` when it is shown to hold or was not asked.
    #[must_use]
    pub fn explanation(&self) -> Option<CitedText<Cited>> {
        match &self.row.outcome {
            Outcome::Asked { decided, .. } => decided.explanation(),
            Outcome::Held { by, .. } => by.said.clone(),
            Outcome::LeftOpen(open) => open.said.clone(),
            Outcome::NotAsked(_) => None,
        }
    }
}
