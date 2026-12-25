//! What the solver's domain was given in each scope, why a model the
//! solver finds may break nothing, and the one way from the solver's
//! answer to what a goal decides: each question gives the interpreter's laws first,
//! and each model is read back over the interpreter's session.

use std::collections::{BTreeSet, HashSet};

use fair_base::{Cited, CitedText};
use fair_interp::interp::handles::{DeferredAction, Entity, Given, ReadOpen};
use fair_interp::interp::readback::{ReadBack, Unstated};
use fair_interp::interp::session::{Across, Interpreting, Standing};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_solve::{Answer, Asks, BoolS, Closed, Diagram, Model, Question, Sx, Term, Unanswered};

use super::natives::ModelNatives;
use super::{
    Asking, Concluding, KeepsCalls, ModelRead, Native, NoTerm, SolverKey, SolverModel, Solving,
    Truth,
};
use crate::verdict::{Blocker, Concluded, Evidence, Loosely, SolverTrace, Witness};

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
        todo!()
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
    /// Where the goal asks what a call needs, that the call can hold.
    can: Option<Sx<'s, BoolS>>,
}

impl RefuteState<'_, '_> {
    fn reset_question(&mut self) {
        todo!()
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
}

impl<'m> Source<'m> {
    /// The function of std or the design whose law it is.
    pub(crate) fn law_of(&self) -> Option<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// The rule taken by assumption it is.
    pub(crate) fn assumed_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// Whether it is so of one step or one case alone.
    fn is_of_a_step(&self) -> bool {
        todo!()
    }

