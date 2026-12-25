//! Linear arithmetic over ints and rationals. Each leaf is a limit on a
//! variable of the simplex: on a term's own, or on the one that is the sum
//! the leaf's bound reads. The simplex decides the limits said at every
//! step over the rationals. Of a full assignment the rationals meet, a row
//! that no ints meet is a conflict, and a variable that takes only ints and
//! has none is branched on: the theory states that it is at most the int
//! below or at least the int above, and the search decides which.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

use fair_base::OutOfRange;
use fair_lang_base::Rational;

use crate::answer::{Checked, Defect, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, Factors};
use crate::linear::{ArithVar, Form, Linear, Sides};
use crate::model::{Eval, Reader, Valuation};
use crate::proof::{Hyp, Pinned, Proof, Whole};
use crate::simplex::{Col, Delta, Divided, Side, Simplex};
use crate::store::head::{SeqHead, SeqOp, Symbol};
use crate::store::node::Node;
use crate::store::sort::held::Sort;
use crate::store::sort::{RatS, TermId};
use crate::store::term::Store;
use crate::store::value::Value;
use crate::theory::{
    Consistency, Enters, Levels, Lit, Reads, Refines, Splits, Steps, Theory, TheoryLeaf, Told, Var,
};

/// A leaf as the simplex takes it: the variable, and the limit on it where
/// the leaf fails and where it holds.
#[derive(Clone, Copy)]
struct Watched {
    col: Col,
    fails: Delta,
    holds: Delta,
}

/// The most branches one dive for ints takes.
const MOST_DIVE: u32 = 48;

/// What a limit of the simplex was taken for.
#[derive(Clone, Copy)]
enum Why {
    /// A leaf the search said.
    Said(Lit),
    /// One side of the branch of a dive this many branches in.
    Branch(usize),
}

impl Why {
    fn hyp(self) -> Hyp {
        todo!()
    }
}

/// The proof of the limits the simplex named, times their multipliers.
fn bounds(named: Vec<(Why, Rational)>) -> Proof {
    todo!()
}

/// What a dive for ints finds.
enum Dived {
    /// Ints that meet every limit, which the simplex now holds.
    Whole,
    /// No ints meet the limits, as the proof shows.
    Fails(Proof),
    /// The branches ran out.
    Out,
}

/// Why the limits said at the current level were not all taken.
#[derive(Clone)]
enum Stuck {
    /// The leaves' limits cross.
    Crossed(Proof),
    /// A number left the range.
    Range,
}

/// The theory of linear bounds.
#[derive(Default)]
pub(crate) struct Arith {
    simplex: Simplex<Why>,
    /// The variable of each term a bound reads.
    cols: BTreeMap<ArithVar, Col>,
    /// The variable of each sum of two or more that a bound limits.
    sums: HashMap<Form<ArithVar>, Col>,
    /// The form over terms each variable of the simplex stands for.
    forms: Vec<Form<ArithVar>>,
    watched: HashMap<Var, Watched>,
    said: Levels<Lit>,
    stuck: Levels<Stuck>,
    /// The values the last full assignment was met with.
    found: BTreeMap<ArithVar, Rational>,
    /// Collection sizes and sequence lengths kept small in models.
    measures: HashSet<TermId>,
    /// How many branches on an int the question took.
    branches: usize,
}

/// The most branches on an int one question takes.
const MOST_BRANCHES: usize = 512;

impl TheoryLeaf for Sides {
    type Of = Arith;
}

impl Arith {
    fn col(&mut self, v: ArithVar) -> Col {
        todo!()
    }

    /// What the simplex finds of the limits said, over the rationals.
    fn rationals(&mut self) -> Checked<Option<Proof>> {
        todo!()
    }

    /// The proof that a row over ints has none.
    fn divided(&self, divided: Divided<Why>) -> Proof {
        todo!()
    }

    /// Takes one side of a branch `depth` branches in, dives under it, and
    /// forgets it.
    fn side(
        &mut self,
        col: Col,
        (side, at): (Side, i128),
        depth: usize,
        left: &mut u32,
    ) -> Checked<Dived> {
        todo!()
    }

    /// Looks for ints that meet the limits the rationals meet, `depth`
    /// branches in: by each row over ints, by moving free variables, and
    /// then by branching on a variable that takes only ints and has none,
    /// both sides in turn, within the branches left.
    fn dive(&mut self, depth: usize, left: &mut u32) -> Checked<Dived> {
        todo!()
    }

    /// What is found of a full assignment: the rationals, then the ints by
    /// a dive. Where the dive runs out the assignment stands undecided,
    /// and the search is asked to branch.
    fn ints(&mut self) -> Checked<Option<Proof>> {
        todo!()
    }

    fn found(&self, found: Checked<Option<Proof>>) -> Consistency {
        todo!()
    }
}

impl Enters for Arith {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

impl Theory for Arith {
    type TheoryLeaf = Sides;

    fn watch(&mut self, atom: Var, leaf: Sides) -> Checked<()> {
        todo!()
    }
}

impl Told for Arith {
    fn assert(&mut self, leaf: Lit) {
        todo!()
    }

    fn push(&mut self) {
        todo!()
    }

    fn pop(&mut self, levels: usize) {
        todo!()
    }
}

/// Arithmetic decides its bounds over the rationals at every step, and
/// over the ints of a full assignment.
impl Steps for Arith {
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

impl Splits for Arith {
    /// Each int is at most the int below the variable's value or at least
    /// the int above, so the fact holds in every model.
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        todo!()
    }
}

/// Arithmetic values a numeric term: a sum by its terms' values, and any
/// other by the value the last full assignment was met with.
impl Reads for Arith {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

impl Arith {
    /// The value the last full assignment was met with, or `None` where no
    /// bound reads the variable.
    pub(crate) fn value(&self, of: ArithVar) -> Option<Rational> {
        todo!()
    }
}

/// Arithmetic reads a product of two unknowns as one more unknown. Against
/// a model that gives it another number than its factors' product, it
/// states the product at the model's value of one factor, which is linear.
impl Refines for Arith {
    type Differs = Factors;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::NONLINEAR);

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Factors>, Unanswered> {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Factors,
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}
