//! Why a goal is not decided, sealed.

use std::fmt::Write as _;

use fair_base::{Cited, CitedText};
use fair_interp::interp::readback::{OneEach, TakingParts, Unconfirmed};
use fair_interp::interp::session::Condition;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::State;
use fair_solve::{SearchTrace, Unknown};

use super::{BlockerKind, Evidence, ModelReads, Uncomputed, What, Witness, cited_list, read_shown};
use crate::lower::Unlowered;

/// Diagnostic trace attached when a solver search ends unanswered.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SolverTrace {
    /// Solver pass (`"held"`, `"whole"`, or `"timeline"`).
    pub(crate) pass: &'static str,
    /// What it asked, as [`AttemptProfile`](crate::AttemptProfile) names it.
    pub(crate) stage: &'static str,
    /// Halted search counters captured by `fair-solve`.
    pub(crate) trace: SearchTrace,
    /// Up to 5 largest given-source categories in the goal scope.
    pub(crate) top_givens: Vec<(String, usize)>,
}

impl SolverTrace {
    fn format_detail(&self, is_search_limit: bool) -> String {
        let t = &self.trace;
        let mut out = String::new();
        let _ = write!(out, "pass={}", self.pass);
        if self.pass != "timeline" {
            let _ = write!(out, ", stage={}", self.stage);
        }
        let _ = write!(
            out,
            ", owing={}, work={}/{}",
            t.owing, t.work_spent, t.budget_start
        );
        if let Some((theory, work)) = t.dominant_theory() {
            let _ = write!(out, ", dominant={theory} ({work})");
        }
        let _ = write!(
            out,
            ", theory eq={} arith={} diff={} inst={} proof={}",
            t.equality_work, t.arith_work, t.differences_work, t.instances_work, t.proof_work
        );
        let _ = write!(
            out,
            ", runs={} rounds={} conflicts={} woke={} held={} givens={} lits={} E={} F={} ite={}",
            t.sat_runs,
            t.rounds,
            t.theory_conflicts,
            t.woken_parts,
            t.held_entered,
            t.givens,
            t.lits_created,
            t.everys,
            t.foralls,
            t.ites
        );
        if t.give_ups > 0 {
            let _ = write!(out, " give_ups={}", t.give_ups);
        }
        if !self.top_givens.is_empty() {
            out.push_str("; top givens: ");
            for (idx, (name, count)) in self.top_givens.iter().enumerate() {
                if idx > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "{name}={count}");
            }
        }
        if is_search_limit {
            out.push_str("; raise with --work-limit or inspect with design profile");
        } else {
            out.push_str("; inspect with design profile");
        }
        out
    }
}

/// Diagnostic trace attached when a progress timeline exceeds its point budget.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TimelineTrace {
    /// Timeline points allocated before halting.
    pub(crate) points_used: usize,
    /// Per-start timeline point limit in effect.
    pub(crate) points_limit: usize,
}

