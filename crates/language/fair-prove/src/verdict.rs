//! What the prover says of a goal, as [`Decided`]: what was decided, each
//! case with its own payload, read in words this crate owns, and the
//! design's laws and rules a proof rests on.

use fair_base::{Cited, CitedText, Name, NodePath};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::{MachineRef, Pair, State, StepRef};
use fair_sema::model::lines::Arrival;
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_value::Culprit;

use fair_interp::eval::{Met, ModelBreak};
use fair_interp::interp::case::{Ran, Stuck};
use fair_interp::interp::handles::{AskedOf, CallCheck};
use fair_interp::interp::readback::{BreakingInputs, Clash, TakingParts};

use crate::goal::{Goal, GoalForms, Meets, ReachGoal, StepGoal};
use crate::lower::{Concluding, Fault, NoTerm, Source};
use crate::profile::GoalProfile;

mod blocking;
mod ruling;
mod worded;

pub(crate) use blocking::{Blocker, Loosely, SolverTrace, TimelineTrace, Unmet};
pub use ruling::{BlockerKind, Decision, EvidenceKind, Ruling};
pub(crate) use worded::Phrase;

/// Active bindings for a model rule finding.
pub type ModelBindings<'m> = Box<[(Name, ModelValue<'m>)]>;

/// What the prover decided of one goal, with the goal: it is concluded as
/// held or broken, it is not decided, or the checker faulted. Equal by the
/// goal and the verdict.
#[derive(Clone)]
pub struct Decided<'m> {
    goal: Goal<'m>,
    pub(crate) verdict: Verdict<'m>,
    profile: Option<Box<GoalProfile>>,
}

impl PartialEq for Decided<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.goal == other.goal && self.verdict == other.verdict
    }
}

impl Eq for Decided<'_> {}

impl std::fmt::Debug for Decided<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decided")
            .field("goal", &self.goal)
            .field("verdict", &self.verdict)
            .finish()
    }
}

/// What the prover decided of one goal, by case.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Verdict<'m> {
    /// It holds or it breaks.
    Concluded(Concluded<'m>),
    /// It is not decided, for this reason.
    Undecided(Blocker<'m>),
    /// The checker could not ask it: a fault of its own lowering or of the
    /// solver, which no design change answers.
    Faulted(Fault),
}

/// A goal the prover concluded: what a tactic answers where it asks the goal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Concluded<'m> {
    /// It holds, on this evidence.
    Holds(Evidence<'m>),
    /// It breaks, as this shows.
    Breaks(Witness<'m>),
}

impl<'m> Decided<'m> {
    /// What `verdict` decides of `goal`.
    pub(crate) const fn of(goal: Goal<'m>, verdict: Verdict<'m>) -> Decided<'m> {
        Decided {
            goal,
            verdict,
            profile: None,
        }
    }

    /// Attaches a collected [`GoalProfile`] to this decision.
    pub(crate) fn with_profile(mut self, profile: GoalProfile) -> Self {
        self.profile = Some(Box::new(profile));
        self
    }

    /// Profile data collected for this goal when decided by [`crate::Prover::profiling`].
    #[must_use]
    pub fn profile(&self) -> Option<&GoalProfile> {
        self.profile.as_deref()
    }

    /// The goal decided.
    #[must_use]
    pub const fn goal(&self) -> &Goal<'m> {
        &self.goal
    }

    /// The sentence a finding or an open item of this verdict says of its
    /// goal, each design name cited.
    #[must_use]
    pub fn words(&self) -> CitedText<Cited> {
        match &self.verdict {
            Verdict::Concluded(Concluded::Breaks(witness)) => witness.words(&self.goal),
            Verdict::Concluded(Concluded::Holds(Evidence::Stated {
                open,
                said_by,
                fits,
            })) => {
                let mut said = match &self.goal.0 {
                    GoalForms::Holds(asked) => CitedText::new().cite(asked.rule.path()),
                    _ => CitedText::new().text("it"),
                };
                said = cited_list(said.text(" states what "), open.iter().map(Declared::path));
                let (gives, them) = if open.len() == 1 {
                    (" gives", "it")
                } else {
                    (" give", "them")
                };
                said = said.text(gives);
                said = match fits {
                    Fits::Shown => said.text(&format!(
                        ", and the check found no contradiction with what else the design states of {them}"
                    )),
                    Fits::UpTo(size) => said.text(&format!(
                        ". Results that meet it and what else the design states of {them} are found at every value up to size {size}, as far as `via upto` asks, and are not shown past it"
                    )),
                    Fits::Undecided(why) => (said.text(&format!(
                        "; the check did not decide whether it can hold with what else the design states of {them}: "
                    )))
                    .then(&why.reason()),
                };
                if said_by.is_empty() {
                    return said;
                }
                cited_list(said.text("; "), said_by.iter().map(Declared::path)).text(
                    if said_by.len() == 1 {
                        " already says it"
                    } else {
                        " already say it"
                    },
                )
            }
            Verdict::Concluded(Concluded::Holds(Evidence::UpTo(size))) => CitedText::new().text(
                &format!("it holds at every value up to size {size}, as far as `via upto` asks, and is not shown past it"),
            ),
            Verdict::Concluded(Concluded::Holds(_)) => CitedText::new().text("it holds"),
            Verdict::Undecided(why) => match &self.goal.0 {
                GoalForms::Meets(asked) if asked.obligation.is_of_the_one() => CitedText::new()
                    .text("not decided whether one member at most is so, as `the` asks: ")
                    .then(&why.reason()),
                GoalForms::Meets(asked) => CitedText::new()
                    .text("not decided whether a value keeps the refinement ")
                    .cite(asked.obligation.stated_by().path())
                    .text(" states, which ")
                    .then(&asked.obligation.asked_by())
                    .text(" asks: ")
                    .then(&why.reason()),
                GoalForms::Step(step) => not_decided(&step.asked(), why),
                GoalForms::KeepsAlone(asked) => not_decided(&asked.asked(), why),
                GoalForms::LeftWithin(left) => not_decided(&left.asked(), why),
                GoalForms::KeepsEnd(asked) => not_decided(&asked.asked(), why),
                GoalForms::EndWithin(left) => not_decided(&left.asked(), why),
                GoalForms::CanTake(calls) => not_decided(&calls.asked(), why),
                GoalForms::Ends(ends) => not_decided(&ends.asked(), why),
                GoalForms::ForInputs(_)
                | GoalForms::Narrows(_)
                | GoalForms::Describes(_)
                | GoalForms::Disjoint(_)
                | GoalForms::PairCovered(_)
                | GoalForms::CaseTaken(_)
                | GoalForms::Starts(_)
                | GoalForms::Holds(_)
                | GoalForms::OverModel(_)
                | GoalForms::OverDeclared(_)
                | GoalForms::Answers(_)
                | GoalForms::CanGive(_)
                | GoalForms::Reach(_) => CitedText::new().text("not decided: ").then(&why.reason()),
            }
            .text(match &self.goal.0 {
                GoalForms::CanGive(asked) if asked.can_state_an_answer() => why.hint_of_an_answer(),
                GoalForms::CanGive(asked) if asked.can_state_an_interim() => {
                    why.hint_of_an_interim()
                }
                GoalForms::CanGive(asked) if asked.is_inline_refinement() => {
                    why.hint_of_a_named_type()
                }
                GoalForms::LeftWithin(_)
                | GoalForms::EndWithin(_)
                | GoalForms::Step(StepGoal::StillMeets(_)) => {
                    why.hint_of_a_place()
                }
                _ => crate::small::named_on(&self.goal).map_or("", |of| why.hint(of)),
            }),
            Verdict::Faulted(fault) => CitedText::new()
                .text("the checker failed to ask it: ")
                .then(fault),
        }
    }

    /// Why this goal is not shown, broke, stayed undecided, or faulted, without
    /// repeating the verdict label; `None` when it is shown to hold or is a fact
    /// that conflicts with nothing.
    #[must_use]
    pub fn explanation(&self) -> Option<CitedText<Cited>> {
        match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => {
                let is_told = match evidence.kind() {
                    EvidenceKind::Stated => false,
                    kind => !kind.shows(),
                };
                is_told.then(|| self.words())
            }
            Verdict::Concluded(Concluded::Breaks(witness)) => Some(witness.words(&self.goal)),
            verdict => verdict.unsaid(),
        }
    }
}

