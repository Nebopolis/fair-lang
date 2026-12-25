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
//!   tries as each member the set has.
//!
//! Four facts are stated of a term when it enters the tree: a size is at
//! least 0, a size is at most the count of the member sort's values, a set
//! that is within another is no larger, and is the other where the sizes
//! are equal, and a member of a set an operation makes (a union, an
//! intersection, a difference, the members written or a range of ints) is
//! what the operation says. Against a model, a value such a set has that
//! the search holds in no set of its class is stated a member of it.
//!
//! A question is decided where the search ends with no model, or with a
//! model no leaf differs in. That is every question whose bodies name no
//! member beyond the bound one, and whose sizes are compared with numbers
//! or with the sizes of sets stated one within the other. A body that
//! names a new member for each member, and sizes of sets that overlap with
//! neither stated within the other, may raise facts without end, and the
//! question then ends at a named limit.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

use fair_base::OutOfRange;

use crate::answer::{Checked, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, Holder, OpSet};
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{SetOp, Symbol};
use crate::store::node::{Chosen, EqualityLeaf, Node};
use crate::store::sort::held::Sort;
use crate::store::sort::{BoolS, SortForm, TermId};
use crate::store::term::{SortUniverse, Store};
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
        todo!()
    }
}

impl Told for Sets {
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
    /// The leaves a witness was stated of.
    witnessed: HashSet<TermId>,
    /// The sets and members a size from below was stated of.
    counted: HashSet<(TermId, Vec<TermId>)>,
    /// The `(set, count)` pairs for which `size(set) <= count` has been tried.
    capped: HashSet<(TermId, i128)>,
    /// The facts of the memberships that entered, not yet stated.
    facts: Vec<Axiom>,
    /// The `(univ_set, member)` pairs for which `Axiom::UniverseAt` has been stated.
    universe_done: HashSet<(TermId, TermId)>,
    /// The sets an operation makes in the tree.
    made: Vec<OpSet>,
}

impl Sets {
    /// Notes the set an `every` states its own set within: a body that
    /// states the member is in another set.
    fn read<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, every: Every) {
        todo!()
    }
}

/// The set an operation makes, where the term `set` is one.
fn made_by<K: Clone + Eq + Hash>(store: &Store<K>, set: TermId) -> Option<OpSet> {
    todo!()
}

/// The collections read a membership and an equality of two sets, which
/// are leaves of equality, and a size, an application of equality.
impl Enters for Sets {
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, leaf: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, store: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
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
        todo!()
    }
}

/// A term that has `value`, a value the set `made` has: a member written, a
/// member of an operand, or for a range a non-constant integer term in the
/// model with that value so symbolic indices are tried before concrete ints.
fn holding<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
    made: &OpSet,
    value: &Value,
) -> Option<TermId> {
    todo!()
}

impl Refines for Sets {
    type Differs = Differs;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    fn is_binding(differs: &Differs) -> bool {
        todo!()
    }

    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<Differs>, Unanswered> {
        todo!()
    }

    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
        differs: Differs,
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}

impl Sets {
    fn every_differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        (held, model): (&Reader<'_, K>, &Valuation),
        eval: &mut Eval<'_, K>,
        members: &[(Inside, Value)],
        of: &impl Fn(TermId) -> BTreeMap<Value, TermId>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }
}
