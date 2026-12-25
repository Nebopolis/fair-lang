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
        todo!()
    }

    /// How many leaves it names.
    pub(crate) fn len(&self) -> usize {
        todo!()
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
    todo!()
}

impl<K: Clone + Eq + Hash> ProofReads<'_, K> {
    fn refutes(&self, proof: &Proof, cuts: &mut Vec<Under>, used: &mut BTreeSet<Lit>) -> bool {
        todo!()
    }

    /// The node of the term a leaf states.
    fn stated(&self, atom: Var) -> Option<&Node> {
        todo!()
    }

    /// Whether each link holds, in order, and the links make the chain's
    /// two ends one.
    fn joins(&self, chain: &Chain, used: &mut BTreeSet<Lit>) -> bool {
        todo!()
    }

    /// Whether the leaf said holds `a` and `b` one: an equality said true
    /// its two sides, and an application said it and the truth said. No
    /// other leaf holds two terms one.
    fn said_one(&self, said: Lit, a: TermId, b: TermId) -> bool {
        todo!()
    }

    /// Whether `a` and `b` apply one head to arguments the classes so far
    /// hold one.
    fn congruent(&self, a: TermId, b: TermId, classes: &mut Classes) -> bool {
        todo!()
    }

    /// The bound a hypothesis states: `form ≤ limit`, or `<` by its order.
    fn bound(&self, hyp: Hyp, cuts: &[Under], used: &mut BTreeSet<Lit>) -> Option<LinearBound> {
        todo!()
    }

    fn bounds(
        &self,
        each: &[(Hyp, Rational)],
        cuts: &[Under],
        used: &mut BTreeSet<Lit>,
    ) -> Option<bool> {
        todo!()
    }

    fn divisible(
        &self,
        fixed: &[Pinned],
        ints: &[Whole],
        cuts: &[Under],
        used: &mut BTreeSet<Lit>,
    ) -> Option<bool> {
        todo!()
    }
}

/// The classes of the terms the links of a chain made one so far.
#[derive(Default)]
struct Classes(HashMap<TermId, TermId>);

impl Classes {
    fn find(&self, t: TermId) -> TermId {
        todo!()
    }

    fn join(&mut self, a: TermId, b: TermId) {
        todo!()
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
        todo!()
    }

    #[test]
    fn a_chain_and_bounds() {
        todo!()
    }
}