impl<'m> Concluded<'m> {
    /// What evaluation's answer on a refinement concludes: it holds,
    /// vacuously or not, or breaks with the part that fails.
    ///
    /// # Errors
    /// Evaluation did not compute it, for this reason.
    pub(crate) fn of_met(met: Met<'m>) -> Result<Concluded<'m>, NoTerm<'m>> {
        match met {
            Met::Holds => Ok(Concluded::Holds(Evidence::Computed)),
            Met::Vacuous(fact) => Ok(Concluded::Holds(Evidence::Vacuous { fact })),
            Met::Fails(part) => Ok(Concluded::Breaks(Witness::Computed(part))),
            Met::Unreached(why) => Err(NoTerm::unreached(why)),
            Met::NotComputed(why) => Err(why.into()),
        }
    }
}

impl<'m> Concluded<'m> {
    /// What a truth evaluation computed decides: the goal holds where it
    /// is true, and breaks where it is false.
    pub(crate) fn computed(model: &'m Modelled, holds: bool) -> Concluded<'m> {
        if holds {
            Concluded::Holds(Evidence::Computed)
        } else {
            Concluded::Breaks(Witness::Computed(ModelPartial::whole(ModelValue::truth(
                model, false,
            ))))
        }
    }
}

impl<'m> Decided<'m> {
    /// The closed ruling of this verdict, pairing holding verdicts with their evidence kind and
    /// undecided verdicts with their blocker kind.
    #[must_use]
    pub const fn ruling(&self) -> Ruling {
        match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => Ruling::Holds(evidence.kind()),
            Verdict::Concluded(Concluded::Breaks(_)) => Ruling::Breaks,
            Verdict::Undecided(why) => Ruling::Undecided(why.kind()),
            Verdict::Faulted(_) => Ruling::Faulted,
        }
    }

    /// The word of its verdict, which a ledger row says.
    #[must_use]
    pub const fn decision(&self) -> Decision {
        self.ruling().decision()
    }

    /// The laws of std or of the design a proof of the goal used, none
    /// unless it holds.
    #[must_use]
    pub fn laws(&self) -> Vec<Declared<'m, kind::Fn>> {
        match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => evidence.laws(),
            Verdict::Concluded(Concluded::Breaks(_))
            | Verdict::Undecided(_)
            | Verdict::Faulted(_) => Vec::new(),
        }
    }

    /// The facts of the outside world a proof of the goal used, none unless it
    /// holds.
    #[must_use]
    pub fn assumed(&self) -> Vec<Declared<'m, kind::Rule>> {
        match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => evidence.assumed(),
            Verdict::Concluded(Concluded::Breaks(_))
            | Verdict::Undecided(_)
            | Verdict::Faulted(_) => Vec::new(),
        }
    }

    /// The laws the design states of ops with no body a proof of the goal
    /// used, none unless it holds.
    #[must_use]
    pub fn stated_laws(&self) -> Vec<Declared<'m, kind::Rule>> {
        match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => evidence.stated(),
            Verdict::Concluded(Concluded::Breaks(_))
            | Verdict::Undecided(_)
            | Verdict::Faulted(_) => Vec::new(),
        }
    }

    /// The one rule of a call an undecided goal over a step's calls is not
    /// decided on, which its finding is about; none for any other goal or
    /// verdict, and none where the verdict names several parts.
    #[must_use]
    pub fn undecided_call(&self) -> Option<Declared<'m, kind::Rule>> {
        match (&self.goal.0, &self.verdict) {
            (GoalForms::CanTake(_), Verdict::Undecided(why)) => why.call(),
            _ => None,
        }
    }

    /// Active bindings on an undecided model goal, if any, paired with its model.
    #[must_use]
    pub fn undecided_model_bindings(&self) -> Option<(&'m Modelled, &[(Name, ModelValue<'m>)])> {
        let Verdict::Undecided(Blocker::Uncomputed(u)) = &self.verdict else {
            return None;
        };
        let model = match &self.goal.0 {
            GoalForms::OverModel(asked) => asked.rule.owner(),
            GoalForms::OverDeclared(asked) => asked.at.rule().owner(),
            _ => return None,
        };
        (!u.bindings.is_empty()).then_some((model, &u.bindings[..]))
    }

    /// For a breaking `OverModel` rule, each failing assignment paired with its
    /// model and a single-break verdict.
    #[must_use]
    pub fn break_items(&self) -> Option<(&'m Modelled, Vec<(ModelBreak<'m>, Decided<'m>)>)> {
        let Verdict::Concluded(Concluded::Breaks(Witness::ModelBreaks(breaks, _))) = &self.verdict
        else {
            return None;
        };
        let GoalForms::OverModel(asked) = &self.goal.0 else {
            return None;
        };
        let items = breaks
            .iter()
            .map(|one| {
                let single = Decided::of(
                    self.goal.clone(),
                    Verdict::Concluded(Concluded::Breaks(Witness::ModelBreaks(
                        Box::from([one.clone()]),
                        Box::default(),
                    ))),
                );
                (one.clone(), single)
            })
            .collect();
        Some((asked.rule.owner(), items))
    }

    /// For an `OverModel` or `OverDeclared` goal, every undecided assignment
    /// paired with its model and a single-item undecided verdict.
    #[must_use]
    pub fn undecided_items(&self) -> Option<(&'m Modelled, Vec<(ModelBindings<'m>, Decided<'m>)>)> {
        let model = match &self.goal.0 {
            GoalForms::OverModel(asked) => asked.rule.owner(),
            GoalForms::OverDeclared(asked) => asked.at.rule().owner(),
            _ => return None,
        };
        let items: Vec<&Uncomputed<'m>> = match &self.verdict {
            Verdict::Concluded(Concluded::Breaks(Witness::ModelBreaks(_, undecided)))
                if !undecided.is_empty() =>
            {
                undecided.iter().collect()
            }
            Verdict::Undecided(Blocker::Uncomputed(u)) if !u.rest.is_empty() => {
                std::iter::once(u).chain(u.rest.iter()).collect()
            }
            _ => return None,
        };
        let rendered = items
            .into_iter()
            .map(|u| {
                let single = Decided::of(
                    self.goal.clone(),
                    Verdict::Undecided(Blocker::Uncomputed(u.without_rest())),
                );
                (u.bindings.clone(), single)
            })
            .collect();
        Some((model, rendered))
    }

    /// Whether it is asked whether some value meets what a function with no body states.
    #[must_use]
    pub const fn is_of_a_contract(&self) -> bool {
        matches!(self.goal.0, GoalForms::CanGive(_))
    }

    /// The law of the design this goal asks, or the rule under a function, which a
    /// goal may be given too, where it is left open: one asked to hold for every
    /// input that does not hold, or a fact not known to fit what else the design
    /// says; none otherwise.
    #[must_use]
    pub fn unproved_law(&self) -> Option<Declared<'m, Any>> {
        let shown = match &self.verdict {
            Verdict::Concluded(Concluded::Holds(evidence)) => !matches!(
                evidence.kind(),
                EvidenceKind::StatedUndecided | EvidenceKind::UpTo
            ),
            Verdict::Concluded(Concluded::Breaks(_))
            | Verdict::Undecided(_)
            | Verdict::Faulted(_) => false,
        };
        if shown {
            return None;
        }
        match &self.goal.0 {
            GoalForms::Holds(asked) => asked.rule.given_law().map(|_| asked.rule.any()),
            GoalForms::ForInputs(asked) if asked.promised().is_none() => Some(asked.stated_by()),
            _ => self.goal.law().map(Declared::any),
        }
    }
}

