//! Equality with uninterpreted functions: congruence closure over nodes,
//! with levels to forget and, for each equality it derives, the chain of
//! merges it follows from. Constants are distinct values: true and false,
//! each value of a finite sort, each char written, and each list written of
//! constants, as a text is. A finite term is one of its sort's values,
//! which equality states as the term enters.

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
        match self {
            Follows::Joined(holds, ..) => holds,
            Follows::Parted(_) => false,
        }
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
        let mut out = Equality {
            terms: Vec::new(),
            nodes: HashMap::new(),
            apps: Vec::new(),
            parent: Vec::new(),
            size: Vec::new(),
            next: Vec::new(),
            constant: Vec::new(),
            uses: Vec::new(),
            over: Vec::new(),
            signatures: HashMap::new(),
            signed: Vec::new(),
            due: Vec::new(),
            in_due: Vec::new(),
            links: Vec::new(),
            ready: BTreeMap::new(),
            implied: HashMap::new(),
            added: Vec::new(),
            merges: Vec::new(),
            apart: Vec::new(),
            parted: Vec::new(),
            suspect: BTreeSet::new(),
            clashes: Vec::new(),
            watched: ByAtom::default(),
            told: Vec::new(),
            known: ByAtom::default(),
            marks: Vec::new(),
            truth: [NodeId(0), NodeId(1)],
            unstated: Vec::new(),
            work: 0,
        };
        out.truth = [out.add(no, None, true), out.add(yes, None, true)];
        out
    }

    /// The node every application that holds is equal to.
    pub(crate) fn yes(&self) -> NodeId {
        self.truth[1]
    }

    /// The node of the term, where it has one.
    pub(crate) fn node_of(&self, t: TermId) -> Option<NodeId> {
        self.nodes.get(&t).copied()
    }

    /// Each term with a node, in the order the nodes were made.
    pub(crate) fn terms(&self) -> impl Iterator<Item = TermId> + '_ {
        self.terms.iter().copied()
    }

    /// The node of a term that is no application: a constant where it is
    /// one, else a node of which nothing is known.
    pub(crate) fn node(&mut self, t: TermId, constant: bool) -> NodeId {
        self.add(t, None, constant)
    }

    /// The node of the term `t`, `head` applied to `args`: a constant where
    /// it is one, as a text written is.
    pub(crate) fn app(
        &mut self,
        t: TermId,
        (head, args): (Symbol, Box<[NodeId]>),
        constant: bool,
    ) -> NodeId {
        self.add(t, Some((head, args)), constant)
    }

    fn enqueue_due(&mut self, id: NodeId) {
        if !self.in_due[id.0] {
            self.in_due[id.0] = true;
            self.due.push(id);
        }
    }

    fn add(&mut self, t: TermId, app: Option<Signature>, constant: bool) -> NodeId {
        if let Some(&known) = self.nodes.get(&t) {
            return known;
        }
        let id = NodeId(self.apps.len());
        self.in_due.push(false);
        if let Some((_, args)) = &app {
            self.enqueue_due(id);
            for arg in args {
                self.over[arg.0].push(id);
            }
        }
        self.terms.push(t);
        self.nodes.insert(t, id);
        self.over.push(Vec::new());
        self.links.push(Vec::new());
        self.apps.push(app);
        self.parent.push(id);
        self.size.push(1);
        self.next.push(id);
        self.constant.push(constant.then_some(id));
        self.uses.push(Vec::new());
        self.parted.push(Vec::new());
        id
    }

    fn find(&self, n: NodeId) -> NodeId {
        let mut n = n;
        while self.parent[n.0] != n {
            n = self.parent[n.0];
        }
        n
    }

    fn merge(&mut self, a: NodeId, b: NodeId, why: By) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return false;
        }
        // A class with a constant stays the root, so the leaves of a value
        // of a finite sort, which every term of the sort is a side of, are
        // looked at again only where the class went under.
        let constant = |n: NodeId| self.constant[n.0].is_some();
        let (under, over) = match (constant(ra), constant(rb)) {
            (true, false) => (rb, ra),
            (false, true) => (ra, rb),
            _ if self.size[ra.0] <= self.size[rb.0] => (ra, rb),
            _ => (rb, ra),
        };
        let (lower, had) = (self.constant[under.0], self.constant[over.0]);
        self.parent[under.0] = over;
        self.size[over.0] += self.size[under.0];
        if let (Some(one), Some(other)) = (lower, had) {
            self.clashes.push((one, other));
        }
        // The applications over the class that goes under change signature.
        self.wake(under, true);
        self.next.swap(under.0, over.0);
        let at = self.merges.len();
        self.links[a.0].push(at);
        self.links[b.0].push(at);
        self.merges.push(Merge {
            a,
            b,
            why,
            under,
            had,
        });
        true
    }

    /// Puts in `ready` each leaf a node of `class`'s class is a side of
    /// that now follows, and where `resign` holds, makes each application
    /// over one of them due.
    fn wake(&mut self, class: NodeId, resign: bool) {
        let mut n = class;
        loop {
            let over_len = if resign { self.over[n.0].len() } else { 0 };
            let scan = over_len + self.parted[n.0].len() + self.uses[n.0].len();
            self.work = self.work.saturating_add(1 + (scan / 8));
            if resign {
                for at in 0..self.over[n.0].len() {
                    let app = self.over[n.0][at];
                    self.enqueue_due(app);
                }
            }
            self.suspect.extend(self.parted[n.0].iter().copied());
            for at in 0..self.uses[n.0].len() {
                let atom = self.uses[n.0][at];
                self.look(atom);
            }
            n = self.next[n.0];
            if n == class {
                return;
            }
        }
    }

    /// Puts the leaf in `ready` where it is not told and the classes make
    /// it follow: its sides are of one class for some truth, or of the
    /// classes of two constants.
    fn look(&mut self, atom: Var) {
        let Some(&leaf) = self.watched.get(atom) else {
            return;
        };
        if self.known.contains(atom) || self.ready.contains_key(&atom) {
            return;
        }
        let joined = |holds: bool| {
            let (a, b) = self.sides(leaf, holds)?;
            (self.find(a) == self.find(b)).then_some(Follows::Joined(holds, a, b))
        };
        let parted = || {
            let Equation::Same(a, b) = leaf else {
                return None;
            };
            let (ca, cb) = (self.constant_of(a)?, self.constant_of(b)?);
            (ca != cb).then_some(Follows::Parted([(a, ca), (b, cb)]))
        };
        if let Some(follows) = [true, false].into_iter().find_map(joined).or_else(parted) {
            self.ready.insert(atom, follows);
            self.added.push(atom);
        }
    }

    /// The constant of the node's class, where it has one.
    fn constant_of(&self, n: NodeId) -> Option<NodeId> {
        self.constant[self.find(n).0]
    }

    /// Signs each application due by the classes of its arguments, and
    /// merges it with the application of the same signature, until none is
    /// due. A signature the table holds of an application whose signature
    /// has since changed names a class that went under, so the classes
    /// read never find it.
    fn close(&mut self) {
        while let Some(app) = self.due.pop() {
            self.in_due[app.0] = false;
            let Some((head, args)) = &self.apps[app.0] else {
                continue;
            };
            self.work = self.work.saturating_add(1 + (args.len() / 4));
            let signature = (*head, args.iter().map(|&a| self.find(a)).collect());
            if let Some(&first) = self.signatures.get(&signature) {
                self.merge(first, app, By::Congruent);
            } else {
                self.signatures.insert(signature.clone(), app);
                self.signed.push(signature);
            }
        }
    }

    /// The merges that make each pair one, of nodes of one class, with the
    /// merges their congruences rest on, in the order they were made.
    fn merged(&self, pairs: &[(NodeId, NodeId)]) -> Vec<Link> {
        let mut used = BTreeSet::new();
        let mut asks = pairs.to_vec();
        while let Some((from, to)) = asks.pop() {
            for i in self.path(from, to) {
                if !used.insert(i) {
                    continue;
                }
                let m = &self.merges[i];
                if let By::Congruent = m.why {
                    let args = |n: NodeId| self.apps[n.0].iter().flat_map(|app| app.1.iter());
                    asks.extend(args(m.a).copied().zip(args(m.b).copied()));
                }
            }
        }
        // A congruence was merged after its arguments were, so in the order
        // of merging each follows what it rests on.
        let link = |i: usize| {
            let m = &self.merges[i];
            Link {
                a: self.terms[m.a.0],
                b: self.terms[m.b.0],
                by: m.why,
            }
        };
        used.into_iter().map(link).collect()
    }

    /// The chain of the merges that make each pair one, to the two ends.
    fn chain(&self, pairs: &[(NodeId, NodeId)], (a, b): (NodeId, NodeId)) -> Chain {
        Chain {
            links: self.merged(pairs),
            ends: (self.terms[a.0], self.terms[b.0]),
        }
    }

    /// The merges on the one path from `from` to `to`, from `to` back.
    fn path(&self, from: NodeId, to: NodeId) -> Vec<usize> {
        let mut back: HashMap<NodeId, (NodeId, usize)> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            if n == to {
                break;
            }
            for &i in &self.links[n.0] {
                let m = &self.merges[i];
                let other = if m.a == n { m.b } else { m.a };
                if other != from && !back.contains_key(&other) {
                    back.insert(other, (n, i));
                    queue.push_back(other);
                }
            }
        }
        let (mut out, mut n) = (Vec::new(), to);
        while let Some(&(before, i)) = back.get(&n) {
            out.push(i);
            n = before;
        }
        out
    }

    /// The two nodes a leaf holds equal where it has the truth `holds`, or
    /// `None` where it then holds two apart.
    fn sides(&self, leaf: Equation, holds: bool) -> Option<(NodeId, NodeId)> {
        match leaf {
            Equation::Same(a, b) => holds.then_some((a, b)),
            Equation::Holds(n) => Some((n, self.truth[usize::from(holds)])),
        }
    }

    /// The proof that the leaf follows: what refutes it said the other way.
    fn follows(&self, atom: Var, follows: Follows) -> Proof {
        let leaf = |holds| Lit::new(atom, holds);
        // The leaf said the other way joins its two sides.
        let said = |holds, a: NodeId, b: NodeId| Link {
            a: self.terms[a.0],
            b: self.terms[b.0],
            by: By::Said(leaf(holds)),
        };
        match follows {
            Follows::Joined(holds, a, b) => match self.watched.get(atom) {
                Some(Equation::Holds(_)) => {
                    let other = self.truth[usize::from(!holds)];
                    let mut chain = self.chain(&[(a, b)], (other, b));
                    chain.links.insert(0, said(!holds, other, a));
                    Proof::Constants(chain)
                }
                _ => Proof::Apart {
                    chain: self.chain(&[(a, b)], (a, b)),
                    said: leaf(false),
                },
            },
            Follows::Parted([(a, ca), (b, cb)]) => {
                let mut chain = self.chain(&[(ca, a), (b, cb)], (ca, cb));
                chain.links.insert(0, said(true, a, b));
                Proof::Constants(chain)
            }
        }
    }
}

