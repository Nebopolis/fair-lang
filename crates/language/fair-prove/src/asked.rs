//! What each goal asks, stated to any domain of the interpretation: the one
//! place a goal's form becomes a question. The solver's tactics decide the
//! questions over a machine's tables as they are stated here, and a reader
//! that decides none writes every question down.

use fair_base::{Cited, CitedText};
use fair_interp::interp::handles::CallCheck;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::machine::PairTaken;
use fair_interp::interp::session::{
    Asker, Bodies, Interpreting, OverDesign, OverMachine, SkolemPlan, Standing, Trusted,
};
use fair_interp::interp::theory::{Theory, World};
use fair_sema::model::handles::{
    Branded, MachineRef, Overlap, Own, Pair, State, States, StepRef, StepTaking, Taker,
};
use fair_sema::model::start::Start;

use crate::goal::{
    self, CanTake, ForInputs, Goal, GoalForms, Holds, Posed, ReachGoal, ReachKind, StepGoal,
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
    let mut parts = parts.iter();
    let Some(first) = parts.next() else {
        return w.truth_of(false);
    };
    parts.fold(first.clone(), |any, part| w.or(any, part.clone()))
}

/// Every one of `parts`: true where there is none.
pub(crate) fn all_of<'m, W: Theory<'m>>(w: &mut W, parts: &[W::Truth]) -> W::Truth {
    let mut parts = parts.iter();
    let Some(first) = parts.next() else {
        return w.truth_of(true);
    };
    parts.fold(first.clone(), |all, part| w.and(all, part.clone()))
}

/// Each of `takers`, with that it is taken on its pair, and that one of
/// them is.
pub(crate) fn one_taken<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    takers: impl IntoIterator<Item = Own<'b, Taker<'m>>>,
    w: &mut W,
) -> (W::Truth, PairsTaken<'m, 'b, W>) {
    let mut each = Vec::new();
    for taker in takers {
        each.push((taker, s.taken(taker, w)));
    }
    let held: Vec<W::Truth> = each.iter().map(|(_, one)| one.holds().clone()).collect();
    (any_of(w, &held), each)
}

/// That `asked` holds where the machine is in `state`, or that it holds
/// where nothing asked read the machine's state.
pub(crate) fn in_state<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    state: Own<'b, State<'m>>,
    asked: W::Truth,
    w: &mut W,
) -> W::Truth {
    match s.in_state(state, w) {
        Some(held) => w.implies(held, asked),
        None => asked,
    }
}

/// That the two steps of `overlap` are both taken on no pair both take,
/// with what it is for them to be on each.
pub(crate) fn apart<'m, 'b, W: World<'m>>(
    s: &mut OnMachine<'m, 'b, W>,
    overlap: Own<'b, Overlap<'m>>,
    w: &mut W,
) -> (W::Truth, Vec<BothTaken<'m, 'b, W>>) {
    let mut both = Vec::new();
    for takers in overlap.pairs() {
        let pair = takers[0].pair();
        let mut taken = Vec::with_capacity(3);
        let mut each: PairsTaken<'m, 'b, W> = Vec::with_capacity(2);
        for taker in takers {
            let one = s.taken(taker, w);
            taken.push(one.holds().clone());
            each.push((taker, one));
        }
        taken.extend(s.in_state(pair.state(), w));
        both.push((pair, all_of(w, &taken), each));
    }
    let held: Vec<W::Truth> = both.iter().map(|(_, holds, _)| holds.clone()).collect();
    let any = any_of(w, &held);
    (w.not(any), both)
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
    s.give_deferred(&mut domain);
    s.give_laws(&mut domain);
    Question {
        part,
        domain,
        asks,
        claim,
    }
}

/// What the questions of one goal or one machine are stated through: the
/// interpretation and what makes a domain.
struct Stating<'a, 'm, W: World<'m>> {
    within: &'m Interpreted,
    /// The part of the goal's rule that is asked, where it is not all of it.
    plan: Option<&'a SkolemPlan<'m>>,
    /// The definitions a goal's calls are read by, where not by each.
    bodies: Option<&'a Bodies<'m>>,
    fresh: &'a mut dyn FnMut() -> W,
}

