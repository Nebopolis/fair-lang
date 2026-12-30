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

/// The values a question's models may read for each unit of its work, each term they are
/// asked the value of counted as one.
const VALUES_A_UNIT: u64 = 4;

/// What a question's search has left.
#[derive(Clone, Copy)]
struct Left {
    /// The work of the question.
    goal: u64,
    /// The work of the step under way.
    step: u64,
    /// The values its models may still read.
    values: u64,
    /// The values the models of the step under way may still read.
    step_values: u64,
}

/// The work a question's search has left, which it stops without. The values
/// its models read have a limit of their own, so how long they are changes no
/// search that stays inside it.
#[derive(Clone)]
pub(crate) struct Budget(Rc<Cell<Left>>);

impl Budget {
    /// The work of one question.
    pub(crate) fn full() -> Budget {
        Budget::with_limit(DEFAULT_BUDGET)
    }

    /// The part `1 / of` of the work of one question.
    pub(crate) fn part(of: u64) -> Budget {
        Budget::with_limit(DEFAULT_BUDGET / of.max(1))
    }

    /// A budget holding `limit` work units for both the goal and the current step.
    pub(crate) fn with_limit(limit: u64) -> Budget {
        let values = limit.saturating_mul(VALUES_A_UNIT);
        Budget(Rc::new(Cell::new(Left {
            goal: limit,
            step: limit,
            values,
            step_values: values,
        })))
    }

    /// Caps the current incremental search step to at most `cap` work units,
    /// and to the values its models may read for them, bounded by what the
    /// question has left of each.
    pub(crate) fn set_step_cap(&self, cap: u64) {
        let left = self.0.get();
        let step = cap.min(left.goal);
        self.0.set(Left {
            step,
            step_values: step.saturating_mul(VALUES_A_UNIT).min(left.values),
            ..left
        });
    }

    pub(crate) fn spend(&self, work: u64) {
        let left = self.0.get();
        self.0.set(Left {
            goal: left.goal.saturating_sub(work),
            step: left.step.saturating_sub(work),
            ..left
        });
    }

    /// Counts `values` more that a model read. A step whose models have read
    /// all they may has no work left.
    pub(crate) fn read(&self, values: u64) {
        let left = self.0.get();
        let step_values = left.step_values.saturating_sub(values);
        self.0.set(Left {
            values: left.values.saturating_sub(values),
            step_values,
            ..left
        });
        if step_values == 0 {
            self.spend(left.step);
        }
    }

    pub(crate) fn spent(&self) -> bool {
        let left = self.0.get();
        left.goal == 0 || left.step == 0
    }

    pub(crate) fn goal_spent(&self) -> bool {
        self.0.get().goal == 0
    }

    pub(crate) fn remaining(&self) -> u64 {
        self.0.get().goal
    }
}

impl batsat::Callbacks for Budget {
    fn stop(&self) -> bool {
        self.spent()
    }

    fn on_new_clause(&mut self, c: &[Lit], _src: batsat::ClauseKind) {
        self.spend(u64::try_from(c.len().div_ceil(4).max(1)).unwrap_or(u64::MAX));
    }

    fn on_gc(&mut self, old_size: usize, _new_size: usize) {
        self.spend(u64::try_from(old_size.div_ceil(4).max(1)).unwrap_or(u64::MAX));
    }
}

/// A value for some leaves, read in place by each leaf's variable. Unlike
/// batsat's `IntMap`, a leaf it holds no value for reads as none.
#[derive(Debug)]
pub(crate) struct ByAtom<V>(Vec<Option<V>>);

impl<V> Default for ByAtom<V> {
    fn default() -> Self {
        ByAtom(Vec::new())
    }
}

impl<V> ByAtom<V> {
    fn at(atom: Var) -> usize {
        usize::try_from(atom.idx()).unwrap_or(usize::MAX)
    }

    pub(crate) fn get(&self, atom: Var) -> Option<&V> {
        self.0.get(Self::at(atom))?.as_ref()
    }

