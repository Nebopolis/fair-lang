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
use fair_sema::model::declared::{Declared, kind};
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
        self.gaps.push((earlier, later, most));
        self
    }

    /// The run goes through `point`.
    fn through(mut self, point: Point) -> Pick {
        self.through.push(point);
        self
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
    e.var(TimeS, Key::Time(point))
}

fn on<'s>(e: &mut Engine<'s, Key>, point: Point) -> Sx<'s, BoolS> {
    e.var(BoolS, Key::On(point))
}

fn out_of_range() -> NoTerm<'static> {
    NoTerm::from(Unanswered::from(OutOfRange))
}

impl Timeline {
    const fn with_limit(limit: usize) -> Timeline {
        Timeline {
            points: 0,
            limit,
            picks: BTreeMap::new(),
            ends: Vec::new(),
        }
    }

    fn point(&mut self) -> Result<Point, TooLong> {
        if self.points >= self.limit {
            return Err(TooLong(TimelineTrace {
                points_used: self.points,
                points_limit: self.limit,
            }));
        }
        self.points += 1;
        Ok(self.points - 1)
    }

    fn choose(&mut self, at: Point, pick: Pick) {
        self.picks.entry(at).or_default().push(pick);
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
        let gaps = (self.picks.values().flatten().flat_map(|pick| &pick.gaps)).map(|gap| gap.2);
        let unit = TimeUnit::fitting(gaps.chain([most])).map_err(|_| out_of_range())?;
        Engine::<Key>::with(|e, asks| {
            let mut given = vec![on(e, start)];
            let mut chosen = 0;
            for (at, picks) in &self.picks {
                let mut options = Vec::new();
                for pick in picks {
                    let one = e.var(BoolS, Key::Pick(chosen));
                    chosen += 1;
                    let mut holds: Vec<_> = pick.through.iter().map(|p| on(e, *p)).collect();
                    for (earlier, later, wait) in &pick.gaps {
                        let (earlier, later) = (time(e, *earlier), time(e, *later));
                        holds.push(e.within_in(unit, (earlier, later), *wait)?);
                    }
                    let all = e.and(&holds);
                    given.push(e.implies(one, all));
                    options.push(one);
                }
                let (here, any) = (on(e, *at), e.or(&options));
                given.push(e.implies(here, any));
            }
            for (at, sink) in &self.ends {
                let (here, at, sink) = (on(e, *at), time(e, *at), time(e, *sink));
                let sooner = e.within(at, sink, 0)?;
                given.push(e.implies(here, sooner));
            }
            let (from, to) = (time(e, start), time(e, end));
            let goal = e.within_in(unit, (from, to), most)?;
            let given = given.into_iter().map(|one| e.closed(one));
            let given = given.collect::<Result<Vec<_>, _>>()?;
            let goal = e.closed(goal)?;
            let (answer, remaining) = e.prove_budget(&asks, &given, goal, &mut (), *work_budget);
            *work_budget = remaining;
            match answer {
                Answer::Proved(_) => Ok(true),
                Answer::Refuted(_) => Ok(false),
                Answer::Unanswered(why) => {
                    let no = NoTerm::from(why);
                    if let NoTerm::Undecided(Blocker::Solver(unknown, _)) = no {
                        let trace = e.last_halted().cloned().map(|trace| {
                            Box::new(SolverTrace {
                                pass: "timeline",
                                stage: "goal",
                                trace,
                                top_givens: Vec::new(),
                            })
                        });
                        Err(Blocker::Solver(unknown, trace).into())
                    } else {
                        Err(no)
                    }
                }
            }
        })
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
        match held {
            Held::Waits(why) => Cut::Waits(why),
            Held::Undecided(why) => Cut::Undecided(why),
        }
    }
}

impl From<TooLong> for Held<'_> {
    fn from(too_long: TooLong) -> Self {
        Held::Undecided(NoTerm::from(Blocker::Timeline(too_long.0)))
    }
}

/// A body of a step holds errors, so its calls are not known.
impl From<&Reported> for Held<'_> {
    fn from(why: &Reported) -> Self {
        Held::Undecided(NoTerm::Failed(why.clone()))
    }
}

impl<'m> From<NoTerm<'m>> for Held<'m> {
    fn from(why: NoTerm<'m>) -> Self {
        Held::Undecided(why)
    }
}

