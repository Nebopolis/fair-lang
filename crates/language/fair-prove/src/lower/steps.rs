//! The goals over a machine's tables: the reach of its states, whether a
//! case is taken, and whether two steps can be taken at once or one is
//! taken whatever holds. The interpreter's session over the machine says what it is
//! for a step to be taken on a pair and for the machine to be in a state;
//! the algorithms over the machine's states are the prover's own.

use std::collections::BTreeMap;

use fair_interp::interp::readback::{ReadBack, Taking, TakingParts};
use fair_interp::interp::session::{Interpreting, OverMachine};
use fair_interp::interp::theory::Theory as _;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{
    Branded, Overlap, Own, Pair, Per, State, States, StepRef, StepTaking, Taker,
};
use fair_sema::model::value::ModelNoValue;
use fair_solve::Rest;
use fair_terms::TermRef;
use strum::VariantArray as _;

use super::readout::ModelRead;
use super::scope::{ANSWERS, Guessed, Satisfied};
use super::{Asking, Concluding, Fault, KeepsCalls, NoTerm, Solving, Truth, Value};
use crate::asked::{PairsTaken, all_of, any_of, apart, in_state, one_taken};
use crate::goal::{ReachAsked, ReachKind};
use crate::verdict::{
    Assumed, Blocker, Concluded, Evidence, Loosely, ModelReads, Uncomputed, What, Witness,
};

mod ends;
pub(crate) use ends::{WaysOn, ways_on};

/// The session over a machine, of the solver's domain.
type Session<'m, 'b, 'e, 's> = Interpreting<'m, Solving<'m, 'e, 's>, OverMachine<'m, 'b>>;

/// The truths a reach over a machine's states is built of: plain truths
/// where no set of states reads a choice, the solver's terms, or what
/// evaluation reads of a model.
pub(super) trait Truths<'m, 'b> {
    /// A truth.
    type T: Clone;

    fn truth(&mut self, holds: bool) -> Self::T;
    fn any(&mut self, parts: &[Self::T]) -> Self::T;
    fn all(&mut self, parts: &[Self::T]) -> Self::T;
    /// That `state` is one of `set`, through the const that chooses among
    /// its states where there is one.
    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<Self::T, NoTerm<'m>>;
}

/// Plain truths: a set that reads a choice of state has no value.
struct Unchosen;

impl<'m, 'b> Truths<'m, 'b> for Unchosen {
    type T = bool;

    fn truth(&mut self, holds: bool) -> bool {
        holds
    }

    fn any(&mut self, parts: &[bool]) -> bool {
        parts.iter().any(|one| *one)
    }

    fn all(&mut self, parts: &[bool]) -> bool {
        parts.iter().all(|one| *one)
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, NoTerm<'m>> {
        match (set.contains(*state), set.chooses()) {
            (false, _) => Ok(false),
            (true, false) => Ok(true),
            (true, true) => Err(Fault::Unfixed.into()),
        }
    }
}

/// What evaluation reads of the model a confirm holds.
struct Reads<'a, 'r, 'm, 'b, 'e, 's>(
    &'a mut ReadBack<'r, 'm, Solving<'m, 'e, 's>, OverMachine<'m, 'b>>,
);

impl<'m, 'b> Truths<'m, 'b> for Reads<'_, '_, 'm, 'b, '_, '_> {
    type T = bool;

    fn truth(&mut self, holds: bool) -> bool {
        holds
    }

    fn any(&mut self, parts: &[bool]) -> bool {
        parts.iter().any(|one| *one)
    }

    fn all(&mut self, parts: &[bool]) -> bool {
        parts.iter().all(|one| *one)
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, NoTerm<'m>> {
        self.0.in_set(set, state).map_err(NoTerm::from)
    }
}

/// The solver's terms, and the session that says what a set of states is.
struct Solves<'l, 'm, 'b, 'e, 's> {
    w: &'l mut Asking<'m, 'e, 's>,
    s: &'l mut Session<'m, 'b, 'e, 's>,
}

impl<'m, 'b, 's> Truths<'m, 'b> for Solves<'_, 'm, 'b, '_, 's> {
    type T = Truth<'m, 's>;

