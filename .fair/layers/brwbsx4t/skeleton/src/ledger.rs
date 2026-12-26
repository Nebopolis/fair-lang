//! The ledger: one row for each goal a check wrote, with what became of it.
//! Only proving a draft makes a ledger, and rendering it is the only way a
//! row becomes a finding or an open item.

use std::fmt;

use fair_base::{CitedText, NodePath};
use fair_prove::{BlockerKind, Decided, Decision, EvidenceKind, Prover, Ruling};
use fair_sema::route::NotAsked;

use crate::at::FoundAt;
use crate::codes::{CheckerCode, StepsCode};
use crate::finding::{Findings, ModelFinding, ModelKey, ModelOpen, OpenItems, OpenWhy, Payload};
use crate::oblige::{About, Breaks, Entry, GoalMeta, Obliged};
use crate::skipped::{Skip, Skipped};

/// What became of one goal a check wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "most goals are asked, and a goal names its body by where it is written"
)]
pub(crate) enum Outcome<'m> {
    /// It was asked, with what the prover decided.
    Asked {
        /// What the prover decided of the goal.
        decided: Decided<'m>,
        /// What a break is reported with.
        breaks: Breaks,
    },
    /// It was not asked.
    NotAsked(Skip),
}

impl fmt::Display for Became {
    /// `holds`, `not shown`, `breaks`, `undecided` or `faulted`, or `not asked:` and why:
    /// the one statement of what became of a goal in words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The closed outcome of a ledger row, replacing parallel optional descriptors with one exhaustive
/// state machine.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RowOutcome {
    /// Asked and holds, on this kind of evidence.
    Holds(EvidenceKind),
    /// Asked and breaks.
    Breaks,
    /// Asked and left undecided by this kind of blocker.
    Undecided(BlockerKind),
    /// Asked, but the checker faulted.
    Faulted,
    /// A `by assumption` rule not asked of the prover.
    Assumed,
    /// A rule that says what a function with no body, an effect or an op does, which every goal
    /// over its call takes as given and the code alone can show.
    OfCall,
    /// Not asked, as it rests on an error, requires nothing, or nothing reads it.
    NotAsked,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum BecameKind {
    /// It was asked, and the prover ruled this.
    Asked(Ruling),
    /// It was not asked, for this.
    NotAsked(Skip),
}

/// What became of a goal, as its row answers it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Became(pub(crate) BecameKind);

impl Became {
    /// The closed outcome of this ledger row.
    #[must_use]
    pub const fn outcome(&self) -> RowOutcome {
        todo!()
    }

    /// Whether this goal is a `by assumption` rule not asked of the prover.
    #[must_use]
    pub const fn is_assumption(&self) -> bool {
        todo!()
    }
}

/// One row of the ledger: a goal a check wrote, and what became of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Row<'m> {
    pub(crate) meta: GoalMeta<'m>,
    pub(crate) outcome: Outcome<'m>,
}

impl Row<'_> {
    /// What its finding, open item and explained row are about: the one
    /// call rule an undecided goal over a step's calls is not decided on,
    /// else the goal's own node and subject.
    pub(crate) fn about(&self) -> About {
        todo!()
    }

    /// The code its goal is not decided under: that of the kind of the
    /// check that asked it.
    #[cfg(test)]
    pub(crate) const fn asked_under(&self) -> &'static fair_base::DeclaredCode {
        todo!()
    }
}

/// One row for each goal the checks wrote, in the order they wrote them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Ledger<'m> {
    rows: Vec<Row<'m>>,
}

impl<'m> Ledger<'m> {
    /// The ledger of `rows`, one for each goal of a draft.
    pub(crate) const fn of(rows: Vec<Row<'m>>) -> Ledger<'m> {
        todo!()
    }

    /// Every row.
    #[must_use]
    pub(crate) fn rows(&self) -> &[Row<'m>] {
        todo!()
    }

    /// The findings and open items the rows give: a goal that breaks is a
    /// finding, one not decided is a finding and an open item, and one not
    /// asked is an open item where it owes evidence, and a finding where an
    /// error keeps it from being asked. A proof that rests on
    /// a law of the design whose own goal does not hold is an open item.
    pub(crate) fn render(&self, findings: &mut Findings<'m>, open: &mut OpenItems<'m>) {
        todo!()
    }
}

impl<'m> Row<'m> {
    /// The row of `entry`, its goal decided by `prover`.
    pub(crate) fn prove(entry: Entry<'m>, prover: &Prover<'m>) -> Row<'m> {
        todo!()
    }

    /// What became of it.
    #[cfg(test)]
    pub(crate) const fn outcome(&self) -> &Outcome<'m> {
        todo!()
    }

    /// The law of the design this row asks, where its goal does not hold.
    fn unproved_law(&self) -> Option<NodePath> {
        todo!()
    }

    /// What the row gives: from what was decided where it was asked, or
    /// from why it was not.
    fn render(&self, findings: &mut Findings<'m>, open: &mut OpenItems<'m>, unproved: &[NodePath]) {
        todo!()
    }
}

impl RowOutcome {
    /// Whether the rest of the design shows the goal at every value.
    #[must_use]
    pub const fn is_shown(self) -> bool {
        todo!()
    }
}

/// The code a rule that `ruling` holds without showing it in full is shown
/// under: a law the design states of an op with no body, by whether the
/// search found no contradiction or did not decide, and a rule checked up to
/// a size.
const fn stated_code(ruling: Ruling) -> Option<StepsCode> {
    todo!()
}

#[cfg(test)]
mod tests {
    use crate::codes::AttrsCode;
    use fair_base::{DeclaredCode, Severity};
    use fair_lang_base::{FileId, Message, Reported, error_code};
    use fair_syntax::{Language, NodeRef, RuleDecl};
    use fair_types::codes::TypesCode;

    use super::{Outcome, Row, Skip};
    use crate::at::FoundAt;
    use crate::finding::{Findings, ModelFinding, ModelKey, OpenItems, Payload};
    use crate::oblige::{About, GoalMeta};
    use crate::within::Subject;

    /// What a break of a rule graded `grade` weighs, as a design writes it.
    fn weight(grade: &str) -> Option<fair_base::Severity> {
        todo!()
    }

    const UNDECIDED: &DeclaredCode = AttrsCode::Undecided.declared();

    /// The nodes of `count` consts of one file.
    fn nodes(count: usize) -> Vec<NodeRef> {
        todo!()
    }

    fn about(node: NodeRef) -> About {
        todo!()
    }

    #[test]
    fn a_goal_not_asked_for_an_error_is_undecided_where_it_is_about() {
        todo!()
    }

    #[test]
    fn findings_with_one_key_are_one_that_keeps_what_each_found() {
        todo!()
    }
}
