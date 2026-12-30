//! Finite collections: membership, a body over every member, that two sets
//! are one, and size.
//!
//! Membership is a predicate of equality, so equal members of equal sets
//! agree. A model gives each set the members the search holds in it and no
//! other. The theory compares what the search held of each of its leaves
//! with what the leaf evaluates to in that model, and where the two differ
//! it states a fact, valid of every finite set, that rules the difference
//! out:
//!
//! - an `every` held true that fails of a member the model has: the body at
//!   that member;
//! - an `every` held false that no member fails: a member that fails it,
//!   which the search first tries as each member the set has, so a model
//!   with fewer members is met before one with more;
//! - two sets held apart that have the same members: a member of exactly
//!   one;
//! - a size held below the count of members the model has: that those
//!   members, where they are distinct, make the size at least their count;
//! - a size held above it: for each `n` up to the size, the set's `n`th
//!   member, in the set and unlike those before it, which the search first
//!   tries as each member the set has;
//! - a size held above it and above the size of another set that has each
//!   of those members, where inequalities relate the two sizes: a member of
//!   the larger set that is not in the other.
//!
//! Four facts are stated of a term when it enters the tree: a size is at
//! least 0, a size is at most the count of the member sort's values, a set
//! that is within another is no larger, and is the other where the sizes
//! are equal, and a member of a set an operation makes (a union, an
//! intersection, a difference, the members written or a range of ints) is
//! what the operation says. Against a model, a value such a set has that
//! the search holds in no set of its class is stated a member of it. The
//! fact names the value by a term that has it where there is one. In a
//! range that is an input, a place where two sequences differ, or a place
//! at which a sequence is read that an `every` over the range reads at its
//! member, and else the number.
//!
//! A question is decided where the search ends with no model, or with a
//! model no leaf differs in. That is every question whose bodies name no
//! member beyond the bound one, and whose sizes are compared with numbers
//! or with the sizes of sets one within the other. A body that names a new
//! member for each member, and sizes of sets that overlap with neither
//! within the other, may raise facts without end, and the question then
//! ends at a named limit.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

use fair_base::OutOfRange;

use crate::answer::{Checked, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, Holder, OpSet};
use crate::generations::Generations;
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{SeqOp, SetOp, Symbol};
use crate::store::node::{Chosen, EqualityLeaf, Node, Unfolds};
use crate::store::sort::held::Sort;
use crate::store::sort::{BoolS, SortForm, TermId};
use crate::store::term::{SortUniverse, Store, Telling};
use crate::store::value::Value;
use crate::theory::{Enters, Levels, Lit, Reads, Refines, Theory, TheoryLeaf, Told, Var};

/// The most members one set is given by name to reach its size, past those
/// the model holds in it.
const MOST_MEMBERS: i128 = 32;

/// That the body holds of every member of the set, with `var` for the
/// member. `leaf` is the term that states it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Every {
    pub(crate) leaf: TermId,
    pub(crate) set: TermId,
    pub(crate) var: TermId,
    pub(crate) body: TermId,
}

/// That two sets of members of the sort `of` are one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SetsSame {
    pub(crate) leaf: TermId,
    pub(crate) sets: (TermId, TermId),
    pub(crate) of: Sort,
}

/// That the member is in the set.
#[derive(Clone, Copy)]
pub(crate) struct Inside {
    pub(crate) leaf: TermId,
    pub(crate) member: TermId,
    pub(crate) set: TermId,
}

impl TheoryLeaf for Every {
    type Of = Sets;
}

/// The one leaf of the collections is an `every`. A membership and an
/// equality of two sets are leaves of equality, which the collections read
/// from equality's own model.
impl Theory for Sets {
    type TheoryLeaf = Every;

    fn watch(&mut self, atom: Var, leaf: Every) -> Checked<()> {
        self.atoms.insert(atom, leaf.leaf);
        self.every.push(leaf);
        self.unread.push(leaf);
        Ok(())
    }
}

impl Told for Sets {
    fn assert(&mut self, said: Lit) {
        if let Some(&leaf) = self.atoms.get(&said.var()) {
            self.said.insert(leaf, said.sign());
            self.trail.tell(leaf);
        }
    }