impl TheoryLeaf for Equation {
    type Of = Equality;
}

impl Theory for Equality {
    type TheoryLeaf = Equation;

    fn watch(&mut self, atom: Var, leaf: Equation) -> Checked<()> {
        self.watched.insert(atom, leaf);
        match leaf {
            Equation::Same(a, b) => {
                self.uses[a.0].push(atom);
                self.uses[b.0].push(atom);
            }
            Equation::Holds(n) => self.uses[n.0].push(atom),
        }
        self.look(atom);
        Ok(())
    }
}

impl Told for Equality {
    fn assert(&mut self, said: Lit) {
        let Some(&leaf) = self.watched.get(said.var()) else {
            return;
        };
        match (leaf, self.sides(leaf, said.sign())) {
            (_, Some((a, b))) => {
                self.merge(a, b, By::Said(said));
            }
            (Equation::Same(a, b), None) => {
                let at = self.apart.len();
                self.apart.push((a, b, said));
                self.parted[a.0].push(at);
                self.parted[b.0].push(at);
                self.suspect.insert(at);
            }
            (Equation::Holds(_), None) => {}
        }
        if self.known.insert(said.var(), ()).is_none() {
            self.told.push(said.var());
        }
        self.ready.remove(&said.var());
    }

    fn push(&mut self) {
        self.marks.push(Level {
            merges: self.merges.len(),
            apart: self.apart.len(),
            clashes: self.clashes.len(),
            told: self.told.len(),
            added: self.added.len(),
            signed: self.signed.len(),
            apps: self.apps.len(),
            due: self.due.as_slice().into(),
        });
    }

