//! The theories behind the boolean search: what one theory is, the parts
//! each implements whole, and how a set of them acts as one.

use std::cell::Cell;
use std::hash::Hash;
use std::rc::Rc;

pub(crate) use batsat::{Lit, Var};

use crate::answer::{Checked, Defect, Unanswered};
use crate::axiom::Axiom;
use crate::data::DataTheory;
use crate::decimal::Decimals;
use crate::difference::Differences;
use crate::equal::Equality;
use crate::laws::Instances;
use crate::maps::Maps;
use crate::model::{Reader, Valuation};
use crate::proof::Proof;
use crate::sequences::Sequences;
use crate::sets::Sets;
use crate::store::sort::TermId;
use crate::store::term::Store;
use crate::store::value::Value;

/// The most work the search of one question has the theories do, past
/// which it stops. A unit is one node, leaf or coefficient a theory read.
pub const DEFAULT_BUDGET: u64 = 20_000_000;

/// The work a question's search has left: `(goal_remaining, step_remaining)`.
/// The search's adapter spends both and the search stops when either reaches zero.
#[derive(Clone)]
pub(crate) struct Budget(Rc<Cell<(u64, u64)>>);

impl Budget {
    /// The work of one question.
    pub(crate) fn full() -> Budget {
        todo!()
    }

    /// The part `1 / of` of the work of one question.
    pub(crate) fn part(of: u64) -> Budget {
        todo!()
    }

    /// A budget holding `limit` work units for both the goal and the current step.
    pub(crate) fn with_limit(limit: u64) -> Budget {
        todo!()
    }

    /// Caps the current incremental search step to at most `cap` work units,
    /// bounded by the remaining goal budget.
    pub(crate) fn set_step_cap(&self, cap: u64) {
        todo!()
    }

    pub(crate) fn spend(&self, work: u64) {
        todo!()
    }

    pub(crate) fn spent(&self) -> bool {
        todo!()
    }

    pub(crate) fn goal_spent(&self) -> bool {
        todo!()
    }

    pub(crate) fn remaining(&self) -> u64 {
        todo!()
    }
}

impl batsat::Callbacks for Budget {
    fn stop(&self) -> bool {
        todo!()
    }

    fn on_new_clause(&mut self, c: &[Lit], _src: batsat::ClauseKind) {
        todo!()
    }

    fn on_gc(&mut self, old_size: usize, _new_size: usize) {
        todo!()
    }
}

/// A value for some leaves, read in place by each leaf's variable. Unlike
/// batsat's `IntMap`, a leaf it holds no value for reads as none.
#[derive(Debug)]
pub(crate) struct ByAtom<V>(Vec<Option<V>>);

impl<V> Default for ByAtom<V> {
    fn default() -> Self {
        todo!()
    }
}

impl<V> ByAtom<V> {
    fn at(atom: Var) -> usize {
        todo!()
    }

    pub(crate) fn get(&self, atom: Var) -> Option<&V> {
        todo!()
    }

    pub(crate) fn contains(&self, atom: Var) -> bool {
        todo!()
    }

    /// Gives the leaf the value, and gives back the one it had.
    pub(crate) fn insert(&mut self, atom: Var, value: V) -> Option<V> {
        todo!()
    }

    pub(crate) fn remove(&mut self, atom: Var) -> Option<V> {
        todo!()
    }
}

/// What a theory finds of the leaves said to it.
pub(crate) enum Consistency {
    /// They can hold together.
    Consistent,
    /// The leaves the proof names cannot all hold.
    Conflict(Proof),
    /// It did not decide whether `over` can hold together.
    GaveUp { why: Unanswered, over: Vec<Lit> },
}

impl Consistency {
    /// The pair's answer: this one where it is not consistent, else what
    /// `next` gives.
    pub(crate) fn then(self, next: impl FnOnce() -> Consistency) -> Consistency {
        todo!()
    }
}

/// A theory: it owns the leaves of the tree that state what it knows.
pub(crate) trait Theory: Sized {
    /// What a leaf of this theory states.
    type TheoryLeaf: TheoryLeaf<Of = Self>;

    /// Takes the meaning of a leaf of this theory.
    fn watch(&mut self, atom: Var, leaf: Self::TheoryLeaf) -> Checked<()>;
}

/// What a leaf states. Its type names the one theory that takes it, so a
/// leaf is routed by its type and a leaf of a theory that is not
/// registered does not compile.
pub(crate) trait TheoryLeaf: Sized {
    /// The theory that owns the leaf.
    type Of: Theory<TheoryLeaf = Self>;
}

/// The registered theories hold the theory `T`.
pub(crate) trait HoldsTheory<T: Theory> {
    fn theory(&self) -> &T;
    fn theory_mut(&mut self) -> &mut T;
}

/// A theory that is told the truth of its leaves level by level, and
/// forgets levels.
pub(crate) trait Told: Theory {
    /// Takes a leaf's truth at the current level. A leaf of another theory
    /// is ignored.
    fn assert(&mut self, said: Lit);

