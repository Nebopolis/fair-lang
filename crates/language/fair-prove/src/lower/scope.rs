//! What the solver's domain was given in each scope, why a model the
//! solver finds may break nothing, and the one way from the solver's
//! answer to what a goal decides: each question gives the interpreter's laws first,
//! and each model is read back over the interpreter's session.

use std::collections::{BTreeSet, HashSet};

use fair_base::{Cited, CitedText};
use fair_interp::interp::handles::{DeferredAction, Entity, Given, ReadOpen};
use fair_interp::interp::readback::{Allowed, ReadBack, Unstated};
use fair_interp::interp::session::{Interpreting, Standing};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_solve::{
    Answer, Asks, BoolS, Closed, Diagram, Model, Question, ReadsLetters, Rest, Sx, Term, Unanswered,
};

use super::natives::ModelNatives;
use super::{
    Asking, Concluding, KeepsCalls, Lowered, ModelRead, Native, NoTerm, SolverKey, SolverModel,
    Solving, Tells, Texts, Truth, Value,
};
use crate::verdict::{Blocker, Concluded, Evidence, SolverTrace, Unmet, Witness};

/// The most times a goal's question is asked again, past a model of other
/// inputs or after stating what a model's read lacked, before it is left
/// undecided.
const MOST_REFINED: usize = 8;

/// The asks of one goal's question: the first, and at most
/// [`MOST_REFINED`] more.
#[derive(Default)]
struct Rounds {
    asked: usize,
}

impl Rounds {
    /// Whether the question may be asked once more, and that it is.
    fn ask(&mut self) -> bool {
        let left = self.asked <= MOST_REFINED;
        self.asked += 1;
        #[cfg(test)]
        if left {
            super::tests::ASKS.with(|asks| asks.set(asks.get() + 1));
        }
        left
    }
}

/// The stage that asks the goal itself, as a profile and a trace name it.
pub(super) const GOAL: &str = "goal";

struct RefuteState<'m, 's> {
    question: Option<Question<'s>>,
    added_goal: Vec<bool>,
    used_of: Vec<Option<Source<'m>>>,
    active_goal_givens: Vec<Sx<'s, BoolS>>,
    active_all_givens: Vec<Sx<'s, BoolS>>,
    learnt: Vec<Sx<'s, BoolS>>,
    added_learnt: usize,
    defer_defines: bool,
}

impl RefuteState<'_, '_> {
    fn reset_question(&mut self) {
        self.question = None;
        self.added_goal.clear();
        self.used_of.clear();
        self.active_goal_givens.clear();
        self.active_all_givens.clear();
        self.added_learnt = 0;
    }
}

enum RefuteStep<'m, 's> {
    /// Proved from these givens, with where each comes from.
    Proved(Vec<(Source<'m>, Sx<'s, BoolS>)>),
    Model(Model<'s>),
}

enum OpenInputsOutcome<'m, 's> {
    Confirmed,
    HoldsKept,
    Advance {
        next: Search<'m>,
        numbers: bool,
        /// Each part of the inputs gone past, as what holds of them there.
        past: Vec<Sx<'s, BoolS>>,
    },
}

/// The most models of inputs that read a number a goal's search goes past,
/// each where another model of the same inputs keeps the goal.
const MOST_NUMBERED: usize = 1;

/// Where a truth the solver was given comes from: the interpreter's given, or the
/// domain's own, that the constants it wrote are distinct and what it
/// built a value of its own by.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Source<'m> {
    /// What the interpreter gave, for this reason.
    Given(Given<'m>),
    /// That the constants of an opaque sort the domain wrote are distinct.
    Distinct,
    /// What a value the domain made of its own is, by how it made it.
    Built,
    /// Nested field or member refinement asks hoisted out of a binder scope.
    NestedBuilt,
    /// The membership-filter half (`∀ m ∈ image · P(m)`) of an identity-filter
    /// set comprehension.
    ImageFilter,
    /// The forward-inclusion half (`∀ m ∈ src · P(m) ⇒ f(m) ∈ image`) of a set
    /// comprehension.
    ImageInto,
    /// What the body of a binder was given, some of it by the interpreter, and whether
    /// all of it is nested refinement asks.
    Within { is_nested: bool },
}

impl<'m> Source<'m> {
    /// What `givens` of the body of a binder are where they are given around it.
    fn gathered(givens: &[(Source<'m>, Sx<'_, BoolS>)], is_nested: bool) -> Source<'m> {
        match (givens.iter().all(|(from, _)| from.is_own()), is_nested) {
            (true, false) => Source::Built,
            (true, true) => Source::NestedBuilt,
            (false, is_nested) => Source::Within { is_nested },
        }
    }

    /// Whether it says only what a value the domain made is, which is so wherever it is
    /// read.
    pub(crate) const fn is_own(&self) -> bool {
        match self {
            Source::Given(_) | Source::Within { .. } => false,
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto => true,
        }
    }

    /// Whether it is what a type asks of the value it is of.
    const fn is_asked(&self) -> bool {
        matches!(self, Source::Given(given) if given.asked())
    }

