//! Equality with uninterpreted functions: congruence closure over nodes,
//! with levels to forget and, for each equality it derives, the chain of
//! merges it follows from. Constants are distinct values: true and false,
//! each value of a finite sort, and each char written. A finite term is
//! one of its sort's values, which equality states as the term enters.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::hash::Hash;

use crate::answer::{Checked, Defect, Unanswered};
use crate::axiom::Axiom;
use crate::model::Reader;
use crate::proof::{By, Chain, Link, Proof};
use crate::store::head::Symbol;
use crate::store::node::ConstantValue;
use crate::store::sort::{SortForm, TermId};
use crate::store::term::Store;
use crate::store::value::{Opaque, Value, unwritten};
use crate::theory::{
    ByAtom, Consistency, Enters, Lit, Reads, Steps, Theory, TheoryLeaf, Told, Var,
};

/// A value the theory tells apart or holds equal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct NodeId(usize);

/// What a leaf of this theory states.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Equation {
    /// The two are equal.
    Same(NodeId, NodeId),
    /// The node, an application with a bool result, is true.
    Holds(NodeId),
}

/// A merge: the two nodes, why, the class root that was put under the
/// other's, and the constant the other's class had before.
#[derive(Clone)]
struct Merge {
    a: NodeId,
    b: NodeId,
    why: By,
    under: NodeId,
    had: Option<NodeId>,
}

/// An application's head and the classes of its arguments: two
/// applications of one signature are equal.
type Signature = (Symbol, Box<[NodeId]>);

/// Why a leaf not told follows from the classes.
#[derive(Clone, Copy)]
enum Follows {
    /// Its two sides for this truth are of one class.
    Joined(bool, NodeId, NodeId),
    /// Its two sides are of classes of two distinct constants, so it fails.
    Parted([(NodeId, NodeId); 2]),
}

impl Follows {
    /// The truth the leaf follows with.
    fn holds(self) -> bool {
        todo!()
    }
}

/// What a level found when it opened, so forgetting it restores that.
struct Level {
    merges: usize,
    apart: usize,
    clashes: usize,
    told: usize,
    /// Leaves found to follow.
    added: usize,
    signed: usize,
    apps: usize,
    /// The applications then still to sign.
    due: Box<[NodeId]>,
}

/// The theory of equality.
pub(crate) struct Equality {
    /// The term each node stands for.
    terms: Vec<TermId>,
    /// The node of each term.
    nodes: HashMap<TermId, NodeId>,
    apps: Vec<Option<Signature>>,
    parent: Vec<NodeId>,
    size: Vec<usize>,
    /// Each node's next in its class, round the class.
    next: Vec<NodeId>,
    /// The constant of each class, at its root.
    constant: Vec<Option<NodeId>>,
    /// The watched leaves each node is a side of.
    uses: Vec<Vec<Var>>,
    /// The applications each node is an argument of.
    over: Vec<Vec<NodeId>>,
    /// An application of each signature the classes give, which an
    /// application of the same signature is merged with.
    signatures: HashMap<Signature, NodeId>,
    /// The signatures put in `signatures`, in order, which forgetting a
    /// level takes out again.
    signed: Vec<Signature>,
    /// The applications whose signature may have changed since they were
    /// last signed: the classes are closed under congruence where none is.
    due: Vec<NodeId>,
    /// Whether each node is currently queued in `due`, preventing duplicate
    /// congruence re-signing during cascading merges.
    in_due: Vec<bool>,
    /// The merges each node is a side of, by their places in `merges`.
    links: Vec<Vec<usize>>,
    /// The leaves not told that the classes make follow, and why.
    ready: BTreeMap<Var, Follows>,
    /// Why each leaf the theory implied followed, when it last did.
    implied: HashMap<Var, Follows>,
    /// The leaves put in `ready` since the level opened, to look at again
    /// when it is forgotten.
    added: Vec<Var>,
    /// The merges in order. They form a forest, so two equal nodes are
    /// joined by one path.
    merges: Vec<Merge>,
    apart: Vec<(NodeId, NodeId, Lit)>,
    /// The places in `apart` of the pairs each node is a side of.
    parted: Vec<Vec<usize>>,
    /// The places in `apart` of the pairs whose classes changed since
    /// they were last found apart.
    suspect: BTreeSet<usize>,
    /// Two constants a merge put in one class, in order.
    clashes: Vec<(NodeId, NodeId)>,
    watched: ByAtom<Equation>,
    told: Vec<Var>,
    known: ByAtom<()>,
    marks: Vec<Level>,
    truth: [NodeId; 2],
    /// The facts of the finite terms and the choices that entered, not
    /// yet stated.
    unstated: Vec<Axiom>,
    /// The nodes and leaves read since the work was last asked for.
    work: usize,
}