    fn truth(&mut self, holds: bool) -> Truth<'m, 's> {
        self.w.domain().truth_of(holds)
    }

    fn any(&mut self, parts: &[Truth<'m, 's>]) -> Truth<'m, 's> {
        any_of(self.w.domain(), parts)
    }

    fn all(&mut self, parts: &[Truth<'m, 's>]) -> Truth<'m, 's> {
        all_of(self.w.domain(), parts)
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<Truth<'m, 's>, NoTerm<'m>> {
        Ok(self.s.in_set(set, state, self.w.domain()))
    }
}

/// That `step` leaves `state`: one of the sets it leaves holds it.
fn from<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    step: Own<'b, StepRef<'m>>,
    state: Own<'b, State<'m>>,
) -> Result<X::T, NoTerm<'m>> {
    let sets = step
        .sets_left()
        .map_err(|why| NoTerm::Failed(why.clone()))?;
    let mut any = Vec::new();
    for set in sets {
        any.push(x.is_in(set, state)?);
    }
    Ok(x.any(&any))
}

/// A truth of each state of `m`, as `f` reads it, or the first
/// reason one does not.
fn each_state<'m, 'b, X: Truths<'m, 'b>>(
    m: Branded<'m, 'b>,
    x: &mut X,
    mut f: impl FnMut(&mut X, Own<'b, State<'m>>) -> Result<X::T, NoTerm<'m>>,
) -> Result<Per<'m, 'b, State<'m>, X::T>, NoTerm<'m>> {
    let mut failed = None;
    let each = m.per_state(|state| {
        f(x, state).unwrap_or_else(|why| {
            failed.get_or_insert(why);
            x.truth(false)
        })
    });
    failed.map_or(Ok(each), Err)
}

/// How a case can be taken: whether its guard, with the cases above it
/// failing, holds on some pair it takes. A reach follows the cases that
/// can be taken, as LANGUAGE.md section 11 states, and not what the data
/// holds along a path.
#[derive(Clone, Debug)]
pub(crate) enum Taken<'m> {
    /// It has no guard.
    Always,
    /// Its guard holds of values evaluation confirms.
    Can,
    /// Whether its guard can hold is not decided, for this reason.
    Maybe(NoTerm<'m>),
    /// The solver proved its guard never holds.
    Never,
}

/// Which cases a reach is built of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, strum::VariantArray)]
enum Level {
    /// The cases that can be taken.
    Taken,
    /// Those, and the cases whose guard is not decided.
    Possible,
}

impl Level {
    const fn admits(self, taken: &Taken<'_>) -> bool {
        match taken {
            Taken::Always | Taken::Can => true,
            Taken::Never => false,
            Taken::Maybe(_) => matches!(self, Level::Possible),
        }
    }
}

/// Each case of a machine and each state a lifespan start rule may enter, with
/// how its guard or start rule lets it be taken.
pub(crate) struct Guards<'m, 'b> {
    cases: Per<'m, 'b, StepRef<'m>, Option<Taken<'m>>>,
    starts: Per<'m, 'b, State<'m>, Taken<'m>>,
}

impl<'m, 'b> Guards<'m, 'b> {
    /// The cases that `level` admits.
    fn cases(&self, level: Level) -> impl Iterator<Item = Own<'b, StepRef<'m>>> {
        let admitted = move |(step, taken): (Own<'b, StepRef<'m>>, &Option<Taken<'m>>)| {
            taken
                .as_ref()
                .is_some_and(|taken| level.admits(taken))
                .then_some(step)
        };
        self.cases.iter().filter_map(admitted)
    }

    /// Whether a start rule of the machine's lifespan may enter `state` at `level`.
    fn starts_in(&self, state: Own<'b, State<'m>>, level: Level) -> bool {
        level.admits(self.starts.get(state))
    }

    /// Whether the two levels admit the same cases and start entries.
    fn same(&self, a: Level, b: Level) -> bool {
        (self.cases.iter())
            .filter_map(|(_, taken)| taken.as_ref())
            .chain(self.starts.iter().map(|(_, taken)| taken))
            .all(|taken| a.admits(taken) == b.admits(taken))
    }

