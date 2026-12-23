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
        match self {
            Why::Said(said) => Hyp::Said(said),
            Why::Branch(depth) => Hyp::Cut(depth),
        }
    }
}

/// The proof of the limits the simplex named, times their multipliers.
fn bounds(named: Vec<(Why, Rational)>) -> Proof {
    Proof::Bounds(named.into_iter().map(|(why, by)| (why.hyp(), by)).collect())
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
        if let Some(&col) = self.cols.get(&v) {
            return col;
        }
        let col = self.simplex.column(v.int);
        self.cols.insert(v, col);
        self.forms.push(Form::of(v));
        col
    }

    /// What the simplex finds of the limits said, over the rationals.
    fn rationals(&mut self) -> Checked<Option<Proof>> {
        match self.stuck.told().first() {
            Some(Stuck::Crossed(two)) => Ok(Some(two.clone())),
            Some(Stuck::Range) => Err(OutOfRange),
            None => Ok(self.simplex.check()?.map(bounds)),
        }
    }

    /// The proof that a row over ints has none.
    fn divided(&self, divided: Divided<Why>) -> Proof {
        let fixed = (divided.fixed.into_iter())
            .map(|(lower, upper, by)| Pinned {
                lower: lower.hyp(),
                upper: upper.hyp(),
                by,
            })
            .collect();
        let ints = (divided.ints.into_iter())
            .map(|(col, by, span)| Whole {
                form: self
                    .forms
                    .get(col.place())
                    .cloned()
                    .unwrap_or_else(Form::zero),
                by,
                span: span.map(|(lower, upper)| (lower.hyp(), upper.hyp())),
            })
            .collect();
        Proof::Divisible { fixed, ints }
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
        self.simplex.push();
        let at = Delta::at(Rational::from(at));
        let found = match self.simplex.limit(col, side, at, Why::Branch(depth)) {
            Ok(Some(crossed)) => Ok(Dived::Fails(bounds(crossed))),
            Ok(None) => match self.simplex.check() {
                Ok(Some(why)) => Ok(Dived::Fails(bounds(why))),
                Ok(None) => self.dive(depth + 1, left),
                Err(range) => Err(range),
            },
            Err(range) => Err(range),
        };
        self.simplex.pop(1);
        found
    }

    /// Looks for ints that meet the limits the rationals meet, `depth`
    /// branches in: by each row over ints, by moving free variables, and
    /// then by branching on a variable that takes only ints and has none,
    /// both sides in turn, within the branches left.
    fn dive(&mut self, depth: usize, left: &mut u32) -> Checked<Dived> {
        if let Some(divided) = self.simplex.indivisible()? {
            return Ok(Dived::Fails(self.divided(divided)));
        }
        self.simplex.patch()?;
        let Some((col, floor)) = self.simplex.fraction()? else {
            return Ok(Dived::Whole);
        };
        let Some(rest) = left.checked_sub(1) else {
            return Ok(Dived::Out);
        };
        *left = rest;
        let above = floor.checked_add(1).ok_or(OutOfRange)?;
        Ok(match self.side(col, (Side::Upper, floor), depth, left)? {
            Dived::Whole => Dived::Whole,
            Dived::Out => Dived::Out,
            Dived::Fails(low) => match self.side(col, (Side::Lower, above), depth, left)? {
                // Each int is at most the floor or at least one more, so
                // limits no int meets on either side are met by no int.
                Dived::Fails(high) => Dived::Fails(Proof::Cut {
                    form: self
                        .forms
                        .get(col.place())
                        .cloned()
                        .unwrap_or_else(Form::zero),
                    at: floor,
                    below: Box::new(low),
                    above: Box::new(high),
                }),
                found @ (Dived::Whole | Dived::Out) => found,
            },
        })
    }

    /// What is found of a full assignment: the rationals, then the ints by
    /// a dive. Where the dive runs out the assignment stands undecided,
    /// and the search is asked to branch.
    fn ints(&mut self) -> Checked<Option<Proof>> {
        if let Some(over) = self.rationals()? {
            return Ok(Some(over));
        }
        if let Dived::Fails(over) = self.dive(0, &mut MOST_DIVE.clone())? {
            return Ok(Some(over));
        }
        // The values a dive ends with meet the limits said, branch or not.
        if self.simplex.fraction()?.is_none() {
            let targets: Vec<Col> = self
                .cols
                .iter()
                .filter(|(v, _)| self.measures.contains(&v.id))
                .map(|(_, &col)| col)
                .collect();
            self.simplex.minimize_positive(&targets)?;
            let value = self.simplex.values()?;
            let mut found = BTreeMap::new();
            for (&v, &col) in &self.cols {
                found.insert(v, value(col)?);
            }
            self.found = found;
        }
        Ok(None)
    }

    fn found(&self, found: Checked<Option<Proof>>) -> Consistency {
        match found {
            Ok(None) => Consistency::Consistent,
            Ok(Some(proof)) => Consistency::Conflict(proof),
            Err(OutOfRange) => Consistency::GaveUp {
                why: OutOfRange.into(),
                over: self.said.told().to_vec(),
            },
        }
    }
}