    /// The function of std or the design whose law it is.
    pub(crate) fn law_of(&self) -> Option<Declared<'m, kind::Fn>> {
        match self {
            Source::Given(given) => given.law_of(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// The fact of the outside world it is.
    pub(crate) fn assumed_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self {
            Source::Given(given) => given.assumed_rule(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// Whether it is so of one step or one case alone.
    fn is_of_a_step(&self) -> bool {
        matches!(self, Source::Given(given) if given.is_of_a_step())
    }

    /// What the design states by it, as a message names it.
    fn states(&self) -> Option<CitedText<Cited>> {
        match self {
            Source::Given(given) => given.states(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// The rule it is: one the step taken states, a rule of a call, or the
    /// fact of the outside world.
    pub(crate) fn stated_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self {
            Source::Given(given) => given.stated_rule(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// The rule of a call it is, or the fact of the outside world.
    pub(crate) fn called_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        match self {
            Source::Given(given) => given.called_rule(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// The rule whose law it is: one the design states of an op with no body.
    pub(crate) fn stated_law(&self) -> Option<Declared<'m, kind::Rule>> {
        match self {
            Source::Given(given) => given.stated_law(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// The function, definition or op whose contract at a call it is.
    pub(crate) fn contract_of(&self) -> Option<Declared<'m, Any>> {
        match self {
            Source::Given(given) => given.contract_of(),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => None,
        }
    }

    /// Whether the engine may hold it back: what the domain built, or the
    /// interpreter's given that no verdict cites and every question keeps. A value
    /// a question holds a call to is none: what is asked of the call may stand outside
    /// the body that makes it.
    pub(crate) fn holds_back(&self) -> bool {
        match self {
            Source::Given(given) => {
                given.law_of().is_none()
                    && given.stated_law().is_none()
                    && given.called_rule().is_none()
                    && given.is_kept(false, false)
                    && !given.is_pinned()
            }
            Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => true,
            Source::Distinct => false,
        }
    }

    /// Whether this source is kept under the call-rule and body-unfolding flags.
    pub(crate) fn is_kept(&self, call_rules: bool, defines: bool) -> bool {
        match self {
            Source::Given(given) => given.is_kept(call_rules, defines),
            Source::Distinct
            | Source::Built
            | Source::NestedBuilt
            | Source::ImageFilter
            | Source::ImageInto
            | Source::Within { .. } => true,
        }
    }

    /// Whether this source is a nested field or collection-member type refinement.
    pub(crate) fn is_nested_ask(&self) -> bool {
        match self {
            Source::Given(given) => given.is_nested_ask(),
            Source::NestedBuilt => true,
            Source::Within { is_nested } => *is_nested,
            Source::Distinct | Source::Built | Source::ImageFilter | Source::ImageInto => false,
        }
    }

    /// Short label for profiling and tracing.
    pub(crate) fn profile_label(&self) -> String {
        match self {
            Source::Given(given) => given.profile_label(),
            Source::Distinct => "distinct".to_owned(),
            Source::Built => "built".to_owned(),
            Source::NestedBuilt => "nested_built".to_owned(),
            Source::ImageFilter => "image_filter".to_owned(),
            Source::ImageInto => "image_into".to_owned(),
            Source::Within { is_nested: false } => "within".to_owned(),
            Source::Within { is_nested: true } => "nested_within".to_owned(),
        }
    }
}

/// What one scope of the domain was given, and why a model may break
/// nothing.
#[derive(Default)]
pub(crate) struct Scope<'m, 's> {
    givens: Vec<(Source<'m>, Sx<'s, BoolS>)>,
    /// For each read a call may write that the goal's own scope made, that
    /// it is what it was.
    pins: Vec<Sx<'s, BoolS>>,
    doubts: Doubts<'m>,
}

/// Why a model the solver finds may break nothing.
#[derive(Default)]
struct Doubts<'m> {
    /// What each given whose truth failed failed with: a model may break it.
    dropped: Vec<NoTerm<'m>>,
    /// Whether a call was read by its contract alone, as its body failed.
    loose: bool,
    /// Whether an infinite-sort quantifier was lowered via a finite
    /// `SortUniverse` under-approximation (sound for UNSAT, over-approximated
    /// for SAT without concrete `ReadBack` confirmation).
    sort_universe: bool,
    /// Each read of a place a call may write, and whether it was pinned.
    reaching: Vec<(ReadOpen<'m>, bool)>,
}

impl<'m> Doubts<'m> {
    /// Why the first place a call may write whatever it does was open,
    /// and whether one was read where it is not pinned.
    fn reaching(&self) -> Option<(ReadOpen<'m>, bool)> {
        let (first, _) = self.reaching.first()?;
        let unpinned = self.reaching.iter().any(|(_, pinned)| !pinned);
        Some((first.clone(), unpinned))
    }

    /// Why a model of a question that says less than the design is not read back.
    const fn unconfirmed(&self) -> NoTerm<'static> {
        if self.sort_universe {
            NoTerm::EVERY_VALUE
        } else {
            NoTerm::LESS_STATED
        }
    }
}

/// What the body of a binder was given, with what it is where given around: first the
/// core of it, then its nested refinement asks.
pub(crate) type SplitPremises<'m, 's> = [(Vec<Sx<'s, BoolS>>, Source<'m>); 2];

impl<'m, 's> Scope<'m, 's> {
    /// Gives the solver `holds` for `from`, or where it failed, the doubt
    /// that a model may break it.
    pub(crate) fn give(&mut self, from: Source<'m>, holds: Truth<'m, 's>) {
        match holds {
            Ok(holds) => self.givens.push((from, holds)),
            Err(why) => self.doubts.dropped.push(why),
        }
    }

    /// That a call was read by its contract alone.
    pub(crate) fn loosen(&mut self) {
        self.doubts.loose = true;
    }

    /// That an infinite-sort quantifier in this scope was lowered via `SortUniverse`.
    pub(crate) fn mark_sort_universe(&mut self) {
        self.doubts.sort_universe = true;
    }

    /// A read of a place a call may write, with the truth that pins it where
    /// the goal's own scope made it.
    pub(crate) fn open(&mut self, why: ReadOpen<'m>, pin: Option<Sx<'s, BoolS>>) {
        let pinned = pin.is_some();
        self.pins.extend(pin);
        self.doubts.reaching.push((why, pinned));
    }

    /// What a call's body whose givens are held back was given, with its
    /// pins and its doubts taken into `around`.
    pub(crate) fn release(self, around: &mut Scope<'m, 's>) -> Vec<(Source<'m>, Sx<'s, BoolS>)> {
        around.pins.extend(self.pins);
        let doubts = &mut around.doubts;
        doubts.dropped.extend(self.doubts.dropped);
        doubts.loose |= self.doubts.loose;
        doubts.sort_universe |= self.doubts.sort_universe;
        doubts.reaching.extend(self.doubts.reaching);
        self.givens
    }

    /// Whether this scope has no dropped givens and no quantified givens.
    pub(crate) fn is_pure_structural(&self, engine: &fair_solve::Engine<'s, SolverKey>) -> bool {
        self.doubts.dropped.is_empty()
            && self
                .givens
                .iter()
                .all(|(_, holds)| !engine.has_quantifier(*holds))
    }

    /// What the body of a binder or a law was given, as its premise, with
    /// its doubts taken into `around`, where no read open in it is pinned.
    ///
    /// # Errors
    /// A given of it failed: without it the binder says more than the design.
    pub(crate) fn premise(
        self,
        around: &mut Scope<'m, 's>,
    ) -> Result<(Vec<Sx<'s, BoolS>>, Source<'m>), NoTerm<'m>> {
        if let Some(why) = self.doubts.dropped.into_iter().next() {
            return Err(why);
        }
        around.doubts.loose |= self.doubts.loose;
        around.doubts.sort_universe |= self.doubts.sort_universe;
        let unpinned = self
            .doubts
            .reaching
            .into_iter()
            .map(|(why, _)| (why, false));
        around.doubts.reaching.extend(unpinned);
        let from = Source::gathered(&self.givens, false);
        let holds = self.givens.into_iter().map(|(_, holds)| holds);
        Ok((holds.collect(), from))
    }

    /// What the body of a binder was given, split into core premises and
    /// deferrable nested refinement asks, with its doubts taken into `around`.
    pub(crate) fn premises(
        self,
        around: &mut Scope<'m, 's>,
    ) -> Result<SplitPremises<'m, 's>, NoTerm<'m>> {
        if let Some(why) = self.doubts.dropped.into_iter().next() {
            return Err(why);
        }
        around.doubts.loose |= self.doubts.loose;
        around.doubts.sort_universe |= self.doubts.sort_universe;
        let unpinned = self
            .doubts
            .reaching
            .into_iter()
            .map(|(why, _)| (why, false));
        around.doubts.reaching.extend(unpinned);
        let (nested, core): (Vec<_>, Vec<_>) =
            (self.givens.into_iter()).partition(|(source, _)| source.is_nested_ask());
        Ok([(core, false), (nested, true)].map(|(givens, is_nested)| {
            let from = Source::gathered(&givens, is_nested);
            (givens.into_iter().map(|(_, holds)| holds).collect(), from)
        }))
    }
}

/// What a model gives the inputs a goal depends on.
struct Inputs<'s> {
    /// What the model gives them, as facts.
    given: Diagram<'s>,
    /// Whether a given states something of a value the step makes that the
    /// goal reads.
    stated: bool,
    /// The goal and each given it depends on.
    cone: Vec<Term<'s>>,
}

/// What a refutation asks of the givens: a model of every given where the
/// goal fails.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Refuting {
    /// Of every given. A model breaks the goal.
    Rule,
    /// The same, asked only of what the step's facts state: where a model
    /// of the same inputs holds it, the value it fails at is one no fact
    /// states, which keeps what its type asks, and the goal holds.
    Stated,
    /// The same, of which calls the step makes, whatever they leave: any model
    /// is a step it may take.
    Made,
}

/// Where a refutation stands after the breaks it went past.
enum Search<'m> {
    /// No break passed.
    Fresh,
    /// A break passed rested on a write no rule of the step gives, the first
    /// of them this one.
    Unstated(ReadOpen<'m>),
    /// Each break passed was of a stated question, by a value no fact states.
    Free,
}

impl<'m> Search<'m> {
    /// The search after it also passes `next`.
    fn past(self, next: Search<'m>) -> Search<'m> {
        match (self, next) {
            (first @ Search::Unstated(_), _) => first,
            (Search::Fresh | Search::Free, next) => next,
        }
    }

    /// The verdict where the solver proved the goal but for the inputs the
    /// search went past, with what the proof used.
    fn proved(self, used: &[Source<'m>]) -> Concluding<'m> {
        match self {
            Search::Fresh => Ok(Concluded::Holds(Evidence::proved(used))),
            Search::Unstated(why) => Err(Blocker::Unstated(why.words()).into()),
            Search::Free => Ok(Concluded::Holds(Evidence::Kept)),
        }
    }

    /// The verdict where the search ends before the solver has answered of
    /// every input.
    fn given_up(self) -> NoTerm<'m> {
        match self {
            Search::Fresh | Search::Free => Blocker::Refinements(MOST_REFINED).into(),
            Search::Unstated(why) => Blocker::Unstated(why.words()).into(),
        }
    }
}

/// What the solver says of whether a step's calls can all hold.
pub(crate) enum Satisfied<'m> {
    /// They can.
    Can,
    /// They cannot, by these givens.
    Cannot(Vec<Source<'m>>),
}

/// The function a native is, in a reader's words.
fn computes(native: &Native<'_, '_>) -> CitedText<Cited> {
    match native {
        Native::Call(function) => function.of.cite(),
        Native::Before(_) => CitedText::new().text("the order of values"),
    }
}

/// How often a value that answers a question is looked for.
pub(crate) const ANSWERS: usize = 12;

/// What a search for a model finds.
pub(crate) enum Guessed<'s> {
    Model(Model<'s>),
    /// There is none.
    None,
    /// None was found with the work it may take.
    Short,
}

/// Whether `key` is that of an entity other than the one whose variable is `of`.
fn is_input(entities: &[(Entity<'_>, Term<'_>)], key: &SolverKey, of: Term<'_>) -> bool {
    match key {
        SolverKey::Entity(nth) => {
            let own = usize::try_from(*nth).ok().and_then(|nth| entities.get(nth));
            own.is_some_and(|(_, own)| *own != of)
        }
        SolverKey::Own(_) => false,
    }
}

impl<'m, 'e, 's> Asking<'m, 'e, 's> {
    /// Asks the solver for `asked` with what the session gave. A model it
    /// finds breaks the goal only where `confirm` shows it by evaluation:
    /// the interpreter's read of the model over `s`, and the model's truths of the
    /// domain's own.
    pub(crate) fn decide<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        asked: Truth<'m, 's>,
        confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        self.refute(s, Refuting::Rule, asked, confirm)
    }

    /// The same, of what the step's facts state alone: where a model of
    /// the same inputs holds the goal, the value it fails at is one no
    /// fact states, which keeps what its type asks.
    pub(crate) fn decide_stated<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        asked: Truth<'m, 's>,
        confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        self.refute(s, Refuting::Stated, asked, confirm)
    }

    /// The same, of which calls the step makes: what they leave, which a rule
    /// may not state, says nothing of it.
    pub(crate) fn decide_made<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        asked: Truth<'m, 's>,
        confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        self.refute(s, Refuting::Made, asked, confirm)
    }

    /// Whether the step's calls can all hold where `holds` does, as the
    /// givens `calls` keeps say. A model stands only where `confirm`
    /// shows it by evaluation.
    pub(crate) fn satisfy<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        holds: Truth<'m, 's>,
        calls: KeepsCalls,
        mut confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<(), NoTerm<'m>>,
    ) -> Result<Satisfied<'m>, NoTerm<'m>> {
        let asked = self.domain.engine.not(holds?);
        let closed_asked = self.domain.engine.closed(asked)?;
        let mut question: Option<Question<'s>> = None;
        let mut added_goal: Vec<bool> = Vec::new();
        let mut used_of: Vec<Source<'m>> = Vec::new();
        let mut active_givens: Vec<Sx<'s, BoolS>> = Vec::new();
        let mut rounds = Rounds::default();
        let mut confirmed = Ok(());
        while rounds.ask() {
            let model = loop {
                s.give_laws(&mut self.domain);
                let delta = self.collect_goal_delta(calls, true, &mut added_goal, |src, t| {
                    used_of.push(src);
                    active_givens.push(t);
                })?;
                let q =
                    self.ensure_question(&mut question, &delta, closed_asked, active_givens.len())?;
                self.record_lowering_if_needed();
                let (_, step_cap) = self.step_budget_cap();
                let answer = check_question(&mut self.domain, q, step_cap, active_givens.len())?;
                let model = match answer {
                    Answer::Proved(used) => {
                        self.domain.share.shows()?;
                        let used = used.iter().filter_map(|at| used_of.get(*at));
                        return Ok(Satisfied::Cannot(used.cloned().collect()));
                    }
                    Answer::Refuted(model) => model,
                    Answer::Unanswered(why) => return Err(self.domain.unanswered(why)),
                };
                let budget_before = self.domain.work_budget;
                let activated = self.check_pending_held(s, &model)?;
                q.deduct_budget(budget_before.saturating_sub(self.domain.work_budget));
                if !activated {
                    if self.domain.goal.doubts.sort_universe && q.take_no_model() {
                        continue;
                    }
                    if self.domain.inside_held || self.domain.goal.doubts.sort_universe {
                        return Err(self.domain.goal.doubts.unconfirmed());
                    }
                    let model = self.verify_refuted_doubts(q, &active_givens, asked, model)?;
                    break model;
                }
            };
            let unstated;
            (confirmed, unstated) = self.domain.confirm_model(s, &model, &mut confirm);
            if !self.restated(s, &confirmed, &unstated) {
                break;
            }
        }
        match confirmed {
            Ok(()) => Ok(Satisfied::Can),
            Err(why) => Err(why.unconfirmed_by(self.domain.goal.doubts.loose)),
        }
    }

    /// A model where `holds`, as the solver finds it with a part of the work left: a
    /// guess, which nothing confirms. Where the work ends before what is held back
    /// was read in it, the last one found is still a guess.
    pub(crate) fn guess<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        holds: Truth<'m, 's>,
    ) -> Result<Guessed<'s>, NoTerm<'m>> {
        /// A guess takes one in this many parts of the work left.
        const PART: u64 = 3;
        let most = self.domain.work_budget.div_ceil(PART);
        let end = self.domain.work_budget - most;
        let mut found = None;
        let asked = self.domain.engine.not(holds?);
        let closed_asked = self.domain.engine.closed(asked)?;
        let mut question: Option<Question<'s>> = None;
        let mut added_goal: Vec<bool> = Vec::new();
        let mut givens = 0;
        loop {
            s.give_laws(&mut self.domain);
            let delta =
                self.collect_goal_delta(KeepsCalls::Kept, true, &mut added_goal, |_, _| {
                    givens += 1;
                })?;
            let q = self.ensure_question(&mut question, &delta, closed_asked, givens)?;
            self.record_lowering_if_needed();
            let (_, step_cap) = self.step_budget_cap();
            let left = self.domain.work_budget.saturating_sub(end);
            let step_cap = step_cap.map_or(left, |cap| cap.min(left));
            let model = match check_question(&mut self.domain, q, Some(step_cap), givens)? {
                Answer::Proved(_) => {
                    self.domain.share.shows()?;
                    return Ok(Guessed::None);
                }
                Answer::Refuted(model) => model,
                Answer::Unanswered(_) => {
                    return Ok(found.map_or(Guessed::Short, Guessed::Model));
                }
            };
            let budget_before = self.domain.work_budget;
            let activated = self.check_pending_held(s, &model)?;
            q.deduct_budget(budget_before.saturating_sub(self.domain.work_budget));
            if !activated {
                return Ok(Guessed::Model(model));
            }
            found = Some(model);
        }
    }

    /// Whether the question is asked again after a model `confirmed` did
    /// not confirm: each call of `unstated`, which its read evaluated where
    /// the model gives no value, is stated there, and one was not before.
    fn restated<T, Over: Standing<'m>>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        confirmed: &Result<T, NoTerm<'m>>,
        unstated: &[Unstated<'m>],
    ) -> bool {
        confirmed.is_err() && s.state(unstated, &mut self.domain)
    }

    /// Checks whether all deferred state rules of the step's machine can hold
    /// alongside `model`. Activates violated or conflicting rules and returns
    /// `Ok(true)` to re-solve, or `Ok(false)` when `model` satisfies every
    /// deferred rule.
    fn check_pending_held<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        model: &Model<'s>,
    ) -> Result<bool, NoTerm<'m>> {
        let asks = &self.asks;
        let saved_inside_held = self.domain.inside_held;
        let known = self.domain.goal.givens.len();
        s.refine_deferred(
            &mut self.domain,
            |session, domain, check| {
                let (read, _) = domain.read_model(session, model, &mut |read, _| {
                    check(read);
                    Ok(())
                });
                read
            },
            |domain| domain.bodies.push(Scope::default()),
            |session, domain, lowered| {
                let temp = domain.bodies.pop().unwrap_or_default();
                domain.inside_held = saved_inside_held;
                let mut failed = Vec::new();
                let mut temp_rules = Vec::with_capacity(lowered.len());
                for (rule, truth) in lowered {
                    match truth {
                        Ok(truth) => temp_rules.push((rule, truth)),
                        Err(_) => failed.push(rule),
                    }
                }
                if !failed.is_empty() {
                    return Ok(DeferredAction::ActivateWithReplaced(failed));
                }
                if !temp.doubts.dropped.is_empty() {
                    return Ok(DeferredAction::ActivateAll);
                }
                // What holds of a place the rules read first is given to the goal, in no scope.
                let of_goal: Vec<Sx<'s, BoolS>> = (domain.goal.givens.iter().enumerate())
                    .filter(|(at, (from, _))| *at >= known || matches!(from, Source::Distinct))
                    .map(|(_, (_, truth))| *truth)
                    .collect();
                let mut all_terms: Vec<Term<'s>> = temp_rules
                    .iter()
                    .map(|(_, truth)| Term::from(*truth))
                    .chain(temp.givens.iter().map(|(_, truth)| Term::from(*truth)))
                    .chain(of_goal.iter().map(|truth| Term::from(*truth)))
                    .collect();
                let mut active_keys: HashSet<SolverKey> = domain
                    .entities
                    .iter()
                    .enumerate()
                    .filter(|(_, (entity, _))| session.has_entity(entity))
                    .filter_map(|(nth, _)| u32::try_from(nth).ok().map(SolverKey::Entity))
                    .collect();
                let reflected_terms: Vec<Term<'s>> = domain
                    .reflected
                    .iter()
                    .map(|one| Term::from(one.term))
                    .collect();
                for key in domain.engine.reads(&reflected_terms) {
                    active_keys.insert(key.clone());
                }
                all_terms.extend(reflected_terms);
                let shared = domain
                    .engine
                    .inputs(&all_terms, &|key| active_keys.contains(key));
                let Ok(diagram) = domain.engine.diagram(model, &shared) else {
                    return Ok(DeferredAction::ActivateAll);
                };
                let mut sub_given = diagram.facts;
                sub_given.extend(of_goal);
                sub_given.extend(temp.givens.iter().map(|(_, truth)| *truth));
                let rules_start = sub_given.len();
                sub_given.extend(temp_rules.iter().map(|(_, truth)| *truth));
                let false_goal = domain.engine.truth(false);
                match prove_budgeted(domain, asks, &sub_given, false_goal, "deferred")? {
                    Answer::Refuted(_) => {
                        if temp.doubts.sort_universe {
                            // `SortUniverse` over-approximates SAT on infinite-sort quantifiers;
                            // activate so `ReadBack` checks the deferred rule directly rather than
                            // silently accepting an unconfirmed model.
                            Ok(DeferredAction::ActivateAll)
                        } else {
                            Ok(DeferredAction::Satisfied)
                        }
                    }
                    Answer::Proved(used) => {
                        let mut to_activate = Vec::new();
                        for at in used {
                            if let Some((rule, _)) =
                                at.checked_sub(rules_start).and_then(|i| temp_rules.get(i))
                            {
                                to_activate.push(*rule);
                            }
                        }
                        if to_activate.is_empty() {
                            Ok(DeferredAction::ActivateReplacedOrAll)
                        } else {
                            Ok(DeferredAction::Activate(to_activate))
                        }
                    }
                    Answer::Unanswered(_) => Ok(DeferredAction::ActivateAll),
                }
            },
        )
    }

    /// Records lowering stats once per pass when profiling is active.
    fn record_lowering_if_needed(&mut self) {
        if let Some(started) = self.domain.profile_started
            && !self.domain.profile_lowered
        {
            self.domain.profile_lowered = true;
            let lowering_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            let mut by_source = std::collections::BTreeMap::new();
            for (src, _) in &self.domain.goal.givens {
                *by_source.entry(src.profile_label()).or_insert(0) += 1;
            }
            crate::profile::record_lowering(
                lowering_us,
                self.domain.engine.store_terms(),
                by_source,
            );
        }
    }

    /// Collects newly eligible closed givens from `self.domain.goal.givens` that
    /// have not yet been added to the active incremental `Question`.
    fn collect_goal_delta(
        &mut self,
        calls: KeepsCalls,
        include_defines: bool,
        added_goal: &mut Vec<bool>,
        mut on_added: impl FnMut(Source<'m>, Sx<'s, BoolS>),
    ) -> Result<Vec<Closed<'s>>, NoTerm<'m>> {
        added_goal.resize(self.domain.goal.givens.len(), false);
        let mut delta = Vec::new();
        for idx in 0..self.domain.goal.givens.len() {
            if added_goal[idx] {
                continue;
            }
            let (from, holds) = &self.domain.goal.givens[idx];
            if !calls.keeps_given(from, include_defines) {
                continue;
            }
            let src = from.clone();
            let term = *holds;
            added_goal[idx] = true;
            let closed = self.domain.engine.closed(term)?;
            on_added(src, term);
            delta.push(closed);
        }
        Ok(delta)
    }

    fn ensure_question<'q>(
        &mut self,
        question: &'q mut Option<Question<'s>>,
        delta: &[Closed<'s>],
        closed_asked: Closed<'s>,
        givens_len: usize,
    ) -> Result<&'q mut Question<'s>, NoTerm<'m>> {
        self.domain.stage = GOAL;
        if let Some(q) = question {
            if !delta.is_empty() {
                let res = q.add_givens(self.domain.engine, delta);
                self.domain.work_budget = q.remaining_budget();
                if let Err(why) = res {
                    self.flush_lowering_profile(givens_len);
                    return Err(self.domain.unanswered(why));
                }
            }
            return Ok(q);
        }
        let q = match self.domain.engine.question(
            &self.asks,
            delta,
            closed_asked,
            self.domain.work_budget,
        ) {
            Ok(q) => q,
            Err(why) => {
                if matches!(why, fair_solve::Unanswered::Withheld(u) if u.is_search_limit()) {
                    self.domain.work_budget = 0;
                } else if let Some(halted) = self.domain.engine.last_halted() {
                    self.domain.work_budget =
                        self.domain.work_budget.saturating_sub(halted.work_spent);
                }
                self.flush_lowering_profile(givens_len);
                return Err(self.domain.unanswered(why));
            }
        };
        self.domain.work_budget = q.remaining_budget();
        Ok(question.insert(q))
    }

    /// Returns `(held_reserve, step_cap)` for checking a question.
    /// When `Pass::Held` skips an inside-binder call, half of the pass's work
    /// stays reserved for `Pass::Whole` so both passes share one goal budget.
    fn step_budget_cap(&self) -> (u64, Option<u64>) {
        let held_reserve = if self.domain.pass == super::Pass::Held && self.domain.inside_held {
            self.domain.share.work / 2
        } else {
            0
        };
        let step_cap =
            (held_reserve > 0).then(|| self.domain.work_budget.saturating_sub(held_reserve));
        (held_reserve, step_cap)
    }

    fn flush_lowering_profile(&mut self, givens_len: usize) {
        if self.domain.profile_started.is_some() {
            self.record_lowering_if_needed();
            let searches = self.domain.engine.take_search_stats();
            if !searches.is_empty() {
                crate::profile::record_attempt(crate::profile::AttemptProfile {
                    pass: self.domain.pass.label(),
                    stage: GOAL,
                    givens: givens_len,
                    searches,
                });
            }
        }
    }

    fn verify_refuted_doubts(
        &mut self,
        q: &mut Question<'s>,
        active_all_givens: &[Sx<'s, BoolS>],
        asked: Sx<'s, BoolS>,
        model: Model<'s>,
    ) -> Result<Model<'s>, NoTerm<'m>> {
        if let Some(why) = self.domain.goal.doubts.dropped.first() {
            return Err(why.clone());
        }
        match self.domain.goal.doubts.reaching() {
            None => Ok(model),
            Some((why, true)) => Err(Blocker::Open(why.words()).into()),
            Some((why, false)) => {
                let mut pinned_givens = active_all_givens.to_vec();
                pinned_givens.extend(self.domain.goal.pins.iter().copied());
                let budget_before = self.domain.work_budget;
                let res =
                    prove_budgeted(&mut self.domain, &self.asks, &pinned_givens, asked, "pin");
                q.deduct_budget(budget_before.saturating_sub(self.domain.work_budget));
                match res? {
                    Answer::Proved(_) => Err(Blocker::Open(why.words()).into()),
                    Answer::Refuted(pinned) => Ok(pinned),
                    Answer::Unanswered(why) => Err(self.domain.unanswered(why)),
                }
            }
        }
    }

    /// A model of every given and of `facts` that meets `kept`, where there is
    /// one. It may be one the search went past.
    fn met_at(
        &mut self,
        facts: &[Sx<'s, BoolS>],
        kept: Sx<'s, BoolS>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<Option<Model<'s>>, NoTerm<'m>> {
        let mut pinned = state.active_goal_givens.clone();
        pinned.extend(facts);
        let holds = self.domain.engine.not(kept);
        let budget_before = self.domain.work_budget;
        let met = match prove_budgeted(&mut self.domain, &self.asks, &pinned, holds, "inputs")? {
            Answer::Refuted(met) => {
                if self.domain.goal.doubts.sort_universe {
                    // `SortUniverse` over-approximates SAT on infinite-sort quantifiers, so an
                    // unconfirmed model of `pinned ∧ goal` cannot safely block this input tuple.
                    return Err(NoTerm::EVERY_VALUE);
                }
                Some(met)
            }
            Answer::Proved(_) => {
                self.domain.share.shows()?;
                None
            }
            Answer::Unanswered(why) => return Err(self.domain.unanswered(why)),
        };
        if let Some(q) = &mut state.question {
            q.deduct_budget(budget_before.saturating_sub(self.domain.work_budget));
        }
        Ok(met)
    }

    fn check_open_inputs<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        refuting: Refuting,
        model: &Model<'s>,
        asked: Sx<'s, BoolS>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<OpenInputsOutcome<'m, 's>, NoTerm<'m>> {
        let Some(inputs) = self
            .domain
            .inputs_of(s, model, asked, &state.active_goal_givens)
        else {
            return Ok(OpenInputsOutcome::Confirmed);
        };
        let inputs = inputs?;
        if refuting == Refuting::Stated && !inputs.stated {
            self.domain.share.shows()?;
            return Ok(OpenInputsOutcome::HoldsKept);
        }
        let other = self.met_at(&inputs.given.facts, asked, state)?;
        let open = match &other {
            Some(other) => ModelRead::of(&self.domain, model).left_open(other, &inputs.cone)?,
            None => None,
        };
        let numbers = inputs.given.numbers;
        let these = self.domain.engine.and(&inputs.given.facts);
        Ok(match (refuting, other) {
            (Refuting::Rule | Refuting::Made, _) => match open {
                Some(open) => OpenInputsOutcome::Advance {
                    next: Search::Unstated(open),
                    numbers,
                    past: vec![these],
                },
                None => OpenInputsOutcome::Confirmed,
            },
            // Wherever the facts allow what this model gives the values the step
            // makes, those inputs keep the goal as these do.
            (Refuting::Stated, Some(other)) => {
                let alike = (self.domain).kept_by(&other, asked, &state.active_goal_givens)?;
                OpenInputsOutcome::Advance {
                    next: Search::Free,
                    numbers,
                    past: vec![these, alike],
                }
            }
            (Refuting::Stated, None) => OpenInputsOutcome::Confirmed,
        })
    }

    fn next_refute_model<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        asked: Sx<'s, BoolS>,
        closed_asked: Closed<'s>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<RefuteStep<'m, 's>, NoTerm<'m>> {
        loop {
            s.give_laws(&mut self.domain);
            let mut delta = self.collect_goal_delta(
                KeepsCalls::Kept,
                !state.defer_defines,
                &mut state.added_goal,
                |src, t| {
                    state.used_of.push(Some(src));
                    state.active_goal_givens.push(t);
                    state.active_all_givens.push(t);
                },
            )?;
            for &clause in &state.learnt[state.added_learnt..] {
                delta.push(self.domain.engine.closed(clause)?);
                state.used_of.push(None);
                state.active_all_givens.push(clause);
            }
            state.added_learnt = state.learnt.len();
            let q = self.ensure_question(
                &mut state.question,
                &delta,
                closed_asked,
                state.active_all_givens.len(),
            )?;
            self.record_lowering_if_needed();
            let (held_reserve, step_cap) = self.step_budget_cap();
            // The question with the definitions its calls are read by has its turn.
            let step_cap = if state.defer_defines {
                let left = self.domain.work_budget.saturating_sub(held_reserve);
                Some(left.div_ceil(2))
            } else {
                step_cap
            };
            let places_of = |is_one: fn(&Given<'m>) -> bool| {
                let given = state.used_of.iter().enumerate();
                given.filter_map(move |(at, of)| {
                    matches!(of, Some(Source::Given(from)) if is_one(from)).then_some(at)
                })
            };
            q.lead_with(places_of(Given::leads));
            // The rules a goal names say what it rests on, and no type is named among them.
            if self.domain.share.tells == Tells::Fitting {
                q.trail_with(places_of(Given::asked));
            }
            let answer =
                check_question(&mut self.domain, q, step_cap, state.active_all_givens.len())?;
            let model = match answer {
                Answer::Proved(used) => {
                    let used = used.iter().filter_map(|at| {
                        let of = state.used_of.get(*at)?.clone()?;
                        Some((of, *state.active_all_givens.get(*at)?))
                    });
                    let used = used.collect();
                    return Ok(RefuteStep::Proved(used));
                }
                Answer::Refuted(model) => model,
                Answer::Unanswered(why) => {
                    let poisoned = q.is_poisoned() || why.withheld_by_laws();
                    let err = self.domain.unanswered(why);
                    // A search that faulted answers no more than one that ran out.
                    if self.domain.work_budget > held_reserve && state.defer_defines {
                        if poisoned {
                            state.reset_question();
                        }
                        state.defer_defines = false;
                        continue;
                    }
                    return Err(err);
                }
            };
            let budget_before = self.domain.work_budget;
            let activated = self.check_pending_held(s, &model)?;
            q.deduct_budget(budget_before.saturating_sub(self.domain.work_budget));
            if activated {
                continue;
            }
            // No model of every value of a type stands, so one more proof is sought of every fact.
            if self.domain.goal.doubts.sort_universe && q.take_no_model() {
                continue;
            }
            if self.domain.inside_held || self.domain.goal.doubts.sort_universe {
                if state.defer_defines {
                    state.defer_defines = false;
                    continue;
                }
                return Err(self.domain.goal.doubts.unconfirmed());
            }
            if state.defer_defines
                && (!self.domain.goal.doubts.dropped.is_empty()
                    || self.domain.goal.doubts.reaching().is_some())
            {
                state.defer_defines = false;
                continue;
            }
            let model = self.verify_refuted_doubts(q, &state.active_all_givens, asked, model)?;
            return Ok(RefuteStep::Model(model));
        }
    }

    /// What the design states, of all a proof of `asked` `used`, that no value
    /// meets: it shows the opposite of `asked` too. None where the solver does
    /// not find so in a small part of the work.
    fn unmet(
        &mut self,
        used: &[(Source<'m>, Sx<'s, BoolS>)],
        asked: Sx<'s, BoolS>,
    ) -> Result<Option<Unmet<'m>>, NoTerm<'m>> {
        /// The most work it takes.
        const WORK: u64 = 100_000;
        let kept: Vec<_> = used.iter().filter(|(of, _)| !of.is_of_a_step()).collect();
        if !kept.iter().any(|(of, _)| of.states().is_some()) {
            return Ok(None);
        }
        let given: Vec<_> = kept.iter().map(|(_, holds)| *holds).collect();
        let mut goals = vec![self.domain.engine.not(asked)];
        // The proof may rest on what is so of the step alone.
        goals.extend((kept.len() < used.len()).then_some(asked));
        let whole = self.domain.work_budget;
        self.domain.work_budget = whole.min(WORK);
        let mut by: BTreeSet<usize> = BTreeSet::new();
        let mut shown = Ok(true);
        for goal in goals {
            shown =
                prove_budgeted(&mut self.domain, &self.asks, &given, goal, "unmet").map(|answer| {
                    match answer {
                        Answer::Proved(used) => {
                            by.extend(used);
                            true
                        }
                        Answer::Refuted(_) | Answer::Unanswered(_) => false,
                    }
                });
            if !matches!(shown, Ok(true)) {
                break;
            }
        }
        self.domain.work_budget = whole;
        if !shown? {
            return Ok(None);
        }
        if kept.len() == used.len() {
            by.extend(0..kept.len());
        }
        let mut unmet = Unmet::default();
        for (of, _) in by.iter().filter_map(|at| kept.get(*at)) {
            if let Some(said) = of.states().filter(|said| !unmet.stated.contains(said)) {
                unmet.stated.push(said);
            }
            unmet.contracts.extend(of.contract_of());
        }
        Ok(Some(unmet))
    }

    /// What the solver says of `asked` over the givens, searching past each
    /// model of inputs a value no rule of the step gives could keep the
    /// goal at. A model stands only where `confirm` shows it by evaluation.
    fn refute<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        refuting: Refuting,
        asked: Truth<'m, 's>,
        mut confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        let asked = asked?;
        let mut confirm = |read: &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
                           model: &ModelRead<'_, 'm, 'e, 's>| {
            let witness = confirm(read, model)?;
            // A law is given at the terms the goal has, and may rule the model
            // out at a value none of them is, such as one a contract calls itself at.
            if refuting != Refuting::Stated
                && let Allowed::Unfound(gave) = read.calls_are_allowed()?
            {
                return Err(Blocker::Unshown(Box::new(witness), gave).into());
            }
            if let Some(why) = read.held_back() {
                return Err(why.into());
            }
            Ok(witness)
        };
        let closed_asked = self.domain.engine.closed(asked)?;
        let mut state = RefuteState {
            question: None,
            added_goal: Vec::new(),
            used_of: Vec::new(),
            active_goal_givens: Vec::new(),
            active_all_givens: Vec::new(),
            learnt: Vec::new(),
            added_learnt: 0,
            defer_defines: s.uses_induction(),
        };
        let mut search = Search::Fresh;
        let mut numbered = 0;
        let mut lacked: Option<NoTerm<'m>> = None;
        let mut rounds = Rounds::default();
        while rounds.ask() {
            let model = match self.next_refute_model(s, asked, closed_asked, &mut state)? {
                RefuteStep::Proved(used) => {
                    self.domain.share.shows()?;
                    if refuting == Refuting::Rule
                        && let Some(unmet) = self.unmet(&used, asked)?
                    {
                        return Err(Blocker::Unmet(unmet).into());
                    }
                    let used: Vec<_> = used.into_iter().map(|(of, _)| of).collect();
                    return search.proved(&used);
                }
                RefuteStep::Model(model) => model,
            };
            let (confirmed, unstated) = self.domain.confirm_model(s, &model, &mut confirm);
            let restated = self.restated(s, &confirmed, &unstated);
            lacked = confirmed.as_ref().err().filter(|_| restated).cloned();
            if confirmed.is_err() && (state.defer_defines || restated) {
                state.defer_defines = false;
                continue;
            }
            if confirmed.is_ok() && refuting != Refuting::Made {
                // A value that keeps the goal is one only where it meets every definition.
                if refuting == Refuting::Stated && state.defer_defines {
                    state.defer_defines = false;
                    continue;
                }
                match self.check_open_inputs(s, refuting, &model, asked, &mut state)? {
                    OpenInputsOutcome::HoldsKept => return Ok(Concluded::Holds(Evidence::Kept)),
                    OpenInputsOutcome::Advance {
                        next,
                        numbers,
                        past,
                    } => {
                        search = search.past(next);
                        if numbers {
                            numbered += 1;
                            if numbered > MOST_NUMBERED {
                                break;
                            }
                        }
                        for inputs in past {
                            state.learnt.push(self.domain.engine.not(inputs));
                        }
                        continue;
                    }
                    OpenInputsOutcome::Confirmed => {}
                }
            }
            return self.domain.confirmed_by(confirmed);
        }
        match lacked {
            Some(why) => self.domain.confirmed_by(Err(why)),
            None => Err(search.given_up()),
        }
    }
}

impl<'m, 'e, 's> Solving<'m, 'e, 's> {
    /// A value that reads the inputs alone with which `asked` holds in `model`, as it
    /// does of the one `model` gives `gives`: none where each that is read is in `had`.
    /// A text that nothing says anything of is that of `least`.
    pub(crate) fn answer(
        &mut self,
        model: &Model<'s>,
        (gives, asked): (&Value<'m, 's>, &Truth<'m, 's>),
        (had, least): (&[Value<'m, 's>], Option<&Value<'m, 's>>),
    ) -> Result<Option<Value<'m, 's>>, NoTerm<'m>> {
        let had: Vec<Term<'s>> = had.iter().flatten().map(Lowered::term).collect();
        let least = least.and_then(|least| least.as_ref().ok());
        let reads = ReadsLetters(self.share.texts != Texts::Opaque);
        let least = least.map(|least| (least.term(), reads));
        self.answer_with(model, (gives, asked), Rest::Written(&had, least))
    }

    /// A value with which `asked` holds in `model`, as it does of the one `model` gives
    /// `gives`: one that reads the inputs alone but where `rest` keeps a part of `gives`,
    /// and none where it keeps all of it.
    pub(crate) fn answer_with(
        &mut self,
        model: &Model<'s>,
        (gives, asked): (&Value<'m, 's>, &Truth<'m, 's>),
        rest: Rest<'_, 's>,
    ) -> Result<Option<Value<'m, 's>>, NoTerm<'m>> {
        let (gives, asked) = (gives.clone()?, asked.clone()?);
        let (entities, next) = (&self.entities, &mut self.next);
        let mut name = || {
            *next += 1;
            SolverKey::Own(*next - 1)
        };
        let inputs = |key: &SolverKey| is_input(entities, key, gives.term());
        // What a type asks of the value is so of that one alone.
        let all = self.goal.givens.iter();
        let said = all.filter(|(from, _)| !from.is_asked());
        let said: Vec<_> = said.map(|(_, holds)| *holds).collect();
        let wanted = (gives.term(), asked, said.as_slice());
        let made = (self.engine).term_for(model, wanted, rest, (&inputs, &mut name))?;
        Ok(made.map(|(term, facts)| {
            for fact in facts {
                self.give(Source::Built, Ok(fact));
            }
            Ok(Lowered::of(term, gives.sort()))
        }))
    }

