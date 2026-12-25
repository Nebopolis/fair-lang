//! Laws: a body that holds at every value of its variables, instantiated as
//! the search meets terms its triggers match (E-matching).
//!
//! A trigger is a set of terms, each an application or a product that
//! reads the law's variables. Each term that enters the tree, the body of
//! an `every` at a member included, is matched against them, and each set
//! of matching terms that binds every variable states the body at those
//! values. An instance brings its own terms in, which may match again: each
//! is of one generation more than the deepest term its trigger matched, a
//! term from elsewhere being of none. The generations are bounded. Where an
//! instance is withheld, by the bound or because it did not build, a model
//! that holds the law true is no answer, and the question ends as unknown,
//! naming why.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::answer::{Checked, Limit, Unanswered, Unknown};
use crate::axiom::Axiom;
use crate::store::head::{Combine, DecimalOp, MapOp, Moving, SeqOp, SetOp, Symbol};
use crate::store::node::{Node, forms};
use crate::store::sort::TermId;
use crate::store::sort::held::{AnySort, Family, Sort};
use crate::store::term::Store;
use crate::theory::{Consistency, Enters, Levels, Lit, Steps, Theory, TheoryLeaf, Told, Var};

/// Head bucket for indexing E-matching trigger terms, matching `Store::one_head`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TriggerKey {
    Fn(Family),
    SetCombined(Combine),
    SetListed,
    SetRange,
    SeqMoves(Moving),
    SeqListed,
    SeqLength,
    SeqAt,
    SeqMembers,
    SeqIndex,
    SeqLastIndex,
    SeqTrimEnd,
    SeqContains,
    SeqFlatten,
    MapEmpty,
    MapKeys,
    MapGet,
    Decimal(DecimalOp),
    Product,
}

impl TriggerKey {
    fn of_term<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<TriggerKey> {
        todo!()
    }
}

/// The most instances one question states.
const MOST_INSTANCES: usize = 512;

/// That the law `law`, the `Forall` term `leaf`, holds.
#[derive(Clone)]
pub(crate) struct Quantified {
    pub(crate) leaf: TermId,
    pub(crate) law: forms::Forall,
}

impl TheoryLeaf for Quantified {
    type Of = Instances;
}

/// The theory of laws: the laws in the tree, the terms they are matched
/// against, and what was stated or withheld.
#[derive(Default)]
pub(crate) struct Instances {
    laws: Vec<Quantified>,
    atoms: Vec<(Var, TermId)>,
    /// The terms of the tree a trigger may match, with arrival index, in arrival order.
    terms: Vec<(usize, TermId)>,
    /// Arrival index of each trigger term already registered in `terms`.
    present: HashMap<TermId, usize>,
    /// Trigger terms grouped by head key, preserving arrival order within each bucket.
    by_key: HashMap<TriggerKey, Vec<(usize, TermId)>>,
    /// How many of `terms` each law in `laws` was last matched against (indexed in parallel with `laws`).
    matched: Vec<usize>,
    done: HashSet<Instance>,
    /// What each instance stated says of a law whose instances a model has to
    /// keep, with its law.
    kept: Vec<(TermId, TermId)>,
    /// The generation of each term an instance brought in.
    generations: HashMap<TermId, usize>,
    /// Each law some instance of which was withheld, with why.
    withheld: Vec<(TermId, Unanswered)>,
    said: Levels<(TermId, bool)>,
    /// Unreported E-matching work units accumulated since the last `Steps::work`.
    work: u64,
}

impl Theory for Instances {
    type TheoryLeaf = Quantified;

    fn watch(&mut self, atom: Var, leaf: Quantified) -> Checked<()> {
        todo!()
    }
}

impl Told for Instances {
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

/// A law held true is decided only where none of its instances was withheld.
impl Steps for Instances {
    fn step(&mut self, _: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    fn explain(&self, _: Lit) -> Option<crate::proof::Proof> {
        todo!()
    }

    /// A fault is named before the bound.
    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn work(&mut self) -> u64 {
        todo!()
    }
}

/// A law's sort parameters and variables.
struct Over<'l> {
    params: &'l [AnySort],
    vars: &'l [TermId],
}

/// What the terms a trigger matched bind: a value of each of a law's
/// variables, and the sort each of its sort parameters stands for.
#[derive(Clone)]
struct Binding {
    values: Vec<Option<TermId>>,
    sorts: Vec<Option<Sort>>,
}

impl Binding {
    /// The instance of `law` the binding states, where it binds every
    /// variable. A sort parameter no trigger reads stays itself.
    fn instance(self, law: TermId, params: &[AnySort]) -> Option<Instance> {
        todo!()
    }
}

/// One instance of a law: a value of each of its variables, and the sort
/// each of its sort parameters stands for.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Instance {
    law: TermId,
    values: Box<[TermId]>,
    sorts: Box<[Sort]>,
}

impl Over<'_> {
    /// Whether a term matches a pattern of the law, growing `bound` with
    /// what it binds: a variable binds a term of its sort, a closed pattern
    /// matches itself alone, an application one of the same head part by
    /// part, and a product a product with its factors in either order.
    fn bind<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        pattern: TermId,
        term: TermId,
        bound: &mut Binding,
    ) -> bool {
        todo!()
    }
}

struct MatchTarget<'a> {
    law: TermId,
    place: usize,
    over: Over<'a>,
    new: usize,
}

struct MatchOut<'a> {
    work_done: u64,
    found_set: &'a mut HashSet<Instance>,
    found: &'a mut Vec<(Instance, usize, usize)>,
}

enum TriggerSlot {
    Closed((usize, TermId)),
    Key(TriggerKey),
    All,
}

impl Instances {
    fn resolve_trigger_slots<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        target: &MatchTarget<'_>,
        trigger: &[TermId],
    ) -> Option<Vec<TriggerSlot>> {
        todo!()
    }

    fn match_trigger<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        target: &MatchTarget<'_>,
        trigger: &[TermId],
        out: &mut MatchOut<'_>,
    ) {
        todo!()
    }
}

impl Enters for Instances {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

/// Why an instance the bound stops is withheld.
const BOUND: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Laws));

impl Instances {
    /// What each instance says that a model has to keep, of a law held true.
    pub(crate) fn kept(&self) -> impl Iterator<Item = TermId> {
        todo!()
    }

    /// Notes each term of `holds` no generation was noted of as of `generation`.
    fn bring<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, holds: TermId, generation: usize) {
        todo!()
    }

    /// Keeps that an instance of `law` was withheld, and why.
    fn withhold(&mut self, law: TermId, why: Unanswered) {
        todo!()
    }
}