    fn push(&mut self) {
        self.trail.open();
    }

    fn pop(&mut self, levels: usize) {
        for leaf in self.trail.forget(levels).into_iter().flatten() {
            self.said.remove(&leaf);
        }
    }
}

/// A size term in the tree, of a set of members of `of`.
#[derive(Clone, Copy)]
struct SizeTerm {
    size: TermId,
    of: Sort,
    /// How many of the set's members have a name by their place.
    nth: i128,
}

/// A set stated within another by an `every` leaf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Within {
    pub(crate) leaf: TermId,
    pub(crate) inner: TermId,
    pub(crate) outer: TermId,
}

/// Where a model's evaluation differs from what the search held of a leaf
/// of the collections.
pub(crate) enum Differs {
    /// The `every` was held true and fails of these members' values.
    Fails { every: Every, members: Vec<TermId> },
    /// The `every` was held false and none of these members, all the
    /// model holds in its set, fails it.
    NoneFails { every: Every, members: Vec<TermId> },
    /// The two sets were held apart and have the same members.
    NoneTells(SetsSame),
    /// The set's size was held below the count of these members, which the
    /// model holds in it and distinct.
    Below { set: TermId, members: Vec<TermId> },
    /// The set's size was held at this, above the count of these members,
    /// which the model holds in it.
    Above {
        set: TermId,
        held: i128,
        members: Vec<TermId>,
    },
    /// The set was held larger than another, which has each member the model
    /// holds in it.
    Larger { set: TermId, than: TermId },
    /// The set an operation makes has the member's value, which the search
    /// does not hold in it.
    Missing { set: OpSet, member: Holder },
    /// A ground term of a registered sort-universe satisfies its type predicate
    /// and violates a held-true `every`, yet is absent from the universe set.
    UniverseMissing {
        every: Every,
        univ: SortUniverse,
        member: TermId,
    },
    /// A held-true `every` whose body contains a nested `SortUniverse` evaluated
    /// vacuously true over an unpopulated universe; instantiate its members so
    /// the inner universe quantifier enters `Sets`.
    UniverseEnter { every: Every, members: Vec<TermId> },
    /// A held-true `every` over a type is not said of a term that saying it of others
    /// led to, past the bound.
    Deeper,
}

/// The theory of finite collections: its leaves in the tree, and the facts
/// it has stated of them.
#[derive(Default)]
pub(crate) struct Sets {
    every: Vec<Every>,
    /// The term of each `every` leaf, by its place in the search.
    atoms: HashMap<Var, TermId>,
    /// The truth each `every` leaf was told, and the leaves by the level
    /// they were told at.
    said: HashMap<TermId, bool>,
    trail: Levels<TermId>,
    /// The equalities of two sets in the tree.
    alike: Vec<SetsSame>,
    /// The memberships in the tree.
    inside: Vec<Inside>,
    /// The size term of each set that has one in the tree.
    sized: BTreeMap<TermId, SizeTerm>,
    /// The sets whose size has not had its own facts stated.
    unstated: Vec<TermId>,
    /// The `every` leaves whose bodies were not yet read for a set the
    /// member is stated in.
    unread: Vec<Every>,
    within: Vec<Within>,
    /// The `every` leaves whose sets had their sizes compared.
    compared: HashSet<TermId>,
    /// The `every` leaves and members an instance was stated of.
    done: HashSet<(TermId, TermId)>,
    /// How far each `every` over a type has led.
    generations: Generations,
    /// The leaves a witness was stated of.
    witnessed: HashSet<TermId>,
    /// The sets and members a size from below was stated of.
    counted: HashSet<(TermId, Vec<TermId>)>,
    /// The `(set, count)` pairs for which `size(set) <= count` has been tried.
    capped: HashSet<(TermId, i128)>,
    /// Another set whose size an inequality in the tree reads beside the
    /// set's own. Sets that lead to one set are one group.
    beside: HashMap<TermId, TermId>,
    /// The pairs of sets the first was stated to have a member outside the
    /// second where it is larger.
    outside: HashSet<(TermId, TermId)>,
    /// The facts of the memberships that entered, not yet stated.
    facts: Vec<Axiom>,
    /// The `every` leaves over a type that a law tells at the values their calls have.
    by_calls: HashSet<TermId>,
    /// The `(univ_set, member)` pairs for which `Axiom::UniverseAt` has been stated.
    universe_done: HashSet<(TermId, TermId)>,
    /// The sets an operation makes in the tree.
    made: Vec<OpSet>,
    /// The sequences in the tree read at each int.
    places: HashMap<TermId, Vec<TermId>>,
    /// The sequences an `every` over the set reads at its member.
    read_at: HashMap<TermId, Vec<TermId>>,
}