    /// Why the first case or start entry that is not decided is not.
    fn undecided(&self) -> NoTerm<'m> {
        let maybe = |taken: &Taken<'m>| match taken {
            Taken::Maybe(why) => Some(why.clone()),
            Taken::Always | Taken::Can | Taken::Never => None,
        };
        (self.cases.iter())
            .filter_map(|(_, taken)| taken.as_ref())
            .chain(self.starts.iter().map(|(_, taken)| taken))
            .find_map(maybe)
            .unwrap_or(NoTerm::NO_TACTIC)
    }

    /// Why a verdict `taken` at the cases that can be taken does not stand
    /// for the goal: the checker's fault or the error it rests on, where
    /// it gave one, else the first guard not decided.
    fn undecided_after(&self, taken: Concluding<'m>) -> NoTerm<'m> {
        match taken {
            Err(own) => own.unless_undecided(self.undecided()),
            Ok(_) => self.undecided(),
        }
    }

    /// How each case of `m` lets it be taken, and which states a lifespan start
    /// rule can enter, each asked once.
    pub(crate) fn of(
        m: Branded<'m, 'b>,
        mut taken: impl FnMut(Own<'b, StepRef<'m>>) -> Taken<'m>,
        start_entry: impl FnMut(Own<'b, State<'m>>) -> Taken<'m>,
    ) -> Guards<'m, 'b> {
        let cases = m.per_step(|step| {
            if !step.is_case() {
                return None;
            }
            Some(match step.taking() {
                StepTaking::Always => Taken::Always,
                StepTaking::Guarded => taken(step),
                StepTaking::Failed(why) => Taken::Maybe(NoTerm::Failed(why.clone())),
            })
        });
        let starts = m.per_state(start_entry);
        Guards { cases, starts }
    }
}

/// Which states the initial states and lifespan start rules reach through the
/// cases `level` admits, each by the truth that it does.
fn reached<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    m: Branded<'m, 'b>,
    (guards, level): (&Guards<'m, 'b>, Level),
) -> Result<Per<'m, 'b, State<'m>, X::T>, NoTerm<'m>> {
    let initial = m.initial().map_err(|why| NoTerm::Failed(why.clone()))?;
    let mut now = each_state(m, x, |x, state| {
        let first = x.is_in(initial, state)?;
        let started = x.truth(guards.starts_in(state, level));
        Ok(x.any(&[first, started]))
    })?;
    // A path that reaches a state passes each state at most once.
    for _ in m.states() {
        let next = each_state(m, x, |x, state| {
            let mut any = vec![now.get(state).clone()];
            for step in guards.cases(level) {
                let Some(set) = step
                    .target_states()
                    .map_err(|why| NoTerm::Failed(why.clone()))?
                else {
                    continue;
                };
                let goes = x.is_in(set, state)?;
                let mut left = Vec::new();
                for (before, was) in now.iter() {
                    let leaves = from(x, step, before)?;
                    left.push(x.all(&[leaves, was.clone()]));
                }
                let left = x.any(&left);
                any.push(x.all(&[left, goes]));
            }
            Ok(x.any(&any))
        })?;
        now = next;
    }
    Ok(now)
}

/// That a case `level` admits leaves `state` for another state, or exits.
fn leaves<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    state: Own<'b, State<'m>>,
    (guards, level): (&Guards<'m, 'b>, Level),
) -> Result<X::T, NoTerm<'m>> {
    let mut any = Vec::new();
    for step in guards.cases(level) {
        if !step
            .moves_out_of(*state)
            .map_err(|why| NoTerm::Failed(why.clone()))?
        {
            continue;
        }
        let elsewhere = match step.target_set() {
            Some(set) if set.chooses() => {
                let mut other = Vec::new();
                for to in set.members().filter(|to| *to != state) {
                    other.push(x.is_in(set, to)?);
                }
                x.any(&other)
            }
            Some(_) | None => x.truth(true),
        };
        let leaves = from(x, step, state)?;
        any.push(x.all(&[leaves, elsewhere]));
    }
    Ok(x.any(&any))
}

