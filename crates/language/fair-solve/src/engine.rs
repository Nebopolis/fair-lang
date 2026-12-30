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
        match self {
            Slot::Arg(_) => true,
            Slot::Result => false,
        }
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
    /// The pairs of terms tied: a tie stated again says nothing.
    tied: HashSet<(TermId, TermId)>,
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
        let (no, yes) = (store.konst(false), store.konst(true));
        let stats = store.profiling.then(SearchStats::default);
        QuestionTree {
            atoms: BTreeSet::new(),
            lits: HashMap::new(),
            leaves: HashMap::new(),
            shared: Vec::new(),
            tried: HashSet::new(),
            tied: HashSet::new(),
            waits: Waits::default(),
            relevant: Relevant::default(),
            entered: BTreeSet::new(),
            theories: (Equality::new(no, yes), Default::default()),
            stats,
        }
    }

    pub(crate) fn equality(&self) -> &Equality {
        self.theories.theory()
    }

    /// Those of `pairs` that no tie holds yet.
    pub(crate) fn untied(
        &self,
        pairs: impl IntoIterator<Item = (TermId, TermId)>,
    ) -> Vec<(TermId, TermId)> {
        let is_tied = |(t, u)| self.tied.contains(&(t, u)) || self.tied.contains(&(u, t));
        pairs.into_iter().filter(|pair| !is_tied(*pair)).collect()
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
        Lower {
            store,
            tree,
            out,
            budget,
            entry,
        }
    }

    fn charge(&self, work: u64) -> Result<(), Unanswered> {
        if self.budget.spent() {
            return Err(Unknown::limit(Limit::Search).into());
        }
        self.budget.spend(work);
        Ok(())
    }

    /// Charges a unit of work for each term built since the store had built
    /// `had`.
    fn charge_built(&self, had: u64) -> Result<(), Unanswered> {
        self.charge(self.store.built().saturating_sub(had))
    }
}