    /// What the design states by it, as a message names it.
    fn states(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// The rule it is: one the step taken states, a rule of a call, or the
    /// rule taken by assumption.
    pub(crate) fn stated_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The rule of a call it is, or the rule taken by assumption.
    pub(crate) fn called_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The rule whose law it is: one the design states of an op with no body.
    pub(crate) fn stated_law(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The function, definition or op whose contract at a call it is.
    pub(crate) fn contract_of(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// Whether the engine may hold it back: what the domain built, or the
    /// interpreter's given that no verdict cites and every question keeps.
    pub(crate) fn holds_back(&self) -> bool {
        todo!()
    }

    /// Whether this source is kept under the call-rule and body-unfolding flags.
    pub(crate) fn is_kept(&self, call_rules: bool, defines: bool) -> bool {
        todo!()
    }

    /// Whether this source is a nested field or collection-member type refinement.
    pub(crate) fn is_nested_ask(&self) -> bool {
        todo!()
    }

    /// Short label for profiling and tracing.
    pub(crate) fn profile_label(&self) -> String {
        todo!()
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
        todo!()
    }
}

pub(crate) type SplitPremises<'s> = (Vec<Sx<'s, BoolS>>, Vec<Sx<'s, BoolS>>);

impl<'m, 's> Scope<'m, 's> {
    /// Gives the solver `holds` for `from`, or where it failed, the doubt
    /// that a model may break it.
    pub(crate) fn give(&mut self, from: Source<'m>, holds: Truth<'m, 's>) {
        todo!()
    }

    /// That a call was read by its contract alone.
    pub(crate) fn loosen(&mut self) {
        todo!()
    }

    /// That an infinite-sort quantifier in this scope was lowered via `SortUniverse`.
    pub(crate) fn mark_sort_universe(&mut self) {
        todo!()
    }

    /// A read of a place a call may write, with the truth that pins it where
    /// the goal's own scope made it.
    pub(crate) fn open(&mut self, why: ReadOpen<'m>, pin: Option<Sx<'s, BoolS>>) {
        todo!()
    }

    /// What a call's body whose givens are held back was given, with its
    /// pins and its doubts taken into `around`.
    pub(crate) fn release(self, around: &mut Scope<'m, 's>) -> Vec<(Source<'m>, Sx<'s, BoolS>)> {
        todo!()
    }

    /// Whether this scope has no dropped givens and no quantified givens.
    pub(crate) fn is_pure_structural(&self, engine: &fair_solve::Engine<'s, SolverKey>) -> bool {
        todo!()
    }

    /// What the body of a binder or a law was given, as its premise, with
    /// its doubts taken into `around`, where no read open in it is pinned.
    ///
    /// # Errors
    /// A given of it failed: without it the binder says more than the design.
    pub(crate) fn premise(
        self,
        around: &mut Scope<'m, 's>,
    ) -> Result<Vec<Sx<'s, BoolS>>, NoTerm<'m>> {
        todo!()
    }

    /// What the body of a binder was given, split into core premises and
    /// deferrable nested refinement asks, with its doubts taken into `around`.
    pub(crate) fn premises(
        self,
        around: &mut Scope<'m, 's>,
    ) -> Result<SplitPremises<'s>, NoTerm<'m>> {
        todo!()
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
}

/// Where a refutation stands after the breaks it went past.
enum Search<'m> {
    /// No break passed.
    Fresh,
    /// A break passed rested on a write no rule of the step gives, the first
    /// of them this one.
    Unstated(ReadOpen<'m>),
    /// Each break passed was of a stated question, by a value no fact states,
    /// or of a call that can hold by another choice of the calls it names.
    Free,
}

impl<'m> Search<'m> {
    /// The search after it also passes `next`.
    fn past(self, next: Search<'m>) -> Search<'m> {
        todo!()
    }

    /// The verdict where the solver proved the goal but for the inputs the
    /// search went past, with what the proof used.
    fn proved(self, used: &[Source<'m>]) -> Concluding<'m> {
        todo!()
    }

    /// The verdict where the search ends before the solver has answered of
    /// every input.
    fn given_up(self) -> NoTerm<'m> {
        todo!()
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
    todo!()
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
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        todo!()
    }

    /// The same, of what the call that `s` was last asked about needs. Where
    /// the calls its rules name leave more than one state, `asked` can fail in
    /// one of them: the call can still hold where some state that they leave
    /// meets its rules.
    pub(crate) fn decide_call<H: Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Across<'m, H>>,
        asked: Truth<'m, 's>,
        confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Across<'m, H>>,
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        todo!()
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
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        todo!()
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
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<(), NoTerm<'m>>,
    ) -> Result<Satisfied<'m>, NoTerm<'m>> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Records lowering stats once per pass when profiling is active.
    fn record_lowering_if_needed(&mut self) {
        todo!()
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
        todo!()
    }

    fn ensure_question<'q>(
        &mut self,
        question: &'q mut Option<Question<'s>>,
        delta: &[Closed<'s>],
        closed_asked: Closed<'s>,
        givens_len: usize,
    ) -> Result<&'q mut Question<'s>, NoTerm<'m>> {
        todo!()
    }

    /// Returns `(held_reserve, step_cap)` for checking a question.
    /// When `Pass::Held` skips an inside-binder call, half of `initial_budget`
    /// stays reserved for `Pass::Whole` so both passes share one goal budget.
    fn step_budget_cap(&self) -> (u64, Option<u64>) {
        todo!()
    }

    fn flush_lowering_profile(&mut self, givens_len: usize) {
        todo!()
    }

    fn verify_refuted_doubts(
        &mut self,
        q: &mut Question<'s>,
        active_all_givens: &[Sx<'s, BoolS>],
        asked: Sx<'s, BoolS>,
        model: Model<'s>,
    ) -> Result<Model<'s>, NoTerm<'m>> {
        todo!()
    }

    /// A model of every given and of `facts` that meets `kept`, where there is
    /// one. It may be one the search went past.
    fn met_at(
        &mut self,
        facts: &[Sx<'s, BoolS>],
        kept: Sx<'s, BoolS>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<Option<Model<'s>>, NoTerm<'m>> {
        todo!()
    }

    /// Where the call that `asked` is asked of can hold, as `can` says, after
    /// what `model` gives all that is there before it: that, gone past.
    fn held_by_choice<Over: Standing<'m> + Clone>(
        &mut self,
        s: &Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        model: &Model<'s>,
        (asked, can): (Sx<'s, BoolS>, Sx<'s, BoolS>),
        state: &mut RefuteState<'m, 's>,
    ) -> Result<Option<OpenInputsOutcome<'m, 's>>, NoTerm<'m>> {
        todo!()
    }

    fn check_open_inputs<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        refuting: Refuting,
        model: &Model<'s>,
        asked: Sx<'s, BoolS>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<OpenInputsOutcome<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    fn next_refute_model<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        asked: Sx<'s, BoolS>,
        closed_asked: Closed<'s>,
        state: &mut RefuteState<'m, 's>,
    ) -> Result<RefuteStep<'m, 's>, NoTerm<'m>> {
        todo!()
    }

    /// What the design states, of all a proof of `asked` `used`, that no value
    /// meets: it shows the opposite of `asked` too. None where the solver does
    /// not find so in a small part of the work.
    fn unmet(
        &mut self,
        used: &[(Source<'m>, Sx<'s, BoolS>)],
        asked: Sx<'s, BoolS>,
    ) -> Result<Option<Vec<CitedText<Cited>>>, NoTerm<'m>> {
        todo!()
    }

    /// What the solver says of `asked` over the givens, searching past each
    /// model of inputs a value no rule of the step gives could keep the
    /// goal at. A model stands only where `confirm` shows it by evaluation.
    fn refute<Over: Standing<'m> + Clone>(
        &mut self,
        s: &mut Interpreting<'m, Solving<'m, 'e, 's>, Over>,
        refuting: Refuting,
        (asked, can): (Truth<'m, 's>, Option<Truth<'m, 's>>),
        mut confirm: impl FnMut(
            &mut ReadBack<'_, 'm, Solving<'m, 'e, 's>, Over>,
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<Witness<'m>, NoTerm<'m>>,
    ) -> Concluding<'m> {
        todo!()
    }
}

impl<'m, 'e, 's> Solving<'m, 'e, 's> {
    /// Whether the goal's scope was given `given`.
    pub(crate) fn gives(&self, given: &Given<'m>) -> bool {
        todo!()
    }