    /// That `gives` is a value read off what `asked` states of it at any inputs, which
    /// some value is whatever those are, with each statement of `asked`. It is so only
    /// where the truth given back holds, so other questions of `gives` stay open.
    pub(crate) fn read_off(
        &mut self,
        (gives, asked): (&Value<'m, 's>, &Truth<'m, 's>),
        least: Option<&Value<'m, 's>>,
    ) -> Result<Option<Vec<Truth<'m, 's>>>, NoTerm<'m>> {
        let (gives, asked) = (gives.clone()?, asked.clone()?);
        let least = least.and_then(|least| least.as_ref().ok());
        let (entities, next) = (&self.entities, &mut self.next);
        let mut name = || {
            *next += 1;
            SolverKey::Own(*next - 1)
        };
        let of = gives.term();
        let takes = entities.iter().map(|(_, term)| *term);
        let takes: Vec<Term<'s>> = takes.filter(|term| *term != of).collect();
        let least = least.map(Lowered::term);
        let picks = (self.engine).read_off((of, asked), least, (&takes, &mut name))?;
        let is_picked = name();
        let Some(read) = picks else {
            return Ok(None);
        };
        let is_picked = self.engine.var(BoolS, is_picked);
        for pick in read.picks {
            let pick = self.engine.implies(is_picked, pick);
            self.give(Source::Built, Ok(pick));
        }
        let each = read.left.into_iter();
        Ok(Some(
            each.map(|one| Ok(self.engine.implies(is_picked, one)))
                .collect(),
        ))
    }

    /// Each value that reads the inputs alone that `asked` sets beside `gives`.
    pub(crate) fn answers_stated(
        &mut self,
        gives: &Value<'m, 's>,
        asked: &Truth<'m, 's>,
    ) -> Result<Vec<Value<'m, 's>>, NoTerm<'m>> {
        /// The most that are read.
        const MOST: usize = 4;
        let (gives, asked) = (gives.clone()?, asked.clone()?);
        let entities = &self.entities;
        let inputs = |key: &SolverKey| is_input(entities, key, gives.term());
        let terms = (self.engine).terms_beside((gives.term(), asked), &inputs)?;
        let each = terms.into_iter().take(MOST);
        Ok(each
            .map(|term| Ok(Lowered::of(term, gives.sort())))
            .collect())
    }

    /// Whether the goal's scope was given `given`.
    pub(crate) fn gives(&self, given: &Given<'m>) -> bool {
        (self.goal.givens.iter())
            .any(|(from, _)| matches!(from, Source::Given(one) if one == given))
    }

    /// Why a question the solver did not answer is undecided or faulted: a
    /// function whose computed values did not settle is named, and any halted
    /// search trace is attached.
    fn unanswered(&self, why: Unanswered) -> NoTerm<'m> {
        let no = NoTerm::from(why);
        let NoTerm::Undecided(Blocker::Solver(unknown, _)) = &no else {
            return no;
        };
        let trace = self.solver_trace();
        match self.natives.iter().find(|(f, _)| unknown.was_unsettled(*f)) {
            Some((_, native)) => Blocker::Unsettled(computes(native), *unknown, trace).into(),
            None => Blocker::Solver(*unknown, trace).into(),
        }
    }

    fn solver_trace(&self) -> Option<Box<SolverTrace>> {
        let trace = self.engine.last_halted()?.clone();
        let mut by_source: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for (src, _) in &self.goal.givens {
            *by_source.entry(src.profile_label()).or_insert(0) += 1;
        }
        let mut top_givens: Vec<(String, usize)> = by_source.into_iter().collect();
        top_givens.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        top_givens.truncate(5);
        Some(Box::new(SolverTrace {
            pass: self.pass.label(),
            stage: self.stage,
            trace,
            top_givens,
        }))
    }

    /// What `confirm` shows of `model`, as [`Self::read_model`] reads it, where each
    /// value of it is of its type. That is read first, so `confirm` knows the calls that
    /// the types make. Where one is not, `confirm` still reads the calls the model gives
    /// no value, which the search goes on from.
    fn confirm_model<T, Over: Standing<'m> + Clone>(
        &self,
        s: &Interpreting<'m, Self, Over>,
        model: &Model<'s>,
        confirm: &mut impl FnMut(
            &mut ReadBack<'_, 'm, Self, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<T, NoTerm<'m>>,
    ) -> (Result<T, NoTerm<'m>>, Vec<Unstated<'m>>) {
        self.read_model(s, model, &mut |read, found| {
            let is_of_types = read.is_of_types();
            let confirmed = confirm(read, found);
            if !is_of_types? {
                return Err(NoTerm::NOT_OF_TYPE);
            }
            confirmed
        })
    }

    /// What `confirm` shows of `model` by the interpreter's read of it over `s`, or
    /// the first fault reading the model met, with each call read by its
    /// contract that the read evaluated where the model gives it no value.
    fn read_model<T, Over: Standing<'m> + Clone>(
        &self,
        s: &Interpreting<'m, Self, Over>,
        model: &Model<'s>,
        confirm: &mut impl FnMut(
            &mut ReadBack<'_, 'm, Self, Over>,
            &ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<T, NoTerm<'m>>,
    ) -> (Result<T, NoTerm<'m>>, Vec<Unstated<'m>>) {
        let read = ModelRead::of(self, model);
        let mut found = SolverModel::of(&read);
        let mut readback = s.readback(&mut found);
        let mut shown = confirm(&mut readback, &read);
        if shown.is_ok() && !self.share.is_met() {
            shown = Err(NoTerm::LESS_STATED);
        }
        let shown = shown.map_err(|why| why.at(|| readback.named()));
        let unstated = readback.unstated();
        let result = found.fault().map_or(shown, Err);
        if self.profile_started.is_some()
            && let Err(why) = &result
        {
            let summary = match why {
                NoTerm::Undecided(blocker) => fair_base::Plainly(&blocker.reason()).to_string(),
                NoTerm::Faulted(fault) => format!("fault: {fault:?}"),
                NoTerm::Failed(_) => "failed".to_owned(),
            };
            let mut note = format!("readback err ({}): {summary}", self.pass.label());
            let mut shown_entities = Vec::new();
            for (entity, term) in self.entities.iter().take(12) {
                if let Ok(val) = self.engine.value(model, *term) {
                    shown_entities.push(format!(
                        "{}={val:?}",
                        entity.profile_label(self.within.model())
                    ));
                }
            }
            if !shown_entities.is_empty() {
                note.push_str(" | model: ");
                note.push_str(&shown_entities.join(", "));
            }
            crate::profile::record_readback_issue(note);
        }
        (result, unstated)
    }

    /// The entity the interpreter asked a fresh value of that `key` names.
    fn entity(&self, key: &SolverKey) -> Option<&Entity<'m>> {
        named_by(&self.entities, key)
    }

    /// Whether the variable of `key` stands for an input of the step.
    fn is_input(&self, key: &SolverKey) -> bool {
        self.entity(key).is_some_and(Entity::is_input)
    }

    /// The cone of `asked` among `given`: `asked`, and each given that
    /// reads a value the step makes which a term of the cone reads. A given
    /// outside it reads no value the step makes that the cone reads, so it
    /// constrains the inputs alone, or values the cone does not read, and
    /// holds wherever the inputs it reads have the values a model gave them.
    fn cone(&self, asked: Sx<'s, BoolS>, given: &[Sx<'s, BoolS>]) -> Vec<Sx<'s, BoolS>> {
        let reads: Vec<Vec<&SolverKey>> = (given.iter())
            .map(|one| self.engine.reads(&[Term::from(*one)]))
            .collect();
        // What the domain made of its own may rest on what the step makes.
        let made = |key: &&SolverKey| !self.is_input(key);
        let seed = self.engine.reads(&[Term::from(asked)]);
        let mut made_read: HashSet<&SolverKey> = seed.into_iter().filter(made).collect();
        let mut cone = vec![asked];
        let mut joined = vec![false; reads.len()];
        let mut changed = true;
        while changed {
            changed = false;
            for (at, keys) in reads.iter().enumerate() {
                if joined[at] || !keys.iter().any(|key| made_read.contains(key)) {
                    continue;
                }
                joined[at] = true;
                changed = true;
                cone.push(given[at]);
                made_read.extend(keys.iter().copied().filter(made));
            }
        }
        cone
    }

    /// What `model` gives the inputs that `asked` depends on through
    /// `given`, as facts: each input the cone of `asked` reads and each
    /// application of a function to inputs alone. None where the step makes
    /// no call, whose rules could leave a value open.
    fn inputs_of<Over: Standing<'m>>(
        &mut self,
        s: &Interpreting<'m, Self, Over>,
        model: &Model<'s>,
        asked: Sx<'s, BoolS>,
        given: &[Sx<'s, BoolS>],
    ) -> Option<Result<Inputs<'s>, NoTerm<'m>>> {
        if !s.makes_calls() {
            return None;
        }
        let cone = self.cone(asked, given);
        let terms: Vec<Term<'s>> = cone.iter().map(|truth| Term::from(*truth)).collect();
        // What the domain made of its own is a constant.
        let is_before = |key: &SolverKey| self.entity(key).is_none_or(Entity::is_input);
        let read = self.engine.inputs(&terms, &is_before);
        let given = match self.engine.diagram(model, &read) {
            Ok(diagram) => diagram,
            Err(why) => return Some(Err(why.into())),
        };
        Some(Ok(Inputs {
            given,
            stated: cone.len() > 1,
            cone: terms,
        }))
    }

    /// What must hold of the inputs for the values `model` gives what the
    /// step makes to meet `asked` and each given in its cone.
    fn kept_by(
        &mut self,
        model: &Model<'s>,
        asked: Sx<'s, BoolS>,
        given: &[Sx<'s, BoolS>],
    ) -> Result<Sx<'s, BoolS>, NoTerm<'m>> {
        let truths = self.cone(asked, given);
        let entities = &self.entities;
        let made = |key: &SolverKey| named_by(entities, key).is_some_and(|one| !one.is_input());
        let truths = self.engine.at_values(model, &truths, &made)?;
        Ok(self.engine.and(&truths))
    }

    /// What a confirmation comes to. Where evaluation shows the model of
    /// the goal itself is none and a call was read only by its contract
    /// because its body did not lower, that is why.
    fn confirmed_by(&self, confirmed: Result<Witness<'m>, NoTerm<'m>>) -> Concluding<'m> {
        match confirmed {
            Ok(witness) => Ok(Concluded::Breaks(witness)),
            Err(why) => Err(why.unconfirmed_by(self.goal.doubts.loose)),
        }
    }
}