impl Sets {
    /// Notes the set an `every` states its own set within: a body that
    /// states the member is in another set.
    fn read<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, every: Every) {
        let Every {
            leaf,
            set,
            var,
            body,
        } = every;
        for part in store.conjuncts(body) {
            if let Some(app) = store.app(part)
                && matches!(app.head(), Symbol::Member)
                && let &[member, outer] = app.args()
                && member == var
                && store.get(outer).free.is_empty()
            {
                self.within.push(Within {
                    leaf,
                    inner: set,
                    outer,
                });
            }
        }
        if store.sort(var) == Sort::INT {
            let (mut seen, mut next) = (HashSet::from([body]), vec![body]);
            while let Some(part) = next.pop() {
                if let Some((SeqOp::At, &[seq, place])) = store.seq_app(part)
                    && place == var
                    && store.get(seq).free.is_empty()
                {
                    self.read_at.entry(set).or_default().push(seq);
                }
                let parts = Store::<K>::parts(&store.get(part).node);
                next.extend(parts.into_iter().filter(|&part| seen.insert(part)));
            }
        }
    }
}

impl Sets {
    /// Puts the sets whose sizes the inequality `leaf` reads in one group.
    fn relates<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, leaf: TermId) {
        let Node::AtMost(form) = &store.get(leaf).node else {
            return;
        };
        let mut sized = (form.sides().holds.vars())
            .filter_map(|var| store.app(var.id))
            .filter(|app| matches!(app.head(), Symbol::Size))
            .filter_map(|app| app.args().first().copied());
        if let Some(first) = sized.next() {
            for set in sized {
                let (group, other) = (self.group(first), self.group(set));
                if group != other {
                    self.beside.insert(other, group);
                }
            }
        }
    }

    /// The set that stands for the group of `set`.
    fn group(&self, mut set: TermId) -> TermId {
        while let Some(&next) = self.beside.get(&set) {
            set = next;
        }
        set
    }
}

/// The set an operation makes, where the term `set` is one.
fn made_by<K: Clone + Eq + Hash>(store: &Store<K>, set: TermId) -> Option<OpSet> {
    let app = store.app(set)?;
    let Symbol::Set(op) = app.head() else {
        return None;
    };
    Some(OpSet {
        set,
        op,
        args: app.args().into(),
    })
}

