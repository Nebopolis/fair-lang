//! The facts the theories state: each a schema, valid in every model, and
//! the one place its term is built. A theory names the schema and the terms
//! it is stated of. The search holds the term in the tree.

use std::hash::Hash;

use fair_lang_base::Rational;

use crate::answer::{Defect, Limit, Unanswered, Unknown};
use crate::linear::Linear;
use crate::sets::{Every, SetsSame, Within};
use crate::store::head::{
    Combine, DecimalHead, DecimalOp, MakeHead, Moving, SeqOp, SetOp, Symbol, Truths,
};
use crate::store::node::Chosen;
use crate::store::sort::TermId;
use crate::store::sort::held::{Data, FinSort, FnSym, Sort};
use crate::store::term::{SeqCount, SortUniverse, Store};
use crate::store::value::Value;

/// A fact a theory states, by the schema it is an instance of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Axiom {
    /// Equality's leaf of two terms holds exactly where their sort's own
    /// equality does.
    Tie(TermId, TermId),
    /// A finite term is one of its sort's values.
    Domain { t: TermId, sort: FinSort },
    /// An int sum is at most `floor` or at least one more.
    Branch { sum: TermId, floor: i128 },
    /// A product whose first factor is `at` is `at` times the other.
    ProductAt(Factors),
    /// A law held true holds at some values, at some sorts given its sort
    /// parameters: `holds`, its body there.
    Instance { law: TermId, holds: TermId },
    /// The leaf holds or fails: it brings the leaf into the tree, which
    /// the search tries true first.
    Either(TermId),
    /// A set's size is at least 0.
    SizeFloor(TermId),
    /// A set's size is at most the count of its member sort's values.
    SizeCeiling(TermId),
    /// The size of an integer range `from .. to` is `max(0, to - from + 1)`.
    RangeSize {
        set: TermId,
        from: TermId,
        to: TermId,
    },
    /// The set `inner` an `every` leaf states within `outer`, a set that
    /// reads no bound variable, is no larger, and is `outer` where the
    /// sizes are one.
    Within(Within),
    /// An `every` held true holds of each member.
    EveryAt { every: Every, member: TermId },
    /// A ground term satisfying a sort-universe's predicate belongs to its universe set.
    UniverseAt { univ: SortUniverse, member: TermId },
    /// An `every` held false has a member it fails of.
    EveryWitness(Every),
    /// Two sets held apart have a member in one of them alone.
    SetsTold(SetsSame),
    /// Members of a set that are distinct make its size at least their
    /// count.
    CountBelow { set: TermId, members: Vec<TermId> },
    /// A set of size at least `n` has an `n`th member unlike those before.
    Nth { set: TermId, n: u32 },
    /// A member of a set an operation makes is what the operation says.
    OpMember { member: TermId, set: OpSet },
    /// A value made of fields is of its variant and reads its fields.
    Made {
        made: TermId,
        head: MakeHead,
        fields: Box<[TermId]>,
    },
    /// One field of a constructed data value reads the term it was built from.
    MadeField {
        made: TermId,
        getter: FnSym,
        field: TermId,
    },
    /// Two values of a data sort that agree are one.
    Extensional(TermId, TermId),
    /// A value of a data sort has strictly greater rank than a data value held
    /// inside one of its active variant's fields.
    DataRank(DataRank),
    /// A sequence's length is at least 0, and its operation's.
    SeqLength(TermId),
    /// A decimal text is its int's digits where the int is of the case:
    /// the case's range of the int implies the int is the signed sum of
    /// its digits by place, each within 0 to 9 and the first above 0 where
    /// there are several, and the text holds each digit's character at its
    /// place, after a `-` for a negative case.
    DecimalDigits {
        /// The decimal text, an application of [`DecimalOp::Text`](crate::store::head::DecimalOp::Text).
        text: TermId,
        /// The sign and count of digits.
        case: crate::decimal::DigitCase,
    },
    /// A decimal text is at least 1 long, and as long as the digits of
    /// the case its int is of, one more for a negative case.
    DecimalLength(TermId),
    /// A sequence operation's element at a place within it.
    SeqElement { op: SeqMoved, place: TermId },
    /// Two sequences that are one have one length, or one element at the
    /// place.
    SeqAgree {
        a: TermId,
        b: TermId,
        place: Option<TermId>,
    },
    /// Reading a written sequence at `index` when `index = at` gives its `at`th element.
    SeqWrittenAt {
        seq: TermId,
        index: TermId,
        at: usize,
    },
    /// The read `read` of a sequence one with the written `seq`, at an
    /// index that is `at`, gives the `at`th element written.
    SeqReadAt {
        seq: TermId,
        read: TermId,
        at: usize,
    },
    /// `member`, that `x` is a member of the sequence's members, puts
    /// `x` at a place of it.
    SeqMember {
        member: TermId,
        x: TermId,
        seq: TermId,
    },
    /// The element at a place of a sequence is a member of it.
    SeqPlaced { seq: TermId, place: TermId },
    /// The place `index` gives holds the element, or is -1 where it is
    /// no member.
    SeqIndex(Indexed),
    /// No place before the one `index` gives holds the element.
    SeqIndexFirst { index: Indexed, place: TermId },
    /// The place `last_index` gives holds the element, or is -1.
    SeqLastIndex(Indexed),
    /// No place after the one `last_index` gives holds the element.
    SeqLastIndexLast { index: Indexed, place: TermId },
    /// `trim_end(seq, x)` is the longest prefix of `seq` whose remaining
    /// suffix consists solely of `x` and which does not end with `x`.
    SeqTrimEnd(Trimmed),
    /// An element of `seq` at `place` other than `x` lies inside `trim_end(seq, x)`.
    SeqTrimEndAt { trimmed: Trimmed, place: TermId },
    /// A sequence that contains another holds it from some place.
    SeqContains(Contained),
    /// A sequence that holds another from the place contains it.
    SeqContainsAt { contains: Contained, place: TermId },
    /// Flattening a sequence of sequences matches empty, singleton, and join forms.
    SeqFlatten { flat: TermId, lists: TermId },
    /// When `lists` has length `count`, `flatten(lists)` equals the join of its elements.
    SeqFlattenUnroll {
        flat: TermId,
        lists: TermId,
        count: usize,
    },
    /// A member of `flatten(lists)` is a member of some inner sequence `lists[w]`.
    SeqFlattenMember {
        member: TermId,
        x: TermId,
        lists: TermId,
    },
    /// Every member of `lists[index]` (for `0 ≤ index < len(lists)`) is a member of `flatten(lists)`.
    SeqFlattenMemberIn {
        flat: TermId,
        lists: TermId,
        index: TermId,
        x: TermId,
    },
    /// When `seq = a ++ b`, `members(seq) = members(a) ∪ members(b)`.
    SeqJoinMembers {
        seq: TermId,
        join: TermId,
        a: TermId,
        b: TermId,
    },
    /// A sequence element count lies between 0 and the sequence's length.
    SeqCountBounds { app: TermId, seq: TermId },
    /// Element count of a sequence equal to a written literal list.
    SeqCountListed {
        spec: SeqCount,
        seq: TermId,
        listed: TermId,
    },
    /// Algebraic element count law across a moving sequence operation.
    SeqCountMoved {
        spec: SeqCount,
        seq: TermId,
        op: SeqMoved,
    },
    /// A non-zero (or non-full) element count witnesses an index whose element
    /// satisfies (or fails) the predicate.
    SeqCountWitness {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        positive: bool,
    },
    /// A valid index satisfying (or failing) the predicate bounds the count
    /// away from 0 (or away from `length(seq)`).
    SeqCountAt {
        app: TermId,
        seq: TermId,
        place: TermId,
        spec: SeqCount,
        positive: bool,
    },
    /// When `length(seq) = count`, the element count equals the sum of element indicators.
    SeqCountUnroll {
        app: TermId,
        seq: TermId,
        spec: SeqCount,
        count: usize,
    },
    /// Two sequences of one length and one element at each place are one.
    SeqExtensional(TermId, TermId),
    /// Two maps of one set of keys and one value under each are one.
    MapExtensional(TermId, TermId),
    /// A map that is the empty map has no key.
    MapEmpty { map: TermId, empty: TermId },
    /// An application of a function the caller computes, at arguments of
    /// these values, has the value the caller computes there.
    Computed(ComputedFact),
}

