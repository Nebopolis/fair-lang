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
use crate::store::sort::held::{Data, FinSort, FnSym, SeqSort, Sort};
use crate::store::term::{SeqCount, SetImage, SortUniverse, Store};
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
    /// A set larger than another has a member that is not in the other.
    Larger { set: TermId, than: TermId },
    /// A set of the values of another's members is no larger than the
    /// members it is of.
    Image(SetImage),
    /// An `every` held true holds of each member.
    EveryAt { every: Every, member: TermId },
    /// A ground term satisfying a sort-universe's predicate belongs to its universe set.
    UniverseAt { univ: SortUniverse, member: TermId },
    /// Where `every` says something of each value of a type, `law` holds.
    OverTypes { every: TermId, law: TermId },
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
    /// The int a decimal text is read back as is the one it is the text of,
    /// so two ints with one text are one.
    DecimalRead(TermId),
    /// A decimal text's character at the place is a figure, or the `-` that
    /// stands first where its int is below 0.
    DecimalFigure { text: TermId, place: TermId },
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
    /// A sequence equal to `join`, whose parts are the other's in a row,
    /// contains it.
    SeqContainsJoined { contains: Contained, join: TermId },
    /// A sequence that contains `inner`'s whole, as `outer` says, contains its part.
    SeqContainsThrough(ContainedThrough),
    /// Flattening a sequence of sequences matches empty, singleton, and join forms.
    SeqFlatten { flat: TermId, lists: TermId },
    /// When `lists = a ++ b`, `flatten(lists) = flatten(a) ++ flatten(b)`.
    SeqFlattenJoin(FlatJoin),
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
    /// When the sequence `cut` takes or drops of is `join`, `a ++ b`, `cut`
    /// is of `a`'s part and `b`'s: `take(a ++ b, n)` is `take(a, n)`, and
    /// past `a` it is `a ++ take(b, n - len(a))`. `drop` is alike. A `join`
    /// that is written is cut itself.
    SeqCutJoined { cut: TermId, join: TermId },
    /// The joined `seq` is its parts joined in order, each part in place as
    /// the sequence that `known` says it is, where it is that.
    SeqJoinedAs {
        seq: TermId,
        known: Box<[(TermId, TermId)]>,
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

/// `flat`, the flattened `lists`, beside `join`, which joins `parts`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct FlatJoin {
    pub(crate) flat: TermId,
    pub(crate) lists: TermId,
    pub(crate) join: TermId,
    pub(crate) parts: (TermId, TermId),
}

/// `contains`, that `part`'s elements stand in `whole` in a row.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Contained {
    pub(crate) contains: TermId,
    pub(crate) whole: TermId,
    pub(crate) part: TermId,
}

/// `contains`, by way of a sequence that `outer`'s whole contains and that contains
/// `inner`'s part.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct ContainedThrough {
    pub(crate) contains: Contained,
    pub(crate) outer: Contained,
    pub(crate) inner: Contained,
}

/// The facts of terms, as a combination of two sets gives a membership.
struct Terms<'a, K>(&'a mut Store<K>);

impl<K: Clone + Eq + Hash> Truths<TermId> for Terms<'_, K> {
    fn or(&mut self, a: TermId, b: TermId) -> TermId {
        self.0.or([a, b])
    }

    fn and(&mut self, a: TermId, b: TermId) -> TermId {
        self.0.and([a, b])
    }

    fn and_not(&mut self, a: TermId, b: TermId) -> TermId {
        let not = self.0.not(b);
        self.0.and([a, not])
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
        match self {
            Holder::Term(t) => Ok(t),
            Holder::Int(n) => Ok(store.int(n)),
            Holder::Shifted { base, offset, sign } => plus(store, base, offset, i128::from(sign)),
            Holder::Delta { base, by } => {
                let offset = store.int(by);
                plus(store, base, offset, 1)
            }
        }
    }
}

/// A fact asked of terms not of its schema's shape: a fault of the theory
/// that named it.
fn misshapen() -> Unanswered {
    Defect::MISSHAPEN.into()
}

