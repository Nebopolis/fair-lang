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
        self.fresh_trying(false)
    }

    /// A literal no clause reads yet, which the search tries true first
    /// where `first` holds.
    fn fresh_trying(&mut self, first: bool) -> Lit;

    /// Takes a clause.
    fn clause(&mut self, lits: &[Lit]);
}

impl Clauses for Sat {
    fn fresh_trying(&mut self, first: bool) -> Lit {
        let first = if first { lbool::TRUE } else { lbool::UNDEF };
        Lit::new(self.new_var(first, true), true)
    }

    fn clause(&mut self, lits: &[Lit]) {
        self.add_clause_reuse(&mut lits.to_vec());
    }
}

/// A search with no clauses, which stops where `budget` is spent.
pub(crate) fn sat(budget: Budget) -> Sat {
    Sat::new(SolverOpts::default(), budget)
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
    let unread = Needed {
        app,
        args: Vec::new(),
    };
    let Some((Symbol::Fn(f), parts)) = store.app(app).map(|a| (a.head(), a.args())) else {
        return Some(unread);
    };
    let args: Result<Vec<Value>, Unanswered> = parts.iter().map(|&part| eval.whole(part)).collect();
    let (Ok(args), Ok(given)) = (args, eval.whole(app)) else {
        return Some(unread);
    };
    if computed.value(f, &args).as_ref() == Some(&given) {
        return None;
    }
    Some(Needed { app, args })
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
    acts.value(lit.var())
        == if lit.sign() {
            lbool::FALSE
        } else {
            lbool::TRUE
        }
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
        Search {
            store,
            tree,
            state,
            holds,
            budget,
            owing,
            max_rounds,
            guard,
            found: Searched::Open,
            computed,
            deciding,
        }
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
        if self.budget.spent() {
            return Err(Unknown::limit(Limit::Search).into());
        }
        self.state.sat_runs = self.state.sat_runs.saturating_add(1);
        if let Some(stats) = &mut self.tree.stats {
            stats.sat_runs = stats.sat_runs.saturating_add(1);
        }
        let result = sat.solve_limited_th(self, assume);
        let found = std::mem::replace(&mut self.found, Searched::Open);
        let accepted = result == lbool::TRUE;
        match found {
            Searched::Ended(why) => Err(why),
            Searched::Unsettled => {
                self.deciding = Deciding::Every;
                let ran = self.run(sat, (assume, kept));
                self.deciding = Deciding::Needed;
                ran
            }
            Searched::Model(model) if accepted => Ok(Run::Model(model)),
            Searched::Facts(stated) if accepted => Ok(Run::Facts(stated)),
            Searched::Woken(woken) if accepted => Ok(Run::Woken(woken)),
            Searched::Needed(needed) if accepted => Ok(Run::Needed(needed)),
            Searched::Open if result == lbool::FALSE => {
                if kept.iter().any(|k| sat.unsat_core_contains_var(k.var())) {
                    Ok(Run::Unkept)
                } else if sat.unsat_core_contains_var(self.guard.var()) {
                    Err(self
                        .state
                        .gave_up
                        .unwrap_or(Unknown::limit(Limit::Search).into()))
                } else {
                    Ok(Run::NoModel)
                }
            }
            // The search accepted an assignment the adapter read nothing
            // of, or went on past one it read.
            Searched::Open if accepted => Err(Defect::UNCONFIRMED.into()),
            Searched::Model(_) | Searched::Facts(_) | Searched::Woken(_) | Searched::Needed(_)
                if result == lbool::FALSE =>
            {
                Err(Defect::UNCONFIRMED.into())
            }
            Searched::Open
            | Searched::Model(_)
            | Searched::Facts(_)
            | Searched::Woken(_)
            | Searched::Needed(_) => Err(Unknown::limit(Limit::Search).into()),
        }
    }

    /// Adds what was stated to the tree, with what the collections hold of
    /// the terms it brings in. No run of the search is under way, so the
    /// clauses are taken before any decision. What it gives the next run
    /// to try: that each computed value it corrects keeps its arguments.
    pub(crate) fn state(&mut self, sat: &mut Sat, stated: Facts) -> Result<Vec<Lit>, Unanswered> {
        if !(stated.0.iter()).all(|fact| self.computed.checks(fact)) {
            return Err(Defect::UNJUSTIFIED.into());
        }
        let mut kept = Vec::new();
        for fact in &stated.0 {
            kept.extend(Computed::kept(self.store, fact)?);
        }
        #[cfg(test)]
        crate::engine::tests::stated(&stated.0);
        let t0 = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        let res = (|| {
            let mut lower = Lower::new(
                &mut *self.store,
                &mut *self.tree,
                sat,
                self.budget.clone(),
                Entry::Whole,
            );
            for fact in stated.0 {
                lower.state(fact)?;
            }
            lower.axioms()?;
            kept.into_iter().map(|t| lower.lit(t)).collect()
        })();
        if let (Some(t0), Some(stats)) = (t0, &mut self.tree.stats) {
            let us = u64::try_from(t0.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.lower_us = stats.lower_us.saturating_add(us);
        }
        res
    }

    /// Enters the woken parts into the tree, with what the theories hold of
    /// the terms they bring in. No run of the search is under way, so the
    /// clauses are taken before any decision.
    pub(crate) fn enter(&mut self, sat: &mut Sat, woken: Vec<Wait>) -> Result<(), Unanswered> {
        let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        let woken_len = u32::try_from(woken.len()).unwrap_or(u32::MAX);
        self.state.woken_parts = self.state.woken_parts.saturating_add(woken_len);
        if let Some(stats) = &mut self.tree.stats {
            stats.woken_parts = stats.woken_parts.saturating_add(woken_len);
        }
        let res = (|| {
            let mut lower = Lower::new(
                &mut *self.store,
                &mut *self.tree,
                sat,
                self.budget.clone(),
                Entry::Live,
            );
            lower.enter(woken)?;
            lower.axioms()
        })();
        if let (Some(started), Some(stats)) = (started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.lower_us = stats.lower_us.saturating_add(us);
        }
        res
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
        let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        let res = (|| {
            let mut lower = Lower::new(
                &mut *self.store,
                &mut *self.tree,
                sat,
                self.budget.clone(),
                Entry::Live,
            );
            let mut kept = Vec::new();
            for Needed { app, args } in needed {
                let Some(defines) = lower.store.held(app) else {
                    continue;
                };
                if !lower.tree.entered.insert(app) {
                    continue;
                }
                lower.hold(defines)?;
                let parts = (lower.store.app(app)).map_or_else(Vec::new, |a| a.args().to_vec());
                kept.extend(Computed::kept_at(lower.store, &parts, &args)?);
            }
            lower.axioms()?;
            kept.into_iter().map(|t| lower.lit(t)).collect()
        })();
        if let (Some(started), Some(stats)) = (started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.lower_us = stats.lower_us.saturating_add(us);
        }
        res
    }

    fn tell(&mut self, acts: &TheoryArg) {
        for &lit in acts.model().get(self.state.told..).unwrap_or_default() {
            self.tree.theories.assert(lit);
        }
        self.state.told = acts.model().len();
    }

    /// The clause of the leaves the proof used, where it checks. A proof
    /// that does not check ends the question.
    fn checked(&mut self, proof: &Proof) -> Option<Clause> {
        let reads = ProofReads {
            store: &*self.store,
            leaves: &self.tree.leaves,
        };
        match check(&reads, proof) {
            Ok(clause) => {
                let work = u64::try_from(clause.len()).unwrap_or(u64::MAX);
                self.budget.spend(work);
                self.state.proof_work = self.state.proof_work.saturating_add(work);
                if let Some(stats) = &mut self.tree.stats {
                    stats.proof_work = stats.proof_work.saturating_add(work);
                }
                Some(clause)
            }
            Err(why) => {
                self.found = Searched::Ended(why.into());
                self.budget.spend(u64::MAX);
                None
            }
        }
    }

    /// Raises what the theories found against the assignment: whether the
    /// search has a conflict to go on from.
    fn act(&mut self, found: Consistency, acts: &mut TheoryArg) -> bool {
        let eq = Steps::work(HoldsTheory::<Equality>::theory_mut(&mut self.tree.theories));
        let ar = Steps::work(HoldsTheory::<Arith>::theory_mut(&mut self.tree.theories));
        let df = Steps::work(HoldsTheory::<Differences>::theory_mut(
            &mut self.tree.theories,
        ));
        let ins = Steps::work(HoldsTheory::<Instances>::theory_mut(
            &mut self.tree.theories,
        ));
        self.state.equality_work = self.state.equality_work.saturating_add(eq);
        self.state.arith_work = self.state.arith_work.saturating_add(ar);
        self.state.differences_work = self.state.differences_work.saturating_add(df);
        self.state.instances_work = self.state.instances_work.saturating_add(ins);
        if let Some(stats) = &mut self.tree.stats {
            stats.equality_work = stats.equality_work.saturating_add(eq);
            stats.arith_work = stats.arith_work.saturating_add(ar);
            stats.differences_work = stats.differences_work.saturating_add(df);
            stats.instances_work = stats.instances_work.saturating_add(ins);
        }
        let total_work = eq.saturating_add(ar).saturating_add(df).saturating_add(ins);
        self.budget.spend(total_work.saturating_add(1));
        let clause = |over: &[Lit]| -> Vec<Lit> { over.iter().map(|&a| !a).collect() };
        match found {
            Consistency::Consistent => false,
            Consistency::Conflict(proof) => {
                self.state.theory_conflicts = self.state.theory_conflicts.saturating_add(1);
                if let Some(stats) = &mut self.tree.stats {
                    stats.theory_conflicts = stats.theory_conflicts.saturating_add(1);
                }
                if let Some(used) = self.checked(&proof) {
                    let over: Vec<Lit> = used.said().map(|a| !a).collect();
                    acts.raise_conflict(&over, false);
                }
                true
            }
            // Before the guard is assumed nothing can be ruled out under it,
            // and the assignment comes to the theory again.
            Consistency::GaveUp { .. } if acts.value(self.guard.var()) != lbool::FALSE => true,
            Consistency::GaveUp { why, over } => {
                self.state.gave_up.get_or_insert(why);
                self.state.give_ups += 1;
                if let Some(stats) = &mut self.tree.stats {
                    stats.give_ups = stats.give_ups.saturating_add(1);
                }
                // Past the most give-ups the guard alone ends the search.
                let mut out = if self.state.give_ups > MOST_GIVE_UPS {
                    Vec::new()
                } else {
                    clause(&over)
                };
                out.push(self.guard);
                acts.raise_conflict(&out, false);
                true
            }
        }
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
        let store = &*self.store;
        let entered = &self.tree.entered;
        let mut needed = Vec::new();
        if store.held_count() == entered.len() {
            return needed;
        }
        let mut eval = Eval::new(store, model);
        let mut judged: HashSet<TermId> = HashSet::new();
        let mut next: Vec<TermId> = self.holds.to_vec();
        while !next.is_empty() {
            for t in next.drain(..) {
                // Its failure meets the model again where it is confirmed.
                let _ = eval.value(t);
            }
            let reached: BTreeSet<TermId> = (eval.valued())
                .filter(|&t| store.held(t).is_some() && !judged.contains(&t))
                .collect();
            for app in reached {
                judged.insert(app);
                let Some(defines) = store.held(app) else {
                    continue;
                };
                if !entered.contains(&app) {
                    let Some(one) = needs(&mut self.computed, &mut eval, store, app) else {
                        continue;
                    };
                    needed.push(one);
                }
                next.extend(store.conjuncts(defines));
            }
        }
        needed
    }

    /// Reads the full assignment the theories hold consistent: the waiting
    /// parts whose guard it holds, which enter first; else a model, or what
    /// rules it out where it is none.
    fn refine(&mut self, acts: &TheoryArg) -> Result<Searched, Unanswered> {
        let woken = self.tree.waits.woken(|lit| fails(acts, !lit));
        if !woken.is_empty() {
            return Ok(Searched::Woken(woken));
        }
        if let Some(split) = self.tree.theories.split(self.store)? {
            return Ok(Searched::Facts(Facts(vec![split])));
        }
        // A model that fails with nothing to state against it ends the search:
        // owing what its evaluation reads, the question is searched again
        // owing every term's facts; owing those, it is a fault.
        let found = self.against(acts)?;
        found.ok_or(Defect::UNCONFIRMED.into())
    }

    /// The model of the assignment, or what rules it out of the terms
    /// the search owes facts of: none where it fails and they owe nothing.
    fn against(&mut self, acts: &TheoryArg) -> Result<Option<Searched>, Unanswered> {
        let model_started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        let read = {
            let holds = |lit: Lit| fails(acts, !lit);
            let from = Sources {
                store: &*self.store,
                tree: &*self.tree,
                holds: &holds,
                question: self.holds,
                budget: &self.budget,
            };
            Valuation::read(&from, self.owing)?
        };
        if let (Some(started), Some(stats)) = (model_started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.model_us = stats.model_us.saturating_add(us);
        }
        // Wake held function definitions only once the current theories and
        // evaluation agree that the candidate model satisfies the unexpanded
        // question; waking bodies on theory-inconsistent models pulls full
        // function definitions into SAT before Equality/Sets/Sequences close.
        let comp_started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        let bound = Theories::binds(&read.differs, self.owing == Owing::All);
        if !bound && read.reads.holds() != Ok(false) && read.apart.read.is_empty() {
            let needed = self.needed(&read.model);
            if !needed.is_empty() {
                if let (Some(started), Some(stats)) = (comp_started, &mut self.tree.stats) {
                    let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                    stats.computed_us = stats.computed_us.saturating_add(us);
                }
                self.state.last_read = Some(read.model);
                return Ok(Some(Searched::Needed(needed)));
            }
        }
        let computed = if bound {
            Vec::new()
        } else {
            (self.computed).differs(self.store, read.computed, &read.model)?
        };
        if let (Some(started), Some(stats)) = (comp_started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.computed_us = stats.computed_us.saturating_add(us);
        }
        let Apart {
            read: data,
            views,
            values,
        } = read.apart;
        let mut confirmed = computed.is_empty() && !bound && read.reads.holds()?;
        let mut broken_made = Vec::new();
        if confirmed && data.is_empty() {
            let data_theory: &DataTheory = self.tree.theories.theory();
            broken_made = data_theory.broken_made(self.store, &read.model, &read.reads)?;
            let collapsed =
                data_theory.has_collapsed_extensional(self.store, &read.model, &read.reads)?;
            if broken_made.is_empty() && !collapsed {
                return Ok(Some(Searched::Model(read.model)));
            }
            confirmed = false;
        }
        self.state.last_read = Some(read.model);
        let mut refined = Refined::default();
        (self.tree.theories).lemmas(self.store, read.differs, &mut refined)?;
        // A model ruled out by its reads of data alone ties those reads, and
        // one that fails ties the views that differ too. Terms of one value
        // that equality holds apart are tied only where nothing else is
        // stated against the model.
        let mut apart = data;
        if !confirmed {
            apart.extend(views);
        }
        if apart.is_empty() && refined.facts.is_empty() && computed.is_empty() {
            if broken_made.is_empty() {
                apart = values;
                if apart.is_empty()
                    && let Some(model) = &self.state.last_read
                {
                    let terms: Vec<TermId> = self.tree.equality().terms().collect();
                    let data: &mut DataTheory = self.tree.theories.theory_mut();
                    let alike = data.alike_whole(self.store, model, &read.reads, terms)?;
                    if !alike.is_empty() {
                        refined.facts.extend(alike);
                        refined.ends.get_or_insert(DataTheory::ENDS);
                    }
                }
            } else {
                refined.facts.extend(DataTheory::made_lemmas(broken_made));
                refined.ends.get_or_insert(DataTheory::ENDS);
            }
        }
        let ends = match (refined.ends, apart.is_empty(), computed.is_empty()) {
            (Some(ends), ..) => ends,
            (None, false, _) => Unknown::limit(Limit::Interface).into(),
            (None, true, false) => self.computed.most().into(),
            (None, true, true) => {
                if let (true, Some(model)) = (std::env::var_os("FAIR_TELL").is_some(), &self.state.last_read) {
                    let holds = |lit: Lit| fails(acts, !lit);
                    let mut eval = Eval::new(self.store, model);
                    eprintln!("DEFECT holds={:?}", read.reads.holds());
                    for t in self.holds {
                        let value = eval.of::<crate::store::sort::BoolS>(*t);
                        if value != Ok(true) {
                            eprintln!("  FAILS {value:?} {}", crate::dbg::told(self.store, *t).chars().take(200).collect::<String>());
                            if let crate::store::node::Node::Every(every) = self.store.get(*t).node.clone() {
                                let Ok(Value::Set(all)) = eval.value(every.set()) else { continue };
                                for val in all {
                                    for part in self.store.conjuncts(every.body()) {
                                        let at = eval.holds_at(every.var(), val.clone(), part);
                                        if at != Ok(true) { eprintln!("    AT {val:?} {at:?} {}", crate::dbg::told(self.store, part).chars().take(600).collect::<String>()); }
                                    }
                                }
                            }
                        }
                    }
                    let mut lits: Vec<(TermId, Lit)> = self.tree.lits.iter().map(|(t, l)| (*t, *l)).collect();
                    lits.sort_by_key(|(t, _)| t.index());
                    for (t, lit) in lits {
                        let said = if holds(lit) { true } else if holds(!lit) { false } else { continue };
                        let value = eval.of::<crate::store::sort::BoolS>(t);
                        if value != Ok(said) && read.reads.term(t)
                            && let crate::store::node::Node::Every(every) = self.store.get(t).node.clone()
                            && let Ok(set) = eval.value(every.set())
                        {
                            eprintln!("  SET {set:?}");
                            for u in self.tree.equality().terms() {
                                if self.store.sort(u) == self.store.sort(every.var()) {
                                    let class = self.tree.equality().node_of(u).map(|n| self.tree.equality().class(n));
                                    eprintln!("    TERM class={class:?} {:?} = {}", eval.value(u), crate::dbg::told(self.store, u).chars().take(150).collect::<String>());
                                }
                            }
                        }
                        if value != Ok(said) { eprintln!("  APART said={said} eval={value:?} reads={} {}", read.reads.term(t), crate::dbg::told(self.store, t).chars().take(500).collect::<String>()); }
                    }
                }
                return Ok(None);
            }
        };
        self.state.rounds += 1;
        if self.state.rounds > self.max_rounds {
            return Err(ends);
        }
        let ties = apart.into_iter().map(|(t, u)| Axiom::Tie(t, u));
        let facts = ties.chain(refined.facts).chain(computed).collect();
        Ok(Some(Searched::Facts(Facts(facts))))
    }
}

