//! Sequences: lists, and texts as sequences of chars. An operation on
//! sequences is an application under equality, so equal arguments give
//! equal results, and the store folds the operations on sequences written.
//!
//! As a sequence enters the tree the theory states its length, at least 0
//! and what its operation gives, that a member of its members stands at a
//! place, where `index` puts its element, and from which place a sequence
//! it contains stands in it. A model gives each class of sequences the
//! elements written, where it holds one, or else the length arithmetic
//! gave it and the element at each place an `at` of the class reads. Where
//! an operation evaluates to other elements than its class has, the theory
//! states the operation's element at that place, and that two sequences
//! that are one agree there. A member an operation's members lack, a place
//! before `index`'s that holds the element, a place a sequence held not to
//! contain another holds it from, and two classes with one value are each
//! ruled out the same way.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use crate::answer::{Checked, Defect, Limit, Unanswered, Unknown};
use crate::axiom::{Axiom, Contained, Holder, Indexed, SeqMoved, Trimmed};
use crate::extensional::{Alike, Extensional};
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{Moving, SeqOp, Symbol};
use crate::store::node::EqualityLeaf;
use crate::store::sort::held::FnSym;
use crate::store::sort::{SortForm, TermId};
use crate::store::term::{SeqCount, Store};
use crate::store::value::Value;
use crate::theory::{Enters, Reads, Refines};

/// Maximum concrete sequence length unrolled in one `SeqCountUnroll` axiom.
const MOST_COUNT_UNROLL: usize = 128;

/// The most elements of a sequence a model writes out: a longer one takes the
/// memory of the machine.
const MOST_WRITTEN: i128 = 1 << 17;

/// The sequences in the tree, and the facts stated of them.
#[derive(Default)]
pub(crate) struct Sequences {
    /// Each sequence term in the tree.
    seqs: Vec<TermId>,
    /// Each element at a place in the tree.
    ats: Vec<TermId>,
    /// The elements at a place of each sequence.
    ats_of: HashMap<TermId, Vec<TermId>>,
    /// Each set of a sequence's members in the tree.
    members: Vec<TermId>,
    /// Each membership `x ∈ members(seq)` in the tree where `x` is an `at` on `seq`: `(member, x, seq)`.
    member_checks: Vec<(TermId, TermId, TermId)>,
    /// Every element term `x` appearing in any `x ∈ members(seq)` in the tree.
    member_terms: Vec<TermId>,
    /// Each `index` in the tree.
    indexes: Vec<Indexed>,
    /// Each `last_index` in the tree.
    last_indexes: Vec<Indexed>,
    /// Each `trim_end` in the tree.
    trimmed: Vec<Trimmed>,
    /// Each `contains` in the tree.
    contains: Vec<Contained>,
    /// Each `flatten(lists)` in the tree: `(flat, lists)`.
    flattens: Vec<(TermId, TermId)>,
    /// Each registered `count_fn(seq)` in the tree: `(app, spec, seq)`.
    counts: Vec<(TermId, SeqCount, TermId)>,
    /// `(func, seq, n)` pairs whose `take`/`drop` count split axiom was already stated.
    count_splits: HashSet<(FnSym, TermId, TermId)>,
    /// Each sequence equality leaf in the tree, prioritized for extensionality
    /// before general value-colliding sequence pairs.
    eqs: Vec<(TermId, TermId)>,
    /// The facts of the terms that entered, not yet stated.
    unstated: Vec<Axiom>,
    /// The facts stated against a model.
    done: HashSet<Differs>,
    tied: Extensional,
}

/// Where a model's evaluation differs from what a class of sequences holds.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Differs {
    /// The operation's element at the place.
    Element { op: SeqMoved, place: Holder },
    /// Two sequences of one class agree in length, or at the place.
    Agree {
        a: TermId,
        b: TermId,
        place: Option<Holder>,
    },
    /// A symbolic index into a written sequence equals the element at `at`.
    WrittenAt {
        seq: TermId,
        index: TermId,
        at: usize,
    },
    /// A read of a sequence one with the written `seq`, at a symbolic
    /// index, is the element at `at`.
    ReadAt {
        seq: TermId,
        read: TermId,
        at: usize,
    },
    /// The element at the place is a member.
    Member { seq: TermId, place: Holder },
    /// A membership held true whose value does not appear in the sequence.
    NotElement(TermId, TermId, TermId),
    /// The place before `index`'s holds the element.
    First { index: Indexed, place: Holder },
    /// The place after `last_index`'s holds the element.
    Last { index: Indexed, place: Holder },
    /// The place in `seq` holds an element other than `x`, forcing `trim_end` past it.
    TrimEndAt { trimmed: Trimmed, place: Holder },
    /// The sequence held not to contain another holds it from the place.
    ContainsAt { contains: Contained, place: Holder },
    /// Flattening a sequence of concrete length `count` disagrees with its elements.
    FlattenUnroll {
        flat: TermId,
        lists: TermId,
        count: usize,
    },
    /// An element of `lists[index]` is missing from `members(flatten(lists))`.
    FlattenMemberIn {
        flat: TermId,
        lists: TermId,
        index: Holder,
        x: TermId,
    },
    /// Members of a joined sequence equal the union of its operands' members.
    JoinMembers {
        seq: TermId,
        join: TermId,
        a: TermId,
        b: TermId,
    },
    /// Count of a sequence equal to a literal list.
    CountListed {
        spec: SeqCount,
        seq: TermId,
        listed: TermId,
    },
    /// Algebraic count law for a sequence equal to a moving sequence op.
    CountMoved {
        spec: SeqCount,
        seq: TermId,
        op: SeqMoved,
    },
    /// Witness index for a non-zero or non-full sequence count.
    CountWitness {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        positive: bool,
    },
    /// Valid index bounding a sequence count away from 0 or `length(seq)`.
    CountAt {
        app: TermId,
        seq: TermId,
        place: Holder,
        spec: SeqCount,
        positive: bool,
    },
    /// Exact indicator-sum unrolling of a sequence count at concrete length `count`.
    CountUnroll {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        count: usize,
    },
    /// Two classes have one value.
    Extensional(Alike),
}

