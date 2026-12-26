//! What each goal asks, stated to any domain of the interpretation: the one
//! place a goal's form becomes a question. The solver's tactics decide the
//! questions over a machine's tables as they are stated here, and a reader
//! that decides none writes every question down.

use fair_base::{Cited, CitedText};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::machine::PairTaken;
use fair_interp::interp::session::{Interpreting, OverDesign, OverMachine, Standing, Trusted};
use fair_interp::interp::theory::{Theory, World};
use fair_sema::model::handles::{
    Branded, MachineRef, Overlap, Own, Pair, State, States, StepRef, StepTaking, Taker,
};
use fair_sema::model::start::Start;

use crate::goal::{
    self, CanTake, ForInputs, Goal, GoalForms, Holds, ReachGoal, ReachKind, StepGoal,
};
use crate::lower::NoTerm;

/// The session over a machine, of the domain `W`.
type OnMachine<'m, 'b, W> = Interpreting<'m, W, OverMachine<'m, 'b>>;

/// The pairs a case takes, each with that it is taken there.
pub(crate) type PairsTaken<'m, 'b, W> = Vec<(Own<'b, Taker<'m>>, PairTaken<'m, 'b, W>)>;

/// A pair both steps of an overlap take, with that both are taken there.
pub(crate) type BothTaken<'m, 'b, W> = (
    Own<'b, Pair<'m>>,
    <W as Theory<'m>>::Truth,
    PairsTaken<'m, 'b, W>,
);

/// One of `parts`: false where there is none.
pub(crate) fn any_of<'m, W: Theory<'m>>(w: &mut W, parts: &[W::Truth]) -> W::Truth {
    todo!()
}

/// Every one of `parts`: true where there is none.
pub(crate) fn all_of<'m, W: Theory<'m>>(w: &mut W, parts: &[W::Truth]) -> W::Truth {
    todo!()
}

/// Each of `takers`, with that it is taken on its pair, and that one of
/// them is.
pub(crate) fn one_taken<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    takers: impl IntoIterator<Item = Own<'b, Taker<'m>>>,
    w: &mut W,
) -> (W::Truth, PairsTaken<'m, 'b, W>) {
    todo!()
}

/// That `asked` holds where the machine is in `state`, or that it holds
/// where nothing asked read the machine's state.
pub(crate) fn in_state<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    state: Own<'b, State<'m>>,
    asked: W::Truth,
    w: &mut W,
) -> W::Truth {
    todo!()
}

/// That the two steps of `overlap` are both taken on no pair both take,
/// with what it is for them to be on each.
pub(crate) fn apart<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    overlap: Own<'b, Overlap<'m>>,
    w: &mut W,
) -> (W::Truth, Vec<BothTaken<'m, 'b, W>>) {
    todo!()
}

/// What a question asks of all its domain was given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asks {
    /// That the claim holds wherever all of it does.
    Always,
    /// That the claim can hold with all of it.
    Sometimes,
    /// That, for any values the step is given, where all of it can hold the
    /// claim can hold with it: what the step leaves that no fact states
    /// keeps what its type asks.
    Kept,
    /// That all of it can hold, or that it cannot even without the rules of
    /// the step's calls, so the step is never taken.
    Takes,
    /// That the claim, which the design states of functions with no body,
    /// can hold for some of them with all of it.
    Stated,
    /// Nothing alone: whether the claim holds is what the reach of a
    /// machine's states reads of the design's choices.
    Condition,
}

/// Which of the questions of a goal or of a machine one is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The goal's own.
    Goal,
    /// Whether the rules of the nth call the step makes can hold where it is
    /// made.
    Call(usize),
    /// Whether a `do` list says the order of each two calls the step makes
    /// both of, where the order changes what the step leaves.
    Order,
    /// Whether the rules hold in the nth state they have to hold in for a run
    /// to start, after the first.
    Start(usize),
    /// Whether the guard of a machine's case can hold.
    Guard,
    /// Whether a const takes the state it is asked of.
    Choice,
}

/// One question, stated to a domain of its own.
#[derive(Debug)]
pub struct Question<W, T> {
    /// Which it is.
    pub part: Part,
    /// The domain, with all it was given.
    pub domain: W,
    /// What it asks.
    pub asks: Asks,
    /// The claim it asks it of.
    pub claim: T,
}

/// How a goal is asked.
#[derive(Debug)]
pub enum Stated<'m, W, T> {
    /// By these questions: it holds where each does.
    Asked(Vec<Question<W, T>>),
    /// By evaluating the design alone.
    Computed,
    /// By the cases of its machine that can be taken, which lead from the
    /// initial state.
    Reach(Reach<'m>),
    /// By the runs of the design's machines, which no domain states.
    Runs,
    /// It has no question, for this reason.
    Unmeant(CitedText<Cited>),
}

/// What a goal asks of the reach of a machine's states, whatever each const
/// that chooses among them takes.
#[derive(Clone, Copy, Debug)]
pub enum Reach<'m> {
    /// That the initial state reaches this one.
    Reached(State<'m>),
    /// That a case leaves this one wherever the initial state reaches it.
    Left(State<'m>),
}

/// A state a machine's line names, with whether the const that chooses
/// among the states named there takes it, where one does.
#[derive(Debug)]
pub struct AtState<'m, W, T> {
    /// The state.
    pub state: State<'m>,
    /// Whether the const takes it.
    pub chosen: Option<Question<W, T>>,
}