    /// Why a question the solver did not answer is undecided or faulted: a
    /// function whose computed values did not settle is named, and any halted
    /// search trace is attached.
    fn unanswered(&self, why: Unanswered) -> NoTerm<'m> {
        todo!()
    }

    fn solver_trace(&self) -> Option<Box<SolverTrace>> {
        todo!()
    }

    /// What `confirm` shows of `model` by the interpreter's read of it over `s`, or
    /// the first fault reading the model met, with each call read by its
    /// contract that the read evaluated where the model gives it no value.
    fn read_model<T, Over: Standing<'m>>(
        &self,
        s: &Interpreting<'m, Self, Over>,
        model: &Model<'s>,
        confirm: &mut impl FnMut(
            &mut ReadBack<'_, 'm, Self, Over>,
            ModelRead<'_, 'm, 'e, 's>,
        ) -> Result<T, NoTerm<'m>>,
    ) -> (Result<T, NoTerm<'m>>, Vec<Unstated<'m>>) {
        todo!()
    }

    /// The entity the interpreter asked a fresh value of that `key` names.
    fn entity(&self, key: &SolverKey) -> Option<&Entity<'m>> {
        todo!()
    }

    /// Whether the variable of `key` stands for an input of the step.
    fn is_input(&self, key: &SolverKey) -> bool {
        todo!()
    }

    /// The cone of `asked` among `given`: `asked`, and each given that
    /// reads a value the step makes which a term of the cone reads. A given
    /// outside it reads no value the step makes that the cone reads, so it
    /// constrains the inputs alone, or values the cone does not read, and
    /// holds wherever the inputs it reads have the values a model gave them.
    fn cone(&self, asked: Sx<'s, BoolS>, given: &[Sx<'s, BoolS>]) -> Vec<Sx<'s, BoolS>> {
        todo!()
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
        todo!()
    }

    /// What must hold of all else for the values `model` gives each entity that
    /// is `made` to meet `asked` and each given in its cone.
    fn kept_by(
        &mut self,
        model: &Model<'s>,
        (asked, given): (Sx<'s, BoolS>, &[Sx<'s, BoolS>]),
        made: impl Fn(&Entity<'m>) -> bool,
    ) -> Result<Sx<'s, BoolS>, NoTerm<'m>> {
        todo!()
    }

    /// What a confirmation comes to. Where evaluation shows the model of
    /// the goal itself is none and a call was read only by its contract
    /// because its body did not lower, that is why.
    fn confirmed_by(&self, confirmed: Result<Witness<'m>, NoTerm<'m>>) -> Concluding<'m> {
        todo!()
    }
}

/// The entity of `entities` that `key` names.
fn named_by<'e, 'm>(
    entities: &'e [(Entity<'m>, Term<'_>)],
    key: &SolverKey,
) -> Option<&'e Entity<'m>> {
    todo!()
}

/// Checks an active incremental [`Question`], syncing `domain.work_budget` and
/// recording profiling telemetry when active.
fn check_question<'m, 's>(
    domain: &mut Solving<'m, '_, 's>,
    question: &mut Question<'s>,
    step_cap: Option<u64>,
    givens_len: usize,
) -> Result<Answer<Model<'s>>, NoTerm<'m>> {
    todo!()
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
    todo!()
}
