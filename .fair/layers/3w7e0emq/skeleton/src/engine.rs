//! The engine, and the boolean tree of one question: its clauses for
//! batsat to search, and its leaves for the theories to decide.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::marker::PhantomData;

use batsat::{Lit, SolverInterface};

use crate::answer::{Answer, Limit, Unanswered, Unknown};
use crate::arith::Arith;
use crate::axiom::Axiom;
use crate::computed::{Computed, Computing};
use crate::data::DataTheory;
use crate::decimal::Decimals;
use crate::difference::Differences;
use crate::equal::{Equality, Equation, NodeId};
use crate::laws::{Instances, Quantified};
use crate::linear::Linear;
use crate::maps::Maps;
use crate::model::{Owing, Valuation};
use crate::profile::{SearchStats, SearchTrace};
use crate::relevant::Relevant;
use crate::search::{Clauses, Deciding, MOST_ROUNDS, Run, Sat, Search, SearchState, sat};
use crate::sequences::Sequences;
use crate::sets::{Every, Sets};
use crate::store::head::{SeqOp, Symbol};
use crate::store::node::{EqualityLeaf, Node};
use crate::store::sort::TermId;
use crate::store::sort::held::Sort;
use crate::store::term::Store;
use crate::theory::{Budget, HoldsTheory, Theory, TheoryLeaf, TheorySet, Var};
use crate::waits::{Wait, Waits};

/// The part of a question's work its first search, owing facts only of
/// what its evaluation reads, may spend: one in this many.
const FIRST_PART: u64 = 4;

/// The part of a round's work spent owing facts only of what the evaluation
/// reads: one in this many.
const READ_PART: u64 = 2;

/// Work charged per newly lowered literal, equality node, or theory axiom so
/// runaway lowering or axiom fixpoint cascades halt deterministically within
/// the goal budget.
const LOWER_WORK: u64 = 4;

/// Where a term stands under a head.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Slot {
    /// The argument at the position.
    Arg(usize),
    /// What the head gives.
    Result,
}

impl Slot {
    /// Whether it is an argument rather than the result.
    pub(crate) fn is_argument(self) -> bool {
        todo!()
    }
}

/// A place equality and another theory both hold a view of: under a head,
/// at a slot, among the terms of a sort.
pub(crate) type Place = (Symbol, Slot, Sort);

/// The theories of a question, asked in this order: at each step of the
/// search, of a full assignment, for a split, against a model, and for a
/// term's value. A theory is registered here and nowhere else.
pub(crate) type Theories = (
    Equality,
    (
        Arith,
        (
            Differences,
            (
                Sets,
                (DataTheory, (Sequences, (Decimals, (Maps, Instances)))),
            ),
        ),
    ),
);

/// Where each theory stands in [`Theories`].
macro_rules! has {
    ($($theory:ty: $($at:tt).+;)+) => {$(
        impl HoldsTheory<$theory> for Theories {
            fn theory(&self) -> &$theory {
                &self.$($at).+
            }

            fn theory_mut(&mut self) -> &mut $theory {
                &mut self.$($at).+
            }
        }
    )+};
}

has! {
    Equality: 0;
    Arith: 1.0;
    Differences: 1.1.0;
    Sets: 1.1.1.0;
    DataTheory: 1.1.1.1.0;
    Sequences: 1.1.1.1.1.0;
    Decimals: 1.1.1.1.1.1.0;
    Maps: 1.1.1.1.1.1.1.0;
    Instances: 1.1.1.1.1.1.1.1;
}

/// The tree of one question, as far as its terms were lowered: the literal
/// of each bool term, the term each leaf states, and the theories with
/// their leaves.
pub(crate) struct QuestionTree {
    /// The variables in the tree, and the values the engine chose: the
    /// terms a model gives a value of their own.
    pub(crate) atoms: BTreeSet<TermId>,
    pub(crate) lits: HashMap<TermId, Lit>,
    /// The term each leaf of a theory states, which a proof is checked by.
    pub(crate) leaves: HashMap<Var, TermId>,
    /// The terms equality and their own sort's theory each hold a view of,
    /// with their places. Two of one place are tied only once a model
    /// shows the two views apart.
    pub(crate) shared: Vec<(Place, TermId)>,
    /// The equalities the search tries true first.
    tried: HashSet<TermId>,
    /// The parts that enter only once the search holds their guard.
    pub(crate) waits: Waits,
    /// What the assignment leaves open of the clauses.
    pub(crate) relevant: Relevant,
    /// The applications whose held definition entered, in the store's order.
    pub(crate) entered: BTreeSet<TermId>,
    pub(crate) theories: Theories,
    /// Optional search telemetry collected when `store.profiling` is enabled.
    pub(crate) stats: Option<SearchStats>,
}