/// What decides a goal of reach at one level of the cases: plain truths,
/// or the solver.
trait AtLevel<'m, 'b> {
    /// The cases' guards.
    fn guards(&self) -> &Guards<'m, 'b>;

    /// Whether the initial state reaches `state` through the cases `level`
    /// admits, whatever each choice of state takes.
    fn reached(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m>;

    /// Whether a case `level` admits leaves `state` wherever the cases
    /// that may be taken reach it. It breaks only where the cases that
    /// can be taken reach it.
    fn left(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m>;

    /// The verdict on `asked`: a pass where the cases that can be
    /// taken decide it, and a break where every case that may be taken shows
    /// one.
    fn verdict(&mut self, asked: ReachAsked<'m, 'b>) -> Concluding<'m> {
        let at = self;
        let state = asked.state();
        match asked.kind() {
            ReachKind::Reached => {
                let same = at.guards().same(Level::Taken, Level::Possible);
                let possible = at.reached(state, Level::Possible);
                if !held(&possible) || same {
                    return possible;
                }
                let taken = at.reached(state, Level::Taken);
                if held(&taken) {
                    return taken;
                }
                Err(at.guards().undecided_after(taken))
            }
            ReachKind::Leaves => {
                let same = at.guards().same(Level::Taken, Level::Possible);
                let taken = at.left(state, Level::Taken);
                if held(&taken) || same {
                    return taken;
                }
                let possible = at.left(state, Level::Possible);
                if held(&possible) {
                    return Err(at.guards().undecided_after(taken));
                }
                possible
            }
        }
    }
}

/// Whether a verdict holds.
fn held(verdict: &Concluding<'_>) -> bool {
    matches!(verdict, Ok(Concluded::Holds(_)))
}

/// Reach as plain truths, where no state set is a choice: each level's
/// reach, computed once.
struct Plain<'a, 'm, 'b> {
    guards: &'a Guards<'m, 'b>,
    reach: BTreeMap<Level, Per<'m, 'b, State<'m>, bool>>,
}

impl<'a, 'm, 'b> Plain<'a, 'm, 'b> {
    /// The reach of `m` at each level, where it reads no choice of state.
    fn of(m: Branded<'m, 'b>, guards: &'a Guards<'m, 'b>) -> Option<Plain<'a, 'm, 'b>> {
        let mut reach = BTreeMap::new();
        for &level in Level::VARIANTS {
            reach.insert(level, reached(&mut Unchosen, m, (guards, level)).ok()?);
        }
        Some(Plain { guards, reach })
    }

    fn reaches(&self, state: Own<'b, State<'m>>, level: Level) -> Option<bool> {
        self.reach.get(&level).map(|all| *all.get(state))
    }
}

impl<'m, 'b> AtLevel<'m, 'b> for Plain<'_, 'm, 'b> {
    fn guards(&self) -> &Guards<'m, 'b> {
        self.guards
    }

    fn reached(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        match self.reaches(state, level) {
            Some(true) => Ok(Concluded::Holds(Evidence::Computed)),
            Some(false) => Ok(Concluded::Breaks(Witness::Choices(ModelReads::new()))),
            None => Err(Fault::NoSort.into()),
        }
    }

    fn left(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        let left = leaves(&mut Unchosen, state, (self.guards, level))?;
        let reached = (self.reaches(state, Level::Possible)).zip(self.reaches(state, Level::Taken));
        match reached {
            Some((false, _)) => Ok(Concluded::Holds(Evidence::Computed)),
            Some(_) if left => Ok(Concluded::Holds(Evidence::Computed)),
            Some((true, true)) => Ok(Concluded::Breaks(Witness::Choices(ModelReads::new()))),
            Some((true, false)) => Err(self.guards.undecided()),
            None => Err(Fault::NoSort.into()),
        }
    }
}

/// Reach as the solver's terms, where a state set is a choice: each
/// level's reach, built once, and each question asked on its own.
struct Solved<'g, 'l, 'm, 'b, 'e, 's> {
    x: Solves<'l, 'm, 'b, 'e, 's>,
    m: Branded<'m, 'b>,
    guards: &'g Guards<'m, 'b>,
    reach: BTreeMap<Level, Per<'m, 'b, State<'m>, Truth<'m, 's>>>,
}