impl Enters for Arith {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if store.app(t).is_some_and(|app| {
            matches!(
                app.head(),
                Symbol::Size
                    | Symbol::Seq(SeqHead {
                        op: SeqOp::Length,
                        ..
                    })
            )
        }) {
            self.measures.insert(t);
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(Vec::new())
    }
}

impl Theory for Arith {
    type TheoryLeaf = Sides;

    fn watch(&mut self, atom: Var, leaf: Sides) -> Checked<()> {
        let form = leaf.holds.form();
        let one = Rational::from(1);
        let col = match (form.only(), self.sums.get(form)) {
            (Some((v, by)), _) if by == one => self.col(v),
            (_, Some(&col)) => col,
            (_, None) => {
                let mut over = Form::zero();
                for (v, by) in form.terms() {
                    over = over.plus(&Form::of(self.col(v)), by)?;
                }
                let col = self.simplex.sum(&over, leaf.holds.integral())?;
                self.sums.insert(form.clone(), col);
                self.forms.push(form.clone());
                col
            }
        };
        // Where the leaf fails, the turned form is below the turned limit.
        let (holds, fails) = (&leaf.holds, &leaf.fails);
        let least = fails.limit().checked_neg()?;
        let watched = Watched {
            col,
            holds: if holds.order().is_strict() {
                Delta::below(holds.limit())
            } else {
                Delta::at(holds.limit())
            },
            fails: if fails.order().is_strict() {
                Delta::above(least)
            } else {
                Delta::at(least)
            },
        };
        self.watched.insert(atom, watched);
        Ok(())
    }
}

impl Told for Arith {
    fn assert(&mut self, leaf: Lit) {
        let Some(&Watched { col, fails, holds }) = self.watched.get(&leaf.var()) else {
            return;
        };
        let (side, at) = if leaf.sign() {
            (Side::Upper, holds)
        } else {
            (Side::Lower, fails)
        };
        self.said.tell(leaf);
        let stuck = match self.simplex.limit(col, side, at, Why::Said(leaf)) {
            Ok(None) => return,
            Ok(Some(crossed)) => Stuck::Crossed(bounds(crossed)),
            Err(OutOfRange) => Stuck::Range,
        };
        self.stuck.tell(stuck);
    }

    fn push(&mut self) {
        self.said.open();
        self.stuck.open();
        self.simplex.push();
    }

    fn pop(&mut self, levels: usize) {
        let _ = self.said.forget(levels);
        let _ = self.stuck.forget(levels);
        self.simplex.pop(levels);
    }
}

/// Arithmetic decides its bounds over the rationals at every step, and
/// over the ints of a full assignment.
impl Steps for Arith {
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        let found = self.rationals();
        self.found(found)
    }

    fn explain(&self, _: Lit) -> Option<Proof> {
        None
    }

    fn settle(&mut self) -> Consistency {
        let found = self.ints();
        self.found(found)
    }

    fn work(&mut self) -> u64 {
        self.simplex.work()
    }
}

impl Splits for Arith {
    /// Each int is at most the int below the variable's value or at least
    /// the int above, so the fact holds in every model.
    fn split<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> Result<Option<Axiom>, Unanswered> {
        let Some(fraction) = self.simplex.fraction()? else {
            return Ok(None);
        };
        let (col, floor) = self.simplex.congruent()?.unwrap_or(fraction);
        let Some(form) = self.forms.get(col.place()) else {
            return Ok(None);
        };
        let sum = store.num(Linear::of(form.clone()));
        let branch = Axiom::Branch { sum, floor };
        self.branches += 1;
        if self.branches > MOST_BRANCHES {
            return Err(Unknown::limit(Limit::Branches).into());
        }
        Ok(Some(branch))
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
        let store = held.store();
        let sort = store.sort(t);
        if !sort.is_num() {
            return None;
        }
        let value = store.linear(t).value(|v| held.number(v.id));
        Some(match value {
            // An int that arithmetic gave a fraction is no model's value.
            Ok(n) if sort == Sort::INT && n.as_int().is_none() => Err(Defect::UNREAD.into()),
            Ok(n) => Ok(Value::Num(n)),
            Err(out) => Err(Unanswered::from(out)),
        })
    }
}

impl Arith {
    /// The value the last full assignment was met with, or `None` where no
    /// bound reads the variable.
    pub(crate) fn value(&self, of: ArithVar) -> Option<Rational> {
        self.found.get(&of).copied()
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
        let mut eval = Eval::new(store, model);
        let mut out = Vec::new();
        for (&v, &said) in self.found.iter().filter(|(v, _)| held.reads().term(v.id)) {
            if let Node::Product(product) = &store.get(v.id).node {
                let (factor, other) = product.factors();
                let at = eval.of::<RatS>(factor)?;
                if at.checked_mul(eval.of::<RatS>(other)?)? != said {
                    out.push(Factors {
                        product: v.id,
                        of: (factor, other),
                        at,
                    });
                }
            }
        }
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: Factors,
    ) -> Result<Vec<Axiom>, Unanswered> {
        Ok(vec![Axiom::ProductAt(differs)])
    }
}