impl QuestionTree {
    /// The tree of no term, over the store's two truths.
    pub(crate) fn new<K: Clone + Eq + Hash>(store: &mut Store<K>) -> QuestionTree {
        todo!()
    }

    pub(crate) fn equality(&self) -> &Equality {
        todo!()
    }
}

/// How a lowering enters the conclusion of an implication: an `or` with
/// negated parts, its guards, and other parts. A choice's cases wait for
/// their condition under either.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Entry {
    /// Every part enters now: the facts the theories state against a model,
    /// whose guard the model already holds, and an axiom that splits one
    /// term's values into cases, one of which always enters.
    Whole,
    /// The other parts enter only once the search holds every guard's
    /// term: the question's own terms, each part that enters later, and the
    /// other axioms the theories state of the terms that enter with them.
    Live,
}

/// An implication's `or` split: the terms its negated parts negate, its
/// guards, and its other parts, its conclusion.
pub(crate) struct Implication {
    guards: Vec<TermId>,
    concludes: Vec<TermId>,
}

/// The lowering of terms into a tree, with its clauses given to the search
/// of the question, which is not running.
pub(crate) struct Lower<'a, K> {
    pub(crate) store: &'a mut Store<K>,
    pub(crate) tree: &'a mut QuestionTree,
    pub(crate) out: &'a mut Sat,
    budget: Budget,
    entry: Entry,
}

impl<'a, K: Clone + Eq + Hash> Lower<'a, K> {
    /// The lowering into `tree`, with its clauses given to `out`, which
    /// enters an implication's conclusion as `entry` says.
    pub(crate) fn new(
        store: &'a mut Store<K>,
        tree: &'a mut QuestionTree,
        out: &'a mut Sat,
        budget: Budget,
        entry: Entry,
    ) -> Lower<'a, K> {
        todo!()
    }

    fn charge(&self, work: u64) -> Result<(), Unanswered> {
        todo!()
    }

    /// Charges a unit of work for each term built since the store had built
    /// `had`.
    fn charge_built(&self, had: u64) -> Result<(), Unanswered> {
        todo!()
    }
}

