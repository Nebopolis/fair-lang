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

use fair_interp::eval::Met;
use fair_interp::interp::case::Ran;
use fair_interp::interp::readback::{BreakingInputs, Clash, TakingParts};

use crate::goal::{Goal, GoalForms, ReachGoal};
use crate::lower::{Fault, NoTerm, Source};
use crate::profile::GoalProfile;

mod blocking;
mod ruling;
mod worded;

pub(crate) use blocking::{Blocker, Loosely, SolverTrace, TimelineTrace};
pub use ruling::{BlockerKind, Decision, EvidenceKind, Ruling};
pub(crate) use worded::Phrase;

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
        todo!()
    }
}

impl Eq for Decided<'_> {}

impl std::fmt::Debug for Decided<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
    }

    /// Attaches a collected [`GoalProfile`] to this decision.
    pub(crate) fn with_profile(mut self, profile: GoalProfile) -> Self {
        todo!()
    }

    /// Profile data collected for this goal when decided by [`crate::Prover::profiling`].
    #[must_use]
    pub fn profile(&self) -> Option<&GoalProfile> {
        todo!()
    }

    /// The goal decided.
    #[must_use]
    pub const fn goal(&self) -> &Goal<'m> {
        todo!()
    }

    /// The sentence a finding or an open item of this verdict says of its
    /// goal, each design name cited.
    #[must_use]
    pub fn words(&self) -> CitedText<Cited> {
        todo!()
    }

    /// Why this goal is not shown, broke, stayed undecided, or faulted, without
    /// repeating the verdict label; `None` when it is shown to hold.
    #[must_use]
    pub fn explanation(&self) -> Option<CitedText<Cited>> {
        todo!()
    }
}

impl<'m> Concluded<'m> {
    /// What evaluation's answer on a refinement concludes: it holds,
    /// vacuously or not, or breaks with the part that fails.
    ///
    /// # Errors
    /// Evaluation did not compute it, for this reason.
    pub(crate) fn of_met(met: Met<'m>) -> Result<Concluded<'m>, NoTerm<'m>> {
        todo!()
    }
}

impl<'m> Concluded<'m> {
    /// What a truth evaluation computed decides: the goal holds where it
    /// is true, and breaks where it is false.
    pub(crate) fn computed(model: &'m Modelled, holds: bool) -> Concluded<'m> {
        todo!()
    }
}

impl<'m> Decided<'m> {
    /// The closed ruling of this verdict, pairing holding verdicts with their evidence kind and
    /// undecided verdicts with their blocker kind.
    #[must_use]
    pub const fn ruling(&self) -> Ruling {
        todo!()
    }

    /// The word of its verdict, which a ledger row says.
    #[must_use]
    pub const fn decision(&self) -> Decision {
        todo!()
    }

    /// The laws of std or of the design a proof of the goal used, none
    /// unless it holds.
    #[must_use]
    pub fn laws(&self) -> Vec<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// The rules by assumption a proof of the goal used, none unless it
    /// holds.
    #[must_use]
    pub fn assumed(&self) -> Vec<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The laws the design states of ops with no body a proof of the goal
    /// used, none unless it holds.
    #[must_use]
    pub fn stated_laws(&self) -> Vec<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The one rule of a call an undecided goal over a step's calls is not
    /// decided on, which its finding is about; none for any other goal or
    /// verdict, and none where the verdict names several parts.
    #[must_use]
    pub fn undecided_call(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The law of the design this goal asks, where nothing else the design
    /// states shows it: a law asked to hold for every input that does not
    /// hold, or a law stated of an op with no body that bodies and
    /// contracts do not imply; none otherwise.
    #[must_use]
    pub fn unproved_law(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }
}

impl<'m> Evidence<'m> {
    /// The kind of evidence this holding verdict rests on.
    pub(crate) const fn kind(&self) -> EvidenceKind {
        todo!()
    }

    /// The laws of std or of the design a proof of the goal used.
    pub(crate) fn laws(&self) -> Vec<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// The rules by assumption a proof of the goal used.
    pub(crate) fn assumed(&self) -> Vec<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The laws the design states of ops with no body a proof of the goal
    /// used.
    pub(crate) fn stated(&self) -> Vec<Declared<'m, kind::Rule>> {
        todo!()
    }
}

impl<'m> Witness<'m> {
    /// The break of `goal` in one sentence: the goal's own words around
    /// what shows it breaks, each design name cited.
    pub(crate) fn words(&self, goal: &Goal<'m>) -> CitedText<Cited> {
        todo!()
    }
}

/// Why evaluation computed no value, where it rests on no error: an error
/// it rests on is the goal's own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Uncomputed<'m> {
    why: ModelNoValue<'m>,
    of: What<'m>,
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
        todo!()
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
        todo!()
    }

    /// The parts and what they read, in the words of evaluation's reason.
    fn said(&self) -> CitedText<Cited> {
        todo!()
    }
}

impl Witness<'_> {
    /// It without what it assumes.
    fn unassumed(&self) -> &Self {
        todo!()
    }

    /// What shows the goal breaks, each design name cited.
    fn shown(&self) -> Phrase {
        todo!()
    }
}

/// The two calls whose order no `do` list says, what depends on it, and what the
/// step reads where it makes both.
fn clash_shown(clash: &Clash<'_>, reads: &ModelReads<'_>) -> CitedText<Cited> {
    todo!()
}