impl From<TooLong> for Cut<'_> {
    fn from(too_long: TooLong) -> Self {
        Cut::Undecided(NoTerm::from(Blocker::Timeline(too_long.0)))
    }
}

/// A body of a step holds errors, so its calls are not known.
impl From<&Reported> for Cut<'_> {
    fn from(why: &Reported) -> Self {
        Cut::Undecided(NoTerm::Failed(why.clone()))
    }
}

impl<'m> From<NoTerm<'m>> for Cut<'m> {
    fn from(why: NoTerm<'m>) -> Self {
        Cut::Undecided(why)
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
        match &self.mode {
            WalkMode::Reply(reply) => Some(reply),
            WalkMode::Collect { .. } => None,
        }
    }

    fn reached(&self, state: State<'m>) -> bool {
        match &self.mode {
            WalkMode::Reply(_) => false,
            WalkMode::Collect { goal, .. } => goal.contains(&state),
        }
    }

    fn has_stall(&self, at: StallAt<'m>) -> bool {
        match &self.mode {
            WalkMode::Reply(_) => false,
            WalkMode::Collect { stalls, .. } => stalls.contains_key(&at),
        }
    }

    fn stall(&mut self, at: StallAt<'m>, why: Stall<'m>) -> Result<(), Cut<'m>> {
        match &mut self.mode {
            WalkMode::Reply(_) => Err(Cut::Stall(at, why)),
            WalkMode::Collect { stalls, .. } => {
                stalls.entry(at).or_insert(why);
                Ok(())
            }
        }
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
        match self {
            TimerWait::Timed(wait) => Some(*wait),
            TimerWait::Untimed | TimerWait::Guarded | TimerWait::Undecided(_) => None,
        }
    }
}