/// A product of the two terms `of` that a model gives a number other
/// than their product, with the value the model gives its first factor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Factors {
    pub(crate) product: TermId,
    pub(crate) of: (TermId, TermId),
    pub(crate) at: Rational,
}

/// A data value has strictly greater rank than a data value held inside
/// one of its active variant's fields.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct DataRank {
    pub(crate) parent: TermId,
    pub(crate) variant: usize,
    pub(crate) getter: FnSym,
    pub(crate) step: SubtermStep,
    pub(crate) rank_parent: FnSym,
    pub(crate) rank_child: FnSym,
}

/// How a child data value is reached from a field value of a parent data value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum SubtermStep {
    /// The field itself holds the child data value.
    Direct,
    /// The child data value stands at `place` in a sequence field.
    SeqAt(TermId),
    /// The child data value is a member of a set field.
    SetMember(TermId),
    /// The child data value is a key of a map field.
    MapKey(TermId),
    /// The child data value is the value under `key` in a map field.
    MapValue(TermId),
}

/// That an application of a function the caller computes, at arguments of
/// these values, has the value the caller computes there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ComputedFact {
    /// The application, of `f` to `parts`.
    pub(crate) app: TermId,
    pub(crate) f: FnSym,
    pub(crate) parts: Box<[TermId]>,
    /// The values of `parts` it is stated at.
    pub(crate) args: Box<[Value]>,
    pub(crate) value: Value,
}