/// The collections read a membership and an equality of two sets, which
/// are leaves of equality, and a size, an application of equality.
impl Enters for Sets {
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, leaf: TermId) {
        self.generations.bring(store, leaf, 0);
        match store.get(leaf).node.equality_leaf() {
            Some(EqualityLeaf::Same(a, b)) => {
                if let Some((_, of)) = store.member_sort(a) {
                    self.alike.push(SetsSame {
                        leaf,
                        sets: (a, b),
                        of,
                    });
                }
            }
            Some(EqualityLeaf::Holds(app)) => {
                if matches!(app.head(), Symbol::Member)
                    && let &[member, set] = app.args()
                {
                    self.inside.push(Inside { leaf, member, set });
                }
            }
            None => self.relates(store, leaf),
        }
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        let Some(app) = store.app(t) else {
            return;
        };
        self.generations.bring(store, t, 0);
        let (head, args) = (app.head(), app.args());
        if matches!(head, Symbol::Size)
            && let &[set] = args
            && let Some((_, of)) = store.member_sort(set)
            && let Entry::Vacant(new) = self.sized.entry(set)
        {
            new.insert(SizeTerm {
                size: t,
                of,
                nth: 0,
            });
            self.unstated.push(set);
        }
        // A membership of a set an operation makes is what it says.
        if matches!(head, Symbol::Member)
            && let &[member, set] = args
            && let Some(set) = made_by(store, set)
        {
            self.facts.push(Axiom::OpMember { member, set });
        }
        if store.telling == Telling::AsFits
            && matches!(head, Symbol::Member)
            && let &[member, set] = args
            && let Some(univ) = store.universe_of(set)
            && self.universe_done.insert((set, member))
        {
            self.facts.push(Axiom::UniverseAt { univ, member });
        }
        if let Some((SeqOp::At, &[seq, place])) = store.seq_app(t) {
            self.places.entry(place).or_default().push(seq);
        }
        if let Symbol::Set(op) = head {
            self.made.push(OpSet {
                set: t,
                op,
                args: args.into(),
            });
        }
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>) -> Checked<Vec<Axiom>> {
        let mut out = std::mem::take(&mut self.facts);
        for every in std::mem::take(&mut self.unread) {
            self.read(store, every);
            if store.telling == Telling::AsFits
                && let Some(laws) = store.laws_over_types(every.leaf)
            {
                let every = every.leaf;
                self.by_calls.insert(every);
                out.extend(laws.into_iter().map(|law| Axiom::OverTypes { every, law }));
            }
        }
        for set in std::mem::take(&mut self.unstated) {
            let Some(&SizeTerm { of, .. }) = self.sized.get(&set) else {
                continue;
            };
            out.push(Axiom::SizeFloor(set));
            if store.count_of(of).is_some() {
                out.push(Axiom::SizeCeiling(set));
            }
            out.extend(store.image(set).map(Axiom::Image));
            if let Some(op) = made_by(store, set)
                && matches!(op.op, SetOp::Range(_))
                && let &[from, to] = &*op.args
            {
                out.push(Axiom::RangeSize { set, from, to });
            }
        }
        for &within in &self.within {
            let sized =
                self.sized.contains_key(&within.inner) || self.sized.contains_key(&within.outer);
            if sized && self.compared.insert(within.leaf) {
                out.push(Axiom::Within(within));
            }
        }
        Ok(out)
    }
}

/// The collections value a set by the members the search holds in a set
/// of its class.
impl Reads for Sets {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        let SortForm::Set(_) = held.store().sort(t).0 else {
            return None;
        };
        Some(Ok(Value::Set(held.members(t))))
    }
}

/// Whether every range is tried at the int `t` where it holds its value: an
/// input, or the place where two sequences differ.
fn names_a_place<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> bool {
    let Node::Own(own) = &store.get(t).node else {
        return false;
    };
    let same = |of: TermId| match &store.get(of).node {
        Node::Same(same) => Some(same.sides().0),
        _ => None,
    };
    let differ = own.fails_witness_of().and_then(same);
    !own.is_witness() || differ.is_some_and(|side| store.element_sort(side).is_some())
}

/// A term that has `value`, a value the set `made` has: a member written or a
/// member of an operand. A range names none.
fn holding<K: Clone + Eq + Hash>(
    held: &Reader<'_, K>,
    of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
    made: &OpSet,
    value: &Value,
) -> Option<TermId> {
    match made.op {
        SetOp::Listed(_) => {
            (made.args.iter().copied()).find(|&x| held.held(x).as_ref() == Ok(value))
        }
        SetOp::Range(_) => None,
        SetOp::Combined(_) => (made.args.iter()).find_map(|&from| of(from).get(value).copied()),
    }
}

impl Refines for Sets {
    type Differs = Differs;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    fn is_binding(differs: &Differs) -> bool {
        matches!(
            differs,
            Differs::UniverseMissing { .. } | Differs::UniverseEnter { .. }
        )
    }