impl<'g, 'l, 'm, 'b, 'e, 's> Solved<'g, 'l, 'm, 'b, 'e, 's> {
    /// The reach of `m` at each level, as the solver's terms.
    fn of(
        mut x: Solves<'l, 'm, 'b, 'e, 's>,
        m: Branded<'m, 'b>,
        guards: &'g Guards<'m, 'b>,
    ) -> Result<Solved<'g, 'l, 'm, 'b, 'e, 's>, NoTerm<'m>> {
        let mut reach: BTreeMap<Level, Per<'m, 'b, State<'m>, Truth<'m, 's>>> = BTreeMap::new();
        for &level in Level::VARIANTS {
            let built = reach.iter().find(|(other, _)| guards.same(**other, level));
            let terms = match built {
                Some((_, terms)) => terms.clone(),
                None => reached(&mut x, m, (guards, level))?,
            };
            reach.insert(level, terms);
        }
        Ok(Solved {
            x,
            m,
            guards,
            reach,
        })
    }

    /// The truth that `state` is reached at `level`.
    fn reaches(&self, state: Own<'b, State<'m>>, level: Level) -> Truth<'m, 's> {
        match self.reach.get(&level) {
            Some(all) => all.get(state).clone(),
            None => Err(NoTerm::from(Fault::NoSort)),
        }
    }
}

/// Whether the plain reach of `m` at `level` under `x` holds `state`.
fn reaches_under<'m, 'b, X: Truths<'m, 'b, T = bool>>(
    x: &mut X,
    m: Branded<'m, 'b>,
    at: (&Guards<'m, 'b>, Level),
    state: Own<'b, State<'m>>,
) -> Option<bool> {
    let all = reached(x, m, at).ok()?;
    Some(*all.get(state))
}

impl<'m, 'b> AtLevel<'m, 'b> for Solved<'_, '_, 'm, 'b, '_, '_> {
    fn guards(&self) -> &Guards<'m, 'b> {
        self.guards
    }

    fn reached(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        let (m, guards) = (self.m, self.guards);
        let asked = self.reaches(state, level);
        let Solves { w, s } = &mut self.x;
        w.decide(s, asked, |read, _| {
            let reached = reaches_under(&mut Reads(&mut *read), m, (guards, level), state);
            confirmed(reached.ok_or_else(|| guards.undecided()), false)?;
            Ok(Witness::Choices(read.named()))
        })
    }

    fn left(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        let guards = self.guards;
        let m = self.m;
        let reach = self.reaches(state, Level::Possible);
        let left = leaves(&mut self.x, state, (guards, level))?;
        let Solves { w, s } = &mut self.x;
        let asked = w.domain().implies(reach, left);
        w.decide(s, asked, |read, _| {
            let possible = (guards, Level::Possible);
            let reached = reaches_under(&mut Reads(&mut *read), m, possible, state);
            confirmed(reached.ok_or_else(|| guards.undecided()), true)?;
            let left = leaves(&mut Reads(&mut *read), state, (guards, level));
            confirmed(left, false)?;
            let sure = (guards, Level::Taken);
            if reaches_under(&mut Reads(&mut *read), m, sure, state) != Some(true) {
                return Err(guards.undecided());
            }
            Ok(Witness::Choices(read.named()))
        })
    }
}

/// Whether evaluation confirms that the solver's model takes the step:
/// each part it computes false is a part the solver reads loosely, and a
/// part it does not compute is the goal's reason. The parts that hold
/// only as they read what a call the step does not make gave are what it
/// assumed.
pub(super) fn confirmed_taking(taking: Taking<'_>) -> Result<Option<Assumed<'_>>, NoTerm<'_>> {
    match taking {
        Taking::Taken => Ok(None),
        Taking::Assumed(parts, why) => Ok(Some(Assumed::of(parts, why))),
        Taking::Refused(parts) => Err(Blocker::Unconfirmed(Loosely::Taking(parts)).into()),
        Taking::Uncomputed(parts, why) => Err(uncomputed(parts, why)),
    }
}