impl Axiom {
    /// Short schema name for profiling and tracing.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Axiom::Tie(..) => "Tie",
            Axiom::Domain { .. } => "Domain",
            Axiom::Branch { .. } => "Branch",
            Axiom::ProductAt(_) => "ProductAt",
            Axiom::Instance { .. } => "Instance",
            Axiom::Either(_) => "Either",
            Axiom::SizeFloor(_) => "SizeFloor",
            Axiom::SizeCeiling(_) => "SizeCeiling",
            Axiom::RangeSize { .. } => "RangeSize",
            Axiom::Within(_) => "Within",
            Axiom::Larger { .. } => "Larger",
            Axiom::Image(_) => "Image",
            Axiom::EveryAt { .. } => "EveryAt",
            Axiom::UniverseAt { .. } => "UniverseAt",
            Axiom::OverTypes { .. } => "OverTypes",
            Axiom::EveryWitness(_) => "EveryWitness",
            Axiom::SetsTold(_) => "SetsTold",
            Axiom::CountBelow { .. } => "CountBelow",
            Axiom::Nth { .. } => "Nth",
            Axiom::OpMember { .. } => "OpMember",
            Axiom::Made { .. } => "Made",
            Axiom::MadeField { .. } => "MadeField",
            Axiom::Extensional(..) => "Extensional",
            Axiom::DataRank(_) => "DataRank",
            Axiom::SeqLength(_) => "SeqLength",
            Axiom::DecimalDigits { .. } => "DecimalDigits",
            Axiom::DecimalLength(_) => "DecimalLength",
            Axiom::DecimalRead(_) => "DecimalRead",
            Axiom::DecimalFigure { .. } => "DecimalFigure",
            Axiom::SeqElement { .. } => "SeqElement",
            Axiom::SeqAgree { .. } => "SeqAgree",
            Axiom::SeqWrittenAt { .. } => "SeqWrittenAt",
            Axiom::SeqReadAt { .. } => "SeqReadAt",
            Axiom::SeqMember { .. } => "SeqMember",
            Axiom::SeqPlaced { .. } => "SeqPlaced",
            Axiom::SeqIndex(_) => "SeqIndex",
            Axiom::SeqIndexFirst { .. } => "SeqIndexFirst",
            Axiom::SeqLastIndex(_) => "SeqLastIndex",
            Axiom::SeqLastIndexLast { .. } => "SeqLastIndexLast",
            Axiom::SeqTrimEnd(_) => "SeqTrimEnd",
            Axiom::SeqTrimEndAt { .. } => "SeqTrimEndAt",
            Axiom::SeqContains(_) => "SeqContains",
            Axiom::SeqContainsAt { .. } => "SeqContainsAt",
            Axiom::SeqContainsJoined { .. } => "SeqContainsJoined",
            Axiom::SeqContainsThrough { .. } => "SeqContainsThrough",
            Axiom::SeqFlatten { .. } => "SeqFlatten",
            Axiom::SeqFlattenJoin(_) => "SeqFlattenJoin",
            Axiom::SeqFlattenUnroll { .. } => "SeqFlattenUnroll",
            Axiom::SeqFlattenMember { .. } => "SeqFlattenMember",
            Axiom::SeqFlattenMemberIn { .. } => "SeqFlattenMemberIn",
            Axiom::SeqJoinMembers { .. } => "SeqJoinMembers",
            Axiom::SeqCutJoined { .. } => "SeqCutJoined",
            Axiom::SeqJoinedAs { .. } => "SeqJoinedAs",
            Axiom::SeqCountBounds { .. } => "SeqCountBounds",
            Axiom::SeqCountListed { .. } => "SeqCountListed",
            Axiom::SeqCountMoved { .. } => "SeqCountMoved",
            Axiom::SeqCountWitness { .. } => "SeqCountWitness",
            Axiom::SeqCountAt { .. } => "SeqCountAt",
            Axiom::SeqCountUnroll { .. } => "SeqCountUnroll",
            Axiom::SeqExtensional(..) => "SeqExtensional",
            Axiom::MapExtensional(..) => "MapExtensional",
            Axiom::MapEmpty { .. } => "MapEmpty",
            Axiom::Computed(_) => "Computed",
        }
    }

    /// The equality the search tries true first where the fact brings it
    /// into the tree: of two data values a model held apart that agree,
    /// or of a witness and a member it is tried as.
    pub(crate) fn tried<K: Clone + Eq + Hash>(&self, store: &mut Store<K>) -> Option<TermId> {
        match *self {
            Axiom::Extensional(a, b) => Some(store.same_leaf(a, b)),
            Axiom::Either(same) => Some(same),
            Axiom::Nth { set, n } => {
                let (place, size) = (store.int(i128::from(n)), store.size(set));
                store.below(size, place).ok()
            }
            Axiom::Tie(..)
            | Axiom::Domain { .. }
            | Axiom::Branch { .. }
            | Axiom::ProductAt(_)
            | Axiom::Instance { .. }
            | Axiom::SizeFloor(_)
            | Axiom::SizeCeiling(_)
            | Axiom::RangeSize { .. }
            | Axiom::Within(_)
            | Axiom::Larger { .. }
            | Axiom::Image(_)
            | Axiom::EveryAt { .. }
            | Axiom::UniverseAt { .. }
            | Axiom::OverTypes { .. }
            | Axiom::EveryWitness(_)
            | Axiom::SetsTold(_)
            | Axiom::CountBelow { .. }
            | Axiom::OpMember { .. }
            | Axiom::Made { .. }
            | Axiom::MadeField { .. }
            | Axiom::DataRank(_)
            | Axiom::SeqLength(_)
            | Axiom::DecimalDigits { .. }
            | Axiom::DecimalLength(_)
            | Axiom::DecimalRead(_)
            | Axiom::DecimalFigure { .. }
            | Axiom::SeqElement { .. }
            | Axiom::SeqAgree { .. }
            | Axiom::SeqWrittenAt { .. }
            | Axiom::SeqReadAt { .. }
            | Axiom::SeqMember { .. }
            | Axiom::SeqPlaced { .. }
            | Axiom::SeqIndex(_)
            | Axiom::SeqIndexFirst { .. }
            | Axiom::SeqLastIndex(_)
            | Axiom::SeqLastIndexLast { .. }
            | Axiom::SeqTrimEnd(_)
            | Axiom::SeqTrimEndAt { .. }
            | Axiom::SeqContains(_)
            | Axiom::SeqContainsAt { .. }
            | Axiom::SeqContainsJoined { .. }
            | Axiom::SeqContainsThrough { .. }
            | Axiom::SeqFlatten { .. }
            | Axiom::SeqFlattenJoin(_)
            | Axiom::SeqFlattenUnroll { .. }
            | Axiom::SeqFlattenMember { .. }
            | Axiom::SeqFlattenMemberIn { .. }
            | Axiom::SeqJoinMembers { .. }
            | Axiom::SeqCutJoined { .. }
            | Axiom::SeqJoinedAs { .. }
            | Axiom::SeqCountBounds { .. }
            | Axiom::SeqCountListed { .. }
            | Axiom::SeqCountMoved { .. }
            | Axiom::SeqCountWitness { .. }
            | Axiom::SeqCountAt { .. }
            | Axiom::SeqCountUnroll { .. }
            | Axiom::SeqExtensional(..)
            | Axiom::MapExtensional(..)
            | Axiom::MapEmpty { .. }
            | Axiom::Computed(_) => None,
        }
    }

    /// Whether the fact splits one term's values into cases one of which
    /// always holds, each with its conclusion, and so enters whole: one case
    /// always enters, so waiting only hides it. A range's size splits too,
    /// and stays deferred until entering it whole leaves verdicts unchanged.
    pub(crate) fn splits(&self) -> bool {
        match self {
            // The cases of an int's digits and those past them, and an
            // element a member or not.
            Axiom::DecimalLength(_) | Axiom::SeqIndex(_) => true,
            // A range empty or not splits too, but is held live because
            // entering it whole changes an existing verdict.
            Axiom::RangeSize { .. }
            | Axiom::Tie(..)
            | Axiom::Domain { .. }
            | Axiom::Branch { .. }
            | Axiom::ProductAt(_)
            | Axiom::Instance { .. }
            | Axiom::Either(_)
            | Axiom::SizeFloor(_)
            | Axiom::SizeCeiling(_)
            | Axiom::Within(_)
            | Axiom::Larger { .. }
            | Axiom::Image(_)
            | Axiom::EveryAt { .. }
            | Axiom::UniverseAt { .. }
            | Axiom::OverTypes { .. }
            | Axiom::EveryWitness(_)
            | Axiom::SetsTold(_)
            | Axiom::CountBelow { .. }
            | Axiom::Nth { .. }
            | Axiom::OpMember { .. }
            | Axiom::Made { .. }
            | Axiom::MadeField { .. }
            | Axiom::Extensional(..)
            | Axiom::DataRank(_)
            | Axiom::SeqLength(_)
            | Axiom::DecimalDigits { .. }
            | Axiom::DecimalRead(_)
            | Axiom::DecimalFigure { .. }
            | Axiom::SeqElement { .. }
            | Axiom::SeqAgree { .. }
            | Axiom::SeqWrittenAt { .. }
            | Axiom::SeqReadAt { .. }
            | Axiom::SeqMember { .. }
            | Axiom::SeqPlaced { .. }
            | Axiom::SeqIndexFirst { .. }
            | Axiom::SeqLastIndex(_)
            | Axiom::SeqLastIndexLast { .. }
            | Axiom::SeqTrimEnd(_)
            | Axiom::SeqTrimEndAt { .. }
            | Axiom::SeqContains(_)
            | Axiom::SeqContainsAt { .. }
            | Axiom::SeqContainsJoined { .. }
            | Axiom::SeqContainsThrough { .. }
            | Axiom::SeqFlatten { .. }
            | Axiom::SeqFlattenJoin(_)
            | Axiom::SeqFlattenUnroll { .. }
            | Axiom::SeqFlattenMember { .. }
            | Axiom::SeqFlattenMemberIn { .. }
            | Axiom::SeqJoinMembers { .. }
            | Axiom::SeqCutJoined { .. }
            | Axiom::SeqJoinedAs { .. }
            | Axiom::SeqCountBounds { .. }
            | Axiom::SeqCountListed { .. }
            | Axiom::SeqCountMoved { .. }
            | Axiom::SeqCountWitness { .. }
            | Axiom::SeqCountAt { .. }
            | Axiom::SeqCountUnroll { .. }
            | Axiom::SeqExtensional(..)
            | Axiom::MapExtensional(..)
            | Axiom::MapEmpty { .. }
            | Axiom::Computed(_) => false,
        }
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
        Ok(match self {
            Axiom::Tie(t, u) => {
                let (leaf, native) = (store.same_leaf(t, u), store.same(t, u)?);
                store.iff(leaf, native)
            }
            Axiom::Domain { t, sort } => {
                let each: Vec<TermId> = sort.values().map(|v| store.is(t, v)).collect();
                store.or(each)
            }
            Axiom::Branch { sum, floor } => {
                if store.sort(sum) != Sort::INT {
                    return Err(misshapen());
                }
                let above = floor
                    .checked_add(1)
                    .ok_or(Unanswered::from(fair_base::OutOfRange))?;
                let (low, high) = (store.int(floor), store.int(above));
                let (below, over) = (store.at_most(sum, low)?, store.at_most(high, sum)?);
                store.or([below, over])
            }
            Axiom::ProductAt(Factors {
                product,
                of: (factor, other),
                at,
            }) => {
                let value = store.num(Linear::constant(at));
                let there = store.same(factor, value)?;
                let scaled = store.linear(other).times(at)?;
                let scaled = store.num(scaled);
                let (elsewhere, linear) = (store.not(there), store.same(product, scaled)?);
                store.or([elsewhere, linear])
            }
            Axiom::Instance { law, holds } => {
                let fails = store.not(law);
                store.or([fails, holds])
            }
            Axiom::Either(t) => {
                let not = store.not(t);
                store.or([t, not])
            }
            Axiom::SizeFloor(set) => {
                let (zero, size) = (store.int(0), store.size(set));
                store.at_most(zero, size)?
            }
            Axiom::SizeCeiling(set) => {
                let (_, member) = store.member_sort(set).ok_or_else(misshapen)?;
                let most = store.count_of(member).ok_or_else(misshapen)?;
                let (size, most) = (store.size(set), store.int(most));
                store.at_most(size, most)?
            }
            Axiom::RangeSize { set, from, to } => {
                let (size, zero, one) = (store.size(set), store.int(0), store.int(1));
                let nonempty = store.at_most(from, to)?;
                let empty = store.not(nonempty);
                let diff = plus(store, to, from, -1)?;
                let span = plus(store, diff, one, 1)?;
                let eq_span = store.same(size, span)?;
                let eq_zero = store.same(size, zero)?;
                let when_nonempty = store.implies(nonempty, eq_span);
                let when_empty = store.implies(empty, eq_zero);
                store.and([when_nonempty, when_empty])
            }
            Axiom::Within(Within { leaf, inner, outer }) => {
                let (small, large) = (store.size(inner), store.size(outer));
                let (no_more, fewer) = (store.at_most(small, large)?, store.below(small, large)?);
                let (not_within, one) = (store.not(leaf), store.same_leaf(inner, outer));
                let first = store.or([not_within, no_more]);
                let second = store.or([not_within, fewer, one]);
                store.and([first, second])
            }
            Axiom::Larger { set, than } => {
                let (_, of) = store.member_sort(set).ok_or_else(misshapen)?;
                let var = store.open(of);
                let inside = store.in_set(var, than);
                store.close();
                let within = store.every(set, var, inside);
                let member = store.witness(of, within, Chosen::Fails);
                let (inside, other) = (store.in_set(member, set), store.in_set(member, than));
                let outside = store.not(other);
                let found = store.and([inside, outside]);
                let (size, most) = (store.size(set), store.size(than));
                let no_larger = store.at_most(size, most)?;
                store.or([no_larger, found])
            }
            Axiom::Image(SetImage {
                image,
                back,
                from,
                takes,
            }) => {
                let (sort, _) = store.member_sort(from).ok_or_else(misshapen)?;
                let kept = takes.map(|takes| store.kept((sort, from), takes));
                let most = store.size(kept.as_ref().map_or(from, |kept| kept.members));
                let size = store.size(image);
                let (not_image, no_larger) = (store.not(back), store.at_most(size, most)?);
                let mut parts = vec![store.or([not_image, no_larger])];
                parts.extend(kept.into_iter().flat_map(|kept| [kept.within, kept.exact]));
                store.and(parts)
            }
            Axiom::UniverseAt { univ, member } => {
                let given = store.subst(univ.given, univ.var, member)?;
                let typed = store.subst(univ.holds, univ.var, member)?;
                let inside = store.in_set(member, univ.set);
                let guard = store.and([given, typed]);
                store.implies(guard, inside)
            }
            Axiom::OverTypes { every, law } => store.implies(every, law),
            Axiom::EveryAt {
                every:
                    Every {
                        leaf,
                        set,
                        var,
                        body,
                    },
                member,
            } => {
                let inside = store.in_set(member, set);
                let (fails, outside) = (store.not(leaf), store.not(inside));
                let holds = store.subst(body, var, member)?;
                store.or([fails, outside, holds])
            }
            Axiom::EveryWitness(Every {
                leaf,
                set,
                var,
                body,
            }) => {
                let witness = store.witness(store.sort(var), leaf, Chosen::Fails);
                let inside = store.in_set(witness, set);
                let holds = store.subst(body, var, witness)?;
                let fails = store.not(holds);
                let found = store.and([inside, fails]);
                store.or([leaf, found])
            }
            Axiom::SetsTold(SetsSame {
                leaf,
                sets: (a, b),
                of,
            }) => {
                let witness = store.witness(of, leaf, Chosen::Fails);
                let inside = (store.in_set(witness, a), store.in_set(witness, b));
                let both = store.iff(inside.0, inside.1);
                let one = store.not(both);
                store.or([leaf, one])
            }
            Axiom::CountBelow { set, members } => {
                let count =
                    i128::try_from(members.len()).map_err(|_| Unknown::limit(Limit::Range))?;
                let mut parts = Vec::new();
                for (i, &member) in members.iter().enumerate() {
                    let inside = store.in_set(member, set);
                    parts.push(store.not(inside));
                    for &earlier in &members[..i] {
                        parts.push(store.same(earlier, member)?);
                    }
                }
                let (count, size) = (store.int(count), store.size(set));
                parts.push(store.at_most(count, size)?);
                store.or(parts)
            }
            Axiom::Nth { set, n } => {
                let (_, of) = store.member_sort(set).ok_or_else(misshapen)?;
                let named: Vec<TermId> = (1..n)
                    .map(|k| store.witness(of, set, Chosen::Nth(k)))
                    .collect();
                let member = store.witness(of, set, Chosen::Nth(n));
                let inside = store.in_set(member, set);
                let unlike = unlike(store, of, &named, member)?;
                let (place, size) = (store.int(i128::from(n)), store.size(set));
                let there = store.and([inside, unlike]);
                let fewer = store.below(size, place)?;
                store.or([fewer, there])
            }
            Axiom::OpMember { member, set } => {
                let inside = store.in_set(member, set.set);
                let means = member_of(store, set.op, member, &set.args)?;
                store.iff(inside, means)
            }
            Axiom::Made { made, head, fields } => {
                let at = head.place;
                let data = store
                    .data(Sort::from(head.sort))
                    .cloned()
                    .ok_or_else(misshapen)?;
                let variant = data.variants().get(at).cloned().ok_or_else(misshapen)?;
                let mut parts = Vec::with_capacity(fields.len() + 1);
                parts.extend(of_variant(store, &data, made, at)?);
                for (read, &field) in variant.iter().zip(fields.iter()) {
                    let read = store.apply(*read, &[made]).map_err(Defect::unbuilt)?;
                    parts.push(store.same(read, field)?);
                }
                store.and(parts)
            }
            Axiom::MadeField {
                made,
                getter,
                field,
            } => {
                let read = store.apply(getter, &[made]).map_err(Defect::unbuilt)?;
                store.same(read, field)?
            }
            Axiom::Extensional(a, b) => {
                let differs = extensional_differs(store, a, b)?;
                let same = store.same_leaf(a, b);
                store.or([differs, same])
            }
            Axiom::DataRank(rank) => data_rank(store, rank)?,
            Axiom::SeqLength(t) => seq_length(store, t)?,
            Axiom::DecimalDigits { text, case } => decimal_digits(store, text, case)?,
            Axiom::DecimalLength(text) => decimal_length(store, text)?,
            Axiom::DecimalRead(text) => {
                let (sort, n) = decimal_of(store, text)?;
                let read = store.decimal_built(sort, DecimalOp::Read, text);
                store.same(read, n)?
            }
            Axiom::DecimalFigure { text, place } => decimal_figure(store, text, place)?,
            Axiom::SeqElement { op, place } => seq_element(store, &op, place)?,
            Axiom::SeqAgree { a, b, place } => {
                // `same_leaf` keeps the equality leaf that equality holds true even when `same` folds two differing literals to false.
                let one = store.same_leaf(a, b);
                let agree = match place {
                    None => {
                        let (x, y) = (length(store, a)?, length(store, b)?);
                        store.same(x, y)?
                    }
                    Some(p) => {
                        let (x, y) = (at(store, a, p)?, at(store, b, p)?);
                        store.same(x, y)?
                    }
                };
                store.implies(one, agree)
            }
            Axiom::SeqWrittenAt {
                seq,
                index,
                at: pos,
            } => {
                let elem = store
                    .written(seq)
                    .and_then(|items| items.get(pos).copied())
                    .ok_or_else(misshapen)?;
                let k = store.int(i128::try_from(pos).map_err(|_| Unknown::limit(Limit::Range))?);
                let is = store.same(index, k)?;
                let read = at(store, seq, index)?;
                let same = store.same(read, elem)?;
                store.implies(is, same)
            }
            Axiom::SeqReadAt { seq, read, at: pos } => {
                let elem = store
                    .written(seq)
                    .and_then(|items| items.get(pos).copied())
                    .ok_or_else(misshapen)?;
                let Some((SeqOp::At, &[of, index])) = store.seq_app(read) else {
                    return Err(misshapen());
                };
                let k = store.int(i128::try_from(pos).map_err(|_| Unknown::limit(Limit::Range))?);
                let (one, is) = (store.same_leaf(seq, of), store.same(index, k)?);
                let both = store.and([one, is]);
                let same = store.same(read, elem)?;
                store.implies(both, same)
            }
            Axiom::SeqMember { member, x, seq: l } => {
                let w = store.witness(Sort::INT, member, Chosen::Fails);
                let (len, there) = (length(store, l)?, at(store, l, w)?);
                let placed = within(store, w, len)?;
                let is = store.same(there, x)?;
                let both = store.and([placed, is]);
                store.implies(member, both)
            }
            Axiom::SeqPlaced { seq, place } => {
                let (len, there) = (length(store, seq)?, at(store, seq, place)?);
                let placed = within(store, place, len)?;
                let all = members(store, seq)?;
                let inside = store.in_set(there, all);
                store.implies(placed, inside)
            }
            Axiom::SeqIndex(Indexed { index, seq: l, x }) => {
                let all = members(store, l)?;
                let inside = store.in_set(x, all);
                let (len, there) = (length(store, l)?, at(store, l, index)?);
                let placed = within(store, index, len)?;
                let is = store.same(there, x)?;
                let found = store.and([placed, is]);
                let none = store.int(-1);
                let missing = store.same(index, none)?;
                let (one, outside) = (store.implies(inside, found), store.not(inside));
                let other = store.implies(outside, missing);
                store.and([one, other])
            }
            Axiom::SeqIndexFirst {
                index: Indexed { index, seq: l, x },
                place,
            } => {
                let before = within(store, place, index)?;
                let there = at(store, l, place)?;
                let is = store.same(there, x)?;
                let not = store.not(is);
                store.implies(before, not)
            }
            Axiom::SeqLastIndex(Indexed { index, seq: l, x }) => {
                let len = length(store, l)?;
                let placed = within(store, index, len)?;
                let there = at(store, l, index)?;
                let is = store.same(there, x)?;
                let found = store.and([placed, is]);
                let none = store.int(-1);
                let missing = store.same(index, none)?;
                store.or([missing, found])
            }
            Axiom::SeqLastIndexLast {
                index: Indexed { index, seq: l, x },
                place,
            } => {
                let len = length(store, l)?;
                let placed = within(store, place, len)?;
                let past = store.below(index, place)?;
                let after = store.and([placed, past]);
                let there = at(store, l, place)?;
                let is = store.same(there, x)?;
                let not = store.not(is);
                store.implies(after, not)
            }
            Axiom::SeqTrimEnd(Trimmed { out, seq, x }) => {
                let (sort, _) = store.element_sort(seq).ok_or_else(misshapen)?;
                let len = length(store, seq)?;
                let e = length(store, out)?;
                let (zero, one) = (store.int(0), store.int(1));
                let lo = store.at_most(zero, e)?;
                let hi = store.at_most(e, len)?;
                let taken = store
                    .seq_op(SeqOp::Moves(Moving::Take), &[seq, e])
                    .map_err(Defect::unbuilt)?;
                let same_take = store.same(out, taken)?;
                let dropped = store
                    .seq_op(SeqOp::Moves(Moving::Drop), &[seq, e])
                    .map_err(Defect::unbuilt)?;
                let unit = store.listed(sort, &[x]);
                let lhs = store.join(sort, dropped, unit);
                let rhs = store.join(sort, unit, dropped);
                let all_x = store.same(lhs, rhs)?;
                let is_zero = store.same(e, zero)?;
                let prev = plus(store, e, one, -1)?;
                let last_el = at(store, seq, prev)?;
                let is_x = store.same(last_el, x)?;
                let not_x = store.not(is_x);
                let ends = store.or([is_zero, not_x]);
                store.and([lo, hi, same_take, all_x, ends])
            }
            Axiom::SeqTrimEndAt {
                trimmed: Trimmed { out, seq, x },
                place,
            } => {
                let len = length(store, seq)?;
                let placed = within(store, place, len)?;
                let there = at(store, seq, place)?;
                let is_x = store.same(there, x)?;
                let not_x = store.not(is_x);
                let cond = store.and([placed, not_x]);
                let e = length(store, out)?;
                let past = store.below(place, e)?;
                store.implies(cond, past)
            }
            Axiom::SeqContains(contained) => {
                let w = store.witness(Sort::INT, contained.contains, Chosen::Fails);
                let holds = held_from(store, contained, w)?;
                store.implies(contained.contains, holds)
            }
            Axiom::SeqContainsAt { contains, place } => {
                let holds = held_from(store, contains, place)?;
                store.implies(holds, contains.contains)
            }
            Axiom::SeqContainsJoined { contains, join } => {
                let of_the_join = store
                    .seq_op(SeqOp::Contains, &[join, contains.part])
                    .map_err(Defect::unbuilt)?;
                let one = store.same_leaf(contains.whole, join);
                let both = store.and([one, of_the_join]);
                store.implies(both, contains.contains)
            }
            Axiom::SeqContainsThrough(ContainedThrough {
                contains,
                outer,
                inner,
            }) => {
                let whole = store.same_leaf(contains.whole, outer.whole);
                let between = store.same_leaf(outer.part, inner.whole);
                let part = store.same_leaf(inner.part, contains.part);
                let all = store.and([whole, outer.contains, between, inner.contains, part]);
                store.implies(all, contains.contains)
            }
            Axiom::SeqFlatten { flat, lists } => seq_flatten(store, flat, lists)?,
            Axiom::SeqFlattenJoin(FlatJoin {
                flat,
                lists,
                join,
                parts: (a, b),
            }) => {
                let parts = seq_flatten_parts(store, flat, (a, b))?;
                let same = store.same_leaf(lists, join);
                store.implies(same, parts)
            }
            Axiom::SeqFlattenUnroll { flat, lists, count } => {
                seq_flatten_unroll(store, flat, lists, count)?
            }
            Axiom::SeqFlattenMember { member, x, lists } => {
                let w = store.witness(Sort::INT, member, Chosen::Outer);
                let len = length(store, lists)?;
                let placed = within(store, w, len)?;
                let inner = at(store, lists, w)?;
                let all = members(store, inner)?;
                let inside = store.in_set(x, all);
                let both = store.and([placed, inside]);
                store.implies(member, both)
            }
            Axiom::SeqFlattenMemberIn {
                flat,
                lists,
                index,
                x,
            } => {
                let len = length(store, lists)?;
                let placed = within(store, index, len)?;
                let inner = at(store, lists, index)?;
                let m_inner = members(store, inner)?;
                let m_flat = members(store, flat)?;
                let in_inner = store.in_set(x, m_inner);
                let in_flat = store.in_set(x, m_flat);
                let prem = store.and([placed, in_inner]);
                store.implies(prem, in_flat)
            }
            Axiom::SeqJoinMembers { seq, join, a, b } => {
                let (m_seq, m_a, m_b) =
                    (members(store, seq)?, members(store, a)?, members(store, b)?);
                let union = store.set_op(SetOp::Combined(Combine::Union), &[m_a, m_b]);
                let eq = store.same(m_seq, union)?;
                if seq == join {
                    eq
                } else {
                    let same_seq = store.same_leaf(seq, join);
                    store.implies(same_seq, eq)
                }
            }
            Axiom::SeqCutJoined { cut, join } => seq_cut_joined(store, cut, join)?,
            Axiom::SeqJoinedAs { seq, known } => {
                let joined = store.joined_as(seq, &known)?;
                let is = known.iter().map(|&(part, is)| store.same_leaf(part, is));
                let is: Vec<TermId> = is.collect();
                // The leaf itself: how the two are joined is what it says.
                let (is, one) = (store.and(is), store.same_leaf(seq, joined));
                store.implies(is, one)
            }
            Axiom::SeqCountBounds { app, seq } => {
                let zero = store.int(0);
                let len = length(store, seq)?;
                let lo = store.at_most(zero, app)?;
                let hi = store.at_most(app, len)?;
                store.and([lo, hi])
            }
            Axiom::SeqCountListed { spec, seq, listed } => {
                seq_count_listed(store, spec, seq, listed)?
            }
            Axiom::SeqCountMoved { spec, seq, op } => seq_count_moved(store, spec, seq, &op)?,
            Axiom::SeqCountWitness {
                app,
                seq,
                spec,
                positive,
            } => seq_count_witness(store, app, seq, spec, positive)?,
            Axiom::SeqCountAt {
                app,
                seq,
                place,
                spec,
                positive,
            } => seq_count_at(store, app, seq, place, spec, positive)?,
            Axiom::SeqCountUnroll {
                app,
                seq,
                spec,
                count,
            } => seq_count_unroll(store, app, seq, spec, count)?,
            Axiom::SeqExtensional(a, b) => {
                let one = store.same_leaf(a, b);
                let place = store.witness(Sort::INT, one, Chosen::Fails);
                let (la, lb) = (length(store, a)?, length(store, b)?);
                let lengths = store.same(la, lb)?;
                let longer = store.not(lengths);
                let (at_a, at_b) = (at(store, a, place)?, at(store, b, place)?);
                let placed = within(store, place, la)?;
                let same = store.same(at_a, at_b)?;
                let differs = store.not(same);
                let there = store.and([placed, differs]);
                store.or([one, longer, there])
            }
            Axiom::MapExtensional(a, b) => {
                let (sort, key, _) = store.entry_sorts(a).ok_or_else(misshapen)?;
                let one = store.same_leaf(a, b);
                let w = store.witness(key, one, Chosen::Fails);
                let (ka, kb) = (store.keys(sort, a), store.keys(sort, b));
                let (in_a, in_b) = (store.in_set(w, ka), store.in_set(w, kb));
                let both = store.iff(in_a, in_b);
                let keys = store.not(both);
                let ga = store.get_at(sort, a, w).map_err(Defect::unbuilt)?;
                let gb = store.get_at(sort, b, w).map_err(Defect::unbuilt)?;
                let same = store.same(ga, gb)?;
                let differs = store.not(same);
                let values = store.and([in_a, differs]);
                store.or([one, keys, values])
            }
            Axiom::MapEmpty { map, empty } => {
                let (sort, ..) = store.entry_sorts(map).ok_or_else(misshapen)?;
                let one = store.same_leaf(map, empty);
                let (keys, none) = (store.keys(sort, map), store.keys(sort, empty));
                let bare = store.same(keys, none)?;
                store.implies(one, bare)
            }
            Axiom::Computed(ComputedFact {
                app,
                parts,
                args,
                value,
                ..
            }) => {
                if parts.len() != args.len() {
                    return Err(misshapen());
                }
                let mut same = Vec::with_capacity(parts.len());
                for (&part, arg) in parts.iter().zip(&args) {
                    let written = store
                        .value_term(arg, store.sort(part))
                        .ok_or_else(misshapen)?;
                    same.push(store.same(part, written)?);
                }
                let result = store
                    .value_term(&value, store.sort(app))
                    .ok_or_else(misshapen)?;
                let (there, is) = (store.and(same), store.same(app, result)?);
                store.implies(there, is)
            }
        })
    }
}