    fn is_left(differs: &Differs) -> bool {
        matches!(differs, Differs::Deeper)
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Differs>, Unanswered> {
        let mut eval = Eval::new(store, model);
        // Each member the search holds in a set, with its value.
        let mut members: Vec<(Inside, Value)> = Vec::new();
        for &inside in self.inside.iter().filter(|i| held.holds(i.leaf)) {
            members.push((inside, held.held(inside.member)?));
        }
        // The members of a set by value, those said of the set itself first,
        // then those said of another set equality holds one with it. A set's
        // value is its class's members, and a fact of one of them is of the
        // set only through such a membership.
        let of = |set: TermId| -> BTreeMap<Value, TermId> {
            let own = members.iter().filter(|m| m.0.set == set);
            let other = members
                .iter()
                .filter(|m| m.0.set != set && held.one(m.0.set, set));
            let mut out = BTreeMap::new();
            for (inside, value) in own.chain(other) {
                match out.entry(value.clone()) {
                    Entry::Vacant(slot) => {
                        slot.insert(inside.member);
                    }
                    Entry::Occupied(mut slot) => {
                        if matches!(&store.get(inside.member).node, Node::Own(own) if !own.is_witness())
                            && !matches!(&store.get(*slot.get()).node, Node::Own(own) if !own.is_witness())
                        {
                            slot.insert(inside.member);
                        }
                    }
                }
            }
            out
        };
        let (mut out, reads) = (Vec::new(), held.reads());
        self.every_differs(store, (held, model), &mut eval, &members, &of, &mut out)?;
        let both = |same: &&SetsSame| reads.term(same.sets.0) && reads.term(same.sets.1);
        for &same in self.alike.iter().filter(both) {
            let SetsSame { leaf, sets, .. } = same;
            let apart = !held.one(sets.0, sets.1) && !self.witnessed.contains(&leaf);
            if apart && eval.value(sets.0)? == eval.value(sets.1)? {
                out.push(Differs::NoneTells(same));
            }
        }
        self.sized_differs(store, held, &of, &mut out)?;
        self.made_differs(store, held, &mut eval, &of, &mut out)?;
        Ok(out)
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        let mut out = Vec::new();
        match differs {
            Differs::Fails { every, members } | Differs::UniverseEnter { every, members } => {
                for member in members {
                    self.say_at(store, (every, member), &mut out)?;
                }
            }
            Differs::Deeper => {}
            Differs::NoneFails { every, members } => {
                self.witnessed.insert(every.leaf);
                out.push(Axiom::EveryWitness(every));
                let witness = store.witness(store.sort(every.var), every.leaf, Chosen::Fails);
                Self::tried_as(store, witness, &members, &mut out);
            }
            Differs::NoneTells(same) => {
                self.witnessed.insert(same.leaf);
                out.push(Axiom::SetsTold(same));
            }
            Differs::Below { set, members } => {
                self.counted.insert((set, members.clone()));
                out.push(Axiom::CountBelow { set, members });
            }
            Differs::Above { set, held, members } => {
                let Some(sized) = self.sized.get_mut(&set) else {
                    return Ok(out);
                };
                let known = i128::try_from(members.len()).map_err(|_| OutOfRange)?;
                if held.saturating_sub(known) > 2 && self.capped.insert((set, known)) {
                    let bound = store.int(known);
                    let cap = store.at_most(sized.size, bound)?;
                    out.push(Axiom::Either(cap));
                    return Ok(out);
                }
                if made_by(store, set).is_some_and(|op| matches!(op.op, SetOp::Range(_))) {
                    return Ok(out);
                }
                let (of, from) = (sized.of, sized.nth);
                let target = if held.saturating_sub(known) > 2 {
                    known.saturating_add(1).min(held).max(from)
                } else {
                    held
                };
                if target > MOST_MEMBERS {
                    return Err(Unknown::limit(Limit::Members).into());
                }
                sized.nth = target;
                for n in (from + 1).max(1)..=target {
                    let n = u32::try_from(n).map_err(|_| OutOfRange)?;
                    out.push(Axiom::Nth { set, n });
                    let member = store.witness(of, set, Chosen::Nth(n));
                    Self::tried_as(store, member, &members, &mut out);
                }
            }
            Differs::Larger { set, than } => {
                self.outside.insert((set, than));
                out.push(Axiom::Larger { set, than });
            }
            Differs::Missing { set, member } => {
                let member = member.term(store)?;
                out.push(Axiom::OpMember { member, set });
            }
            Differs::UniverseMissing {
                every,
                univ,
                member,
            } => {
                if self.universe_done.insert((univ.set, member)) {
                    out.push(Axiom::UniverseAt { univ, member });
                }
                self.say_at(store, (every, member), &mut out)?;
            }
        }
        Ok(out)
    }
}

/// Where what is told is told as it fits, leaves of `all` those at whose `value` the
/// `body` of a statement of `var` fails with a value for each call it comes to: where
/// there is one, or givens are left to tell.
fn keep_fitting<K: Clone + Eq + Hash, T>(
    store: &Store<K>,
    (held, model): (&Reader<'_, K>, &Valuation),
    (var, body): (TermId, TermId),
    all: &mut Vec<T>,
    mut value: impl FnMut(&T) -> Option<Value>,
) {
    if store.telling != Telling::AsFits {
        return;
    }
    let mut fits = |one: &T| {
        let mut at = held.computing(model, None);
        value(one).is_some_and(|value| at.holds_at(var, value, body) == Ok(false))
            && !at.reads_untold_call()
    };
    let fit: Vec<bool> = all.iter().map(&mut fits).collect();
    if store.few.is_some() || fit.contains(&true) {
        let mut fit = fit.into_iter();
        all.retain(|_| fit.next() == Some(true));
    }
}

impl Sets {
    /// States what `every` says of `member`, once. Over a type, the terms that this
    /// brings in are of the type too, so it counts how far each is from the question.
    fn say_at<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        (every, member): (Every, TermId),
        out: &mut Vec<Axiom>,
    ) -> Checked<()> {
        if !self.done.insert((every.leaf, member)) {
            return Ok(());
        }
        if store.universe_of(every.set).is_some() {
            let holds = store.subst(every.body, every.var, member)?;
            self.generations.bring(store, every.leaf, 0);
            self.generations.bring(store, member, 0);
            let generation = self.generations.deepest(store, member) + 1;
            self.generations.bring(store, holds, generation);
        }
        out.push(Axiom::EveryAt { every, member });
        Ok(())
    }

    /// Whether an `every` over `set` is not said of `member`, being over a type and
    /// having led to the member itself.
    fn is_deeper<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (set, member): (TermId, TermId),
    ) -> bool {
        store.universe_of(set).is_some()
            && self.generations.deepest(store, member) >= Unfolds::Said.generations()
    }

