//! The search of one question: batsat over the tree, and the adapter it
//! calls the theories through.
//!
//! At every step the adapter tells the theories what the search said and
//! raises what they find against it, and names the next literal to decide:
//! one the question's clauses still need. An assignment that settles them
//! all is full, whatever it leaves out. Of a full assignment the theories
//! hold consistent it reads a model. Where the question's terms evaluate
//! to true in it, the search ends with that model.
//! Where they do not, the run of the search ends with the facts that rule
//! the model out: a branch on an int, a tie of two views of a shared pair
//! of terms, a fact of the collections, a product at a factor's value.
//! The engine adds those to the tree between runs, where batsat takes a
//! clause before any decision, and runs the search again. A run also ends
//! where parts of the tree wake, because a term some use of which is live
//! entered: the engine enters those parts, and runs the search again.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::Hash;

use batsat::theory::Decide;
use batsat::{Lit, SolverInterface, SolverOpts, TheoryArg, Var, lbool};

use crate::answer::{Defect, Limit, Unanswered, Unknown};
use crate::arith::Arith;
use crate::axiom::Axiom;
use crate::computed::Computed;
use crate::data::DataTheory;
use crate::difference::Differences;
use crate::engine::{Entry, Lower, QuestionTree, Theories};
use crate::equal::Equality;
use crate::laws::Instances;
use crate::model::{Apart, Eval, Owing, Sources, Valuation};
use crate::proof::{Clause, Proof, ProofReads, check};
use crate::relevant::Assigned;
use crate::store::head::Symbol;
use crate::store::sort::TermId;
use crate::store::term::Store;
use crate::store::value::Value;
use crate::theory::{Budget, Consistency, HoldsTheory, Refined, Refines, Steps, TheorySet};
use crate::waits::Wait;

/// The most assignments one search rules out undecided, past which it ends.
const MOST_GIVE_UPS: usize = 16;

/// The most models of one question that facts are stated against.
pub(crate) const MOST_ROUNDS: usize = 96;

/// The boolean search, which stops where its budget is spent.
pub(crate) type Sat = batsat::Solver<Budget>;

/// What the tree's clauses are given to, before a run of the search.
pub(crate) trait Clauses {
    /// A literal no clause reads yet.
    fn fresh(&mut self) -> Lit {
        todo!()
    }

    /// A literal no clause reads yet, which the search tries true first
    /// where `first` holds.
    fn fresh_trying(&mut self, first: bool) -> Lit;

    /// Takes a clause.
    fn clause(&mut self, lits: &[Lit]);
}

impl Clauses for Sat {
    fn fresh_trying(&mut self, first: bool) -> Lit {
        todo!()
    }

    fn clause(&mut self, lits: &[Lit]) {
        todo!()
    }
}

/// A search with no clauses, which stops where `budget` is spent.
pub(crate) fn sat(budget: Budget) -> Sat {
    todo!()
}

/// What rules a model out: each holds in every model of the terms it reads.
pub(crate) struct Facts(Vec<Axiom>);

/// A held application whose definition a model needs.
pub(crate) struct Needed {
    app: TermId,
    /// The values the model gave its arguments, where each evaluated.
    args: Vec<Value>,
}

/// What the model needs of the held application `app`: none where the
/// caller computes the value the model gives it at its arguments' values,
/// else its definition. A value that does not evaluate is computed to by
/// nothing.
fn needs<K: Clone + Eq + Hash>(
    computed: &mut Computed<'_>,
    eval: &mut Eval<'_, K>,
    store: &Store<K>,
    app: TermId,
) -> Option<Needed> {
    todo!()
}

/// What a run of the search has come to.
enum Searched {
    /// Nothing yet.
    Open,
    /// A model in which the question's terms hold.
    Model(Valuation),
    /// A full assignment that is no model, with what rules it out.
    Facts(Facts),
    /// A full assignment that holds the guards of these waiting parts,
    /// which enter before any model is read.
    Woken(Vec<Wait>),
    /// A model that needs the definitions of these held applications.
    Needed(Vec<Needed>),
    /// A full assignment that is no model, with nothing to state against it
    /// until every variable is decided.
    Unsettled,
    /// No answer, for this cause.
    Ended(Unanswered),
}