    pub(crate) fn contains(&self, atom: Var) -> bool {
        self.get(atom).is_some()
    }

    /// Gives the leaf the value, and gives back the one it had.
    pub(crate) fn insert(&mut self, atom: Var, value: V) -> Option<V> {
        let at = Self::at(atom);
        if self.0.len() <= at {
            self.0.resize_with(at + 1, || None);
        }
        self.0[at].replace(value)
    }

    pub(crate) fn remove(&mut self, atom: Var) -> Option<V> {
        self.0.get_mut(Self::at(atom))?.take()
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
        match self {
            Consistency::Consistent => next(),
            Consistency::Conflict(_) | Consistency::GaveUp { .. } => self,
        }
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
        Levels {
            told: Vec::new(),
            marks: Vec::new(),
        }
    }
}

impl<T> Levels<T> {
    /// Keeps `one` at the current level.
    pub(crate) fn tell(&mut self, one: T) {
        self.told.push(one);
    }

    /// Opens a level.
    pub(crate) fn open(&mut self) {
        self.marks.push(self.told.len());
    }

    /// Forgets the last `levels` levels, giving what they were told, or
    /// nothing where fewer were open.
    pub(crate) fn forget(&mut self, levels: usize) -> Option<std::vec::Drain<'_, T>> {
        let keep = self.marks.len().saturating_sub(levels);
        let mark = self.marks.get(keep).copied();
        self.marks.truncate(keep);
        Some(self.told.drain(mark?..))
    }

    /// Everything told at the levels open.
    pub(crate) fn told(&self) -> &[T] {
        &self.told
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
        Self::BINDS
    }

    /// Whether the theory states nothing against a difference, as past a bound. The
    /// model is then no answer, and what else differs is still stated.
    fn is_left(_differs: &Self::Differs) -> bool {
        false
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
        match self.0 {}
    }
}

impl<T: Theory<TheoryLeaf = NoLeaf<T>>> TheoryLeaf for NoLeaf<T> {
    type Of = T;
}

#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals)]
impl Theory for T {
    type TheoryLeaf = NoLeaf<T>;

    fn watch(&mut self, _: Var, leaf: Self::TheoryLeaf) -> Checked<()> {
        leaf.never()
    }
}

#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals)]
impl Told for T {
    fn assert(&mut self, _: Lit) {}

    fn push(&mut self) {}

    fn pop(&mut self, _: usize) {}
}

impl Enters for Differences {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn applied<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(Vec::new())
    }
}

// The collections and the data decide only against a model.
#[fair_base::alike(T in Maps, DataTheory, Sequences, Decimals, Sets)]
impl Steps for T {
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        Consistency::Consistent
    }

    fn explain(&self, _: Lit) -> Option<Proof> {
        None
    }

    fn settle(&mut self) -> Consistency {
        Consistency::Consistent
    }

    fn work(&mut self) -> u64 {
        0
    }
}

#[fair_base::alike(T in Equality, Differences, Maps, DataTheory, Sequences, Decimals, Instances, Sets)]
impl Splits for T {
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        Ok(None)
    }
}

// Gaps are decided at each step.
#[fair_base::alike(T in Equality, Differences)]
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
        Ok(Vec::new())
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Self::Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        match differs {}
    }
}