/// The entity of `entities` that `key` names.
fn named_by<'e, 'm>(
    entities: &'e [(Entity<'m>, Term<'_>)],
    key: &SolverKey,
) -> Option<&'e Entity<'m>> {
    match key {
        SolverKey::Entity(nth) => {
            let at = usize::try_from(*nth).ok()?;
            entities.get(at).map(|(entity, _)| entity)
        }
        SolverKey::Own(_) => None,
    }
}

/// Checks an active incremental [`Question`], syncing `domain.work_budget` and
/// recording profiling telemetry when active.
fn check_question<'m, 's>(
    domain: &mut Solving<'m, '_, 's>,
    question: &mut Question<'s>,
    step_cap: Option<u64>,
    givens_len: usize,
) -> Result<Answer<Model<'s>>, NoTerm<'m>> {
    let mut natives = ModelNatives {
        natives: &domain.natives,
        layouts: &domain.layouts,
        within: domain.within,
        fault: None,
    };
    domain.stage = GOAL;
    let answer = question.check(domain.engine, &mut natives, step_cap);
    domain.work_budget = question.remaining_budget();
    domain.share.fell_short |= question.fell_short();
    if domain.profile_started.is_some() {
        let searches = domain.engine.take_search_stats();
        crate::profile::record_attempt(crate::profile::AttemptProfile {
            pass: domain.pass.label(),
            stage: GOAL,
            givens: givens_len,
            searches,
        });
    }
    match natives.fault {
        Some(fault) => Err(fault),
        None => Ok(answer),
    }
}

