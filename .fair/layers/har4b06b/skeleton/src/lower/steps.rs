//! The goals over a machine's tables: the reach of its states, whether a
//! case is taken, and whether two steps can be taken at once or one is
//! taken whatever holds. The interpreter's session over the machine says what it is
//! for a step to be taken on a pair and for the machine to be in a state;
//! the algorithms over the machine's states are the prover's own.

use std::collections::BTreeMap;

use fair_interp::interp::readback::{ReadBack, Taking};
use fair_interp::interp::session::{Interpreting, OverMachine};
use fair_interp::interp::theory::Theory as _;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{
    Branded, Overlap, Own, Pair, Per, State, States, StepRef, StepTaking, Taker,
};
use fair_terms::TermRef;
use strum::VariantArray as _;

use super::scope::Satisfied;
use super::{Asking, Concluding, Fault, KeepsCalls, NoTerm, Solving, Truth};
use crate::asked::{PairsTaken, all_of, any_of, apart, in_state, one_taken};
use crate::goal::{ReachAsked, ReachKind};
use crate::verdict::{
    Assumed, Blocker, Concluded, Evidence, Loosely, ModelReads, Uncomputed, What, Witness,
};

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
        todo!()
    }

    fn any(&mut self, parts: &[bool]) -> bool {
        todo!()
    }

    fn all(&mut self, parts: &[bool]) -> bool {
        todo!()
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, NoTerm<'m>> {
        todo!()
    }
}

/// What evaluation reads of the model a confirm holds.
struct Reads<'a, 'r, 'm, 'b, 'e, 's>(
    &'a mut ReadBack<'r, 'm, Solving<'m, 'e, 's>, OverMachine<'m, 'b>>,
);

impl<'m, 'b> Truths<'m, 'b> for Reads<'_, '_, 'm, 'b, '_, '_> {
    type T = bool;

    fn truth(&mut self, holds: bool) -> bool {
        todo!()
    }

    fn any(&mut self, parts: &[bool]) -> bool {
        todo!()
    }

    fn all(&mut self, parts: &[bool]) -> bool {
        todo!()
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, NoTerm<'m>> {
        todo!()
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
        todo!()
    }

    fn any(&mut self, parts: &[Truth<'m, 's>]) -> Truth<'m, 's> {
        todo!()
    }

    fn all(&mut self, parts: &[Truth<'m, 's>]) -> Truth<'m, 's> {
        todo!()
    }

    fn is_in(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<Truth<'m, 's>, NoTerm<'m>> {
        todo!()
    }
}

/// That `step` leaves `state`: one of the sets it leaves holds it.
fn from<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    step: Own<'b, StepRef<'m>>,
    state: Own<'b, State<'m>>,
) -> Result<X::T, NoTerm<'m>> {
    todo!()
}

/// A truth of each state of `m`, as `f` reads it, or the first
/// reason one does not.
fn each_state<'m, 'b, X: Truths<'m, 'b>>(
    m: Branded<'m, 'b>,
    x: &mut X,
    mut f: impl FnMut(&mut X, Own<'b, State<'m>>) -> Result<X::T, NoTerm<'m>>,
) -> Result<Per<'m, 'b, State<'m>, X::T>, NoTerm<'m>> {
    todo!()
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
        todo!()
    }
}

/// Each case of a machine, with how its guard lets it be taken.
pub(crate) struct Guards<'m, 'b>(Per<'m, 'b, StepRef<'m>, Option<Taken<'m>>>);

impl<'m, 'b> Guards<'m, 'b> {
    /// The cases that `level` admits.
    fn cases(&self, level: Level) -> impl Iterator<Item = Own<'b, StepRef<'m>>> {
        todo!()
    }

    /// Whether the two levels admit the same cases.
    fn same(&self, a: Level, b: Level) -> bool {
        todo!()
    }

    /// Why the first case whose guard is not decided is not.
    fn undecided(&self) -> NoTerm<'m> {
        todo!()
    }

    /// Why a verdict `taken` at the cases that can be taken does not stand
    /// for the goal: the checker's fault or the error it rests on, where
    /// it gave one, else the first guard not decided.
    fn undecided_after(&self, taken: Concluding<'m>) -> NoTerm<'m> {
        todo!()
    }

    /// How each case of `model` lets it be taken, the guard of each that
    /// has one as `taken` asks it alone.
    pub(crate) fn of(
        m: Branded<'m, 'b>,
        mut taken: impl FnMut(Own<'b, StepRef<'m>>) -> Taken<'m>,
    ) -> Guards<'m, 'b> {
        todo!()
    }
}

