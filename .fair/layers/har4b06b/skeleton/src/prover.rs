//! The prover: each goal form decided by its tactics in order, evaluation
//! first where it computes the goal, and the solver after it.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::num::{NonZeroU64, NonZeroUsize};
use std::sync::{Mutex, PoisonError};

use fair_lang_base::Reported;

use fair_interp::eval::{Eval, Met};
use fair_interp::interp::handles::Given;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::readback::{OpenValues, ReadBack};
use fair_interp::interp::session::{Interpreting, OverDesign, OverMachine, SkolemPlan, Trusted};
use fair_interp::interp::theory::{Theory as _, World};
use fair_sema::model::declared::{Declared, ObligationRef, kind};
use fair_sema::model::handles::{Branded, MachineRef, Own, State, StepRef, StepTaking};
use fair_sema::model::start::Start;
use fair_sema::model::value::{ModelNoValue, ModelValue};
use fair_sema::term::Contract;
use fair_terms::TermRef;
use fair_value::EvalValue;

use crate::goal::{
    self, CanTake, CaseTaken, Describes, Disjoint, ForInputs, Goal, GoalForms, Holds, LeftWithin,
    Meets, Narrows, OverDeclared, OverModel, PairCovered, ReachGoal, Starts, StepGoal,
};
use crate::lower::{
    self, Asking, Concluding, Guards, KeepsCalls, Machine, NoTerm, Satisfied, Solving, Source,
    Taken,
};
use crate::small::{self, Silence, Small, Tabled};
use crate::verdict::{
    Blocker, Concluded, Decided, Evidence, Fits, ModelReads, NoStart, Verdict, Witness,
};

/// Decides a goal by computing it, with nothing beyond the design read.
struct ByEval<'a> {
    eval: Eval<'a>,
}