impl<K: Clone + Eq + Hash> Lower<'_, K> {
    /// Notes a term a model gives a value of its own: a variable, a value
    /// the engine chose, or a choice.
    fn valued(&mut self, t: TermId) {
        if self.store.get(t).node.valued_as_variable() {
            self.tree.atoms.insert(t);
        }
    }

    /// The literal that holds exactly where the bool term does.
    pub(crate) fn lit(&mut self, t: TermId) -> Result<Lit, Unanswered> {
        if let Some(&lit) = self.tree.lits.get(&t) {
            return Ok(lit);
        }
        self.charge(LOWER_WORK)?;
        let node = self.store.get(t).node.clone();
        let lit = match node {
            Node::Constant(form) => {
                let Some(holds) = form.constant().truth() else {
                    return Ok(self.fresh(t));
                };
                let v = self.out.fresh();
                self.out.clause(&[if holds { v } else { !v }]);
                v
            }
            Node::Not(form) => !self.lit(form.of())?,
            Node::And(form) => {
                let mut lits = Vec::with_capacity(form.parts().len());
                for &p in form.parts() {
                    lits.push(self.lit(p)?);
                }
                self.all(&lits)
            }
            Node::Or(form) => {
                // An implication of the question's own terms enters its
                // conclusion once the search holds its guards.
                if let Some(implication) = self.implication(form.parts()) {
                    self.implied(implication)?
                } else {
                    // A disjunction fails exactly where each part does.
                    let mut lits = Vec::with_capacity(form.parts().len());
                    for &p in form.parts() {
                        lits.push(!self.lit(p)?);
                    }
                    !self.all(&lits)
                }
            }
            Node::AtMost(form) => {
                for var in form.sides().holds.vars() {
                    self.reach(var.id)?;
                }
                self.tree.theories.leaf(self.store, t);
                let first = self.tree.tried.contains(&t) || self.upper_on_measure(form.sides());
                self.leaf_trying(t, form.sides().clone(), first)?
            }
            Node::Within(gaps) => {
                for point in gaps.said(true).points() {
                    self.reach(point)?;
                }
                self.leaf(t, *gaps)?
            }
            Node::Same(form) => self.equation(t, form.leaf())?,
            // Equality holds equal members of equal sets alike, and the
            // collections read the set's members from its model.
            Node::App(form) => self.equation(t, form.leaf())?,
            Node::Every(form) => {
                // The set has its members by its class in equality.
                self.node(form.set())?;
                let every = Every {
                    leaf: t,
                    set: form.set(),
                    var: form.var(),
                    body: form.body(),
                };
                // Held true, an `every` is met by instances where it fails;
                // held false, it names a member the set did not have.
                self.leaf_trying(t, every, true)?
            }
            Node::Forall(form) => {
                // A call is told of by the values of its arguments, so what a trigger
                // reads at no variable has its value in the model too.
                for at in self.store.fixed_in_triggers(&form) {
                    self.reach(at)?;
                }
                self.leaf(t, Quantified { leaf: t, law: form })?
            }
            // A bool variable, and the forms no term of the bool sort has,
            // take a literal of their own.
            Node::Own(_) | Node::Local(_) | Node::Sum(_) | Node::Product(_) | Node::Ite(_) => {
                self.fresh(t)
            }
        };
        self.tree.lits.insert(t, lit);
        Ok(lit)
    }

    /// Whether an arithmetic bound is an upper bound on a collection size or
    /// sequence length, which the search tries true first so small models are
    /// met before large ones.
    fn upper_on_measure(&self, sides: &crate::linear::Sides) -> bool {
        let Some((v, by)) = sides.holds.form().only() else {
            return false;
        };
        if by <= fair_lang_base::Rational::from(0) {
            return false;
        }
        let Some(app) = self.store.app(v.id) else {
            return false;
        };
        let one = fair_lang_base::Rational::from(1);
        match app.head() {
            Symbol::Size => true,
            Symbol::Seq(seq) => match seq.op {
                SeqOp::Length => {
                    sides.holds.limit() > one
                        || (!sides.holds.order().is_strict() && sides.holds.limit() >= one)
                }
                SeqOp::Listed
                | SeqOp::Moves(_)
                | SeqOp::At
                | SeqOp::Members(_)
                | SeqOp::Index
                | SeqOp::LastIndex
                | SeqOp::TrimEnd
                | SeqOp::Contains
                | SeqOp::Flatten(_) => false,
            },
            Symbol::Fn(f) => self.store.seq_count_of(f).is_some(),
            Symbol::Member
            | Symbol::Set(_)
            | Symbol::Map(_)
            | Symbol::Make(_)
            | Symbol::Decimal(_) => false,
        }
    }

    /// A literal of its own for a term no leaf states: a bool variable, and
    /// the forms no term of the bool sort has.
    fn fresh(&mut self, t: TermId) -> Lit {
        self.valued(t);
        self.out.fresh()
    }

    /// A literal for the leaf the term `t` states, watched by the theory
    /// its type names.
    fn leaf<L: TheoryLeaf>(&mut self, t: TermId, leaf: L) -> Result<Lit, Unanswered>
    where
        Theories: HoldsTheory<L::Of>,
    {
        self.leaf_trying(t, leaf, false)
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
        let v = self.out.fresh_trying(first);
        let atom = v.var();
        self.tree.leaves.insert(atom, t);
        (self.tree.theories.theory_mut()).watch(atom, leaf)?;
        Ok(v)
    }

    fn equality(&mut self) -> &mut Equality {
        self.tree.theories.theory_mut()
    }

    /// The literal that holds exactly where every one of `lits` does.
    fn all(&mut self, lits: &[Lit]) -> Lit {
        let v = self.out.fresh();
        for &p in lits {
            self.out.clause(&[!v, p]);
        }
        let mut back: Vec<Lit> = lits.iter().map(|&p| !p).collect();
        back.push(v);
        self.out.clause(&back);
        self.tree.relevant.gate(v.var(), lits);
        v
    }

    /// Gives the search a clause that holds of the question's terms, which an
    /// assignment is to settle.
    fn state_clause(&mut self, clause: &[Lit]) {
        self.out.clause(clause);
        self.tree.relevant.state(clause);
    }

    /// Gives equality the applications a leaf of another theory reads, so
    /// equal arguments give them equal values there too.
    fn reach(&mut self, t: TermId) -> Result<(), Unanswered> {
        self.valued(t);
        let node = self.store.get(t).node.clone();
        match node {
            // An application enters equality, and a choice, whose facts
            // equality states of its cases.
            Node::App(_) | Node::Ite(_) => self.node(t).map(|_| ()),
            Node::Sum(form) => self.reach_sums(std::slice::from_ref(form.sum())),
            Node::Product(form) => {
                self.tree.theories.applied(self.store, t);
                let (a, b) = form.factors();
                let parts = [self.store.linear(a), self.store.linear(b)];
                self.reach_sums(&parts)
            }
            // The other forms read nothing another theory values.
            Node::Constant(_)
            | Node::Own(_)
            | Node::Local(_)
            | Node::Not(_)
            | Node::And(_)
            | Node::Or(_)
            | Node::AtMost(_)
            | Node::Within(_)
            | Node::Same(_)
            | Node::Every(_)
            | Node::Forall(_) => Ok(()),
        }
    }

    /// Reaches each term the sums read.
    fn reach_sums(&mut self, sums: &[Linear]) -> Result<(), Unanswered> {
        let read: Vec<TermId> = (sums.iter())
            .flat_map(|sum| sum.terms().map(|(v, _)| v.id))
            .collect();
        read.into_iter().try_for_each(|id| self.reach(id))
    }

    /// The node of equality that stands for the term.
    pub(crate) fn node(&mut self, t: TermId) -> Result<NodeId, Unanswered> {
        if let Some(n) = self.tree.equality().node_of(t) {
            return Ok(n);
        }
        self.charge(LOWER_WORK)?;
        self.valued(t);
        let Some(app) = self.store.app(t).cloned() else {
            let constant = self.store.is_constant(t);
            let n = self.equality().node(t, constant);
            self.tree.theories.applied(self.store, t);
            self.choice(t)?;
            // A sum under a function reads applications and sizes too.
            self.reach(t)?;
            return Ok(n);
        };
        let (head, args) = (app.head(), app.args());
        let mut under = Vec::with_capacity(args.len());
        for &a in args {
            under.push(self.node(a)?);
        }
        let n = self.equality().app(t, head, under.into());
        self.tree.theories.applied(self.store, t);
        for (i, &a) in args.iter().enumerate().take(head.shared(args.len())) {
            self.share(head, Slot::Arg(i), a);
        }
        self.share(head, Slot::Result, t);
        Ok(n)
    }

    /// The parts of an `or` split as an implication's, where the lowering
    /// enters `Live` and some parts are negations and some are not; else
    /// none, and the `or` enters whole.
    fn implication(&self, parts: &[TermId]) -> Option<Implication> {
        if self.entry != Entry::Live {
            return None;
        }
        let (mut guards, mut concludes) = (Vec::new(), Vec::new());
        for &p in parts {
            if let Node::Not(form) = &self.store.get(p).node {
                guards.push(form.of());
            } else {
                concludes.push(p);
            }
        }
        (!guards.is_empty() && !concludes.is_empty()).then_some(Implication { guards, concludes })
    }

    /// The literal of an implication's `or`: its guards' negated literals,
    /// and one that stands for the `or` of its conclusion, which waits as
    /// one part until the search holds every guard's term.
    fn implied(&mut self, implication: Implication) -> Result<Lit, Unanswered> {
        let Implication { guards, concludes } = implication;
        let mut held = Vec::with_capacity(guards.len() + 1);
        for g in guards {
            held.push(self.lit(g)?);
        }
        let guard = self.all(&held);
        let stands = self.out.fresh_trying(false);
        let part = self.store.or(concludes);
        self.tree.waits.add(Wait {
            guard,
            stands,
            part,
        });
        held.push(!stands);
        Ok(!self.all(&held))
    }

    /// Where `t` is a choice, that it is the case its condition picks: the
    /// case where the condition holds waits for the condition, and the other
    /// for its negation, so neither case's terms enter before the search
    /// holds the condition one way.
    fn choice(&mut self, t: TermId) -> Result<(), Unanswered> {
        let Node::Ite(ite) = &self.store.get(t).node else {
            return Ok(());
        };
        let [cond, then, other] = ite.parts();
        let c = self.lit(cond)?;
        for (guard, case) in [(c, then), (!c, other)] {
            let part = self.store.same(t, case)?;
            let stands = self.out.fresh_trying(false);
            self.state_clause(&[!guard, stands]);
            self.tree.waits.add(Wait {
                guard,
                stands,
                part,
            });
        }
        Ok(())
    }

    /// Enters each woken part: its term is lowered, and the literal that
    /// stood for it is that term's from now on.
    pub(crate) fn enter(&mut self, woken: Vec<Wait>) -> Result<(), Unanswered> {
        for Wait { stands, part, .. } in woken {
            let lit = self.lit(part)?;
            self.out.clause(&[!stands, lit]);
            self.out.clause(&[stands, !lit]);
            self.tree.relevant.gate(stands.var(), &[lit]);
        }
        Ok(())
    }

    /// Notes a term that equality and its own sort's theory both hold a
    /// view of, by its place.
    fn share(&mut self, head: Symbol, slot: Slot, t: TermId) {
        let sort = self.store.sort(t);
        // A bool result is its own leaf of equality.
        let alone = sort.alone() || (sort == Sort::BOOL && !slot.is_argument());
        if !alone {
            self.tree.shared.push(((head, slot, sort.of_values()), t));
        }
    }

    /// Makes the fact hold.
    ///
    /// # Errors
    /// The fact did not build, a number left the range, or the budget ran out.
    pub(crate) fn state(&mut self, fact: Axiom) -> Result<(), Unanswered> {
        self.charge(LOWER_WORK)?;
        if let Some(stats) = &mut self.tree.stats {
            *stats.axioms.entry(fact.kind()).or_insert(0) += 1;
        }
        if let Axiom::Extensional(a, b) = fact {
            let same = self.store.same_leaf(a, b);
            self.tree.tried.insert(same);
            let same_lit = self.lit(same)?;
            let differs = crate::axiom::extensional_differs(self.store, a, b)?;
            let stands = self.out.fresh_trying(false);
            self.state_clause(&[same_lit, stands]);
            self.tree.waits.add(Wait {
                guard: !same_lit,
                stands,
                part: differs,
            });
            return Ok(());
        }
        if let Axiom::Tie(t, u) = fact {
            self.tree.tied.insert((t, u));
        }
        if let Some(tried) = fact.tried(self.store) {
            self.tree.tried.insert(tried);
        }
        let had = self.store.built();
        let t = fact.term(self.store)?;
        self.charge_built(had)?;
        self.hold(t)
    }

    /// Makes the bool term hold.
    pub(crate) fn hold(&mut self, t: TermId) -> Result<(), Unanswered> {
        let parts = self.store.conjuncts(t);
        if parts != [t] {
            return parts.into_iter().try_for_each(|p| self.hold(p));
        }
        let lit = self.lit(t)?;
        self.state_clause(&[lit]);
        Ok(())
    }

    /// A literal for the leaf of equality the term `t` states, which the
    /// theories are told of.
    fn equation(&mut self, t: TermId, leaf: EqualityLeaf<'_>) -> Result<Lit, Unanswered> {
        let equation = match leaf {
            EqualityLeaf::Same(a, b) => Equation::Same(self.node(a)?, self.node(b)?),
            EqualityLeaf::Holds(_) => Equation::Holds(self.node(t)?),
        };
        self.tree.theories.leaf(self.store, t);
        let first = self.tree.tried.contains(&t);
        self.leaf_trying(t, equation, first)
    }

    /// Lowers every assumed term plus pending theory axioms, returning their
    /// literals and a fresh guard literal for theory give-up clauses.
    pub(crate) fn lower_assumed(
        &mut self,
        holds: &[TermId],
    ) -> Result<(Vec<Lit>, Lit), Unanswered> {
        let mut lits = Vec::with_capacity(holds.len() + 1);
        for &t in holds {
            lits.push(self.lit(t)?);
        }
        // The goal is settled first, then the givens from the last.
        for &lit in lits.iter().rev() {
            self.tree.relevant.ask(lit);
        }
        self.axioms()?;
        Ok((lits, self.out.fresh()))
    }

    /// States what the theories hold of the terms new to the tree: a fact
    /// that splits whole, and every other as the lowering enters.
    pub(crate) fn axioms(&mut self) -> Result<(), Unanswered> {
        loop {
            if self.budget.spent() {
                return Err(Unknown::limit(Limit::Search).into());
            }
            let mut facts = Vec::new();
            let had = self.store.built();
            self.tree.theories.axioms(self.store, &mut facts)?;
            self.charge_built(had)?;
            if facts.is_empty() {
                return Ok(());
            }
            for fact in facts {
                if self.budget.spent() {
                    return Err(Unknown::limit(Limit::Search).into());
                }
                let entry = self.entry;
                if fact.splits() {
                    self.entry = Entry::Whole;
                }
                let stated = self.state(fact);
                self.entry = entry;
                stated?;
            }
        }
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
        let mut store = Store::new();
        let engine = &mut Engine {
            store: &mut store,
            scope: PhantomData,
        };
        run(engine, Asks { scope: PhantomData })
    }

    /// How many terms this engine was asked for so far, each made or found
    /// made before: the work of building its questions.
    #[must_use]
    pub fn built(&self) -> u64 {
        self.store.built()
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
        let scale = part.max(1);
        #[cfg(test)]
        let first = tests::FIRST.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let first = Some(FIRST_PART);
        if let Some(first_part) = first {
            let mark = self.store.mark();
            // The first search's tree, its answer and its reason are dropped
            // here, and with them every id of what it made.
            if let Ok(answer) = self.search(
                given,
                goal,
                computes,
                (Owing::Read, Budget::part(first_part.saturating_mul(scale))),
            ) {
                return Ok(answer);
            }
            self.store.back_to(mark);
            computes.again();
        }
        let full = if scale == 1 {
            Budget::full()
        } else {
            Budget::part(scale)
        };
        self.search(given, goal, computes, (Owing::Every, full))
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
        let started = self.store.profiling.then(std::time::Instant::now);
        let budget_start = budget.remaining();
        let against = self.store.not(goal);
        let holds: Vec<TermId> = given.iter().copied().chain([against]).collect();
        let mut sat = sat(budget.clone());
        let mut tree = QuestionTree::new(self.store);
        let lowered = Lower::new(
            &mut *self.store,
            &mut tree,
            &mut sat,
            budget.clone(),
            Entry::Live,
        )
        .lower_assumed(&holds);
        if let (Some(started), Some(stats)) = (started, &mut tree.stats) {
            stats.lower_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        }
        let mut state = SearchState::default();
        let mut assume = Vec::new();
        let model: Result<Option<Valuation>, Unanswered> = match lowered {
            Err(why) => Err(why),
            Ok((mut lits, guard)) => {
                // A clause that rules out an assignment a theory gave up on holds
                // the guard, which is assumed false: "no model" then proves only
                // where the guard is not among the assumptions that sufficed.
                lits.push(!guard);
                assume = lits;
                let mut search = Search::new(
                    (&mut *self.store, &mut tree, &mut state),
                    &holds,
                    (budget.clone(), owing, Deciding::Every, MOST_ROUNDS),
                    guard,
                    Computed::new(computes),
                );
                // The next run first tries the arguments of the computed values just
                // corrected, and of the held applications whose definitions just
                // entered, at the values the model gave them.
                let mut kept: Vec<Lit> = Vec::new();
                'ask: loop {
                    let tried: Vec<Lit> = assume.iter().chain(&kept).copied().collect();
                    let next = match search.run(&mut sat, (&tried, &kept)) {
                        Err(why) | Ok(Run::Last(_, why)) => break 'ask Err(why),
                        Ok(Run::Model(model)) => break 'ask Ok(Some(model)),
                        Ok(Run::NoModel) => break 'ask Ok(None),
                        Ok(Run::Unkept) => {
                            kept.clear();
                            Ok(())
                        }
                        Ok(Run::Facts(facts)) => search.state(&mut sat, facts).map(|k| kept = k),
                        Ok(Run::Woken(woken)) => search.enter(&mut sat, woken),
                        Ok(Run::Needed(needed)) => {
                            search.define(&mut sat, needed).map(|k| kept = k)
                        }
                    };
                    if let Err(why) = next {
                        break 'ask Err(why);
                    }
                }
            }
        };
        let rounds = state.rounds;
        let work_spent = budget_start.saturating_sub(budget.remaining());
        if model.is_err() {
            let delta = TraceDelta::from_state(
                owing,
                given.len(),
                budget_start,
                work_spent,
                rounds,
                &state,
            );
            self.store.halted = Some(build_trace(self.store, &tree, &delta));
        } else {
            self.store.halted = None;
        }
        if let (Some(started), Some(stats)) = (started, tree.stats.take()) {
            let finished = finish_stats(
                self.store,
                &tree,
                stats,
                &StatsSummary {
                    owing,
                    started,
                    budget_start,
                    budget_end: budget.remaining(),
                    rounds,
                },
                &model,
            );
            self.store.searches.push(finished);
        }
        #[cfg(test)]
        tests::searched(owing, self.store.mark(), &model);
        let model = model?;
        #[cfg(test)]
        {
            self.store.entered += tree.entered.len();
        }
        if let Some(model) = model {
            return Ok(Answer::Refuted(model));
        }
        let used = |at: &usize| sat.unsat_core_contains_var(assume[*at].var());
        Ok(Answer::Proved((0..given.len()).filter(used).collect()))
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
        if budget_limit == 0 {
            self.store.halted.get_or_insert(SearchTrace {
                owing: "read",
                budget_start: 0,
                work_spent: 0,
                equality_work: 0,
                arith_work: 0,
                differences_work: 0,
                instances_work: 0,
                proof_work: 0,
                sat_runs: 0,
                rounds: 0,
                theory_conflicts: 0,
                woken_parts: 0,
                held_entered: 0,
                give_ups: 0,
                givens: given.len(),
                lits_created: 0,
                everys: 0,
                foralls: 0,
                ites: 0,
            });
            return (Err(Unknown::limit(Limit::Search).into()), 0);
        }
        let budget = Budget::with_limit(budget_limit);
        let mut question = match self.open_question_with_budget(
            given,
            goal,
            budget.clone(),
            (Owing::Read, Deciding::Every),
        ) {
            Ok(q) => q,
            Err(why) => return (Err(why), budget.remaining()),
        };
        let res = question.check_budgeted(self, computes, None);
        let rem = question.remaining_budget();
        (res, rem)
    }

    /// Opens an incremental solver session for `goal` with initial `given` terms,
    /// sharing a total budget of `budget_limit` work units.
    pub(crate) fn open_question<'s>(
        &mut self,
        given: &[TermId],
        goal: TermId,
        budget_limit: u64,
    ) -> Result<Question<'s>, Unanswered> {
        self.open_question_with_budget(
            given,
            goal,
            Budget::with_limit(budget_limit),
            (Owing::Read, Deciding::Every),
        )
    }

    fn open_question_with_budget<'s>(
        &mut self,
        given: &[TermId],
        goal: TermId,
        budget: Budget,
        (owing, deciding): (Owing, Deciding),
    ) -> Result<Question<'s>, Unanswered> {
        let started = self.store.profiling.then(std::time::Instant::now);
        let budget_start = budget.remaining();
        let against = self.store.not(goal);
        let mut holds: Vec<TermId> = Vec::with_capacity(given.len() + 1);
        holds.extend_from_slice(given);
        holds.push(against);
        let mut sat = sat(budget.clone());
        let mut tree = QuestionTree::new(self.store);
        let lowered = Lower::new(
            &mut *self.store,
            &mut tree,
            &mut sat,
            budget.clone(),
            Entry::Live,
        )
        .lower_assumed(&holds);
        let (mut assume, guard) = match lowered {
            Ok(pair) => pair,
            Err(why) => {
                let work_spent = budget_start.saturating_sub(budget.remaining());
                if let (Some(started), Some(stats)) = (started, tree.stats.take()) {
                    let mut stats = stats;
                    stats.lower_us =
                        u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                    let halted_model: Result<Option<Valuation>, Unanswered> = Err(why);
                    let finished = finish_stats(
                        self.store,
                        &tree,
                        stats,
                        &StatsSummary {
                            owing,
                            started,
                            budget_start,
                            budget_end: budget.remaining(),
                            rounds: 0,
                        },
                        &halted_model,
                    );
                    self.store.searches.push(finished);
                }
                let delta = TraceDelta::from_state(
                    owing,
                    given.len(),
                    budget_start,
                    work_spent,
                    0,
                    &SearchState::default(),
                );
                self.store.halted = Some(build_trace(self.store, &tree, &delta));
                return Err(why);
            }
        };
        let lower_work = budget_start.saturating_sub(budget.remaining());
        let given_lits = assume[..given.len()].to_vec();
        assume.push(!guard);
        if let (Some(started), Some(stats)) = (started, &mut tree.stats) {
            stats.lower_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        }
        Ok(Question {
            sat,
            tree,
            state: SearchState::default(),
            goal,
            givens: given.to_vec(),
            holds,
            assume,
            given_lits,
            guard,
            kept: Vec::new(),
            budget,
            owing,
            deciding,
            lower_aborted: false,
            fell_short: false,
            leading: Vec::new(),
            trailing: Vec::new(),
            pending_lower_work: lower_work,
            scope: PhantomData,
        })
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
    /// Whether the search of every given ran out of its share of the work in
    /// the last check.
    pub(crate) fell_short: bool,
    /// The places of the givens told first where few are told.
    pub(crate) leading: Vec<usize>,
    /// The places of the givens told after each other one that a model breaks.
    pub(crate) trailing: Vec<usize>,
    /// Lowering work already deducted from `budget` since the last search
    /// phase reported `SearchStats`, folded into the next phase's stats.
    pending_lower_work: u64,
    scope: PhantomData<Only<'s>>,
}