/// One case of a machine, as the reach of its states follows it. It leads
/// nowhere where the machine stays or refuses.
#[derive(Debug)]
pub struct Case<'m, W, T> {
    /// The states it leaves.
    pub from: Vec<AtState<'m, W, T>>,
    /// The states it leads to.
    pub to: Vec<AtState<'m, W, T>>,
    /// Whether it leads out of the machine.
    pub exits: bool,
    /// Whether its guard can hold, where it has one.
    pub guard: Option<Question<W, T>>,
}

/// A machine, as the reach of its states follows it.
#[derive(Debug)]
pub struct Followed<'m, W, T> {
    /// The states it starts in.
    pub initial: Vec<AtState<'m, W, T>>,
    /// Its cases.
    pub cases: Vec<Case<'m, W, T>>,
}

/// One question stated to the domain `W`.
type OneAsked<'m, W> = Question<W, <W as Theory<'m>>::Truth>;

/// The question `asks` of `claim`, once the session gives its domain
/// everything it held back.
fn question<'m, W: World<'m>, Over: Standing<'m>>(
    (part, asks): (Part, Asks),
    (mut s, mut domain): (Interpreting<'m, W, Over>, W),
    claim: W::Truth,
) -> OneAsked<'m, W> {
    todo!()
}

/// What the questions of one goal or one machine are stated through: the
/// interpretation and what makes a domain.
struct Stating<'a, 'm, W: World<'m>> {
    within: &'m Interpreted,
    fresh: &'a mut dyn FnMut() -> W,
}

impl<'m> Goal<'m> {
    /// How this goal is asked of the design `within` interprets, each of its
    /// questions stated to a domain `fresh` makes.
    pub fn state<W: World<'m>>(
        &self,
        within: &'m Interpreted,
        fresh: &mut dyn FnMut() -> W,
    ) -> Stated<'m, W, W::Truth> {
        todo!()
    }
}

/// `machine` as the reach of its states follows it, each question stated to
/// a domain `fresh` makes.
///
/// # Errors
/// Why its cases cannot be followed, in a reader's words.
pub fn follow<'m, W: World<'m>>(
    machine: MachineRef<'m>,
    within: &'m Interpreted,
    fresh: &mut dyn FnMut() -> W,
) -> Result<Followed<'m, W, W::Truth>, CitedText<Cited>> {
    todo!()
}

fn failed<'m>(why: &fair_lang_base::Reported) -> NoTerm<'m> {
    todo!()
}

impl<'m, W: World<'m>> Stating<'_, 'm, W> {
    fn goal(&mut self, goal: &Goal<'m>) -> Result<Stated<'m, W, W::Truth>, NoTerm<'m>> {
        todo!()
    }

    fn on_machine<'b>(
        &mut self,
        m: Branded<'m, 'b>,
    ) -> Result<(OnMachine<'m, 'b, W>, W), NoTerm<'m>> {
        todo!()
    }

    /// Whether the guard of the case `step` of `m` holds on some pair it
    /// takes.
    fn can_be_taken<'b>(
        &mut self,
        part: Part,
        m: Branded<'m, 'b>,
        step: Own<'b, StepRef<'m>>,
    ) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        todo!()
    }

    fn for_inputs(&mut self, goal: &ForInputs<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        todo!()
    }

    /// Whether the rules of `start` hold in each state they have to hold in.
    fn starts(&mut self, start: &Start<'m>) -> Vec<OneAsked<'m, W>> {
        todo!()
    }

    /// What the rule no step is held to asks, none where it is a rule over a
    /// run.
    fn holds(&mut self, goal: &Holds<'m>) -> Result<Option<OneAsked<'m, W>>, NoTerm<'m>> {
        todo!()
    }

    fn step(&mut self, goal: &StepGoal<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        todo!()
    }

    fn can_take(&mut self, goal: &CanTake<'m>) -> Result<Vec<OneAsked<'m, W>>, NoTerm<'m>> {
        todo!()
    }

    /// Whether the rules of the calls of the step `open` opens a session
    /// across can all hold, as `asks` says, and whether each call's can
    /// wherever it is made.
    fn calls_hold<H: Clone>(
        &mut self,
        asks: Asks,
        open: impl Fn() -> Result<
            Interpreting<'m, W, fair_interp::interp::session::Across<'m, H>>,
            NoTerm<'m>,
        >,
    ) -> Result<Vec<OneAsked<'m, W>>, NoTerm<'m>> {
        todo!()
    }

    /// Each state of `set`, a set of states of `m`.
    fn at_each<'b>(
        &mut self,
        m: Branded<'m, 'b>,
        set: Own<'b, States<'m>>,
    ) -> Result<Vec<AtState<'m, W, W::Truth>>, NoTerm<'m>> {
        todo!()
    }

    fn followed(&mut self, m: Branded<'m, '_>) -> Result<Followed<'m, W, W::Truth>, NoTerm<'m>> {
        todo!()
    }
}

/// What the goal `asked`, of the kind `kind`, asks of its state.
fn reach(asked: ReachGoal<'_>, kind: ReachKind) -> Reach<'_> {
    todo!()
}