impl<'m> Posed<'_, 'm> {
    /// How this is asked of the design `within` interprets, by `bodies`
    /// alone where it is some, each of its questions stated to a domain `fresh`
    /// makes.
    pub fn state<W: World<'m>>(
        self,
        within: &'m Interpreted,
        bodies: Option<&Bodies<'m>>,
        fresh: &mut dyn FnMut() -> W,
    ) -> Stated<'m, W, W::Truth> {
        if let Some(why) = self.goal.failure() {
            return Stated::Unmeant(NoTerm::Failed(why.clone()).said());
        }
        let mut to = Stating {
            within,
            plan: self.part,
            bodies,
            fresh,
        };
        to.goal(self.goal)
            .unwrap_or_else(|why| Stated::Unmeant(why.said()))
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
    let mut to = Stating {
        within,
        plan: None,
        bodies: None,
        fresh,
    };
    machine
        .branded(|m| to.followed(m))
        .map_err(|why| why.said())
}

fn failed<'m>(why: &fair_lang_base::Reported) -> NoTerm<'m> {
    NoTerm::Failed(why.clone())
}

impl<'m, W: World<'m>> Stating<'_, 'm, W> {
    fn goal(&mut self, goal: &Goal<'m>) -> Result<Stated<'m, W, W::Truth>, NoTerm<'m>> {
        const WHOLE: (Part, Asks) = (Part::Goal, Asks::Always);
        let one = match &goal.0 {
            GoalForms::Narrows(goal) if goal.narrowing.is_condition() => {
                let (Some(child), Some(parent)) =
                    (goal.narrowing.written(), goal.narrowing.inherited())
                else {
                    return Err(NoTerm::NO_TACTIC);
                };
                let mut w = (self.fresh)();
                let mut s = Interpreting::over(
                    self.within,
                    Asker::of_file(self.within.model(), child.at().file),
                    Trusted::All,
                );
                s.read_by(self.bodies);
                let claim = s.narrows(child, parent, &mut w);
                question(WHOLE, (s, w), claim)
            }
            GoalForms::Narrows(_)
            | GoalForms::Describes(_)
            | GoalForms::OverModel(_)
            | GoalForms::OverDeclared(_) => return Ok(Stated::Computed),
            GoalForms::Answers(_) | GoalForms::CanGive(_) | GoalForms::Ends(_) => {
                return Ok(Stated::Runs);
            }
            GoalForms::Reach(asked) => {
                let kind = asked.branded(|_, asked| asked.kind());
                return Ok(Stated::Reach(reach(*asked, kind)));
            }
            GoalForms::Meets(goal) => {
                let mut w = (self.fresh)();
                let given = goal.obligation.given_in();
                let who = Asker::of(self.within.model(), goal.obligation.owner().sym());
                let mut s = Interpreting::where_given(self.within, &given, who, Trusted::All);
                s.read_by(self.bodies);
                let claim = s.meets(goal.obligation, (&given, None), &mut w);
                question(WHOLE, (s, w), claim)
            }
            GoalForms::ForInputs(goal) => self.for_inputs(goal)?,
            GoalForms::Holds(goal) => {
                if let Some(start) = goal.beside(self.within.model()) {
                    return Ok(Stated::Asked(self.starts(&start)));
                }
                match self.holds(goal)? {
                    Some(one) => one,
                    None => return Ok(Stated::Runs),
                }
            }
            GoalForms::Disjoint(goal) => goal.overlap.branded(|m, overlap| {
                let (mut s, mut w) = self.on_machine(m)?;
                let (claim, _) = apart(&mut s, overlap, &mut w);
                Ok::<_, NoTerm<'m>>(question(WHOLE, (s, w), claim))
            })?,
            GoalForms::PairCovered(goal) => goal.pair.branded(|m, pair| {
                let (mut s, mut w) = self.on_machine(m)?;
                let (taken, _) = one_taken(&mut s, pair.takers(), &mut w);
                let claim = in_state(&mut s, pair.state(), taken, &mut w);
                Ok::<_, NoTerm<'m>>(question(WHOLE, (s, w), claim))
            })?,
            GoalForms::CaseTaken(goal) => goal
                .step
                .branded(|m, step| self.can_be_taken(Part::Goal, m, step))?,
            GoalForms::Starts(goal) => {
                let Some(Ok(machine)) = goal.machine.model() else {
                    return Err(NoTerm::NO_TACTIC);
                };
                let start = machine.starts_with(goal.rule.id());
                return Ok(Stated::Asked(self.starts(&start)));
            }
            GoalForms::KeepsAlone(goal) => self.keeps_alone(*goal)?,
            GoalForms::LeftWithin(goal) => self.left_within(goal)?,
            GoalForms::KeepsEnd(goal) => self.keeps_end(*goal)?,
            GoalForms::EndWithin(goal) => self.end_within(goal)?,
            GoalForms::CanTake(goal) => return Ok(Stated::Asked(self.can_take(goal)?)),
            GoalForms::Step(goal) => self.step(goal)?,
        };
        Ok(Stated::Asked(vec![one]))
    }

