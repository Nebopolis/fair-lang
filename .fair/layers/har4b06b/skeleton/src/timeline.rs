//! The timeline of a run, for the progress check: what a run waits is a
//! set of gaps between time points, each point later than another by at most
//! a time, under the choices the run may make. The solver's difference logic
//! decides whether the run ends within a bound.
//!
//! A walk builds the timeline from the steps of the machines. A state is
//! visited once for each step that entered it, and a step's calls run in
//! turn: each waits at most its limit, and no longer than the receiver takes
//! to answer, where the receiver's steps are inlined at the call. Where a
//! state waits on a reply to what its entering step sent, the receiver's
//! machine is walked to the step that sends it.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{NodePath, OutOfRange};
use fair_interp::eval::Eval;
use fair_lang_base::{Rational, Reported};
use fair_sema::model::declared::{CallWait, Declared, kind};
use fair_sema::model::handles::{State, StepRef, StepTaking};
use fair_sema::model::lines::{Arrival, Crossing, Reply};
use fair_solve::{Answer, BoolS, Engine, Sx, TimeS, TimeUnit, Unanswered};

use crate::lower::{NoTerm, Taken};
use crate::prover::Prover;
use crate::verdict::{Blocker, Concluded, Overrun, SolverTrace, Stall, StallAt, TimelineTrace};

/// A moment of a run.
type Point = usize;

/// The reply bounds of what a step sent, each as the point its walk starts and the point no
/// later than the reply, and what held a receiver's walk from it where it waits past any bound.
type Replies<'m> = (Vec<(Point, Point)>, Option<Overrun<'m>>);

/// Default number of points a timeline may hold before a run is too long to decide.
pub(crate) const MOST_POINTS: usize = 2048;

/// What a point or a pick is, to the solver.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    /// The time of a point.
    Time(Point),
    /// Whether a run goes through a point.
    On(Point),
    /// Whether a pick is the one the run takes.
    Pick(usize),
}

/// One way a run goes on from a point: the gaps it holds between points,
/// and the points it goes through.
#[derive(Default)]
struct Pick {
    gaps: Vec<(Point, Point, Rational)>,
    through: Vec<Point>,
}

impl Pick {
    /// `later` comes at most `most` after `earlier`.
    fn gap(mut self, earlier: Point, later: Point, most: Rational) -> Pick {
        todo!()
    }

    /// The run goes through `point`.
    fn through(mut self, point: Point) -> Pick {
        todo!()
    }
}

/// Time points, and for each the picks a run through it may take. A run
/// that goes through a point takes one of its picks, so the slowest counts,
/// and holds all the gaps of its pick, so the soonest counts.
struct Timeline {
    points: usize,
    limit: usize,
    picks: BTreeMap<Point, Vec<Pick>>,
    /// A run that goes through the first point has ended, and the second is no later.
    ends: Vec<(Point, Point)>,
}

/// The timeline would pass its budget of points.
struct TooLong(TimelineTrace);

fn time<'s>(e: &mut Engine<'s, Key>, point: Point) -> Sx<'s, TimeS> {
    todo!()
}

fn on<'s>(e: &mut Engine<'s, Key>, point: Point) -> Sx<'s, BoolS> {
    todo!()
}

fn out_of_range() -> NoTerm<'static> {
    todo!()
}

impl Timeline {
    const fn with_limit(limit: usize) -> Timeline {
        todo!()
    }

    fn point(&mut self) -> Result<Point, TooLong> {
        todo!()
    }

    fn choose(&mut self, at: Point, pick: Pick) {
        todo!()
    }

    /// Whether a run that goes through `start` has `end` at most `most` after it,
    /// deducting spent work from `work_budget`.
    fn proves(
        &self,
        start: Point,
        end: Point,
        most: Rational,
        work_budget: &mut u64,
    ) -> Result<bool, NoTerm<'static>> {
        todo!()
    }
}

/// Why a walk gives no timeline.
#[derive(Clone)]
pub(crate) enum Cut<'m> {
    /// A run is held at this state or step.
    Stall(StallAt<'m>, Stall<'m>),
    /// A call a step makes may wait past any bound.
    Waits(Overrun<'m>),
    /// A timer has no number, which no tactic reads.
    Unread,
    /// It is undecided, for this reason.
    Undecided(NoTerm<'m>),
}

/// Why the run of a step, or the wait of a call, gives no bound.
#[derive(Clone)]
pub(crate) enum Held<'m> {
    /// A call it makes may wait past any bound.
    Waits(Overrun<'m>),
    /// It is undecided, for this reason.
    Undecided(NoTerm<'m>),
}

impl<'m> From<Held<'m>> for Cut<'m> {
    fn from(held: Held<'m>) -> Self {
        todo!()
    }
}

impl From<TooLong> for Held<'_> {
    fn from(too_long: TooLong) -> Self {
        todo!()
    }
}

/// A body of a step holds errors, so its calls are not known.
impl From<&Reported> for Held<'_> {
    fn from(why: &Reported) -> Self {
        todo!()
    }
}

impl<'m> From<NoTerm<'m>> for Held<'m> {
    fn from(why: NoTerm<'m>) -> Self {
        todo!()
    }
}