impl<K: Clone + Eq + Hash> Lower<'_, K> {
    /// Notes a term a model gives a value of its own: a variable, a value
    /// the engine chose, or a choice.
    fn valued(&mut self, t: TermId) {
        todo!()
    }

    /// The literal that holds exactly where the bool term does.
    pub(crate) fn lit(&mut self, t: TermId) -> Result<Lit, Unanswered> {
        todo!()
    }

    /// Whether an arithmetic bound is an upper bound on a collection size or
    /// sequence length, which the search tries true first so small models are
    /// met before large ones.
    fn upper_on_measure(&self, sides: &crate::linear::Sides) -> bool {
        todo!()
    }

    /// A literal of its own for a term no leaf states: a bool variable, and
    /// the forms no term of the bool sort has.
    fn fresh(&mut self, t: TermId) -> Lit {
        todo!()
    }

    /// A literal for the leaf the term `t` states, watched by the theory
    /// its type names.
    fn leaf<L: TheoryLeaf>(&mut self, t: TermId, leaf: L) -> Result<Lit, Unanswered>
    where
        Theories: HoldsTheory<L::Of>,
    {
        todo!()
    }

    /// A literal for the leaf the term `t` states, which the search tries
    /// true first where `first` holds and false first otherwise.
    fn leaf_trying<L: TheoryLeaf>(
        &mut self,
        t: TermId,
        leaf: L,
        first: bool,
    ) -> Result<Lit, Unanswered>
    where
        Theories: HoldsTheory<L::Of>,
    {
        todo!()
    }

    fn equality(&mut self) -> &mut Equality {
        todo!()
    }

    /// The literal that holds exactly where every one of `lits` does.
    fn all(&mut self, lits: &[Lit]) -> Lit {
        todo!()
    }

    /// Gives the search a clause that holds of the question's terms, which an
    /// assignment is to settle.
    fn state_clause(&mut self, clause: &[Lit]) {
        todo!()
    }

    /// Gives equality the applications a leaf of another theory reads, so
    /// equal arguments give them equal values there too.
    fn reach(&mut self, t: TermId) -> Result<(), Unanswered> {
        todo!()
    }

    /// Reaches each term the sums read.
    fn reach_sums(&mut self, sums: &[Linear]) -> Result<(), Unanswered> {
        todo!()
    }

    /// The node of equality that stands for the term.
    pub(crate) fn node(&mut self, t: TermId) -> Result<NodeId, Unanswered> {
        todo!()
    }

    /// The parts of an `or` split as an implication's, where the lowering
    /// enters `Live` and some parts are negations and some are not; else
    /// none, and the `or` enters whole.
    fn implication(&self, parts: &[TermId]) -> Option<Implication> {
        todo!()
    }

    /// The literal of an implication's `or`: its guards' negated literals,
    /// and one that stands for the `or` of its conclusion, which waits as
    /// one part until the search holds every guard's term.
    fn implied(&mut self, implication: Implication) -> Result<Lit, Unanswered> {
        todo!()
    }

    /// Where `t` is a choice, that it is the case its condition picks: the
    /// case where the condition holds waits for the condition, and the other
    /// for its negation, so neither case's terms enter before the search
    /// holds the condition one way.
    fn choice(&mut self, t: TermId) -> Result<(), Unanswered> {
        todo!()
    }

    /// Enters each woken part: its term is lowered, and the literal that
    /// stood for it is that term's from now on.
    pub(crate) fn enter(&mut self, woken: Vec<Wait>) -> Result<(), Unanswered> {
        todo!()
    }

    /// Notes a term that equality and its own sort's theory both hold a
    /// view of, by its place.
    fn share(&mut self, head: Symbol, slot: Slot, t: TermId) {
        todo!()
    }

    /// Makes the fact hold.
    ///
    /// # Errors
    /// The fact did not build, a number left the range, or the budget ran out.
    pub(crate) fn state(&mut self, fact: Axiom) -> Result<(), Unanswered> {
        todo!()
    }

    /// Makes the bool term hold.
    pub(crate) fn hold(&mut self, t: TermId) -> Result<(), Unanswered> {
        todo!()
    }

    /// A literal for the leaf of equality the term `t` states, which the
    /// theories are told of.
    fn equation(&mut self, t: TermId, leaf: EqualityLeaf<'_>) -> Result<Lit, Unanswered> {
        todo!()
    }

    /// Lowers every assumed term plus pending theory axioms, returning their
    /// literals and a fresh guard literal for theory give-up clauses.
    pub(crate) fn lower_assumed(
        &mut self,
        holds: &[TermId],
    ) -> Result<(Vec<Lit>, Lit), Unanswered> {
        todo!()
    }

    /// States what the theories hold of the terms new to the tree: a fact
    /// that splits whole, and every other as the lowering enters.
    pub(crate) fn axioms(&mut self) -> Result<(), Unanswered> {
        todo!()
    }
}

/// The one right to ask the engine of the scope `'s`.
/// [`Engine::with`] makes it with the engine, and nothing else can, so
/// whoever holds the engine but not this asks nothing of it:
///
/// ```compile_fail
/// use fair_solve::Engine;
/// Engine::<u8>::with(|one, _| {
///     Engine::<u8>::with(|other, asks| {
///         let never = one.truth(false);
///         let never = one.closed(never).unwrap();
///         one.prove(&asks, &[], never, &mut ());
///     });
/// });
/// ```
#[derive(Debug)]
pub struct Asks<'s> {
    scope: PhantomData<Only<'s>>,
}

/// A solver over sorted terms whose variables have keys of type `K`. It
/// builds the terms of every theory and answers whether a goal follows
/// from what it is given.
///
/// `'s` is the engine's scope. [`Engine::with`] enters an engine at a scope
/// no other engine has, and each term, sort, function and model the engine
/// gives is of that scope. The engine takes only those, so a handle of
/// another engine does not compile:
///
/// ```compile_fail
/// use fair_solve::Engine;
/// Engine::<u8>::with(|one, _| {
///     let yes = one.truth(true);
///     Engine::<u8>::with(|other, _| {
///         other.not(yes);
///     });
/// });
/// ```
///
/// What leaves the closure is plain data: an [`Answer`](crate::Answer)
/// without its model, a [`Value`](crate::Value), a number.
pub struct Engine<'s, K> {
    pub(crate) store: &'s mut Store<K>,
    scope: PhantomData<Only<'s>>,
}

/// A scope no other scope stands for, longer or shorter.
type Only<'s> = fn(&'s ()) -> &'s ();

impl<K: Clone + Eq + Hash> Engine<'_, K> {
    /// Runs `run` with an engine that has no terms and the
    /// right to ask it, and gives back what it returns.
    pub fn with<R>(run: impl for<'e> FnOnce(&mut Engine<'e, K>, Asks<'e>) -> R) -> R {
        todo!()
    }
}