impl<'s> Question<'s> {
    /// Work units still left in this question's shared budget.
    #[must_use]
    pub fn remaining_budget(&self) -> u64 {
        self.budget.remaining()
    }

    /// Whether a theory gave up under this question's guard literal or a
    /// mid-lowering abort left internal tree/SAT state partial, so reusing
    /// this session without rebuilding is unsafe.
    #[must_use]
    pub fn is_poisoned(&self) -> bool {
        self.state.gave_up.is_some() || self.lower_aborted
    }

    /// Whether the search of every given ran out of its share of the work in
    /// the last check, so more work could tell more, whatever the search of
    /// few of them said.
    #[must_use]
    pub fn fell_short(&self) -> bool {
        self.fell_short
    }

    /// Deducts work spent by an auxiliary query sharing this goal's budget.
    pub fn deduct_budget(&mut self, work: u64) {
        self.budget.spend(work);
    }

    /// Has the next model keep every fact of every term, for one who takes
    /// none for an answer: false where the last had to.
    pub fn take_no_model(&mut self) -> bool {
        let was = self.owing;
        self.owe(Owing::All);
        was != Owing::All
    }

    fn owe(&mut self, owing: Owing) {
        self.owing = owing;
        self.state.rounds = 0;
        self.kept.clear();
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
        self.budget.set_step_cap(step_cap);
        let budget = self.budget.clone();
        let fresh = engine.open_question_with_budget(
            &self.givens,
            self.goal,
            budget,
            (owing, self.deciding),
        )?;
        let last_read = self.state.last_read.take();
        *self = fresh;
        self.state.last_read = last_read;
        Ok(())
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
        let lower_work = budget_before.saturating_sub(self.budget.remaining());
        let prior = std::mem::take(&mut self.pending_lower_work);
        if let (Some(started), Some(stats)) =
            (started, self.tree.stats.replace(SearchStats::default()))
        {
            let halted_model: Result<Option<Valuation>, Unanswered> = Err(why);
            let finished = finish_stats(
                engine.store,
                &self.tree,
                stats,
                &StatsSummary {
                    owing: self.owing,
                    started,
                    budget_start: budget_before.saturating_add(prior),
                    budget_end: self.budget.remaining(),
                    rounds: 0,
                },
                &halted_model,
            );
            engine.store.searches.push(finished);
        }
        let delta = TraceDelta::from_state(
            self.owing,
            self.givens.len(),
            budget_before,
            lower_work,
            self.state.rounds,
            &self.state,
        );
        engine.store.halted = Some(build_trace(engine.store, &self.tree, &delta));
    }

