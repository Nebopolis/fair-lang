//! What justifies a theory's conflict, and its check. A theory hands the
//! search a proof that the leaves it names cannot all hold. The check reads
//! only the store and the term each leaf of the tree states, never a
//! theory's own state, and it alone makes the clause the search is given:
//! the leaves the proof used.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::num::NonZeroU128;

use fair_lang_base::{Rational, gcd};

use crate::answer::Defect;
use crate::linear::{ArithVar, Form, LinearBound};
use crate::store::node::{EqualityLeaf, Node};
use crate::store::sort::TermId;
use crate::store::term::Store;
use crate::theory::{Lit, Var};

/// Equalities, each joining two terms, in an order where each congruence
/// follows the equalities of its arguments: the terms they join, and two
/// they make one.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub(crate) links: Vec<Link>,
    pub(crate) ends: (TermId, TermId),
}

/// One equality of a chain: two terms, and why they are one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
    pub(crate) a: TermId,
    pub(crate) b: TermId,
    pub(crate) by: By,
}

/// Why two terms of a chain are one.
#[derive(Clone, Copy, Debug)]
pub(crate) enum By {
    /// A leaf said: two terms one, or an application true or false.
    Said(Lit),
    /// Two applications of one head, whose arguments the links before it
    /// make one.
    Congruent,
}

/// A leaf, or a side of an enclosing cut, that a bound is taken from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Hyp {
    Said(Lit),
    /// The side of the cut this many cuts in from the root that the proof
    /// stands under.
    Cut(usize),
}

/// A form held at one value by two bounds, and its multiplier.
#[derive(Clone, Debug)]
pub(crate) struct Pinned {
    pub(crate) lower: Hyp,
    pub(crate) upper: Hyp,
    pub(crate) by: Rational,
}

/// A form that takes only ints, its multiplier, and the bounds below and
/// above it where it has both.
#[derive(Clone, Debug)]
pub(crate) struct Whole {
    pub(crate) form: Form<ArithVar>,
    pub(crate) by: Rational,
    pub(crate) span: Option<(Hyp, Hyp)>,
}

/// A proof that the leaves it names cannot all hold.
#[derive(Clone, Debug)]
pub(crate) enum Proof {
    /// A chain joins the two terms of a leaf said false.
    Apart { chain: Chain, said: Lit },
    /// A chain joins two distinct constants.
    Constants(Chain),
    /// The bounds times their multipliers, all at least 0, sum to a form of
    /// no variable that is above its limit.
    Bounds(Vec<(Hyp, Rational)>),
    /// The int form is at most `at` or at least one more, and each side is
    /// refuted.
    Cut {
        form: Form<ArithVar>,
        at: i128,
        below: Box<Proof>,
        above: Box<Proof>,
    },
    /// The fixed forms and the int forms, times their multipliers, sum to
    /// no variable, so the ints sum to a constant their multiples and
    /// bounds never reach.
    Divisible {
        fixed: Vec<Pinned>,
        ints: Vec<Whole>,
    },
}

/// The leaves a checked proof used: what cannot all hold.
#[derive(Debug)]
pub(crate) struct Clause(BTreeSet<Lit>);

impl Clause {
    /// The leaves, each as the search holds it.
    pub(crate) fn said(&self) -> impl Iterator<Item = Lit> + '_ {
        self.0.iter().copied()
    }

    /// How many leaves it names.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

/// What the check reads: the store, and the term each leaf states.
pub(crate) struct ProofReads<'a, K> {
    pub(crate) store: &'a Store<K>,
    pub(crate) leaves: &'a HashMap<Var, TermId>,
}

/// The side of a cut a proof stands under.
type Under = (Form<ArithVar>, i128, bool);