/// That two values `a` and `b` of a data sort differ on their tag or on at
/// least one field of an active variant.
pub(crate) fn extensional_differs<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    a: TermId,
    b: TermId,
) -> Result<TermId, Unanswered> {
    let data = store.data(store.sort(a)).cloned().ok_or_else(misshapen)?;
    let mut parts = Vec::new();
    if let Some(tag) = data.tag() {
        let at_a = store.apply(tag, &[a]).map_err(Defect::unbuilt)?;
        let at_b = store.apply(tag, &[b]).map_err(Defect::unbuilt)?;
        let same = store.same(at_a, at_b)?;
        parts.push(store.not(same));
    }
    for (at, fields) in data.variants().iter().enumerate() {
        let mut differs = Vec::with_capacity(fields.len());
        for field in fields {
            let at_a = store.apply(*field, &[a]).map_err(Defect::unbuilt)?;
            let at_b = store.apply(*field, &[b]).map_err(Defect::unbuilt)?;
            let same = store.same(at_a, at_b)?;
            differs.push(store.not(same));
        }
        let mut both: Vec<TermId> = of_variant(store, &data, a, at)?.into_iter().collect();
        both.push(store.or(differs));
        parts.push(store.and(both));
    }
    Ok(store.or(parts))
}

/// That the value `t` of the data sort is of the variant at the place, as
/// its tag gives it: nothing where the sort has one variant.
fn of_variant<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    data: &Data,
    t: TermId,
    at: usize,
) -> Result<Option<TermId>, Unanswered> {
    let Some(tag) = data.tag() else {
        return Ok(None);
    };
    let read = store.apply(tag, &[t]).map_err(Defect::unbuilt)?;
    let value = store.variant_tag(data, at).ok_or_else(misshapen)?;
    Ok(Some(store.same(read, value)?))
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
    let data = store
        .data(store.sort(parent))
        .cloned()
        .ok_or_else(misshapen)?;
    let mut conds = Vec::new();
    conds.extend(of_variant(store, &data, parent, variant)?);
    let field = store.apply(getter, &[parent]).map_err(Defect::unbuilt)?;
    let child = match step {
        SubtermStep::Direct => field,
        SubtermStep::SeqAt(place) => {
            let len = length(store, field)?;
            conds.push(within(store, place, len)?);
            at(store, field, place)?
        }
        SubtermStep::SetMember(member) => {
            let (set_sort, _) = store.member_sort(field).ok_or_else(misshapen)?;
            let inside = store
                .member(set_sort, member, field)
                .map_err(Defect::unbuilt)?;
            conds.push(inside);
            member
        }
        SubtermStep::MapKey(key) => {
            let (map_sort, _, _) = store.entry_sorts(field).ok_or_else(misshapen)?;
            let keys = store.keys(map_sort, field);
            let inside = store.in_set(key, keys);
            conds.push(inside);
            key
        }
        SubtermStep::MapValue(key) => {
            let (map_sort, _, _) = store.entry_sorts(field).ok_or_else(misshapen)?;
            let keys = store.keys(map_sort, field);
            let inside = store.in_set(key, keys);
            conds.push(inside);
            store
                .get_at(map_sort, field, key)
                .map_err(Defect::unbuilt)?
        }
    };
    let r_parent = store
        .apply(rank_parent, &[parent])
        .map_err(Defect::unbuilt)?;
    let r_child = store.apply(rank_child, &[child]).map_err(Defect::unbuilt)?;
    let ordered = store.below(r_child, r_parent)?;
    Ok(if conds.is_empty() {
        ordered
    } else {
        let cond = store.and(conds);
        store.implies(cond, ordered)
    })
}