/// The set `set` an operation makes of `args`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct OpSet {
    pub(crate) set: TermId,
    pub(crate) op: SetOp,
    pub(crate) args: Box<[TermId]>,
}

/// The sequence `t` an operation makes of another's elements, of `args`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SeqMoved {
    pub(crate) t: TermId,
    pub(crate) how: Moving,
    pub(crate) args: Box<[TermId]>,
}

/// `index`, the first or last place of `x` in `seq`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Indexed {
    pub(crate) index: TermId,
    pub(crate) seq: TermId,
    pub(crate) x: TermId,
}

/// `out`, `seq` without its trailing `x` elements.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Trimmed {
    pub(crate) out: TermId,
    pub(crate) seq: TermId,
    pub(crate) x: TermId,
}

/// `contains`, that `part`'s elements stand in `whole` in a row.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Contained {
    pub(crate) contains: TermId,
    pub(crate) whole: TermId,
    pub(crate) part: TermId,
}

/// The facts of terms, as a combination of two sets gives a membership.
struct Terms<'a, K>(&'a mut Store<K>);

impl<K: Clone + Eq + Hash> Truths<TermId> for Terms<'_, K> {
    fn or(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    fn and(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }

    fn and_not(&mut self, a: TermId, b: TermId) -> TermId {
        todo!()
    }
}

/// What has a value a theory states a fact at: a term in the tree, a shifted
/// index expression, or an int no term is built for yet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Holder {
    Term(TermId),
    Int(i128),
    /// `base + sign * offset` for propagating symbolic sequence indices across
    /// `drop` and `join`.
    Shifted {
        base: TermId,
        offset: TermId,
        sign: i8,
    },
    /// `base + by` for propagating symbolic sequence indices across `insert`
    /// and constant offsets into `join`.
    Delta {
        base: TermId,
        by: i128,
    },
}

impl Holder {
    /// The term that has the value.
    pub(crate) fn term<K: Clone + Eq + Hash>(
        self,
        store: &mut Store<K>,
    ) -> Result<TermId, Unanswered> {
        todo!()
    }
}

/// A fact asked of terms not of its schema's shape: a fault of the theory
/// that named it.
fn misshapen() -> Unanswered {
    todo!()
}