    fn every_differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (held, model): (&Reader<'_, K>, &Valuation),
        eval: &mut Eval<'_, K>,
        members: &[(Inside, Value)],
        of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        let reads = held.reads();
        for &every in self.every.iter().filter(|every| reads.term(every.leaf)) {
            let Every {
                leaf,
                set,
                var,
                body,
            } = every;
            let Some(&said) = self.said.get(&leaf) else {
                continue;
            };
            if said && self.by_calls.contains(&leaf) {
                continue;
            }
            let found = eval.of::<BoolS>(leaf)?;
            if said {
                let present = of(set);
                let near = |members: &mut Vec<TermId>| {
                    let all = members.len();
                    members.retain(|&member| !self.is_deeper(store, (set, member)));
                    (members.len() < all).then_some(Differs::Deeper)
                };
                if !found {
                    let mut fails = Vec::new();
                    for (value, member) in &present {
                        if !eval.holds_at(var, value.clone(), body)? {
                            if !self.done.contains(&(leaf, *member)) {
                                fails.push(*member);
                            } else if let Some((alt, _)) = members.iter().find(|(m, v)| {
                                v == value
                                    && (m.set == set || held.one(m.set, set))
                                    && !self.done.contains(&(leaf, m.member))
                            }) {
                                fails.push(alt.member);
                            }
                        }
                    }
                    keep_fitting(store, (held, model), (var, body), &mut fails, |member| {
                        eval.value(*member).ok()
                    });
                    out.extend(near(&mut fails));
                    if !fails.is_empty() {
                        out.push(Differs::Fails {
                            every,
                            members: fails,
                        });
                    }
                } else if store.contains_universe(body) {
                    let mut enter = Vec::new();
                    for (value, member) in &present {
                        if !self.done.contains(&(leaf, *member)) {
                            enter.push(*member);
                        } else if let Some((alt, _)) = members.iter().find(|(m, v)| {
                            v == value
                                && (m.set == set || held.one(m.set, set))
                                && !self.done.contains(&(leaf, m.member))
                        }) {
                            enter.push(alt.member);
                        }
                    }
                    out.extend(near(&mut enter));
                    if !enter.is_empty() {
                        out.push(Differs::UniverseEnter {
                            every,
                            members: enter,
                        });
                    }
                }
                if let Some(univ) = store.universe_of(set)
                    && body != univ.given
                    && body != univ.holds
                {
                    self.over_a_type(store, (held, model), eval, (every, univ), &present, out);
                }
            } else if !said && found && !self.witnessed.contains(&leaf) {
                let members = of(set).into_values().collect();
                out.push(Differs::NoneFails { every, members });
            }
        }
        Ok(())
    }