    /// Opens a level.
    fn push(&mut self);

    /// Forgets what the last `levels` levels were told.
    fn pop(&mut self, levels: usize);
}

/// What a theory was told, in order, by the level it was told at.
pub(crate) struct Levels<T> {
    told: Vec<T>,
    marks: Vec<usize>,
}

impl<T> Default for Levels<T> {
    fn default() -> Self {
        todo!()
    }
}

impl<T> Levels<T> {
    /// Keeps `one` at the current level.
    pub(crate) fn tell(&mut self, one: T) {
        todo!()
    }

    /// Opens a level.
    pub(crate) fn open(&mut self) {
        todo!()
    }

    /// Forgets the last `levels` levels, giving what they were told, or
    /// nothing where fewer were open.
    pub(crate) fn forget(&mut self, levels: usize) -> Option<std::vec::Drain<'_, T>> {
        todo!()
    }

    /// Everything told at the levels open.
    pub(crate) fn told(&self) -> &[T] {
        todo!()
    }
}

/// What a theory finds as the search goes. One that says nothing decides
/// only against a model.
pub(crate) trait Steps: Told {
    /// Whether every leaf said can hold together, as far as the theory
    /// decides at each step of a search, with the leaves it implies.
    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency;

    /// The proof that refutes the leaf the theory implied said the other
    /// way, while the leaf it was implied with stand.
    fn explain(&self, leaf: Lit) -> Option<Proof>;

    /// Whether every leaf said can hold together, of a full assignment.
    fn settle(&mut self) -> Consistency;

    /// The work done since this was last asked, in units of the search's
    /// budget.
    fn work(&mut self) -> u64;
}

/// A theory that decides a full assignment only once the search has
/// decided one more fact, valid in every model, that it states. One that
/// states none splits nothing.
pub(crate) trait Splits: Told {
    /// The fact, where the leaves said are not yet decided.
    ///
    /// # Errors
    /// The theory stated as many facts as one question may take, or a
    /// number left the range.
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered>;
}

/// A theory decided against a model: it names where the model's evaluation
/// differs from what it was told, and states a fact, valid in every model,
/// that rules the difference out. One that names none refines nothing.
pub(crate) trait Refines: Told {
    /// One difference.
    type Differs;

    /// What a question ends as where this theory still stated facts after
    /// the last round it may take.
    const ENDS: Unanswered;

    /// Whether a difference rules the model out even where the question's
    /// terms evaluate true in it, as a value the model holds that is not
    /// one of the theory does.
    const BINDS: bool = false;

    /// Whether a specific difference item binds the model out even if the
    /// question's terms evaluate true. Defaults to [`Self::BINDS`].
    fn is_binding(_differs: &Self::Differs) -> bool {
        todo!()
    }

    /// Where the model's evaluation differs from what was told.
    ///
    /// # Errors
    /// A term did not evaluate.
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Self::Differs>, Unanswered>;

    /// The facts that rule the difference out.
    ///
    /// # Errors
    /// A fact could not be built.
    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Self::Differs,
    ) -> Result<Vec<Axiom>, Unanswered>;
}

/// A theory that gives a term of the question its value in the model of
/// a full assignment. One that values none leaves each to the theories
/// after it, and in the end to the search.
pub(crate) trait Reads: Theory {
    /// The term's value, where this theory holds one for it.
    ///
    /// # Errors
    /// The theory's value is no value of the term's sort.
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>>;
}

/// A theory told of the terms that enter the tree beyond its own leaves,
/// which states facts of them. One that reads none is told nothing.
pub(crate) trait Enters: Theory {
    /// Takes a bool term that entered the tree as a leaf of another theory.
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId);

    /// Takes an application that entered equality.
    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId);

    /// The facts that hold of the terms that entered since it was last
    /// asked. Stating them may bring more terms into the tree.
    ///
    /// # Errors
    /// A number left the range.
    fn axioms<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>) -> Checked<Vec<Axiom>>;
}

/// The leaf of a theory with no leaf of its own: there is none.
pub(crate) struct NoLeaf<T>(std::convert::Infallible, std::marker::PhantomData<T>);

impl<T> NoLeaf<T> {
    pub(crate) fn never<R>(self) -> R {
        todo!()
    }
}

impl<T: Theory<TheoryLeaf = NoLeaf<T>>> TheoryLeaf for NoLeaf<T> {
    type Of = T;
}

#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals)]
impl Theory for T {
    type TheoryLeaf = NoLeaf<T>;

    fn watch(&mut self, _: Var, leaf: Self::TheoryLeaf) -> Checked<()> {
        todo!()
    }
}

#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals)]
impl Told for T {
    fn assert(&mut self, _: Lit) {
        todo!()
    }

    fn push(&mut self) {
        todo!()
    }

