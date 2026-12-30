//! The ledger: one row for each goal a check wrote, with what became of it.
//! Only proving a draft makes a ledger, and rendering it is the only way a
//! row becomes a finding or an open item.

use std::fmt;

use fair_base::{Cited, CitedText, NodePath};
use fair_prove::{BlockerKind, Decided, Decision, EvidenceKind, Prover, Ruling};
use fair_sema::model::declared::Declared;
use fair_sema::route::NotAsked;

use crate::at::FoundAt;
use crate::check::Report;
use crate::codes::{CheckerCode, StepsCode};
use crate::counts::Waiting;
use crate::ends::Held;
use crate::finding::{Findings, ModelFinding, ModelKey, ModelOpen, OpenItems, OpenWhy, Payload};
use crate::oblige::{About, Breaks, Entry, GoalMeta, Obliged};
use crate::skipped::{Skip, Skipped};

/// What became of one goal a check wrote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Outcome<'m> {
    /// It was asked, with what the prover decided.
    Asked {
        /// What the prover decided of the goal.
        decided: Decided<'m>,
        /// What a break is reported with.
        breaks: Breaks,
    },
    /// An earlier check asked it, and it holds.
    Held {
        /// What it holds by.
        by: HeldBy,
        /// The start it is asked of, in words, where it is of one.
        start: Option<CitedText<Cited>>,
    },
    /// An earlier check asked whether some value meets a contract, and could not answer.
    LeftOpen(LeftOpen),
    /// It was not asked.
    NotAsked(Skip),
}

/// Why it is not known whether some value meets a contract. It is told by no finding, so
/// an earlier check's answer says all that the check says of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LeftOpen {
    /// What left it undecided, none where the checker faulted.
    pub by: Option<BlockerKind>,
    /// What the check says of it.
    pub said: Option<CitedText<Cited>>,
}

/// What an earlier check found of a goal that no change since reaches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Before {
    /// It holds, by this.
    Held(HeldBy),
    /// It is not known whether some value meets a contract.
    LeftOpen(LeftOpen),
}

/// What a goal holds by.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HeldBy {
    /// The kind of evidence.
    pub evidence: EvidenceKind,
    /// The laws and assumed rules a proof of it used.
    pub laws: Vec<NodePath>,
    /// The facts of the outside world among them.
    pub assumed: Vec<NodePath>,
    /// The laws the design states of ops with no body that it used.
    pub stated: Vec<NodePath>,
    /// What the check says of it, where it holds without being shown.
    pub said: Option<CitedText<Cited>>,
    /// The law of the design it asks, where it holds without being shown.
    pub unproved: Option<NodePath>,
}

impl HeldBy {
    /// What `decided` holds by.
    fn of(decided: &Decided<'_>) -> Option<HeldBy> {
        let Ruling::Holds(evidence) = decided.ruling() else {
            return None;
        };
        let assumed: Vec<NodePath> = decided.assumed().iter().map(Declared::path).collect();
        let laws = decided.laws();
        let laws = laws.iter().map(Declared::path);
        Some(HeldBy {
            evidence,
            laws: laws.chain(assumed.iter().cloned()).collect(),
            assumed,
            stated: decided.stated_laws().iter().map(Declared::path).collect(),
            said: decided.explanation(),
            unproved: decided.unproved_law().map(|law| law.path()),
        })
    }

    /// The first law it rests on that is one of `unproved`.
    fn rests_on(&self, unproved: &[NodePath]) -> Option<NodePath> {
        let mut laws = self.laws.iter().chain(&self.stated);
        laws.find(|law| unproved.contains(law)).cloned()
    }
}

impl fmt::Display for Became {
    /// `holds`, `given`, `not shown`, `breaks`, `undecided` or `faulted`, or `not asked:` and why:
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
    /// A fact of the outside world, not asked of the prover.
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