    /// The givens and the goal asked so far, and the budget it is asked in.
    pub(crate) fn asked(&self) -> (&[TermId], TermId, &Budget) {
        (&self.givens, self.goal, &self.budget)
    }

    /// The last assignment a search read as a model that was none.
    pub(crate) fn last_read(&mut self) -> Option<Valuation> {
        self.state.last_read.take()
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
        self.budget.set_step_cap(most);
        engine.open_question_with_budget(
            givens,
            self.goal,
            self.budget.clone(),
            (Owing::Read, Deciding::Needed),
        )
    }

    /// Lowers additional closed givens into the live SAT solver and theory state.
    pub(crate) fn push_givens<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        extra: &[TermId],
    ) -> Result<(), Unanswered> {
        if extra.is_empty() {
            return Ok(());
        }
        if self.is_poisoned() {
            let rem = self.budget.remaining();
            self.rebuild(engine, self.owing, rem)?;
        }
        let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
        // Reset any previous step cap so lowering new givens draws from the
        // remaining goal budget rather than an exhausted tier cap.
        let budget_before = self.budget.remaining();
        if budget_before == 0 {
            let err: Unanswered = Unknown::limit(Limit::Search).into();
            self.record_lowering_failure(engine, started, 0, err);
            return Err(err);
        }
        self.budget.set_step_cap(budget_before);
        let mut staged = Vec::with_capacity(extra.len());
        let lowered: Result<(), Unanswered> = {
            let mut lower = Lower::new(
                &mut *engine.store,
                &mut self.tree,
                &mut self.sat,
                self.budget.clone(),
                Entry::Live,
            );
            let mut ok = Ok(());
            for &t in extra {
                match lower.lit(t) {
                    Ok(lit) => {
                        lower.tree.relevant.ask(lit);
                        staged.push((t, lit));
                    }
                    Err(why) => {
                        ok = Err(why);
                        break;
                    }
                }
            }
            ok.and_then(|()| lower.axioms())
        };
        if let (Some(started), Some(stats)) = (started, &mut self.tree.stats) {
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            stats.lower_us = stats.lower_us.saturating_add(us);
        }
        if let Err(why) = lowered {
            self.lower_aborted = true;
            self.record_lowering_failure(engine, started, budget_before, why);
            return Err(why);
        }
        let lower_work = budget_before.saturating_sub(self.budget.remaining());
        for (t, lit) in staged {
            self.givens.push(t);
            self.holds.push(t);
            self.assume.push(lit);
            self.given_lits.push(lit);
        }
        self.pending_lower_work = self.pending_lower_work.saturating_add(lower_work);
        self.kept.clear();
        self.state.rounds = 0;
        Ok(())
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
        let start_goal = self.budget.remaining();
        let effective_cap = step_cap.map_or(start_goal, |c| c.min(start_goal));
        if effective_cap == 0 {
            let err: Unanswered = Unknown::limit(Limit::Search).into();
            if self.pending_lower_work > 0 {
                let started = self.tree.stats.as_ref().map(|_| std::time::Instant::now());
                self.record_lowering_failure(engine, started, start_goal, err);
            } else if engine.store.halted.is_none() {
                let delta = TraceDelta::from_state(
                    self.owing,
                    self.givens.len(),
                    0,
                    0,
                    self.state.rounds,
                    &self.state,
                );
                engine.store.halted = Some(build_trace(engine.store, &self.tree, &delta));
            }
            return Err(err);
        }
        if self.is_poisoned() {
            self.rebuild(engine, self.owing, effective_cap)?;
        }
        if self.owing == Owing::Read {
            let spent_before_read = start_goal.saturating_sub(self.budget.remaining());
            let read_avail = effective_cap
                .saturating_sub(spent_before_read)
                .min(self.budget.remaining());
            if read_avail == 0 {
                return Err(Unknown::limit(Limit::Search).into());
            }
            let read_cap = (read_avail / READ_PART).max(1).min(read_avail);
            self.budget.set_step_cap(read_cap);
            match self.run_phase(engine, computes, Owing::Read, MOST_ROUNDS, read_cap) {
                Ok(answer) => return Ok(answer),
                Err(why) => {
                    if self.budget.goal_spent() || !why.promotes_from_read() {
                        return Err(why);
                    }
                    let spent_after_read = start_goal.saturating_sub(self.budget.remaining());
                    let cap_left = effective_cap
                        .saturating_sub(spent_after_read)
                        .min(self.budget.remaining());
                    if cap_left == 0 {
                        return Err(Unknown::limit(Limit::Search).into());
                    }
                    if why.withheld_by_laws() || self.is_poisoned() {
                        // Speculative `Owing::Read` filled `Instances.done`/`withheld`,
                        // learned clauses under `self.guard`, or aborted mid-lowering;
                        // rebuild cleanly for `Owing::Every` within the remaining step cap.
                        self.rebuild(engine, Owing::Every, cap_left)?;
                    } else {
                        self.owe(Owing::Every);
                    }
                    computes.again();
                }
            }
        }
        let spent = start_goal.saturating_sub(self.budget.remaining());
        let left = effective_cap
            .saturating_sub(spent)
            .min(self.budget.remaining());
        if left == 0 {
            return Err(Unknown::limit(Limit::Search).into());
        }
        self.budget.set_step_cap(left);
        self.run_phase(engine, computes, self.owing, MOST_ROUNDS, left)
    }

    fn run_search_loop<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        owing: Owing,
        max_rounds: usize,
    ) -> Result<Option<Valuation>, Unanswered> {
        let mut search = Search::new(
            (&mut *engine.store, &mut self.tree, &mut self.state),
            &self.holds,
            (self.budget.clone(), owing, self.deciding, max_rounds),
            self.guard,
            Computed::new(computes),
        );
        let mut lower_aborted = false;
        let model = loop {
            if self.budget.spent() {
                break Err(Unknown::limit(Limit::Search).into());
            }
            let tried: Vec<Lit> = self.assume.iter().chain(&self.kept).copied().collect();
            let next = match search.run(&mut self.sat, (&tried, &self.kept)) {
                Err(why) => break Err(why),
                Ok(Run::Model(model)) => break Ok(Some(model)),
                Ok(Run::NoModel) => break Ok(None),
                Ok(Run::Unkept) => {
                    self.kept.clear();
                    Ok(())
                }
                Ok(Run::Facts(facts)) => {
                    let res = search.state(&mut self.sat, facts).map(|k| self.kept = k);
                    if res.is_err() {
                        lower_aborted = true;
                    }
                    res
                }
                Ok(Run::Last(facts, why)) => {
                    let res = search.state(&mut self.sat, facts);
                    lower_aborted = res.is_err();
                    break Err(res.err().unwrap_or(why));
                }
                Ok(Run::Woken(woken)) => {
                    let res = search.enter(&mut self.sat, woken);
                    if res.is_err() {
                        lower_aborted = true;
                    }
                    res
                }
                Ok(Run::Needed(needed)) => {
                    let res = search.define(&mut self.sat, needed).map(|k| self.kept = k);
                    if res.is_err() {
                        lower_aborted = true;
                    }
                    res
                }
            };
            if let Err(why) = next {
                break Err(why);
            }
        };
        drop(search);
        if lower_aborted {
            self.lower_aborted = true;
        }
        model
    }

    fn run_phase<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computing,
        owing: Owing,
        max_rounds: usize,
        budget_start: u64,
    ) -> Result<Answer<Valuation>, Unanswered> {
        let started = engine.store.profiling.then(std::time::Instant::now);
        let prior_lower_work = std::mem::take(&mut self.pending_lower_work);
        let goal_before = self.budget.remaining();
        let rounds_before = self.state.rounds;
        let eq_before = self.state.equality_work;
        let ar_before = self.state.arith_work;
        let df_before = self.state.differences_work;
        let ins_before = self.state.instances_work;
        let pf_before = self.state.proof_work;
        let runs_before = self.state.sat_runs;
        let conf_before = self.state.theory_conflicts;
        let woke_before = self.state.woken_parts;
        let model = self.run_search_loop(engine, computes, owing, max_rounds);
        let rounds_delta = self.state.rounds.saturating_sub(rounds_before);
        let phase_spent = goal_before.saturating_sub(self.budget.remaining());
        let total_spent = phase_spent.saturating_add(prior_lower_work);
        let stats_budget_start = budget_start.saturating_add(prior_lower_work);
        if model.is_err() {
            engine.store.halted = Some(build_trace(
                engine.store,
                &self.tree,
                &TraceDelta {
                    owing,
                    givens: self.givens.len(),
                    budget_start: stats_budget_start,
                    work_spent: total_spent,
                    rounds: rounds_delta,
                    equality_work: self.state.equality_work.saturating_sub(eq_before),
                    arith_work: self.state.arith_work.saturating_sub(ar_before),
                    differences_work: self.state.differences_work.saturating_sub(df_before),
                    instances_work: self.state.instances_work.saturating_sub(ins_before),
                    proof_work: self.state.proof_work.saturating_sub(pf_before),
                    sat_runs: self.state.sat_runs.saturating_sub(runs_before),
                    theory_conflicts: self.state.theory_conflicts.saturating_sub(conf_before),
                    woken_parts: self.state.woken_parts.saturating_sub(woke_before),
                    give_ups: self.state.give_ups,
                },
            ));
        } else {
            engine.store.halted = None;
        }
        if let (Some(started), Some(stats)) =
            (started, self.tree.stats.replace(SearchStats::default()))
        {
            let finished = finish_stats(
                engine.store,
                &self.tree,
                stats,
                &StatsSummary {
                    owing,
                    started,
                    budget_start: stats_budget_start,
                    budget_end: stats_budget_start.saturating_sub(total_spent),
                    rounds: rounds_delta,
                },
                &model,
            );
            engine.store.searches.push(finished);
        }
        let model = model?;
        if let Some(model) = model {
            return Ok(Answer::Refuted(model));
        }
        let used = |at: &usize| self.sat.unsat_core_contains_var(self.given_lits[*at].var());
        Ok(Answer::Proved(
            (0..self.given_lits.len()).filter(used).collect(),
        ))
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
        Self {
            owing,
            givens,
            budget_start,
            work_spent,
            rounds,
            equality_work: state.equality_work,
            arith_work: state.arith_work,
            differences_work: state.differences_work,
            instances_work: state.instances_work,
            proof_work: state.proof_work,
            sat_runs: state.sat_runs,
            theory_conflicts: state.theory_conflicts,
            woken_parts: state.woken_parts,
            give_ups: state.give_ups,
        }
    }
}