/// That `member` is none of `earlier`, the members of lower places. In a
/// sort with an order the places follow it, so the one before is below.
fn unlike<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    of: Sort,
    earlier: &[TermId],
    member: TermId,
) -> Result<TermId, Unanswered> {
    Ok(if of.is_num() {
        match earlier.last() {
            Some(&before) => store.below(before, member)?,
            None => store.konst(true),
        }
    } else {
        let mut parts = Vec::with_capacity(earlier.len());
        for &other in earlier {
            let same = store.same(other, member)?;
            parts.push(store.not(same));
        }
        store.and(parts)
    })
}

/// What it is for `member` to be in the set an operation makes of `args`.
fn member_of<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    op: SetOp,
    member: TermId,
    args: &[TermId],
) -> Result<TermId, Unanswered> {
    match op {
        SetOp::Combined(how) => {
            let x = store.in_set(member, args[0]);
            let y = store.in_set(member, args[1]);
            Ok(how.holds(x, y, &mut Terms(store)))
        }
        SetOp::Listed(_) => {
            let mut any = Vec::with_capacity(args.len());
            for &one in args {
                any.push(store.same(member, one)?);
            }
            Ok(store.or(any))
        }
        SetOp::Range(_) => {
            let (from, to) = (
                store.at_most(args[0], member)?,
                store.at_most(member, args[1])?,
            );
            Ok(store.and([from, to]))
        }
    }
}

fn length<K: Clone + Eq + Hash>(store: &mut Store<K>, seq: TermId) -> Result<TermId, Unanswered> {
    store
        .seq_op(SeqOp::Length, &[seq])
        .map_err(|e| Unanswered::from(Defect::unbuilt(e)))
}

fn at<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    seq: TermId,
    place: TermId,
) -> Result<TermId, Unanswered> {
    store
        .seq_op(SeqOp::At, &[seq, place])
        .map_err(|e| Unanswered::from(Defect::unbuilt(e)))
}

/// The set of a sequence's elements.
fn members<K: Clone + Eq + Hash>(store: &mut Store<K>, seq: TermId) -> Result<TermId, Unanswered> {
    let (_, element) = store.element_sort(seq).ok_or_else(misshapen)?;
    let set = store.set_sort(element);
    store
        .seq_op(SeqOp::Members(set), &[seq])
        .map_err(|e| Unanswered::from(Defect::unbuilt(e)))
}

/// That `place` is from 0 to below `end`.
fn within<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    place: TermId,
    end: TermId,
) -> Result<TermId, Unanswered> {
    let zero = store.int(0);
    let (from, below) = (store.at_most(zero, place)?, store.below(place, end)?);
    Ok(store.and([from, below]))
}

/// That the part of `contains` stands in the whole from `place`.
fn held_from<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    contains: Contained,
    place: TermId,
) -> Result<TermId, Unanswered> {
    let (a, b) = (contains.whole, contains.part);
    let (la, lb) = (length(store, a)?, length(store, b)?);
    let zero = store.int(0);
    let from = store.at_most(zero, place)?;
    let end = store
        .linear(place)
        .plus(&store.linear(lb), Rational::from(1))?;
    let end = store.num(end);
    let fits = store.at_most(end, la)?;
    let rest = store
        .seq_op(SeqOp::Moves(Moving::Drop), &[a, place])
        .map_err(Defect::unbuilt)?;
    let part = store
        .seq_op(SeqOp::Moves(Moving::Take), &[rest, lb])
        .map_err(Defect::unbuilt)?;
    let is = store.same(part, b)?;
    Ok(store.and([from, fits, is]))
}

/// A sequence's length is at least 0, and the length its operation gives.
fn seq_length<K: Clone + Eq + Hash>(store: &mut Store<K>, t: TermId) -> Result<TermId, Unanswered> {
    let len = length(store, t)?;
    let zero = store.int(0);
    let mut parts = vec![store.at_most(zero, len)?];
    let moved = (store.seq_app(t)).and_then(|(op, args)| Some((op.moving()?, args.to_vec())));
    if let Some((how, args)) = moved {
        parts.extend(lengths(store, how, &args, (len, zero))?);
    }
    Ok(store.and(parts))
}

/// That the int `n` is of `case`: its magnitude has that many digits.
fn decimal_range<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    n: TermId,
    case: crate::decimal::DigitCase,
) -> Result<TermId, Unanswered> {
    let low = match (case.digits, case.negative) {
        (1, false) => 0,
        (1, true) => 1,
        (_, _) => 10i128.pow(u32::from(case.digits) - 1),
    };
    let high = 10i128.pow(u32::from(case.digits)) - 1;
    let (from, to) = if case.negative {
        (-high, -low)
    } else {
        (low, high)
    };
    let (from, to) = (store.int(from), store.int(to));
    let (above, below) = (store.at_most(from, n)?, store.at_most(n, to)?);
    Ok(store.and([above, below]))
}

/// The length of the decimal text `text`: at least 1, for each case of
/// its int the digit count, one more where the int is below 0, and more
/// than the cases' longest for an int beyond them.
fn decimal_length<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    text: TermId,
) -> Result<TermId, Unanswered> {
    let app = store.app(text).ok_or_else(misshapen)?;
    let n = *app.args().first().ok_or_else(misshapen)?;
    let len = length(store, text)?;
    let one = store.int(1);
    let mut parts = vec![store.at_most(one, len)?];
    for negative in [false, true] {
        for digits in 1..=crate::decimal::MOST_DIGITS {
            let case = crate::decimal::DigitCase { negative, digits };
            let range = decimal_range(store, n, case)?;
            let counted = store.int(i128::from(digits) + i128::from(negative));
            let is = store.same(len, counted)?;
            parts.push(store.implies(range, is));
        }
        // An int beyond the cases has a text longer than theirs.
        let digits = crate::decimal::MOST_DIGITS;
        let edge = 10i128.pow(u32::from(digits));
        let (edge, beyond) = (
            store.int(if negative { -edge } else { edge }),
            store.int(i128::from(digits) + 1 + i128::from(negative)),
        );
        let past = if negative {
            store.at_most(n, edge)?
        } else {
            store.at_most(edge, n)?
        };
        let longer = store.at_most(beyond, len)?;
        parts.push(store.implies(past, longer));
    }
    Ok(store.and(parts))
}

/// The sort of the decimal text `text`, and the int it is the text of.
fn decimal_of<K: Clone + Eq + Hash>(
    store: &Store<K>,
    text: TermId,
) -> Result<(SeqSort, TermId), Unanswered> {
    let app = store.app(text).ok_or_else(misshapen)?;
    let Symbol::Decimal(DecimalHead { text: sort, .. }) = app.head() else {
        return Err(misshapen());
    };
    Ok((sort, *app.args().first().ok_or_else(misshapen)?))
}

/// The character of the decimal text `text` at `place`, as
/// [`Axiom::DecimalFigure`] says.
fn decimal_figure<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    text: TermId,
    place: TermId,
) -> Result<TermId, Unanswered> {
    let (_, n) = decimal_of(store, text)?;
    let (len, x) = (length(store, text)?, at(store, text, place)?);
    let placed = within(store, place, len)?;
    let zero = store.int(0);
    let (is_first, below) = (store.same(place, zero)?, store.below(n, zero)?);
    let is_signed = store.and([is_first, below]);
    let minus = store.char('-');
    let is_minus = store.same(x, minus)?;
    let mut figures = Vec::with_capacity(10);
    for figure in '0'..='9' {
        let figure = store.char(figure);
        figures.push(store.same(x, figure)?);
    }
    let is_figure = store.or(figures);
    let unsigned = store.not(is_signed);
    let (one, other) = (
        store.implies(is_signed, is_minus),
        store.implies(unsigned, is_figure),
    );
    let holds = store.and([one, other]);
    Ok(store.implies(placed, holds))
}