    fn pop(&mut self, levels: usize) {
        let keep = self.marks.len().saturating_sub(levels);
        let Some(mark) = self.marks.drain(keep..).next() else {
            return;
        };
        for m in self.merges.drain(mark.merges..).rev() {
            let over = self.parent[m.under.0];
            self.size[over.0] -= self.size[m.under.0];
            self.parent[m.under.0] = m.under;
            self.constant[over.0] = m.had;
            self.next.swap(m.under.0, over.0);
            self.links[m.a.0].pop();
            self.links[m.b.0].pop();
        }
        self.clashes.truncate(mark.clashes);
        for signature in self.signed.drain(mark.signed..) {
            self.signatures.remove(&signature);
        }
        // The applications made since stay, and are signed again.
        for app in self.due.drain(..) {
            self.in_due[app.0] = false;
        }
        for &app in &mark.due {
            self.enqueue_due(app);
        }
        for app in (mark.apps..self.apps.len()).map(NodeId) {
            if self.apps[app.0].is_some() {
                self.enqueue_due(app);
            }
        }
        for &(a, b, _) in self.apart.get(mark.apart..).unwrap_or_default() {
            self.parted[a.0].pop();
            self.parted[b.0].pop();
        }
        self.apart.truncate(mark.apart);
        self.suspect.retain(|&at| at < mark.apart);
        // What the level found to follow, or told, is looked at again.
        let mut again: Vec<Var> = self.added.drain(mark.added..).collect();
        for atom in self.told.drain(mark.told..) {
            self.known.remove(atom);
            again.push(atom);
        }
        self.work = self.work.saturating_add(again.len().div_ceil(4));
        for atom in again {
            self.ready.remove(&atom);
            self.look(atom);
        }
    }
}