fn build_trace<K: Clone + Eq + Hash>(
    store: &Store<K>,
    tree: &QuestionTree,
    delta: &TraceDelta,
) -> SearchTrace {
    let mut everys = 0u32;
    let mut foralls = 0u32;
    let mut ites = 0u32;
    for &id in tree.lits.keys() {
        match store.get(id).node {
            Node::Every(_) => everys = everys.saturating_add(1),
            Node::Forall(_) => foralls = foralls.saturating_add(1),
            _ => {}
        }
    }
    for &id in &tree.atoms {
        if matches!(store.get(id).node, Node::Ite(_)) {
            ites = ites.saturating_add(1);
        }
    }
    SearchTrace {
        owing: match delta.owing {
            Owing::Read => "read",
            Owing::Every => "every",
            Owing::All => "all",
        },
        budget_start: delta.budget_start,
        work_spent: delta.work_spent,
        equality_work: delta.equality_work,
        arith_work: delta.arith_work,
        differences_work: delta.differences_work,
        instances_work: delta.instances_work,
        proof_work: delta.proof_work,
        sat_runs: delta.sat_runs,
        rounds: u32::try_from(delta.rounds).unwrap_or(u32::MAX),
        theory_conflicts: delta.theory_conflicts,
        woken_parts: delta.woken_parts,
        held_entered: u32::try_from(tree.entered.len()).unwrap_or(u32::MAX),
        give_ups: u32::try_from(delta.give_ups).unwrap_or(u32::MAX),
        givens: delta.givens,
        lits_created: u32::try_from(tree.lits.len()).unwrap_or(u32::MAX),
        everys,
        foralls,
        ites,
    }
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
    stats.owing = match summary.owing {
        Owing::Read => "read",
        Owing::Every => "every",
        Owing::All => "all",
    };
    stats.outcome = match model {
        Ok(Some(_)) => "model".to_owned(),
        Ok(None) => "proved".to_owned(),
        Err(why) => format!("{why:?}"),
    };
    stats.elapsed_us = u64::try_from(summary.started.elapsed().as_micros()).unwrap_or(u64::MAX);
    stats.budget_start = summary.budget_start;
    stats.work_spent = summary.budget_start.saturating_sub(summary.budget_end);
    stats.rounds = u32::try_from(summary.rounds).unwrap_or(u32::MAX);
    stats.held_entered = u32::try_from(tree.entered.len()).unwrap_or(u32::MAX);
    stats.lits_created = u32::try_from(tree.lits.len()).unwrap_or(u32::MAX);
    stats.atoms = u32::try_from(tree.atoms.len()).unwrap_or(u32::MAX);
    for &id in tree.lits.keys() {
        match store.get(id).node {
            Node::Every(_) => stats.everys = stats.everys.saturating_add(1),
            Node::Forall(_) => stats.foralls = stats.foralls.saturating_add(1),
            _ => {}
        }
    }
    for &id in &tree.atoms {
        if matches!(store.get(id).node, Node::Ite(_)) {
            stats.ites = stats.ites.saturating_add(1);
        }
    }
    stats
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::{Cell, RefCell};

    use crate::answer::{Answer, Unanswered};
    use crate::axiom::Axiom;
    use crate::build::Caller;
    use crate::model::{Owing, Valuation};
    use crate::store::term::StoreMark;
    use crate::theory::DEFAULT_BUDGET;
    use crate::{Data, Engine, Sort};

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
        STATED.with(|kept| kept.borrow_mut().extend_from_slice(facts));
    }

    /// Keeps the search that ended so.
    pub(crate) fn searched(
        owing: Owing,
        store: StoreMark,
        ended: &Result<Option<Valuation>, Unanswered>,
    ) {
        let ended = match ended {
            Ok(Some(_)) => "refuted".to_owned(),
            Ok(None) => "proved".to_owned(),
            Err(why) => format!("{why:?}"),
        };
        let stated = STATED.with(RefCell::take);
        let one = Searched {
            owing,
            stated,
            store,
            ended,
        };
        SEARCHES.with(|all| all.borrow_mut().push(one));
    }

    #[test]
    fn a_question_out_of_rounds_goes_on_from_what_its_last_round_stated() {
        Engine::<u8>::with(|e, _| {
            let records = e.opaque_sort();
            let family = e.family();
            let field = e.function(family, &[Sort::from(records)], Sort::INT);
            e.data(records, &Data::Record(vec![field])).unwrap();
            let [a, b] = [0, 1].map(|key| e.var(records, key));
            let [of_a, of_b] = [a, b].map(|one| e.apply(field, &[one.into()]).unwrap());
            let (given, goal) = (e.same(of_a, of_b).unwrap(), e.same(a, b).unwrap());
            let mut question = (e.open_question(&[given.id()], goal.id(), DEFAULT_BUDGET)).unwrap();
            // That two records of equal fields are one is stated once.
            let ended = question.run_phase(e, &mut Caller(&mut ()), Owing::Read, 0, DEFAULT_BUDGET);
            assert!(matches!(ended, Err(Unanswered::Withheld(_))), "{ended:?}");
            question.owe(Owing::Every);
            let ended = question.check_budgeted(e, &mut Caller(&mut ()), None);
            assert!(matches!(ended, Ok(Answer::Proved(_))), "{ended:?}");
        });
    }
}