/// The decimal text `text` stated by its digits where its int is of
/// `case`, as [`Axiom::DecimalDigits`] says.
fn decimal_digits<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    text: TermId,
    case: crate::decimal::DigitCase,
) -> Result<TermId, Unanswered> {
    let app = store.app(text).ok_or_else(misshapen)?;
    let Symbol::Decimal(DecimalHead { text: sort, .. }) = app.head() else {
        return Err(misshapen());
    };
    let n = *app.args().first().ok_or_else(misshapen)?;
    let sign: i128 = if case.negative { -1 } else { 1 };
    let range = decimal_range(store, n, case)?;
    let zero = store.int(0);
    let mut sum = store.linear(zero);
    let mut parts = Vec::new();
    for place in 0..case.digits {
        let digit = store.decimal_built(sort, DecimalOp::Digit(place), n);
        let unit = sign * 10i128.pow(u32::from(place));
        sum = sum.plus(&store.linear(digit), Rational::from(unit))?;
        let (one, nine) = (store.int(1), store.int(9));
        parts.push(store.at_most(zero, digit)?);
        parts.push(store.at_most(digit, nine)?);
        if place + 1 == case.digits && case.digits > 1 {
            parts.push(store.at_most(one, digit)?);
        }
        // The digit's character stands at its place from the left.
        let from_left = i128::from(case.digits - 1 - place) + i128::from(case.negative);
        let pos = store.int(from_left);
        let element = at(store, text, pos)?;
        for j in 0..=9u8 {
            let is = store.int(i128::from(j));
            let when = store.same(digit, is)?;
            let figure = store.char(char::from(b'0' + j));
            let is_figure = store.same(element, figure)?;
            parts.push(store.implies(when, is_figure));
        }
    }
    let sum = store.num(sum);
    parts.push(store.same(n, sum)?);
    if case.negative {
        let (zero_at, minus) = (at(store, text, zero)?, store.char('-'));
        parts.push(store.same(zero_at, minus)?);
    }
    let all = store.and(parts);
    Ok(store.implies(range, all))
}

/// The sum `a + by·b`, as a term.
fn plus<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    a: TermId,
    b: TermId,
    by: i128,
) -> Result<TermId, Unanswered> {
    let sum = store.linear(a).plus(&store.linear(b), Rational::from(by))?;
    Ok(store.num(sum))
}

/// The length the operation `how` gives of `args`, as facts of `len`, the
/// length of its term, with `zero` the term of 0.
fn lengths<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    how: Moving,
    args: &[TermId],
    (len, zero): (TermId, TermId),
) -> Result<Vec<TermId>, Unanswered> {
    let la = length(store, args[0])?;
    let gives = match how {
        Moving::Join => {
            let lb = length(store, args[1])?;
            plus(store, la, lb, 1)?
        }
        Moving::Take => return cut(store, true, (la, args[1]), (len, zero)),
        Moving::Drop => return cut(store, false, (la, args[1]), (len, zero)),
        Moving::Replace | Moving::Singly(_) => la,
        Moving::Insert => {
            let one = store.int(1);
            plus(store, la, one, 1)?
        }
    };
    Ok(vec![store.same(len, gives)?])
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
    let (none, all) = (store.at_most(n, zero)?, store.at_most(la, n)?);
    let (some, short) = (store.at_most(zero, n)?, store.at_most(n, la)?);
    let inside = store.and([some, short]);
    let given = if take {
        [zero, n, la]
    } else {
        [la, plus(store, la, n, -1)?, zero]
    };
    let mut parts = Vec::with_capacity(3);
    for (when, gives) in [none, inside, all].into_iter().zip(given) {
        let is = store.same(len, gives)?;
        parts.push(store.implies(when, is));
    }
    Ok(parts)
}

/// The element of the sequence `op` makes at `place`, where `place` is
/// within it.
fn seq_element<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    op: &SeqMoved,
    place: TermId,
) -> Result<TermId, Unanswered> {
    let (len, x) = (length(store, op.t)?, at(store, op.t, place)?);
    let placed = within(store, place, len)?;
    let zero = store.int(0);
    let holds = Elements {
        store,
        args: &op.args,
        place,
        x,
        zero,
    }
    .of(op.how)?;
    Ok(store.implies(placed, holds))
}

/// Empty, singleton, and join homomorphism facts of `flat = flatten(lists)`.
fn seq_flatten<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    flat: TermId,
    lists: TermId,
) -> Result<TermId, Unanswered> {
    let (inner_sort, _) = store.element_sort(flat).ok_or_else(misshapen)?;
    let len = length(store, lists)?;
    let (zero, one) = (store.int(0), store.int(1));
    let empty_lists = store.same(len, zero)?;
    let empty_seq = store.listed(inner_sort, &[]);
    let empty_flat = store.same(flat, empty_seq)?;
    let on_empty = store.implies(empty_lists, empty_flat);
    let one_list = store.same(len, one)?;
    let first = at(store, lists, zero)?;
    let same_first = store.same(flat, first)?;
    let on_one = store.implies(one_list, same_first);
    let mut parts = vec![on_empty, on_one];
    if let Some((SeqOp::Moves(Moving::Join), &[a, b])) = store.seq_app(lists) {
        parts.push(seq_flatten_parts(store, flat, (a, b))?);
    }
    Ok(store.and(parts))
}

/// That `flat` is `flatten(a)` joined with `flatten(b)`.
fn seq_flatten_parts<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    flat: TermId,
    (a, b): (TermId, TermId),
) -> Result<TermId, Unanswered> {
    let (inner_sort, _) = store.element_sort(flat).ok_or_else(misshapen)?;
    let mut flatten = |part: TermId| {
        let flat = store.seq_op(SeqOp::Flatten(inner_sort), &[part]);
        flat.map_err(Defect::unbuilt)
    };
    let (fa, fb) = (flatten(a)?, flatten(b)?);
    let joined = store.join(inner_sort, fa, fb);
    Ok(store.same(flat, joined)?)
}

/// When `length(lists) = count`, `flat = flatten(lists)` equals the join of `lists[0..count]`.
fn seq_flatten_unroll<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    flat: TermId,
    lists: TermId,
    count: usize,
) -> Result<TermId, Unanswered> {
    let (inner_sort, _) = store.element_sort(flat).ok_or_else(misshapen)?;
    let len = length(store, lists)?;
    let k = store.int(i128::try_from(count).map_err(|_| Unknown::limit(Limit::Range))?);
    let has_len = store.same(len, k)?;
    let expected = if count == 0 {
        store.listed(inner_sort, &[])
    } else {
        let zero = store.int(0);
        let mut acc = at(store, lists, zero)?;
        for idx in 1..count {
            let p = store.int(i128::try_from(idx).map_err(|_| Unknown::limit(Limit::Range))?);
            let next = at(store, lists, p)?;
            acc = store.join(inner_sort, acc, next);
        }
        acc
    };
    let same = store.same(flat, expected)?;
    Ok(store.implies(has_len, same))
}

/// Builds the 0/1 indicator `ite(pred[var := elem], 1, 0)` together with
/// explicit `0 ≤ bit ≤ 1` and case implications.
fn count_indicator<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    elem: TermId,
    facts: &mut Vec<TermId>,
) -> Result<TermId, Unanswered> {
    let cond = store.subst(spec.pred, spec.var, elem)?;
    let (zero, one) = (store.int(0), store.int(1));
    let bit = store.ite(cond, one, zero);
    if store.truth_of(cond).is_none() {
        let not_cond = store.not(cond);
        facts.push(store.at_most(zero, bit)?);
        facts.push(store.at_most(bit, one)?);
        let is_one = store.same(bit, one)?;
        let is_zero = store.same(bit, zero)?;
        facts.push(store.implies(cond, is_one));
        facts.push(store.implies(not_cond, is_zero));
    }
    Ok(bit)
}

/// Element count of `seq` when `seq = listed` (a literal sequence).
fn seq_count_listed<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    seq: TermId,
    listed: TermId,
) -> Result<TermId, Unanswered> {
    let items = store.written(listed).ok_or_else(misshapen)?.to_vec();
    let app = store.seq_count_apply(spec.func, seq);
    let mut sum = Linear::constant(Rational::from(0));
    let mut parts = Vec::new();
    for item in items {
        let bit = count_indicator(store, spec, item, &mut parts)?;
        sum = sum.plus(&store.linear(bit), Rational::from(1))?;
    }
    let total = store.num(sum);
    parts.push(store.same(app, total)?);
    let body = store.and(parts);
    Ok(if seq == listed {
        body
    } else {
        let same = store.same_leaf(seq, listed);
        store.implies(same, body)
    })
}

/// That `cut`, a take or a drop of a sequence, is what it takes or drops of
/// `join`, or of its two parts, where the sequence is `join`.
fn seq_cut_joined<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    cut: TermId,
    join: TermId,
) -> Result<TermId, Unanswered> {
    let Some((SeqOp::Moves(how), &[seq, n])) = store.seq_app(cut) else {
        return Err(misshapen());
    };
    if store.written(join).is_some() {
        let taken = (store.seq_op(SeqOp::Moves(how), &[join, n])).map_err(Defect::unbuilt)?;
        let (same, is) = (store.same_leaf(seq, join), store.same_leaf(cut, taken));
        return Ok(store.implies(same, is));
    }
    let Some((SeqOp::Moves(Moving::Join), &[a, b])) = store.seq_app(join) else {
        return Err(misshapen());
    };
    let la = length(store, a)?;
    let past = plus(store, n, la, -1)?;
    let mut taken = |of, at| (store.seq_op(SeqOp::Moves(how), &[of, at])).map_err(Defect::unbuilt);
    let (of_a, of_b) = (taken(a, n)?, taken(b, past)?);
    let (sort, _) = store.element_sort(seq).ok_or_else(misshapen)?;
    let (within_a, beyond_a) = match how {
        Moving::Take => (of_a, store.join(sort, a, of_b)),
        Moving::Drop => (store.join(sort, of_a, b), of_b),
        Moving::Join | Moving::Insert | Moving::Replace | Moving::Singly(_) => {
            return Err(misshapen());
        }
    };
    let in_a = store.at_most(n, la)?;
    let (is_within, is_beyond) = (store.same(cut, within_a)?, store.same(cut, beyond_a)?);
    let each = [store.implies(in_a, is_within), store.or([in_a, is_beyond])];
    let both = store.and(each);
    if seq == join {
        return Ok(both);
    }
    let same = store.same_leaf(seq, join);
    Ok(store.implies(same, both))
}