    fn pop(&mut self, _: usize) {
        todo!()
    }
}

impl Enters for Differences {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

// The collections and the data decide only against a model.
#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals, Sets)]
impl Steps for T {
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    fn explain(&self, _: Lit) -> Option<Proof> {
        todo!()
    }

    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn work(&mut self) -> u64 {
        todo!()
    }
}

#[fair_base::alike(T in Equality, Differences, Maps, DataTheory, Sequences, Decimals, Instances, Sets)]
impl Splits for T {
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        todo!()
    }
}

// Laws are decided by their instances alone, and gaps at each step.
#[fair_base::alike(T in Equality, Differences, Instances)]
impl Refines for T {
    type Differs = std::convert::Infallible;

    // It states no fact, so no question ends by it.
    const ENDS: Unanswered = Unanswered::Faulted(Defect::UNCONFIRMED);

    fn differs<K: Clone + Eq + Hash>(
        &self,
        _: &Store<K>,
        _: &Reader<'_, K>,
        _: &Valuation,
    ) -> Result<Vec<Self::Differs>, Unanswered> {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Self::Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}

#[fair_base::alike(T in DataTheory, Instances)]
impl Reads for T {
    fn read<K: Clone + Eq + Hash>(
        &self,
        _: &Reader<'_, K>,
        _: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

/// A theory whole: its leaves, the terms it is told of, what it finds at
/// each step of the search, its splits, its refinement against a model,
/// and the values it reads.
pub(crate) trait Whole: Enters + Steps + Splits + Refines + Reads {}

impl<T: Enters + Steps + Splits + Refines + Reads> Whole for T {}

/// What the theories state against a model that is none, and what a
/// question ends as where they still state facts after the last round.
#[derive(Default)]
pub(crate) struct Refined {
    pub(crate) facts: Vec<Axiom>,
    /// The end of the first theory, in the set's order, that stated a fact.
    pub(crate) ends: Option<Unanswered>,
}

/// The theories acting as one in the search. A theory is a set, and a
/// pair of sets is a set, asked in its order.
pub(crate) trait TheorySet {
    /// Where a model differs from what each theory was told.
    type Differs;

    /// Tells each theory of a bool term that entered the tree as a leaf.
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId);

    /// Tells each theory of an application that entered equality.
    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId);

    /// The facts each theory holds of the terms that entered.
    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        out: &mut Vec<Axiom>,
    ) -> Checked<()>;

    fn assert(&mut self, said: Lit);

    /// What the theories find at a step of the search, with what they
    /// imply.
    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency;

    /// The proof of a leaf a theory implied, from the theory that did.
    fn explain(&self, leaf: Lit) -> Option<Proof>;

    /// What every theory finds of a full assignment.
    fn settle(&mut self) -> Consistency;

    fn push(&mut self);

    fn pop(&mut self, levels: usize);

    /// The first fact a theory splits on.
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered>;

    /// Where the model differs from what each theory was told.
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Self::Differs, Unanswered>;

    /// Whether a difference rules the model out even where the question's
    /// terms evaluate true in it.
    fn binds(differs: &Self::Differs) -> bool;

    /// The facts each theory states against its differences.
    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Self::Differs,
        out: &mut Refined,
    ) -> Result<(), Unanswered>;

    /// The term's value from the first theory that holds one for it.
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>>;
}

impl<T: Whole> TheorySet for T {
    type Differs = Vec<T::Differs>;

    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        out: &mut Vec<Axiom>,
    ) -> Checked<()> {
        todo!()
    }

    fn assert(&mut self, said: Lit) {
        todo!()
    }

    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    fn explain(&self, leaf: Lit) -> Option<Proof> {
        todo!()
    }

    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn push(&mut self) {
        todo!()
    }

    fn pop(&mut self, levels: usize) {
        todo!()
    }

    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        todo!()
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<T::Differs>, Unanswered> {
        todo!()
    }

    fn binds(differs: &Vec<T::Differs>) -> bool {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Vec<T::Differs>,
        out: &mut Refined,
    ) -> Result<(), Unanswered> {
        todo!()
    }

    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

impl<A: TheorySet, B: TheorySet> TheorySet for (A, B) {
    type Differs = (A::Differs, B::Differs);

    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        out: &mut Vec<Axiom>,
    ) -> Checked<()> {
        todo!()
    }

    fn assert(&mut self, said: Lit) {
        todo!()
    }

    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    fn explain(&self, leaf: Lit) -> Option<Proof> {
        todo!()
    }

    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn push(&mut self) {
        todo!()
    }

    fn pop(&mut self, levels: usize) {
        todo!()
    }

    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        todo!()
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Self::Differs, Unanswered> {
        todo!()
    }

    fn binds((first, second): &Self::Differs) -> bool {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        (first, second): Self::Differs,
        out: &mut Refined,
    ) -> Result<(), Unanswered> {
        todo!()
    }

    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}
