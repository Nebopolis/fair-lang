//! Difference logic over time points. Each leaf is a gap between two time
//! points, `later − earlier ≤ most`, in whole units of time. The theory
//! keeps a value for each time point that meets every gap said, and moves
//! those values at each step to meet a gap newly said. A move that comes
//! back to the gap's earlier point closes a cycle of gaps whose sum is
//! below 0, which no values meet: the cycle is the conflict, and its proof
//! is its gaps each taken once. The search decides a disjunction of gaps,
//! such as one point before or after another.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use fair_base::OutOfRange;
use fair_lang_base::Rational;

use crate::answer::{Checked, Unanswered};
use crate::linear::{ArithVar, Compared, Form, LinearBound, Polarity};
use crate::model::Reader;
use crate::proof::{Hyp, Proof};
use crate::store::sort::{TermId, held};
use crate::store::value::Value;
use crate::theory::{
    ByAtom, Consistency, Levels, Lit, Reads, Steps, Theory, TheoryLeaf, Told, Var,
};

/// `later − earlier ≤ most`: `later` comes at most `most` after `earlier`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Gap {
    earlier: TermId,
    later: TermId,
    most: i128,
}

impl Gap {
    /// The gap that holds exactly where this one fails, over whole units:
    /// `earlier − later ≤ −most − 1`.
    pub(crate) fn negated(self) -> Checked<Gap> {
        todo!()
    }

    /// The bound the proof check reads it as, over its points as variables
    /// of their own sort (`ArithVar::of`), which takes no integer step: a
    /// cycle sums exactly with each gap at 1.
    pub(crate) fn bound(self) -> Checked<LinearBound> {
        todo!()
    }

    /// Its earlier and its later point, the terms it is built from.
    pub(crate) fn points(self) -> [TermId; 2] {
        todo!()
    }

    /// This gap's bound between other points, as a leaf or its negation, or
    /// its truth where the two are one.
    pub(crate) fn over(
        self,
        earlier: TermId,
        later: TermId,
    ) -> Checked<Compared<(Gaps, Polarity)>> {
        todo!()
    }

    /// Whether it holds where each point has the value `at` gives.
    pub(crate) fn holds(self, at: impl Fn(TermId) -> Checked<Rational>) -> Checked<bool> {
        todo!()
    }
}

/// A leaf of difference logic: the gap whose earlier point is the first in
/// the store's order, and the gap that holds where it fails, negated once
/// where the leaf is built, since negating can leave the range.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Gaps {
    holds: Gap,
    fails: Gap,
}

impl Gaps {
    /// The gap a literal states when it has the truth `holds`: this leaf's
    /// gap where it holds, else the one that holds where it fails.
    pub(crate) fn said(&self, holds: bool) -> Gap {
        todo!()
    }

    /// `later − earlier ≤ most`, as a leaf or the negation of one, or its
    /// truth where the two points are one.
    pub(crate) fn of(
        earlier: TermId,
        later: TermId,
        most: i128,
    ) -> Checked<Compared<(Gaps, Polarity)>> {
        todo!()
    }
}

/// A gap said, with the leaf that said it.
type Edge = (Gap, Lit);

/// The theory of gaps between time points.
#[derive(Default)]
pub(crate) struct Differences {
    /// Each leaf's gaps, by its variable.
    leaves: ByAtom<Gaps>,
    /// The gaps said at the levels open, each with the leaf it was said by.
    said: Levels<(Gap, Lit)>,
    /// How many of the gaps said the values below were moved to meet.
    met: usize,
    /// The gaps met, by the point each comes from, in the order said.
    graph: HashMap<TermId, Vec<Edge>>,
    /// A value of each time point a gap said reads, which meets every gap
    /// said up to `met`.
    values: HashMap<TermId, i128>,
    /// The work done since the search last asked.
    work: u64,
}

impl Differences {
    /// Moves the values to meet `new`, given the gaps in `out` are met, and
    /// adds it to `out`. Where a move reaches the gap's earlier point it
    /// stops with the leaves of the cycle that move closed. Each value it
    /// set is noted in `moved` with the value it had.
    fn meet(
        &mut self,
        out: &mut HashMap<TermId, Vec<Edge>>,
        new: Edge,
        moved: &mut Vec<(TermId, Option<i128>)>,
    ) -> Checked<Option<Vec<Lit>>> {
        todo!()
    }
}

impl TheoryLeaf for Gaps {
    type Of = Differences;
}

impl Theory for Differences {
    type TheoryLeaf = Gaps;

    fn watch(&mut self, atom: Var, leaf: Gaps) -> Checked<()> {
        todo!()
    }
}

impl Told for Differences {
    fn assert(&mut self, said: Lit) {
        todo!()
    }

    fn push(&mut self) {
        todo!()
    }

    fn pop(&mut self, levels: usize) {
        todo!()
    }
}

impl Steps for Differences {
    /// Moves the values to meet each gap said since the last step, or
    /// names the cycle of gaps a move closed.
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    fn explain(&self, _: Lit) -> Option<Proof> {
        todo!()
    }

    /// Each step met every gap said, so a full assignment adds nothing.
    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn work(&mut self) -> u64 {
        todo!()
    }
}

impl Reads for Differences {
    /// The value of a time point: the one that meets the gaps said, or 0
    /// where no gap said reads it, as an int no bound reads is.
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}