impl<K: Clone + Eq + Hash> Engine<'_, K> {
    /// Whether the goal holds wherever `given` does.
    ///
    /// The question lowers its terms into a tree and a search of its own,
    /// which are dropped with it, so nothing a question states or learns
    /// reaches the next. A model refutes only once the question's terms
    /// evaluate in it as the answer says, which the search checks before
    /// it ends with one. The search runs again after each full assignment
    /// that was no model, with what rules that assignment out added to the
    /// tree, after a run that ends with parts to wake, with those parts
    /// entered, and after one whose model needs held definitions, with
    /// those entered. A question with no answer is unknown, for its cause.
    ///
    /// A question is searched first owing facts only of what its
    /// evaluation reads, within a part of its work. One that search does
    /// not answer is searched again from the start owing facts of every
    /// term, with none of the first search's state.
    /// As [`Self::search`], running `Owing::Read` then `Owing::Every` with
    /// budgets scaled down by `part.max(1)` for speculative lightweight passes.
    pub(crate) fn ask_part(
        &mut self,
        given: &[TermId],
        goal: TermId,
        computes: &mut dyn Computing,
        part: u64,
    ) -> Result<Answer<Valuation>, Unanswered> {
        todo!()
    }

    /// One search of the question, owing facts of the terms `owing` names,
    /// within `budget`.
    fn search(
        &mut self,
        given: &[TermId],
        goal: TermId,
        computes: &mut dyn Computing,
        (owing, budget): (Owing, Budget),
    ) -> Result<Answer<Valuation>, Unanswered> {
        todo!()
    }

    /// One-shot budgeted question (used for small auxiliary checks sharing a goal's work budget).
    /// Returns the answer and remaining work budget.
    pub(crate) fn ask_budget(
        &mut self,
        given: &[TermId],
        goal: TermId,
        computes: &mut dyn Computing,
        budget_limit: u64,
    ) -> (Result<Answer<Valuation>, Unanswered>, u64) {
        todo!()
    }

    /// Opens an incremental solver session for `goal` with initial `given` terms,
    /// sharing a total budget of `budget_limit` work units.
    pub(crate) fn open_question<'s>(
        &mut self,
        given: &[TermId],
        goal: TermId,
        budget_limit: u64,
    ) -> Result<Question<'s>, Unanswered> {
        todo!()
    }

    fn open_question_with_budget<'s>(
        &mut self,
        given: &[TermId],
        goal: TermId,
        budget: Budget,
        (owing, deciding): (Owing, Deciding),
    ) -> Result<Question<'s>, Unanswered> {
        todo!()
    }
}

/// An incremental solver session for a single goal within an [`Engine`]'s scope `'s`.
/// Keeps its SAT solver, learned clauses, theory state, woken parts, and entered
/// held definitions alive across incremental [`Question::add_givens`] calls and
/// in-place `Owing::Read -> Owing::Every` promotion while enforcing a single shared
/// work budget.
pub struct Question<'s> {
    sat: Sat,
    tree: QuestionTree,
    state: SearchState,
    goal: TermId,
    givens: Vec<TermId>,
    holds: Vec<TermId>,
    assume: Vec<Lit>,
    given_lits: Vec<Lit>,
    guard: Lit,
    kept: Vec<Lit>,
    budget: Budget,
    owing: Owing,
    deciding: Deciding,
    /// Whether a previous lowering step aborted mid-way (e.g. on a step cap
    /// or range error), leaving `sat`/`tree` partially populated so the
    /// question must be rebuilt before reuse.
    lower_aborted: bool,
    /// Lowering work already deducted from `budget` since the last search
    /// phase reported `SearchStats`, folded into the next phase's stats.
    pending_lower_work: u64,
    scope: PhantomData<Only<'s>>,
}

impl<'s> Question<'s> {
    /// Work units still left in this question's shared budget.
    #[must_use]
    pub fn remaining_budget(&self) -> u64 {
        todo!()
    }

    /// Whether a theory gave up under this question's guard literal or a
    /// mid-lowering abort left internal tree/SAT state partial, so reusing
    /// this session without rebuilding is unsafe.
    #[must_use]
    pub fn is_poisoned(&self) -> bool {
        todo!()
    }

    /// Deducts work spent by an auxiliary query sharing this goal's budget.
    pub fn deduct_budget(&mut self, work: u64) {
        todo!()
    }