    /// The terms of the type `univ` is of that `every`, held true, is not said
    /// of and fails at in the model. Where statements tell a wrong call, each
    /// call has its own value here, and with one left wrong the first term it
    /// fails at tells that this one is wrong.
    fn over_a_type<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (held, model): (&Reader<'_, K>, &Valuation),
        eval: &mut Eval<'_, K>,
        (every, univ): (Every, SortUniverse),
        present: &BTreeMap<Value, TermId>,
        out: &mut Vec<Differs>,
    ) {
        let Every {
            leaf, var, body, ..
        } = every;
        let of = store.sort(univ.var);
        let is_nested = store.contains_universe(body);
        let (mut values, mut terms) = (HashSet::new(), HashSet::new());
        let mut computed = held.computing(model, None);
        let mut untold: Vec<_> = (held.wrong().iter())
            .map(|wrong| held.computing(model, Some(wrong)))
            .collect();
        let (mut missing, mut deeper) = (Vec::new(), None);
        for member in held.terms().chain(model.atom_terms()) {
            if !terms.insert(member)
                || store.sort(member) != of
                || !store.get(member).free.is_empty()
                || self.done.contains(&(leaf, member))
            {
                continue;
            }
            let Ok(value) = held.held(member).or_else(|_| eval.value(member)) else {
                continue;
            };
            if present.contains_key(&value) || !values.insert(value.clone()) {
                continue;
            }
            let is_of_it = [univ.given, univ.holds]
                .into_iter()
                .all(|asks| eval.holds_at(univ.var, value.clone(), asks) != Ok(false));
            if !is_of_it {
                continue;
            }
            let fails = is_nested || computed.holds_at(var, value.clone(), body) != Ok(true);
            let left = untold.len();
            if !fails {
                untold.retain_mut(|one| one.holds_at(var, value.clone(), body) != Ok(false));
            }
            if !fails && untold.len() == left {
                continue;
            }
            if self.is_deeper(store, (every.set, member)) {
                // Another term may have the value and be nearer.
                values.remove(&value);
                deeper = Some(Differs::Deeper);
            } else {
                missing.push((member, value));
            }
        }
        out.extend(deeper);
        keep_fitting(
            store,
            (held, model),
            (var, body),
            &mut missing,
            |(_, value)| Some(value.clone()),
        );
        out.extend(
            (missing.into_iter()).map(|(member, _)| Differs::UniverseMissing {
                every,
                univ,
                member,
            }),
        );
    }