    fn keeps_alone(&mut self, goal: goal::KeepsAlone<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        let of = (goal.rule.step(), goal.rule);
        let who = Asker::Folder(goal.rule.rule().module().id());
        Ok(self.keeps_unmachined(Interpreting::across_lone(
            self.within,
            of,
            who,
            Trusted::All,
        )?))
    }

    fn left_within(&mut self, goal: &goal::LeftWithin<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        let of = (goal.refinement.step(), goal.refinement.clone());
        let who = Asker::Folder(goal.refinement.step().declared().module().id());
        Ok(self.within_unmachined(Interpreting::across_lone(
            self.within,
            of,
            who,
            Trusted::All,
        )?))
    }

    fn keeps_end(&mut self, goal: goal::KeepsEnd<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        let of = (goal.rule.step(), goal.rule);
        let who = Asker::Folder(goal.rule.rule().module().id());
        Ok(self.keeps_unmachined(Interpreting::across_end(
            self.within,
            of,
            false,
            who,
            Trusted::All,
        )?))
    }

    fn end_within(&mut self, goal: &goal::EndWithin<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        let of = (goal.refinement.step(), goal.refinement.clone());
        let who = Asker::of_file(self.within.model(), goal.refinement.step().at().file);
        Ok(self.within_unmachined(Interpreting::across_end(
            self.within,
            of,
            true,
            who,
            Trusted::All,
        )?))
    }