/// Equality decides its leaves at every step of the search, and implies
/// the leaves the classes make follow.
impl Steps for Equality {
    fn step(&mut self, implied: &mut Vec<Lit>) -> Consistency {
        self.check().then(|| {
            self.work = self.work.saturating_add(self.ready.len());
            for (&atom, &why) in &self.ready {
                implied.push(Lit::new(atom, why.holds()));
                self.implied.insert(atom, why);
            }
            Consistency::Consistent
        })
    }

    /// The merges that made the leaf follow are on the trail as long as
    /// the leaf is, and two nodes of one class are joined by one path.
    fn explain(&self, leaf: Lit) -> Option<Proof> {
        let why = *self.implied.get(&leaf.var())?;
        (why.holds() == leaf.sign()).then(|| self.follows(leaf.var(), why))
    }

    fn settle(&mut self) -> Consistency {
        self.check()
    }

    fn work(&mut self) -> u64 {
        u64::try_from(std::mem::take(&mut self.work)).unwrap_or(u64::MAX)
    }
}

/// A finite term entering equality is one of its sort's values.
impl Enters for Equality {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if let SortForm::Fin(sort) = store.sort(t).0
            && !store.is_constant(t)
        {
            self.unstated.push(Axiom::Domain { t, sort });
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        Ok(std::mem::take(&mut self.unstated))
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
        let sort = held.store().sort(t);
        // The value of the constant of the term's class, where it has one.
        let constant = || {
            let constant = self.node_of(t).and_then(|n| self.constant_of(n))?;
            let value = held.store().constant(self.terms[constant.0]);
            Some(
                value
                    .map(ConstantValue::value)
                    .ok_or(Unanswered::from(Defect::UNREAD)),
            )
        };
        // A finite term or a char equality never met is free.
        let free = || Ok(Value::default(sort));
        match sort.0 {
            SortForm::Bool => {
                let applied = held.store().app(t).is_some();
                applied.then(|| Ok(Value::Bool(held.holds(t))))
            }
            SortForm::Any(_) => Some(Ok(Value::opaque(Opaque::of(held.class(t), t)))),
            SortForm::Fin(_) => Some(constant().unwrap_or_else(free)),
            // A char that is no char written is one written nowhere.
            SortForm::Char => Some(match self.node_of(t) {
                Some(node) => {
                    constant().unwrap_or_else(|| Ok(Value::Char(unwritten(self.class(node)))))
                }
                None => free(),
            }),
            // Another theory values the terms of these sorts.
            SortForm::Num(_)
            | SortForm::Time
            | SortForm::Set(_)
            | SortForm::Seq(_)
            | SortForm::Map(_) => None,
        }
    }
}

impl Equality {
    /// The class of the node: two nodes have one class exactly where the
    /// leaves said hold them equal.
    pub(crate) fn class(&self, of: NodeId) -> usize {
        self.find(of).0
    }

    fn check(&mut self) -> Consistency {
        self.close();
        if let Some(&(one, other)) = self.clashes.first() {
            let chain = self.chain(&[(one, other)], (one, other));
            return Consistency::Conflict(Proof::Constants(chain));
        }
        // A pair no merge reached since it was found apart is apart still.
        self.work = self.work.saturating_add(self.suspect.len().div_ceil(4));
        for &at in &self.suspect {
            let (a, b, said) = self.apart[at];
            if self.find(a) == self.find(b) {
                let chain = self.chain(&[(a, b)], (a, b));
                return Consistency::Conflict(Proof::Apart { chain, said });
            }
        }
        self.suspect.clear();
        Consistency::Consistent
    }
}
