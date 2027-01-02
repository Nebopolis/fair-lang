//! The prover: each goal form decided by its tactics in order, evaluation
//! first where it computes the goal, and the solver after it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::num::{NonZeroU64, NonZeroUsize};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use fair_lang_base::Reported;

use fair_interp::eval::{Eval, Met, ModelBreak, ModelBreaks, ModelUndecided};
use fair_interp::interp::courses::Course;
use fair_interp::interp::handles::{CallCheck, Given};
use fair_interp::interp::interpreted::{Interpreted, Told};
use fair_interp::interp::readback::{Allowed, OneEach, OpenValues, ReadBack};
use fair_interp::interp::session::{
    Asker, Bodies, Giving, Interpreting, OverDesign, OverMachine, Settle, SkolemPlan, Trusted,
};
use fair_interp::interp::theory::{Theory as _, World};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::{Branded, MachineRef, Own, Pair, State, StepRef, StepTaking};
use fair_sema::model::start::Start;
use fair_sema::model::value::{ModelNoValue, ModelValue};
use fair_sema::term::Contract;
use fair_terms::TermRef;
use fair_value::EvalValue;

use crate::goal::{
    self, CanGive, CanTake, CaseTaken, Describes, Disjoint, EndWithin, ForInputs, Goal, GoalForms,
    Holds, KeepsAlone, KeepsEnd, LeftWithin, Meets, Narrows, OverDeclared, OverModel, PairCovered,
    Posed, ReachGoal, Starts, StepGoal, ValueOf,
};
use crate::lower::across::OfCalls;
use crate::lower::{
    self, Asking, Concluding, Guards, KeepsCalls, Machine, NoTerm, Satisfied, Solving, Source,
    Taken, WaysOn,
};
use crate::small::{self, Silence, Small, Tabled};
use crate::verdict::{
    Blocker, Concluded, Decided, Evidence, Fits, Loosely, ModelReads, NoStart, Verdict, Witness,
};

mod recorded;

pub use recorded::MayBe;

/// Decides a goal by computing it, with nothing beyond the design read.
struct ByEval<'a> {
    eval: Eval<'a>,
}

impl<'a> ByEval<'a> {
    fn over(prover: &Prover<'a>) -> ByEval<'a> {
        ByEval {
            eval: Eval::over(prover.within),
        }
    }

    /// Whether what an attribute type's `via attr` says computes.
    fn describes(goal: Describes<'a>) -> Option<Concluding<'a>> {
        let (_, computed) = goal.record.via()?;
        let computed = computed.map_err(NoTerm::from);
        Some(computed.map(|()| Concluded::Holds(Evidence::Computed)))
    }

    /// The value of `term`, where its body is sound and it computes.
    fn value(&mut self, term: Option<TermRef<'a>>) -> Option<ModelValue<'a>> {
        self.eval.value(term?).ok()
    }

    /// Whether a rule no step is held to computes true, where its parts
    /// compute.
    fn holds(&mut self, goal: Holds<'a>) -> Option<Concluded<'a>> {
        let contract = contract(goal.rule).ok()?;
        let holds = self.eval.holds(contract).ok()?;
        Some(Concluded::computed(goal.rule.owner(), holds))
    }

    /// Whether the value written is within the value inherited.
    fn narrows(&mut self, goal: &Narrows<'a>) -> Option<Concluded<'a>> {
        let narrowing = goal.narrowing;
        if narrowing.is_condition() {
            let child = narrowing.written()?;
            let parent = narrowing.inherited()?;
            return match self.eval.narrows(child, parent) {
                Ok(true) => Some(Concluded::Holds(Evidence::Computed)),
                Ok(false) => {
                    let witness = match (self.value(Some(child)), self.value(Some(parent))) {
                        (Some(child), Some(parent)) => Witness::Widens { child, parent },
                        _ => Witness::Step(Vec::new()),
                    };
                    Some(Concluded::Breaks(witness))
                }
                Err(_) => None,
            };
        }
        let child = self.value(narrowing.written())?;
        let parent = self.value(narrowing.inherited())?;
        Some(if child.raw().within(parent.raw()) {
            Concluded::Holds(Evidence::Computed)
        } else {
            Concluded::Breaks(Witness::Widens { child, parent })
        })
    }

    /// Whether the value meets its refinement, where it computes.
    fn meets(&mut self, goal: &Meets<'a>) -> Met<'a> {
        self.eval.meets(goal.obligation)
    }

    /// Two steps that both take a pair whatever holds break it on the
    /// first pair both take.
    fn disjoint(goal: &Disjoint<'a>) -> Option<Concluded<'a>> {
        if !goal.overlap.always_taken() {
            return None;
        }
        Some(Concluded::Breaks(Witness::Pair(
            goal.overlap.first(),
            Vec::new(),
        )))
    }

    /// A pair no step takes breaks it, and one a step always takes holds.
    fn pair_covered(goal: &PairCovered<'a>) -> Option<Concluded<'a>> {
        if !goal.pair.has_takers() {
            let witness = Witness::Pair(goal.pair, Vec::new());
            return Some(Concluded::Breaks(witness));
        }
        (goal.pair.always_taken()).then_some(Concluded::Holds(Evidence::Computed))
    }

    /// A case the cases above take every value of is never taken.
    fn case_taken(goal: &CaseTaken<'a>) -> Option<Concluded<'a>> {
        goal.step
            .shadowed()
            .then(|| Concluded::computed(goal.step.machine().declared().owner(), false))
    }

    /// The rule over the model, computed once: the model is the same in
    /// every state.
    fn over_model(&mut self, goal: OverModel<'a>) -> Concluding<'a> {
        let contract = contract(goal.rule)?;
        match self.eval.model_breaks(contract) {
            ModelBreaks::Holds => Ok(Concluded::Holds(Evidence::Computed)),
            ModelBreaks::Breaks { breaks, undecided } => {
                let uncomputed = collect_uncomputed(undecided)?;
                Ok(Concluded::Breaks(Witness::ModelBreaks(breaks, uncomputed)))
            }
            ModelBreaks::Undecided(undecided) => Err(undecided_no_term(undecided)),
        }
    }

    /// The rule over a record's declared values, for each tuple of
    /// them whose latest-declared member is `goal.at`'s last: collects all
    /// breaking and undecided assignments, else rests on the error of the
    /// first member whose line holds one, else holds.
    fn over_declared(&mut self, goal: &OverDeclared<'a>) -> Concluding<'a> {
        let mut breaks: Vec<ModelBreak<'a>> = Vec::new();
        let mut undecided: Vec<ModelUndecided<'a>> = Vec::new();
        let mut failed: Option<ModelNoValue<'a>> = None;
        for tuple in goal.at.tuples() {
            // A value whose own line holds an error shows that error, and the goal rests on it.
            if let Some(why) = tuple.unvalued() {
                if why.error().is_some() {
                    failed.get_or_insert(why);
                } else {
                    undecided.push(ModelUndecided {
                        why,
                        bindings: Box::default(),
                    });
                }
                continue;
            }
            match self.eval.breaks_over(&tuple) {
                ModelBreaks::Holds => {}
                ModelBreaks::Breaks {
                    breaks: found,
                    undecided: more,
                } => {
                    breaks.extend(found);
                    undecided.extend(more);
                }
                ModelBreaks::Undecided(more) => {
                    for one in more {
                        if one.why.error().is_some() {
                            failed.get_or_insert(one.why);
                        } else {
                            undecided.push(one);
                        }
                    }
                }
            }
        }
        if !breaks.is_empty() {
            let uncomputed = collect_uncomputed(undecided.into())?;
            return Ok(Concluded::Breaks(Witness::ModelBreaks(
                breaks.into(),
                uncomputed,
            )));
        }
        if !undecided.is_empty() {
            return Err(undecided_no_term(undecided.into()));
        }
        match failed {
            Some(why) => Err(NoTerm::from(why)),
            None => Ok(Concluded::Holds(Evidence::Computed)),
        }
    }
}

fn collect_uncomputed(
    undecided: Box<[ModelUndecided<'_>]>,
) -> Result<Box<[crate::verdict::Uncomputed<'_>]>, NoTerm<'_>> {
    let mut out = Vec::new();
    for one in undecided {
        match crate::verdict::Uncomputed::of_bindings(
            one.why,
            crate::verdict::What::Goal,
            one.bindings,
        ) {
            Ok(u) => out.push(u),
            Err(NoTerm::Faulted(f)) => return Err(NoTerm::Faulted(f)),
            Err(NoTerm::Failed(_) | NoTerm::Undecided(_)) => {}
        }
    }
    Ok(out.into())
}

fn undecided_no_term(undecided: Box<[ModelUndecided<'_>]>) -> NoTerm<'_> {
    let mut items = Vec::new();
    let mut err = None;
    for one in undecided {
        match crate::verdict::Uncomputed::of_bindings(
            one.why,
            crate::verdict::What::Goal,
            one.bindings,
        ) {
            Ok(u) => items.push(u),
            Err(e) => {
                err.get_or_insert(e);
            }
        }
    }
    if let Some(first) = items.first().cloned() {
        let rest: Box<[_]> = items.into_iter().skip(1).collect();
        return NoTerm::Undecided(Blocker::Uncomputed(first.with_rest(rest)));
    }
    err.unwrap_or(NoTerm::UNCONFIRMED)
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
        match why {
            NoTerm::Undecided(Blocker::Solver(unknown, _)) if unknown.is_search_limit() => Err(why),
            NoTerm::Undecided(blocker) => Ok(Sought::Unsettled(blocker)),
            NoTerm::Failed(_) | NoTerm::Faulted(_) => Err(why),
        }
    }
}

/// Values of a law's variables where it fails, with what the model gives what it reads.
type FailsUnder<'a> = Result<Option<(Vec<EvalValue>, ModelReads<'a>)>, NoTerm<'a>>;

/// Whether a law can hold at the values asked: what the ops with no body
/// gave where it can, or the givens that show it cannot.
enum HeldAt<'a> {
    /// It can, where each op gave this.
    Can(OpenValues),
    /// It cannot, by these givens.
    Cannot(Vec<Source<'a>>),
}

/// What one round of the search for whether a law can hold comes to.
enum Round<'a> {
    /// The search ends with this.
    Ends(Sought<'a>),
    /// The law fails somewhere, and holds there where each op gives this.
    Again(OpenValues),
}

/// The rule `rule`, opened, or why it cannot be.
pub(crate) fn contract(rule: Declared<'_, kind::Rule>) -> Result<Contract<'_>, NoTerm<'_>> {
    NoTerm::opened(rule.open(), rule.any())
}

/// The solver's work that takes as long as one step of [`Shows`].
const SOLVER_WORK_A_STEP: u64 = 20;

/// One in this many of the solver's work is what it is first given.
const FIRST_SHARE: u64 = 64;

/// One in this many of the solver's work is what it is given to find whether some value
/// meets what a function with no body promises.
const ANSWER_SHARE: u64 = 16;

/// The turns of a goal asked with every body, each with the part of the work it has:
/// one in so many. No way of asking settles all that another does, and what one
/// settles it mostly settles soon, so each has a short turn before a long one.
const IN_FULL: [(lower::Tells, u64); 4] = [
    (lower::Tells::Statements, 4),
    (lower::Tells::Lists, 4),
    (lower::Tells::Values, 1),
    (lower::Tells::Statements, 1),
];

/// One in this many of the solver's work is the short turn of [`Turns::Short`].
const SHORT_SHARE: u64 = 8;

/// One in this many of the solver's work is what a goal asked with the rules `via
/// holds_by` names has before the turns of [`Turns`].
const NAMED_SHARE: u64 = 4;

/// How a goal, or a part of its rule, is asked with some bodies read or with every one.
/// What settles it mostly settles soon, so it has its short turn by each choice of
/// bodies before a long one by any.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turns {
    /// The short turn of the solver.
    Short,
    /// What else shows a goal. It can take as long as a long turn.
    Compared,
    /// The long turns of the solver.
    Long,
}

/// A way to ask a part of a rule.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Way {
    /// By the rules `via holds_by` names alone.
    Named,
    /// With the bodies read that a goal is asked with, in the same order.
    Read(Turns),
}

/// Each way to ask a part of a rule, in turn.
const WAYS: [Way; 4] = [
    Way::Named,
    Way::Read(Turns::Short),
    Way::Read(Turns::Compared),
    Way::Read(Turns::Long),
];

/// The parts of the rule a goal asks, which holds where each of them does.
struct Parts<'a> {
    /// Those not shown yet, the next one first.
    left: VecDeque<SkolemPlan<'a>>,
    /// How many of [`WAYS`] the next one was asked in, none of which settled it.
    asked: usize,
    /// What shows each of the others.
    shown: Vec<Evidence<'a>>,
}

/// One in this many of the solver's work is what it is given to find whether
/// what else is stated beside a law rules anything out.
const BESIDE_SHARE: u64 = 8;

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
        Self {
            work_budget: Self::DEFAULT_WORK_BUDGET,
            timeline_points: Self::DEFAULT_TIMELINE_POINTS,
        }
    }

    /// Whether every limit is at its default value.
    #[must_use]
    pub const fn is_default(self) -> bool {
        self.work_budget == Self::DEFAULT_WORK_BUDGET
            && self.timeline_points == Self::DEFAULT_TIMELINE_POINTS
    }

    /// The most steps [`Shows`] takes for a goal the solver leaves open.
    pub(crate) const fn shown_steps(self) -> u64 {
        self.work_budget() / SOLVER_WORK_A_STEP
    }

    /// The most terms evaluation reads to compute a goal the solver leaves open
    /// at its small values, or along small runs.
    pub(crate) const fn steps(self) -> u64 {
        self.work_budget() / 16
    }

    /// The most it reads to find a run that takes a step: one is enough.
    pub(crate) const fn taken_steps(self) -> u64 {
        self.steps() / 4
    }

    /// The most it reads for a goal stated to be checked up to a size.
    pub(crate) const fn stated_steps(self) -> u64 {
        self.work_budget() / 4
    }

    /// Per-goal solver work budget.
    #[must_use]
    pub const fn work_budget(self) -> u64 {
        self.work_budget
    }

    /// Per-start timeline point budget for progress checks.
    #[must_use]
    pub const fn timeline_points(self) -> usize {
        self.timeline_points
    }

    /// Returns a copy with the per-goal solver work budget set to `work_budget`.
    #[must_use]
    pub const fn with_work_budget(mut self, work_budget: NonZeroU64) -> Self {
        self.work_budget = work_budget.get();
        self
    }

    /// Returns a copy with the per-start timeline point budget set to `timeline_points`.
    #[must_use]
    pub const fn with_timeline_points(mut self, timeline_points: NonZeroUsize) -> Self {
        self.timeline_points = timeline_points.get();
        self
    }
}

impl Default for ProverLimits {
    fn default() -> Self {
        Self::defaults()
    }
}

/// Decides a goal by asking the solver whether its facts and what is
/// known of the values it reads imply it. A goal that reads a term of a
/// type no built theory holds is undecided naming the theory.
#[derive(Clone, Copy)]
struct BySolver<'p, 'a> {
    within: &'a Interpreted,
    /// Asks, once, each question whose answer goals share.
    prover: &'p Prover<'a>,
    /// Shared remaining work budget for the current goal across all sub-solves.
    budget: &'p Cell<u64>,
    /// What the goal was told of the functions whose promises may keep it from an answer.
    /// None where what is asked is itself what others are told, which waits on nothing.
    told: Option<&'p RefCell<Told>>,
    /// The laws the goal rests on.
    trusted: Trusted,
    /// The rules known to follow from bodies and contracts, so that one the
    /// goal is not given is no doubt.
    shown: &'p [Declared<'a, kind::Rule>],
    /// The definitions the goal is asked by, where it is not by each it reads.
    bodies: Option<&'p Bodies<'a>>,
    /// What is shown of calls that lie any distance apart.
    courses: &'p [Course],
    /// How a search tells a call that a model gives a wrong value.
    tells: lower::Tells,
}

/// The answer to each question of one kind that was asked so far, which goals on several
/// threads share. What asks one is given nothing of the goal that asks it first, so the
/// answer is the same whichever does.
struct Once<K, V>(Mutex<BTreeMap<K, V>>);

impl<K: Ord, V: Clone> Once<K, V> {
    const fn new() -> Self {
        Once(Mutex::new(BTreeMap::new()))
    }

    /// The answer to `of`, which `ask` gives the first time.
    fn get(&self, of: K, ask: impl FnOnce() -> V) -> V {
        let known = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = known().get(&of) {
            return known.clone();
        }
        // The lock is not held while asking, so no thread waits for what another asks.
        let said = ask();
        known().entry(of).or_insert(said).clone()
    }
}

/// What is asked once for every goal that reads it.
struct AskedOnce<'a> {
    /// How the guard of each case lets it be taken.
    guards: Once<StepRef<'a>, Taken<'a>>,
    /// Whether a start rule of a lifespan end can enter each state of a machine.
    start_entries: Once<State<'a>, Taken<'a>>,
    /// How many guards were asked of the solver.
    #[cfg(test)]
    guards_asked: std::sync::atomic::AtomicUsize,
    /// Whether bodies and contracts show each rule of what no body gives.
    rules: Once<Declared<'a, kind::Rule>, bool>,
    /// What is said of whether some value always meets the contract of each function.
    met: Once<Declared<'a, kind::CallableDecl>, Concluding<'a>>,
    /// Whether that is shown of each with nothing told of the others.
    met_alone: Once<Declared<'a, kind::CallableDecl>, bool>,
}

impl AskedOnce<'_> {
    const fn new() -> Self {
        AskedOnce {
            guards: Once::new(),
            start_entries: Once::new(),
            #[cfg(test)]
            guards_asked: std::sync::atomic::AtomicUsize::new(0),
            rules: Once::new(),
            met: Once::new(),
            met_alone: Once::new(),
        }
    }
}

/// Why some of many things are not shown.
struct Unshown<'a, T> {
    /// What is said of all at once.
    at_once: NoTerm<'a>,
    /// The first not shown alone, with why. None where what is said of all is final.
    alone: Option<(T, NoTerm<'a>)>,
}

/// What `ask` says of `each` of many things in the work it is handed: of all at once in
/// the share of `work` that each would have, and where that does not settle, of each alone.
fn at_once_then_alone<'a, T: Copy>(
    each: impl ExactSizeIterator<Item = T>,
    work: u64,
    ask: impl Fn(Option<T>, u64) -> Concluding<'a>,
) -> Result<Concluded<'a>, Box<Unshown<'a, T>>> {
    let share = work / u64::try_from(each.len() + 1).unwrap_or(u64::MAX);
    let at_once = match ask(None, share) {
        Ok(said) => return Ok(said),
        Err(why) => why,
    };
    if at_once.settles() {
        let alone = None;
        return Err(Box::new(Unshown { at_once, alone }));
    }
    let mut by = Vec::with_capacity(each.len());
    for one in each {
        match ask(Some(one), work) {
            Ok(Concluded::Holds(shown)) => by.push(shown),
            Ok(breaks @ Concluded::Breaks(_)) => return Ok(breaks),
            Err(why) => {
                let alone = Some((one, why));
                return Err(Box::new(Unshown { at_once, alone }));
            }
        }
    }
    Ok(Concluded::Holds(Evidence::all(&by)))
}

/// That each part of a goal holds, by all that shows one, or what the first that does not
/// says.
fn all_hold<'a>(parts: impl Iterator<Item = Concluding<'a>>) -> Concluding<'a> {
    let mut shown = vec![Evidence::proved(&[])];
    for part in parts {
        match part? {
            Concluded::Holds(by) => shown.push(by),
            breaks @ Concluded::Breaks(_) => return Ok(breaks),
        }
    }
    Ok(Concluded::Holds(Evidence::all(&shown)))
}

/// A rule's truth confirmed by evaluation under the model the solver found:
/// it holds where `wants` is true and breaks where it is false.
fn rule_shown<'m, W: World<'m>>(
    model: &'m fair_sema::model::Modelled,
    read: &mut ReadBack<'_, 'm, W, OverDesign>,
    rule: Contract<'m>,
    wants: bool,
) -> Result<Witness<'m>, NoTerm<'m>> {
    if read.holds(rule)? != wants {
        return Err(NoTerm::UNCONFIRMED);
    }
    Ok(Witness::Value(
        ModelValue::truth(model, wants),
        read.named(),
    ))
}

fn is_final_answer_err(why: &NoTerm<'_>) -> bool {
    why.settles()
        || matches!(
            why,
            NoTerm::Undecided(Blocker::Unmet(_) | Blocker::LeftOut(..))
        )
}

fn held_cap(w: &Asking<'_, '_, '_>) -> u64 {
    if w.is_holding() {
        (w.work_budget() / 3).max(1)
    } else {
        w.work_budget()
    }
}

/// Decides all `each` obligations left by `read_off`: asks their conjunction once first
/// when there are several, falling back to asking each part individually on a solver limit.
fn decide_read_off<'m, 'e, 's>(
    w: &mut Asking<'m, 'e, 's>,
    s: &mut Interpreting<'m, Solving<'m, 'e, 's>, OverDesign>,
    each: Vec<lower::Truth<'m, 's>>,
    confirmed: impl Fn(
        &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, OverDesign>,
    ) -> Result<Witness<'m>, NoTerm<'m>>,
) -> Concluding<'m> {
    if each.len() > 1 {
        let combined = each
            .iter()
            .cloned()
            .reduce(|a, b| w.domain().and(a, b))
            .unwrap_or_else(|| w.domain().truth_of(true));
        let all_cap = (w.work_budget() / 6).max(1);
        match w.with_budget_cap(all_cap, |w| {
            w.decide(s, combined, |read, _| confirmed(read))
        }) {
            Err(NoTerm::Undecided(Blocker::Solver(..))) => {}
            said => return said,
        }
    }
    all_hold(
        each.into_iter()
            .map(|part| w.decide(s, part, |read, _| confirmed(read))),
    )
}