    /// Whether this goal is a fact of the outside world, not asked of the prover.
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
            Outcome::Held { .. } | Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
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
    /// The ledger of `rows`, one for each goal of a draft.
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
    /// a law of the design whose own goal does not hold is an open item. The calls of
    /// `waiting` that need not end, by the last of the rows, are findings.
    pub(crate) fn render(
        &self,
        waiting: &[Waiting<'m>],
        findings: &mut Findings<'m>,
        open: &mut OpenItems<'m>,
    ) {
        let unproved: Vec<NodePath> = (self.rows.iter()).filter_map(Row::unproved_law).collect();
        for row in &self.rows {
            row.render(findings, open, &unproved);
        }
        let from = self.rows.len() - Waiting::waited_for(waiting);
        let mut rows = self.rows.iter().skip(from);
        let holds = |row: Option<&Row<'_>>| row.is_some_and(|row| row.holds_by().is_some());
        for calls in waiting {
            calls.say_unended(&mut Report::into(findings), |goal| {
                let (less, same) = (rows.next(), rows.next());
                if holds(less) {
                    return (Some(Held::Less), Some(goal.said()));
                }
                let held = holds(same).then_some(Held::Same);
                (held, less.and_then(Row::words))
            });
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

    /// The row of `entry`, of which an earlier check found `before`.
    pub(crate) fn asked_before(entry: Entry<'m>, before: Before) -> Row<'m> {
        let outcome = match before {
            Before::Held(by) => {
                let start = entry.asked.ok().and_then(|obliged| obliged.goal.start());
                Outcome::Held { by, start }
            }
            Before::LeftOpen(open) => Outcome::LeftOpen(open),
        };
        Row {
            meta: entry.meta,
            outcome,
        }
    }

    /// Why it is not known whether some value meets the contract it asks of: none where that is
    /// known, and for a goal that asks anything else.
    pub(crate) fn left_open(&self) -> Option<LeftOpen> {
        match &self.outcome {
            Outcome::Asked { decided, .. } if decided.leaves_a_contract_open() => {
                let by = match decided.ruling() {
                    Ruling::Undecided(by) => Some(by),
                    Ruling::Faulted => None,
                    Ruling::Holds(_) | Ruling::Breaks => return None,
                };
                let said = decided.explanation();
                Some(LeftOpen { by, said })
            }
            Outcome::LeftOpen(open) => Some(open.clone()),
            Outcome::Asked { .. } | Outcome::Held { .. } | Outcome::NotAsked(_) => None,
        }
    }

    /// What became of it.
    #[cfg(test)]
    pub(crate) const fn outcome(&self) -> &Outcome<'m> {
        &self.outcome
    }

    /// What its goal holds by, none where it does not hold.
    pub(crate) fn holds_by(&self) -> Option<HeldBy> {
        match &self.outcome {
            Outcome::Asked { decided, .. } => HeldBy::of(decided),
            Outcome::Held { by, .. } => Some(by.clone()),
            Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
        }
    }

    /// The prover's sentence of its goal, where this check asked it.
    pub(crate) fn words(&self) -> Option<CitedText<Cited>> {
        match &self.outcome {
            Outcome::Asked { decided, .. } => Some(decided.words()),
            Outcome::Held { .. } | Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
        }
    }

    /// The law of the design this row asks, where its goal does not hold.
    fn unproved_law(&self) -> Option<NodePath> {
        match &self.outcome {
            Outcome::Asked { decided, .. } => decided.unproved_law().map(|law| law.path()),
            Outcome::Held { by, .. } => by.unproved.clone(),
            Outcome::LeftOpen(_) | Outcome::NotAsked(_) => None,
        }
    }

    /// What the row gives: from what was decided where it was asked, or
    /// from why it was not.
    fn render(&self, findings: &mut Findings<'m>, open: &mut OpenItems<'m>, unproved: &[NodePath]) {
        let key = |code| ModelKey {
            code,
            at: FoundAt::Node(self.about()),
        };
        let held = |by: &HeldBy, findings: &mut Findings<'m>| {
            // A fact not known to fit, and a rule checked up to a size, are findings.
            if let (Some(code), Some(said)) = (stated_code(by.evidence), &by.said) {
                let code = code.declared();
                let payload = Payload::Computed(CitedText::new().then(said));
                findings.put(key(code), ModelFinding::new(code, None, payload));
                return None;
            }
            by.rests_on(unproved).map(OpenWhy::RestsOn)
        };
        let open_for = match &self.outcome {
            Outcome::Asked { decided, breaks } => match decided.decision() {
                // It is told only where no value meets it: what rests on it asks again.
                Decision::Undecided | Decision::Faulted if decided.leaves_a_contract_open() => None,
                // The answers of all calls back to a function say together whether they end.
                Decision::Breaks | Decision::Undecided if decided.is_of_a_count() => None,
                Decision::Holds => HeldBy::of(decided).and_then(|by| held(&by, findings)),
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
            Outcome::Held { by, .. } => held(by, findings),
            Outcome::LeftOpen(_) => None,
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

/// The code a rule that holds on `evidence`, which leaves something open, is
/// shown under: a fact of which the search did not decide whether it conflicts
/// with what else the design says, and a rule checked up to a size.
const fn stated_code(evidence: EvidenceKind) -> Option<StepsCode> {
    match evidence {
        EvidenceKind::StatedUndecided => Some(StepsCode::StatedUndecided),
        EvidenceKind::UpTo => Some(StepsCode::UpTo),
        EvidenceKind::Computed
        | EvidenceKind::Vacuous
        | EvidenceKind::Proved
        | EvidenceKind::Satisfied
        | EvidenceKind::Unstated
        | EvidenceKind::Unwritten
        | EvidenceKind::Kept
        | EvidenceKind::Runs
        | EvidenceKind::Stated => None,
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
        assert_eq!(found, [(UNDECIDED, Severity::ERROR); 2]);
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