/// Algebraic element count law when `seq = op.t` for a moving sequence operation.
fn seq_count_moved<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    spec: SeqCount,
    seq: TermId,
    op: &SeqMoved,
) -> Result<TermId, Unanswered> {
    let app = store.seq_count_apply(spec.func, seq);
    let mut parts = Vec::new();
    match op.how {
        Moving::Join => {
            let (a, b) = (op.args[0], op.args[1]);
            let ca = store.seq_count_apply(spec.func, a);
            let cb = store.seq_count_apply(spec.func, b);
            let sum = plus(store, ca, cb, 1)?;
            parts.push(store.same(app, sum)?);
        }
        Moving::Insert => {
            let (a, v) = (op.args[0], op.args[2]);
            let ca = store.seq_count_apply(spec.func, a);
            let bit = count_indicator(store, spec, v, &mut parts)?;
            let sum = plus(store, ca, bit, 1)?;
            parts.push(store.same(app, sum)?);
        }
        Moving::Replace => {
            let (a, i, v) = (op.args[0], op.args[1], op.args[2]);
            let ca = store.seq_count_apply(spec.func, a);
            let la = length(store, a)?;
            let in_bounds = within(store, i, la)?;
            let out_bounds = store.not(in_bounds);
            let old = at(store, a, i)?;
            let old_bit = count_indicator(store, spec, old, &mut parts)?;
            let new_bit = count_indicator(store, spec, v, &mut parts)?;
            let sub = plus(store, ca, old_bit, -1)?;
            let updated = plus(store, sub, new_bit, 1)?;
            let eq_in = store.same(app, updated)?;
            let eq_out = store.same(app, ca)?;
            parts.push(store.implies(in_bounds, eq_in));
            parts.push(store.implies(out_bounds, eq_out));
        }
        Moving::Take | Moving::Drop => {
            let (a, n) = (op.args[0], op.args[1]);
            let taken = store
                .seq_op(SeqOp::Moves(Moving::Take), &[a, n])
                .map_err(Defect::unbuilt)?;
            let dropped = store
                .seq_op(SeqOp::Moves(Moving::Drop), &[a, n])
                .map_err(Defect::unbuilt)?;
            let ca = store.seq_count_apply(spec.func, a);
            let ct = store.seq_count_apply(spec.func, taken);
            let cd = store.seq_count_apply(spec.func, dropped);
            let sum = plus(store, ct, cd, 1)?;
            parts.push(store.same(sum, ca)?);
            if seq != op.t {
                let op_count = store.seq_count_apply(spec.func, op.t);
                parts.push(store.same(app, op_count)?);
            }
            if store.linear(n).constant_value() == Some(Rational::from(1)) {
                let (zero, one) = (store.int(0), store.int(1));
                let la = length(store, a)?;
                let nonempty = store.at_most(one, la)?;
                let first = at(store, a, zero)?;
                let bit = count_indicator(store, spec, first, &mut parts)?;
                let head_eq = store.same(ct, bit)?;
                parts.push(store.implies(nonempty, head_eq));
            }
        }
        // A count of its elements is of another sort than one of `a`'s.
        Moving::Singly(_) => {}
    }
    let body = store.and(parts);
    Ok(if seq == op.t {
        body
    } else {
        let same = store.same_leaf(seq, op.t);
        store.implies(same, body)
    })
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
    let len = length(store, seq)?;
    let chosen = if positive {
        Chosen::CountPos
    } else {
        Chosen::CountNeg
    };
    let w = store.witness(Sort::INT, app, chosen);
    let placed = within(store, w, len)?;
    let elem = at(store, seq, w)?;
    let holds = store.subst(spec.pred, spec.var, elem)?;
    if positive {
        let zero = store.int(0);
        let pos = store.below(zero, app)?;
        let found = store.and([placed, holds]);
        Ok(store.implies(pos, found))
    } else {
        let short = store.below(app, len)?;
        let fails = store.not(holds);
        let found = store.and([placed, fails]);
        Ok(store.implies(short, found))
    }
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
    let len = length(store, seq)?;
    let placed = within(store, place, len)?;
    let elem = at(store, seq, place)?;
    let holds = store.subst(spec.pred, spec.var, elem)?;
    if positive {
        let one = store.int(1);
        let prem = store.and([placed, holds]);
        let at_least_one = store.at_most(one, app)?;
        Ok(store.implies(prem, at_least_one))
    } else {
        let fails = store.not(holds);
        let prem = store.and([placed, fails]);
        let below_len = store.below(app, len)?;
        Ok(store.implies(prem, below_len))
    }
}

/// When `length(seq) = count`, `app` equals the sum of element indicators over `0..count`.
fn seq_count_unroll<K: Clone + Eq + Hash>(
    store: &mut Store<K>,
    app: TermId,
    seq: TermId,
    spec: SeqCount,
    count: usize,
) -> Result<TermId, Unanswered> {
    let len = length(store, seq)?;
    let k = store.int(i128::try_from(count).map_err(|_| Unknown::limit(Limit::Range))?);
    let has_len = store.same(len, k)?;
    let mut sum = Linear::constant(Rational::from(0));
    let mut parts = Vec::new();
    for idx in 0..count {
        let p = store.int(i128::try_from(idx).map_err(|_| Unknown::limit(Limit::Range))?);
        let elem = at(store, seq, p)?;
        let bit = count_indicator(store, spec, elem, &mut parts)?;
        sum = sum.plus(&store.linear(bit), Rational::from(1))?;
    }
    let total = store.num(sum);
    parts.push(store.same(app, total)?);
    let body = store.and(parts);
    Ok(store.implies(has_len, body))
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
        plus(self.store, self.place, by, sign)
    }

    /// That `x` is the element of `seq` at `at_place`.
    fn was(&mut self, seq: TermId, at_place: TermId) -> Result<TermId, Unanswered> {
        let there = at(self.store, seq, at_place)?;
        Ok(self.store.same(self.x, there)?)
    }

    /// What `x` is, of the operation `how`.
    fn of(&mut self, how: Moving) -> Result<TermId, Unanswered> {
        match how {
            Moving::Join => self.joined(),
            Moving::Take => self.was(self.args[0], self.place),
            Moving::Drop => self.dropped(),
            Moving::Replace => self.replaced(),
            Moving::Insert => self.inserted(),
            Moving::Singly(_) => self.alone(),
        }
    }

    /// The one element of the sequence there, taken alone.
    fn alone(&mut self) -> Result<TermId, Unanswered> {
        let of = self.args[0];
        let (sort, _) = self.store.element_sort(of).ok_or(Defect::UNREAD)?;
        let there = at(self.store, of, self.place)?;
        let one = self.store.listed(sort, &[there]);
        Ok(self.store.same(self.x, one)?)
    }

    fn joined(&mut self) -> Result<TermId, Unanswered> {
        let (a, b) = (self.args[0], self.args[1]);
        let la = length(self.store, a)?;
        let first = self.store.below(self.place, la)?;
        let kept = self.was(a, self.place)?;
        let back = self.moved(la, -1)?;
        let shifted = self.was(b, back)?;
        let store = &mut *self.store;
        let rest = store.not(first);
        let (one, other) = (store.implies(first, kept), store.implies(rest, shifted));
        Ok(store.and([one, other]))
    }

    fn dropped(&mut self) -> Result<TermId, Unanswered> {
        let (a, n) = (self.args[0], self.args[1]);
        let none = self.store.at_most(n, self.zero)?;
        let kept = self.was(a, self.place)?;
        let on = self.moved(n, 1)?;
        let shifted = self.was(a, on)?;
        let store = &mut *self.store;
        let some = store.not(none);
        let (one, other) = (store.implies(none, kept), store.implies(some, shifted));
        Ok(store.and([one, other]))
    }

    fn replaced(&mut self) -> Result<TermId, Unanswered> {
        let (a, i, v) = (self.args[0], self.args[1], self.args[2]);
        let is = self.store.same(self.place, i)?;
        let put = self.store.same(self.x, v)?;
        let elsewhere = self.store.not(is);
        let kept = self.was(a, self.place)?;
        let store = &mut *self.store;
        let (one, other) = (store.implies(is, put), store.implies(elsewhere, kept));
        Ok(store.and([one, other]))
    }

    fn inserted(&mut self) -> Result<TermId, Unanswered> {
        let (a, i, v) = (self.args[0], self.args[1], self.args[2]);
        let zero = self.zero;
        let la = length(self.store, a)?;
        let low = self.store.at_most(i, zero)?;
        let inside = {
            let (from, to) = (self.store.at_most(zero, i)?, self.store.at_most(i, la)?);
            self.store.and([from, to])
        };
        let high = self.store.at_most(la, i)?;
        let mut all = Vec::with_capacity(3);
        for (when, put_at) in [(low, zero), (inside, i), (high, la)] {
            let before = self.store.below(self.place, put_at)?;
            let kept = self.was(a, self.place)?;
            let is = self.store.same(self.place, put_at)?;
            let put = self.store.same(self.x, v)?;
            let after = self.store.below(put_at, self.place)?;
            let one = self.store.int(1);
            let back = self.moved(one, -1)?;
            let shifted = self.was(a, back)?;
            let store = &mut *self.store;
            let each = [
                store.implies(before, kept),
                store.implies(is, put),
                store.implies(after, shifted),
            ];
            let each = store.and(each);
            all.push(store.implies(when, each));
        }
        Ok(self.store.and(all))
    }
}