impl<'a> ByEval<'a> {
    fn over(prover: &Prover<'a>) -> ByEval<'a> {
        todo!()
    }

    /// Whether what an attribute type's `via attr` says computes.
    fn describes(goal: Describes<'a>) -> Option<Concluding<'a>> {
        todo!()
    }

    /// The value of `term`, where its body is sound and it computes.
    fn value(&mut self, term: Option<TermRef<'a>>) -> Option<ModelValue<'a>> {
        todo!()
    }

    /// Whether a rule no step is held to computes true, where its parts
    /// compute.
    fn holds(&mut self, goal: Holds<'a>) -> Option<Concluded<'a>> {
        todo!()
    }

    /// Whether the value written is within the value inherited.
    fn narrows(&mut self, goal: &Narrows<'a>) -> Option<Concluded<'a>> {
        todo!()
    }

    /// Whether the value meets its refinement, where it computes.
    fn meets(&mut self, goal: &Meets<'a>) -> Met<'a> {
        todo!()
    }

    /// Two steps that both take a pair whatever holds break it on the
    /// first pair both take.
    fn disjoint(goal: &Disjoint<'a>) -> Option<Concluded<'a>> {
        todo!()
    }

    /// A pair no step takes breaks it, and one a step always takes holds.
    fn pair_covered(goal: &PairCovered<'a>) -> Option<Concluded<'a>> {
        todo!()
    }

    /// A case the cases above take every value of is never taken.
    fn case_taken(goal: &CaseTaken<'a>) -> Option<Concluded<'a>> {
        todo!()
    }

    /// The rule over the model, computed once: the model is the same in
    /// every state.
    fn over_model(&mut self, goal: OverModel<'a>) -> Concluding<'a> {
        todo!()
    }

    /// The rule over a std record's declared values, for each tuple of
    /// them whose latest-declared member is `goal.at`'s last: it breaks on the
    /// first false tuple, else is not decided on the first that does not
    /// compute, else rests on the error of the first member whose line
    /// holds one, else holds.
    fn over_declared(&mut self, goal: &OverDeclared<'a>) -> Concluding<'a> {
        todo!()
    }
}

/// What the search for values where a law of ops with no body cannot hold
/// found.
enum Sought<'a> {
    /// Values where it cannot hold, as this shows.
    Cannot(Witness<'a>),
    /// None: under what the ops last gave, it fails at no value, or it
    /// has no variables and can hold.
    Held,
    /// It stopped before either, for this reason.
    Unsettled(Blocker<'a>),
}

impl<'a> Sought<'a> {
    /// The search stopped for `why`: a solver work-budget exhaustion propagates
    /// as undecided so the check never silently passes on a timeout; other
    /// consistency blockers stay unsettled, and design/checker failures propagate.
    fn unsettled(why: NoTerm<'a>) -> Result<Sought<'a>, NoTerm<'a>> {
        todo!()
    }
}

/// Whether a law can hold at the values asked: what the ops with no body
/// gave where it can, or the givens that show it cannot.
enum HeldAt<'a> {
    /// It can, where each op gave this.
    Can(OpenValues),
    /// It cannot, by these givens.
    Cannot(Vec<Source<'a>>),
}

/// The rule `rule`, opened, or why it cannot be.
pub(crate) fn contract(rule: Declared<'_, kind::Rule>) -> Result<Contract<'_>, NoTerm<'_>> {
    todo!()
}

/// The solver's work that takes as long as one step of [`Shows`].
const SOLVER_WORK_A_STEP: u64 = 20;

/// One in this many of the solver's work is what it is first given.
const FIRST_SHARE: u64 = 64;

/// One in this many of the work on a law is left, once it is not shown to
/// follow from the rest of the design, to ask whether it can hold with it.
const LEFT_TO_STATE: u64 = 3;

/// Work and timeline budgets for one prover run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ProverLimits {
    work_budget: u64,
    timeline_points: usize,
}

impl ProverLimits {
    /// Default per-goal solver work budget.
    pub const DEFAULT_WORK_BUDGET: u64 = fair_solve::DEFAULT_BUDGET;

    /// Default per-start timeline point budget for progress checks.
    pub const DEFAULT_TIMELINE_POINTS: usize = crate::timeline::MOST_POINTS;

    /// Default prover limits.
    #[must_use]
    pub const fn defaults() -> Self {
        todo!()
    }

    /// Whether every limit is at its default value.
    #[must_use]
    pub const fn is_default(self) -> bool {
        todo!()
    }

    /// The most steps [`Shows`] takes for a goal the solver leaves open.
    pub(crate) const fn shown_steps(self) -> u64 {
        todo!()
    }

    /// The most terms evaluation reads to compute a goal the solver leaves open
    /// at its small values, or along small runs.
    pub(crate) const fn steps(self) -> u64 {
        todo!()
    }

    /// The most it reads to find a run that takes a step: one is enough.
    pub(crate) const fn taken_steps(self) -> u64 {
        todo!()
    }

    /// The most it reads for a goal stated to be checked up to a size.
    pub(crate) const fn stated_steps(self) -> u64 {
        todo!()
    }

    /// Per-goal solver work budget.
    #[must_use]
    pub const fn work_budget(self) -> u64 {
        todo!()
    }

    /// Per-start timeline point budget for progress checks.
    #[must_use]
    pub const fn timeline_points(self) -> usize {
        todo!()
    }

    /// Returns a copy with the per-goal solver work budget set to `work_budget`.
    #[must_use]
    pub const fn with_work_budget(mut self, work_budget: NonZeroU64) -> Self {
        todo!()
    }

    /// Returns a copy with the per-start timeline point budget set to `timeline_points`.
    #[must_use]
    pub const fn with_timeline_points(mut self, timeline_points: NonZeroUsize) -> Self {
        todo!()
    }
}

impl Default for ProverLimits {
    fn default() -> Self {
        todo!()
    }
}

/// Decides a goal by asking the solver whether its facts and what is
/// known of the values it reads imply it. A goal that reads a term of a
/// type no built theory holds is undecided naming the theory.
#[derive(Clone, Copy)]
struct BySolver<'p, 'a> {
    within: &'a Interpreted,
    guards: &'p GuardsTaken<'a>,
    verified: &'p VerifiedReturns<'a>,
    verifying: &'p [Declared<'a, kind::CallableDecl>],
    hit_cycle: Option<&'p Cell<bool>>,
    /// Shared remaining work budget for the current goal across all sub-solves.
    budget: &'p Cell<u64>,
    /// Per-goal work limit used when launching independent cached obligations.
    limit: u64,
    /// The laws the goal rests on.
    trusted: Trusted,
}

/// How the guard of each case asked so far lets it be taken.
struct GuardsTaken<'a> {
    held: Mutex<BTreeMap<StepRef<'a>, Taken<'a>>>,
    /// How many guards were asked of the solver.
    #[cfg(test)]
    asked: std::sync::atomic::AtomicUsize,
}

/// Cached unconditional verification status of pure callables and their
/// body obligations so callers can assume verified return-type refinements
/// without re-proving function bodies.
struct VerifiedReturns<'a> {
    callables: Mutex<BTreeMap<Declared<'a, kind::CallableDecl>, bool>>,
    obligations: Mutex<Option<HashMap<ObligationRef<'a>, bool>>>,
}

impl<'a> VerifiedReturns<'a> {
    const fn new() -> Self {
        todo!()
    }

    fn record_obligation(&self, obligation: ObligationRef<'a>, ok: bool) {
        todo!()
    }

    fn obligation(&self, obligation: ObligationRef<'a>) -> Option<bool> {
        todo!()
    }
}

/// Whether a `Meets` verdict is shown without any law or rule the design
/// states and no goal shows.
fn is_unconditionally_verified(res: &Concluding<'_>) -> bool {
    todo!()
}

/// A rule's truth confirmed by evaluation under the model the solver found:
/// it holds where `wants` is true and breaks where it is false.
fn rule_shown<'m, W: World<'m>>(
    model: &'m fair_sema::model::Modelled,
    read: &mut ReadBack<'_, 'm, W, OverDesign>,
    rule: Contract<'m>,
    wants: bool,
) -> Result<Witness<'m>, NoTerm<'m>> {
    todo!()
}

impl<'p, 'a> BySolver<'p, 'a> {
    fn over(prover: &'p Prover<'a>, budget: &'p Cell<u64>, trusted: Trusted) -> BySolver<'p, 'a> {
        todo!()
    }

    /// Runs `f` with a sub-budget capped at `cap` (bounded by the remaining
    /// shared goal budget), deducting only what `f` actually spent.
    fn with_capped_budget<T>(&self, cap: u64, f: impl FnOnce(BySolver<'_, 'a>) -> T) -> T {
        todo!()
    }

    /// Runs `ask` in a fresh solver pass wired to this prover's verified-return oracle,
    /// drawing from and deducting against this goal's shared budget.
    fn solve<T: lower::Settles>(
        &self,
        ask: impl for<'e, 's> Fn(&mut Asking<'a, 'e, 's>) -> T,
    ) -> T {
        todo!()
    }

    /// Whether `of` is a pure non-recursive callable whose transitive callees and
    /// body/value obligations all hold unconditionally, verifying lazily on first
    /// use and caching on `Prover`.
    fn is_return_verified(&self, of: Declared<'a, kind::CallableDecl>) -> bool {
        todo!()
    }

    /// How the guard of the case `step` of `m` lets it be taken, asked in
    /// an engine of its own the first time a goal reads it.
    fn guard<'b>(&self, m: Branded<'a, 'b>, step: Own<'b, StepRef<'a>>) -> Taken<'a> {
        todo!()
    }

    /// Whether the case is taken on some pair, as its guard's answer says.
    fn case_taken(&self, goal: &CaseTaken<'a>) -> Concluding<'a> {
        todo!()
    }

    /// Whether the rule holds in some state its machine starts in, with the
    /// rules that bear on it, and in some with an instance of each machine
    /// those read that runs many.
    fn starts(&self, goal: &Starts<'a>) -> Concluding<'a> {
        todo!()
    }

    /// Whether the rule `rule`, the one `start` asks, holds in each state it
    /// has to hold in for a run to start.
    fn starts_in(&self, rule: Declared<'a, kind::Rule>, start: &Start<'a>) -> Concluding<'a> {
        todo!()
    }

    /// Whether the rule `rule` holds as `start` says. Where the others hold in
    /// no state without it, the goal of the last of those that is asked says so.
    fn starts_so(&self, rule: Declared<'a, kind::Rule>, start: &Start<'a>) -> Concluding<'a> {
        todo!()
    }

    /// What `ask` says of `m` in a session over it, in an engine of
    /// its own.
    fn on_machine<'b>(
        &self,
        m: Branded<'a, 'b>,
        ask: impl for<'e, 's> Fn(
            &mut Asking<'a, 'e, 's>,
            Interpreting<'a, Solving<'a, 'e, 's>, OverMachine<'a, 'b>>,
        ) -> Concluding<'a>,
    ) -> Concluding<'a> {
        todo!()
    }

    /// What the goal of the reach of a machine's states says, from the
    /// answer of each guard of a case, then the goal in an engine of its own.
    fn reach(&self, goal: ReachGoal<'a>) -> Concluding<'a> {
        todo!()
    }

    /// What the goal across a step of a machine says.
    fn step(&self, goal: &StepGoal<'a>) -> Concluding<'a> {
        todo!()
    }

    /// Whether the rules of the calls of a step of a machine, or of one
    /// call of a writing definition as the step of its op, can all hold from
    /// every state where the step can make them. `is_taken` says that a run
    /// takes it, so that they can where the solver leaves it open.
    fn can_take(&self, goal: &CanTake<'a>, is_taken: bool) -> Concluding<'a> {
        todo!()
    }

    fn meets(&self, goal: &Meets<'a>) -> Concluding<'a> {
        todo!()
    }

    fn meets_with_active(&self, goal: &Meets<'a>) -> Concluding<'a> {
        todo!()
    }

    fn for_inputs(&self, goal: &ForInputs<'a>) -> Concluding<'a> {
        todo!()
    }

    /// What a call of a writing definition leaves of a refinement of a
    /// place it writes, asked as a step of its op.
    fn left_within(&self, goal: &LeftWithin<'a>) -> Concluding<'a> {
        todo!()
    }

    /// The rule over a run, as the progress check decides it: a temporal
    /// form it does not read has no tactic.
    fn runs(prover: &Prover<'a>, goal: Holds<'a>) -> Concluding<'a> {
        todo!()
    }

    /// The rule no step is held to, in any state.
    fn holds(&self, goal: Holds<'a>) -> Concluding<'a> {
        todo!()
    }

    /// What the search for values where a law of ops with no body cannot
    /// hold with what else the design states of them finds, as the goals
    /// `trusted` gives them. It asks first whether the law can hold at any
    /// value of its variables. Then, a few times, it looks for values
    /// where the law fails under what the ops gave where it last held, and
    /// asks whether any value of the ops lets it hold there.
    ///
    /// # Errors
    /// The law rests on an error of the design, or the checker faulted.
    fn search(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
        trusted: Trusted,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        todo!()
    }

    /// What it shows that the law `plan` reads cannot hold, at `inputs`
    /// where they are some, by the givens `used`. Where the goals
    /// `trusted` gives them are other laws, and what they and the contracts
    /// state at the law's calls has no model without it, the clash is
    /// theirs, which each of their own goals finds, and the search stops.
    fn cannot(
        &self,
        plan: &SkolemPlan<'a>,
        inputs: Option<&[EvalValue]>,
        used: &[Source<'a>],
        reads: ModelReads<'a>,
        trusted: Trusted,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        todo!()
    }

    /// What it shows that the law `law`, read by `plan`, says of one of its
    /// calls what it rules out at another, as far as the solver tells.
    ///
    /// # Errors
    /// The law rests on an error of the design, or the checker faulted.
    fn clashes_with_itself(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
    ) -> Result<Option<Witness<'a>>, NoTerm<'a>> {
        todo!()
    }

    /// Whether the law `law`, which fails nowhere while each op with no body
    /// gives the one value `gave` holds it to, holds that way: those values
    /// meet the ops' contracts at each value of its variables, and, where
    /// the goals `trusted` gives them are other laws, each law stated of
    /// those ops fails nowhere under them either. Where that is not shown,
    /// the search stops.
    fn witnessed(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
        trusted: Trusted,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        todo!()
    }

    /// Whether the one value `gave` holds each op with no body to meets the
    /// op's contract at each call the law `plan` reads makes, at each value
    /// of its variables.
    fn meets_contracts(
        &self,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
    ) -> Result<bool, NoTerm<'a>> {
        todo!()
    }

    /// Whether the law the design states as `law` can hold with the
    /// contracts of the ops it reads, as far as the solver tells.
    fn can_hold_alone(&self, law: Declared<'a, kind::Rule>) -> bool {
        todo!()
    }

    /// Whether the law `plan` reads can hold, at `inputs` where they are
    /// some: what the ops with no body gave where it can, or the givens
    /// that show it cannot.
    fn holds_at(
        &self,
        plan: &SkolemPlan<'a>,
        inputs: Option<&[EvalValue]>,
        trusted: Trusted,
    ) -> Result<HeldAt<'a>, NoTerm<'a>> {
        todo!()
    }

    /// Values of the law's variables where it fails while each op with no
    /// body gives what `gave` says it gave at each call, with what the
    /// model gives what the law reads; none where it holds there.
    fn fails_under(
        &self,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
        trusted: Trusted,
    ) -> Result<Option<(Vec<EvalValue>, ModelReads<'a>)>, NoTerm<'a>> {
        todo!()
    }

    /// Whether what else the design states implies the rule no step is
    /// held to, as the goals `trusted` gives them.
    fn implied(
        &self,
        contract: Contract<'a>,
        skolem: Option<&SkolemPlan<'a>>,
        reads_state: bool,
        trusted: Trusted,
    ) -> Concluding<'a> {
        todo!()
    }
}

/// What `ask` decides in `work`, and the work left: resting on what the
/// design states, and then on what functions promise of each other too.
fn ruled<'a>(
    work: u64,
    ask: impl Fn(&Cell<u64>, Trusted) -> Concluding<'a>,
) -> Result<(Verdict<'a>, u64), Reported> {
    todo!()
}

/// What shows that a goal holds where the solver does not decide it.
pub trait Shows<'m> {
    /// What of all `goal` is given shows it in at most `steps` steps, none
    /// where nothing does.
    fn shows(&self, goal: &Goal<'m>, steps: u64) -> Option<Vec<Given<'m>>>;
}

/// The prover over one design's interpretation: each goal form decided by
/// its own tactics, each goal in engines of its own.
pub struct Prover<'a> {
    within: &'a Interpreted,
    /// A guard's answer reads its case alone, so each is asked once for
    /// every goal that reads it.
    guards: GuardsTaken<'a>,
    /// Cached verification status for pure callables and their obligations.
    verified: VerifiedReturns<'a>,
    /// Whether per-goal solver profiling and trace data is recorded.
    profiling: bool,
    /// Solver work and timeline point limits for this prover run.
    limits: ProverLimits,
    /// What else shows a goal.
    shown_by: Option<Box<dyn Shows<'a> + Send + Sync + 'a>>,
}

impl<'a> Prover<'a> {
    /// The prover over the model `within` interprets: its terms, machines
    /// and attributes in effect, with std's natives and the design's
    /// deliverables.
    #[must_use]
    pub const fn over(within: &'a Interpreted) -> Prover<'a> {
        todo!()
    }

    /// The prover over `within` with per-goal profiling and trace collection enabled.
    #[must_use]
    pub const fn profiling(within: &'a Interpreted) -> Prover<'a> {
        todo!()
    }

    /// Applies custom solver work and timeline point limits to this prover.
    #[must_use]
    pub const fn with_limits(mut self, limits: ProverLimits) -> Prover<'a> {
        todo!()
    }

    /// This, which asks `shown_by` where the solver does not decide a goal.
    #[must_use]
    pub fn shown_by(mut self, shown_by: impl Shows<'a> + Send + Sync + 'a) -> Prover<'a> {
        todo!()
    }

    /// The interpretation this prover works over.
    pub(crate) const fn within(&self) -> &'a Interpreted {
        todo!()
    }

    /// The solver and timeline limits active for this prover.
    pub(crate) const fn limits(&self) -> ProverLimits {
        todo!()
    }

    /// Runs `f` with a solver wired to a fresh single goal budget.
    fn with_solver<T>(&self, f: impl FnOnce(BySolver<'_, 'a>) -> T) -> T {
        todo!()
    }

    /// How the guard of `step` lets it be taken, cached across goals.
    pub(crate) fn step_guard(&self, step: StepRef<'a>) -> Taken<'a> {
        todo!()
    }

    /// Whether one of the moving steps leaving `state` on `event` is taken
    /// whatever holds in `state`.
    pub(crate) fn timer_leaves(
        &self,
        state: State<'a>,
        event: Declared<'a, kind::Event>,
    ) -> Concluding<'a> {
        todo!()
    }

    /// Whether `step` is taken on some pair where `when` holds before the step.
    pub(crate) fn step_taken_where(&self, step: StepRef<'a>, when: TermRef<'a>) -> Concluding<'a> {
        todo!()
    }

    /// What is decided of `goal`. It reads `goal` and the design alone, so
    /// it is the same whatever goals are decided before or after it.
    ///
    /// # Errors
    /// The goal rests on a part of the design that holds this error, which
    /// shows itself.
    pub fn decide(&self, goal: Goal<'a>) -> Result<Decided<'a>, Reported> {
        todo!()
    }

    fn decide_inner(&self, goal: Goal<'a>) -> Result<Decided<'a>, Reported> {
        todo!()
    }

    /// What is decided of `goal`, that a step keeps a rule: what the step alone
    /// shows of it from every state the rules allow, and where it may break it
    /// from one, what the runs that reach the step show.
    fn kept(&self, goal: &Goal<'a>) -> Result<Verdict<'a>, Reported> {
        todo!()
    }

    /// What the tactics say of `goal`: the solver in a share of its work, then
    /// what else shows a goal, then the solver in all of its work.
    fn in_turn(&self, goal: &Goal<'a>) -> Result<Verdict<'a>, Reported> {
        todo!()
    }

    /// `verdict`, or what the small values of what `goal` reads say of it
    /// where the verdict leaves it open: that they do not answer it, for
    /// `unsized_for`, where it is stated to be checked at them.
    fn at_small_values(
        &self,
        goal: &Goal<'a>,
        verdict: Verdict<'a>,
        unsized_for: Option<Silence>,
    ) -> Verdict<'a> {
        todo!()
    }

    /// What `goal`'s own tactics say of it, the solver in the work `budget`
    /// has, resting on the laws `trusted`.
    fn rule(&self, goal: &Goal<'a>, budget: &Cell<u64>, trusted: Trusted) -> Concluding<'a> {
        todo!()
    }
}

#[cfg(test)]
mod benchmarks;
#[cfg(test)]
mod tests;