impl<'a> BySolver<'_, 'a> {
    /// Runs `f` with a sub-budget capped at `cap` (bounded by the remaining
    /// shared goal budget), deducting only what `f` actually spent.
    fn with_capped_budget<T>(&self, cap: u64, f: impl FnOnce(BySolver<'_, 'a>) -> T) -> T {
        let total = self.budget.get();
        let allowed = cap.min(total);
        let sub = Cell::new(allowed);
        let child = BySolver {
            budget: &sub,
            ..*self
        };
        let out = f(child);
        let spent = allowed.saturating_sub(sub.get());
        self.budget.set(total.saturating_sub(spent));
        out
    }

    /// Runs `ask` in a fresh solver pass, drawing from and deducting against this
    /// goal's shared budget.
    fn solve<T: lower::Settles<'a>>(
        &self,
        ask: impl for<'e, 's> Fn(&mut Asking<'a, 'e, 's>) -> T,
    ) -> T {
        self.solve_for(
            match self.bodies {
                Some(_) => lower::Seeks::Proof,
                None => lower::Seeks::Verdict,
            },
            ask,
        )
    }

    /// The same, as what it `seeks` spends the work. Where it waits on what a function
    /// promises, the goal is told of that function and `ask` is asked again in the work
    /// left.
    fn solve_for<T: lower::Settles<'a>>(
        &self,
        seeks: lower::Seeks,
        ask: impl for<'e, 's> Fn(&mut Asking<'a, 'e, 's>) -> T,
    ) -> T {
        loop {
            let told = self.told.map_or_default(|told| told.borrow().clone());
            let said = lower::solving((self.within, &told), self.budget, (seeks, self.tells), &ask);
            match said.unanswered() {
                Some(NoTerm::Undecided(Blocker::LeftOut(by, _))) if self.tells(*by) => {}
                _ => return said,
            }
        }
    }

    /// Tells the goal whether some value always meets what `of` promises, whatever the
    /// other functions give, so nothing has to wait on it: false where it was told that
    /// before, or is told nothing.
    fn tells(&self, of: Declared<'a, kind::CallableDecl>) -> bool {
        let Some(known) = self.told else {
            return false;
        };
        let mut told = known.borrow().clone();
        if told.has(of.sym()) {
            return false;
        }
        self.prover.tells(&mut told, of);
        known.replace(told);
        true
    }

    /// Whether some value always meets what `of` promises, whatever the other functions
    /// give, which the goal is told.
    fn is_apart(&self, of: Declared<'a, kind::CallableDecl>) -> bool {
        self.tells(of);
        (self.told).is_some_and(|told| told.borrow().is_apart(of.sym()))
    }

    /// What `ask` says resting on what the design states, then, where a promise that is
    /// left out may rule that out, on what functions promise of each other too.
    fn rested<T>(
        &self,
        ask: impl Fn(BySolver<'_, 'a>) -> Result<T, NoTerm<'a>>,
    ) -> Result<T, NoTerm<'a>> {
        let resting = |trusted| ask(BySolver { trusted, ..*self });
        match resting(Trusted::All) {
            Err(NoTerm::Undecided(Blocker::LeftOut(..))) => resting(Trusted::Promises),
            said => said,
        }
    }

    /// Whether some value meets what a declaration states: for a function with
    /// no body at each input, and for a free const, bounded hole or refined type
    /// at all.
    fn can_give(&self, goal: &CanGive<'a>) -> Concluding<'a> {
        let of = match goal.target {
            ValueOf::Callable(of) => of,
            ValueOf::Valued(of) => {
                let who = Asker::Folder(of.declared().module().id());
                if let Some(interim) = of.interim() {
                    let met = self.solve(|w| {
                        let mut s: Interpreting<'a, _, OverDesign> =
                            Interpreting::over(self.within, who, Trusted::Shown);
                        s.leave_contracts();
                        let asked = s.valued_answer_meets(of, interim, w.domain());
                        w.decide(&mut s, asked, |_, _| {
                            Ok(Witness::Choices(ModelReads::new()))
                        })
                    });
                    if let Ok(Concluded::Holds(by)) = met {
                        return Ok(Concluded::Holds(by));
                    }
                }
                return self.can_satisfy(who, |s, w| s.may_hold_value(of, w));
            }
            ValueOf::Refined(of) => {
                let who = Asker::Folder(of.stated_by().module().id());
                return self.can_satisfy(who, |s, w| s.may_inhabit(of, w));
            }
        };
        let mut said = self.prover.can_be_met(of);
        let is_in_a_round = self.within.is_in_a_round(of);
        if is_in_a_round && let Some(conflict) = self.conflict(of)? {
            return Ok(Concluded::Breaks(conflict));
        }
        if matches!(said, Err(NoTerm::Undecided(Blocker::Unshown(..)))) {
            said = self.ruled_out(of).unwrap_or(said);
        }
        if is_in_a_round && matches!(said, Ok(Concluded::Holds(_))) {
            return Err(Blocker::Unwitnessed.into());
        }
        said
    }

    /// Whether some value meets `ask`, where the background givens alone are
    /// consistent.
    fn can_satisfy(
        &self,
        who: Asker,
        ask: impl for<'e, 's> Fn(
            &mut Interpreting<'a, Solving<'a, 'e, 's>, OverDesign>,
            &mut Solving<'a, 'e, 's>,
        ) -> lower::Truth<'a, 's>,
    ) -> Concluding<'a> {
        let said = self.solve(|w| {
            let mut s: Interpreting<'a, _, OverDesign> =
                Interpreting::over(self.within, who, Trusted::Shown);
            s.leave_contracts();
            let asked = ask(&mut s, w.domain());
            w.satisfy(&mut s, asked, KeepsCalls::Kept, |_, _| Ok(()))
        })?;
        match said {
            Satisfied::Can => Ok(Concluded::Holds(Evidence::Satisfied)),
            Satisfied::Cannot(_) => {
                let consistent = self.solve(|w| {
                    let mut s: Interpreting<'a, _, OverDesign> =
                        Interpreting::over(self.within, who, Trusted::Shown);
                    s.leave_contracts();
                    let _ = ask(&mut s, w.domain());
                    let always = w.domain().truth_of(true);
                    w.satisfy(&mut s, always, KeepsCalls::Kept, |_, _| Ok(()))
                });
                if let Ok(Satisfied::Cannot(used)) = consistent {
                    let mut unmet = crate::verdict::Unmet::default();
                    unmet.rests_on(&Evidence::proved(&used));
                    return Err(Blocker::Unmet(unmet).into());
                }
                Ok(Concluded::Breaks(Witness::Choices(ModelReads::new())))
            }
        }
    }

    /// The same of `of`, where what else the design states may rule out the inputs at which
    /// no value does: none where that does not tell. The contract asked rules none out, nor
    /// does another that fails itself, so no contracts excuse each other.
    fn ruled_out(&self, of: Declared<'a, kind::CallableDecl>) -> Option<Concluding<'a>> {
        let mut unsaid = vec![of.any()];
        loop {
            let mut ruled = self.is_answered(of, Trusted::Promises, &unsaid);
            if matches!(&ruled, Err(NoTerm::Undecided(why)) if !matches!(why, Blocker::Unmet(_))) {
                ruled = self.ruled_out_afar(of, &unsaid).unwrap_or(ruled);
            }
            let used = match &ruled {
                Ok(Concluded::Holds(by)) => by.contracts(),
                // They leave it no input at all.
                Err(NoTerm::Undecided(Blocker::Unmet(unmet))) => &unmet.contracts,
                Ok(Concluded::Breaks(_))
                | Err(
                    NoTerm::Undecided(Blocker::Unshown(..))
                    | NoTerm::Failed(_)
                    | NoTerm::Faulted(_),
                ) => &[],
                Err(NoTerm::Undecided(_)) => return None,
            };
            let known = unsaid.len();
            for by in used {
                if !unsaid.contains(by) && self.prover.fails(*by, &mut Vec::new()) {
                    unsaid.push(*by);
                }
            }
            if unsaid.len() == known {
                return Some(ruled);
            }
        }
    }

    /// The same, with what the functions it reads give any distance apart, which what is
    /// stated of each step leaves to be shown: none where that does not tell more.
    fn ruled_out_afar(
        &self,
        of: Declared<'a, kind::CallableDecl>,
        unsaid: &[Declared<'a, Any>],
    ) -> Option<Concluding<'a>> {
        let asker = Asker::Folder(of.module().id());
        let named = self.solve(|w| {
            let mut s: Interpreting<'a, _, OverDesign> =
                Interpreting::over(self.within, asker, Trusted::Promises);
            s.rest_on_none_of(unsaid);
            s.call_meets(of, w.domain())?;
            s.give_laws(w.domain());
            Ok(Some(s.courses()))
        });
        let mut courses = Vec::new();
        let mut shown = Vec::new();
        for each in named.ok().flatten()? {
            let mut each = each.into_iter();
            let found = each.find_map(|one| Some((one, self.steps_go(asker, one, unsaid)?)));
            if let Some((course, by)) = found {
                courses.push(course);
                shown.push(by);
            }
        }
        if courses.is_empty() {
            return None;
        }
        let asking = BySolver {
            courses: &courses,
            ..*self
        };
        match asking.is_answered(of, Trusted::Promises, unsaid) {
            Ok(Concluded::Holds(by)) => {
                shown.push(by);
                Some(Ok(Concluded::Holds(Evidence::all(&shown))))
            }
            Err(NoTerm::Undecided(Blocker::Unmet(mut unmet))) => {
                unmet.rests_on(&Evidence::all(&shown));
                Some(Err(Blocker::Unmet(unmet).into()))
            }
            breaks @ Ok(Concluded::Breaks(_)) => Some(breaks),
            Err(_) => None,
        }
    }

    /// What shows that each step goes as `course` says, resting on no contract of `unsaid`:
    /// none where the solver does not find so.
    fn steps_go(
        &self,
        who: Asker,
        course: Course,
        unsaid: &[Declared<'a, Any>],
    ) -> Option<Evidence<'a>> {
        let budget = Cell::new((self.prover.limits.work_budget() / BESIDE_SHARE).max(1));
        let asking = BySolver {
            budget: &budget,
            ..*self
        };
        let steps = asking.solve_for(lower::Seeks::Proof, |w| {
            let mut s: Interpreting<'a, _, OverDesign> =
                Interpreting::over(self.within, who, Trusted::Promises);
            s.rest_on_none_of(unsaid);
            let asked = s.steps_go(course, w.domain());
            w.decide(&mut s, asked, |_, _| Err(NoTerm::UNCONFIRMED))
        });
        match steps {
            Ok(Concluded::Holds(by)) => Some(by),
            Ok(Concluded::Breaks(_)) | Err(_) => None,
        }
    }

    /// What shows that all that is stated of `of` and of what it reads leaves no value of a
    /// call of it, at any input it takes. None where the solver does not find so.
    fn conflict(
        &self,
        of: Declared<'a, kind::CallableDecl>,
    ) -> Result<Option<Witness<'a>>, NoTerm<'a>> {
        let who = Asker::Folder(of.module().id());
        let satisfied = |is_called: bool| {
            self.solve(|w| {
                let mut s: Interpreting<'a, _, OverDesign> =
                    Interpreting::over(self.within, who, Trusted::Promises);
                let asked = if is_called {
                    s.call_meets(of, w.domain())
                } else {
                    s.takes_are(of, &[], w.domain())
                };
                w.satisfy(&mut s, asked, KeepsCalls::Kept, |_, _| Ok(()))
            })
        };
        let mut used = match satisfied(true) {
            Ok(Satisfied::Cannot(used)) => used,
            Ok(Satisfied::Can) | Err(NoTerm::Undecided(_)) => return Ok(None),
            Err(why) => return Err(why),
        };
        // Nothing is asked of what it gives until some input of it is known.
        match satisfied(false) {
            Ok(Satisfied::Can) => {
                used.retain(|one| one.contract_of() != Some(of.any()));
                Ok(Some(match Witness::against(&used, ModelReads::new()) {
                    // A contract that a body reads is told by the function of that body.
                    Witness::Against(stated, reads) if stated.is_empty() => {
                        let bodies = used.iter().filter_map(Source::law_of);
                        Witness::Against(bodies.map(Declared::any).collect(), reads)
                    }
                    against => against,
                }))
            }
            Ok(Satisfied::Cannot(_)) | Err(NoTerm::Undecided(_)) => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Whether at each input the least value of the return type, or the answer read off
    /// what `of` promises, meets all that `of` promises.
    fn is_answered(
        &self,
        of: Declared<'a, kind::CallableDecl>,
        trusted: Trusted,
        unsaid: &[Declared<'a, Any>],
    ) -> Concluding<'a> {
        if self.told.is_none() {
            return self.is_answered_once(of, trusted, unsaid, true);
        }
        if self.courses.is_empty() {
            let fast_cap = (self.budget.get() / 8).max(1);
            match self.with_capped_budget(fast_cap, |by| {
                by.is_answered_once(of, trusted, unsaid, true)
            }) {
                Ok(Concluded::Holds(by)) => return Ok(Concluded::Holds(by)),
                Err(why)
                    if why.settles() || matches!(why, NoTerm::Undecided(Blocker::LeftOut(..))) =>
                {
                    return Err(why);
                }
                _ => {}
            }
        }
        self.is_answered_once(of, trusted, unsaid, false)
    }

    /// Runs `f` with an [`Interpreting`] configured for answering `of`'s contract.
    fn solve_contract<T: lower::Settles<'a>>(
        &self,
        of: Declared<'a, kind::CallableDecl>,
        (trusted, unsaid, leave): (Trusted, &[Declared<'a, Any>], bool),
        f: impl for<'e, 's> Fn(
            &mut Asking<'a, 'e, 's>,
            &mut Interpreting<'a, Solving<'a, 'e, 's>, OverDesign>,
        ) -> T,
    ) -> T {
        let who = Asker::Folder(of.module().id());
        self.solve(|w| {
            let mut s = Interpreting::over(self.within, who, trusted);
            s.rest_on_none_of(unsaid);
            s.give_courses(self.courses);
            if leave {
                s.leave_contracts();
            }
            f(w, &mut s)
        })
    }

    /// Asks once whether the least value of `of`'s return type meets its contract.
    fn is_answered_by_least(
        &self,
        of: Declared<'a, kind::CallableDecl>,
        cfg: (Trusted, &[Declared<'a, Any>], bool),
        share: u64,
        out: Option<&RefCell<Option<(ModelReads<'a>, Allowed<'a>)>>>,
    ) -> Concluding<'a> {
        let cap = (self.budget.get() / share).max(1);
        self.with_capped_budget(cap, |by| {
            by.solve_contract(of, cfg, |w, s| {
                let Some(least) = s.least_given(of, w.domain()) else {
                    return Err(Blocker::NoAnswer(None).into());
                };
                let first = s.may_give(of, Giving::Of(least), w.domain())?;
                let allowed = RefCell::new(Allowed::Unfound(None));
                let said = w.with_budget_cap(held_cap(w), |w| {
                    w.decide(s, Ok(first), |read, _| {
                        let (takes, are_allowed) = read.taken_by(of)?.ok_or(NoTerm::UNREAD)?;
                        allowed.replace(are_allowed);
                        Ok::<_, NoTerm<'a>>(Witness::Choices(takes))
                    })
                });
                if let Some(slot) = out
                    && let Ok(Concluded::Breaks(Witness::Choices(ref takes))) = said
                {
                    slot.replace(Some((takes.clone(), allowed.into_inner())));
                }
                said
            })
        })
    }

    /// One pass of [`Self::is_answered`], either leaving callee contracts unread or
    /// reading them in full.
    fn is_answered_once(
        &self,
        of: Declared<'a, kind::CallableDecl>,
        trusted: Trusted,
        unsaid: &[Declared<'a, Any>],
        leave_contracts: bool,
    ) -> Concluding<'a> {
        let cfg = (trusted, unsaid, leave_contracts);
        let least_fails = RefCell::new(None);
        let least_err = match self.is_answered_by_least(of, cfg, 8, Some(&least_fails)) {
            Ok(Concluded::Holds(by)) => return Ok(Concluded::Holds(by)),
            Err(why) if is_final_answer_err(&why) => return Err(why),
            Err(why) => Some(why),
            Ok(Concluded::Breaks(_)) => None,
        };
        let least_fails = least_fails.into_inner();
        let read_none = Cell::new(false);
        let read_result = self.solve_contract(of, cfg, |w, s| {
            let allowed = RefCell::new(
                least_fails
                    .as_ref()
                    .map_or(Allowed::Unfound(None), |(_, a)| a.clone()),
            );
            let confirmed = |read: &mut ReadBack<'_, 'a, Solving<'a, '_, '_>, OverDesign>| {
                let (takes, are_allowed) = read.taken_by(of)?.ok_or(NoTerm::UNREAD)?;
                allowed.replace(are_allowed);
                Ok::<_, NoTerm<'a>>(Witness::Choices(takes))
            };
            let mut fails_at = least_fails.as_ref().map(|(takes, _)| takes.clone());
            let of_type = s.least_given(of, w.domain());
            let any = Ok(s.may_give(of, Giving::Any, w.domain())?);
            let gives = s.given_any(of).ok_or(NoTerm::NO_TACTIC)?;
            let cap = held_cap(w);
            if let Some(each) = w.domain().read_off((&gives, &any), of_type.as_ref())? {
                match w.with_budget_cap(cap, |w| decide_read_off(w, s, each, confirmed)) {
                    Ok(Concluded::Breaks(Witness::Choices(takes))) => fails_at = Some(takes),
                    Ok(said) => return Ok(said),
                    Err(NoTerm::Undecided(Blocker::Unconfirmed(_))) => {}
                    Err(why) => return Err(why),
                }
            } else if of_type.is_none() {
                match w
                    .with_budget_cap(cap, |w| w.decide(s, any.clone(), |read, _| confirmed(read)))
                {
                    Ok(Concluded::Holds(by)) => return Ok(Concluded::Holds(by)),
                    Ok(Concluded::Breaks(Witness::Choices(takes))) => fails_at = Some(takes),
                    Err(why) if is_final_answer_err(&why) => return Err(why),
                    Ok(Concluded::Breaks(_)) | Err(_) => {}
                }
            } else if least_err.is_some() {
                read_none.set(true);
                return Err(Blocker::NoAnswer(None).into());
            }
            if !leave_contracts && let Some(at) = &fails_at {
                let takes: Vec<_> = at.iter().map(|(_, v)| v.raw().clone()).collect();
                let takes = s.takes_are(of, &takes, w.domain());
                let there = w.domain().and(any, takes);
                match w.satisfy(s, there, KeepsCalls::Kept, |_, _| Ok(())) {
                    Ok(Satisfied::Cannot(_)) => {
                        let at = Witness::Choices(at.clone());
                        return match allowed.into_inner() {
                            Allowed::Found => Ok(Concluded::Breaks(at)),
                            Allowed::Unfound(gave) => {
                                Err(Blocker::Unshown(Box::new(at), gave).into())
                            }
                        };
                    }
                    Err(why) if is_final_answer_err(&why) => return Err(why),
                    Ok(Satisfied::Can) | Err(_) => {}
                }
            }
            Err(Blocker::NoAnswer(fails_at.map(|at| Box::new(Witness::Choices(at)))).into())
        });
        if read_none.get()
            && let Some(err) = least_err
        {
            if matches!(err, NoTerm::Undecided(Blocker::Solver(..))) {
                return match self.is_answered_by_least(of, cfg, 1, None) {
                    Ok(Concluded::Holds(by)) => Ok(Concluded::Holds(by)),
                    Ok(Concluded::Breaks(at)) => Err(Blocker::NoAnswer(Some(Box::new(at))).into()),
                    Err(why) => Err(why),
                };
            }
            return Err(err);
        }
        read_result
    }

    /// Whether the answer `via met_by` states meets what `goal` asks of it.
    fn answer_meets(&self, goal: &CanGive<'a>) -> Concluding<'a> {
        match goal.target {
            ValueOf::Callable(of) => self.solve(|w| {
                let who = Asker::Folder(of.module().id());
                let mut s: Interpreting<'a, _, OverDesign> =
                    Interpreting::over(self.within, who, self.trusted);
                s.read_by(self.bodies);
                let asked = s.answer_meets(of, goal.alone, w.domain());
                w.decide(&mut s, asked, |read, _| {
                    let takes =
                        read.answer_breaks_at(of, goal.alone)
                            .map_err(|(said, reads)| {
                                Blocker::Unconfirmed(Loosely::Goal(said, reads))
                            })?;
                    Ok(Witness::Choices(takes))
                })
            }),
            ValueOf::Valued(of) => {
                let Some(answer) = of.met_by() else {
                    return Err(NoTerm::NO_TACTIC);
                };
                let who = Asker::Folder(of.declared().module().id());
                self.solve(|w| {
                    let mut s: Interpreting<'a, _, OverDesign> =
                        Interpreting::over(self.within, who, self.trusted);
                    s.read_by(self.bodies);
                    let asked = s.valued_answer_meets(of, answer, w.domain());
                    w.decide(&mut s, asked, |_, _| {
                        Ok(Witness::Choices(ModelReads::new()))
                    })
                })
            }
            // The `answer` expression on `type` or `record` is typed against
            // that type/record during elaboration, so `Meets` obligations check
            // every refinement and record invariant on it.
            ValueOf::Refined(of) => {
                if of.met_by().is_some() {
                    Ok(Concluded::Holds(Evidence::Satisfied))
                } else {
                    Err(NoTerm::NO_TACTIC)
                }
            }
        }
    }

    /// Whether the case is taken on some pair, as its guard's answer says.
    fn case_taken(&self, goal: &CaseTaken<'a>) -> Concluding<'a> {
        goal.step
            .branded(|m, step| match self.prover.guard(m, step) {
                Taken::Always | Taken::Can => Ok(Concluded::Holds(Evidence::Satisfied)),
                Taken::Never => Ok(Concluded::Breaks(Witness::Contradicts(Vec::new()))),
                Taken::Maybe(why) => Err(why),
            })
    }

    /// Whether the rule holds in some state its machine starts in, with the
    /// rules that bear on it, and in some with an instance of each machine
    /// those read that runs many.
    fn starts(&self, goal: &Starts<'a>) -> Concluding<'a> {
        let Some(Ok(machine)) = goal.machine.model() else {
            return Err(NoTerm::NO_TACTIC);
        };
        self.starts_in(goal.rule, &machine.starts_with(goal.rule.id()))
    }

    /// Whether the rule `rule`, the one `start` asks, holds in each state it
    /// has to hold in for a run to start.
    fn starts_in(&self, rule: Declared<'a, kind::Rule>, start: &Start<'a>) -> Concluding<'a> {
        let each = start.each();
        // One state that is each of them is enough.
        if each.len() > 1 {
            let said = self.starts_so(rule, &start.at_once());
            if matches!(said, Ok(Concluded::Holds(Evidence::Satisfied))) {
                return said;
            }
        }
        let mut said = Ok(Concluded::Holds(Evidence::Satisfied));
        for one in &each {
            let here = self.starts_so(rule, one);
            if matches!(here, Ok(Concluded::Breaks(_))) {
                return here;
            }
            said = said.and(here);
        }
        said
    }

    /// Whether the rule `rule` holds as `start` says. Where the others hold in
    /// no state without it, the goal of the last of those that is asked says so.
    fn starts_so(&self, rule: Declared<'a, kind::Rule>, start: &Start<'a>) -> Concluding<'a> {
        self.solve(|w| {
            let mut s: Interpreting<'a, _, OverDesign> =
                Interpreting::over(self.within, Asker::Everything, self.trusted);
            s.starts(start, w.domain());
            let always = w.domain().truth_of(true);
            let said = w.satisfy(&mut s, always, KeepsCalls::Kept, |read, _| {
                if read.holds_at_start(start)? {
                    Ok(())
                } else {
                    Err(NoTerm::UNCONFIRMED)
                }
            })?;
            let used = match said {
                Satisfied::Can => return Ok(Concluded::Holds(Evidence::Satisfied)),
                Satisfied::Cannot(used) => used,
            };
            let mut beside: Vec<_> = used.iter().filter_map(Source::stated_rule).collect();
            let is_one = beside.contains(&rule);
            if !is_one && beside.iter().any(|one| start.is_asked_apart(one.id())) {
                return Ok(Concluded::Holds(Evidence::proved(&used)));
            }
            beside.retain(|one| *one != rule);
            let there = start.there.first();
            let of = there.or(start.first.first());
            Ok(Concluded::Breaks(Witness::NoStart(NoStart {
                of: of.map(MachineRef::declared),
                beside,
                is_one,
                is_instance: there.is_some(),
            })))
        })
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
        let within = self.within;
        self.solve(|w| ask(w, Interpreting::over_machine(within, m, self.trusted)?))
    }

    /// What the goal of the reach of a machine's states says, from the
    /// answer of each guard of a case, then the goal in an engine of its own.
    fn reach(&self, goal: ReachGoal<'a>) -> Concluding<'a> {
        let within = self.within;
        goal.branded(|m, asked| {
            let guards = Guards::of(
                m,
                |step| self.prover.guard(m, step),
                |state| self.prover.start_entry(m, state),
            );
            self.solve(|w| {
                let mut s = Interpreting::over_machine(within, m, self.trusted)?;
                Machine::new(w, &mut s, m).reach(&guards, asked)
            })
        })
    }

    /// Whether each run of `machine` can go on to its end, as its tables and the
    /// guards of its cases say. Where they do not tell, `untold` is given the
    /// states they do not tell it of.
    fn ends(&self, machine: MachineRef<'a>, untold: &mut Vec<State<'a>>) -> Concluding<'a> {
        machine.branded(|m| {
            let guards = Guards::of(
                m,
                |step| self.prover.guard(m, step),
                |state| self.prover.start_entry(m, state),
            );
            let mut choice_used = Vec::new();
            let mut taken_used = Vec::new();
            let mut may_choose = BTreeMap::new();
            let ways = lower::ways_on(
                m,
                &guards,
                |set, state| {
                    let Some(choice) = set.choice() else {
                        return set.contains(*state);
                    };
                    *may_choose.entry((choice, state.id())).or_insert_with(|| {
                        let said = self.on_machine(m, |w, mut s| {
                            Machine::new(w, &mut s, m).not_in(set, state)
                        });
                        match said {
                            Ok(Concluded::Holds(by)) => {
                                choice_used.push(by);
                                false
                            }
                            _ => true,
                        }
                    })
                },
                |state, takers| {
                    let mut said = self.on_machine(m, |w, mut s| {
                        Machine::new(w, &mut s, m).one_is_taken(state, takers.clone())
                    });
                    if !matches!(said, Ok(Concluded::Holds(_))) {
                        said = self.on_machine(m, |w, mut s| {
                            Machine::new(w, &mut s, m).some_event_takes(state, takers.clone())
                        });
                    }
                    let Ok(Concluded::Holds(by)) = said else {
                        return false;
                    };
                    taken_used.push(by);
                    true
                },
            )?;
            choice_used.extend(taken_used);
            match ways {
                WaysOn::Each => Ok(Concluded::Holds(Evidence::all(&choice_used))),
                WaysOn::NoneFrom(state) => Ok(Concluded::Breaks(Witness::Held(state))),
                WaysOn::Untold(states) => {
                    *untold = states;
                    Err(NoTerm::NO_TACTIC)
                }
            }
        })
    }

    /// What the goal across a step of a machine says.
    fn step(&self, goal: &StepGoal<'a>) -> Concluding<'a> {
        let within = self.within;
        self.solve(|w| match goal {
            StepGoal::Keeps(asked) => {
                let mut s = Interpreting::across(within, asked.held, self.trusted)?;
                s.read_by(self.bodies);
                lower::across::keeps(w, &mut s)
            }
            StepGoal::Instances(asked) => {
                let mut s = Interpreting::across(within, asked.member, self.trusted)?;
                s.read_by(self.bodies);
                lower::across::keeps(w, &mut s)
            }
            StepGoal::StillMeets(asked) => {
                let mut s = Interpreting::across(within, asked.refinement.clone(), self.trusted)?;
                lower::across::still_meets(w, &mut s)
            }
        })
    }

    /// Whether the rules that say what a step does, of a machine or of none, can all hold
    /// from every state where the step can be taken: each call has the outcome its rules
    /// state wherever the step makes it, in an order that is said.
    fn can_take(&self, goal: &CanTake<'a>) -> Concluding<'a> {
        let within = self.within;
        let Some((may_be_unordered, reads_call_gave, checks)) = self.stated_calls(goal)? else {
            return Ok(Concluded::Holds(Evidence::Unstated));
        };
        // Whoever makes a call meets what it asks, which some state has to allow.
        // Where a step no machine takes asks nothing beyond the types of its parameters
        // and of the places it reads, each type is asked for a value on its own.
        let allowed = match goal.step {
            goal::Taken::Machine(_) | goal::Taken::End(_) => Ok(None),
            goal::Taken::Lone(step) => {
                let asker = Asker::Folder(step.declared().module().id());
                let only_types = !reads_call_gave
                    && self
                        .solve(|w| {
                            let mut s = Interpreting::across_lone(
                                within,
                                (step, step),
                                asker,
                                self.trusted,
                            )?;
                            Ok(s.before_is_only_types(w.domain()).then_some(()))
                        })?
                        .is_some();
                if only_types {
                    Ok(None)
                } else {
                    let before = CallCheck::before(step.model());
                    let checked = self.solve(|w| {
                        let mut s =
                            Interpreting::across_lone(within, (step, step), asker, self.trusted)?;
                        lower::across::can_be_called(w, &mut s, &before)
                    });
                    match checked {
                        Ok(Concluded::Holds(_)) => Ok(None),
                        Ok(Concluded::Breaks(witness)) => Ok(Some(witness)),
                        Err(why) => Err(why),
                    }
                }
            }
        };
        if let Ok(Some(witness)) = allowed {
            return Ok(Concluded::Breaks(witness));
        }
        // What a step leaves says nothing where the order of its calls is not said.
        let mut by = Vec::new();
        if may_be_unordered {
            let ordered = self.of_calls(goal, OfCalls::Order)?;
            match ordered {
                Concluded::Holds(evidence) => by.push(evidence),
                Concluded::Breaks(witness) => return Ok(Concluded::Breaks(witness)),
            }
        }
        let met = self.each_met(goal, &checks);
        let is_all = checks.is_empty();
        // For a step no machine takes, where each_met shows every outcome and no rule reads
        // another call's result/answer (which as_a_whole checks is actually made), the rules
        // hold together wherever the step is taken; ask as_a_whole only where each_met does
        // not show it, so contradictions are still told of by their names.
        let lone_shown = matches!(
            goal.step,
            goal::Taken::Lone(step) if !is_all && !reads_call_gave && !step.is_asked_in_place()
        ) && matches!(met, Ok(Concluded::Holds(_)));
        if lone_shown {
            allowed?;
            if let Ok(Concluded::Holds(evidence)) = met {
                by.push(evidence);
            }
            return Ok(Concluded::Holds(Evidence::all(&by)));
        }
        // What contradicts itself in every state is told of by its names, also where each call
        // has an outcome and the step's target is what does not go with them. Where no call is
        // asked for an outcome, nothing else is asked of the step.
        let whole = self.budget.get();
        let share = if is_all { whole } else { whole / FIRST_SHARE };
        match (
            self.with_capped_budget(share, |by| by.as_a_whole(goal)),
            met,
        ) {
            (whole @ Ok(Concluded::Breaks(_)), _) => whole,
            (Err(why), Ok(Concluded::Holds(_))) if is_all => Err(why),
            (whole, Ok(Concluded::Holds(met_ev))) => {
                allowed?;
                if is_all {
                    if let Ok(Concluded::Holds(whole_ev)) = whole {
                        if by.is_empty() {
                            return Ok(Concluded::Holds(whole_ev));
                        }
                        by.push(whole_ev);
                    }
                } else {
                    by.push(met_ev);
                }
                Ok(Concluded::Holds(Evidence::all(&by)))
            }
            (_, met) => met,
        }
    }

    /// Whether the rules of the step `goal` is of can all hold together in some state.
    fn as_a_whole(&self, goal: &CanTake<'a>) -> Concluding<'a> {
        let asks = match goal.step {
            goal::Taken::Machine(_) | goal::Taken::End(_) => OfCalls::Together,
            goal::Taken::Lone(_) => OfCalls::Alone,
        };
        self.of_calls(goal, asks)
    }

    /// Whether the calls of the step `goal` is of may have no order, whether any rule read
    /// across it reads another call's result/answer, and each question about their rules:
    /// none where no call states anything.
    fn stated_calls(
        &self,
        goal: &CanTake<'a>,
    ) -> Result<Option<(bool, bool, Vec<CallCheck<'a>>)>, NoTerm<'a>> {
        let within = self.within;
        self.solve(|w| match goal.step {
            goal::Taken::Machine(step) => {
                let mut s = Interpreting::across(within, step, self.trusted)?;
                let is_stated = s.states_calls(w.domain());
                Ok(is_stated.then(|| (s.may_be_unordered(), s.reads_call_gave(), s.call_checks())))
            }
            goal::Taken::Lone(step) => {
                let asker = Asker::Folder(step.declared().module().id());
                let mut s = Interpreting::across_lone(within, (step, step), asker, self.trusted)?;
                let is_stated = s.states_calls(w.domain());
                Ok(is_stated.then(|| (s.may_be_unordered(), s.reads_call_gave(), s.call_checks())))
            }
            goal::Taken::End(step) => {
                let asker = Asker::of_file(step.model(), step.at().file);
                let mut s =
                    Interpreting::across_end(within, (step, step), false, asker, self.trusted)?;
                let is_stated = s.states_calls(w.domain());
                Ok(is_stated.then(|| (s.may_be_unordered(), s.reads_call_gave(), s.call_checks())))
            }
        })
    }

    /// The first place or result that the rules of a call of the step limit and none states,
    /// as reading them shows: none where they state each.
    fn unsaid(&self, goal: &CanTake<'a>) -> Option<Blocker<'a>> {
        let (_, _, checks) = self.stated_calls(goal).ok().flatten()?;
        checks.iter().find_map(|check| {
            match self.of_calls(goal, OfCalls::Said(check)) {
                Err(NoTerm::Undecided(why @ Blocker::Unsaid(_))) => Some(why),
                // What else keeps it from being read is told of where it is asked.
                Ok(_) | Err(_) => None,
            }
        })
    }

    /// What is said of what `asks` asks of the rules of the step `goal` is of.
    fn of_calls(&self, goal: &CanTake<'a>, asks: OfCalls<'_, 'a>) -> Concluding<'a> {
        let within = self.within;
        self.solve(|w| match goal.step {
            goal::Taken::Machine(step) => {
                let mut s = Interpreting::across(within, step, self.trusted)?;
                lower::across::of_calls(w, &mut s, asks)
            }
            goal::Taken::Lone(step) => {
                let asker = Asker::Folder(step.declared().module().id());
                let mut s = Interpreting::across_lone(within, (step, step), asker, self.trusted)?;
                lower::across::of_calls(w, &mut s, asks)
            }
            goal::Taken::End(step) => {
                let asker = Asker::of_file(step.model(), step.at().file);
                let mut s =
                    Interpreting::across_end(within, (step, step), false, asker, self.trusted)?;
                lower::across::of_calls(w, &mut s, asks)
            }
        })
    }

    /// Whether what each of `checks` is of holds wherever the step reaches it: each that
    /// does not is told of.
    fn each_met(&self, goal: &CanTake<'a>, checks: &[CallCheck<'a>]) -> Concluding<'a> {
        let (mut by, mut unmet, mut undecided) = (Vec::new(), Vec::new(), None);
        for check in checks {
            if self.budget.get() == 0 && undecided.is_some() {
                break;
            }
            match self.of_calls(goal, OfCalls::Met(check)) {
                Ok(Concluded::Holds(evidence)) => by.push(evidence),
                Ok(Concluded::Breaks(Witness::UnmetCalls { first, rest })) => {
                    unmet.push(first);
                    unmet.extend(rest);
                }
                Ok(Concluded::Breaks(other)) => return Ok(Concluded::Breaks(other)),
                Err(why) => undecided = undecided.or(Some(why)),
            }
        }
        if !unmet.is_empty() {
            let first = unmet.remove(0);
            let rest = unmet.into_boxed_slice();
            return Ok(Concluded::Breaks(Witness::UnmetCalls { first, rest }));
        }
        undecided.map_or_else(|| Ok(Concluded::Holds(Evidence::all(&by))), Err)
    }

    /// Whether a `condition` field narrows the one it inherits: `child ⇒ parent`
    /// for every state they read.
    fn narrows(&self, goal: &Narrows<'a>) -> Concluding<'a> {
        let (Some(child), Some(parent)) = (goal.narrowing.written(), goal.narrowing.inherited())
        else {
            return Err(NoTerm::NO_TACTIC);
        };
        let who = Asker::of_file(self.within.model(), child.at().file);
        self.solve(|w| {
            let mut s = Interpreting::over(self.within, who, self.trusted);
            s.read_by(self.bodies);
            let asked = s.narrows(child, parent, w.domain());
            w.decide(&mut s, asked, |read, _| {
                if read.narrows(child, parent)? {
                    return Err(NoTerm::UNCONFIRMED);
                }
                Ok(Witness::Step(read.named()))
            })
        })
    }

    /// Whether a value meets what its type asks, each thing the type says asked at once and
    /// then alone.
    fn meets(&self, goal: &Meets<'a>) -> Concluding<'a> {
        let says = self.within.says(goal.obligation.asks());
        if says < 2 {
            return self.meets_said(goal, None);
        }
        let said = at_once_then_alone(0..says, self.budget.get(), |alone, work| {
            self.with_capped_budget(work, |asking| asking.meets_said(goal, alone))
        });
        said.map_err(|unshown| unshown.at_once)
    }

    /// Whether a value meets all that its type asks, or the thing at `alone` of those.
    fn meets_said(&self, goal: &Meets<'a>, alone: Option<usize>) -> Concluding<'a> {
        let given = goal.obligation.given_in();
        let who = Asker::of(self.within.model(), goal.obligation.owner().sym());
        self.solve(|w| {
            let mut s = Interpreting::where_given(self.within, &given, who, self.trusted);
            s.read_by(self.bodies);
            let asked = s.meets(goal.obligation, (&given, alone), w.domain());
            w.decide(&mut s, asked, |read, _| {
                Witness::broken(read.meets(goal.obligation), || read.named())
            })
        })
    }

    /// Whether what `goal` asks holds of every input, or `part` of it where that is some.
    fn for_inputs(&self, goal: &ForInputs<'a>, part: Option<&SkolemPlan<'a>>) -> Concluding<'a> {
        // A writing definition is asked across a call of it, as a step.
        if let Some(promised) = goal.promised() {
            let within = self.within;
            let across = self.solve(|w| {
                let of = (promised.answer(), promised);
                let Some(mut s) = Interpreting::across_definition(within, of, self.trusted)? else {
                    return Ok(None);
                };
                s.read_by(self.bodies);
                lower::across::definition_keeps(w, &mut s).map(Some)
            });
            if let Some(decided) = across.transpose() {
                return decided;
            }
        }
        let trial = goal.trial()?;
        let who = trial.asker(self.within.model());
        self.solve(|w| {
            let trusted = match goal.trusted() {
                Trusted::All => self.trusted,
                own => own,
            };
            let mut s = Interpreting::over(self.within, who, trusted);
            s.read_by(self.bodies);
            let asked = s.inputs(&trial, part, w.domain());
            // An input that breaks a part breaks the rule, which is what is evaluated there.
            w.decide(&mut s, asked, |read, _| match read.tried(&trial)? {
                Some(inputs) => Ok(Witness::Inputs(inputs, read.named_calls())),
                None => Err(NoTerm::UNCONFIRMED),
            })
        })
    }

    /// What a step no machine takes does to a rule of the design.
    fn keeps_alone(&self, goal: KeepsAlone<'a>) -> Concluding<'a> {
        let asker = Asker::Folder(goal.rule.rule().module().id());
        self.solve(|w| {
            let of = (goal.rule.step(), goal.rule);
            let mut s = Interpreting::across_lone(self.within, of, asker, self.trusted)?;
            s.read_by(self.bodies);
            lower::across::keeps_alone(w, &mut s)
        })
    }

    /// What a step no machine takes leaves of a refinement of a place it writes.
    fn left_within(&self, goal: &LeftWithin<'a>) -> Concluding<'a> {
        let asker = Asker::Folder(goal.refinement.step().declared().module().id());
        self.solve(|w| {
            let of = (goal.refinement.step(), goal.refinement.clone());
            let mut s = Interpreting::across_lone(self.within, of, asker, self.trusted)?;
            lower::across::left_within(w, &mut s)
        })
    }

    /// What an end step of a lifespan does to a rule of the design.
    fn keeps_end(&self, goal: KeepsEnd<'a>) -> Concluding<'a> {
        let asker = Asker::Folder(goal.rule.rule().module().id());
        self.solve(|w| {
            let of = (goal.rule.step(), goal.rule);
            let mut s = Interpreting::across_end(self.within, of, false, asker, self.trusted)?;
            s.read_by(self.bodies);
            lower::across::keeps_end(w, &mut s)
        })
    }

    /// What an end step of a lifespan leaves of a refinement of a place it writes.
    fn end_within(&self, goal: &EndWithin<'a>) -> Concluding<'a> {
        let asker = Asker::of_file(self.within.model(), goal.refinement.step().at().file);
        self.solve(|w| {
            let of = (goal.refinement.step(), goal.refinement.clone());
            let mut s = Interpreting::across_end(self.within, of, true, asker, self.trusted)?;
            lower::across::end_within(w, &mut s)
        })
    }

    /// The rule over a run, as the progress check decides it: a temporal
    /// form it does not read has no tactic.
    fn runs(prover: &Prover<'a>, goal: Holds<'a>) -> Concluding<'a> {
        let contract = contract(goal.rule)?;
        let runs = crate::progress::Runs { prover };
        (runs.decide(goal.rule, &contract)).unwrap_or(Err(NoTerm::NO_TACTIC))
    }

    /// The rule no step is held to, in any state, or `part` of it where that is some.
    fn holds(&self, goal: Holds<'a>, part: Option<&SkolemPlan<'a>>) -> Concluding<'a> {
        let contract = contract(goal.rule)?;
        // A rule that reads no state reads holes and contracts alone, and
        // holds for every value they admit.
        let reads_state = goal.rule.reads_state();
        let skolem = part.cloned().or_else(|| {
            (!reads_state)
                .then(|| Interpreting::<Solving<'_, '_, '_>, OverDesign>::skolem_plan(contract))
                .flatten()
        });
        if self.bodies.is_some() {
            // Nothing shows what is given, and what it conflicts with may be in a body left unread.
            if goal.rule.given_law().is_some() {
                return Err(NoTerm::NO_TACTIC);
            }
            return self.implied(contract, skolem.as_ref(), false, self.trusted);
        }
        if goal.rule.given_law().is_none() {
            if let Some(start) = goal.beside(self.within.model()) {
                return self.starts_in(goal.rule, &start);
            }
            return self.implied(contract, skolem.as_ref(), reads_state, self.trusted);
        }
        // What the rest of the design says already conflicts with nothing in it.
        let total = self.budget.get();
        let implied_cap = (total - total / LEFT_TO_STATE).max(1);
        let implied = self.with_capped_budget(implied_cap, |s| {
            s.implied(contract, skolem.as_ref(), false, Trusted::Shown)
        });
        match implied {
            Ok(Concluded::Holds(_)) | Err(NoTerm::Failed(_)) => return implied,
            Ok(Concluded::Breaks(_)) | Err(NoTerm::Undecided(_) | NoTerm::Faulted(_)) => {}
        }
        // Any conjunct of a plain rule that reads an observed function and no
        // unbuilt open function is a claim asked like any other, not stated.
        if !goal.rule.is_assumed() {
            let model = self.within.model();
            for part in Interpreting::<Solving<'_, '_, '_>, OverDesign>::part_plans(contract) {
                if part.is_observed_claim(model) {
                    let said = self.with_capped_budget(implied_cap, |s| {
                        s.implied(contract, Some(&part), false, Trusted::Shown)
                    });
                    match said {
                        Ok(Concluded::Holds(_)) => {}
                        other => return other,
                    }
                }
            }
        }
        let plan = Interpreting::<Solving<'_, '_, '_>, OverDesign>::stated_plan(contract);
        // Bodies and contracts first, so a clash of other laws hides no break of its own.
        let undecided = match self.search(goal.rule, &plan, Trusted::Shown)? {
            Sought::Cannot(against) => return Ok(Concluded::Breaks(against)),
            Sought::Held => None,
            Sought::Unsettled(why) => Some(why),
        };
        // It reads no contract but those of the calls the facts make, so a clash is sought still.
        let share = (self.budget.get() / 2).max(1);
        let fits = self.with_capped_budget(share, |s| s.fits_together(goal.rule))?;
        let undecided = match self.search_beside(goal.rule, &plan)? {
            Sought::Cannot(against) => return Ok(Concluded::Breaks(against)),
            Sought::Held => undecided,
            Sought::Unsettled(why) => undecided.or(Some(why)),
        };
        // Where its own calls clash, little work shows it.
        if undecided.is_some()
            && let Some(against) = self.with_capped_budget((total / FIRST_SHARE).max(1), |s| {
                s.clashes_with_itself(goal.rule, &plan)
            })?
        {
            return Ok(Concluded::Breaks(against));
        }
        let fits = match undecided {
            Some(why) if !fits => Fits::Undecided(why),
            _ => Fits::Shown,
        };
        Ok(Concluded::Holds(Evidence::Stated {
            open: goal.rule.reads_open(),
            said_by: Vec::new(),
            fits,
        }))
    }

    /// Whether each function and op with no body can be given one value at every call,
    /// under which `law` and each fact linked to it hold: then none of them conflicts.
    ///
    /// # Errors
    /// A fact rests on an error of the design, or the checker faulted.
    fn fits_together(&self, law: Declared<'a, kind::Rule>) -> Result<bool, NoTerm<'a>> {
        let facts = self.within.facts_with(law);
        let starts = self.within.seeds(&facts);
        let share = (self.budget.get() / starts.len() as u64).max(1);
        for mut gave in starts {
            let fits = self.with_capped_budget(share, |s| {
                for fact in &facts {
                    if !s.holds_with(*fact, &mut gave)? {
                        return Ok(false);
                    }
                }
                Ok::<bool, NoTerm<'a>>(true)
            })?;
            if fits {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether each function of `one` may give its value at every input: it meets what the
    /// function promises, and each fact holds beside it.
    ///
    /// # Errors
    /// A fact rests on an error of the design, or the checker faulted.
    fn can_all_give(&self, one: &OneEach<'a>) -> Result<bool, NoTerm<'a>> {
        let promised = self.solve(|w| {
            let mut s: Interpreting<'a, _, OverDesign> =
                Interpreting::over(self.within, one.asker, Trusted::Shown);
            let asked = s.may_all_give(&one.gave, w.domain());
            w.decide(&mut s, asked, |_, _| Err(NoTerm::UNCONFIRMED))
        });
        match promised {
            Ok(Concluded::Holds(_)) => {}
            Ok(Concluded::Breaks(_)) | Err(NoTerm::Undecided(_)) => return Ok(false),
            Err(why) => return Err(why),
        }
        let mut gave = one.gave.clone();
        for fact in &one.facts {
            if !self.holds_with(*fact, &mut gave)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether `fact` fails nowhere under `gave`, with a value added for each function
    /// it reads that has none yet. What holds so holds whatever is added later.
    fn holds_with(
        &self,
        fact: Declared<'a, kind::Rule>,
        gave: &mut OpenValues,
    ) -> Result<bool, NoTerm<'a>> {
        /// How often values are added for one fact.
        const ROUNDS: usize = 6;
        let Some(contract) = fact.given_law() else {
            return Ok(false);
        };
        let plan = Interpreting::<Solving<'_, '_, '_>, OverDesign>::stated_plan(contract);
        let before = gave.clone();
        for _ in 0..ROUNDS {
            let (failed, may) = self.fails_or_may(&plan, gave, Trusted::Shown);
            let failed = match failed {
                Ok(None) => {
                    let unmet = self.unmet_contract(&plan, gave);
                    if matches!(unmet, Ok(Some(_))) && self.needs_fewer(&plan, before.len(), gave) {
                        continue;
                    }
                    unmet
                }
                failed => failed,
            };
            let inputs = match (failed, may) {
                (Ok(None), _) => return self.can_hold(&plan, gave),
                (Ok(Some((inputs, _))), _) | (Err(NoTerm::Undecided(_)), Some(inputs)) => inputs,
                (Err(NoTerm::Undecided(_)), None) => return Ok(false),
                (Err(why), _) => return Err(why),
            };
            if self.adds_at(&plan, &inputs, gave)? {
                continue;
            }
            // A value chosen for this fact at another input does not do here.
            gave.clone_from(&before);
            if !self.adds_at(&plan, &inputs, gave)? {
                return Ok(false);
            }
        }
        Ok(false)
    }

    /// Whether nothing shows that the law `plan` reads holds nowhere under `gave`: where it
    /// does so, `gave` is at odds with what the law is given, which then shows anything.
    fn can_hold(&self, plan: &SkolemPlan<'a>, gave: &OpenValues) -> Result<bool, NoTerm<'a>> {
        match self.holds_at(plan, None, Trusted::Shown, Some(gave)) {
            Ok(HeldAt::Cannot(_)) => Ok(false),
            Ok(HeldAt::Can(_)) | Err(NoTerm::Undecided(_)) => Ok(true),
            Err(why) => Err(why),
        }
    }

    /// Whether `plan` holds without some value of `gave` beyond its first `known`: each
    /// such value is dropped.
    fn needs_fewer(&self, plan: &SkolemPlan<'a>, known: usize, gave: &mut OpenValues) -> bool {
        let all = gave.len();
        for nth in (known..all).rev() {
            let fewer = gave.without(nth);
            if matches!(self.fails_under(plan, &fewer, Trusted::Shown), Ok(None)) {
                *gave = fewer;
            }
        }
        gave.len() < all
    }

    /// Whether `gave` takes on a value under which `plan` holds at `inputs`.
    fn adds_at(
        &self,
        plan: &SkolemPlan<'a>,
        inputs: &[EvalValue],
        gave: &mut OpenValues,
    ) -> Result<bool, NoTerm<'a>> {
        match self.holds_at(plan, Some(inputs), Trusted::Shown, Some(gave)) {
            Ok(HeldAt::Can(mut more)) => {
                // A body gives its own value, also where the call was read as one with none.
                more.retain(|of| self.within.model().is_left_open(of));
                Ok(gave.complete(more))
            }
            Ok(HeldAt::Cannot(_)) | Err(NoTerm::Undecided(_)) => Ok(false),
            Err(why) => Err(why),
        }
    }

    /// What the search for values where a law of ops with no body cannot
    /// hold with what else the design states of them finds, as the goals
    /// `trusted` gives them. It asks first whether the law can hold at any
    /// value of its variables. Then, a few times, it looks for values
    /// where the law fails under what the ops gave where it last held, and
    /// asks whether any value of the ops lets it hold there.
    ///
    /// What the rules define is tried before that, each equation as a body,
    /// and a few values made of what is stated of the ops after it: a law that
    /// fails nowhere under one can hold.
    ///
    /// # Errors
    /// The law rests on an error of the design, or the checker faulted.
    fn search(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
        trusted: Trusted,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        let settled = |part: u64, gives: &OpenValues| {
            let share = (self.budget.get() / part).max(1);
            match self.with_capped_budget(share, |s| s.round(law, plan, gives, trusted)) {
                Ok(Round::Ends(sought @ (Sought::Held | Sought::Cannot(_)))) => Ok(Some(sought)),
                Ok(_) | Err(NoTerm::Undecided(_)) => Ok(None),
                Err(why) => Err(why),
            }
        };
        if let Some(defined) = self.within.defined_by(law)
            && let Some(sought) = settled(2, &defined)?
        {
            return Ok(sought);
        }
        // One asked in a first share of the work is asked again with more of it.
        let limit = self.prover.limits.work_budget();
        let has_more_than_a_share = self.budget.get() > limit / FIRST_SHARE;
        let sought = self.search_values(law, plan, trusted)?;
        if has_more_than_a_share && matches!(sought, Sought::Unsettled(_)) {
            for tried in self.within.tried_for(law) {
                if let Some(sought) = settled(32, &tried)? {
                    return Ok(sought);
                }
            }
        }
        Ok(sought)
    }

    /// The part of [`Self::search`] that tries the values a model gives.
    fn search_values(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
        trusted: Trusted,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        /// How many values of its variables the search tries the law at.
        const ROUNDS: usize = 3;
        let mut gave = match self.holds_at(plan, None, trusted, None) {
            Ok(HeldAt::Can(gave)) => gave,
            Ok(HeldAt::Cannot(used)) => return self.cannot(plan, None, &used, Vec::new(), trusted),
            Err(why) => return Sought::unsettled(why),
        };
        if !plan.binds() {
            return Ok(Sought::Held);
        }
        // Only the ops with no body are held to values: a body gives its own.
        let open: Vec<_> = law.reads_open().iter().map(Declared::sym).collect();
        gave.retain(|of| open.contains(&of));
        for _ in 0..ROUNDS {
            match self.round(law, plan, &gave, trusted)? {
                Round::Ends(sought) => return Ok(sought),
                Round::Again(held) => {
                    gave = held;
                    gave.retain(|of| open.contains(&of));
                }
            }
        }
        Ok(Sought::Unsettled(Blocker::Rounds(ROUNDS)))
    }

    /// One round of [`Self::search`]: whether the law fails somewhere while
    /// each op with no body gives what `gave` holds it to, and what any
    /// other value of the ops does there.
    fn round(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
        trusted: Trusted,
    ) -> Result<Round<'a>, NoTerm<'a>> {
        let (inputs, reads) = match self.fails_under(plan, gave, trusted) {
            Ok(Some(found)) => found,
            Ok(None) => return self.witnessed(law, plan, gave, trusted).map(Round::Ends),
            Err(why) => return Sought::unsettled(why).map(Round::Ends),
        };
        match self.holds_at(plan, Some(&inputs), trusted, None) {
            Ok(HeldAt::Can(held)) => Ok(Round::Again(held)),
            Ok(HeldAt::Cannot(used)) => {
                let against = self.cannot(plan, Some(&inputs), &used, reads, trusted);
                against.map(Round::Ends)
            }
            Err(why) => Sought::unsettled(why).map(Round::Ends),
        }
    }

    /// What [`Self::search`] finds of `law` beside every other law of what it
    /// reads. Where it stops, it is asked again without each rule that bodies
    /// and contracts show, which rules nothing out.
    fn search_beside(
        &self,
        law: Declared<'a, kind::Rule>,
        plan: &SkolemPlan<'a>,
    ) -> Result<Sought<'a>, NoTerm<'a>> {
        let mut shown = Vec::new();
        let mut is_asked = false;
        loop {
            let asking = BySolver {
                shown: &shown,
                ..*self
            };
            let sought = asking.search(law, plan, Trusted::Besides(law.id()))?;
            if !matches!(sought, Sought::Unsettled(_)) || std::mem::replace(&mut is_asked, true) {
                return Ok(sought);
            }
            shown = self.shown_beside(law);
            if shown.is_empty() {
                return Ok(sought);
            }
        }
    }

    /// The rules beside `law`, which state something of what it does, that
    /// bodies and contracts show. They rule nothing out.
    fn shown_beside(&self, law: Declared<'a, kind::Rule>) -> Vec<Declared<'a, kind::Rule>> {
        let mut beside = self.within.rules_beside(law);
        beside.retain(|other| self.prover.is_shown(*other));
        beside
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
        if let Trusted::Besides(_) = trusted {
            let theirs = self.solve(|w| {
                let mut s = Interpreting::over(self.within, Asker::Everything, trusted);
                s.take_shown(self.shown);
                // The law's own truth is left out: its calls alone are read.
                let _ = s.rule_truth_stated(plan, inputs, w.domain());
                let nothing = w.domain().truth_of(true);
                let satisfied = w.satisfy(&mut s, nothing, KeepsCalls::Kept, |_, _| Ok(()))?;
                Ok(Some(matches!(satisfied, Satisfied::Cannot(_))))
            });
            match theirs {
                Ok(Some(true)) => return Ok(Sought::Unsettled(Blocker::Clashing)),
                Ok(_) => {}
                Err(why) => return Sought::unsettled(why),
            }
        }
        // A law false by bodies alone reads as a law false of its bodies does.
        Ok(Sought::Cannot(match Witness::against(used, reads) {
            Witness::Against(stated, reads) if stated.is_empty() => {
                Witness::Value(ModelValue::truth(self.within.model(), false), reads)
            }
            against => against,
        }))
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
        // Asked to hold at some values of its variables, it is given at each of
        // its calls there as a law.
        let used = match self.holds_at(plan, None, Trusted::All, None) {
            Ok(HeldAt::Cannot(used)) => used,
            Ok(_) | Err(NoTerm::Undecided(_)) => return Ok(None),
            Err(why) => return Err(why),
        };
        let own = |one: &Source<'a>| one.stated_law() == Some(law);
        if !used.iter().any(own) {
            return Ok(None);
        }
        let others: Vec<_> = used.into_iter().filter(|one| !own(one)).collect();
        let besides = Trusted::Besides(law.id());
        Ok(
            match self.cannot(plan, None, &others, ModelReads::new(), besides)? {
                Sought::Cannot(against) => Some(against),
                Sought::Held | Sought::Unsettled(_) => None,
            },
        )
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
        let mut shown = match self.unmet_contract(plan, gave) {
            Ok(None) => true,
            // Another value may meet the contract and the law there, or none may.
            Ok(Some((inputs, reads))) => match self.holds_at(plan, Some(&inputs), trusted, None) {
                Ok(HeldAt::Cannot(used)) => {
                    return self.cannot(plan, Some(&inputs), &used, reads, trusted);
                }
                Ok(HeldAt::Can(_)) => false,
                Err(why) => return Sought::unsettled(why),
            },
            Err(why) => {
                Sought::unsettled(why)?;
                false
            }
        };
        if shown && let Trusted::Besides(_) = trusted {
            let open = law.reads_open();
            let mut promising = open.iter().flat_map(|of| self.within.promising(of.sym()));
            shown = promising.all(|by| self.is_apart(by));
            let others = (self.within.model().declared_by_design::<kind::Rule>())
                .filter(|other| *other != law)
                .filter(|other| other.reads_open().iter().any(|of| open.contains(of)))
                .filter(|other| {
                    let under = other.callable();
                    !under.is_some_and(|under| self.is_apart(under))
                });
            for other in others {
                let Some(contract) = other.given_law() else {
                    continue;
                };
                let plan = Interpreting::<Solving<'_, '_, '_>, OverDesign>::stated_plan(contract);
                let fails = match self.fails_under(&plan, gave, Trusted::Shown) {
                    Ok(None) => false,
                    Ok(Some(_)) => true,
                    Err(why) => {
                        Sought::unsettled(why)?;
                        true
                    }
                };
                if fails {
                    shown = false;
                    break;
                }
                let ok = match self.unmet_contract(&plan, gave) {
                    Ok(unmet) => unmet.is_none(),
                    Err(why) => {
                        Sought::unsettled(why)?;
                        false
                    }
                };
                if !ok {
                    shown = false;
                    break;
                }
            }
        }
        Ok(if shown {
            Sought::Held
        } else {
            Sought::Unsettled(Blocker::Unwitnessed)
        })
    }

    /// Values of the variables of the law `plan` reads where what `gave`
    /// holds an op with no body to does not meet the op's contract, at a call
    /// the law makes; none where it meets each at each value.
    fn unmet_contract(
        &self,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
    ) -> Result<Option<(Vec<EvalValue>, ModelReads<'a>)>, NoTerm<'a>> {
        self.solve(|w| {
            let mut s = Interpreting::over(self.within, Asker::Everything, Trusted::Shown);
            s.pin_open(gave.clone());
            s.divert_pinned();
            // The law's truth is left out: its calls alone gather what their contracts state.
            let _ = s.rule_truth_stated(plan, None, w.domain());
            let asked = s.pinned_contracts(w.domain());
            let mut unmet = None;
            let decided = w.decide(&mut s, asked, |read, _| {
                let inputs = read.inputs_of(plan).ok_or(NoTerm::UNREAD)?;
                unmet = Some((inputs, read.named()));
                Ok(Witness::Value(
                    ModelValue::truth(self.within.model(), false),
                    Vec::new(),
                ))
            })?;
            match decided {
                Concluded::Breaks(_) => Ok(Some(unmet.ok_or(NoTerm::UNREAD)?)),
                Concluded::Holds(_) => Ok(None),
            }
        })
    }

    /// Whether the law `plan` reads can hold, at `inputs` where they are
    /// some, and while the ops with no body give what `held` says: what they
    /// gave where it can, or the givens that show it cannot.
    fn holds_at(
        &self,
        plan: &SkolemPlan<'a>,
        inputs: Option<&[EvalValue]>,
        trusted: Trusted,
        held: Option<&OpenValues>,
    ) -> Result<HeldAt<'a>, NoTerm<'a>> {
        let held = self.solve(|w| {
            let mut s = Interpreting::over(self.within, Asker::Everything, trusted);
            s.take_shown(self.shown);
            s.pin_open(held.cloned().unwrap_or_default());
            let asked = s.rule_truth_stated(plan, inputs, w.domain());
            let mut gave = OpenValues::default();
            let satisfied = w.satisfy(&mut s, asked, KeepsCalls::Kept, |read, _| {
                if !read.holds_skolem(plan)? {
                    return Err(NoTerm::UNCONFIRMED);
                }
                gave = read.open_values();
                Ok(())
            })?;
            Ok(Some(match satisfied {
                Satisfied::Can => HeldAt::Can(gave),
                Satisfied::Cannot(used) => HeldAt::Cannot(used),
            }))
        });
        held.map(|held| held.unwrap_or(HeldAt::Can(OpenValues::default())))
    }

    /// Values of the law's variables where it fails while each op with no
    /// body gives what `gave` says it gave at each call, with what the
    /// model gives what the law reads; none where it holds there.
    fn fails_under(
        &self,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
        trusted: Trusted,
    ) -> FailsUnder<'a> {
        self.fails_or_may(plan, gave, trusted).0
    }

    /// What [`Self::fails_under`] finds, and beside it the values of the last model that
    /// evaluation did not confirm.
    fn fails_or_may(
        &self,
        plan: &SkolemPlan<'a>,
        gave: &OpenValues,
        trusted: Trusted,
    ) -> (FailsUnder<'a>, Option<Vec<EvalValue>>) {
        let may = RefCell::new(None);
        let fails = self.solve(|w| {
            let mut s = Interpreting::over(self.within, Asker::Everything, trusted);
            s.take_shown(self.shown);
            s.pin_open(gave.clone());
            let asked = s.rule_truth_stated(plan, None, w.domain());
            let mut found = None;
            let decided = w.decide(&mut s, asked, |read, _| {
                if read.holds_skolem(plan)? {
                    may.replace(read.inputs_of(plan));
                    return Err(NoTerm::UNCONFIRMED);
                }
                let inputs = read.inputs_of(plan).ok_or(NoTerm::UNREAD)?;
                found = Some((inputs, read.named()));
                Ok(Witness::Value(
                    ModelValue::truth(self.within.model(), false),
                    Vec::new(),
                ))
            })?;
            Ok(match decided {
                Concluded::Breaks(_) => found,
                Concluded::Holds(_) => None,
            })
        });
        (fails, may.into_inner())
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
        let who = Asker::of(self.within.model(), contract.then().body().owner());
        self.solve(|w| {
            let mut s = Interpreting::over(self.within, who, trusted);
            s.read_by(self.bodies);
            if let Some(plan) = &skolem {
                let asked = s.rule_truth_skolem(plan, w.domain());
                return w.decide(&mut s, asked, |read, _| {
                    if read.holds_skolem(plan)? {
                        return Err(NoTerm::UNCONFIRMED);
                    }
                    Ok(Witness::Value(
                        ModelValue::truth(self.within.model(), false),
                        read.named(),
                    ))
                });
            }
            let asked = s.rule_truth(contract, w.domain());
            if !reads_state {
                return w.decide(&mut s, asked, |read, _| {
                    rule_shown(self.within.model(), read, contract, false)
                });
            }
            let satisfied = w.satisfy(&mut s, asked, KeepsCalls::Kept, |read, _| {
                rule_shown(self.within.model(), read, contract, true).map(drop)
            })?;
            Ok(match satisfied {
                Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
                Satisfied::Cannot(used) => Concluded::Breaks(Witness::contradicts(&used)),
            })
        })
    }
}

/// What shows that a goal holds where the solver does not decide it.
pub trait Shows<'m> {
    /// What of all `posed` is given shows it in at most `steps` steps, its calls
    /// read by `bodies` alone where it is some; none where nothing does.
    fn shows(
        &self,
        posed: Posed<'_, 'm>,
        bodies: Option<&Bodies<'m>>,
        steps: u64,
    ) -> Option<Vec<Given<'m>>>;
}

/// The prover over one design's interpretation: each goal form decided by
/// its own tactics, each goal in engines of its own.
pub struct Prover<'a> {
    within: &'a Interpreted,
    asked: AskedOnce<'a>,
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
        Prover {
            within,
            asked: AskedOnce::new(),
            profiling: false,
            limits: ProverLimits::defaults(),
            shown_by: None,
        }
    }

    /// The prover over `within` with per-goal profiling and trace collection enabled.
    #[must_use]
    pub const fn profiling(within: &'a Interpreted) -> Prover<'a> {
        Prover {
            within,
            asked: AskedOnce::new(),
            profiling: true,
            limits: ProverLimits::defaults(),
            shown_by: None,
        }
    }

    /// Applies custom solver work and timeline point limits to this prover.
    #[must_use]
    pub const fn with_limits(mut self, limits: ProverLimits) -> Prover<'a> {
        self.limits = limits;
        self
    }

    /// This, which asks `shown_by` where the solver does not decide a goal.
    #[must_use]
    pub fn shown_by(mut self, shown_by: impl Shows<'a> + Send + Sync + 'a) -> Prover<'a> {
        self.shown_by = Some(Box::new(shown_by));
        self
    }

    /// The interpretation this prover works over.
    pub(crate) const fn within(&self) -> &'a Interpreted {
        self.within
    }

    /// The solver and timeline limits active for this prover.
    pub(crate) const fn limits(&self) -> ProverLimits {
        self.limits
    }

    /// Runs `f` with the solver of a question of its own, which has one in `share` of the
    /// work of a goal and was told nothing yet.
    fn with_solver<T>(&self, share: u64, f: impl FnOnce(BySolver<'_, 'a>) -> T) -> T {
        self.with_work((self.limits.work_budget() / share).max(1), f)
    }

    /// The same, with `work`.
    fn with_work<T>(&self, work: u64, f: impl FnOnce(BySolver<'_, 'a>) -> T) -> T {
        let (budget, told) = (Cell::new(work), RefCell::default());
        f(BySolver {
            within: self.within,
            prover: self,
            budget: &budget,
            told: Some(&told),
            trusted: Trusted::Promises,
            shown: &[],
            bodies: None,
            courses: &[],
            tells: lower::Tells::Values,
        })
    }

    /// Whether at each input some value meets what `of` promises, whatever the other
    /// functions give. Asked once.
    fn can_be_met(&self, of: Declared<'a, kind::CallableDecl>) -> Concluding<'a> {
        self.asked.met.get(of, || {
            self.with_solver(ANSWER_SHARE, |by| by.is_answered(of, Trusted::Shown, &[]))
        })
    }

    /// Whether that is shown with nothing told of the other functions, which is what others
    /// are told of `of`: functions whose types read each other are each asked so. Asked once.
    fn is_met_alone(&self, of: Declared<'a, kind::CallableDecl>) -> bool {
        self.asked.met_alone.get(of, || {
            let said = self.with_solver(BESIDE_SHARE, |by| {
                BySolver { told: None, ..by }.is_answered(of, Trusted::Shown, &[])
            });
            matches!(said, Ok(Concluded::Holds(_)))
        })
    }

    /// Tells `told` whether some value always meets what `of` promises, whatever the other
    /// functions give.
    fn tells(&self, told: &mut Told, of: Declared<'a, kind::CallableDecl>) {
        let meets = |of| self.is_met_alone(of);
        (self.within).tells(told, of, &meets, &|rule| self.is_shown(rule));
    }

    /// What a search for results that meet `rule` and what else is stated of them is told:
    /// of each function there that promises something of its own calls.
    fn told_beside(&self, rule: Declared<'a, kind::Rule>) -> Told {
        let mut told = Told::default();
        for of in self.within.of_themselves_beside(rule) {
            self.tells(&mut told, of);
        }
        told
    }

    /// Whether the contract of `one` fails at some input where nothing rules that out, or is
    /// met only by one that does. `asked` holds those asked on the way here: contracts that
    /// turn on each other are told of where each is asked itself, as is one left open.
    fn fails(&self, one: Declared<'a, Any>, asked: &mut Vec<Declared<'a, Any>>) -> bool {
        let stated = one.as_kind::<kind::CallableDecl>();
        let Some(of) = stated.filter(|of| of.is_stated_alone() && !asked.contains(&one)) else {
            return false;
        };
        asked.push(one);
        match self.can_be_met(of) {
            Ok(Concluded::Holds(by)) => by.contracts().iter().any(|by| self.fails(*by, asked)),
            Ok(Concluded::Breaks(_))
            | Err(NoTerm::Undecided(Blocker::Unshown(..) | Blocker::Unmet(_))) => true,
            Err(_) => false,
        }
    }

    /// Whether bodies and contracts show `rule`, which states something of what
    /// no body gives, so it rules nothing out. Asked once.
    fn is_shown(&self, rule: Declared<'a, kind::Rule>) -> bool {
        self.asked.rules.get(rule, || {
            rule.given_law().is_some_and(|contract| {
                let skolem = Interpreting::<Solving<'_, '_, '_>, OverDesign>::skolem_plan(contract);
                let implied = self.with_solver(BESIDE_SHARE, |by| {
                    let by = BySolver { told: None, ..by };
                    by.implied(contract, skolem.as_ref(), false, Trusted::Shown)
                });
                matches!(implied, Ok(Concluded::Holds(_)))
            })
        })
    }

    /// Whether a start rule of a lifespan end can enter `state` of `m`. Asked once.
    fn start_entry<'b>(&self, m: Branded<'a, 'b>, state: Own<'b, State<'a>>) -> Taken<'a> {
        let machine = m.machine();
        if !m.initial().is_ok_and(|set| set.chooses()) && machine.initial_states().contains(&*state)
        {
            return Taken::Never;
        }
        let ends: Vec<_> = self.within.model().start_ends_of(machine).collect();
        if ends.is_empty() {
            return Taken::Never;
        }
        self.asked.start_entries.get(*state, || {
            let within = self.within;
            let mut clean_seen = Vec::new();
            let mut undecided = None;
            for end in ends {
                let key = (end.says(), end.allows());
                if end.cut().is_none() {
                    clean_seen.push(key);
                } else if clean_seen.contains(&key) {
                    continue;
                }
                let mut candidates = Vec::new();
                if !end.says().is_empty() {
                    candidates.push(None);
                }
                for nth in 0..end.allows().len() {
                    candidates.push(Some(nth));
                }
                for may_nth in candidates {
                    let asker = Asker::of_file(end.model(), end.at().file);
                    let taken = self.with_solver(1, |by| {
                        by.rested(|by| {
                            let res = by.solve(|w| {
                                let mut s = Interpreting::across_end(
                                    within,
                                    (end, end),
                                    true,
                                    asker,
                                    by.trusted,
                                )?;
                                let holds = s.end_enters(machine, *state, may_nth, w.domain());
                                w.satisfy(&mut s, holds, KeepsCalls::Kept, |_, _| Ok(()))
                            });
                            match res {
                                Ok(Satisfied::Can) => Ok(Taken::Can),
                                Ok(Satisfied::Cannot(_)) => Ok(Taken::Never),
                                Err(why) => Err(why),
                            }
                        })
                    });
                    match taken {
                        Ok(Taken::Can) => return Taken::Can,
                        Ok(Taken::Never | Taken::Always) => {}
                        Ok(Taken::Maybe(why)) | Err(why) => {
                            undecided.get_or_insert(why);
                        }
                    }
                }
            }
            undecided.map_or(Taken::Never, Taken::Maybe)
        })
    }

    /// How the guard of the case `step` of `m` lets it be taken. Asked once.
    fn guard<'b>(&self, m: Branded<'a, 'b>, step: Own<'b, StepRef<'a>>) -> Taken<'a> {
        self.asked.guards.get(*step, || {
            #[cfg(test)]
            (self.asked.guards_asked).fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let within = self.within;
            let taken = self.with_solver(1, |by| {
                by.rested(|by| {
                    let taken =
                        by.solve(
                            |w| match Interpreting::over_machine(within, m, by.trusted) {
                                Ok(mut s) => Machine::new(w, &mut s, m).guard_holds(step),
                                Err(why) => Taken::Maybe(why.into()),
                            },
                        );
                    match taken {
                        Taken::Maybe(why) => Err(why),
                        taken => Ok(taken),
                    }
                })
            });
            taken.unwrap_or_else(Taken::Maybe)
        })
    }

    /// How the guard of `step` lets it be taken.
    pub(crate) fn step_guard(&self, step: StepRef<'a>) -> Taken<'a> {
        if !step.is_case() {
            return match step.taking() {
                StepTaking::Failed(why) => Taken::Maybe(NoTerm::Failed(why.clone())),
                StepTaking::Always | StepTaking::Guarded => Taken::Always,
            };
        }
        match step.taking() {
            StepTaking::Always => Taken::Always,
            StepTaking::Failed(why) => Taken::Maybe(NoTerm::Failed(why.clone())),
            StepTaking::Guarded => step.branded(|m, owned| self.guard(m, owned)),
        }
    }

    /// Whether one of the moving steps leaving `state` on `event` is taken
    /// whatever holds in `state`.
    pub(crate) fn timer_leaves(
        &self,
        state: State<'a>,
        event: Declared<'a, kind::Event>,
    ) -> Concluding<'a> {
        state.branded(|m, owned| {
            self.with_solver(1, |solver| {
                solver.on_machine(m, |w, mut s| {
                    Machine::new(w, &mut s, m).leaves_on(owned, event)
                })
            })
        })
    }

    /// Whether `otherwise` can be taken on `pair` (no explicit taker covers it)
    /// where `when`, if any, holds before the step.
    pub(crate) fn untaken_where(
        &self,
        pair: Pair<'a>,
        when: Option<TermRef<'a>>,
    ) -> Concluding<'a> {
        pair.branded(|m, owned| {
            self.with_solver(1, |solver| {
                solver.on_machine(m, |w, mut s| {
                    Machine::new(w, &mut s, m).untaken_where(owned, when)
                })
            })
        })
    }

    /// Whether `step` is taken on some pair where `when` holds before the step.
    pub(crate) fn step_taken_where(&self, step: StepRef<'a>, when: TermRef<'a>) -> Concluding<'a> {
        step.branded(|m, owned| {
            self.with_solver(1, |solver| {
                solver.on_machine(m, |w, mut s| {
                    Machine::new(w, &mut s, m).taken_where(owned, when)
                })
            })
        })
    }

    /// Decides whether `target` of a `◇ P` rule holds at start from the state
    /// rules alone (when `P` reads unlifespanned, unkept places).
    pub(crate) fn settles_at_start(
        &self,
        rule: Declared<'a, kind::Rule>,
        target: TermRef<'a>,
        reads: &fair_sema::model::place::Reach,
    ) -> Concluding<'a> {
        let within = self.within;
        let whole = self.limits.work_budget();
        let mut last_err = None;
        for (tells, part) in IN_FULL {
            let res = self.with_work((whole / part).max(1), |by| {
                let solver = BySolver { tells, ..by };
                solver.rested(|s| {
                    s.solve(|w| {
                        let who = Asker::Folder(rule.module().id());
                        let mut session: Interpreting<'a, _, OverDesign> =
                            Interpreting::over(within, who, s.trusted);
                        session.read_by(s.bodies);
                        let asked = session.settles_at_start(rule, target, reads, w.domain());
                        w.decide(&mut session, asked, |read, _| {
                            if read.breaks_settled_start(rule, target)? {
                                Ok(Witness::SettlesStart {
                                    rule,
                                    reads: read.named(),
                                })
                            } else {
                                Err(NoTerm::UNCONFIRMED)
                            }
                        })
                    })
                })
            });
            match res {
                Ok(concluded) => return Ok(concluded),
                Err(NoTerm::Failed(why)) => return Err(NoTerm::Failed(why)),
                Err(NoTerm::Faulted(why)) => return Err(NoTerm::Faulted(why)),
                Err(why) => {
                    if tells == lower::Tells::Values || last_err.is_none() {
                        last_err = Some(why);
                    }
                }
            }
        }
        Err(last_err.unwrap_or(NoTerm::NO_TACTIC))
    }

    /// Decides whether `settle` keeps `◇ P` across its root step and receiver hops.
    pub(crate) fn keeps_settle(&self, settle: &Settle<'a>) -> Concluding<'a> {
        let within = self.within;
        let rules: Rc<[Declared<'a, kind::Rule>]> = settle.rule.holds_by().into();
        let whole = self.limits.work_budget();
        if !rules.is_empty() {
            for bodies in [
                Bodies::Named(Rc::clone(&rules)),
                Bodies::NamedInTypes(Rc::clone(&rules)),
                Bodies::But(Rc::clone(&rules)),
            ] {
                let res = self.solve_settle(
                    within,
                    settle,
                    Some(&bodies),
                    lower::Tells::Fitting,
                    (whole / SHORT_SHARE).max(1),
                );
                if matches!(res, Ok(Concluded::Holds(_) | Concluded::Breaks(_))) {
                    return res;
                }
            }
        }
        let mut last_err = None;
        for (tells, part) in IN_FULL {
            let res = self.solve_settle(within, settle, None, tells, (whole / part).max(1));
            match res {
                Ok(concluded) => return Ok(concluded),
                Err(NoTerm::Failed(why)) => return Err(NoTerm::Failed(why)),
                Err(NoTerm::Faulted(why)) => return Err(NoTerm::Faulted(why)),
                Err(why) => {
                    if tells == lower::Tells::Values || last_err.is_none() {
                        last_err = Some(why);
                    }
                }
            }
        }
        Err(last_err.unwrap_or(NoTerm::NO_TACTIC))
    }

    fn solve_settle(
        &self,
        within: &'a Interpreted,
        settle: &Settle<'a>,
        bodies: Option<&Bodies<'a>>,
        tells: lower::Tells,
        work: u64,
    ) -> Concluding<'a> {
        self.with_work(work, |by| {
            let solver = BySolver {
                bodies,
                tells,
                ..by
            };
            solver.rested(|s| {
                s.solve(|w| {
                    let mut session =
                        Interpreting::across_settle(within, settle.clone(), s.trusted)?;
                    session.read_by(s.bodies);
                    lower::across::keeps_settled(w, &mut session)
                })
            })
        })
    }

    /// What is decided of `goal`. It reads `goal` and the design alone, so
    /// it is the same whatever goals are decided before or after it.
    ///
    /// # Errors
    /// The goal rests on a part of the design that holds this error, which
    /// shows itself.
    pub fn decide(&self, goal: Goal<'a>) -> Result<Decided<'a>, Reported> {
        if !self.profiling {
            return self.decide_inner(goal);
        }
        let (result, profile) = crate::profile::collect(|| self.decide_inner(goal));
        result.map(|decided| decided.with_profile(profile))
    }

    fn decide_inner(&self, goal: Goal<'a>) -> Result<Decided<'a>, Reported> {
        if let Some(why) = goal.failure() {
            return Err(why.clone());
        }
        if let GoalForms::Step(StepGoal::Keeps(_) | StepGoal::Instances(_)) = &goal.0 {
            let verdict = self.kept(&goal)?;
            return Ok(Decided::of(goal, verdict));
        }
        if let GoalForms::Ends(asked) = &goal.0 {
            let verdict = self.ends(asked.machine)?;
            return Ok(Decided::of(goal, verdict));
        }
        if let GoalForms::CanTake(asked) = &goal.0
            && let Some(why) = self.with_solver(1, |by| by.unsaid(asked))
        {
            crate::profile::set_tactic("stated");
            // Rules that contradict each other have no outcome that one could state.
            let whole = self.with_solver(FIRST_SHARE, |by| by.as_a_whole(asked));
            let verdict = match whole {
                Ok(broken @ Concluded::Breaks(_)) => Verdict::Concluded(broken),
                Ok(Concluded::Holds(_)) | Err(_) => Verdict::Undecided(why),
            };
            return Ok(Decided::of(goal, verdict));
        }
        let sized = small::stated_size(&goal, self.within)
            .map(|size| small::up_to(&goal, self.within, size?, self.limits));
        let unsized_for = match sized {
            Some(Ok(verdict)) => {
                crate::profile::set_tactic("small");
                return Ok(Decided::of(goal, verdict));
            }
            Some(Err(why)) => Some(why),
            None => None,
        };
        if unsized_for.is_none()
            && let Some(concluded) = small::decide_whole(&goal, self.within, self.limits)
        {
            crate::profile::set_tactic("small");
            return Ok(Decided::of(goal, Verdict::Concluded(concluded)));
        }
        let mut verdict = match &goal.0 {
            GoalForms::CanGive(asked) if asked.states_an_answer() => self.answered(asked)?,
            _ => self.in_turn(&goal, self.limits.work_budget())?,
        };
        if let Verdict::Concluded(Concluded::Holds(Evidence::Stated { fits, .. })) = &mut verdict
            && let Fits::Undecided(why) = fits
            && let Some(found) = small::fits(&goal, self.within, self.limits, why, |rule| {
                self.told_beside(rule)
            })
        {
            match found {
                Tabled::Fits(found) => *fits = found,
                Tabled::Cannot(beside) => {
                    let broken = Witness::Against(beside, Vec::new());
                    verdict = Verdict::Concluded(Concluded::Breaks(broken));
                }
            }
        }
        let verdict = self.at_small_values(&goal, verdict, unsized_for);
        Ok(Decided::of(goal, verdict))
    }

    /// What is decided of `goal`, that a step keeps a rule: what the step alone
    /// shows of it from every state the rules allow, and where it may break it
    /// from one, what the runs that reach the step show.
    fn kept(&self, goal: &Goal<'a>) -> Result<Verdict<'a>, Reported> {
        let verdict = self.in_turn(goal, self.limits.work_budget())?;
        let why = match &verdict {
            Verdict::Concluded(Concluded::Breaks(broken)) => broken.words(goal),
            Verdict::Undecided(why) if !matches!(why, Blocker::Unmet(_)) => why.reason(),
            _ => return Ok(verdict),
        };
        let said = match small::stated_size(goal, self.within) {
            Some(size) => {
                let said = size.and_then(|size| small::up_to(goal, self.within, size, self.limits));
                said.unwrap_or_else(|silence| {
                    let said = fair_base::CitedText::new().text("`via upto` cannot check it: ");
                    Verdict::Undecided(Blocker::Unsized(said.then(&silence.said()), why))
                })
            }
            None => match small::decide(goal, self.within, self.limits) {
                Small::Concluded(concluded) => Verdict::Concluded(concluded),
                Small::UpTo(size) => Verdict::Undecided(Blocker::Runs {
                    size,
                    of_step: true,
                    why,
                }),
                Small::Silent(
                    silence @ (Silence::NoRun(_) | Silence::NoStart(_) | Silence::OutOfTurn),
                ) => Verdict::Undecided(Blocker::Unsized(silence.said(), why)),
                Small::Silent(_) => return Ok(verdict),
            },
        };
        crate::profile::set_tactic("small");
        Ok(said)
    }

    /// What `ask` decides in `work`, and the work left.
    fn ruled(
        &self,
        work: u64,
        ask: impl Fn(BySolver<'_, 'a>) -> Concluding<'a>,
    ) -> Result<(Verdict<'a>, u64), Reported> {
        self.with_work(work, |by| {
            let said = by.rested(ask);
            let verdict = said.map(Verdict::Concluded).or_else(NoTerm::verdict);
            verdict.map(|verdict| (verdict, by.budget.get()))
        })
    }

    /// Whether each run of `machine` can go on to its end: what its tables show,
    /// and from the states they do not tell of, what the runs over small values do.
    fn ends(&self, machine: MachineRef<'a>) -> Result<Verdict<'a>, Reported> {
        let untold = RefCell::new(Vec::new());
        crate::profile::set_tactic("solver");
        let (verdict, _) = self.ruled(self.limits.work_budget(), |by| {
            by.ends(machine, &mut untold.borrow_mut())
        })?;
        if !matches!(verdict, Verdict::Undecided(_)) {
            return Ok(verdict);
        }
        let untold = untold.into_inner();
        let steps = self.limits.taken_steps();
        crate::profile::set_tactic("small");
        Ok(match small::ends((machine, &untold), self.within, steps) {
            Small::Concluded(concluded) => Verdict::Concluded(concluded),
            Small::UpTo(size) => Verdict::Undecided(Blocker::Held(untold, Some(size))),
            Small::Silent(_) => Verdict::Undecided(Blocker::Held(untold, None)),
        })
    }

    /// What is said of the answer that the design states of a function: each condition on
    /// it asked at once, then alone with the rules that it names. Where one is not shown
    /// so, all are asked at once in as much work as that one had, so one that is not shown
    /// hides no break of another.
    fn answered(&self, asked: &CanGive<'a>) -> Result<Verdict<'a>, Reported> {
        let Some(callable) = asked.callable() else {
            return self.in_turn(&Goal::from(*asked), self.limits.work_budget());
        };
        let work = self.limits.work_budget();
        let of = |alone| CanGive { alone, ..*asked };
        let ask = |alone, work| self.in_turn(&Goal::from(of(alone)), work);
        let each = self.within.conditions(callable);
        let (one, said) = match *each.as_slice() {
            [] => return ask(None, work),
            // It names no rules but those of the function, so alone it is all that is asked.
            [one] if of(Some(one)).named_on() == callable.any() => (one, ask(None, work)?),
            _ => {
                let said = at_once_then_alone(each.iter().copied(), work, |alone, work| {
                    ask(alone, work).map_or_else(|why| Err(NoTerm::Failed(why)), Verdict::concluded)
                });
                let unshown = match said {
                    Ok(concluded) => return Ok(Verdict::Concluded(concluded)),
                    Err(unshown) => unshown,
                };
                let Some((one, why)) = unshown.alone else {
                    return unshown.at_once.verdict();
                };
                let whole = ask(None, work)?;
                if !whole.is_open() {
                    return Ok(whole);
                }
                (one, why.verdict()?)
            }
        };
        Ok(match said {
            Verdict::Undecided(why) => {
                let hint = why.hint(of(Some(one)).named_on());
                Verdict::Undecided(Blocker::NotMet(one, Box::new(why), hint))
            }
            said => said,
        })
    }

    /// The rules `via holds_by` names to show `goal`: none where one may rest on what
    /// `goal` asks.
    fn named(goal: &Goal<'a>) -> Rc<[Declared<'a, kind::Rule>]> {
        let rules = small::named_on(goal).map_or_default(|of| of.holds_by());
        // What is shown of a function that a given rule speaks of may rest on that rule.
        let given = match &goal.0 {
            GoalForms::Holds(goal) if goal.rule.given_law().is_some() => goal.rule.reads_open(),
            GoalForms::CanGive(goal) => vec![goal.decl()],
            _ => Vec::new(),
        };
        let may_rest_on_it = (rules.iter()).any(|rule| {
            let reads = rule.reads_open();
            reads.iter().any(|of| given.contains(of))
        });
        if may_rest_on_it {
            Rc::from([])
        } else {
            rules.into()
        }
    }

    /// What shows `posed` by the rules `via holds_by` names alone, where it names some: each
    /// stands in for the body of the function it is under. It takes one in `share` of `work`.
    fn by_names(
        &self,
        (posed, work): (Posed<'_, 'a>, u64),
        share: u64,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let rules = Self::named(posed.goal);
        if rules.is_empty() {
            return Ok(None);
        }
        crate::profile::set_tactic("named");
        let turn = (lower::Tells::Fitting, share);
        for named in [Bodies::Named, Bodies::NamedInTypes] {
            let shown = self.by_turn((posed, work), Some(&named(Rc::clone(&rules))), turn)?;
            if shown.is_some() {
                return Ok(shown);
            }
        }
        Ok(None)
    }

    /// What shows `posed` in `work` by each body but those that the rules `via holds_by`
    /// names, where it names some, stand in for.
    fn by_named(
        &self,
        (posed, work): (Posed<'_, 'a>, u64),
        turns: Turns,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let rules = Self::named(posed.goal);
        if rules.is_empty() {
            return Ok(None);
        }
        self.by_bodies((posed, work), Some(&Bodies::But(rules)), "named", turns)
    }

    /// What shows `posed`, which is of what one function gives, in `work` by the body of
    /// that function alone.
    fn by_its_own(
        &self,
        (posed, work): (Posed<'_, 'a>, u64),
        turns: Turns,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let function = match &posed.goal.0 {
            GoalForms::ForInputs(goal) => Some(goal.function()),
            GoalForms::Meets(goal) => goal.obligation.owner_callable(),
            _ => None,
        };
        if let Some(function) = function {
            let own = Bodies::Of(function);
            let shown = self.by_bodies((posed, work), Some(&own), "own", turns)?;
            if shown.is_some() {
                return Ok(shown);
            }
        }
        if small::named_on(posed.goal).is_none() {
            return Ok(None);
        }
        let closed = Bodies::But(Rc::from([]));
        self.by_bodies((posed, work), Some(&closed), "closed", turns)
    }

    /// What `posed` comes to in the turns `turns` with its calls read by `bodies`, or by
    /// every one where that is none. The turns of the solver are of the tactic `tactic`.
    fn by_bodies(
        &self,
        (posed, work): (Posed<'_, 'a>, u64),
        bodies: Option<&Bodies<'a>>,
        tactic: &'static str,
        turns: Turns,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let turns: &[_] = match turns {
            Turns::Short => &[(lower::Tells::Statements, SHORT_SHARE)],
            Turns::Compared => return Ok(self.compared(posed, bodies).map(Concluded::Holds)),
            Turns::Long => &[(lower::Tells::Lists, 1), (lower::Tells::Values, 1)],
        };
        crate::profile::set_tactic(tactic);
        for turn in turns {
            let said = self.by_turn((posed, work), bodies, *turn)?;
            if said.is_some() {
                return Ok(said);
            }
        }
        Ok(None)
    }

    /// What `posed` comes to with its calls read by `bodies`, or by every one where that is
    /// none, in one turn of the solver, which has its share of `work`. A call of a
    /// definition left unread gives any value the rest allows, in what the goal is given
    /// too, so a value that breaks the goal there may be one the design rules out, and says
    /// nothing.
    fn by_turn(
        &self,
        (posed, work): (Posed<'_, 'a>, u64),
        bodies: Option<&Bodies<'a>>,
        (tells, share): (lower::Tells, u64),
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let work = (work / share).max(1);
        let Posed { goal, part } = posed;
        let (verdict, _) = self.ruled(work, |by| {
            let by = BySolver {
                bodies,
                tells,
                ..by
            };
            match &goal.0 {
                GoalForms::Meets(goal) => by.meets(goal),
                GoalForms::Holds(goal) => by.holds(*goal, part),
                GoalForms::ForInputs(goal) => by.for_inputs(goal, part),
                GoalForms::Step(goal) => by.step(goal),
                GoalForms::CanGive(goal) if goal.states_an_answer() => by.answer_meets(goal),
                _ => Err(NoTerm::NO_TACTIC),
            }
        })?;
        Ok(match verdict {
            Verdict::Concluded(said @ Concluded::Holds(_)) => Some(said),
            Verdict::Concluded(broken) if bodies.is_none() => Some(broken),
            _ => None,
        })
    }

    /// What `goal` comes to in `work` by those of `parts` that are left, each asked in each
    /// of [`WAYS`] up to `last`, and in none twice. The rule holds once each part does, and
    /// an input that breaks a part breaks it. None where a part is left, or it is one goal.
    fn by_parts(
        &self,
        (goal, work): (&Goal<'a>, u64),
        parts: &mut Parts<'a>,
        last: Way,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        if parts.left.is_empty() {
            return Ok(None);
        }
        while let Some(part) = parts.left.front() {
            let Some(way) = WAYS.get(parts.asked).filter(|way| **way <= last) else {
                return Ok(None);
            };
            let part = Some(part);
            match self.by_way((Posed { goal, part }, work), *way)? {
                Some(Concluded::Holds(by)) => {
                    parts.shown.push(by);
                    parts.left.pop_front();
                    parts.asked = 0;
                }
                None => parts.asked += 1,
                broken => return Ok(broken),
            }
        }
        crate::profile::set_tactic("parts");
        Ok(Some(Concluded::Holds(Evidence::all(&parts.shown))))
    }

    /// What `asked`, a part of a rule, comes to in the way `way`.
    fn by_way(
        &self,
        asked: (Posed<'_, 'a>, u64),
        way: Way,
    ) -> Result<Option<Concluded<'a>>, Reported> {
        let turns = match way {
            Way::Named => return self.by_names(asked, SHORT_SHARE),
            Way::Read(turns) => turns,
        };
        let said = self.by_named(asked, turns)?;
        if said.is_some() {
            return Ok(said);
        }
        let said = self.by_bodies(asked, None, "parts", turns)?;
        said.map_or_else(|| self.by_its_own(asked, turns), |said| Ok(Some(said)))
    }

    /// Each part of the rule that `goal` asks, where it is of a rule that reads no
    /// state, alone or under a function. None where it is one goal.
    fn parts(&self, goal: &Goal<'a>) -> Parts<'a> {
        let plans = match &goal.0 {
            GoalForms::Holds(of)
                if of.rule.given_law().is_none() && of.beside(self.within.model()).is_none() =>
            {
                let contract = contract(of.rule).ok().filter(|_| !of.rule.reads_state());
                contract.map_or_default(Interpreting::<Solving<'_, '_, '_>, OverDesign>::part_plans)
            }
            GoalForms::ForInputs(of) if !of.across() => {
                of.trial().map_or_default(|trial| trial.part_plans())
            }
            _ => Vec::new(),
        };
        Parts {
            left: plans.into(),
            asked: 0,
            shown: Vec::new(),
        }
    }

    /// What else shows `posed`, its calls read by `bodies` alone where it is some.
    fn compared(&self, posed: Posed<'_, 'a>, bodies: Option<&Bodies<'a>>) -> Option<Evidence<'a>> {
        let steps = self.limits.shown_steps();
        let used = self.shown_by.as_ref()?.shows(posed, bodies, steps)?;
        crate::profile::set_tactic("compared");
        let used: Vec<Source<'a>> = used.into_iter().map(Source::Given).collect();
        Some(Evidence::proved(&used))
    }

    /// What the tactics say of `goal`, as [`Self::by_tactics`] asks them. A break that
    /// waits on functions that give what it takes is one where each may give the same at
    /// every input.
    fn in_turn(&self, goal: &Goal<'a>, whole: u64) -> Result<Verdict<'a>, Reported> {
        let verdict = self.by_tactics(goal, whole)?;
        let Verdict::Undecided(Blocker::Unshown(broken, Some(gave))) = &verdict else {
            return Ok(verdict);
        };
        match self.with_solver(1, |solver| solver.can_all_give(gave)) {
            Ok(true) => Ok(Verdict::Concluded(Concluded::Breaks((**broken).clone()))),
            Ok(false) => Ok(verdict),
            Err(why) => why.verdict(),
        }
    }

    /// What the tactics say of `goal`, each solver's turn a part of `whole`, which is its
    /// work: the solver by the rules `via holds_by` names, whole and by each part of a rule,
    /// then in a share of its work by every body, then what else shows a goal, then the
    /// solver by few bodies, then each part in the other ways. What that leaves open has
    /// the long turns of these, then is asked whole in each way of [`IN_FULL`] in turn.
    fn by_tactics(&self, goal: &Goal<'a>, whole: u64) -> Result<Verdict<'a>, Reported> {
        let asked = (Posed::from(goal), whole);
        let mut parts = self.parts(goal);
        let has_parts = !parts.left.is_empty();
        let mut in_parts = |last| self.by_parts((goal, whole), &mut parts, last);
        // Most rules hold as one goal in less work than their parts do.
        if has_parts && let Some(said) = self.by_names(asked, FIRST_SHARE)? {
            return Ok(Verdict::Concluded(said));
        }
        if let Some(said) = in_parts(Way::Named)? {
            return Ok(Verdict::Concluded(said));
        }
        if let Some(said) = self.by_names(asked, NAMED_SHARE)? {
            return Ok(Verdict::Concluded(said));
        }
        for turns in [Turns::Compared, Turns::Short] {
            if let Some(said) = self.by_named(asked, turns)? {
                return Ok(Verdict::Concluded(said));
            }
        }
        let told_by =
            |tells, work: u64| self.ruled(work, |by| self.rule(goal, BySolver { tells, ..by }));
        let ruled = |work: u64| told_by(lower::Tells::Values, work);
        let in_full = |whole: u64| {
            let mut left_open = None;
            for (tells, part) in IN_FULL {
                let (said, _) = told_by(tells, (whole / part).max(1))?;
                if !said.is_open() || matches!(said, Verdict::Undecided(Blocker::Unmet(_))) {
                    return Ok(said);
                }
                // The values say best what is missing.
                if tells == lower::Tells::Values || left_open.is_none() {
                    left_open = Some(said);
                }
            }
            Ok(left_open.unwrap_or(Verdict::Undecided(Blocker::NoTactic)))
        };
        // It is asked of each function with no body, and what rests on one asks more.
        if let GoalForms::CanGive(asked) = &goal.0
            && !asked.states_an_answer()
        {
            return Ok(ruled((whole / ANSWER_SHARE).max(1))?.0);
        }
        let share = (whole / FIRST_SHARE).max(1);
        let (first, left) = ruled(share)?;
        // A question too large to build in the share spends none of it.
        let is_solved = left < share || matches!(first, Verdict::Undecided(Blocker::Solver(..)));
        // More calls may be unmet than it had the work to ask.
        let is_unmet = |verdict: &Verdict<'a>| {
            let Verdict::Concluded(Concluded::Breaks(broken)) = verdict else {
                return false;
            };
            matches!(broken, Witness::UnmetCalls { .. })
        };
        if left == 0 && is_unmet(&first) {
            return Ok(ruled(whole)?.0);
        }
        // What is stated may follow from the rest in more work than that.
        let is_short = first.fits_unknown() || first.is_stated() && left <= share / LEFT_TO_STATE;
        // Any other prover would say it holds, for the same reason.
        let is_unmet = matches!(first, Verdict::Undecided(Blocker::Unmet(_)));
        if (!first.is_open() && !is_short) || is_unmet {
            return Ok(first);
        }
        if let Some(shown) = self.compared(asked.0, None) {
            return Ok(Verdict::Concluded(Concluded::Holds(shown)));
        }
        for turns in [Turns::Compared, Turns::Short] {
            if let Some(said) = self.by_its_own(asked, turns)? {
                return Ok(Verdict::Concluded(said));
            }
        }
        if is_solved && let Some(said) = in_parts(Way::Read(Turns::Compared))? {
            return Ok(Verdict::Concluded(said));
        }
        if let Some(said) = self.by_named(asked, Turns::Long)? {
            return Ok(Verdict::Concluded(said));
        }
        if let Some(said) = self.by_its_own(asked, Turns::Long)? {
            return Ok(Verdict::Concluded(said));
        }
        if is_solved {
            return match in_parts(Way::Read(Turns::Long))? {
                Some(said) => Ok(Verdict::Concluded(said)),
                None => in_full(whole),
            };
        }
        Ok(first)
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
        let is_unmet = matches!(verdict, Verdict::Undecided(Blocker::Unmet(_)));
        let over_run = match &goal.0 {
            GoalForms::Holds(goal) => goal.rule.route().is_some_and(|route| route.over_run()),
            _ => false,
        };
        if matches!(verdict, Verdict::Concluded(_)) || is_unmet {
            return verdict;
        }
        let small = unsized_for.map_or_else(
            || small::decide(goal, self.within, self.limits),
            Small::Silent,
        );
        match (small, verdict) {
            (Small::Concluded(concluded), _) => {
                crate::profile::set_tactic("small");
                Verdict::Concluded(concluded)
            }
            (Small::UpTo(size), verdict) if over_run => Verdict::Undecided(Blocker::Runs {
                size,
                of_step: false,
                why: verdict.unsaid().unwrap_or_default(),
            }),
            (Small::UpTo(size), verdict) => Verdict::Undecided(Blocker::UpTo {
                size,
                sizable: small::stated_by(goal).is_some(),
                why: verdict.unsaid().unwrap_or_default(),
            }),
            (Small::Silent(silence), Verdict::Undecided(why))
                if small::stated_size(goal, self.within).is_some() =>
            {
                let said = fair_base::CitedText::new().text("`via upto` cannot check it: ");
                Verdict::Undecided(Blocker::Unsized(said.then(&silence.said()), why.reason()))
            }
            (
                Small::Silent(
                    silence @ (Silence::Unsettled(..)
                    | Silence::OutOfTurn
                    | Silence::InTurn
                    | Silence::Unsaid),
                ),
                Verdict::Undecided(why),
            ) => Verdict::Undecided(Blocker::Unsized(silence.said(), why.reason())),
            (_, verdict) => verdict,
        }
    }

    /// What `goal`'s own tactics say of it, the solver as `by` asks it.
    fn rule(&self, goal: &Goal<'a>, by: BySolver<'_, 'a>) -> Concluding<'a> {
        let mut eval = ByEval::over(self);
        let solver = || {
            crate::profile::set_tactic("solver");
            by
        };
        let eval_hit = |decided: Concluded<'a>| {
            crate::profile::set_tactic("eval");
            Ok(decided)
        };
        match &goal.0 {
            GoalForms::Meets(goal) => match eval.meets(goal) {
                Met::Unreached(why) => solver().meets(goal).map_err(|no| no.or_unread(why)),
                met => match Concluded::of_met(met) {
                    Ok(decided) => eval_hit(decided),
                    Err(_) => solver().meets(goal),
                },
            },
            GoalForms::Narrows(goal) => match eval.narrows(goal) {
                Some(decided) => eval_hit(decided),
                None if goal.narrowing.is_condition() => solver().narrows(goal),
                None => Err(NoTerm::NO_TACTIC),
            },
            GoalForms::Describes(goal) => {
                crate::profile::set_tactic("eval");
                ByEval::describes(*goal).unwrap_or(Err(NoTerm::NO_TACTIC))
            }
            GoalForms::Holds(goal) => {
                if goal.rule.route().is_some_and(|route| route.over_run()) {
                    crate::profile::set_tactic("progress");
                    BySolver::runs(self, *goal)
                } else {
                    match eval.holds(*goal) {
                        Some(decided) => eval_hit(decided),
                        None => solver().holds(*goal, None),
                    }
                }
            }
            GoalForms::OverModel(goal) => {
                crate::profile::set_tactic("eval");
                eval.over_model(*goal)
            }
            GoalForms::Answers(goal) => {
                crate::profile::set_tactic("progress");
                crate::progress::Runs { prover: self }.answers(goal.op)
            }
            GoalForms::OverDeclared(goal) => {
                crate::profile::set_tactic("eval");
                eval.over_declared(goal)
            }
            GoalForms::Disjoint(goal) => match ByEval::disjoint(goal) {
                Some(decided) => eval_hit(decided),
                None => goal.overlap.branded(|m, overlap| {
                    solver().on_machine(m, |w, mut s| Machine::new(w, &mut s, m).disjoint(overlap))
                }),
            },
            GoalForms::PairCovered(goal) => match ByEval::pair_covered(goal) {
                Some(decided) => eval_hit(decided),
                None => goal.pair.branded(|m, pair| {
                    solver().on_machine(m, |w, mut s| Machine::new(w, &mut s, m).covered(pair))
                }),
            },
            GoalForms::CaseTaken(goal) => match ByEval::case_taken(goal) {
                Some(decided) => eval_hit(decided),
                None => solver().case_taken(goal),
            },
            GoalForms::ForInputs(goal) => solver().for_inputs(goal, None),
            GoalForms::Starts(goal) => solver().starts(goal),
            GoalForms::CanGive(goal) if goal.states_an_answer() => solver().answer_meets(goal),
            GoalForms::CanGive(goal) => solver().can_give(goal),
            GoalForms::KeepsAlone(goal) => solver().keeps_alone(*goal),
            GoalForms::LeftWithin(goal) => solver().left_within(goal),
            GoalForms::KeepsEnd(goal) => solver().keeps_end(*goal),
            GoalForms::EndWithin(goal) => solver().end_within(goal),
            GoalForms::CanTake(goal) => solver().can_take(goal),
            GoalForms::Ends(goal) => solver().ends(goal.machine, &mut Vec::new()),
            GoalForms::Reach(goal) => solver().reach(*goal),
            GoalForms::Step(goal) => solver().step(goal),
        }
    }
}

#[cfg(test)]
mod benchmarks;
#[cfg(test)]
mod tests;