impl Axiom {
    /// Short schema name for profiling and tracing.
    pub(crate) const fn kind(&self) -> &'static str {
        todo!()
    }

    /// The equality the search tries true first where the fact brings it
    /// into the tree: of two data values a model held apart that agree,
    /// or of a witness and a member it is tried as.
    pub(crate) fn tried<K: Clone + Eq + Hash>(&self, store: &mut Store<K>) -> Option<TermId> {
        todo!()
    }

    /// Whether the fact splits one term's values into cases one of which
    /// always holds, each with its conclusion, and so enters whole: one case
    /// always enters, so waiting only hides it. A range's size splits too,
    /// and stays deferred until entering it whole leaves verdicts unchanged.
    pub(crate) fn splits(&self) -> bool {
        todo!()
    }

    /// The term of the fact.
    ///
    /// # Errors
    /// The terms named are not of the schema's shape, or a number left the
    /// range.
    #[expect(clippy::too_many_lines, reason = "one arm per schema")]
    pub(crate) fn term<K: Clone + Eq + Hash>(
        self,
        store: &mut Store<K>,
    ) -> Result<TermId, Unanswered> {
        todo!()
    }
}

/// That two values `a` and `b` of a data sort differ on their tag or on at
/// least one field of an active variant.
pub(crate) fn extensional_differs<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    a: TermId,
    b: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// That the value `t` of the data sort is of the variant at the place, as
/// its tag gives it: nothing where the sort has one variant.
fn of_variant<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    data: &Data,
    t: TermId,
    at: usize,
) -> Result<Option<TermId>, Unanswered> {
    todo!()
}

/// That a parent data value has strictly greater rank than a child data value
/// reachable through one of its active variant's fields.
fn data_rank<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    DataRank {
        parent,
        variant,
        getter,
        step,
        rank_parent,
        rank_child,
    }: DataRank,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// That `member` is none of `earlier`, the members of lower places. In a
/// sort with an order the places follow it, so the one before is below.
fn unlike<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    of: Sort,
    earlier: &[TermId],
    member: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// What it is for `member` to be in the set an operation makes of `args`.
fn member_of<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    op: SetOp,
    member: TermId,
    args: &[TermId],
) -> Result<TermId, Unanswered> {
    todo!()
}

fn length<K: Clone + Eq + Hash>(store: &mut Store<K>, seq: TermId) -> Result<TermId, Unanswered> {
    todo!()
}

fn at<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    seq: TermId,
    place: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// The set of a sequence's elements.
fn members<K: Clone + Eq + Hash>(store: &mut Store<K>, seq: TermId) -> Result<TermId, Unanswered> {
    todo!()
}

/// That `place` is from 0 to below `end`.
fn within<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    place: TermId,
    end: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// That the part of `contains` stands in the whole from `place`.
fn held_from<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    contains: Contained,
    place: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// A sequence's length is at least 0, and the length its operation gives.
fn seq_length<K: Clone + Eq + Hash>(store: &mut Store<K>, t: TermId) -> Result<TermId, Unanswered> {
    todo!()
}

/// That the int `n` is of `case`: its magnitude has that many digits.
fn decimal_range<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    n: TermId,
    case: crate::decimal::DigitCase,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// The length of the decimal text `text`: at least 1, for each case of
/// its int the digit count, one more where the int is below 0, and more
/// than the cases' longest for an int beyond them.
fn decimal_length<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    text: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// The decimal text `text` stated by its digits where its int is of
/// `case`, as [`Axiom::DecimalDigits`] says.
fn decimal_digits<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    text: TermId,
    case: crate::decimal::DigitCase,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// The sum `a + by·b`, as a term.
fn plus<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    a: TermId,
    b: TermId,
    by: i128,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// The length the operation `how` gives of `args`, as facts of `len`, the
/// length of its term, with `zero` the term of 0.
fn lengths<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    how: Moving,
    args: &[TermId],
    (len, zero): (TermId, TermId),
) -> Result<Vec<TermId>, Unanswered> {
    todo!()
}