impl<'m> Evidence<'m> {
    /// The kind of evidence this holding verdict rests on.
    pub(crate) const fn kind(&self) -> EvidenceKind {
        match self {
            Evidence::Computed => EvidenceKind::Computed,
            Evidence::Vacuous { .. } => EvidenceKind::Vacuous,
            Evidence::Proved { .. } => EvidenceKind::Proved,
            Evidence::Satisfied => EvidenceKind::Satisfied,
            Evidence::Unstated => EvidenceKind::Unstated,
            Evidence::Runs => EvidenceKind::Runs,
            Evidence::Stated {
                fits: Fits::Undecided(_),
                ..
            } => EvidenceKind::StatedUndecided,
            Evidence::Stated {
                fits: Fits::Shown, ..
            } => EvidenceKind::Stated,
            Evidence::Stated {
                fits: Fits::UpTo(_),
                ..
            }
            | Evidence::UpTo(_) => EvidenceKind::UpTo,
        }
    }

    /// The laws of std or of the design a proof of the goal used.
    pub(crate) fn laws(&self) -> Vec<Declared<'m, kind::Fn>> {
        match self {
            Evidence::Proved { laws, .. } => laws.clone(),
            Evidence::Computed
            | Evidence::Vacuous { .. }
            | Evidence::Satisfied
            | Evidence::Unstated
            | Evidence::Runs
            | Evidence::Stated { .. }
            | Evidence::UpTo(_) => Vec::new(),
        }
    }

    /// The facts of the outside world a proof of the goal used.
    pub(crate) fn assumed(&self) -> Vec<Declared<'m, kind::Rule>> {
        match self {
            Evidence::Proved { assumed, .. } => assumed.clone(),
            Evidence::Computed
            | Evidence::Vacuous { .. }
            | Evidence::Satisfied
            | Evidence::Unstated
            | Evidence::Runs
            | Evidence::Stated { .. }
            | Evidence::UpTo(_) => Vec::new(),
        }
    }

    /// The laws the design states of ops with no body a proof of the goal
    /// used.
    pub(crate) fn stated(&self) -> Vec<Declared<'m, kind::Rule>> {
        match self {
            Evidence::Proved { stated, .. } => stated.clone(),
            Evidence::Computed
            | Evidence::Vacuous { .. }
            | Evidence::Satisfied
            | Evidence::Unstated
            | Evidence::Runs
            | Evidence::Stated { .. }
            | Evidence::UpTo(_) => Vec::new(),
        }
    }

    /// The functions, definitions and ops whose contracts a proof of the goal used.
    pub(crate) fn contracts(&self) -> &[Declared<'m, Any>] {
        match self {
            Evidence::Proved { contracts, .. } => contracts,
            Evidence::Computed
            | Evidence::Vacuous { .. }
            | Evidence::Satisfied
            | Evidence::Unstated
            | Evidence::Runs
            | Evidence::Stated { .. }
            | Evidence::UpTo(_) => &[],
        }
    }
}

/// That whether `asked` is so is not decided, and why.
fn not_decided(asked: &CitedText<Cited>, why: &Blocker<'_>) -> CitedText<Cited> {
    CitedText::new()
        .text("not decided whether ")
        .then(asked)
        .text(": ")
        .then(&why.reason())
}

/// That `shown` breaks what a type asks of the value of `asked`, in one sentence.
fn broken_ask(asked: &Meets<'_>, shown: &CitedText<Cited>) -> CitedText<Cited> {
    let of = CitedText::<Cited>::new();
    if asked.obligation.is_of_the_one() {
        return (of.text("`the` gives one member, and more than one is so: ")).then(shown);
    }
    (of.then(shown).text(" breaks the refinement "))
        .cite(asked.obligation.stated_by().path())
        .text(" states, which ")
        .then(&asked.obligation.asked_by())
        .text(" asks")
}

impl<'m> Witness<'m> {
    /// The break of `goal` in one sentence: the goal's own words around
    /// what shows it breaks, each design name cited.
    pub(crate) fn words(&self, goal: &Goal<'m>) -> CitedText<Cited> {
        let shown = match self.shown().map(readable) {
            Phrase::Sentence(sentence) => return sentence,
            Phrase::Of(shown) => shown,
        };
        let of = CitedText::<Cited>::new();
        match &goal.0 {
            GoalForms::Disjoint(_) => of
                .text("this transition and another both take ")
                .then(&shown),
            GoalForms::PairCovered(_) => of
                .text("no case takes ")
                .then(&shown)
                .text(", and no `otherwise` answers it"),
            GoalForms::CaseTaken(_) => {
                of.text("the cases above this one take every value it takes, so it is never taken")
            }
            GoalForms::Starts(asked) => of.cite(asked.rule.path()).then(&shown),
            GoalForms::Ends(asked) => (of.cite(asked.machine.declared().path()))
                .text(if asked.machine.has_end() {
                    " may never end"
                } else {
                    " may be held in one state"
                })
                .then(&shown),
            GoalForms::Reach(reach) => match reach {
                ReachGoal::Reached(asked) => of
                    .cite(asked.state.path())
                    .text(" is unreachable from the initial state")
                    .then(&shown),
                ReachGoal::Leaves(asked) => of
                    .cite(asked.state.path())
                    .text(" is no terminal state, and no transition leaves it")
                    .then(&shown),
            },
            GoalForms::Meets(asked) => broken_ask(asked, &shown),
            GoalForms::ForInputs(asked) => {
                if let Some(law) = asked.law() {
                    (of.text("the law "))
                        .cite(law.path())
                        .text(" is false for ")
                        .then(&shown)
                } else if asked.across() {
                    (of.then(&asked.function().said()))
                        .text(" breaks it")
                        .then(&shown)
                } else {
                    (of.then(&asked.function().said()))
                        .text(" breaks it for ")
                        .then(&shown)
                }
            }
            GoalForms::Holds(asked) if matches!(self, Witness::Against(..)) => {
                of.cite(asked.rule.path()).text(" cannot hold").then(&shown)
            }
            GoalForms::Holds(asked) if matches!(self, Witness::NoStart(_)) => {
                of.cite(asked.rule.path()).then(&shown)
            }
            GoalForms::Holds(asked) if matches!(self, Witness::Run(_)) => {
                of.cite(asked.rule.path()).text(" breaks").then(&shown)
            }
            GoalForms::Holds(asked) => (of.cite(asked.rule.path()))
                .text(match self.unassumed() {
                    Witness::Computed(_) | Witness::Value(..) => " computes to ",
                    _ => " computes to false",
                })
                .then(&shown)
                .text(", and no step writes what it reads"),
            GoalForms::Step(goal) => goal.broken(&shown),
            GoalForms::KeepsAlone(goal) => goal.broken(&shown),
            GoalForms::LeftWithin(goal) => goal.broken(&shown),
            GoalForms::KeepsEnd(goal) => goal.broken(&shown),
            GoalForms::EndWithin(goal) => goal.broken(&shown),
            GoalForms::CanTake(goal) => match self {
                Witness::UnmetCalls { .. } => goal.unmet(&shown),
                _ if matches!(self.unassumed(), Witness::Unordered(..)) => goal.unmet(&shown),
                _ => goal.broken(&shown),
            },
            GoalForms::Narrows(asked) => (of.cite(asked.narrowing.field().path()))
                .text(" widens the condition it inherits")
                .then(&shown),
            GoalForms::Describes(asked) => (of.text("what `via attr` says of "))
                .cite(asked.record.path())
                .text(" is no description: ")
                .then(&shown),
            GoalForms::OverModel(asked) => broken_over(asked.rule, &shown),
            GoalForms::OverDeclared(asked) => broken_over(asked.at.rule(), &shown),
            GoalForms::CanGive(asked) => (of.text(asked.unmet())).then(&asked.said()).then(&shown),
            GoalForms::Answers(asked) => (of.text("a call of "))
                .cite(asked.op.path())
                .text(" that its server takes may answer after its limit: ")
                .then(&shown),
        }
    }
}