impl From<TooLong> for Cut<'_> {
    fn from(too_long: TooLong) -> Self {
        todo!()
    }
}

/// A body of a step holds errors, so its calls are not known.
impl From<&Reported> for Cut<'_> {
    fn from(why: &Reported) -> Self {
        todo!()
    }
}

impl<'m> From<NoTerm<'m>> for Cut<'m> {
    fn from(why: NoTerm<'m>) -> Self {
        todo!()
    }
}

/// How a walk handles a stalling state or step.
enum WalkMode<'m, 's> {
    /// A receiver's machine: stop at the first stall.
    Reply(Reply<'m>),
    /// The rule's machine: record each stall and keep walking.
    Collect {
        goal: &'s BTreeSet<State<'m>>,
        stalls: &'s mut BTreeMap<StallAt<'m>, Stall<'m>>,
    },
}

/// The states of one machine a walk visits, each with the point its run starts at.
pub(crate) struct Scope<'m, 's> {
    mode: WalkMode<'m, 's>,
    /// Where a run that ends is no later than.
    sink: Point,
    memo: BTreeMap<(State<'m>, StepRef<'m>), Option<Point>>,
    open: BTreeSet<State<'m>>,
}

impl<'m> Scope<'m, '_> {
    fn reply(&self) -> Option<&Reply<'m>> {
        todo!()
    }

    fn reached(&self, state: State<'m>) -> bool {
        todo!()
    }

    fn has_stall(&self, at: StallAt<'m>) -> bool {
        todo!()
    }

    fn stall(&mut self, at: StallAt<'m>, why: Stall<'m>) -> Result<(), Cut<'m>> {
        todo!()
    }
}

/// What a state's timers give as a bound on leaving it.
#[derive(Clone)]
enum TimerWait<'m> {
    /// A timer event whose moving steps cover every valuation in the state fires within this bound.
    Timed(Rational),
    /// No moving transition on a timer's event leaves the state.
    Untimed,
    /// Timer transitions leave the state, but none is guaranteed to fire across all valuations.
    Guarded,
    /// Coverage of a timer transition's guard could not be decided.
    Undecided(NoTerm<'m>),
}

impl TimerWait<'_> {
    const fn bound(&self) -> Option<Rational> {
        todo!()
    }
}

/// Whether `step` unconditionally leaves `state` without reading a state-choice constant.
fn always_leaves(step: StepRef<'_>, state: State<'_>) -> bool {
    todo!()
}

/// A step run: where it ends, whether it ended at the reply asked for, and
/// each call or send it makes.
struct Ran<'m> {
    end: Point,
    hit: bool,
    made: Vec<Crossing<'m>>,
    /// The limits of the calls whose answers the states it enters wait for.
    limits: Vec<Rational>,
}

/// Crossings and deferred call limits pending when entering a state.
struct PendingEntry<'m> {
    made: Vec<Crossing<'m>>,
    limits: Vec<Rational>,
}

/// Reply walks and deferred call limits bounding a single entry to a state.
struct WaitGroup {
    replies: Vec<(Point, Point)>,
    limits: Vec<Rational>,
}

/// The walk of the steps from a start, which builds the timeline.
pub(crate) struct Walk<'p, 'm, 'e> {
    prover: &'p Prover<'m>,
    eval: &'e mut Eval<'m>,
    timeline: Timeline,
    work_budget: u64,
    /// The receiver steps whose answers the walk is waiting on, with the arrival each took.
    chain: Vec<(StepRef<'m>, Option<Arrival<'m>>)>,
    timers: BTreeMap<State<'m>, TimerWait<'m>>,
}