/// Why a goal is not decided: the design's reasons and the budgets, never
/// a fault of the checker.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Blocker<'m> {
    /// The solver has no answer: a limit, not a fault.
    Solver(Unknown, Option<Box<SolverTrace>>),
    /// The goal, or something it was given, has no meaning for the solver,
    /// for a reason of the design. A model was found or the question not
    /// asked.
    Unlowered(Unlowered<'m>),
    /// The goal, or something it was given, has no meaning for the solver,
    /// for a reason of the design the interpreter gives in its words.
    Unmeant(CitedText<Cited>),
    /// The rules of a call limit a place or its result and none states what that is, in
    /// the interpreter's words: no search finds it.
    Unsaid(CitedText<Cited>),
    /// What another function, this one, promises of one the goal reads was not
    /// given it, in the interpreter's words, and a model was found.
    LeftOut(Declared<'m, kind::CallableDecl>, CitedText<Cited>),
    /// No tactic reads a goal of its form yet.
    NoTactic,
    /// Evaluation does not compute what the goal reads, or the goal under a
    /// model the solver found that breaks it, for this reason.
    Uncomputed(Uncomputed<'m>),
    /// Evaluation under a model the solver found computes otherwise than
    /// the solver: the solver reads this part more loosely.
    Unconfirmed(Loosely<'m>),
    /// This breaks it, if functions that meet all that the design states may give the
    /// calls no body gives what they give there, and none are found that do. With what
    /// each gave there, where each gave one value alone.
    Unshown(Box<Witness<'m>>, Option<OneEach<'m>>),
    /// No answer that was tried is shown to meet a contract, or each fails at these
    /// inputs.
    NoAnswer(Option<Box<Witness<'m>>>),
    /// The answer the design states is not shown to meet this one condition, for this
    /// reason, with what to write so that it can be.
    NotMet(Condition<'m>, Box<Blocker<'m>>, &'static str),
    /// Each model the solver found that breaks it rests on a value the
    /// step's calls leave open, up to the limit on such models.
    Refinements(usize),
    /// Each model the solver found gave a function the checker computes a
    /// value other than the one it computes, up to the solver's limit.
    /// The function is named in the interpreter's words.
    Unsettled(CitedText<Cited>, Unknown, Option<Box<SolverTrace>>),
    /// The solver found a model that breaks it only where a call writes a
    /// place it may write whatever it does, for the reason the interpreter words.
    Open(CitedText<Cited>),
    /// The solver found a model that breaks it, and the model reads a place
    /// a call of the step writes with no rule that gives its value, as
    /// the interpreter words it.
    Unstated(CitedText<Cited>),
    /// A run's timeline passed its budget of time points.
    Timeline(TimelineTrace),
    /// The search for values where a law of ops with no body cannot hold
    /// tried it at this many values of its variables and settled none.
    Rounds(usize),
    /// The search held what no body gives to values under which the law or the
    /// contract fails nowhere, but could not show those values meet what else is
    /// stated at every value of its variables, or together at each call.
    Unwitnessed,
    /// What else is stated of the ops with no body cannot hold at the
    /// law's calls even without the law.
    Clashing,
    /// It holds at each value of what it reads up to a size, and is not
    /// shown past it.
    UpTo {
        /// The size.
        size: usize,
        /// Whether `via upto` may state it.
        sizable: bool,
        /// Why it is not shown past it.
        why: CitedText<Cited>,
    },
    /// No run of up to this many steps over values up to this size breaks it,
    /// and longer ones may, for this reason: where it is asked of a step, from
    /// a state none of them reached.
    Runs {
        /// How many, and how large.
        size: usize,
        /// Whether it is asked of a step.
        of_step: bool,
        /// Why it is not shown past it.
        why: CitedText<Cited>,
    },
    /// A run can go on from these states only as what its machine holds then
    /// allows, and no run that changes anything, of up to this many steps over
    /// values up to this size, is held in one, where any were followed.
    Held(Vec<State<'m>>, Option<usize>),
    /// Results of the ops with no body that meet all that is stated of them
    /// are found at each value up to this size, and are not shown past it for
    /// this reason.
    Fitting(usize, CitedText<Cited>),
    /// The small values of what it reads do not answer it, for the first
    /// reason, and it is not decided else, for the second.
    Unsized(CitedText<Cited>, CitedText<Cited>),
    /// No value meets all that these state, so it would hold whatever it says.
    Unmet(Unmet<'m>),
    /// It holds at each value of what it reads up to the first size, and the
    /// values up to the second, which it is stated to be checked to, are
    /// more than the check computes it at.
    Short(usize, usize),
}

/// What no value meets together.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Unmet<'m> {
    /// Each contract, rule and type among it, as a message names it.
    pub(crate) stated: Vec<CitedText<Cited>>,
    /// Each contract among it.
    pub(crate) contracts: Vec<Declared<'m, Any>>,
}

impl<'m> Unmet<'m> {
    /// Notes that it rests on what `by` does too.
    pub(crate) fn rests_on(&mut self, by: &Evidence<'m>) {
        self.contracts.extend(by.contracts());
        let contracts = by.contracts().iter().map(Declared::path);
        let stated = by.stated().into_iter().map(|rule| rule.path());
        for path in contracts.chain(stated) {
            let said = CitedText::new().cite(path);
            if !self.stated.contains(&said) {
                self.stated.push(said);
            }
        }
    }
}

/// The part of a goal the solver reads more loosely than evaluation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Loosely<'m> {
    /// The goal itself: the solver found these values that break it, and
    /// evaluation does not show that they do, as it says.
    Goal(Unconfirmed, ModelReads<'m>),
    /// What the solver was asked, which says less than the design states: no
    /// values it finds are evaluated.
    Asked,
    /// What the goal states of every value of a type, which the solver was
    /// asked at a few: no values it finds are evaluated.
    EveryValue,
    /// The parts of the step's taking the solver holds true, which
    /// evaluation with its values computes false.
    Taking(TakingParts<'m>),
}

impl Loosely<'_> {
    /// Whether it is the goal itself, and no part of a step's taking.
    pub(crate) const fn is_of_goal(&self) -> bool {
        match self {
            Loosely::Goal(..) | Loosely::Asked | Loosely::EveryValue => true,
            Loosely::Taking(_) => false,
        }
    }

    /// Why what the solver found does not decide the goal.
    fn said(&self) -> CitedText<Cited> {
        match self {
            Loosely::Goal(said, reads) => CitedText::new()
                .text("the solver found values that break it, and ")
                .text(match said {
                    Unconfirmed::Holds => "evaluation with them shows it holds",
                    Unconfirmed::NotOfType => "they are not of their types",
                    Unconfirmed::Uncomputed => "evaluation does not compute it with them",
                })
                .then(&read_shown(": ", reads)),
            Loosely::Asked => CitedText::new().text(
                "what the solver found rests on a question that says less than the design states",
            ),
            Loosely::EveryValue => CitedText::new().text(
                "it turns on what is stated of every value of a type, and the solver was asked that at a few alone: say it of the members of a set, or by a definition, where one says the same",
            ),
            Loosely::Taking(parts) => CitedText::new()
                .text("the solver found values under which ")
                .then(&parts.said())
                .text(if parts.several() {
                    " hold, and evaluation with them computes them false"
                } else {
                    " holds, and evaluation with them computes it false"
                }),
        }
    }
}

impl<'m> Blocker<'m> {
    /// The kind of blocker that left the goal undecided.
    pub(crate) const fn kind(&self) -> BlockerKind {
        match self {
            Blocker::Solver(..) => BlockerKind::Solver,
            Blocker::Unlowered(_) => BlockerKind::Unlowered,
            Blocker::Unmeant(_) | Blocker::Unsaid(_) | Blocker::LeftOut(..) => BlockerKind::Unmeant,
            Blocker::NoTactic => BlockerKind::NoTactic,
            Blocker::Uncomputed(_) => BlockerKind::Uncomputed,
            Blocker::Unconfirmed(_) => BlockerKind::Unconfirmed,
            Blocker::Unshown(..) => BlockerKind::Unshown,
            Blocker::NoAnswer(_) => BlockerKind::NoAnswer,
            Blocker::NotMet(_, why, _) => why.kind(),
            Blocker::Refinements(_) => BlockerKind::Refinements,
            Blocker::Unsettled(..) => BlockerKind::Unsettled,
            Blocker::Open(_) => BlockerKind::Open,
            Blocker::Unstated(_) => BlockerKind::Unstated,
            Blocker::Timeline(_) => BlockerKind::Timeline,
            Blocker::Rounds(_) => BlockerKind::Rounds,
            Blocker::Unwitnessed => BlockerKind::Unwitnessed,
            Blocker::Clashing => BlockerKind::Clashing,
            Blocker::UpTo { .. }
            | Blocker::Runs { .. }
            | Blocker::Held(_, Some(_))
            | Blocker::Fitting(..)
            | Blocker::Short(..) => BlockerKind::UpTo,
            Blocker::Unsized(..) | Blocker::Held(_, None) => BlockerKind::Unsized,
            Blocker::Unmet(_) => BlockerKind::Unmet,
        }
    }

    /// Whether the solver may decide the goal where it reads fewer bodies: it
    /// ran out of work, or its models did not settle.
    const fn is_of_work(&self) -> bool {
        match self {
            Blocker::Unconfirmed(of) => of.is_of_goal(),
            _ => matches!(
                self,
                Blocker::Solver(..)
                    | Blocker::Unsettled(..)
                    | Blocker::NoAnswer(_)
                    | Blocker::Refinements(_)
                    | Blocker::UpTo { .. }
            ),
        }
    }

    /// What to write so that a goal it blocks can be decided, where `of` may name the
    /// rules that show the goal: nothing where the definitions the goal is asked by make
    /// no difference.
    pub(crate) fn hint(&self, of: Declared<'m, Any>) -> &'static str {
        if !self.is_of_work() {
            ""
        } else if of.holds_by().is_empty() {
            "; state what it rests on as a rule under each function it turns on, and name those by `via holds_by { rules = { … } }` under it"
        } else {
            "; what `via holds_by` names does not show it"
        }
    }

    /// Whether stating an answer (`via met_by`, `interim`, or naming the type)
    /// may settle a contract or refinement this blocks.
    const fn may_be_answered(&self) -> bool {
        self.is_of_work()
            || matches!(
                self,
                Blocker::Unwitnessed
                    | Blocker::Unlowered(_)
                    | Blocker::Unmeant(_)
                    | Blocker::Uncomputed(_)
            )
    }

    /// What to write so that a contract it blocks, of which no answer is stated, can be decided:
    /// nothing where an answer makes no difference.
    pub(crate) fn hint_of_an_answer(&self) -> &'static str {
        if self.may_be_answered() {
            "; state an answer that meets it, by `via met_by { answer = … }` under it"
        } else {
            ""
        }
    }

    /// What to write so that a hole contract it blocks can be decided: nothing where an
    /// `interim` makes no difference.
    pub(crate) fn hint_of_an_interim(&self) -> &'static str {
        if self.may_be_answered() {
            "; name a value that meets it with `interim`"
        } else {
            ""
        }
    }

    /// What to write so that an inline refinement it blocks can be decided: nothing where
    /// naming the type and stating an answer makes no difference.
    pub(crate) fn hint_of_a_named_type(&self) -> &'static str {
        if self.may_be_answered() {
            "; give the type a name with `type` and state an answer on it by `via met_by { answer = … }`"
        } else {
            ""
        }
    }

    /// What to write so that whether a step leaves a place within its type, which it blocks,
    /// can be decided: nothing where the definitions the goal is asked by make no difference.
    pub(crate) fn hint_of_a_place(&self) -> &'static str {
        if self.is_of_work() {
            "; write there what a function gives whose result has that type, and name under the function what shows it, by `via holds_by { rules = { … } }`"
        } else {
            ""
        }
    }

    /// The one rule of a call that blocked it, where one alone did.
    pub(crate) fn call(&self) -> Option<Declared<'m, kind::Rule>> {
        match self {
            Blocker::Unconfirmed(Loosely::Taking(parts))
            | Blocker::Uncomputed(Uncomputed {
                of: What::Taking(parts),
                ..
            }) => parts.sole_call(),
            Blocker::Uncomputed(Uncomputed {
                of: What::Goal | What::Guard,
                ..
            })
            | Blocker::Solver(..)
            | Blocker::Unlowered(_)
            | Blocker::Unmeant(_)
            | Blocker::Unsaid(_)
            | Blocker::LeftOut(..)
            | Blocker::NoTactic
            | Blocker::Unconfirmed(Loosely::Goal(..) | Loosely::Asked | Loosely::EveryValue)
            | Blocker::Unshown(..)
            | Blocker::NoAnswer(_)
            | Blocker::NotMet(..)
            | Blocker::Refinements(_)
            | Blocker::Unsettled(..)
            | Blocker::Open(_)
            | Blocker::Unstated(_)
            | Blocker::Timeline(_)
            | Blocker::Rounds(_)
            | Blocker::Unwitnessed
            | Blocker::Clashing
            | Blocker::UpTo { .. }
            | Blocker::Runs { .. }
            | Blocker::Held(..)
            | Blocker::Fitting(..)
            | Blocker::Unsized(..)
            | Blocker::Unmet(_)
            | Blocker::Short(..) => None,
        }
    }

    /// The cause, as a finding and an open item both say it.
    pub(crate) fn reason(&self) -> CitedText<Cited> {
        match self {
            Blocker::Solver(unknown, Some(trace)) => {
                let base = if unknown.is_search_limit() {
                    "the limit on work of the boolean search".to_owned()
                } else {
                    Unknown::to_string(unknown)
                };
                let detail = trace.format_detail(unknown.is_search_limit());
                CitedText::new().text(&format!("{base} ({detail})"))
            }
            Blocker::Solver(unknown, None) => CitedText::new().text(&Unknown::to_string(unknown)),
            Blocker::Unlowered(why) => why.said(),
            Blocker::Unmeant(why)
            | Blocker::Unsaid(why)
            | Blocker::LeftOut(_, why)
            | Blocker::Open(why)
            | Blocker::Unstated(why) => why.clone(),
            Blocker::NoTactic => CitedText::new().text("no tactic reads a goal of its form yet"),
            Blocker::Timeline(trace) => CitedText::new().text(&format!(
                "the run's timeline passed its size budget ({}/{} points; raise with --timeline-limit)",
                trace.points_used, trace.points_limit
            )),
            Blocker::Rounds(tried) => CitedText::new().text(&format!(
                "the search tried it at {tried} values of its variables, and at each some value of the ops with no body lets it hold"
            )),
            Blocker::Unwitnessed => CitedText::new().text(
                "the values found for the functions with no body are not shown to meet together all that is stated of them",
            ),
            Blocker::Clashing => CitedText::new().text(
                "what else is stated of the ops with no body cannot hold at its calls even without it",
            ),
            Blocker::UpTo { size, sizable, why } => {
                let state = if *sizable {
                    format!("`via upto {{ size = {size} }}` to check it that far alone, or ")
                } else {
                    String::new()
                };
                CitedText::new()
                    .text(&format!(
                        "it holds at every value up to size {size}, and is not shown past it: state {state}what else holds of what it reads; "
                    ))
                    .then(why)
            }
            Blocker::Runs { size, of_step, why } => no_run(*size, *of_step).then(why),
            Blocker::Held(from, size) => may_be_held(from, *size),
            Blocker::Fitting(size, why) => CitedText::new()
                .text(&format!(
                    "results that meet all of it are found at every value up to size {size}, and are not shown past it: state it in the contract of what it reads, or `via upto {{ size = {size} }}` to check it that far alone; "
                ))
                .then(why),
            Blocker::Unmet(by) => unmet(&by.stated),
            Blocker::Unsized(values, why) => values.clone().text("; ").then(why),
            Blocker::Short(reached, asked) => CitedText::new().text(&format!(
                "it holds at every value up to size {reached}, and the values up to size {asked}, which `via upto` asks, are too many to check: state a smaller size, or raise --work-limit"
            )),
            Blocker::Uncomputed(Uncomputed { why, of, .. }) => CitedText::new()
                .text("evaluation does not compute ")
                .then(&match of {
                    What::Goal => CitedText::new().text("it"),
                    What::Taking(parts) => parts.said(),
                    What::Guard => CitedText::new().text("a guard or condition it stands under"),
                })
                .text(": ")
                .then(&why.said()),
            Blocker::Unconfirmed(of) => of.said(),
            Blocker::Unshown(witness, _) => (CitedText::new().text("the solver found that it breaks"))
                .then(&witness.told())
                .text(", and whether functions that meet all that is stated of them can give what that takes is not found: where they cannot, state it in a contract or in a rule"),
            Blocker::NoAnswer(at) => no_answer(at.as_deref()),
            Blocker::NotMet(one, why, hint) => {
                let said = CitedText::new().text("the answer is not shown to meet ");
                let said = match one {
                    Condition::OfResult => said.text("the condition of the result type"),
                    Condition::Rule(rule) => said.cite(rule.path()),
                };
                said.text(": ").then(&why.reason()).text(hint)
            }
            Blocker::Refinements(limit) => CitedText::new().text(&format!(
                "the limit of {limit} models of other inputs the step's calls leave open"
            )),
            Blocker::Unsettled(named, limit, trace) => {
                let base = (CitedText::new().text("the prover has no theory of "))
                    .then(named)
                    .text(
                        ", and the values the checker computes of it one model at a time did not settle within ",
                    )
                    .text(&limit.to_string());
                match trace {
                    Some(trace) => base.text(&format!(" ({})", trace.format_detail(false))),
                    None => base,
                }
            }
        }
    }
}

/// That no run of up to `size` steps breaks a rule, and what to state then:
/// of a rule asked across a step, where `of_step`, one that rules out what
/// breaks it too.
fn no_run(size: usize, of_step: bool) -> CitedText<Cited> {
    let state = if of_step {
        ", or a rule that no state it breaks from meets"
    } else {
        ""
    };
    CitedText::new().text(&format!(
        "no run of up to {size} steps over values up to size {size} breaks it: state `via upto {{ size = {size} }}` to check it that far alone{state}; "
    ))
}

/// That a run may be held in one of `from`, where none of up to `size` steps
/// is, or where the runs over small values do not tell.
fn may_be_held(from: &[State<'_>], size: Option<usize>) -> CitedText<Cited> {
    let from = cited_list(CitedText::new().text("from "), from.iter().map(State::path));
    let said = from.text(" it goes on only as what it holds then allows, and ");
    let said = said.text(&match size {
        Some(size) => format!(
            "no run of up to {size} steps over values up to size {size} that changes anything is held there"
        ),
        None => "runs over small values do not tell".to_owned(),
    });
    said.text(
        ": state by `via rests` where a run may stay, or a case that leaves it whatever it holds",
    )
}

/// Why a contract is open where the answer read off fails at `at`, or no answer is read off.
fn no_answer(at: Option<&Witness<'_>>) -> CitedText<Cited> {
    match at {
        Some(at) => (CitedText::new()
            .text("the contract does not say its answer; the answer read off fails"))
        .then(&at.told()),
        None => CitedText::new().text("the contract does not say its answer"),
    }
}

/// Why a goal that rests on what `by` state, which no value meets, is not
/// decided.
fn unmet(by: &[CitedText<Cited>]) -> CitedText<Cited> {
    let mut said = CitedText::new().text("it would hold whatever it says: ");
    for (nth, one) in by.iter().enumerate() {
        let join = match nth {
            0 => "",
            _ if nth + 1 == by.len() => " and ",
            _ => ", ",
        };
        said = said.text(join).then(one);
    }
    said.text(if by.len() == 1 {
        " states what no value meets"
    } else {
        " state together what no value meets"
    })
}