/// That evaluation does not compute `parts`, for the reason `why`.
pub(super) fn uncomputed<'m>(parts: TakingParts<'m>, why: ModelNoValue<'m>) -> NoTerm<'m> {
    match Uncomputed::of(why, What::Taking(parts)) {
        Ok(why) => why.into(),
        Err(no) => no,
    }
}

/// Whether evaluation confirms the solver's model: it computes `wanted`.
/// Another truth is a model the solver should not have given.
pub(super) fn confirmed<'m, E: Into<NoTerm<'m>>>(
    computed: Result<bool, E>,
    wanted: bool,
) -> Result<(), NoTerm<'m>> {
    match computed {
        Ok(truth) if truth == wanted => Ok(()),
        Ok(_) => Err(NoTerm::UNCONFIRMED),
        Err(why) => Err(why.into()),
    }
}

/// The goals over one machine, asked of the solver with a session over the
/// machine, both open.
pub(crate) struct Machine<'l, 'm, 'b, 'e, 's> {
    x: Solves<'l, 'm, 'b, 'e, 's>,
    m: Branded<'m, 'b>,
}

impl<'l, 'm, 'b, 'e, 's> Machine<'l, 'm, 'b, 'e, 's> {
    /// The goals over `m`, asked of `w` through `s`.
    pub(crate) fn new(
        w: &'l mut Asking<'m, 'e, 's>,
        s: &'l mut Session<'m, 'b, 'e, 's>,
        m: Branded<'m, 'b>,
    ) -> Self {
        Machine {
            x: Solves { w, s },
            m,
        }
    }