#[fair_base::alike(T in DataTheory, Instances)]
impl Reads for T {
    fn read<K: Clone + Eq + Hash>(
        &self,
        _: &Reader<'_, K>,
        _: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        None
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
    /// terms evaluate true in it, as any does where `all` do.
    fn binds(differs: &Self::Differs, all: bool) -> bool;

    /// What the question ends as where nothing else is stated and a theory left a
    /// difference: the end of the first that did.
    fn leaves(differs: &Self::Differs) -> Option<Unanswered>;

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
        Enters::leaf(self, store, t);
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        Enters::applied(self, store, t);
    }

    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        out: &mut Vec<Axiom>,
    ) -> Checked<()> {
        out.extend(Enters::axioms(self, store)?);
        Ok(())
    }

    fn assert(&mut self, said: Lit) {
        Told::assert(self, said);
    }

    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        Steps::step(self, implied)
    }

    fn explain(&self, leaf: Lit) -> Option<Proof> {
        Steps::explain(self, leaf)
    }

    fn settle(&mut self) -> Consistency {
        Steps::settle(self)
    }

    fn push(&mut self) {
        Told::push(self);
    }

    fn pop(&mut self, levels: usize) {
        Told::pop(self, levels);
    }

    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        Splits::split(self, store)
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<T::Differs>, Unanswered> {
        Refines::differs(self, store, held, model)
    }

    fn binds(differs: &Vec<T::Differs>, all: bool) -> bool {
        let binds = |one: &T::Differs| (all && !T::is_left(one)) || T::is_binding(one);
        differs.iter().any(binds)
    }

    fn leaves(differs: &Vec<T::Differs>) -> Option<Unanswered> {
        differs.iter().any(T::is_left).then_some(T::ENDS)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Vec<T::Differs>,
        out: &mut Refined,
    ) -> Result<(), Unanswered> {
        let before = out.facts.len();
        for one in differs {
            out.facts.extend(Refines::lemmas(self, store, one)?);
        }
        if out.facts.len() > before {
            out.ends.get_or_insert(T::ENDS);
        }
        Ok(())
    }

    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        Reads::read(self, held, t)
    }
}

impl<A: TheorySet, B: TheorySet> TheorySet for (A, B) {
    type Differs = (A::Differs, B::Differs);

    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        self.0.leaf(store, t);
        self.1.leaf(store, t);
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        self.0.applied(store, t);
        self.1.applied(store, t);
    }

    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        out: &mut Vec<Axiom>,
    ) -> Checked<()> {
        self.0.axioms(store, out)?;
        self.1.axioms(store, out)
    }

    fn assert(&mut self, said: Lit) {
        self.0.assert(said);
        self.1.assert(said);
    }

    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        self.0.step(implied).then(|| self.1.step(implied))
    }

    fn explain(&self, leaf: Lit) -> Option<Proof> {
        self.0.explain(leaf).or_else(|| self.1.explain(leaf))
    }

    fn settle(&mut self) -> Consistency {
        self.0.settle().then(|| self.1.settle())
    }

    fn push(&mut self) {
        self.0.push();
        self.1.push();
    }

    fn pop(&mut self, levels: usize) {
        self.0.pop(levels);
        self.1.pop(levels);
    }

    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        match self.0.split(store)? {
            Some(fact) => Ok(Some(fact)),
            None => self.1.split(store),
        }
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Self::Differs, Unanswered> {
        Ok((
            self.0.differs(store, held, model)?,
            self.1.differs(store, held, model)?,
        ))
    }

    fn binds((first, second): &Self::Differs, all: bool) -> bool {
        A::binds(first, all) || B::binds(second, all)
    }

    fn leaves((first, second): &Self::Differs) -> Option<Unanswered> {
        A::leaves(first).or_else(|| B::leaves(second))
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        (first, second): Self::Differs,
        out: &mut Refined,
    ) -> Result<(), Unanswered> {
        self.0.lemmas(store, first, out)?;
        self.1.lemmas(store, second, out)
    }

    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        self.0.read(held, t).or_else(|| self.1.read(held, t))
    }
}

#[cfg(test)]
mod tests {
    use super::{Budget, VALUES_A_UNIT};

    #[test]
    fn a_step_reads_its_share_and_leaves_the_next_steps_theirs() {
        let budget = Budget::with_limit(100);
        budget.set_step_cap(25);
        budget.read(25 * VALUES_A_UNIT - 1);
        assert!(!budget.spent());
        budget.read(1);
        assert!(budget.spent());
        assert_eq!(budget.remaining(), 75);
        budget.set_step_cap(75);
        budget.read(75 * VALUES_A_UNIT - 1);
        assert!(!budget.spent());
        budget.read(1);
        assert!(budget.goal_spent());
    }
}