    fn keeps_unmachined<S: fair_sema::model::every::Unmachined<'m>>(
        &mut self,
        mut s: Interpreting<
            'm,
            W,
            fair_interp::interp::session::Across<'m, fair_sema::model::every::AskedRule<'m, S>>,
        >,
    ) -> OneAsked<'m, W> {
        let mut w = (self.fresh)();
        s.read_by(self.bodies);
        let claim = s.keeps_rule(&mut w);
        question((Part::Goal, Asks::Always), (s, w), claim)
    }

    fn within_unmachined<S: fair_sema::model::every::Unmachined<'m>>(
        &mut self,
        mut s: Interpreting<
            'm,
            W,
            fair_interp::interp::session::Across<
                'm,
                fair_sema::model::every::AskedRefinement<'m, S>,
            >,
        >,
    ) -> OneAsked<'m, W> {
        let mut w = (self.fresh)();
        let claim = s.still_meets(&mut w);
        question((Part::Goal, Asks::Kept), (s, w), claim)
    }

    fn on_machine<'b>(
        &mut self,
        m: Branded<'m, 'b>,
    ) -> Result<(OnMachine<'m, 'b, W>, W), NoTerm<'m>> {
        let s = Interpreting::over_machine(self.within, m, Trusted::All)?;
        Ok((s, (self.fresh)()))
    }

    /// Whether the guard of the case `step` of `m` holds on some pair it
    /// takes.
    fn can_be_taken<'b>(
        &mut self,
        part: Part,
        m: Branded<'m, 'b>,
        step: Own<'b, StepRef<'m>>,
    ) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        let (mut s, mut w) = self.on_machine(m)?;
        let (claim, _) = one_taken(&mut s, step.takes(), &mut w);
        Ok(question((part, Asks::Sometimes), (s, w), claim))
    }

    fn for_inputs(&mut self, goal: &ForInputs<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        const WHOLE: (Part, Asks) = (Part::Goal, Asks::Always);
        // A writing definition is asked across a call of it, as a step.
        if let Some(promised) = goal.promised() {
            let of = (promised.answer(), promised);
            if let Some(mut s) = Interpreting::across_definition(self.within, of, Trusted::All)? {
                let mut w = (self.fresh)();
                s.read_by(self.bodies);
                let claim = s.keeps_op(&mut w);
                return Ok(question(WHOLE, (s, w), claim));
            }
        }
        let trial = goal.trial()?;
        let asker = trial.asker(self.within.model());
        let mut s = Interpreting::over(self.within, asker, goal.trusted());
        let mut w = (self.fresh)();
        s.read_by(self.bodies);
        let claim = s.inputs(&trial, self.plan, &mut w);
        Ok(question(WHOLE, (s, w), claim))
    }

    /// Whether the rules of `start` hold in each state they have to hold in.
    fn starts(&mut self, start: &Start<'m>) -> Vec<OneAsked<'m, W>> {
        let each = start.each().into_iter().enumerate().map(|(nth, one)| {
            let part = if nth == 0 {
                Part::Goal
            } else {
                Part::Start(nth)
            };
            let mut w = (self.fresh)();
            let mut s: Interpreting<'m, W, OverDesign> =
                Interpreting::over(self.within, Asker::Everything, Trusted::All);
            s.starts(&one, &mut w);
            let claim = w.truth_of(true);
            question((part, Asks::Sometimes), (s, w), claim)
        });
        each.collect()
    }

    /// What the rule no step is held to asks, none where it is a rule over a
    /// run.
    fn holds(&mut self, goal: &Holds<'m>) -> Result<Option<OneAsked<'m, W>>, NoTerm<'m>> {
        if goal.rule.route().is_some_and(|route| route.over_run()) {
            return Ok(None);
        }
        let contract = crate::prover::contract(goal.rule)?;
        let stated = goal.rule.given_law().is_some();
        let reads_state = goal.rule.reads_state();
        let asks = match (stated, reads_state) {
            (true, _) => Asks::Stated,
            (false, true) => Asks::Sometimes,
            (false, false) => Asks::Always,
        };
        let laws = if stated { Trusted::Shown } else { Trusted::All };
        let asker = Asker::Folder(goal.rule.module().id());
        let mut s: Interpreting<'m, W, OverDesign> = Interpreting::over(self.within, asker, laws);
        let mut w = (self.fresh)();
        s.read_by(self.bodies);
        let claim = match self.plan {
            Some(plan) => s.rule_truth_skolem(plan, &mut w),
            None => s.rule_truth(contract, &mut w),
        };
        Ok(Some(question((Part::Goal, asks), (s, w), claim)))
    }

    fn step(&mut self, goal: &StepGoal<'m>) -> Result<OneAsked<'m, W>, NoTerm<'m>> {
        const WHOLE: (Part, Asks) = (Part::Goal, Asks::Always);
        let mut w = (self.fresh)();
        Ok(match goal {
            StepGoal::Keeps(asked) => {
                let mut s = Interpreting::across(self.within, asked.held, Trusted::All)?;
                s.read_by(self.bodies);
                let claim = s.keeps(&mut w);
                question(WHOLE, (s, w), claim)
            }
            StepGoal::Instances(asked) => {
                let mut s = Interpreting::across(self.within, asked.member, Trusted::All)?;
                s.read_by(self.bodies);
                let claim = s.keeps(&mut w);
                question(WHOLE, (s, w), claim)
            }
            StepGoal::StillMeets(asked) => {
                let of = asked.refinement.clone();
                let mut s = Interpreting::across(self.within, of, Trusted::All)?;
                let claim = s.still_meets(&mut w);
                question((Part::Goal, Asks::Kept), (s, w), claim)
            }
        })
    }

    fn can_take(&mut self, goal: &CanTake<'m>) -> Result<Vec<OneAsked<'m, W>>, NoTerm<'m>> {
        let within = self.within;
        match goal.step {
            goal::Taken::Machine(step) => self.calls_hold(None, || {
                Ok(Interpreting::across(within, step, Trusted::All)?)
            }),
            goal::Taken::Lone(step) => {
                let asker = Asker::Folder(step.declared().module().id());
                let open = || {
                    Ok(Interpreting::across_lone(
                        within,
                        (step, step),
                        asker,
                        Trusted::All,
                    )?)
                };
                let before = {
                    let mut s = open()?;
                    let mut w = (self.fresh)();
                    let only_types = s.before_is_only_types(&mut w) && {
                        let mut s = open()?;
                        let mut w = (self.fresh)();
                        !s.states_calls(&mut w) || !s.reads_call_gave()
                    };
                    (!only_types).then(|| CallCheck::before(step.model()))
                };
                self.calls_hold(before, open)
            }
            goal::Taken::End(step) => {
                let asker = Asker::of_file(step.model(), step.at().file);
                self.calls_hold(None, || {
                    Ok(Interpreting::across_end(
                        within,
                        (step, step),
                        false,
                        asker,
                        Trusted::All,
                    )?)
                })
            }
        }
    }

    /// Whether some state allows the step `open` opens a session across, where `before` asks
    /// that, and whether the rules of each call can all hold wherever it is made.
    fn calls_hold<H: Clone>(
        &mut self,
        before: Option<CallCheck<'m>>,
        open: impl Fn() -> Result<
            Interpreting<'m, W, fair_interp::interp::session::Across<'m, H>>,
            NoTerm<'m>,
        >,
    ) -> Result<Vec<OneAsked<'m, W>>, NoTerm<'m>> {
        let mut s = open()?;
        let mut w = (self.fresh)();
        // A step whose calls state nothing can be taken whatever it reads.
        if !s.states_calls(&mut w) {
            let claim = w.truth_of(true);
            return Ok(vec![question((Part::Goal, Asks::Always), (s, w), claim)]);
        }
        // What its calls are is known once it is read.
        let checks = s.call_checks();
        let may_be_unordered = s.may_be_unordered();
        let mut each = Vec::new();
        if let Some(before) = before {
            let mut s = open()?;
            let mut w = (self.fresh)();
            let claim = s.call_precondition(&before, &mut w);
            each.push(question((Part::Goal, Asks::Sometimes), (s, w), claim));
        } else {
            // The calls below say all that is asked of it.
            let claim = w.truth_of(true);
            each.push(question((Part::Goal, Asks::Always), (s, w), claim));
        }
        if may_be_unordered {
            let mut s = open()?;
            let mut w = (self.fresh)();
            let claim = s.is_ordered(&mut w);
            each.push(question((Part::Order, Asks::Always), (s, w), claim));
        }
        for (nth, check) in checks.iter().enumerate() {
            let mut s = open()?;
            let mut w = (self.fresh)();
            let claim = s.call_precondition(check, &mut w);
            each.push(question((Part::Call(nth), Asks::Always), (s, w), claim));
        }
        Ok(each)
    }

    /// Each state of `set`, a set of states of `m`.
    fn at_each<'b>(
        &mut self,
        m: Branded<'m, 'b>,
        set: Own<'b, States<'m>>,
    ) -> Result<Vec<AtState<'m, W, W::Truth>>, NoTerm<'m>> {
        let mut each = Vec::new();
        for state in set.members() {
            let chosen = if set.chooses() {
                let (mut s, mut w) = self.on_machine(m)?;
                let claim = s.in_set(set, state, &mut w);
                Some(question((Part::Choice, Asks::Condition), (s, w), claim))
            } else {
                None
            };
            each.push(AtState {
                state: *state,
                chosen,
            });
        }
        Ok(each)
    }

    fn followed(&mut self, m: Branded<'m, '_>) -> Result<Followed<'m, W, W::Truth>, NoTerm<'m>> {
        let initial = self.at_each(m, m.initial().map_err(failed)?)?;
        let mut cases = Vec::new();
        for step in m.steps().filter(|step| step.is_case()) {
            let mut from = Vec::new();
            for set in step.sets_left().map_err(failed)? {
                from.extend(self.at_each(m, set)?);
            }
            let to = match step.target_states().map_err(failed)? {
                Some(set) => self.at_each(m, set)?,
                None => Vec::new(),
            };
            let guard = match step.taking() {
                StepTaking::Always => None,
                StepTaking::Guarded => Some(self.can_be_taken(Part::Guard, m, step)?),
                StepTaking::Failed(why) => return Err(failed(why)),
            };
            cases.push(Case {
                from,
                to,
                exits: step.exits_or_fails(),
                guard,
            });
        }
        Ok(Followed { initial, cases })
    }
}

/// What the goal `asked`, of the kind `kind`, asks of its state.
fn reach(asked: ReachGoal<'_>, kind: ReachKind) -> Reach<'_> {
    match kind {
        ReachKind::Reached => Reach::Reached(asked.state()),
        ReachKind::Leaves => Reach::Left(asked.state()),
    }
}