/// The length `len` of taking, where `take` holds, or dropping `n`
/// elements of a sequence of length `la`, where `n` is at most 0, within,
/// and past the end.
fn cut<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    take: bool,
    (la, n): (TermId, TermId),
    (len, zero): (TermId, TermId),
) -> Result<Vec<TermId>, Unanswered> {
    todo!()
}

/// The element of the sequence `op` makes at `place`, where `place` is
/// within it.
fn seq_element<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    op: &SeqMoved,
    place: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// Empty, singleton, and join homomorphism facts of `flat = flatten(lists)`.
fn seq_flatten<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    flat: TermId,
    lists: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// When `length(lists) = count`, `flat = flatten(lists)` equals the join of `lists[0..count]`.
fn seq_flatten_unroll<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    flat: TermId,
    lists: TermId,
    count: usize,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// Builds the 0/1 indicator `ite(pred[var := elem], 1, 0)` together with
/// explicit `0 ≤ bit ≤ 1` and case implications.
fn count_indicator<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    elem: TermId,
    facts: &mut Vec<TermId>,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// Element count of `seq` when `seq = listed` (a literal sequence).
fn seq_count_listed<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    seq: TermId,
    listed: TermId,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// Algebraic element count law when `seq = op.t` for a moving sequence operation.
fn seq_count_moved<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    seq: TermId,
    op: &SeqMoved,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// A non-zero (or non-full) element count witnesses an index whose element
/// satisfies (or fails) the predicate.
fn seq_count_witness<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    app: TermId,
    seq: TermId,
    spec: SeqCount,
    positive: bool,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// A valid index satisfying (or failing) the predicate bounds the count away
/// from 0 (or away from `length(seq)`).
fn seq_count_at<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    app: TermId,
    seq: TermId,
    place: TermId,
    spec: SeqCount,
    positive: bool,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// When `length(seq) = count`, `app` equals the sum of element indicators over `0..count`.
fn seq_count_unroll<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    app: TermId,
    seq: TermId,
    spec: SeqCount,
    count: usize,
) -> Result<TermId, Unanswered> {
    todo!()
}

/// What the element `x` of a sequence operation on `args` is at `place`.
struct Elements<'a, K> {
    store: &'a mut Store<K>,
    args: &'a [TermId],
    place: TermId,
    x: TermId,
    zero: TermId,
}

impl<K: Clone + Eq + Hash> Elements<'_, K> {
    /// The place `by` from `place`, times `sign`.
    fn moved(&mut self, by: TermId, sign: i128) -> Result<TermId, Unanswered> {
        todo!()
    }

    /// That `x` is the element of `seq` at `at_place`.
    fn was(&mut self, seq: TermId, at_place: TermId) -> Result<TermId, Unanswered> {
        todo!()
    }

    /// What `x` is, of the operation `how`.
    fn of(&mut self, how: Moving) -> Result<TermId, Unanswered> {
        todo!()
    }

    fn joined(&mut self) -> Result<TermId, Unanswered> {
        todo!()
    }

    fn dropped(&mut self) -> Result<TermId, Unanswered> {
        todo!()
    }

    fn replaced(&mut self) -> Result<TermId, Unanswered> {
        todo!()
    }

    fn inserted(&mut self) -> Result<TermId, Unanswered> {
        todo!()
    }
}