/// The check of `proof`: the clause of the leaves it used, or `Unjustified`
/// where it does not show that they cannot all hold.
pub(crate) fn check<K: Clone + Eq + Hash>(
    reads: &ProofReads<'_, K>,
    proof: &Proof,
) -> Result<Clause, Defect> {
    let mut used = BTreeSet::new();
    if reads.refutes(proof, &mut Vec::new(), &mut used) {
        Ok(Clause(used))
    } else {
        Err(Defect::UNJUSTIFIED)
    }
}

impl<K: Clone + Eq + Hash> ProofReads<'_, K> {
    fn refutes(&self, proof: &Proof, cuts: &mut Vec<Under>, used: &mut BTreeSet<Lit>) -> bool {
        match proof {
            Proof::Apart { chain, said } => {
                used.insert(*said);
                let (x, y) = chain.ends;
                !said.sign()
                    && matches!(self.stated(said.var()), Some(Node::Same(same)) if {
                        let (a, b) = same.sides();
                        (a, b) == (x, y) || (b, a) == (x, y)
                    })
                    && self.joins(chain, used)
            }
            Proof::Constants(chain) => {
                let (x, y) = chain.ends;
                x != y
                    && self.store.is_constant(x)
                    && self.store.is_constant(y)
                    && self.joins(chain, used)
            }
            Proof::Bounds(each) => self.bounds(each, cuts, used).unwrap_or(false),
            Proof::Cut {
                form,
                at,
                below,
                above,
            } => {
                if !form.whole() {
                    return false;
                }
                let mut sides = [false, true].into_iter().map(|high| {
                    cuts.push((form.clone(), *at, high));
                    let side = if high { above } else { below };
                    let holds = self.refutes(side, cuts, used);
                    cuts.pop();
                    holds
                });
                sides.all(|refuted| refuted)
            }
            Proof::Divisible { fixed, ints } => {
                self.divisible(fixed, ints, cuts, used).unwrap_or(false)
            }
        }
    }

    /// The node of the term a leaf states.
    fn stated(&self, atom: Var) -> Option<&Node> {
        self.leaves.get(&atom).map(|&t| &self.store.get(t).node)
    }

    /// Whether each link holds, in order, and the links make the chain's
    /// two ends one.
    fn joins(&self, chain: &Chain, used: &mut BTreeSet<Lit>) -> bool {
        let mut classes = Classes::default();
        for &Link { a, b, by } in &chain.links {
            let holds = match by {
                By::Said(said) => {
                    used.insert(said);
                    self.said_one(said, a, b)
                }
                By::Congruent => self.congruent(a, b, &mut classes),
            };
            if !holds {
                return false;
            }
            classes.join(a, b);
        }
        let (x, y) = chain.ends;
        classes.find(x) == classes.find(y)
    }

    /// Whether the leaf said holds `a` and `b` one: an equality said true
    /// its two sides, and an application said it and the truth said. No
    /// other leaf holds two terms one.
    fn said_one(&self, said: Lit, a: TermId, b: TermId) -> bool {
        let (Some(&leaf), Some(node)) = (self.leaves.get(&said.var()), self.stated(said.var()))
        else {
            return false;
        };
        let pair = |one: TermId, other: TermId| (one, other) == (a, b) || (other, one) == (a, b);
        match node.equality_leaf() {
            Some(EqualityLeaf::Same(one, other)) => said.sign() && pair(one, other),
            Some(EqualityLeaf::Holds(_)) => {
                (self.store.truth_term(said.sign())).is_some_and(|truth| pair(leaf, truth))
            }
            None => false,
        }
    }

    /// Whether `a` and `b` apply one head to arguments the classes so far
    /// hold one.
    fn congruent(&self, a: TermId, b: TermId, classes: &mut Classes) -> bool {
        let (Some(xs), Some(ys)) = (self.store.app(a), self.store.app(b)) else {
            return false;
        };
        xs.head() == ys.head()
            && xs.args().len() == ys.args().len()
            && (xs.args().iter().zip(ys.args())).all(|(&x, &y)| classes.find(x) == classes.find(y))
    }

    /// The bound a hypothesis states: `form ≤ limit`, or `<` by its order.
    fn bound(&self, hyp: Hyp, cuts: &[Under], used: &mut BTreeSet<Lit>) -> Option<LinearBound> {
        match hyp {
            Hyp::Said(said) => {
                let stated = self.stated(said.var())?;
                match stated {
                    Node::AtMost(at_most) => {
                        used.insert(said);
                        let sides = at_most.sides();
                        Some(
                            if said.sign() {
                                &sides.holds
                            } else {
                                &sides.fails
                            }
                            .clone(),
                        )
                    }
                    Node::Within(gaps) => {
                        let bound = gaps.said(said.sign()).bound().ok()?;
                        used.insert(said);
                        Some(bound)
                    }
                    _ => None,
                }
            }
            Hyp::Cut(depth) => {
                let (form, at, high) = cuts.get(depth)?;
                Some(if *high {
                    let above = at.checked_add(1)?.checked_neg()?;
                    LinearBound::at_most(
                        form.times(Rational::from(-1)).ok()?,
                        Rational::from(above),
                    )
                } else {
                    LinearBound::at_most(form.clone(), Rational::from(*at))
                })
            }
        }
    }

    fn bounds(
        &self,
        each: &[(Hyp, Rational)],
        cuts: &[Under],
        used: &mut BTreeSet<Lit>,
    ) -> Option<bool> {
        let zero = Rational::from(0);
        let (mut form, mut limit, mut strict) = (Form::zero(), zero, false);
        for &(hyp, by) in each {
            if by < zero {
                return Some(false);
            }
            let bound = self.bound(hyp, cuts, used)?;
            form = form.plus(bound.form(), by).ok()?;
            limit = limit
                .checked_add(bound.limit().checked_mul(by).ok()?)
                .ok()?;
            strict |= by > zero && bound.order().is_strict();
        }
        Some(form.is_zero() && (limit < zero || (limit == zero && strict)))
    }

    fn divisible(
        &self,
        fixed: &[Pinned],
        ints: &[Whole],
        cuts: &[Under],
        used: &mut BTreeSet<Lit>,
    ) -> Option<bool> {
        let zero = Rational::from(0);
        let (mut form, mut constant) = (Form::zero(), zero);
        for one in fixed {
            let (lower, upper) = (
                self.bound(one.lower, cuts, used)?,
                self.bound(one.upper, cuts, used)?,
            );
            let at = upper.limit();
            let turned = upper.form().times(Rational::from(-1)).ok()?;
            let exact = !lower.order().is_strict() && !upper.order().is_strict();
            if !exact || *lower.form() != turned || lower.limit() != at.checked_neg().ok()? {
                return Some(false);
            }
            form = form.plus(upper.form(), one.by).ok()?;
            constant = constant.checked_add(at.checked_mul(one.by).ok()?).ok()?;
        }
        // Each int form as its multiple, with its bounds where it has both.
        let mut spans = Vec::with_capacity(ints.len());
        for one in ints {
            if !one.form.whole() {
                return Some(false);
            }
            form = form.plus(&one.form, one.by).ok()?;
            let span = match one.span {
                Some((lower, upper)) => {
                    let (lower, upper) = (
                        self.bound(lower, cuts, used)?,
                        self.bound(upper, cuts, used)?,
                    );
                    let turned = one.form.times(Rational::from(-1)).ok()?;
                    if *upper.form() != one.form || *lower.form() != turned {
                        return Some(false);
                    }
                    Some((lower.limit().checked_neg().ok()?, upper.limit()))
                }
                None => None,
            };
            spans.push((one.by, span));
        }
        if !form.is_zero() {
            return Some(false);
        }
        // The ints sum to minus the constant: scaled to coprime ints, a
        // fraction there, or a sum no multiple of their shared divisor
        // reaches within the bounds, is no int's.
        let coefficients = Form::of_all(spans.iter().enumerate().map(|(i, s)| (i, s.0))).ok()?;
        let (scaled, by) = coefficients.coprime().ok()?;
        let Some(target) = constant.checked_neg().ok()?.checked_mul(by).ok()?.as_int() else {
            return Some(true);
        };
        let (mut low, mut high, mut shared) = (0i128, 0i128, 0u128);
        for (i, c) in scaled.terms() {
            let c = c.as_int()?;
            match spans.get(i)?.1 {
                Some((l, u)) => {
                    let (l, u) = (l.as_int()?, u.as_int()?);
                    let (near, far) = if c > 0 { (l, u) } else { (u, l) };
                    low = low.checked_add(c.checked_mul(near)?)?;
                    high = high.checked_add(c.checked_mul(far)?)?;
                }
                None => shared = gcd(shared, NonZeroU128::new(c.unsigned_abs())?).get(),
            }
        }
        // The unbounded ints sum to `target` less the bounded ones' sum.
        let (from, to) = (target.checked_sub(high)?, target.checked_sub(low)?);
        Some(match i128::try_from(shared).ok()? {
            0 => from > 0 || to < 0,
            shared => {
                from.div_euclid(shared) == to.div_euclid(shared) && from.rem_euclid(shared) != 0
            }
        })
    }
}