    /// Rebuilds this session cleanly from `self.givens` and `self.goal` under
    /// the remaining goal budget, capping lowering to at most `step_cap` work
    /// units and setting the rebuilt session's phase to `owing`.
    fn rebuild<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        owing: Owing,
        step_cap: u64,
    ) -> Result<(), Unanswered> {
        todo!()
    }

    /// Records profiling stats and halted trace when lowering fails during
    /// `push_givens`.
    fn record_lowering_failure<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        started: Option<std::time::Instant>,
        budget_before: u64,
        why: Unanswered,
    ) {
        todo!()
    }

    /// The givens and the goal asked so far, and the budget it is asked in.
    pub(crate) fn asked(&self) -> (&[TermId], TermId, &Budget) {
        todo!()
    }

    /// The last assignment a search read as a model that was none.
    pub(crate) fn last_read(&mut self) -> Option<Valuation> {
        todo!()
    }

    /// The same goal asked of `givens` in this question's budget, its
    /// lowering in at most `most` of it, by a search that decides only what
    /// it needs.
    pub(crate) fn over<K: Clone + Eq + Hash>(
        &self,
        engine: &mut Engine<'s, K>,
        givens: &[TermId],
        most: u64,
    ) -> Result<Question<'s>, Unanswered> {
        todo!()
    }

    /// Lowers additional closed givens into the live SAT solver and theory state.
    pub(crate) fn push_givens<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        extra: &[TermId],
    ) -> Result<(), Unanswered> {
        todo!()
    }

    /// Runs the incremental search for at most `step_cap` work units (bounded by
    /// the remaining shared budget). When `Owing::Read` stops without exhausting
    /// the shared goal budget, promotes in-place to `Owing::Every` on the same
    /// SAT solver and theory state without losing learned clauses or entered
    /// definitions.
    pub(crate) fn check_budgeted<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        step_cap: Option<u64>,
    ) -> Result<Answer<Valuation>, Unanswered> {
        todo!()
    }

    fn run_search_loop<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        owing: Owing,
        max_rounds: usize,
    ) -> Result<Option<Valuation>, Unanswered> {
        todo!()
    }

    fn run_phase<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        owing: Owing,
        max_rounds: usize,
        budget_start: u64,
    ) -> Result<Answer<Valuation>, Unanswered> {
        todo!()
    }
}

struct TraceDelta {
    owing: Owing,
    givens: usize,
    budget_start: u64,
    work_spent: u64,
    rounds: usize,
    equality_work: u64,
    arith_work: u64,
    differences_work: u64,
    instances_work: u64,
    proof_work: u64,
    sat_runs: u32,
    theory_conflicts: u32,
    woken_parts: u32,
    give_ups: usize,
}

impl TraceDelta {
    const fn from_state(
        owing: Owing,
        givens: usize,
        budget_start: u64,
        work_spent: u64,
        rounds: usize,
        state: &SearchState,
    ) -> Self {
        todo!()
    }
}

fn build_trace<K: Clone + Eq + Hash>(
    store: &Store<K>,
    tree: &QuestionTree,
    delta: &TraceDelta,
) -> SearchTrace {
    todo!()
}

struct StatsSummary {
    owing: Owing,
    started: std::time::Instant,
    budget_start: u64,
    budget_end: u64,
    rounds: usize,
}

fn finish_stats<K: Clone + Eq + Hash>(
    store: &Store<K>,
    tree: &QuestionTree,
    mut stats: SearchStats,
    summary: &StatsSummary,
    model: &Result<Option<Valuation>, Unanswered>,
) -> SearchStats {
    todo!()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::{Cell, RefCell};

    use crate::answer::Unanswered;
    use crate::axiom::Axiom;
    use crate::model::{Owing, Valuation};
    use crate::store::term::StoreMark;

    /// One search of a question: what it owed, the facts it stated in
    /// order, the store after it, and how it ended.
    #[derive(PartialEq, Debug)]
    pub(crate) struct Searched {
        pub(crate) owing: Owing,
        pub(crate) stated: Vec<Axiom>,
        pub(crate) store: StoreMark,
        pub(crate) ended: String,
    }

    thread_local! {
        /// The part of the work this thread's first searches take, or none
        /// for no first search.
        pub(crate) static FIRST: Cell<Option<u64>> = const { Cell::new(Some(super::FIRST_PART)) };
        /// Each search this thread ran, in order.
        pub(crate) static SEARCHES: RefCell<Vec<Searched>> = const { RefCell::new(Vec::new()) };
        static STATED: RefCell<Vec<Axiom>> = const { RefCell::new(Vec::new()) };
    }

    /// Keeps the facts a search states.
    pub(crate) fn stated(facts: &[Axiom]) {
        todo!()
    }

    /// Keeps the search that ended so.
    pub(crate) fn searched(
        owing: Owing,
        store: StoreMark,
        ended: &Result<Option<Valuation>, Unanswered>,
    ) {
        todo!()
    }
}