/// Each schema holds in every model of small values: for every value of
/// the terms it reads, some value of the witnesses it names makes it true.
#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::num::NonZeroU32;

    use fair_lang_base::Rational;

    use super::{Axiom, Contained, Factors, Holder, Indexed, OpSet, SeqMoved, Trimmed};
    use crate::model::{Eval, Valuation};
    use crate::sets::{Every, SetsSame, Within};
    use crate::store::data::Data;
    use crate::store::head::{Combine, Moving, SeqOp, SetOp, Symbol};
    use crate::store::node::Node;
    use crate::store::node::Unfolds;
    use crate::store::sort::SortForm;
    use crate::store::sort::held::{AnySort, FinSort, Sort};
    use crate::store::sort::{BoolS, FnSym, Sorted, TermId};
    use crate::store::term::Store;
    use crate::store::value::{Opaque, Value};

    type S = Store<u8>;

    fn int(n: i128) -> Value {
        todo!()
    }

    /// The values a term `t` of the sort takes here.
    fn values(store: &S, sort: Sort, t: TermId) -> Vec<Value> {
        todo!()
    }

    /// The terms under `root` a model gives values of their own, the
    /// witnesses apart: variables, and applications read from a table. A
    /// value made of fields, and what is read of it, is a witness too: the
    /// value a sort with no end of values has with those fields.
    fn holders(store: &S, root: TermId) -> (Vec<TermId>, Vec<TermId>) {
        todo!()
    }

    /// Every choice of one value of each term's sort.
    fn choices(store: &S, terms: &[TermId]) -> Vec<Vec<(TermId, Value)>> {
        todo!()
    }

    /// Whether the fact's term holds in the model the values give, or no
    /// model gives them.
    fn holds_in(store: &S, t: TermId, chosen: &[(TermId, Value)]) -> Option<bool> {
        todo!()
    }

    /// That the fact `build` names holds in every model of small values.
    fn valid(build: impl FnOnce(&mut S) -> Axiom) {
        todo!()
    }

    fn ints(store: &mut S) -> [TermId; 3] {
        todo!()
    }

    fn int_seqs(store: &mut S) -> (Sort, [TermId; 3]) {
        todo!()
    }

    fn int_sets(store: &mut S) -> [TermId; 2] {
        todo!()
    }

    /// `every x ∈ set · body(x)`.
    fn every(store: &mut S, set: TermId, body: impl FnOnce(&mut S, TermId) -> TermId) -> TermId {
        todo!()
    }

    #[test]
    fn equality_and_arithmetic() {
        todo!()
    }

    #[test]
    fn an_instance_is_the_body_at_the_values() {
        todo!()
    }

    #[test]
    fn sets() {
        todo!()
    }

    /// The `every` the term `t` states.
    fn stated_every(store: &S, t: TermId) -> Every {
        todo!()
    }

    /// The set the operation of the term `set` makes.
    fn made_set(store: &S, set: TermId) -> OpSet {
        todo!()
    }

    /// The sequence the operation of the term `t` makes of another's
    /// elements.
    fn moved(store: &S, t: TermId) -> SeqMoved {
        todo!()
    }

    /// An opaque sort of values that are none or one int: a tag, and the
    /// int where it is one.
    fn optional(store: &mut S) -> (AnySort, [TermId; 2]) {
        todo!()
    }

    #[test]
    fn data() {
        todo!()
    }

    /// The operations that make a sequence of others' elements, of
    /// sequences `[a, b, _]` and ints `[n, x, _]`.
    type Made = fn(&mut S, [TermId; 3], [TermId; 3]) -> TermId;

    const MADE: [Made; 5] = [
        |store, [a, b, _], _| {
            let (sort, _) = store.element_sort(a).unwrap();
            store.join(sort, a, b)
        },
        |store, [a, ..], [n, ..]| store.seq_op(SeqOp::Moves(Moving::Take), &[a, n]).unwrap(),
        |store, [a, ..], [n, ..]| store.seq_op(SeqOp::Moves(Moving::Drop), &[a, n]).unwrap(),
        |store, [a, ..], [n, x, _]| {
            store
                .seq_op(SeqOp::Moves(Moving::Replace), &[a, n, x])
                .unwrap()
        },
        |store, [a, ..], [n, x, _]| {
            store
                .seq_op(SeqOp::Moves(Moving::Insert), &[a, n, x])
                .unwrap()
        },
    ];

    #[test]
    fn sequences() {
        todo!()
    }

    #[test]
    fn sequence_tail_ops() {
        todo!()
    }

    fn positive_seq_count_spec(store: &mut S) -> crate::store::term::SeqCount {
        todo!()
    }

    #[test]
    fn sequence_count_algebraic() {
        todo!()
    }

    #[test]
    fn sequence_count_witness_and_unroll() {
        todo!()
    }

    #[test]
    fn maps() {
        todo!()
    }
}