/// What the rule reads where a run breaks it, then the run.
fn run_shown(ran: &Ran<'_>) -> CitedText<Cited> {
    todo!()
}

/// Formats the sentence for [`Witness::Unsent`].
fn unsent_shown(
    record: Declared<'_, kind::Record>,
    to: Declared<'_, kind::Component>,
    step: Option<Pair<'_>>,
) -> CitedText<Cited> {
    todo!()
}

/// `text` with each char a model gives where no text written names one
/// written as an escape of its code.
fn readable(text: &str) -> String {
    todo!()
}

/// Where no state is one a run starts in: ` is false in each state m starts in
/// that keeps q, so no run starts`.
fn unstarted(why: &NoStart<'_>) -> CitedText<Cited> {
    todo!()
}

/// Where a law cannot hold, where it was asked at values of its variables
/// alone, and what it cannot hold with: ` where n = 10 with what f states`.
fn against(stated: &[Declared<'_, Any>], at: &ModelReads<'_>) -> CitedText<Cited> {
    todo!()
}

/// `lead`, then each of `paths` cited, with a comma between each two.
fn cited_list(
    lead: CitedText<Cited>,
    paths: impl IntoIterator<Item = NodePath>,
) -> CitedText<Cited> {
    todo!()
}

/// What a model gives the values `reads` names, after `lead`, or nothing
/// where there are none.
fn read_shown(lead: &str, reads: &ModelReads<'_>) -> CitedText<Cited> {
    todo!()
}

/// Each of `reads`, a name and the words of its value, after `lead`, or
/// nothing where there are none.
fn each_shown(lead: &str, reads: &[(CitedText<Cited>, CitedText<Cited>)]) -> CitedText<Cited> {
    todo!()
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
        /// The rules by assumption the proof used.
        assumed: Vec<Declared<'m, kind::Rule>>,
        /// The laws the design states of ops with no body the proof used.
        stated: Vec<Declared<'m, kind::Rule>>,
    },
    /// The solver found values under which what it asks all holds.
    Satisfied,
    /// It asks nothing: the calls of the step state no rule.
    Unstated,
    /// The step changes nothing it reads.
    Unwritten,
    /// Each model that breaks it rests on a value no rule of the step
    /// states, and such a value keeps what its type asks.
    Kept,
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
    /// A receiver's copy that never catches up: no flow `via latest`
    /// carries the record to it, or a step changes what it copies and sends
    /// none.
    Unsent {
        /// The record the copy is of.
        record: Declared<'m, kind::Record>,
        /// The component that keeps the copy.
        to: Declared<'m, kind::Component>,
        /// The step that sends none, by a state it leaves and an event it
        /// takes, where the flow is there.
        step: Option<Pair<'m>>,
    },
    /// Each name a tuple of declared values that breaks the goal binds,
    /// with the value bound to it.
    Bound(Box<[(Name, Declared<'m, Any>)]>),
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

/// One call in a step reached from a state where its rules cannot hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct UnmetCall<'m> {
    /// Cited name of the called effect or op, or `None` for a writing definition's own rules.
    pub(crate) callee: Option<CitedText<Cited>>,
    /// Values read in the counterexample state.
    pub(crate) reads: ModelReads<'m>,
    /// Optional assumption note if confirming prior calls depended on an uncalled op result.
    pub(crate) assumed: Option<Assumed<'m>>,
}

impl UnmetCall<'_> {
    fn shown(&self) -> CitedText<Cited> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// How a finding names this stalling state or step.
    fn named(&self) -> CitedText<Cited> {
        todo!()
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
        todo!()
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
        todo!()
    }
}

/// The value a model gives each value a goal read, by what it stands for
/// in the interpreter's words, bound to its model.
pub(crate) type ModelReads<'m> = Vec<(CitedText<Cited>, ModelValue<'m>)>;

impl Verdict<'_> {
    /// Whether the goal is left open: it is not decided, or is a law the
    /// design states not shown to follow or to be able to hold.
    pub(crate) const fn is_open(&self) -> bool {
        todo!()
    }

    /// Why it concludes nothing, none where it does.
    pub(crate) fn unsaid(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// Whether the goal is a law the design states, not shown to follow from
    /// the rest of it.
    pub(crate) const fn is_stated(&self) -> bool {
        todo!()
    }
}

impl<'m> Evidence<'m> {
    /// That the solver proved the goal from `used` of what it was given.
    pub(crate) fn proved(used: &[Source<'m>]) -> Evidence<'m> {
        todo!()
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
        todo!()
    }

    /// This, under a model whose step's calls' rules hold only as
    /// `assumed` says, where it says any.
    pub(crate) fn assuming(self, assumed: Option<Assumed<'m>>) -> Witness<'m> {
        todo!()
    }

    /// That the givens `used` cannot all hold at once, by the rules of the
    /// calls among them.
    pub(crate) fn contradicts(used: &[Source<'m>]) -> Witness<'m> {
        todo!()
    }

    /// That a law cannot hold with the givens `used`, by the rules and the
    /// contracts among them, each named once.
    pub(crate) fn against(used: &[Source<'m>], at: ModelReads<'m>) -> Witness<'m> {
        todo!()
    }

    /// That the givens `used` of a definition's call cannot all hold at
    /// once, by the rules among them: its own and those of its calls.
    pub(crate) fn contradicts_stated(used: &[Source<'m>]) -> Witness<'m> {
        todo!()
    }
}
