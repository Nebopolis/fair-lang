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
use crate::oblige::{About, Breaks, Entry, GoalDraft, GoalMeta, Obliged};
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
        match &self.0 {
            BecameKind::Asked(ruling) => write!(f, "{ruling}"),
            BecameKind::NotAsked(why) => write!(f, "not asked: {why}"),
        }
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
        match &self.0 {
            BecameKind::Asked(Ruling::Holds(evidence)) => RowOutcome::Holds(*evidence),
            BecameKind::Asked(Ruling::Breaks) => RowOutcome::Breaks,
            BecameKind::Asked(Ruling::Undecided(blocker)) => RowOutcome::Undecided(*blocker),
            BecameKind::Asked(Ruling::Faulted) => RowOutcome::Faulted,
            BecameKind::NotAsked(Skip(Skipped::Unasked(NotAsked::Assumed))) => RowOutcome::Assumed,
            BecameKind::NotAsked(Skip(Skipped::Contract | Skipped::OfCall)) => RowOutcome::OfCall,
            BecameKind::NotAsked(_) => RowOutcome::NotAsked,
        }
    }

    /// Whether this goal is a `by assumption` rule not asked of the prover.
    #[must_use]
    pub const fn is_assumption(&self) -> bool {
        matches!(self.outcome(), RowOutcome::Assumed)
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
        let call = match &self.outcome {
            Outcome::Asked { decided, .. } => {
                decided.undecided_call().and_then(|rule| rule.at_design())
            }
            Outcome::NotAsked(_) => None,
        };
        match call {
            Some(node) => About {
                node,
                subject: self.meta.about.subject.clone(),
            },
            None => self.meta.about.clone(),
        }
    }

    /// The code its goal is not decided under: that of the kind of the
    /// check that asked it.
    #[cfg(test)]
    pub(crate) const fn asked_under(&self) -> &'static fair_base::DeclaredCode {
        self.meta.undecided
    }
}

/// One row for each goal the checks wrote, in the order they wrote them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Ledger<'m> {
    rows: Vec<Row<'m>>,
}

impl<'m> Ledger<'m> {
    /// Proves `draft`: each goal it holds becomes one row, asked or not,
    /// each decided alone.
    pub(crate) fn prove(draft: GoalDraft<'m>, prover: &Prover<'m>) -> Ledger<'m> {
        let rows = draft.entries.into_iter();
        Ledger::of(rows.map(|entry| Row::prove(entry, prover)).collect())
    }

    /// The ledger of `rows`, one for each goal the checks wrote, in order.
    pub(crate) const fn of(rows: Vec<Row<'m>>) -> Ledger<'m> {
        Ledger { rows }
    }

    /// Every row.
    #[must_use]
    pub(crate) fn rows(&self) -> &[Row<'m>] {
        &self.rows
    }

    /// The findings and open items the rows give: a goal that breaks is a
    /// finding, one not decided is a finding and an open item, and one not
    /// asked is an open item where it owes evidence, and a finding where an
    /// error keeps it from being asked. A proof that rests on
    /// a law of the design whose own goal does not hold is an open item.
    pub(crate) fn render(&self, findings: &mut Findings<'m>, open: &mut OpenItems<'m>) {
        let unproved: Vec<NodePath> = (self.rows.iter()).filter_map(Row::unproved_law).collect();
        for row in &self.rows {
            row.render(findings, open, &unproved);
        }
    }
}