impl<K: Clone + Eq + Hash> batsat::Theory for Search<'_, K> {
    /// Leaves the assignment unopposed where the theories hold it
    /// consistent, so the run ends there, with what was found of it.
    fn final_check(&mut self, acts: &mut TheoryArg) {
        if matches!(self.found, Searched::Ended(_)) {
            return;
        }
        if self.budget.spent() {
            self.found = Searched::Ended(Unknown::limit(Limit::Search).into());
            return;
        }
        let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        self.tell(acts);
        let found = self.tree.theories.settle();
        let acted = self.act(found, acts);
        if let (Some(started), Some(stats)) = (started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.step_us = stats.step_us.saturating_add(us);
        }
        if acted {
            return;
        }
        if self.budget.spent() {
            self.found = Searched::Ended(Unknown::limit(Limit::Search).into());
            return;
        }
        self.found = match self.refine(acts) {
            Ok(found) => found,
            Err(why) if self.deciding == Deciding::Needed && why == Defect::UNCONFIRMED.into() => {
                Searched::Unsettled
            }
            Err(why) => Searched::Ended(why),
        };
    }

    fn partial_check(&mut self, acts: &mut TheoryArg) {
        let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        self.tell(acts);
        if self.budget.spent() {
            return;
        }
        let mut implied = Vec::new();
        let found = self.tree.theories.step(&mut implied);
        let acted = self.act(found, acts);
        if let (Some(started), Some(stats)) = (started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.step_us = stats.step_us.saturating_add(us);
        }
        if acted {
            return;
        }
        for lit in implied {
            // A literal already true keeps the reason it was put on the
            // trail with, and one put there now is explained when asked.
            if !fails(acts, !lit) {
                self.state.reasons.remove(&lit);
            }
            if !acts.propagate(lit) {
                return;
            }
        }
    }

    fn decide(&mut self, value: &dyn Fn(Var) -> lbool, activity: &dyn Fn(Var) -> f64) -> Decide {
        if self.deciding == Deciding::Every {
            return Decide::Solver;
        }
        let relevant = &mut self.tree.relevant;
        let next = relevant.next(&Assigned { value, activity });
        self.budget.spend(relevant.take_work());
        next.map_or(Decide::Done, Decide::Lit)
    }

    fn create_level(&mut self) {
        self.tree.relevant.push();
        self.tree.theories.push();
        self.state.marks.push(self.state.told);
    }

    fn pop_levels(&mut self, n: usize) {
        self.tree.relevant.pop(n);
        let keep = self.state.marks.len().saturating_sub(n);
        if let Some(&mark) = self.state.marks.get(keep) {
            self.state.told = mark;
        }
        self.state.marks.truncate(keep);
        self.tree.theories.pop(n);
    }

    fn n_levels(&self) -> usize {
        self.state.marks.len()
    }

    /// The reason the literal was implied with: the other leaves its
    /// theory's checked proof used. batsat asks only of a literal the
    /// search propagated, so a miss is a fault: the run ends with no
    /// answer, and the empty reason it is given then decides nothing.
    fn explain_propagation(&mut self, p: Lit) -> &[Lit] {
        if !self.state.reasons.contains_key(&p) {
            let proof = self.tree.theories.explain(p);
            let Some(used) = proof.and_then(|proof| self.checked(&proof)) else {
                self.found = Searched::Ended(Defect::UNJUSTIFIED.into());
                self.budget.spend(u64::MAX);
                return &[];
            };
            let turned = !p;
            let from = used.said().filter(|&a| a != turned);
            self.state.reasons.insert(p, from.collect());
        }
        &self.state.reasons[&p]
    }
}