/// Each schema holds in every model of small values: for every value of
/// the terms it reads, some value of the witnesses it names makes it true.
#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::num::NonZeroU32;

    use fair_lang_base::Rational;

    use super::{
        Axiom, Contained, ContainedThrough, Factors, Holder, Indexed, OpSet, SeqMoved, Trimmed,
    };
    use crate::model::{Eval, Valuation};
    use crate::sets::{Every, SetsSame, Within};
    use crate::store::data::Data;
    use crate::store::head::{Combine, DecimalOp, Moving, SeqOp, SetOp, Symbol};
    use crate::store::node::Node;
    use crate::store::node::Unfolds;
    use crate::store::sort::SortForm;
    use crate::store::sort::held::{AnySort, FinSort, Sort};
    use crate::store::sort::{BoolS, FnSym, Sorted, TermId};
    use crate::store::term::{SetImage, Store};
    use crate::store::value::{Opaque, Value};

    type S = Store<u8>;

    fn int(n: i128) -> Value {
        Value::int(n)
    }

    /// The values a term `t` of the sort takes here.
    fn values(store: &S, sort: Sort, t: TermId) -> Vec<Value> {
        // The first two values of a sort.
        let two =
            |sort: Sort| -> Vec<Value> { values(store, sort, t).into_iter().take(2).collect() };
        match sort.0 {
            SortForm::Bool => vec![Value::Bool(false), Value::Bool(true)],
            SortForm::Num(_) | SortForm::Time => (-1..=2).map(int).collect(),
            SortForm::Fin(fin) => (0..fin.size.get()).map(Value::Fin).collect(),
            SortForm::Any(_) => (0..2)
                .map(|c| Value::opaque(Opaque::of(Some(c), t)))
                .collect(),
            SortForm::Char => vec![Value::Char('a'), Value::Char('b')],
            SortForm::Set(set) => {
                let of = two(store.member_of(set));
                let pick = |mask: usize| {
                    of.iter()
                        .enumerate()
                        .filter(move |(i, _)| mask >> i & 1 == 1)
                };
                (0..4)
                    .map(|mask| Value::Set(pick(mask).map(|v| v.1.clone()).collect()))
                    .collect()
            }
            SortForm::Seq(seq) => {
                let of = two(store.element_of(seq));
                let mut out = vec![Value::Seq(Vec::new())];
                out.extend(of.iter().map(|x| Value::Seq(vec![x.clone()])));
                for x in &of {
                    out.extend(of.iter().map(|y| Value::Seq(vec![x.clone(), y.clone()])));
                }
                out
            }
            SortForm::Map(map) => {
                let (key, held) = store.entries_of(map);
                let (keys, vals) = (two(key), two(held));
                let mut out = vec![BTreeMap::new()];
                for key in keys {
                    let grown = out.iter().flat_map(|m| {
                        let mut each = vec![m.clone()];
                        for v in &vals {
                            let mut with = m.clone();
                            with.insert(key.clone(), v.clone());
                            each.push(with);
                        }
                        each
                    });
                    out = grown.collect();
                }
                out.into_iter().map(Value::Map).collect()
            }
        }
    }

    /// The terms under `root` a model gives values of their own, the
    /// witnesses apart: variables, and applications read from a table. A
    /// value made of fields, and what is read of it, is a witness too: the
    /// value a sort with no end of values has with those fields.
    fn holders(store: &S, root: TermId) -> (Vec<TermId>, Vec<TermId>) {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![root]);
        while let Some(t) = todo.pop() {
            if seen.insert(t) {
                todo.extend(S::parts(&store.get(t).node));
            }
        }
        let made = |t: &TermId| {
            let app = store.app(*t);
            app.is_some_and(|app| matches!(app.head(), Symbol::Make(_)))
        };
        let (mut witnesses, mut others) = (Vec::new(), Vec::new());
        for t in seen {
            let entry = store.get(t);
            if !entry.node.free_choice()
                || !entry.free.is_empty()
                || store.app(t).is_some_and(
                    |a| matches!(a.head(), Symbol::Fn(f) if store.seq_count_of(f).is_some()),
                )
            {
                continue;
            }
            let witness = match entry.node.as_own() {
                Some(own) => own.is_witness(),
                None => made(&t) || store.app(t).is_some_and(|a| a.args().iter().any(made)),
            };
            if witness {
                witnesses.push(t);
            } else {
                others.push(t);
            }
        }
        (witnesses, others)
    }

    /// Every choice of one value of each term's sort.
    fn choices(store: &S, terms: &[TermId]) -> Vec<Vec<(TermId, Value)>> {
        let mut out = vec![Vec::new()];
        for &t in terms {
            let each = values(store, store.sort(t), t);
            out = (out.into_iter())
                .flat_map(|chosen| {
                    each.iter().map(move |v| {
                        let mut more = chosen.clone();
                        more.push((t, v.clone()));
                        more
                    })
                })
                .collect();
        }
        out
    }

    /// Whether the fact's term holds in the model the values give, or no
    /// model gives them.
    fn holds_in(store: &S, t: TermId, chosen: &[(TermId, Value)]) -> Option<bool> {
        let atom = |one: &&(TermId, Value)| store.get(one.0).node.valued_as_variable();
        let (atoms, applied): (Vec<_>, Vec<_>) = chosen.iter().partition(atom);
        let atoms: Vec<_> = atoms.into_iter().cloned().collect();
        let applied: Vec<_> = applied.into_iter().cloned().collect();
        let model = Valuation::given(store, &atoms, &applied)?;
        Some(Eval::new(store, &model).of::<BoolS>(t) == Ok(true))
    }

    /// That the fact `build` names holds in every model of small values.
    fn valid(build: impl FnOnce(&mut S) -> Axiom) {
        let mut store = S::new();
        let fact = build(&mut store);
        let shown = format!("{fact:?}");
        let t = fact.term(&mut store).unwrap();
        let (witnesses, mut others) = holders(&store, t);
        others.sort_unstable();
        let picks = choices(&store, &witnesses);
        for chosen in choices(&store, &others) {
            let each: Vec<Option<bool>> = (picks.iter())
                .map(|pick| {
                    let mut all = chosen.clone();
                    all.extend(pick.iter().cloned());
                    all.sort_by_key(|one| one.0);
                    holds_in(&store, t, &all)
                })
                .collect();
            let some = each.contains(&Some(true));
            let none_given = each.iter().all(Option::is_none);
            assert!(some || none_given, "{shown} fails at {chosen:?}");
        }
    }

    fn ints(store: &mut S) -> [TermId; 3] {
        [0, 1, 2].map(|k| store.var(Sort::INT, k))
    }

    fn int_seqs(store: &mut S) -> (Sort, [TermId; 3]) {
        let sort = store.seq_sort(Sort::INT).sort();
        (sort, [10, 11, 12].map(|k| store.var(sort, k)))
    }

    fn int_sets(store: &mut S) -> [TermId; 2] {
        let sort = store.set_sort(Sort::INT).sort();
        [20, 21].map(|k| store.var(sort, k))
    }

    /// `every x ∈ set · body(x)`.
    fn every(store: &mut S, set: TermId, body: impl FnOnce(&mut S, TermId) -> TermId) -> TermId {
        let x = store.open(Sort::INT);
        let holds = body(store, x);
        store.close();
        store.every(set, x, holds)
    }

    #[test]
    fn equality_and_arithmetic() {
        valid(|store| {
            let [x, y, _] = ints(store);
            Axiom::Tie(x, y)
        });
        valid(|store| {
            let sort = FinSort::new(1, NonZeroU32::new(3).unwrap());
            Axiom::Domain {
                t: store.var(Sort::from(sort), 0),
                sort,
            }
        });
        valid(|store| {
            let [x, ..] = ints(store);
            Axiom::Branch { sum: x, floor: 0 }
        });
        valid(|store| {
            let [x, y, _] = ints(store);
            let product = store.product(x, y).unwrap().id;
            let Node::Product(made) = &store.get(product).node else {
                unreachable!()
            };
            let factors = made.factors();
            Axiom::ProductAt(Factors {
                product,
                of: factors,
                at: Rational::from(2),
            })
        });
        valid(|store| Axiom::Either(store.var(Sort::BOOL, 0)));
    }

    #[test]
    fn an_instance_is_the_body_at_the_values() {
        let mut store = S::new();
        let [_, y, _] = ints(&mut store);
        let family = store.family();
        let f = store.function_at(family, &[Sort::INT], Sort::INT);
        let v = store.open(Sort::INT);
        let at = store.apply(f, &[v]).unwrap();
        let body = store.at_most(v, at).unwrap();
        store.close();
        let law = store.forall(
            Box::new([]),
            Box::new([v]),
            body,
            Box::new([]),
            Unfolds::Every,
        );
        let Node::Forall(stated) = store.get(law).node.clone() else {
            unreachable!()
        };
        let holds = store.instance(&stated, &[y], &[]).unwrap();
        let fact = Axiom::Instance { law, holds };
        let t = fact.term(&mut store).unwrap();
        let rows: Vec<TermId> = (-1..=2)
            .map(|k| {
                let row = store.int(k);
                store.apply(f, &[row]).unwrap()
            })
            .collect();
        for chosen in choices(&store, &[y]) {
            for applied in choices(&store, &rows) {
                let Some(model) = Valuation::given(&store, &chosen, &applied) else {
                    continue;
                };
                let mut eval = Eval::new(&store, &model);
                let everywhere = (-1..=2).all(|k| eval.holds_at(v, int(k), body) == Ok(true));
                assert!(!everywhere || eval.of::<BoolS>(t) == Ok(true));
            }
        }
    }

    #[test]
    fn sizes_of_sets_and_images() {
        valid(|store| {
            let [set, than] = int_sets(store);
            Axiom::Larger { set, than }
        });
        valid(|store| {
            let [image, from] = int_sets(store);
            let one = store.int(1);
            let back = every(store, image, |store, value| {
                let var = store.open(Sort::INT);
                let next = super::plus(store, var, one, 1).unwrap();
                let same = store.same(next, value).unwrap();
                let not = store.not(same);
                store.close();
                let never = store.every(from, var, not);
                store.not(never)
            });
            Axiom::Image(SetImage {
                image,
                back,
                from,
                takes: None,
            })
        });
    }

    #[test]
    fn sets() {
        valid(|store| Axiom::SizeFloor(int_sets(store)[0]));
        valid(|store| {
            let pair = Sort::from(FinSort::new(1, NonZeroU32::new(2).unwrap()));
            let sort = store.set_sort(pair).sort();
            Axiom::SizeCeiling(store.var(sort, 0))
        });
        valid(|store| {
            let [a, b] = int_sets(store);
            let leaf = every(store, a, |store, x| store.in_set(x, b));
            Axiom::Within(Within {
                leaf,
                inner: a,
                outer: b,
            })
        });
        valid(|store| {
            let ([a, _], [y, ..]) = (int_sets(store), ints(store));
            let zero = store.int(0);
            let every = every(store, a, |store, x| store.at_most(zero, x).unwrap());
            Axiom::EveryAt {
                every: stated_every(store, every),
                member: y,
            }
        });
        valid(|store| {
            let [a, _] = int_sets(store);
            let zero = store.int(0);
            let every = every(store, a, |store, x| store.at_most(zero, x).unwrap());
            Axiom::EveryWitness(stated_every(store, every))
        });
        valid(|store| {
            let [a, b] = int_sets(store);
            let leaf = store.same_leaf(a, b);
            let Node::Same(same) = &store.get(leaf).node else {
                unreachable!()
            };
            let sets = same.sides();
            Axiom::SetsTold(SetsSame {
                leaf,
                sets,
                of: Sort::INT,
            })
        });
        valid(|store| {
            let ([a, _], [x, y, _]) = (int_sets(store), ints(store));
            Axiom::CountBelow {
                set: a,
                members: vec![x, y],
            }
        });
        valid(|store| Axiom::Nth {
            set: int_sets(store)[0],
            n: 2,
        });
        for how in [Combine::Union, Combine::Inter, Combine::Without] {
            valid(|store| {
                let ([a, b], [x, ..]) = (int_sets(store), ints(store));
                let set = store.set_op(SetOp::Combined(how), &[a, b]);
                Axiom::OpMember {
                    member: x,
                    set: made_set(store, set),
                }
            });
        }
        valid(|store| {
            let [x, y, z] = ints(store);
            let sort = store.set_sort(Sort::INT);
            let set = store.set_op(SetOp::listed(sort), &[y, z]);
            Axiom::OpMember {
                member: x,
                set: made_set(store, set),
            }
        });
        valid(|store| {
            let [x, y, z] = ints(store);
            let sort = store.set_sort(Sort::INT);
            let set = store.set_op(SetOp::range(sort), &[y, z]);
            Axiom::OpMember {
                member: x,
                set: made_set(store, set),
            }
        });
    }

    /// The `every` the term `t` states.
    fn stated_every(store: &S, t: TermId) -> Every {
        let Node::Every(every) = &store.get(t).node else {
            unreachable!()
        };
        Every {
            leaf: t,
            set: every.set(),
            var: every.var(),
            body: every.body(),
        }
    }

    /// The set the operation of the term `set` makes.
    fn made_set(store: &S, set: TermId) -> OpSet {
        let app = store.app(set).unwrap();
        let Symbol::Set(op) = app.head() else {
            unreachable!()
        };
        OpSet {
            set,
            op,
            args: app.args().into(),
        }
    }

    /// The sequence the operation of the term `t` makes of another's
    /// elements.
    fn moved(store: &S, t: TermId) -> SeqMoved {
        let (op, args) = store.seq_app(t).unwrap();
        SeqMoved {
            t,
            how: op.moving().unwrap(),
            args: args.into(),
        }
    }

    /// An opaque sort of values that are none or one int: a tag, and the
    /// int where it is one.
    fn optional(store: &mut S) -> (AnySort, [TermId; 2]) {
        let sort = AnySort::new(store.fresh_sort());
        let (tags, reads) = (store.family(), store.family());
        let tag = store.function_at(tags, &[Sort::from(sort)], Sort::BOOL);
        let value = store.function_at(reads, &[Sort::from(sort)], Sort::INT);
        let data = Data::Either {
            tag: FnSym::new(tag.at, BoolS),
            variants: [Vec::new(), vec![value]],
        };
        store.declare(sort, data).unwrap();
        (sort, [30, 31].map(|k| store.var(Sort::from(sort), k)))
    }

    #[test]
    fn data() {
        valid(|store| {
            let ((sort, _), [x, ..]) = (optional(store), ints(store));
            let made = store.make(sort, 1, &[x]).unwrap();
            let app = store.app(made).unwrap();
            let Symbol::Make(head) = app.head() else {
                unreachable!()
            };
            Axiom::Made {
                made,
                head,
                fields: app.args().into(),
            }
        });
        valid(|store| {
            let ((sort, _), [x, ..]) = (optional(store), ints(store));
            let made = store.make(sort, 1, &[x]).unwrap();
            let getter = store.data(Sort::from(sort)).unwrap().variants()[1][0];
            Axiom::MadeField {
                made,
                getter,
                field: x,
            }
        });
        valid(|store| {
            let (_, [a, b]) = optional(store);
            Axiom::Extensional(a, b)
        });
    }

    /// The operations that make a sequence of others' elements, of
    /// sequences `[a, b, _]` and ints `[n, x, _]`.
    type Made = fn(&mut S, [TermId; 3], [TermId; 3]) -> TermId;

    const MADE: [Made; 6] = [
        |store, [a, ..], _| {
            let outer = store.seq_sort(store.sort(a));
            store
                .seq_op(SeqOp::Moves(Moving::Singly(outer)), &[a])
                .unwrap()
        },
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

    /// The text of the first int, below 0 or not, and the second as a place.
    #[test]
    fn decimal_texts() {
        let text = |store: &mut S| {
            let sort = store.seq_sort(crate::Sort(SortForm::Char));
            let [n, place, _] = ints(store);
            (store.decimal_built(sort, DecimalOp::Text, n), place)
        };
        valid(|store| Axiom::DecimalRead(text(store).0));
        valid(|store| Axiom::DecimalLength(text(store).0));
        valid(|store| {
            let (text, place) = text(store);
            Axiom::DecimalFigure { text, place }
        });
    }

    #[test]
    fn sequences() {
        for made in MADE {
            valid(|store| {
                let ((_, seqs), ints) = (int_seqs(store), ints(store));
                Axiom::SeqLength(made(store, seqs, ints))
            });
            valid(|store| {
                let ((_, seqs), ints) = (int_seqs(store), ints(store));
                let op = made(store, seqs, ints);
                Axiom::SeqElement {
                    op: moved(store, op),
                    place: ints[2],
                }
            });
        }
        valid(|store| {
            let ((_, [a, b, _]), [p, ..]) = (int_seqs(store), ints(store));
            Axiom::SeqAgree {
                a,
                b,
                place: Some(p),
            }
        });
        valid(|store| {
            let (_, [a, b, _]) = int_seqs(store);
            Axiom::SeqAgree { a, b, place: None }
        });
        valid(|store| {
            let ((_, [l, ..]), [x, ..]) = (int_seqs(store), ints(store));
            let set = store.set_sort(Sort::INT);
            let all = store.seq_op(SeqOp::Members(set), &[l]).unwrap();
            Axiom::SeqMember {
                member: store.in_set(x, all),
                x,
                seq: l,
            }
        });
        valid(|store| {
            let ((_, [l, ..]), [p, ..]) = (int_seqs(store), ints(store));
            Axiom::SeqPlaced { seq: l, place: p }
        });
        valid(|store| {
            let ((_, [l, ..]), [x, ..]) = (int_seqs(store), ints(store));
            let index = store.seq_op(SeqOp::Index, &[l, x]).unwrap();
            Axiom::SeqIndex(Indexed { index, seq: l, x })
        });
        valid(|store| {
            let ((_, [l, ..]), [x, p, _]) = (int_seqs(store), ints(store));
            let index = store.seq_op(SeqOp::Index, &[l, x]).unwrap();
            let index = Indexed { index, seq: l, x };
            Axiom::SeqIndexFirst {
                index,
                place: Holder::Term(p).term(store).unwrap(),
            }
        });
        valid(|store| {
            let (_, [a, b, _]) = int_seqs(store);
            let contains = store.seq_op(SeqOp::Contains, &[a, b]).unwrap();
            Axiom::SeqContains(Contained {
                contains,
                whole: a,
                part: b,
            })
        });
        valid(|store| {
            let ((_, [a, b, _]), [p, ..]) = (int_seqs(store), ints(store));
            let contains = store.seq_op(SeqOp::Contains, &[a, b]).unwrap();
            let contains = Contained {
                contains,
                whole: a,
                part: b,
            };
            Axiom::SeqContainsAt { contains, place: p }
        });
        valid(|store| {
            let (_, [whole, a, b]) = int_seqs(store);
            let join = (store.seq_op(SeqOp::Moves(Moving::Join), &[a, b])).unwrap();
            let contains = store.seq_op(SeqOp::Contains, &[whole, b]).unwrap();
            let contains = Contained {
                contains,
                whole,
                part: b,
            };
            Axiom::SeqContainsJoined { contains, join }
        });
        valid(|store| {
            let (_, [a, b, _]) = int_seqs(store);
            Axiom::SeqExtensional(a, b)
        });
    }

    #[test]
    fn a_sequence_contains_what_one_it_contains_does() {
        valid(|store| {
            let (_, [a, b, c]) = int_seqs(store);
            let mut contained = |whole, part| Contained {
                contains: store.seq_op(SeqOp::Contains, &[whole, part]).unwrap(),
                whole,
                part,
            };
            Axiom::SeqContainsThrough(ContainedThrough {
                contains: contained(a, c),
                outer: contained(a, b),
                inner: contained(b, c),
            })
        });
    }

    #[test]
    fn parts_of_a_joined_sequence() {
        for how in [Moving::Take, Moving::Drop] {
            valid(|store| {
                let ((_, [a, b, _]), [n, ..]) = (int_seqs(store), ints(store));
                let join = (store.seq_op(SeqOp::Moves(Moving::Join), &[a, b])).unwrap();
                let cut = store.seq_op(SeqOp::Moves(how), &[join, n]).unwrap();
                Axiom::SeqCutJoined { cut, join }
            });
            valid(|store| {
                let ((_, [a, b, seq]), [n, ..]) = (int_seqs(store), ints(store));
                let join = (store.seq_op(SeqOp::Moves(Moving::Join), &[a, b])).unwrap();
                let cut = store.seq_op(SeqOp::Moves(how), &[seq, n]).unwrap();
                Axiom::SeqCutJoined { cut, join }
            });
            valid(|store| {
                let ((_, [_, _, seq]), [x, y, _]) = (int_seqs(store), ints(store));
                let sort = store.seq_sort(Sort::INT);
                let (join, one) = (store.listed(sort, &[x, y]), store.int(1));
                let cut = store.seq_op(SeqOp::Moves(how), &[seq, one]).unwrap();
                Axiom::SeqCutJoined { cut, join }
            });
        }
    }

    #[test]
    fn a_joined_sequence_as_its_parts_are_known() {
        valid(|store| {
            let ((_, [first, second, last]), [x, y, _]) = (int_seqs(store), ints(store));
            let sort = store.seq_sort(Sort::INT);
            let written = store.listed(sort, &[x, y]);
            let known = [(second, store.join(sort, written, last)), (first, written)].into();
            let inner = store.join(sort, first, second);
            let seq = store.join(sort, inner, last);
            Axiom::SeqJoinedAs { seq, known }
        });
        valid(|store| {
            let ((_, [first, second, last]), sort) = (int_seqs(store), store.seq_sort(Sort::INT));
            let inner = store.join(sort, second, last);
            let seq = store.join(sort, first, inner);
            let known = [].into();
            Axiom::SeqJoinedAs { seq, known }
        });
    }

    #[test]
    fn sequence_tail_ops() {
        valid(|store| {
            let ((_, [l, ..]), [x, ..]) = (int_seqs(store), ints(store));
            let index = store.seq_op(SeqOp::LastIndex, &[l, x]).unwrap();
            Axiom::SeqLastIndex(Indexed { index, seq: l, x })
        });
        valid(|store| {
            let ((_, [l, ..]), [x, p, _]) = (int_seqs(store), ints(store));
            let index = store.seq_op(SeqOp::LastIndex, &[l, x]).unwrap();
            let index = Indexed { index, seq: l, x };
            Axiom::SeqLastIndexLast {
                index,
                place: Holder::Term(p).term(store).unwrap(),
            }
        });
        valid(|store| {
            let ((_, [l, ..]), [x, ..]) = (int_seqs(store), ints(store));
            let out = store.seq_op(SeqOp::TrimEnd, &[l, x]).unwrap();
            Axiom::SeqTrimEnd(Trimmed { out, seq: l, x })
        });
        valid(|store| {
            let ((_, [l, ..]), [x, p, _]) = (int_seqs(store), ints(store));
            let out = store.seq_op(SeqOp::TrimEnd, &[l, x]).unwrap();
            let trimmed = Trimmed { out, seq: l, x };
            Axiom::SeqTrimEndAt {
                trimmed,
                place: Holder::Term(p).term(store).unwrap(),
            }
        });
    }

    fn positive_seq_count_spec(store: &mut S) -> crate::store::term::SeqCount {
        let seq_sort = store.seq_sort(Sort::INT);
        let var = store.open(Sort::INT);
        let zero = store.int(0);
        let pred = store.below(zero, var).unwrap();
        store.close();
        let func = store.seq_count_fn(seq_sort, var, pred);
        store.seq_count_of(func).unwrap()
    }

    #[test]
    fn sequence_count_algebraic() {
        valid(|store| {
            let spec = positive_seq_count_spec(store);
            let (_, [l, ..]) = int_seqs(store);
            let app = store.seq_count_apply(spec.func, l);
            Axiom::SeqCountBounds { app, seq: l }
        });
        valid(|store| {
            let spec = positive_seq_count_spec(store);
            let [x, y, _] = ints(store);
            let seq_sort = store.seq_sort(Sort::INT);
            let listed = store.listed(seq_sort, &[x, y]);
            Axiom::SeqCountListed {
                spec,
                seq: listed,
                listed,
            }
        });
        valid(|store| {
            let spec = positive_seq_count_spec(store);
            let ((_, [l, ..]), [x, y, _]) = (int_seqs(store), ints(store));
            let seq_sort = store.seq_sort(Sort::INT);
            let listed = store.listed(seq_sort, &[x, y]);
            Axiom::SeqCountListed {
                spec,
                seq: l,
                listed,
            }
        });
        for made in MADE {
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let ((_, seqs), ints) = (int_seqs(store), ints(store));
                let op = made(store, seqs, ints);
                Axiom::SeqCountMoved {
                    spec,
                    seq: op,
                    op: moved(store, op),
                }
            });
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let ((_, seqs), ints) = (int_seqs(store), ints(store));
                let op = made(store, seqs, ints);
                Axiom::SeqCountMoved {
                    spec,
                    seq: seqs[2],
                    op: moved(store, op),
                }
            });
        }
        // `drop(a, 1)` / `take(a, 1)` head-indicator special case.
        for how in [Moving::Take, Moving::Drop] {
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let (_, [a, ..]) = int_seqs(store);
                let one = store.int(1);
                let op = store.seq_op(SeqOp::Moves(how), &[a, one]).unwrap();
                Axiom::SeqCountMoved {
                    spec,
                    seq: op,
                    op: moved(store, op),
                }
            });
        }
    }

    #[test]
    fn sequence_count_witness_and_unroll() {
        for positive in [true, false] {
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let (_, [l, ..]) = int_seqs(store);
                let app = store.seq_count_apply(spec.func, l);
                Axiom::SeqCountWitness {
                    app,
                    seq: l,
                    spec,
                    positive,
                }
            });
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let ((_, [l, ..]), [p, ..]) = (int_seqs(store), ints(store));
                let app = store.seq_count_apply(spec.func, l);
                Axiom::SeqCountAt {
                    app,
                    seq: l,
                    place: p,
                    spec,
                    positive,
                }
            });
        }
        for count in 0..=2 {
            valid(|store| {
                let spec = positive_seq_count_spec(store);
                let (_, [l, ..]) = int_seqs(store);
                let app = store.seq_count_apply(spec.func, l);
                Axiom::SeqCountUnroll {
                    app,
                    seq: l,
                    spec,
                    count,
                }
            });
        }
    }

    #[test]
    fn maps() {
        valid(|store| {
            let sort = store.map_sort(Sort::INT, Sort::INT).sort();
            let [m, n] = [40, 41].map(|k| store.var(sort, k));
            Axiom::MapExtensional(m, n)
        });
        valid(|store| {
            let sort = store.map_sort(Sort::INT, Sort::INT);
            let (map, empty) = (store.var(sort.sort(), 40), store.empty_map(sort));
            Axiom::MapEmpty { map, empty }
        });
    }
}