/// What a run of the search ended as.
pub(crate) enum Run {
    /// A model in which the question's terms hold.
    Model(Valuation),
    /// No assignment meets the clauses and the theories.
    NoModel,
    /// What is still to state, after which the search runs again.
    Facts(Facts),
    /// The waiting parts to enter, after which the search runs again.
    Woken(Vec<Wait>),
    /// The held applications whose definitions enter, after which the
    /// search runs again.
    Needed(Vec<Needed>),
    /// No assignment keeps the values the run was asked to keep.
    Unkept,
}

/// Whether the literal is false in the search.
fn fails(acts: &TheoryArg, lit: Lit) -> bool {
    todo!()
}

/// What a search decides before it checks an assignment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Deciding {
    /// Every variable, which finds small models soonest.
    Every,
    /// What the question's clauses still need, which finds proofs soonest.
    Needed,
}

/// Persistent theory-trail and search bookkeeping kept across incremental
/// `Question` checks on the same `Sat` and `QuestionTree`.
#[derive(Default)]
pub(crate) struct SearchState {
    /// The last assignment read as a model that was found to be none.
    pub(crate) last_read: Option<Valuation>,
    /// How much of the search's trail the theories were told.
    pub(crate) told: usize,
    pub(crate) marks: Vec<usize>,
    /// The leaves said that each literal the theories implied follows
    /// from, as of when it was last put on the trail.
    pub(crate) reasons: HashMap<Lit, Box<[Lit]>>,
    /// The first cause for which a theory gave up on an assignment.
    pub(crate) gave_up: Option<Unanswered>,
    pub(crate) give_ups: usize,
    pub(crate) rounds: usize,
    pub(crate) equality_work: u64,
    pub(crate) arith_work: u64,
    pub(crate) differences_work: u64,
    pub(crate) instances_work: u64,
    pub(crate) proof_work: u64,
    pub(crate) sat_runs: u32,
    pub(crate) theory_conflicts: u32,
    pub(crate) woken_parts: u32,
}

/// The search over the tree of a question: the adapter batsat calls, kept
/// from one run to the next.
pub(crate) struct Search<'a, K> {
    store: &'a mut Store<K>,
    tree: &'a mut QuestionTree,
    state: &'a mut SearchState,
    /// The givens and the negated goal, which a model makes true.
    holds: &'a [TermId],
    budget: Budget,
    /// The terms a model that fails owes facts of.
    owing: Owing,
    max_rounds: usize,
    /// Assumed false, and held by each clause that rules out an assignment
    /// a theory gave up on.
    guard: Lit,
    found: Searched,
    /// The functions the caller computes.
    computed: Computed<'a>,
    deciding: Deciding,
}

impl<'a, K: Clone + Eq + Hash> Search<'a, K> {
    pub(crate) fn new(
        (store, tree, state): (&'a mut Store<K>, &'a mut QuestionTree, &'a mut SearchState),
        holds: &'a [TermId],
        (budget, owing, deciding, max_rounds): (Budget, Owing, Deciding, usize),
        guard: Lit,
        computed: Computed<'a>,
    ) -> Search<'a, K> {
        todo!()
    }

    /// Runs the search under the assumptions, of which `kept` are only
    /// tried, and reads what it ended as.
    ///
    /// "No model" is batsat's own answer and nothing else: it found the
    /// clauses and the theories' conflicts to leave no assignment, and the
    /// assumptions that sufficed hold neither the guard nor one tried.
    pub(crate) fn run(
        &mut self,
        sat: &mut Sat,
        (assume, kept): (&[Lit], &[Lit]),
    ) -> Result<Run, Unanswered> {
        todo!()
    }

