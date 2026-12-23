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
        let most = (self.most.checked_neg())
            .and_then(|least| least.checked_sub(1))
            .ok_or(OutOfRange)?;
        Ok(Gap {
            earlier: self.later,
            later: self.earlier,
            most,
        })
    }

    /// The bound the proof check reads it as, over its points as variables
    /// of their own sort (`ArithVar::of`), which takes no integer step: a
    /// cycle sums exactly with each gap at 1.
    pub(crate) fn bound(self) -> Checked<LinearBound> {
        let point = |id| Form::of(ArithVar::of(id, held::Sort::TIME));
        let form = point(self.later).plus(&point(self.earlier), Rational::from(-1))?;
        Ok(LinearBound::at_most(form, Rational::from(self.most)))
    }

    /// Its earlier and its later point, the terms it is built from.
    pub(crate) fn points(self) -> [TermId; 2] {
        [self.earlier, self.later]
    }

    /// This gap's bound between other points, as a leaf or its negation, or
    /// its truth where the two are one.
    pub(crate) fn over(
        self,
        earlier: TermId,
        later: TermId,
    ) -> Checked<Compared<(Gaps, Polarity)>> {
        Gaps::of(earlier, later, self.most)
    }

    /// Whether it holds where each point has the value `at` gives.
    pub(crate) fn holds(self, at: impl Fn(TermId) -> Checked<Rational>) -> Checked<bool> {
        let apart = at(self.later)?.checked_sub(at(self.earlier)?)?;
        Ok(apart <= Rational::from(self.most))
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
        if holds { self.holds } else { self.fails }
    }

    /// `later − earlier ≤ most`, as a leaf or the negation of one, or its
    /// truth where the two points are one.
    pub(crate) fn of(
        earlier: TermId,
        later: TermId,
        most: i128,
    ) -> Checked<Compared<(Gaps, Polarity)>> {
        if earlier == later {
            return Ok(Compared::Truth(most >= 0));
        }
        let gap = Gap {
            earlier,
            later,
            most,
        };
        let other = gap.negated()?;
        Ok(Compared::Reads(if earlier < later {
            let gaps = Gaps {
                holds: gap,
                fails: other,
            };
            (gaps, Polarity::Plain)
        } else {
            let gaps = Gaps {
                holds: other,
                fails: gap,
            };
            (gaps, Polarity::Negated)
        }))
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
        let gap = new.0;
        out.entry(gap.earlier).or_default().push(new);
        for point in gap.points() {
            if let Entry::Vacant(vacant) = self.values.entry(point) {
                vacant.insert(0);
                moved.push((point, None));
            }
        }
        let start = self.values[&gap.earlier]
            .checked_add(gap.most)
            .ok_or(OutOfRange)?;
        if self.values[&gap.later] <= start {
            return Ok(None);
        }
        // The gap each moved point was last moved by.
        let mut by: HashMap<TermId, Edge> = HashMap::from([(gap.later, new)]);
        moved.push((gap.later, self.values.insert(gap.later, start)));
        let mut queue = VecDeque::from([gap.later]);
        while let Some(from) = queue.pop_front() {
            let here = self.values[&from];
            for &next in out.get(&from).map_or(&[][..], Vec::as_slice) {
                self.work = self.work.saturating_add(1);
                let to = next.0.later;
                let lower = here.checked_add(next.0.most).ok_or(OutOfRange)?;
                if lower >= self.values[&to] {
                    continue;
                }
                if to == gap.earlier {
                    let mut cycle = vec![new.1, next.1];
                    let mut at = from;
                    while at != gap.later {
                        let Some(&(back, said)) = by.get(&at) else {
                            break;
                        };
                        cycle.push(said);
                        at = back.earlier;
                    }
                    return Ok(Some(cycle));
                }
                moved.push((to, self.values.insert(to, lower)));
                by.insert(to, next);
                queue.push_back(to);
            }
        }
        Ok(None)
    }
}

impl TheoryLeaf for Gaps {
    type Of = Differences;
}

impl Theory for Differences {
    type TheoryLeaf = Gaps;

    fn watch(&mut self, atom: Var, leaf: Gaps) -> Checked<()> {
        self.leaves.insert(atom, leaf);
        Ok(())
    }
}

impl Told for Differences {
    fn assert(&mut self, said: Lit) {
        let Some(gaps) = self.leaves.get(said.var()) else {
            return;
        };
        self.said.tell((gaps.said(said.sign()), said));
    }

    fn push(&mut self) {
        self.said.open();
    }

    fn pop(&mut self, levels: usize) {
        let Some(gone) = self.said.forget(levels) else {
            return;
        };
        let gone: Vec<Edge> = gone.collect();
        let kept = self.said.told().len();
        let met = self.met.saturating_sub(kept).min(gone.len());
        // The gaps met and now forgotten were the last pushed from their points.
        for edge in gone[..met].iter().rev() {
            if let Some(from) = self.graph.get_mut(&edge.0.earlier) {
                from.pop();
            }
        }
        self.met = self.met.min(kept);
    }
}

impl Steps for Differences {
    /// Moves the values to meet each gap said since the last step, or
    /// names the cycle of gaps a move closed.
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        if self.met == self.said.told().len() {
            return Consistency::Consistent;
        }
        let mut out = std::mem::take(&mut self.graph);
        for at in self.met..self.said.told().len() {
            let edge = self.said.told()[at];
            let mut moved = Vec::new();
            let found = self.meet(&mut out, edge, &mut moved);
            if matches!(found, Ok(None)) {
                self.met = at + 1;
                continue;
            }
            // The gap that closed a cycle was added to the graph first.
            if let Some(from) = out.get_mut(&edge.0.earlier) {
                from.pop();
            }
            self.graph = out;
            // The values go back to meet the gaps met before.
            for (t, was) in moved.into_iter().rev() {
                match was {
                    Some(v) => self.values.insert(t, v),
                    None => self.values.remove(&t),
                };
            }
            return match found {
                Ok(cycle) => Consistency::Conflict(Proof::Bounds(
                    (cycle.into_iter().flatten())
                        .map(|said| (Hyp::Said(said), Rational::from(1)))
                        .collect(),
                )),
                Err(out) => Consistency::GaveUp {
                    why: out.into(),
                    over: (self.said.told().iter()).map(|&(_, said)| said).collect(),
                },
            };
        }
        self.graph = out;
        Consistency::Consistent
    }

    fn explain(&self, _: Lit) -> Option<Proof> {
        None
    }

    /// Each step met every gap said, so a full assignment adds nothing.
    fn settle(&mut self) -> Consistency {
        Consistency::Consistent
    }

    fn work(&mut self) -> u64 {
        std::mem::take(&mut self.work)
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
        if held.store().sort(t) != held::Sort::TIME {
            return None;
        }
        let at = self.values.get(&t).copied().unwrap_or(0);
        Some(Ok(Value::Num(Rational::from(at))))
    }
}