impl Equality {
    /// Equality over no node but the two truths, the terms `no` and `yes`.
    pub(crate) fn new(no: TermId, yes: TermId) -> Equality {
        todo!()
    }

    /// The node every application that holds is equal to.
    pub(crate) fn yes(&self) -> NodeId {
        todo!()
    }

    /// The node of the term, where it has one.
    pub(crate) fn node_of(&self, t: TermId) -> Option<NodeId> {
        todo!()
    }

    /// Each term with a node, in the order the nodes were made.
    pub(crate) fn terms(&self) -> impl Iterator<Item = TermId> + '_ {
        todo!()
    }

    /// The node of a term that is no application: a constant where it is
    /// one, else a node of which nothing is known.
    pub(crate) fn node(&mut self, t: TermId, constant: bool) -> NodeId {
        todo!()
    }

    /// The node of the term `t`, `head` applied to `args`.
    pub(crate) fn app(&mut self, t: TermId, head: Symbol, args: Box<[NodeId]>) -> NodeId {
        todo!()
    }

    fn enqueue_due(&mut self, id: NodeId) {
        todo!()
    }

    fn add(&mut self, t: TermId, app: Option<Signature>, constant: bool) -> NodeId {
        todo!()
    }

    fn find(&self, n: NodeId) -> NodeId {
        todo!()
    }

    fn merge(&mut self, a: NodeId, b: NodeId, why: By) -> bool {
        todo!()
    }

    /// Puts in `ready` each leaf a node of `class`'s class is a side of
    /// that now follows, and where `resign` holds, makes each application
    /// over one of them due.
    fn wake(&mut self, class: NodeId, resign: bool) {
        todo!()
    }

    /// Puts the leaf in `ready` where it is not told and the classes make
    /// it follow: its sides are of one class for some truth, or of the
    /// classes of two constants.
    fn look(&mut self, atom: Var) {
        todo!()
    }

    /// The constant of the node's class, where it has one.
    fn constant_of(&self, n: NodeId) -> Option<NodeId> {
        todo!()
    }

    /// Signs each application due by the classes of its arguments, and
    /// merges it with the application of the same signature, until none is
    /// due. A signature the table holds of an application whose signature
    /// has since changed names a class that went under, so the classes
    /// read never find it.
    fn close(&mut self) {
        todo!()
    }

    /// The merges that make each pair one, of nodes of one class, with the
    /// merges their congruences rest on, in the order they were made.
    fn merged(&self, pairs: &[(NodeId, NodeId)]) -> Vec<Link> {
        todo!()
    }

    /// The chain of the merges that make each pair one, to the two ends.
    fn chain(&self, pairs: &[(NodeId, NodeId)], (a, b): (NodeId, NodeId)) -> Chain {
        todo!()
    }

    /// The merges on the one path from `from` to `to`, from `to` back.
    fn path(&self, from: NodeId, to: NodeId) -> Vec<usize> {
        todo!()
    }

    /// The two nodes a leaf holds equal where it has the truth `holds`, or
    /// `None` where it then holds two apart.
    fn sides(&self, leaf: Equation, holds: bool) -> Option<(NodeId, NodeId)> {
        todo!()
    }

    /// The proof that the leaf follows: what refutes it said the other way.
    fn follows(&self, atom: Var, follows: Follows) -> Proof {
        todo!()
    }
}

impl TheoryLeaf for Equation {
    type Of = Equality;
}

impl Theory for Equality {
    type TheoryLeaf = Equation;

    fn watch(&mut self, atom: Var, leaf: Equation) -> Checked<()> {
        todo!()
    }
}

impl Told for Equality {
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

/// Equality decides its leaves at every step of the search, and implies
/// the leaves the classes make follow.
impl Steps for Equality {
    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        todo!()
    }

    /// The merges that made the leaf follow are on the trail as long as
    /// the leaf is, and two nodes of one class are joined by one path.
    fn explain(&self, leaf: Lit) -> Option<Proof> {
        todo!()
    }

    fn settle(&mut self) -> Consistency {
        todo!()
    }

    fn work(&mut self) -> u64 {
        todo!()
    }
}

/// A finite term entering equality is one of its sort's values.
impl Enters for Equality {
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

/// Equality values an application or a membership of the bool sort by
/// whether its class is truth's, an opaque value by its class, and a
/// value of a finite sort or a char by its class's constant.
impl Reads for Equality {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

impl Equality {
    /// The class of the node: two nodes have one class exactly where the
    /// leaves said hold them equal.
    pub(crate) fn class(&self, of: NodeId) -> usize {
        todo!()
    }

    fn check(&mut self) -> Consistency {
        todo!()
    }
}