    /// Adds what was stated to the tree, with what the collections hold of
    /// the terms it brings in. No run of the search is under way, so the
    /// clauses are taken before any decision. What it gives the next run
    /// to try: that each computed value it corrects keeps its arguments.
    pub(crate) fn state(&mut self, sat: &mut Sat, stated: Facts) -> Result<Vec<Lit>, Unanswered> {
        todo!()
    }

    /// Enters the woken parts into the tree, with what the theories hold of
    /// the terms they bring in. No run of the search is under way, so the
    /// clauses are taken before any decision.
    pub(crate) fn enter(&mut self, sat: &mut Sat, woken: Vec<Wait>) -> Result<(), Unanswered> {
        todo!()
    }

    /// Enters the held definitions the model needed, with what the theories
    /// hold of the terms they bring in. No run of the search is under way,
    /// so the clauses are taken before any decision. What it gives the next
    /// run to try: that each application that entered keeps the arguments
    /// the model gave it, so the next model starts from the one that needed
    /// it.
    pub(crate) fn define(
        &mut self,
        sat: &mut Sat,
        needed: Vec<Needed>,
    ) -> Result<Vec<Lit>, Unanswered> {
        todo!()
    }

    fn tell(&mut self, acts: &TheoryArg) {
        todo!()
    }

    /// The clause of the leaves the proof used, where it checks. A proof
    /// that does not check ends the question.
    fn checked(&mut self, proof: &Proof) -> Option<Clause> {
        todo!()
    }

    /// Raises what the theories found against the assignment: whether the
    /// search has a conflict to go on from.
    fn act(&mut self, found: Consistency, acts: &mut TheoryArg) -> bool {
        todo!()
    }

    /// The held applications whose definitions the model needs: each the
    /// question's terms rest on in it whose definition did not enter, where
    /// its value differs from what the caller computes at its arguments'
    /// values or the caller computes none, with those arguments' values. A
    /// term rests on those read in valuing it, and on those read in valuing
    /// each part of the definition of each application so read that entered
    /// or is needed, so the whole cone the model reaches enters at once.
    /// Where none is needed, the question's terms have the values the model
    /// gives them with every function at its own values. A term that does
    /// not evaluate rests on nothing here, and the model's confirmation
    /// meets it.
    fn needed(&mut self, model: &Valuation) -> Vec<Needed> {
        todo!()
    }

    /// Reads the full assignment the theories hold consistent: the waiting
    /// parts whose guard it holds, which enter first; else a model, or what
    /// rules it out where it is none.
    fn refine(&mut self, acts: &TheoryArg) -> Result<Searched, Unanswered> {
        todo!()
    }

    /// The model of the assignment, or what rules it out of the terms
    /// the search owes facts of: none where it fails and they owe nothing.
    fn against(&mut self, acts: &TheoryArg) -> Result<Option<Searched>, Unanswered> {
        todo!()
    }
}

impl<K: Clone + Eq + Hash> batsat::Theory for Search<'_, K> {
    /// Leaves the assignment unopposed where the theories hold it
    /// consistent, so the run ends there, with what was found of it.
    fn final_check(&mut self, acts: &mut TheoryArg) {
        todo!()
    }

    fn partial_check(&mut self, acts: &mut TheoryArg) {
        todo!()
    }

    fn decide(&mut self, value: &dyn Fn(Var) -> lbool, activity: &dyn Fn(Var) -> f64) -> Decide {
        todo!()
    }

    fn create_level(&mut self) {
        todo!()
    }

    fn pop_levels(&mut self, n: usize) {
        todo!()
    }

    fn n_levels(&self) -> usize {
        todo!()
    }

    /// The reason the literal was implied with: the other leaves its
    /// theory's checked proof used. batsat asks only of a literal the
    /// search propagated, so a miss is a fault: the run ends with no
    /// answer, and the empty reason it is given then decides nothing.
    fn explain_propagation(&mut self, p: Lit) -> &[Lit] {
        todo!()
    }
}