impl Enters for Sequences {
    fn leaf<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    fn axioms<K: Clone + Eq + Hash>(&mut self, _: &mut Store<K>) -> Checked<Vec<Axiom>> {
        todo!()
    }
}

impl Sequences {
    /// The facts of a membership of a term in a sequence's members.
    fn member_applied<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        t: TermId,
        args: &[TermId],
    ) {
        todo!()
    }

    /// The eager bounds and algebraic facts of a registered sequence count `f(seq)`.
    fn count_applied<K: Clone + Eq + Hash>(
        &mut self,
        store: &Store<K>,
        t: TermId,
        f: FnSym,
        args: &[TermId],
    ) {
        todo!()
    }

    /// Differences where a read `SeqCount` application disagrees with the model's sequence.
    fn differs_counts<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        eval: &mut Eval<'_, K>,
        view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        todo!()
    }

    /// Emits unstated algebraic (`CountListed`/`CountMoved`) differences across `seq`'s
    /// equality class, returning whether at least one was queued.
    fn differs_count_algebraic<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        spec: SeqCount,
        seq: TermId,
        out: &mut Vec<Differs>,
    ) -> bool {
        todo!()
    }

    /// Refines a disagreeing `SeqCount` application against its concrete sequence view,
    /// preferring O(1) witness or symbolic-index lemmas before exact element unrolling.
    fn differs_count_model<K: Clone + Eq + Hash>(
        &self,
        (store, held, eval): (&Store<K>, &Reader<'_, K>, &mut Eval<'_, K>),
        (app, spec, seq): (TermId, SeqCount, TermId),
        (got, said): (i128, i128),
        view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
        out: &mut Vec<Differs>,
    ) -> Result<(), Unanswered> {
        todo!()
    }
}

/// What a class of sequences holds: the term it is read by, and its
/// elements.
struct View {
    anchor: TermId,
    elements: Vec<Value>,
    /// The term of each place an `at` of the class reads.
    places: BTreeMap<usize, TermId>,
}

/// The length arithmetic gives the sequence, where it has a length.
///
/// # Errors
/// It is longer than a sequence a model writes out.
fn length<K: Clone + Eq + Hash>(
    held: &Reader<'_, K>,
    t: TermId,
) -> Result<Option<usize>, Unanswered> {
    todo!()
}

impl Sequences {
    /// What the class of the sequence `t` holds in the model.
    fn view<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Result<View, Unanswered> {
        todo!()
    }
}

/// A class of sequences values a sequence.
impl Reads for Sequences {
    fn read<K: Clone + Eq + Hash>(
        &self,
        held: &Reader<'_, K>,
        t: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

/// The arguments of the application `t`, where it is one.
fn args_of<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<&[TermId]> {
    todo!()
}

/// A symbolic index for `at` in `t`, propagated from any `at` term on `t`'s
/// class or on an operand of a sequence operation in `t`'s class.
fn symbolic_place<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    t: TermId,
    at: usize,
    view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
) -> Result<Option<Holder>, Unanswered> {
    todo!()
}

/// Propagates a symbolic index for `at` across a moving sequence operation.
fn symbolic_place_moved<K: Clone + Eq + Hash>(
    store: &Store<K>,
    held: &Reader<'_, K>,
    how: Moving,
    args: &[TermId],
    at: usize,
    view_of: &mut impl FnMut(TermId) -> Result<Rc<View>, Unanswered>,
) -> Result<Option<Holder>, Unanswered> {
    todo!()
}

/// The place of a view: the term an `at` reads it by, or the int.
fn place(view: &View, at: usize) -> Holder {
    todo!()
}

impl Refines for Sequences {
    type Differs = Differs;

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Instances));

    #[expect(clippy::too_many_lines, reason = "one pass per form of difference")]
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