/// Whether `step` unconditionally leaves `state` without reading a state-choice constant.
fn always_leaves(step: StepRef<'_>, state: State<'_>) -> bool {
    matches!(step.taking(), StepTaking::Always)
        && step
            .sets_left()
            .is_ok_and(|mut sets| sets.any(|set| set.contains(state) && !set.chooses()))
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
        let limit = prover.limits().timeline_points();
        Walk {
            prover,
            eval,
            timeline: Timeline::with_limit(limit),
            work_budget: prover.limits().work_budget(),
            chain: Vec::new(),
            timers: BTreeMap::new(),
        }
    }

    /// A scope of the states of a machine, where a run ends at one of `targets` and
    /// each stall is recorded in `stalls`.
    pub(crate) fn to<'s>(
        &mut self,
        targets: &'s BTreeSet<State<'m>>,
        stalls: &'s mut BTreeMap<StallAt<'m>, Stall<'m>>,
    ) -> Result<Scope<'m, 's>, NoTerm<'m>> {
        self.timeline = Timeline::with_limit(self.prover.limits().timeline_points());
        self.chain.clear();
        let sink = self
            .timeline
            .point()
            .map_err(|too_long| NoTerm::from(Blocker::Timeline(too_long.0)))?;
        Ok(Scope {
            mode: WalkMode::Collect {
                goal: targets,
                stalls,
            },
            sink,
            memo: BTreeMap::new(),
            open: BTreeSet::new(),
        })
    }

    /// The points this walk's current timeline allocated.
    pub(crate) const fn points(&self) -> usize {
        self.timeline.points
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
        let Some(start) = self.unit(scope, state, step)? else {
            return Ok(true);
        };
        let key = if scope.reached(state) {
            StallAt::Step(step)
        } else {
            StallAt::State(state)
        };
        if scope.has_stall(key) {
            return Ok(true);
        }
        Ok(self
            .timeline
            .proves(start, scope.sink, most, &mut self.work_budget)?)
    }

    /// Whether every call `taker` makes ends within `most`.
    pub(crate) fn answers(&mut self, taker: StepRef<'m>, most: Rational) -> Result<bool, Held<'m>> {
        let start = self.timeline.point()?;
        self.chain = vec![(taker, None)];
        let ran = self.run(taker, start, None);
        self.chain.clear();
        Ok(self
            .timeline
            .proves(start, ran?.end, most, &mut self.work_budget)?)
    }

    /// The point where a run that enters `state` by `step` starts, or none when
    /// every path from it stalls.
    fn unit(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
        step: StepRef<'m>,
    ) -> Result<Option<Point>, Cut<'m>> {
        if let Some(known) = scope.memo.get(&(state, step)).copied() {
            return Ok(known);
        }
        if !scope.open.insert(state) {
            scope.stall(StallAt::State(state), Stall::Loop)?;
            return Ok(None);
        }
        let found = self.enter(scope, state, step);
        scope.open.remove(&state);
        if let Ok(point) = found {
            scope.memo.insert((state, step), point);
        }
        found
    }

    fn enter(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
        step: StepRef<'m>,
    ) -> Result<Option<Point>, Cut<'m>> {
        let start = self.timeline.point()?;
        let ran = match self.run(step, start, scope.reply()) {
            Ok(ran) => ran,
            Err(Held::Waits(why)) => {
                scope.stall(StallAt::Step(step), Stall::Waits(why))?;
                if !scope.reached(state) {
                    self.explore_after(scope, state)?;
                }
                return Ok(None);
            }
            Err(Held::Undecided(why)) => return Err(Cut::Undecided(why)),
        };
        if self.visit(scope, (state, step), &ran)? {
            Ok(Some(start))
        } else {
            Ok(None)
        }
    }

    /// Filters `moves` to steps whose guard is not proved impossible.
    fn reachable_moves(&self, moves: &[StepRef<'m>]) -> Vec<StepRef<'m>> {
        moves
            .iter()
            .copied()
            .filter(|step| !matches!(self.prover.step_guard(*step), Taken::Never))
            .collect()
    }

    /// Walks every state a reachable moving step leaves `state` in, to record any further stalls.
    fn explore_after(
        &mut self,
        scope: &mut Scope<'m, '_>,
        state: State<'m>,
    ) -> Result<(), Cut<'m>> {
        let moves = state.leaving_moves();
        for step in self.reachable_moves(&moves) {
            for next in step.entered() {
                self.unit(scope, next, step)?;
            }
        }
        Ok(())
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
        let (mut at, mut made, mut hit) = (start, Vec::new(), false);
        let mut limits = Vec::new();
        let waits = self.prover.within().waits();
        for (row, waited, times) in step.waited_crossings(waits)? {
            made.push(row);
            if let Some(reply) = reply {
                hit |= reply.is(&row)?;
            }
            if !waited {
                continue;
            }
            if row.deferred()? {
                limits.extend(self.cap(&row)?);
                continue;
            }
            // A call no flow carries adds no wait, however many times it is made.
            if row.arrivals().next().is_none() {
                continue;
            }
            // The step makes the call that many times, each waited for in turn. Each turn
            // allocates points, so the per-question point budget bounds the loop and leaves the
            // rule undecided past it.
            for _ in 0..times.get() {
                at = self.call(row, at)?;
            }
        }
        for (effect, through, times) in step.blocks(waits)? {
            at = self.blocked(effect, through, times.get(), at)?;
        }
        Ok(Ran {
            end: at,
            hit,
            made,
            limits,
        })
    }

    fn arrival_limit(&mut self, arrival: Arrival<'m>) -> Result<Option<Rational>, Held<'m>> {
        arrival
            .op()
            .map_or(Ok(None), |op| self.eval.ends_within(op, arrival.line()))
            .map_err(|why| Held::from(NoTerm::from(why)))
    }

    /// The most a call takes, the slowest limit of its arrivals; none where an arrival has no limit.
    fn cap(&mut self, row: &Crossing<'m>) -> Result<Option<Rational>, Held<'m>> {
        let mut slowest = Some(Rational::from(0));
        for arrival in row.arrivals() {
            let limit = self.arrival_limit(arrival)?;
            slowest = slowest
                .zip(limit)
                .map(|(slowest, limit)| slowest.max(limit));
        }
        Ok(slowest)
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
        let limit = self.eval.ends_within(effect, None).map_err(NoTerm::from)?;
        // Each of its calls waits up to the limit, one after the other; a total no number holds
        // is past any bound.
        let total = limit.and_then(|most| most.checked_mul(Rational::from(i128::from(times))).ok());
        let Some(most) = total else {
            return Err(Held::Waits(Overrun::Blocks {
                effect: effect.path(),
                through,
            }));
        };
        let end = self.timeline.point()?;
        let pick = Pick::default().gap(at, end, most).through(end);
        self.timeline.choose(at, pick);
        Ok(end)
    }

    /// The point a call made at `at` ends at: no later than its limit, and than the
    /// answers of the steps that take it, where they are bounded.
    fn call(&mut self, row: Crossing<'m>, at: Point) -> Result<Point, Held<'m>> {
        let arrivals: Vec<_> = row.arrivals().collect();
        if arrivals.is_empty() {
            return Ok(at);
        }
        let end = self.timeline.point()?;
        for arrival in arrivals {
            let cap = self.arrival_limit(arrival)?;
            let takers: Vec<_> = arrival.takers().collect();
            let mut stalled = takers
                .is_empty()
                .then_some(Overrun::Unanswered { by: arrival });
            let mut answers = Vec::new();
            for taker in takers {
                match self.answer(taker, arrival) {
                    Ok(answered) => answers.push(answered),
                    Err(Held::Waits(why)) => stalled = stalled.or(Some(why)),
                    Err(other) => return Err(other),
                }
            }
            let capped = |pick: Pick| match cap {
                Some(most) => pick.gap(at, end, most),
                None => pick,
            };
            if let Some(why) = stalled {
                if cap.is_none() {
                    return Err(Held::Waits(why));
                }
                // What the receiver answers may be too late, so only the limit holds.
                self.timeline
                    .choose(at, capped(Pick::default()).through(end));
                continue;
            }
            for (from, until) in answers {
                let pick = Pick::default().gap(at, from, Rational::from(0));
                let pick = capped(pick.gap(until, end, Rational::from(0)));
                self.timeline.choose(at, pick.through(from).through(end));
            }
        }
        Ok(end)
    }

    /// Where the run of `taker`, which takes `arrival`, starts and ends.
    fn answer(
        &mut self,
        taker: StepRef<'m>,
        arrival: Arrival<'m>,
    ) -> Result<(Point, Point), Held<'m>> {
        if let Some(cycle) = self.cycle(taker, arrival) {
            return Err(Held::Waits(cycle));
        }
        let start = self.timeline.point()?;
        self.chain.push((taker, Some(arrival)));
        let ran = self.run(taker, start, None);
        self.chain.pop();
        Ok((start, ran?.end))
    }

    /// The cycle a wait on `taker` through `arrival` makes, where the walk is already waiting on it.
    fn cycle(&self, taker: StepRef<'m>, arrival: Arrival<'m>) -> Option<Overrun<'m>> {
        let back = self.chain.iter().position(|(step, _)| *step == taker)?;
        let rest = self.chain[back + 1..].iter().filter_map(|(_, by)| *by);
        Some(Overrun::Cycle {
            through: std::iter::once(arrival).chain(rest).collect(),
        })
    }

    /// Crossings and deferred call limits pending upon entering `state` via `by`.
    fn pending_entries(
        &mut self,
        state: State<'m>,
        by: StepRef<'m>,
        ran: &Ran<'m>,
    ) -> Result<Vec<PendingEntry<'m>>, Cut<'m>> {
        // What was sent before the state's wait, for each way the run may have entered it: a
        // step that stays leaves what the steps that entered the state sent pending, as long
        // as from the start of the stay.
        let entering = state.entries();
        if entering.contains(&by) {
            return Ok(vec![PendingEntry {
                made: ran.made.clone(),
                limits: ran.limits.clone(),
            }]);
        }
        let waits = self.prover.within().waits();
        let mut entries = Vec::new();
        for step in entering {
            let (mut made, mut limits) = (ran.made.clone(), ran.limits.clone());
            for (row, waited, _) in step.waited_crossings(waits)? {
                made.push(row);
                if waited && row.deferred()? {
                    limits.extend(self.cap(&row)?);
                }
            }
            entries.push(PendingEntry { made, limits });
        }
        if entries.is_empty() {
            entries.push(PendingEntry {
                made: ran.made.clone(),
                limits: ran.limits.clone(),
            });
        }
        Ok(entries)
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
        let mut groups = Vec::new();
        for PendingEntry { made, limits } in entries {
            let (replies, cause) = match scope.reply() {
                None => self.replies(state, &made, ran.end)?,
                Some(_) => (Vec::new(), None),
            };
            if replies.is_empty() && limits.is_empty() {
                match (wait, cause) {
                    (TimerWait::Timed(_), _) => {}
                    (TimerWait::Undecided(why), _) => return Err(Cut::Undecided(why.clone())),
                    (_, Some(overrun)) => {
                        scope.stall(StallAt::State(state), Stall::Waits(overrun))?;
                        return Ok((groups, true));
                    }
                    (TimerWait::Guarded, None) => {
                        scope.stall(StallAt::State(state), Stall::GuardedTimer)?;
                        return Ok((groups, true));
                    }
                    (TimerWait::Untimed, None) => {
                        scope.stall(StallAt::State(state), Stall::Untimed)?;
                        return Ok((groups, true));
                    }
                }
            }
            groups.push(WaitGroup { replies, limits });
        }
        Ok((groups, false))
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
        if ran.hit || scope.reached(state) {
            self.timeline.ends.push((ran.end, scope.sink));
            return Ok(true);
        }
        let leaving = state.leaving();
        if leaving.is_empty() {
            scope.stall(StallAt::State(state), Stall::Terminal)?;
            return Ok(false);
        }
        let wait = self.after(state)?;
        let entries = self.pending_entries(state, by, ran)?;
        let (groups, mut stalled) = self.state_wait_groups(scope, state, ran, entries, &wait)?;
        if !stalled
            && leaving.iter().any(|step| {
                step.exits_or_fails() && !matches!(self.prover.step_guard(*step), Taken::Never)
            })
        {
            scope.stall(StallAt::State(state), Stall::Exit)?;
            stalled = true;
        }
        let raw_moving = state.leaving_moves();
        let moving = self.reachable_moves(&raw_moving);
        if stalled {
            for step in &moving {
                for next in step.entered() {
                    self.unit(scope, next, *step)?;
                }
            }
            return Ok(false);
        }
        if moving.is_empty() && !raw_moving.is_empty() {
            let stall = match wait {
                TimerWait::Guarded => Stall::GuardedTimer,
                TimerWait::Timed(_) | TimerWait::Untimed | TimerWait::Undecided(_) => {
                    Stall::Terminal
                }
            };
            scope.stall(StallAt::State(state), stall)?;
            return Ok(false);
        }
        let mut had_target = false;
        let mut picks = Vec::new();
        let timer_bound = wait.bound();
        for step in &moving {
            for next in step.entered() {
                had_target = true;
                let Some(next) = self.unit(scope, next, *step)? else {
                    continue;
                };
                for WaitGroup { replies, limits } in &groups {
                    let leave = self.timeline.point()?;
                    let mut pick = Pick::default();
                    if let Some(bound) = timer_bound {
                        pick = pick.gap(ran.end, leave, bound);
                    }
                    // The state is left once the step ended, so a call's limit counts from there.
                    for most in limits {
                        pick = pick.gap(ran.end, leave, *most);
                    }
                    for (reply, sink) in replies {
                        pick = pick.gap(*sink, leave, Rational::from(0)).through(*reply);
                    }
                    picks.push(pick.gap(leave, next, Rational::from(0)).through(next));
                }
            }
        }
        // Every step that leaves it goes to no state of the machine's sort.
        if !had_target {
            scope.stall(StallAt::State(state), Stall::Unsorted)?;
            return Ok(false);
        }
        if picks.is_empty() {
            return Ok(false);
        }
        for pick in picks {
            self.timeline.choose(ran.end, pick);
        }
        Ok(true)
    }

    /// How long `state` waits on its timer: the soonest of the timers whose moving steps
    /// cover every valuation in `state`.
    fn after(&mut self, state: State<'m>) -> Result<TimerWait<'m>, Cut<'m>> {
        if let Some(known) = self.timers.get(&state) {
            return Ok(known.clone());
        }
        let mut by_event: BTreeMap<Declared<'m, kind::Event>, Vec<StepRef<'m>>> = BTreeMap::new();
        for step in state.leaving_moves() {
            for event in step.events() {
                by_event.entry(event).or_default().push(step);
            }
        }
        let mut soonest: Option<Rational> = None;
        let mut saw_guarded = false;
        let mut undecided: Option<NoTerm<'m>> = None;
        for (event, steps) in by_event {
            let Ok(timer) = self.eval.comes_within(event) else {
                return Err(Cut::Unread);
            };
            let Some(wait) = timer else {
                continue;
            };
            if steps.iter().any(|step| always_leaves(*step, state)) {
                soonest = Some(soonest.map_or(wait, |cur| cur.min(wait)));
                continue;
            }
            if let Some(why) = steps.iter().find_map(|step| match step.taking() {
                StepTaking::Failed(why) => Some(why),
                StepTaking::Always | StepTaking::Guarded => None,
            }) {
                return Err(Cut::Undecided(NoTerm::Failed(why.clone())));
            }
            match self.prover.timer_leaves(state, event) {
                Ok(Concluded::Holds(_)) => {
                    soonest = Some(soonest.map_or(wait, |cur| cur.min(wait)));
                }
                Ok(Concluded::Breaks(_)) => {
                    saw_guarded = true;
                }
                Err(why) => {
                    undecided = undecided.or(Some(why));
                }
            }
        }
        let found = if let Some(wait) = soonest {
            TimerWait::Timed(wait)
        } else if let Some(why) = undecided {
            TimerWait::Undecided(why)
        } else if saw_guarded {
            TimerWait::Guarded
        } else {
            TimerWait::Untimed
        };
        self.timers.insert(state, found.clone());
        Ok(found)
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
        let (mut bounds, mut why) = (Vec::new(), None);
        let Some(reply) = state.reply() else {
            return Ok((bounds, why));
        };
        // The state is left once the step ended, so each reply's walk counts from there.
        for row in made {
            let mut walks = Vec::new();
            let mut silent = false;
            for arrival in row.arrivals() {
                let takers: Vec<_> = arrival.takers().collect();
                if takers.is_empty() {
                    silent = true;
                    why = why.or(Some(Overrun::Unanswered { by: arrival }));
                }
                for taker in &takers {
                    match self.replying(*taker, arrival, &reply)? {
                        Ok(walk) => walks.push(walk),
                        Err(cause) => {
                            silent = true;
                            why = why.or(Some(cause));
                        }
                    }
                }
            }
            if silent || walks.is_empty() {
                continue;
            }
            let (from, sink) = (self.timeline.point()?, self.timeline.point()?);
            for (start, ends) in walks {
                let pick = Pick::default().gap(end, from, Rational::from(0));
                let pick = pick.gap(from, start, Rational::from(0));
                let pick = pick.gap(ends, sink, Rational::from(0));
                self.timeline.choose(from, pick.through(start));
            }
            bounds.push((from, sink));
        }
        Ok((bounds, why))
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
        if let Some(cycle) = self.cycle(taker, arrival) {
            return Ok(Err(cycle));
        }
        let (start, sink) = (self.timeline.point()?, self.timeline.point()?);
        let mut scope = Scope {
            mode: WalkMode::Reply(reply.clone()),
            sink,
            memo: BTreeMap::new(),
            open: BTreeSet::new(),
        };
        // The walk extends the chain it is in, so a wait that comes back to it is a cycle.
        let depth = self.chain.len();
        self.chain.push((taker, Some(arrival)));
        let walked = self.reached(&mut scope, taker, start);
        self.chain.truncate(depth);
        match walked {
            Ok(()) => Ok(Ok((start, sink))),
            Err(Cut::Waits(why) | Cut::Stall(_, Stall::Waits(why))) => Ok(Err(why)),
            Err(Cut::Stall(..)) => Ok(Err(Overrun::Unanswered { by: arrival })),
            Err(other) => Err(other),
        }
    }

    /// Walks the receiver's machine from the step `taker` run at `start`.
    fn reached(
        &mut self,
        scope: &mut Scope<'m, '_>,
        taker: StepRef<'m>,
        start: Point,
    ) -> Result<(), Cut<'m>> {
        let ran = self.run(taker, start, scope.reply())?;
        if ran.hit {
            self.timeline.ends.push((ran.end, scope.sink));
            return Ok(());
        }
        for state in taker.entered() {
            self.visit(scope, (state, taker), &ran)?;
        }
        Ok(())
    }
}