    /// Each read size the search holds below or above the count of its
    /// set's members.
    fn sized_differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        let read: Vec<_> = (self.sized.iter())
            .filter(|(_, sized)| held.reads().term(sized.size))
            .filter_map(|(&set, sized)| {
                let said = held.number(sized.size).as_int()?;
                Some((set, sized, said, of(set)))
            })
            .collect();
        for (set, sized, said, have) in &read {
            let (set, said) = (*set, *said);
            let count = i128::try_from(have.len()).map_err(|_| Unknown::limit(Limit::Range))?;
            if said < count {
                let take = usize::try_from(said.max(0)).map_or(usize::MAX, |n| n.saturating_add(1));
                let members: Vec<TermId> = have.values().copied().take(take).collect();
                if !self.counted.contains(&(set, members.clone())) {
                    out.push(Differs::Below { set, members });
                }
            } else if said > count {
                let far = said.saturating_sub(count) > 2 && !self.capped.contains(&(set, count));
                let ranges = made_by(store, set).is_some_and(|op| matches!(op.op, SetOp::Range(_)));
                let named = said > sized.nth && !ranges;
                let larger = read.iter().find(|(than, other, holds, has)| {
                    other.of == sized.of
                        && sized.nth > 0
                        && said > *holds
                        && self.group(set) == self.group(*than)
                        && have.keys().all(|value| has.contains_key(value))
                        && !self.outside.contains(&(set, *than))
                });
                match larger {
                    Some(&(than, ..)) if named && !far => out.push(Differs::Larger { set, than }),
                    _ if named || far => out.push(Differs::Above {
                        set,
                        held: said,
                        members: have.values().copied().collect(),
                    }),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Collects missing or extra memberships of operation-built sets against `eval`.
    fn made_differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        eval: &mut Eval<'_, K>,
        of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        for set in self.made.iter().filter(|set| held.reads().term(set.set)) {
            let made = eval.value(set.set)?;
            let Some(values) = made.as_set() else {
                continue;
            };
            let have = held.members(set.set);
            if matches!(set.op, SetOp::Range(_))
                && values.len().saturating_sub(have.len()) > 2
                && self.sized.contains_key(&set.set)
                && let Ok(known) = i128::try_from(have.len())
                && !self.capped.contains(&(set.set, known))
            {
                continue;
            }
            let range = matches!(set.op, SetOp::Range(_));
            let ints = held
                .terms()
                .filter(|&t| range && store.sort(t) == Sort::INT);
            let mut named: BTreeMap<Value, TermId> = BTreeMap::new();
            for t in ints.filter(|&t| !store.is_constant(t)) {
                let Ok(value) = held.held(t) else { continue };
                if !values.contains(&value) {
                    continue;
                }
                if !names_a_place(store, t) {
                    if self.is_read_at(held, set.set, t) {
                        named.entry(value).or_insert(t);
                    }
                    continue;
                }
                if !(self.inside.iter()).any(|i| i.set == set.set && i.member == t) {
                    out.push(Differs::Missing {
                        set: set.clone(),
                        member: Holder::Term(t),
                    });
                }
                named.insert(value, t);
            }
            for value in values.iter().filter(|v| !have.contains(v)) {
                let member = (named.get(value).copied()).or_else(|| holding(held, of, set, value));
                let member = match (member, value.as_int()) {
                    (Some(member), _) => Holder::Term(member),
                    (None, Some(n)) => Holder::Int(n),
                    (None, None) => continue,
                };
                out.push(Differs::Missing {
                    set: set.clone(),
                    member,
                });
            }
            for (value, member) in of(set.set) {
                if !values.contains(&value) {
                    out.push(Differs::Missing {
                        set: set.clone(),
                        member: Holder::Term(member),
                    });
                }
            }
        }
        Ok(())
    }

    /// Whether a sequence is read at the int `t` that an `every` over the
    /// range `set` reads at its member. What holds at every place then meets
    /// what is said of that place by the place's own name, which the next
    /// model may give another number.
    fn is_read_at<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        set: TermId,
        t: TermId,
    ) -> bool {
        match (self.places.get(&t), self.read_at.get(&set)) {
            (Some(there), Some(every)) => {
                (there.iter()).any(|&a| every.iter().any(|&b| a == b || held.one(a, b)))
            }
            _ => false,
        }
    }

    /// Has the search try the opaque `witness` first as each of `members`,
    /// which the model holds in its set, so a model with fewer members is
    /// met before one with more.
    fn tried_as<K: Clone + Eq + Hash>(
        store: &mut Store<K>,
        witness: TermId,
        members: &[TermId],
        out: &mut Vec<Axiom>,
    ) {
        if !matches!(store.sort(witness).0, SortForm::Any(_)) {
            return;
        }
        for &member in members {
            let same = store.same_leaf(witness, member);
            if matches!(store.get(same).node, Node::Same(_)) {
                out.push(Axiom::Either(same));
            }
        }
    }
}