/// Which states the initial one reaches through the cases `level`
/// admits, each by the truth that it does.
fn reached<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    m: Branded<'m, 'b>,
    (guards, level): (&Guards<'m, 'b>, Level),
) -> Result<Per<'m, 'b, State<'m>, X::T>, NoTerm<'m>> {
    todo!()
}

/// That a case `level` admits leaves `state` for another state, or exits.
fn leaves<'m, 'b, X: Truths<'m, 'b>>(
    x: &mut X,
    state: Own<'b, State<'m>>,
    (guards, level): (&Guards<'m, 'b>, Level),
) -> Result<X::T, NoTerm<'m>> {
    todo!()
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
        todo!()
    }
}

/// Whether a verdict holds.
fn held(verdict: &Concluding<'_>) -> bool {
    todo!()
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
        todo!()
    }

    fn reaches(&self, state: Own<'b, State<'m>>, level: Level) -> Option<bool> {
        todo!()
    }
}

impl<'m, 'b> AtLevel<'m, 'b> for Plain<'_, 'm, 'b> {
    fn guards(&self) -> &Guards<'m, 'b> {
        todo!()
    }

    fn reached(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        todo!()
    }

    fn left(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        todo!()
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
        todo!()
    }

    /// The truth that `state` is reached at `level`.
    fn reaches(&self, state: Own<'b, State<'m>>, level: Level) -> Truth<'m, 's> {
        todo!()
    }
}

/// Whether the plain reach of `m` at `level` under `x` holds `state`.
fn reaches_under<'m, 'b, X: Truths<'m, 'b, T = bool>>(
    x: &mut X,
    m: Branded<'m, 'b>,
    at: (&Guards<'m, 'b>, Level),
    state: Own<'b, State<'m>>,
) -> Option<bool> {
    todo!()
}

impl<'m, 'b> AtLevel<'m, 'b> for Solved<'_, '_, 'm, 'b, '_, '_> {
    fn guards(&self) -> &Guards<'m, 'b> {
        todo!()
    }

    fn reached(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        todo!()
    }

    fn left(&mut self, state: Own<'b, State<'m>>, level: Level) -> Concluding<'m> {
        todo!()
    }
}

/// Whether evaluation confirms that the solver's model takes the step:
/// each part it computes false is a part the solver reads loosely, and a
/// part it does not compute is the goal's reason. The parts that hold
/// only as they read what a call the step does not make gave are what it
/// assumed.
pub(super) fn confirmed_taking(taking: Taking<'_>) -> Result<Option<Assumed<'_>>, NoTerm<'_>> {
    todo!()
}

/// Whether evaluation confirms the solver's model: it computes `wanted`.
/// Another truth is a model the solver should not have given.
pub(super) fn confirmed<'m, E: Into<NoTerm<'m>>>(
    computed: Result<bool, E>,
    wanted: bool,
) -> Result<(), NoTerm<'m>> {
    todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether the case `step` is taken on some pair where `when` holds
    /// before the step: a start of a rule over a run whose condition it is.
    pub(crate) fn taken_where(
        mut self,
        step: Own<'b, StepRef<'m>>,
        when: TermRef<'m>,
    ) -> Concluding<'m> {
        todo!()
    }

    /// That the case `step` is taken on some pair, with each pair it takes
    /// and that it is taken there.
    fn pairs_taken(
        &mut self,
        step: Own<'b, StepRef<'m>>,
    ) -> (Truth<'m, 's>, PairsTaken<'m, 'b, Solving<'m, 'e, 's>>) {
        todo!()
    }

    /// Whether the guard of the case `step` holds on some pair it takes, as
    /// the solver finds and evaluation confirms.
    pub(crate) fn guard_holds(&mut self, step: Own<'b, StepRef<'m>>) -> Taken<'m> {
        todo!()
    }

    /// Asks the solver whether the overlap's two steps can be taken at once
    /// on a pair both take.
    pub(crate) fn disjoint(mut self, overlap: Own<'b, Overlap<'m>>) -> Concluding<'m> {
        todo!()
    }

    /// Asks the solver whether one of the pair's steps is taken whatever
    /// holds on it.
    pub(crate) fn covered(mut self, pair: Own<'b, Pair<'m>>) -> Concluding<'m> {
        todo!()
    }

    /// Asks the solver whether one of the moving steps leaving `state` on `event`
    /// is taken whatever holds in `state`.
    pub(crate) fn leaves_on(
        mut self,
        state: Own<'b, State<'m>>,
        event: Declared<'m, kind::Event>,
    ) -> Concluding<'m> {
        todo!()
    }
}