/// "breaks `rule` <shown>", followed by `: <advice>` when the rule carries `via rule_advice`.
fn broken_over(rule: Declared<'_, kind::Rule>, shown: &CitedText<Cited>) -> CitedText<Cited> {
    let text = CitedText::new()
        .text("breaks ")
        .cite(rule.path())
        .then(shown);
    match rule.owner().rule_advice(rule) {
        Some(advice) => text.text(": ").text(&advice),
        None => text,
    }
}

/// Why evaluation computed no value, where it rests on no error: an error
/// it rests on is the goal's own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Uncomputed<'m> {
    why: ModelNoValue<'m>,
    of: What<'m>,
    bindings: Box<[(Name, ModelValue<'m>)]>,
    rest: Box<[Uncomputed<'m>]>,
}

/// What of a goal evaluation did not compute.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum What<'m> {
    /// The goal, or what it asks.
    Goal,
    /// These parts of the step's taking, which the goal rests on.
    Taking(TakingParts<'m>),
    /// A guard or condition the goal's value stands under.
    Guard,
}

impl<'m> Uncomputed<'m> {
    /// Evaluation's reason it did not compute `of`, or why the goal has no
    /// verdict: the error it rests on, or the checker's own fault.
    pub(crate) fn of(why: ModelNoValue<'m>, of: What<'m>) -> Result<Uncomputed<'m>, NoTerm<'m>> {
        Self::of_bindings(why, of, Box::default())
    }

    /// As [`Self::of`], remembering the active model-rule bindings.
    pub(crate) fn of_bindings(
        why: ModelNoValue<'m>,
        of: What<'m>,
        bindings: Box<[(Name, ModelValue<'m>)]>,
    ) -> Result<Uncomputed<'m>, NoTerm<'m>> {
        match why.culprit() {
            Culprit::Erred(error) => Err(NoTerm::Failed(error.clone())),
            Culprit::Checker(_) => Err(Fault::Checker(why.said()).into()),
            Culprit::Range | Culprit::Open => Ok(Uncomputed {
                why,
                of,
                bindings,
                rest: Box::default(),
            }),
        }
    }

    pub(crate) fn with_rest(mut self, rest: Box<[Uncomputed<'m>]>) -> Self {
        self.rest = rest;
        self
    }

    fn without_rest(&self) -> Self {
        Uncomputed {
            why: self.why.clone(),
            of: self.of.clone(),
            bindings: self.bindings.clone(),
            rest: Box::default(),
        }
    }
}

/// The rules of a step's calls that a model holds only as they read what a
/// call the step does not make gave, which each reads as any value of its
/// type: the first for the reason given.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Assumed<'m> {
    parts: TakingParts<'m>,
    why: ModelNoValue<'m>,
}

impl<'m> Assumed<'m> {
    /// That `parts` hold as they read what `why` says, as any value.
    pub(crate) const fn of(parts: TakingParts<'m>, why: ModelNoValue<'m>) -> Assumed<'m> {
        Assumed { parts, why }
    }

    /// The parts and what they read, in the words of evaluation's reason.
    fn said(&self) -> CitedText<Cited> {
        (self.parts.said())
            .text(if self.parts.several() {
                " hold for any value: "
            } else {
                " holds for any value: "
            })
            .then(&self.why.said())
    }
}

impl Witness<'_> {
    /// It without what it assumes.
    fn unassumed(&self) -> &Self {
        match self {
            Witness::Assuming(witness, _) => witness.unassumed(),
            _ => self,
        }
    }

    /// What shows the goal breaks, as it follows "it breaks".
    pub(crate) fn told(&self) -> CitedText<Cited> {
        match (self, self.shown().map(readable)) {
            (Witness::Choices(_) | Witness::Step(_), Phrase::Of(shown)) => shown,
            (_, Phrase::Of(shown) | Phrase::Sentence(shown)) => {
                CitedText::new().text(": ").then(&shown)
            }
        }
    }

    /// What shows the goal breaks, each design name cited.
    fn shown(&self) -> Phrase {
        let of = match self {
            Witness::Assuming(witness, assumed) => {
                let assumed = CitedText::<Cited>::new().text("; ").then(&assumed.said());
                return match witness.shown() {
                    Phrase::Sentence(sentence) => Phrase::Sentence(sentence.then(&assumed)),
                    Phrase::Of(of) => Phrase::Of(of.then(&assumed)),
                };
            }
            Witness::Computed(part) => part.said(),
            Witness::Value(shown, reads) => shown.said().then(&read_shown(" where ", reads)),
            Witness::Settles {
                step,
                unpromised,
                reads,
            } => return Phrase::Sentence(settles_shown(*step, unpromised, reads)),
            Witness::SettlesStart { rule, reads } => {
                return Phrase::Sentence(
                    CitedText::new()
                        .text("nothing makes ")
                        .cite(rule.path())
                        .text(
                            " hold where a run starts; a component that lives one process says so \
                             with `via process.runs` and a rule on `process_event.restarted`",
                        )
                        .then(&read_shown(" when ", reads)),
                );
            }
            Witness::Answers { why, .. } => match why.waits() {
                Some(waits) => CitedText::new().text("a step of it waits ").then(&waits),
                None => {
                    CitedText::new().text("the waits of its steps may add to more than the limit")
                }
            },
            Witness::Stalls {
                first: (at, why),
                rest,
                omitted,
            } => {
                let mut out = (CitedText::new().text("a run of "))
                    .cite(at.machine().declared().path())
                    .text(" the rule's occasion starts may not reach its target in time: ")
                    .then(&why.held_at(*at));
                for (at, why) in rest {
                    out = out.text("; ").then(&why.held_at(*at));
                }
                out = out.then(&omitted.tail());
                return Phrase::Sentence(out);
            }
            Witness::Widens { child, parent } => {
                return Phrase::Sentence(
                    (child.said().text(" neither equals nor narrows "))
                        .then(&parent.said())
                        .text(", the value it inherits"),
                );
            }
            Witness::Pair(pair, reads) => (CitedText::new().text("("))
                .cite(pair.state().path())
                .text(", ")
                .cite(pair.event().path())
                .text(")")
                .then(&read_shown(" where ", reads)),
            Witness::Choices(reads) | Witness::Step(reads) => read_shown(" when ", reads),
            Witness::Run(ran) => run_shown(ran),
            Witness::Held(state) => (CitedText::new().text(": it comes to "))
                .cite(state.path())
                .text(", and no transitions lead from there to a terminal state or an exit"),
            Witness::Contradicts(rules) if rules.is_empty() => {
                CitedText::new().text("no value meets the type of a place or an input")
            }
            Witness::Contradicts(rules) => {
                cited_list(CitedText::new(), rules.iter().map(Declared::path))
            }
            Witness::NoStart(why) => unstarted(why),
            Witness::Against(stated, at) => against(stated, at),
            Witness::Unordered(clash, reads) => clash_shown(clash, reads),
            Witness::UnmetCalls { first, rest } => {
                let mut out = first.shown();
                for next in rest {
                    out = out.text("; ").then(&next.shown());
                }
                out
            }
            Witness::Inputs(inputs, calls) => inputs_shown(inputs, calls),
            Witness::ModelBreaks(breaks, _) => model_breaks_shown(breaks),
        };
        Phrase::Of(of)
    }
}

fn model_breaks_shown(breaks: &[ModelBreak<'_>]) -> CitedText<Cited> {
    let mut out = CitedText::new();
    for (nth, one) in breaks.iter().enumerate() {
        if nth > 0 {
            out = out.text("; ");
        }
        for (at, (name, value)) in one.bindings.iter().enumerate() {
            out = out.text(if at == 0 { " for " } else { ", " });
            out = out.text(name.as_str()).text(" = ").then(&value.said());
        }
    }
    out
}

/// Formats the inputs and open-call reads for [`Witness::Inputs`].
fn inputs_shown(inputs: &BreakingInputs<'_>, calls: &ModelReads<'_>) -> CitedText<Cited> {
    let mut each = CitedText::new();
    for (at, (param, shown)) in inputs.given.iter().enumerate() {
        if at > 0 {
            each = each.text(", ");
        }
        each = (each.cite(param.clone())).text(" = ").then(&shown.said());
    }
    if inputs.given.is_empty() {
        each = each.text("its one call");
    }
    let said = (each.text(", where it gives ").then(&inputs.result.said()))
        .then(&read_shown(" and ", calls));
    if calls.is_empty() {
        said
    } else {
        said.text(
            ". Nothing stated rules that out: where it cannot be so, state it in a contract or in a rule",
        )
    }
}

/// The two calls whose order no `do` list says, what depends on it, and what the
/// step reads where it makes both.
fn clash_shown(clash: &Clash<'_>, reads: &ModelReads<'_>) -> CitedText<Cited> {
    let [first, second] = &clash.calls;
    let of = CitedText::<Cited>::new();
    let left = match &clash.place {
        Some(place) => (of.text("what ").then(&place.said())).text(" holds after them"),
        None => of.text("what they leave"),
    };
    (CitedText::new().text("makes both ").then(first))
        .text(" and ")
        .then(second)
        .text(", and ")
        .then(&left)
        .text(
            " depends on which comes first: list them in a `do`, which alone says an order, or state that only one of them is made",
        )
        .then(&read_shown("; it makes both when ", reads))
}

/// What the rule reads where a run breaks it, then the run.
fn run_shown(ran: &Ran<'_>) -> CitedText<Cited> {
    let reads = each_shown(" when ", &ran.reads);
    let calls = each_shown(", where ", &ran.calls);
    if ran.steps.is_empty() && ran.stuck.is_none() {
        return reads.text(", in the first step of a run").then(&calls);
    }
    let said = reads.text(if ran.reads.is_empty() { " in" } else { ", in" });
    let mut said = said
        .text(" a run that starts")
        .then(&each_shown(" where ", &ran.start));
    for (at, step) in ran.steps.iter().enumerate() {
        said = said.text(if at == 0 { " and takes " } else { ", then " });
        said = said.then(&step.said());
    }
    said = match ran.stuck {
        None => said,
        Some(Stuck::Unmet) => said.text(", and goes on from there to no state that has it"),
        Some(Stuck::Unended) => {
            said.text(", and goes on from there to no terminal state and no exit")
        }
        Some(Stuck::In(state)) => {
            (said.text(", and never leaves ").cite(state.path())).text(" from there")
        }
    };
    said.then(&calls)
}

/// Formats the sentence for [`Witness::Settles`].
fn settles_shown(
    step: fair_sema::model::steps::DesignStep<'_>,
    unpromised: &[fair_sema::model::lines::LineRef<'_>],
    reads: &ModelReads<'_>,
) -> CitedText<Cited> {
    let step_said = step.said();
    let head = if unpromised.is_empty() {
        step_said.text(" leaves it false once all sent items are taken")
    } else {
        let mut flows = CitedText::new().text(if unpromised.len() == 1 {
            "flow "
        } else {
            "flows "
        });
        for (at, line) in unpromised.iter().enumerate() {
            if at > 0 {
                flows = flows.text(", ");
            }
            flows = flows
                .cite(line.from().path())
                .text(" → ")
                .cite(line.to().path());
        }
        let verb = if unpromised.len() == 1 { "has" } else { "have" };
        flows
            .text(&format!(
                " {verb} no `via delivers` promise, so items sent by "
            ))
            .then(&step_said)
            .text(" may never arrive")
    };
    head.then(&read_shown(" when ", reads))
}

/// `text` with each char a model gives where no text written names one
/// written as an escape of its code.
fn readable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if fair_solve::Value::unwritten(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// Where no state is one a run starts in: ` is false in each state m starts in
/// that keeps q, so no run starts`.
fn unstarted(why: &NoStart<'_>) -> CitedText<Cited> {
    let said = CitedText::new();
    let mut said = match (why.is_one, why.of) {
        (true, Some(machine)) => (said.text(" is false in each state "))
            .cite(machine.path())
            .text(" starts in"),
        (true, None) => said.text(" is false in each state"),
        (false, Some(machine)) => (said.text(" is asked of no state: "))
            .cite(machine.path())
            .text(" starts in none"),
        (false, None) => said.text(" is asked of no state: there is none"),
    };
    if !why.beside.is_empty() {
        let beside = why.beside.iter().map(Declared::path);
        said = cited_list(said.text(" that keeps "), beside);
    }
    said.text(if why.is_instance {
        ", so none of its instances starts"
    } else {
        ", so no run starts"
    })
}

/// Where a law cannot hold, where it was asked at values of its variables
/// alone, and what it cannot hold with: ` where n = 10 with what f states`.
fn against(stated: &[Declared<'_, Any>], at: &ModelReads<'_>) -> CitedText<Cited> {
    if stated.is_empty() {
        let said = ": what it says of one call rules out what it says of another";
        return CitedText::new().text(said).then(&read_shown(" where ", at));
    }
    let each = read_shown(" where ", at).text(" with what ");
    let each = cited_list(each, stated.iter().map(Declared::path));
    each.text(if stated.len() == 1 {
        " states"
    } else {
        " state"
    })
}

/// `lead`, then each of `paths` cited, with a comma between each two.
fn cited_list(
    lead: CitedText<Cited>,
    paths: impl IntoIterator<Item = NodePath>,
) -> CitedText<Cited> {
    let mut said = lead;
    for (at, path) in paths.into_iter().enumerate() {
        if at > 0 {
            said = said.text(", ");
        }
        said = said.cite(path);
    }
    said
}

/// What a model gives the values `reads` names, after `lead`, or nothing
/// where there are none.
fn read_shown(lead: &str, reads: &ModelReads<'_>) -> CitedText<Cited> {
    let each = reads
        .iter()
        .map(|(named, value)| (named.clone(), value.said()));
    each_shown(lead, &each.collect::<Vec<_>>())
}

/// Each of `reads`, a name and the words of its value, after `lead`, or
/// nothing where there are none.
fn each_shown(lead: &str, reads: &[(CitedText<Cited>, CitedText<Cited>)]) -> CitedText<Cited> {
    let mut out = CitedText::new();
    for (at, (named, value)) in reads.iter().enumerate() {
        out = out.text(if at == 0 { lead } else { ", " });
        out = out.then(named).text(" = ").then(value);
    }
    out
}

/// What a goal that holds rests on. Its tag is how the ledger says so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Evidence<'m> {
    /// Its value was computed, and is true.
    Computed,
    /// What it is asked of never stands there: the fact in force at this
    /// place in the goal's list computes to the opposite of what it says.
    Vacuous {
        /// The fact.
        fact: u32,
    },
    /// The solver proved it from these of what it was given.
    Proved {
        /// The laws of std or of the design the proof used.
        laws: Vec<Declared<'m, kind::Fn>>,
        /// The facts of the outside world the proof used.
        assumed: Vec<Declared<'m, kind::Rule>>,
        /// The laws the design states of ops with no body the proof used.
        stated: Vec<Declared<'m, kind::Rule>>,
        /// The functions, definitions and ops whose contracts the proof used.
        contracts: Vec<Declared<'m, Any>>,
    },
    /// The solver found values under which what it asks all holds.
    Satisfied,
    /// It asks nothing: the calls of the step state no rule.
    Unstated,
    /// It breaks in no state a run comes to, and every such state was gone on
    /// from.
    Runs,
    /// It is a law the design states of ops with no body, which what else
    /// the design states does not imply, and which the search found no
    /// contradiction in.
    Stated {
        /// The functions, definitions and ops with no body it reads.
        open: Vec<Declared<'m, Any>>,
        /// The other laws stated of them that imply it.
        said_by: Vec<Declared<'m, kind::Rule>>,
        /// Whether it can hold with what else the design states of them.
        fits: Fits<'m>,
    },
    /// It is true at each value of what it reads up to this size, which
    /// `via upto` states it is checked to.
    UpTo(usize),
}

/// Whether a law the design states of ops with no body can hold with what
/// else the design states of them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fits<'m> {
    /// No search found a contradiction, and results that meet it are shown.
    Shown,
    /// Results that meet it are found at each value up to this size, which
    /// `via upto` states it is checked to.
    UpTo(usize),
    /// It is not decided, for this reason.
    Undecided(Blocker<'m>),
}

/// Why no state is one a run starts in, asked of a rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct NoStart<'m> {
    /// The machine that would start there, none where nothing changes what the
    /// rules read.
    pub(crate) of: Option<Declared<'m, kind::Machine>>,
    /// The other rules that cannot all hold.
    pub(crate) beside: Vec<Declared<'m, kind::Rule>>,
    /// Whether the rule asked is one of those that cannot.
    pub(crate) is_one: bool,
    /// Whether it is one of the instances the machine runs that would.
    pub(crate) is_instance: bool,
}

/// What shows that a goal breaks. Its tag is how the ledger says so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Witness<'m> {
    /// It was computed, and is false of this value, as far as the value
    /// computes.
    Computed(ModelPartial<'m>),
    /// A model the solver found and the evaluator confirmed: the value
    /// evaluation gives what the goal is asked of, then what the goal reads.
    Value(ModelValue<'m>, ModelReads<'m>),
    /// A model under which steps that take this pair break the goal, then
    /// what their guards read.
    Pair(Pair<'m>, ModelReads<'m>),
    /// A model of the choices of state under which the goal breaks.
    Choices(ModelReads<'m>),
    /// A model of a step under which the goal breaks, which evaluation
    /// confirmed: what the goal and the step read.
    Step(ModelReads<'m>),
    /// A run from a state its machine may start in that breaks the goal.
    Run(Ran<'m>),
    /// A state its machine comes to, from which no cases lead to an end.
    Held(State<'m>),
    /// What shows the goal breaks under a model whose step's calls' rules
    /// hold only as they read what a call the step does not make gave.
    Assuming(Box<Witness<'m>>, Assumed<'m>),
    /// What the solver proved cannot all hold at once: the rules of the
    /// calls among it.
    Contradicts(Vec<Declared<'m, kind::Rule>>),
    /// Why no state is one a run starts in.
    NoStart(NoStart<'m>),
    /// What the solver proved a law cannot hold with: the rules, the laws
    /// and the functions, definitions and ops whose contracts it was
    /// given, then the values of its variables it cannot hold at, where it
    /// was asked at those alone.
    Against(Vec<Declared<'m, Any>>, ModelReads<'m>),
    /// Two calls a step makes both of, whose order no `do` list says and
    /// changes what the step leaves, then what the step reads.
    Unordered(Clash<'m>, ModelReads<'m>),
    /// Calls made by a step from reachable states where their rules cannot hold.
    UnmetCalls {
        /// The first failing call with its counterexample state.
        first: UnmetCall<'m>,
        /// Any further failing calls in the same step.
        rest: Box<[UnmetCall<'m>]>,
    },
    /// A value written that is not within the value it narrows.
    Widens {
        /// The value written.
        child: ModelValue<'m>,
        /// The value inherited.
        parent: ModelValue<'m>,
    },
    /// Inputs of a function, the solver's or tried, that evaluation shows
    /// break a rule under it, with the value of each call no body gives.
    Inputs(BreakingInputs<'m>, ModelReads<'m>),
    /// A `◇ P` rule that breaks after a step and what it sends settle.
    Settles {
        /// The root step that started the chain.
        step: fair_sema::model::steps::DesignStep<'m>,
        /// Flows without a `via delivers` promise along which items may be lost.
        unpromised: Box<[fair_sema::model::lines::LineRef<'m>]>,
        /// Values read from the breaking model.
        reads: ModelReads<'m>,
    },
    /// A `◇ P` rule reading unlifespanned places that does not hold at start.
    SettlesStart {
        /// The rule.
        rule: Declared<'m, kind::Rule>,
        /// Values read from the breaking start state.
        reads: ModelReads<'m>,
    },
    /// Each failing assignment of a model rule, with any undecided assignments beside it.
    ModelBreaks(Box<[ModelBreak<'m>]>, Box<[Uncomputed<'m>]>),
    /// States or transition steps where a run within a bound is held.
    Stalls {
        /// The first place where a run is held, with why.
        first: (StallAt<'m>, Stall<'m>),
        /// Any further places where a run is held, each with why.
        rest: Box<[(StallAt<'m>, Stall<'m>)]>,
        /// Any entries left out of the listing.
        omitted: StallsOmitted,
    },
    /// An op whose server may answer a call after the op's limit.
    Answers {
        /// The op.
        op: Declared<'m, kind::Op>,
        /// Why a call of it may answer late.
        why: Overrun<'m>,
    },
}

/// One call in a step reached from a state where what its rules ask does not hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct UnmetCall<'m> {
    /// What does not hold there, of the call or of the step's own rules.
    said: CitedText<Cited>,
    /// Values read in the counterexample state.
    reads: ModelReads<'m>,
    /// Optional assumption note if confirming prior calls depended on an uncalled op result.
    assumed: Option<Assumed<'m>>,
}

impl<'m> UnmetCall<'m> {
    /// That `breaks` of what `check` asks does not hold where the step reads `reads`.
    pub(crate) fn of(
        check: &CallCheck<'m>,
        breaks: AskedOf,
        (reads, assumed): (ModelReads<'m>, Option<Assumed<'m>>),
    ) -> UnmetCall<'m> {
        let head = CitedText::new();
        let head = match (check.said(), check.allowed_by()) {
            (Some(callee), _) => head.text("calls ").then(&callee).text(" in a state "),
            (None, Some(by)) => {
                (head.text("states an outcome by its rule ").then(&by)).text(" in a state ")
            }
            (None, None) if matches!(breaks, AskedOf::Before(_)) => {
                head.text("cannot meet its rules from a state it can be called in")
            }
            (None, None) => head.text("can be called in a state "),
        };
        let said = match breaks {
            AskedOf::Before(_) if check.said().is_none() && check.allowed_by().is_none() => head,
            AskedOf::Before(_) => head.text("its rules cannot hold from"),
            AskedOf::Rule(rule) => (head.text("where what its rules say it leaves breaks "))
                .then(&check.rule_said(rule))
                .text(" (a rule graded `may` states one of several outcomes)"),
            AskedOf::Typed => head.text("where what its rules say it leaves is not of its type"),
            AskedOf::Step => head.text("where what its rules say it leaves is no step it has"),
        };
        UnmetCall {
            said,
            reads,
            assumed,
        }
    }

    fn shown(&self) -> CitedText<Cited> {
        let mut out = self.said.clone().then(&read_shown(": ", &self.reads));
        if let Some(assumed) = &self.assumed {
            out = out.text("; ").then(&assumed.said());
        }
        out
    }
}

/// What a [`Witness::Stalls`] listing left out, if anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StallsOmitted {
    /// Every stalling state is listed.
    None,
    /// This many further stalling states were found and left out.
    More(usize),
    /// The timeline budget ended the walk before every state was checked.
    Budget {
        /// Further stalling states already found beyond the listing cap.
        more: usize,
        /// Distinct start states not yet checked when the budget ended.
        unchecked: usize,
    },
}

impl StallsOmitted {
    /// The trailing clause stating what was left out, or empty when nothing was.
    fn tail(self) -> CitedText<Cited> {
        let noun = |n| if n == 1 { "state" } else { "states" };
        match self {
            StallsOmitted::None => CitedText::new(),
            StallsOmitted::More(n) => CitedText::new().text(&format!("; and {n} more {}", noun(n))),
            StallsOmitted::Budget { more, unchecked } => {
                let mut out = CitedText::new();
                if more > 0 {
                    out = out.text(&format!("; and {more} more {}", noun(more)));
                }
                if unchecked > 0 {
                    out = out.text(&format!(
                        "; {unchecked} more start {} not checked within the timeline budget",
                        noun(unchecked)
                    ));
                } else {
                    out = out.text("; further states not checked within the timeline budget");
                }
                out
            }
        }
    }
}

/// Where a run within a bound is held: a state it reaches, or a transition
/// step whose calls or blocking effects wait past the bound.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum StallAt<'m> {
    /// A state of the machine.
    State(State<'m>),
    /// A transition step of the machine.
    Step(StepRef<'m>),
}

impl<'m> StallAt<'m> {
    /// The machine this stalling state or step belongs to.
    pub(crate) const fn machine(&self) -> MachineRef<'m> {
        match self {
            StallAt::State(state) => state.machine(),
            StallAt::Step(step) => step.machine(),
        }
    }

    /// How a finding names this stalling state or step.
    fn named(&self) -> CitedText<Cited> {
        match self {
            StallAt::State(state) => CitedText::new().cite(state.path()),
            StallAt::Step(step) => CitedText::new().text("step ").then(&step.said()),
        }
    }
}

/// Why a run within a bound is held at a state or step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Stall<'m> {
    /// No transition leaves it.
    Terminal,
    /// A transition from it takes the instance out of the machine.
    Exit,
    /// Every transition from it goes to no state of the machine's sort.
    Unsorted,
    /// No transition on a timer's event leaves it, and it waits on no receiver.
    Untimed,
    /// Its timer transitions are guarded and may not leave it.
    GuardedTimer,
    /// A run returns to it before it reaches the target.
    Loop,
    /// What it waits may pass the bound.
    Waits(Overrun<'m>),
}

impl Stall<'_> {
    /// What holds a run at `at`, citing it.
    fn held_at(&self, at: StallAt<'_>) -> CitedText<Cited> {
        let (before, after) = match self {
            Stall::Terminal => ("no transition leaves ", CitedText::<Cited>::new()),
            Stall::Exit => (
                "a transition takes the instance out of the machine from ",
                CitedText::new(),
            ),
            Stall::Unsorted => (
                "a transition goes to no state of the machine from ",
                CitedText::new(),
            ),
            Stall::Untimed => ("no transition on a timer's event leaves ", CitedText::new()),
            Stall::GuardedTimer => (
                "no transition on a timer's event is guaranteed to leave ",
                CitedText::new(),
            ),
            Stall::Loop => ("a run comes back to ", CitedText::new()),
            Stall::Waits(overrun) => match overrun.waits() {
                Some(waits) => ("", CitedText::new().text(" waits ").then(&waits)),
                None => match at {
                    StallAt::State(_) => (
                        "the waits along a run from ",
                        CitedText::new().text(" may add to more than the bound"),
                    ),
                    StallAt::Step(_) => (
                        "the waits of ",
                        CitedText::new().text(" may add to more than the bound"),
                    ),
                },
            },
        };
        (CitedText::new().text(before))
            .then(&at.named())
            .then(&after)
    }
}

/// Why what a run or a call waits may pass its bound.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Overrun<'m> {
    /// The waits along the slowest run from it may add to more than the bound.
    Late,
    /// It waits on a call or a send whose receiver has no bound, and no limit caps the wait.
    Unanswered {
        /// Where the call or the send arrives.
        by: Arrival<'m>,
    },
    /// It waits on a call that blocks, which no limit caps.
    Blocks {
        /// The effect that blocks.
        effect: NodePath,
        /// The effect the step calls, where it reaches the blocking one.
        through: Option<NodePath>,
    },
    /// It waits on a receiver whose wait comes back to a step it is already waiting in.
    Cycle {
        /// Each arrival of the cycle, from the first one the wait comes back to.
        through: Box<[Arrival<'m>]>,
    },
}

impl Overrun<'_> {
    /// What it waits on, where it is a receiver that gives no bound; none where the waits only add up.
    fn waits(&self) -> Option<CitedText<Cited>> {
        match self {
            Overrun::Late => None,
            Overrun::Unanswered { by } => Some(
                (CitedText::new().text("on "))
                    .cite(by.receiver().path())
                    .text(", which has no bound, and no limit caps the wait"),
            ),
            Overrun::Blocks { effect, through } => {
                let blocked = (CitedText::new().text("on ")).cite(effect.clone());
                let blocked = match through {
                    Some(through) => blocked
                        .text(", which blocks, reached through ")
                        .cite(through.clone()),
                    None => blocked.text(", which blocks"),
                };
                Some(blocked.text(", and no limit caps the wait"))
            }
            Overrun::Cycle { through } => {
                let mut each = CitedText::new().text("on ");
                for (at, arrival) in through.iter().enumerate() {
                    if at > 0 {
                        each = each.text(", ");
                    }
                    each = each.cite(arrival.receiver().path());
                }
                let back = through.first().map(Arrival::receiver);
                each = each.text(", whose waits come back to ");
                Some(match back {
                    Some(first) => each.cite(first.path()),
                    None => each,
                })
            }
        }
    }
}

/// The value a model gives each value a goal read, by what it stands for
/// in the interpreter's words, bound to its model.
pub(crate) type ModelReads<'m> = Vec<(CitedText<Cited>, ModelValue<'m>)>;

impl<'m> Verdict<'m> {
    /// Whether the goal is left open: it is not decided, or is a law the
    /// design states not shown to follow or to be able to hold.
    pub(crate) const fn is_open(&self) -> bool {
        matches!(
            self,
            Verdict::Undecided(_)
                | Verdict::Faulted(_)
                | Verdict::Concluded(Concluded::Holds(Evidence::Stated {
                    fits: Fits::Undecided(_),
                    ..
                }))
        )
    }

    /// What it concludes.
    ///
    /// # Errors
    /// Why it concludes nothing.
    pub(crate) fn concluded(self) -> Concluding<'m> {
        match self {
            Verdict::Concluded(said) => Ok(said),
            Verdict::Undecided(why) => Err(why.into()),
            Verdict::Faulted(fault) => Err(fault.into()),
        }
    }

    /// Why it concludes nothing, none where it does.
    pub(crate) fn unsaid(&self) -> Option<CitedText<Cited>> {
        match self {
            Verdict::Concluded(_) => None,
            Verdict::Undecided(why) => Some(why.reason()),
            Verdict::Faulted(fault) => {
                Some((CitedText::new().text("the checker failed to ask it: ")).then(fault))
            }
        }
    }

    /// Whether the goal is a law the design states, not shown to follow from
    /// the rest of it.
    pub(crate) const fn is_stated(&self) -> bool {
        let Verdict::Concluded(Concluded::Holds(evidence)) = self else {
            return false;
        };
        matches!(evidence, Evidence::Stated { .. })
    }

    /// Whether the goal is such a law, and it is not decided whether it can
    /// hold with what else the design states.
    pub(crate) const fn fits_unknown(&self) -> bool {
        let Verdict::Concluded(Concluded::Holds(evidence)) = self else {
            return false;
        };
        matches!(
            evidence,
            Evidence::Stated {
                fits: Fits::Undecided(_),
                ..
            }
        )
    }
}

impl<'m> Evidence<'m> {
    /// That the goal holds by the tables of its machine and each of `by`.
    pub(crate) fn all(by: &[Evidence<'m>]) -> Evidence<'m> {
        if by.is_empty() {
            return Evidence::Computed;
        }
        Evidence::Proved {
            laws: by.iter().flat_map(Evidence::laws).collect(),
            assumed: by.iter().flat_map(Evidence::assumed).collect(),
            stated: by.iter().flat_map(Evidence::stated).collect(),
            contracts: by.iter().flat_map(Evidence::contracts).copied().collect(),
        }
    }

    /// That the solver proved the goal from `used` of what it was given.
    pub(crate) fn proved(used: &[Source<'m>]) -> Evidence<'m> {
        let said = used.iter().filter_map(Source::stated_law);
        let (taken, stated): (Vec<_>, Vec<_>) = said.partition(Declared::is_assumed);
        let mut assumed: Vec<_> = used.iter().filter_map(Source::assumed_rule).collect();
        assumed.extend(taken);
        Evidence::Proved {
            laws: used.iter().filter_map(Source::law_of).collect(),
            assumed,
            stated,
            contracts: used.iter().filter_map(Source::contract_of).collect(),
        }
    }
}

impl<'m> Witness<'m> {
    /// What evaluation's answer on a refinement under a solver's model
    /// confirms: a break with the part that fails, then what `reads` gives
    /// the model read, or why the model is none.
    pub(crate) fn broken(
        met: Met<'m>,
        reads: impl FnOnce() -> ModelReads<'m>,
    ) -> Result<Witness<'m>, NoTerm<'m>> {
        match Concluded::of_met(met) {
            Ok(Concluded::Breaks(Witness::Computed(part))) => match part.into_value() {
                Ok(whole) => Ok(Witness::Value(whole, reads())),
                Err(partial) => Ok(Witness::Computed(partial)),
            },
            Ok(Concluded::Breaks(witness)) => Ok(witness),
            Ok(Concluded::Holds(_)) => Err(NoTerm::UNCONFIRMED),
            Err(why) => Err(why),
        }
    }

    /// This, under a model whose step's calls' rules hold only as
    /// `assumed` says, where it says any.
    pub(crate) fn assuming(self, assumed: Option<Assumed<'m>>) -> Witness<'m> {
        match assumed {
            Some(assumed) => Witness::Assuming(Box::new(self), assumed),
            None => self,
        }
    }

    /// That the givens `used` cannot all hold at once, by the rules of the
    /// calls among them.
    pub(crate) fn contradicts(used: &[Source<'m>]) -> Witness<'m> {
        Witness::Contradicts(each_once(used.iter().filter_map(Source::called_rule)))
    }

    /// That a law cannot hold with the givens `used`, by the rules and the
    /// contracts among them, each named once.
    pub(crate) fn against(used: &[Source<'m>], at: ModelReads<'m>) -> Witness<'m> {
        let mut stated: Vec<Declared<'m, Any>> = Vec::new();
        for source in used {
            let rule = (source.called_rule()).or_else(|| source.stated_law());
            let of = rule.map(Declared::any).or_else(|| source.contract_of());
            if let Some(of) = of.filter(|of| !stated.contains(of)) {
                stated.push(of);
            }
        }
        Witness::Against(stated, at)
    }

    /// That the givens `used` of a definition's call cannot all hold at
    /// once, by the rules among them: its own and those of its calls.
    pub(crate) fn contradicts_stated(used: &[Source<'m>]) -> Witness<'m> {
        Witness::Contradicts(each_once(used.iter().filter_map(Source::stated_rule)))
    }
}

/// Each of `rules` once, in the order they come.
fn each_once<'m>(
    rules: impl Iterator<Item = Declared<'m, kind::Rule>>,
) -> Vec<Declared<'m, kind::Rule>> {
    let mut each = Vec::new();
    for rule in rules {
        if !each.contains(&rule) {
            each.push(rule);
        }
    }
    each
}