    /// Asks the goal of the reach of the machine's states, whose cases'
    /// guards are `guards`. Where no state set is a choice, plain truths
    /// decide the reach; else the solver decides it against the reach of
    /// its own terms.
    pub(crate) fn reach(
        self,
        guards: &Guards<'m, 'b>,
        asked: ReachAsked<'m, 'b>,
    ) -> Concluding<'m> {
        if let Some(mut plain) = Plain::of(self.m, guards) {
            return plain.verdict(asked);
        }
        Solved::of(self.x, self.m, guards)?.verdict(asked)
    }

    /// Whether `otherwise` is taken on `pair` (no explicit taker of `pair` is
    /// taken) and `when`, if any, holds before the step.
    pub(crate) fn untaken_where(
        mut self,
        pair: Own<'b, Pair<'m>>,
        when: Option<TermRef<'m>>,
    ) -> Concluding<'m> {
        let (taken, _) = one_taken(self.x.s, pair.takers(), self.x.w.domain());
        let mut parts = vec![self.x.w.domain().not(taken)];
        if let Some(when) = when {
            parts.push(self.x.s.holds_before(when, self.x.w.domain()));
        }
        if let Some(in_st) = self.x.s.in_state(pair.state(), self.x.w.domain()) {
            parts.push(in_st);
        }
        let conj = all_of(self.x.w.domain(), &parts);
        let Solves { w, s } = &mut self.x;
        let satisfied = w.satisfy(s, conj, KeepsCalls::Kept, |_, _| Ok(()))?;
        Ok(match satisfied {
            Satisfied::Cannot(used) => Concluded::Breaks(Witness::contradicts(&used)),
            Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
        })
    }

    /// Whether the case `step` is taken on some pair where `when` holds
    /// before the step: a start of a rule over a run whose condition it is.
    pub(crate) fn taken_where(
        mut self,
        step: Own<'b, StepRef<'m>>,
        when: TermRef<'m>,
    ) -> Concluding<'m> {
        let mut each = Vec::new();
        for (_, taken) in self.pairs_taken(step).1 {
            each.push(self.x.s.holds_taking(&taken, when, self.x.w.domain()));
        }
        let any = any_of(self.x.w.domain(), &each);
        let Solves { w, s } = &mut self.x;
        let satisfied = w.satisfy(s, any, KeepsCalls::Kept, |_, _| Ok(()))?;
        Ok(match satisfied {
            Satisfied::Cannot(used) => Concluded::Breaks(Witness::contradicts(&used)),
            Satisfied::Can => Concluded::Holds(Evidence::Satisfied),
        })
    }

    /// That the case `step` is taken on some pair, with each pair it takes
    /// and that it is taken there.
    fn pairs_taken(
        &mut self,
        step: Own<'b, StepRef<'m>>,
    ) -> (Truth<'m, 's>, PairsTaken<'m, 'b, Solving<'m, 'e, 's>>) {
        one_taken(self.x.s, step.takes(), self.x.w.domain())
    }

    /// Whether the guard of the case `step` holds on some pair it takes, as
    /// the solver finds and evaluation confirms.
    pub(crate) fn guard_holds(&mut self, step: Own<'b, StepRef<'m>>) -> Taken<'m> {
        let (any, each) = self.pairs_taken(step);
        let Solves { w, s } = &mut self.x;
        let satisfied = w.satisfy(s, any, KeepsCalls::Kept, |read, model_read| {
            let found = each
                .iter()
                .find(|(_, taken)| model_read.holds(taken.holds()) == Some(true));
            let Some((by, taken)) = found else {
                return Err(NoTerm::UNREAD);
            };
            confirmed(from(&mut Reads(&mut *read), step, by.pair().state()), true)?;
            confirmed(read.guarded(taken), true)
        });
        match satisfied {
            Ok(Satisfied::Cannot(_)) => Taken::Never,
            Ok(Satisfied::Can) => Taken::Can,
            Err(why) => Taken::Maybe(why),
        }
    }

    /// Asks the solver whether the overlap's two steps can be taken at once
    /// on a pair both take.
    pub(crate) fn disjoint(mut self, overlap: Own<'b, Overlap<'m>>) -> Concluding<'m> {
        let Solves { w, s } = &mut self.x;
        let (asked, both) = apart(*s, overlap, w.domain());
        w.decide(s, asked, |read, model_read| {
            let found = both
                .iter()
                .find(|(_, holds, _)| model_read.holds(holds) == Some(true));
            let Some((pair, _, each)) = found else {
                return Err(NoTerm::UNREAD);
            };
            for (taker, taken) in each {
                let state = taker.pair().state();
                confirmed(from(&mut Reads(&mut *read), taker.step(), state), true)?;
                confirmed(read.guarded(taken), true)?;
            }
            Ok(Witness::Pair(**pair, read.named()))
        })
    }

    /// Asks the solver whether the choice `set` cannot take `state`, whatever
    /// the choice is.
    pub(crate) fn not_in(
        mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Concluding<'m> {
        let is_in = self.x.s.in_set(set, state, self.x.w.domain());
        let Solves { w, s } = &mut self.x;
        let asked = w.domain().not(is_in);
        w.decide(s, asked, |read, _| {
            confirmed(read.in_set(set, state), true)?;
            Ok(Witness::Choices(read.named()))
        })
    }

    /// Asks the solver whether one of the pair's steps is taken whatever
    /// holds on it.
    pub(crate) fn covered(self, pair: Own<'b, Pair<'m>>) -> Concluding<'m> {
        self.one_is_taken(pair.state(), pair.takers().collect())
    }

    /// Asks the solver whether one of the moving steps leaving `state` on `event`
    /// is taken whatever holds in `state`.
    pub(crate) fn leaves_on(
        self,
        state: Own<'b, State<'m>>,
        event: Declared<'m, kind::Event>,
    ) -> Concluding<'m> {
        let mut takers = Vec::new();
        for step in self.m.steps() {
            if step.stays() || step.entered().is_empty() {
                continue;
            }
            for taker in step.takes() {
                if taker.pair().state() == state && taker.pair().event() == event {
                    takers.push(taker);
                }
            }
        }
        if takers.is_empty() {
            return Ok(Concluded::Breaks(Witness::Choices(ModelReads::new())));
        }
        self.one_is_taken(state, takers)
    }

    /// Asks the solver whether one of `takers`, each of a pair of `state`, is
    /// taken whatever holds in it.
    pub(crate) fn one_is_taken(
        mut self,
        state: Own<'b, State<'m>>,
        takers: Vec<Own<'b, Taker<'m>>>,
    ) -> Concluding<'m> {
        let Some(first_pair) = takers.first().map(|taker| *taker.pair()) else {
            return Err(Fault::Unmodelled.into());
        };
        let Solves { w, s } = &mut self.x;
        let (taken, each) = one_taken(*s, takers, w.domain());
        let asked = in_state(*s, state, taken, w.domain());
        w.decide(s, asked, |read, _| {
            for (taker, taken) in &each {
                if from(&mut Reads(&mut *read), taker.step(), state)? {
                    confirmed(read.guarded(taken), false)?;
                }
            }
            Ok(Witness::Pair(first_pair, read.named()))
        })
    }

    /// Asks the solver whether, whatever holds in `state`, some event takes one of
    /// `takers`, each of a pair of it. Each event looked for is one that takes a case where
    /// none before it does, written as a term of what holds there: first with each part that
    /// the case sets nothing beside as any event brings it, and then whole.
    pub(crate) fn some_event_takes(
        mut self,
        state: Own<'b, State<'m>>,
        takers: Vec<Own<'b, Taker<'m>>>,
    ) -> Concluding<'m> {
        let Solves { w, s } = &mut self.x;
        let mut each = Vec::with_capacity(takers.len());
        for taker in takers {
            s.taken(taker, w.domain());
            let own = s.brought(taker);
            let (may_be, leads) = s.taken_by(taker, &own, w.domain());
            let any = w.domain().and(may_be, leads);
            // One that does not read says nothing of the others.
            if any.is_ok() {
                each.push((taker, own, any));
            }
        }
        // Where no event brings anything, each case is taken by any or by none.
        if each.iter().all(|(_, own, _)| own.is_empty()) {
            return Err(NoTerm::NO_TACTIC);
        }
        let held: Vec<_> = each.iter().map(|(.., any)| any.clone()).collect();
        let can_be = any_of(w.domain(), &held);
        let mut ways = Vec::new();
        let mut said = Err(NoTerm::NO_TACTIC);
        for rest in [Rest::Kept, Rest::Written(&[], None)] {
            // A way that keeps a part reads it of the very event looked for, so those
            // written whole are looked for without it.
            let before = ways.len();
            let mut is_new = false;
            for _ in 0..ANSWERS {
                let is_taken = any_of(w.domain(), &ways[before..]);
                let there = in_state(*s, state, is_taken, w.domain());
                let there = w.domain().not(there);
                let asked = w.domain().and(there, can_be.clone());
                let Guessed::Model(model) = w.guess(s, asked)? else {
                    break;
                };
                let found = {
                    let read = ModelRead::of(w.domain(), &model);
                    (each.iter()).find(|(.., any)| read.holds(any) == Some(true))
                };
                let Some((taker, own, any)) = found else {
                    break;
                };
                let mut brings: Vec<Value<'m, 's>> = Vec::with_capacity(own.len());
                for value in own {
                    let left = own.iter().skip(brings.len());
                    let each: Vec<_> = brings.iter().chain(left).cloned().collect();
                    let (may_be, leads) = s.taken_by(*taker, &each, w.domain());
                    let asked = match rest {
                        // What its type asks of a part sets nothing beside one that is kept.
                        Rest::Kept => leads,
                        Rest::Written(..) => w.domain().and(may_be, leads),
                    };
                    let one = (w.domain()).answer_with(&model, (value, &asked), rest)?;
                    brings.push(one.unwrap_or_else(|| value.clone()));
                }
                let (may_be, leads) = s.taken_by(*taker, &brings, w.domain());
                let way = w.domain().and(may_be, leads);
                let is_known =
                    |of: &Truth<'m, 's>| of.is_err() || way.as_ref().ok() == of.as_ref().ok();
                // One that leads no further leaves the case to any event that takes it.
                if way.is_err() || ways[before..].iter().chain([any]).any(is_known) {
                    ways.push(any.clone());
                } else {
                    is_new = true;
                    ways.push(way);
                }
            }
            if is_new {
                let is_taken = any_of(w.domain(), &ways);
                let asked = in_state(*s, state, is_taken, w.domain());
                said = w.decide(s, asked, |_, _| Err(NoTerm::NO_TACTIC));
                if matches!(said, Ok(Concluded::Holds(_))) {
                    break;
                }
            }
        }
        said
    }
}