/// The classes of the terms the links of a chain made one so far.
#[derive(Default)]
struct Classes(HashMap<TermId, TermId>);

impl Classes {
    fn find(&self, t: TermId) -> TermId {
        let mut at = t;
        while let Some(&up) = self.0.get(&at) {
            at = up;
        }
        at
    }

    fn join(&mut self, a: TermId, b: TermId) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0.insert(a, b);
        }
    }
}

/// A proof checks where its leaves cannot hold together, and a proof that
/// leaves one out does not.
#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use batsat::{Lit, Var as Variable};
    use fair_lang_base::Rational;

    use super::{By, Chain, Hyp, Link, Proof, ProofReads, check};
    use crate::store::sort::held::Sort;
    use crate::store::term::Store;

    fn said(at: u32, holds: bool) -> Lit {
        Lit::new(Variable::unsafe_from_idx(at), holds)
    }

    #[test]
    fn a_chain_and_bounds() {
        let mut store = Store::<u8>::new();
        let sort = Sort::from(crate::store::sort::AnySort::new(store.fresh_sort()));
        let [a, b, c] = [0, 1, 2].map(|k| store.var(sort, k));
        let (ab, bc) = (store.same_leaf(a, b), store.same_leaf(b, c));
        let ac = store.same_leaf(a, c);
        let int = store.var(Sort::INT, 3);
        let zero = store.int(0);
        let low = store.at_most(int, zero).unwrap();
        let leaves = HashMap::from(
            [(0, ab), (1, bc), (2, ac), (3, low)].map(|(at, term)| (said(at, true).var(), term)),
        );
        let reads = ProofReads {
            store: &store,
            leaves: &leaves,
        };
        let link = |a, b, at| Link {
            a,
            b,
            by: By::Said(said(at, true)),
        };
        let apart = |links| Proof::Apart {
            chain: Chain {
                links,
                ends: (a, c),
            },
            said: said(2, false),
        };
        let whole = check(&reads, &apart(vec![link(a, b, 0), link(b, c, 1)])).unwrap();
        assert_eq!(whole.len(), 3);
        assert!(check(&reads, &apart(vec![link(a, b, 0)])).is_err());

        // x ≤ 0 and its negation, x ≥ 1 of an int, sum to 0 ≤ -1.
        let one = Rational::from(1);
        let both = Proof::Bounds(vec![
            (Hyp::Said(said(3, true)), one),
            (Hyp::Said(said(3, false)), one),
        ]);
        assert_eq!(check(&reads, &both).unwrap().len(), 2);
        let alone = Proof::Bounds(vec![(Hyp::Said(said(3, true)), one)]);
        assert!(check(&reads, &alone).is_err());
    }
}