impl<'m> Row<'m> {
    /// The row of `entry`, its goal decided by `prover`.
    pub(crate) fn prove(entry: Entry<'m>, prover: &Prover<'m>) -> Row<'m> {
        // A goal that rests on a part that failed is not asked, and its row says why.
        let outcome = match entry.asked {
            Ok(Obliged { goal, breaks }) => match prover.decide(goal) {
                Ok(decided) => Outcome::Asked { decided, breaks },
                Err(why) => Outcome::NotAsked(Skip::failed(why)),
            },
            Err(why) => Outcome::NotAsked(why),
        };
        Row {
            meta: entry.meta,
            outcome,
        }
    }

    /// What became of it.
    #[cfg(test)]
    pub(crate) const fn outcome(&self) -> &Outcome<'m> {
        &self.outcome
    }

    /// The law of the design this row asks, where its goal does not hold.
    fn unproved_law(&self) -> Option<NodePath> {
        let Outcome::Asked { decided, .. } = &self.outcome else {
            return None;
        };
        decided.unproved_law().map(|law| law.path())
    }

    /// What the row gives: from what was decided where it was asked, or
    /// from why it was not.
    fn render(&self, findings: &mut Findings<'m>, open: &mut OpenItems<'m>, unproved: &[NodePath]) {
        let key = |code| ModelKey {
            code,
            at: FoundAt::Node(self.about()),
        };
        let open_for = match &self.outcome {
            Outcome::Asked { decided, breaks } => match decided.decision() {
                // A law no body shows, or a rule checked up to a size, is shown and counted, and fails nothing.
                Decision::Holds if let Some(code) = stated_code(decided.ruling()) => {
                    let code = code.declared();
                    let payload = Payload::Verdict(Box::new(decided.clone()));
                    findings.put(key(code), ModelFinding::new(code, None, payload));
                    None
                }
                Decision::Holds => (decided.laws().into_iter().map(|law| law.path()))
                    .chain(decided.stated_laws().into_iter().map(|law| law.path()))
                    .find(|law| unproved.contains(law))
                    .map(OpenWhy::RestsOn),
                Decision::Breaks => {
                    let payload = Payload::Verdict(Box::new(decided.clone()));
                    let grade = breaks.grade.map(fair_base::Severity::from);
                    let found = ModelFinding::new(breaks.code, grade, payload);
                    findings.put(key(breaks.code), found);
                    None
                }
                // An undecided row is a finding and an open item.
                Decision::Undecided => {
                    let payload = Payload::Verdict(Box::new(decided.clone()));
                    let found = ModelFinding::new(self.meta.undecided, None, payload);
                    findings.put(key(self.meta.undecided), found);
                    Some(OpenWhy::Undecided(Box::new(decided.clone())))
                }
                // A fault of the checker's own joins no open item.
                Decision::Faulted => {
                    let code = CheckerCode::Fault.declared();
                    let payload = Payload::Verdict(Box::new(decided.clone()));
                    findings.put(key(code), ModelFinding::new(code, None, payload));
                    None
                }
            },
            Outcome::NotAsked(skip @ Skip(skipped)) => match skipped {
                // A goal an error keeps from being asked is not decided, where it is about.
                Skipped::Failed(error) | Skipped::NoModel(error) => {
                    let payload = Payload::Unasked {
                        step: self.meta.step,
                        error: error.clone(),
                    };
                    let found = ModelFinding::new(self.meta.undecided, None, payload);
                    findings.put(key(self.meta.undecided), found);
                    None
                }
                Skipped::Contract | Skipped::OfCall => None,
                Skipped::Nothing(_) => {
                    let code = StepsCode::Unasked.declared();
                    let payload = Payload::Computed(CitedText::new().then(skip));
                    findings.put(key(code), ModelFinding::new(code, None, payload));
                    None
                }
                Skipped::Unasked(why) => match why {
                    NotAsked::Failed(error) => {
                        let payload = Payload::Unasked {
                            step: self.meta.step,
                            error: error.clone(),
                        };
                        let found = ModelFinding::new(self.meta.undecided, None, payload);
                        findings.put(key(self.meta.undecided), found);
                        None
                    }
                    NotAsked::May | NotAsked::Assumed => None,
                },
            },
        };
        if let Some(why) = open_for {
            open.put(key(self.meta.undecided), ModelOpen::new(why));
        }
    }
}