/// Runs an auxiliary one-shot budgeted query (for open-write pins, deferred
/// state-rule checks, or open-input checks) deducting its work from
/// `domain.work_budget`.
fn prove_budgeted<'m, 's>(
    domain: &mut Solving<'m, '_, 's>,
    asks: &Asks<'s>,
    given: &[Sx<'s, BoolS>],
    goal: Sx<'s, BoolS>,
    stage: &'static str,
) -> Result<Answer<Model<'s>>, NoTerm<'m>> {
    let givens_len = given.len();
    let given = given
        .iter()
        .map(|one| domain.engine.closed(*one))
        .collect::<Result<Vec<_>, _>>()?;
    let goal = domain.engine.closed(goal)?;
    let mut natives = ModelNatives {
        natives: &domain.natives,
        layouts: &domain.layouts,
        within: domain.within,
        fault: None,
    };
    domain.stage = stage;
    let (answer, remaining) =
        domain
            .engine
            .prove_budget(asks, &given, goal, &mut natives, domain.work_budget);
    domain.work_budget = remaining;
    if domain.profile_started.is_some() {
        let searches = domain.engine.take_search_stats();
        crate::profile::record_attempt(crate::profile::AttemptProfile {
            pass: domain.pass.label(),
            stage,
            givens: givens_len,
            searches,
        });
    }
    match natives.fault {
        Some(fault) => Err(fault),
        None => Ok(answer),
    }
}