impl<'p, 'm, 'e> Walk<'p, 'm, 'e> {
    pub(crate) fn new(prover: &'p Prover<'m>, eval: &'e mut Eval<'m>) -> Walk<'p, 'm, 'e> {
        todo!()
    }

    /// A scope of the states of a machine, where a run ends at one of `targets` and
    /// each stall is recorded in `stalls`.
    pub(crate) fn to<'s>(
        &mut self,
        targets: &'s BTreeSet<State<'m>>,
        stalls: &'s mut BTreeMap<StallAt<'m>, Stall<'m>>,
    ) -> Result<Scope<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    /// The points this walk's current timeline allocated.
    pub(crate) const fn points(&self) -> usize {
        todo!()
    }

    /// Walks every path from `state` entered by `step` and records stalls in `scope`.
    /// Returns `Ok(true)` when every path stalls, when the start already has a recorded stall,
    /// or when the non-stalling paths reach a target within `most`.
    /// Returns `Ok(false)` when the start has no recorded stall and a non-stalling path may wait longer than `most`.
    pub(crate) fn holds(
        &mut self,
        scope: &mut Scope<'m, '_>,
        (state, step): (State<'m>, StepRef<'m>),
        most: Rational,
    ) -> Result<bool, Cut<'m>> {
        todo!()
    }

    /// Whether every call `taker` makes ends within `most`.
    pub(crate) fn answers(&mut self, taker: StepRef<'m>, most: Rational) -> Result<bool, Held<'m>> {
        todo!()
    }

    /// The point where a run that enters `state` by `step` starts, or none when
    /// every path from it stalls.
    fn unit(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
        step: StepRef<'m>,
    ) -> Result<Option<Point>, Cut<'m>> {
        todo!()
    }

    fn enter(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
        step: StepRef<'m>,
    ) -> Result<Option<Point>, Cut<'m>> {
        todo!()
    }

    /// Filters `moves` to steps whose guard is not proved impossible.
    fn reachable_moves(&self, moves: &[StepRef<'m>]) -> Vec<StepRef<'m>> {
        todo!()
    }

    /// Walks every state a reachable moving step leaves `state` in, to record any further stalls.
    fn explore_after(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
    ) -> Result<(), Cut<'m>> {
        todo!()
    }

    /// Runs `step` from `start`: its calls in turn, to where it ends, which is where it sends
    /// `reply`, if it does. A call whose answer the states the step enters wait for is not
    /// waited here, and its limit is kept for those states.
    fn run(
        &mut self,
        step: StepRef<'m>,
        start: Point,
        reply: Option<&Reply<'m>>,
    ) -> Result<Ran<'m>, Held<'m>> {
        todo!()
    }

    /// The most a call takes, the slowest limit of its arrivals; none where an arrival has no limit.
    fn cap(&mut self, row: &Crossing<'m>) -> Result<Option<Rational>, Held<'m>> {
        todo!()
    }

    /// The point a call of the effect, which blocks, made at `at` ends at: no later than its
    /// limit. With none it may wait past any bound.
    fn blocked(
        &mut self,
        effect: Declared<'m, kind::Effect>,
        through: Option<NodePath>,
        times: u32,
        at: Point,
    ) -> Result<Point, Held<'m>> {
        todo!()
    }

    /// The point a call made at `at` ends at: no later than its limit, and than the
    /// answers of the steps that take it, where they are bounded.
    fn call(&mut self, row: Crossing<'m>, at: Point) -> Result<Point, Held<'m>> {
        todo!()
    }

    /// Where the run of `taker`, which takes `arrival`, starts and ends.
    fn answer(
        &mut self,
        taker: StepRef<'m>,
        arrival: Arrival<'m>,
    ) -> Result<(Point, Point), Held<'m>> {
        todo!()
    }

    /// The cycle a wait on `taker` through `arrival` makes, where the walk is already waiting on it.
    fn cycle(&self, taker: StepRef<'m>, arrival: Arrival<'m>) -> Option<Overrun<'m>> {
        todo!()
    }

    /// Crossings and deferred call limits pending upon entering `state` via `by`.
    fn pending_entries(
        &mut self,
        state: State<'m>,
        by: StepRef<'m>,
        ran: &Ran<'m>,
    ) -> Result<Vec<PendingEntry<'m>>, Cut<'m>> {
        todo!()
    }

    /// Collects reply and deferred-call wait groups for `state`, returning `(groups, stalled)`.
    fn state_wait_groups(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
        ran: &Ran<'m>,
        entries: Vec<PendingEntry<'m>>,
        wait: &TimerWait<'m>,
    ) -> Result<(Vec<WaitGroup>, bool), Cut<'m>> {
        todo!()
    }

    /// What follows a run of the step that entered `state`: it ends where a target is
    /// reached, and otherwise goes on by each step that leaves the state, after the
    /// state's wait. Returns whether any bounded path from `state` reached the sink.
    fn visit(
        &mut self,
        scope: &mut Scope<'m, '_>,
        (state, by): (State<'m>, StepRef<'m>),
        ran: &Ran<'m>,
    ) -> Result<bool, Cut<'m>> {
        todo!()
    }

    /// How long `state` waits on its timer: the soonest of the timers whose moving steps
    /// cover every valuation in `state`.
    fn after(&mut self, state: State<'m>) -> Result<TimerWait<'m>, Cut<'m>> {
        todo!()
    }

    /// For each call or send the entering step made, whose arrivals the receiver's steps all
    /// answer with the reply `state` waits for, the point where its walk starts and the
    /// point no later than the reply, which is the slowest of its arrivals' replies; and
    /// what held a receiver's walk from the reply, where it waits past any bound.
    fn replies(
        &mut self,
        state: State<'m>,
        made: &[Crossing<'m>],
        end: Point,
    ) -> Result<Replies<'m>, Cut<'m>> {
        todo!()
    }

    /// Where the walk of the receiver's machine from `taker` starts and where it reaches
    /// `reply`, or what held it where a run of it may not reach it: the receiver's own wait
    /// past any bound, or else that the arrival has no bound.
    fn replying(
        &mut self,
        taker: StepRef<'m>,
        arrival: Arrival<'m>,
        reply: &Reply<'m>,
    ) -> Result<Result<(Point, Point), Overrun<'m>>, Cut<'m>> {
        todo!()
    }

    /// Walks the receiver's machine from the step `taker` run at `start`.
    fn reached(
        &mut self,
        scope: &mut Scope<'m, '_>,
        taker: StepRef<'m>,
        start: Point,
    ) -> Result<(), Cut<'m>> {
        todo!()
    }
}