impl RowOutcome {
    /// Whether the rest of the design shows the goal at every value.
    #[must_use]
    pub const fn is_shown(self) -> bool {
        match self {
            RowOutcome::Holds(evidence) => evidence.shows(),
            RowOutcome::Breaks
            | RowOutcome::Undecided(_)
            | RowOutcome::Faulted
            | RowOutcome::Assumed
            | RowOutcome::OfCall
            | RowOutcome::NotAsked => false,
        }
    }
}

/// The code a rule that `ruling` holds without showing it in full is shown
/// under: a law the design states of an op with no body, by whether the
/// search found no contradiction or did not decide, and a rule checked up to
/// a size.
const fn stated_code(ruling: Ruling) -> Option<StepsCode> {
    match ruling {
        Ruling::Holds(EvidenceKind::Stated) => Some(StepsCode::Stated),
        Ruling::Holds(EvidenceKind::StatedUndecided) => Some(StepsCode::StatedUndecided),
        Ruling::Holds(EvidenceKind::UpTo) => Some(StepsCode::UpTo),
        Ruling::Holds(_) | Ruling::Breaks | Ruling::Undecided(_) | Ruling::Faulted => None,
    }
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
        let text = format!("# fair\nrule r {grade} then 1 ≥ 0\n");
        let file = Language::new().read(FileId::of_design(0), &text);
        let rule = file.each::<RuleDecl>().next().expect("the rule");
        let grade = rule.head().ok().and_then(|head| head.grade().breaks());
        grade.map(fair_base::Severity::from)
    }

    const UNDECIDED: &DeclaredCode = AttrsCode::Undecided.declared();

    /// The nodes of `count` consts of one file.
    fn nodes(count: usize) -> Vec<NodeRef> {
        let consts: Vec<String> = (0..count)
            .map(|at| format!("const c{at}: int = 1"))
            .collect();
        let text = format!("# fair\n{}\n", consts.join("\n"));
        let file = Language::new().read(FileId::of_design(0), &text);
        file.each::<fair_syntax::ConstDecl>()
            .map(fair_syntax::Node::at)
            .collect()
    }

    fn about(node: NodeRef) -> About {
        About {
            node,
            subject: Subject::WHOLE,
        }
    }

    #[test]
    fn a_goal_not_asked_for_an_error_is_undecided_where_it_is_about() {
        let failed = Reported::new(
            error_code!(TypesCode::Mismatch),
            fair_lang_base::Span::point(FileId::of_design(0), 0),
            "x".into(),
        );
        let (mut findings, mut open) = (Findings::default(), OpenItems::default());
        for node in nodes(2) {
            let row = Row {
                meta: GoalMeta {
                    about: about(node),
                    step: None,
                    undecided: UNDECIDED,
                },
                outcome: Outcome::NotAsked(Skip::failed(failed.clone())),
            };
            row.render(&mut findings, &mut open, &[]);
        }
        let found: Vec<_> = (findings.iter())
            .map(|(key, found)| (key.code, found.severity()))
            .collect();
        assert_eq!(found, [(UNDECIDED, Severity::WARNING); 2]);
        assert!(open.iter().next().is_none());
    }

    #[test]
    fn findings_with_one_key_are_one_that_keeps_what_each_found() {
        let mut findings = Findings::default();
        for node in nodes(1) {
            let code = crate::codes::StepsCode::Breaks.declared();
            let key = || ModelKey {
                code,
                at: FoundAt::Node(about(node)),
            };
            let should = Payload::Staged(Message::from("w"));
            let should_weight = weight("should");
            findings.put(key(), ModelFinding::new(code, should_weight, should));
            let must = Payload::Staged(Message::from("x"));
            let must_weight = weight("must");
            findings.put(key(), ModelFinding::new(code, must_weight, must));
        }
        let found: Vec<_> = (findings.iter())
            .map(|(_, found)| (found.severity().is_error(), found.payloads.len()))
            .collect();
        assert_eq!(found, [(true, 2)]);
    }
}
