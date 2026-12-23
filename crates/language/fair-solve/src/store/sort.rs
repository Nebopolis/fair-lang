//! Sorts and the handles a caller holds: the tags that make an ill-sorted
//! term a compile error, the lifetime that makes a handle of one engine a
//! compile error in another, and the sorts told apart only when a term is
//! built.
//!
//! Every handle carries one lifetime, the scope it is of. An engine is
//! entered through a closure that is generic in that lifetime, so no two
//! engines share one, and an engine takes handles of its own scope alone.
//! A handle stands in a scope within its own, which is how a term of an
//! engine stands in the body of an `every`. Nothing outside this crate
//! makes a handle of the scope `'static`, which would stand anywhere.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::num::NonZeroU32;

use fair_base::Is;
use fair_lang_base::{Id, Rational};

use crate::answer::WrongSort;

use super::handle::{Term, Typed};
use super::num::NumSort;
use super::term::Entry;
use super::value::{Opaque, Value};

#[expect(unnameable_types, reason = "the seal of the sorts and their handles")]
pub(crate) mod sealed {
    use std::fmt::Debug;
    use std::hash::Hash;

    use crate::answer::WrongSort;

    use super::super::handle::Term;
    use super::super::num::NumSort;
    use super::{TermId, held};

    /// Seals the crate's traits: no type outside the crate implements them.
    pub trait Sealed {}

    /// A term the engine built, with its sort, as a handle is made of it.
    #[derive(Clone, Copy, Debug)]
    pub struct Made {
        pub(crate) id: TermId,
        pub(crate) sort: held::Sort,
    }

    /// A number term the store built, with the sort of numbers it is of.
    #[derive(Clone, Copy, Debug)]
    pub struct Numbered {
        pub(crate) id: TermId,
        pub(crate) sort: NumSort,
    }

    /// Where a handle's term is in the store that built it.
    #[derive(Clone, Copy, Debug)]
    pub struct At(pub(crate) TermId);

    /// What a handle of a sort tag holds besides its term: the sort, where
    /// the tag is of a kind of sorts, plus its internal conversions.
    pub trait SortKind: Sized {
        type Of: Copy + Eq + Hash + Debug;
        type TagValue;
        type TagSorted<'s>;

        fn term(t: super::Sx<'_, Self>) -> Term<'_>
        where
            Self: super::SortTag;

        fn value(value: super::Value) -> Option<Self::TagValue>;

        fn sorted<'s>(of: Self::Of) -> Self::TagSorted<'s>;
    }

    /// Internal handle construction for [`Sorted`](super::Sorted).
    pub trait SortHandle<'s>: Copy + Sealed {
        type Made;

        fn handle(self, at: At) -> Self::Made;
    }

    /// A handle made of a term, refused where the term is of another sort.
    pub trait FromTerm<'s>: Sized {
        /// # Errors
        /// `WrongSort` where the term is not of the sort `Self` is.
        fn from_term(term: Term<'s>) -> Result<Self, WrongSort>;
    }

    /// Where a handle's term is.
    pub trait Handle: Copy {
        fn at(self) -> At;
    }

    /// The handle like it of a term the engine built of handles of its
    /// form, at the sort the store gives the term.
    pub trait Like: Handle {
        fn like(self, made: Made) -> Self;
    }

    /// The handle like it of a number term the store built of handles of
    /// its form.
    pub trait Numeric: Handle {
        fn numbered(self, made: Numbered) -> Self;
    }
}

use sealed::{At, Handle, Like, Made, Numbered, Numeric, Sealed, SortHandle, SortKind};

/// The static sort of a term. The nine tags are the only ones.
pub trait SortTag: Copy + 'static + Sealed + SortKind<TagValue = <Self as SortTag>::Value> {
    /// What a term of the sort is in a model.
    type Value;

    /// The sort a term of the tag is of, as a handle a term is built at.
    type Sorted<'s>: Sorted<'s, Term = Sx<'s, Self>>;
}

/// A term handle that [`Engine::ite`](crate::Engine::ite) can choose between.
pub trait Choice<'s>: Like + Into<Term<'s>> + Sealed {}

macro_rules! tags {
    ($($(#[$doc:meta])* $vis:vis $name:ident: $wrap:expr, ($of:ty) as $sorted:ty = |$o:pat_param| $make:expr,
        $value:ident($ty:ty)),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        $vis struct $name;
        impl Sealed for $name {}
        impl SortKind for $name {
            type Of = $of;
            type TagValue = $ty;
            type TagSorted<'s> = $sorted;

            fn term(t: Sx<'_, Self>) -> Term<'_> {
                Term(($wrap)(t))
            }

            fn value(value: Value) -> Option<$ty> {
                if let Value::$value(one) = value { Some(one) } else { None }
            }

            fn sorted<'s>($o: $of) -> Self::TagSorted<'s> {
                $make
            }
        }
        impl SortTag for $name {
            type Value = $ty;
            type Sorted<'s> = $sorted;
        }
    )*};
}

tags! {
    /// True or false.
    pub BoolS: Typed::Bool, (()) as BoolS = |()| BoolS, Bool(bool),
    /// An int. Its value is an int.
    pub IntS: Typed::Int, (()) as IntS = |()| IntS, Num(Rational),
    /// A rational. An int term reads as one.
    pub RatS: Typed::Rat, (()) as RatS = |()| RatS, Num(Rational),
    /// One value of a finite sort, by its place among the sort's values.
    pub FinS: Typed::Fin, (held::FinSort) as FinSort<'s> = |of| FinSort::new(of.id, of.size), Fin(u32),
    /// A value of an opaque sort, of which only equality is known.
    pub AnyS: Typed::Any, (held::AnySort) as AnySort<'s> = |of| AnySort::new(of.0), Any(Opaque),
    /// A finite set, by its members.
    pub SetS: |t| Typed::Collection(Collection::Set(t)), (held::SetSort) as SetSort<'s> = |of| SetSort::new(of.0), Set(BTreeSet<Value>),
    /// One char of a text.
    pub(crate) CharS: Typed::Char, (()) as CharS = |()| CharS, Char(char),
    /// A sequence: a list, or a text as a sequence of chars.
    pub SeqS: |t| Typed::Collection(Collection::Seq(t)), (held::SeqSort) as SeqSort<'s> = |of| SeqSort::new(of.0), Seq(Vec<Value>),
    /// A finite map, by the value it holds under each key.
    pub MapS: Typed::Map, (held::MapSort) as MapSort<'s> = |of| MapSort::new(of.0), Map(BTreeMap<Value, Value>),
    /// A time point. Its value is a whole count of the caller's unit of
    /// time, and only the gaps between two points are known.
    pub TimeS: Typed::Time, (()) as TimeS = |()| TimeS, Num(Rational),
}

/// The place of a term in the store that built it.
pub(crate) type TermId = Id<Entry>;

/// The scope a handle is of. A handle stands in any scope within it.
type Of<'s> = PhantomData<&'s ()>;

/// A sorted term. Terms are shared by structure, so two that are built alike
/// are equal. A term of a set, a sequence, a map, a finite or an opaque
/// sort holds its sort.
///
/// `'s` is the scope the term is of: an engine, or the body of an `every`
/// of that engine. A term of an engine stands in each body, and a term that
/// reads the member an `every` binds is of that body's scope and cannot
/// leave it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sx<'s, S: SortTag> {
    id: TermId,
    of: <S as SortKind>::Of,
    tag: PhantomData<(S, &'s ())>,
}

impl<S: SortTag> Sx<'_, S> {
    pub(crate) fn of(id: TermId, of: <S as SortKind>::Of) -> Self {
        Sx {
            id,
            of,
            tag: PhantomData,
        }
    }

    pub(crate) fn id(self) -> TermId {
        self.id
    }

    /// The sort the term is of.
    pub(crate) fn sort(self) -> <S as SortKind>::Of {
        self.of
    }
}

impl<'s, S: SortTag> Sx<'s, S>
where
    S: SortKind<TagSorted<'s> = <S as SortTag>::Sorted<'s>>,
{
    /// The sort the term is of, as a handle a term is built at.
    #[must_use]
    pub fn sorted(self) -> S::Sorted<'s> {
        <S as SortKind>::sorted(self.of)
    }
}

impl<S: SortTag + SortKind<Of = ()>> Sx<'_, S> {
    pub(crate) fn new(id: TermId) -> Self {
        Sx::of(id, ())
    }
}

impl<S: SortTag> Handle for Sx<'_, S> {
    fn at(self) -> At {
        At(self.id)
    }
}

impl<S: SortTag> Like for Sx<'_, S> {
    fn like(self, made: Made) -> Self {
        Sx::of(made.id, self.of)
    }
}

impl<'s, S: SortTag> Choice<'s> for Sx<'s, S> {}

impl Numeric for Sx<'_, IntS> {
    fn numbered(self, made: Numbered) -> Self {
        Sx::new(made.id)
    }
}

/// A number term: an int, or a rational. Its case is the sort the engine
/// built its term at, as the case of every handle is, since only the
/// engine makes a handle: arithmetic on two numbers gives an int where
/// both terms are ints, else a rational. An int stands where a rational
/// is asked ([`Engine::fit`](crate::Engine::fit)) and stays an int.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Number<'s> {
    /// An int.
    Int(Sx<'s, IntS>),
    /// A rational.
    Rat(Sx<'s, RatS>),
}

/// The sorts a collection term has: a seq, which is a list or a text, or
/// a set.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Collection<'s> {
    /// A list or a text.
    Seq(Sx<'s, SeqS>),
    /// A set.
    Set(Sx<'s, SetS>),
}

impl Numeric for Number<'_> {
    fn numbered(self, made: Numbered) -> Self {
        made.sort.number(made.id)
    }
}

impl Handle for Number<'_> {
    fn at(self) -> At {
        At(match self {
            Number::Int(int) => int.id,
            Number::Rat(rat) => rat.id,
        })
    }
}

/// What arithmetic takes and gives: an int, or a [`Number`] of either
/// sort. Two of one kind meet at one sort, and what is built of them is
/// of the sort the engine builds it at, which a sum of rationals that
/// cancel makes an int.
pub trait Operand<'s>: Numeric + Sealed {}

impl<S: SortTag> Sealed for Sx<'_, S> {}
impl Sealed for Collection<'_> {}
impl Sealed for Number<'_> {}
impl<'s> Operand<'s> for Sx<'s, IntS> {}
impl<'s> Operand<'s> for Number<'s> {}

/// A sort a term is built at, with the handle its terms come as: a typed
/// sort gives a typed term, and a [`Sort`] a [`Term`].
pub trait Sorted<'s>: Copy + Sealed + SortHandle<'s, Made = <Self as Sorted<'s>>::Term> {
    /// The handle a term of the sort is.
    type Term: Choice<'s>;

    /// The sort, of whatever form.
    fn sort(self) -> Sort<'s>;
}

macro_rules! sorted_tags {
    ($($tag:ident: $sort:expr),* $(,)?) => {$(
        impl<'s> SortHandle<'s> for $tag {
            type Made = Sx<'s, $tag>;

            fn handle(self, at: At) -> Sx<'s, $tag> {
                Sx::new(at.0)
            }
        }
        impl<'s> Sorted<'s> for $tag {
            type Term = Sx<'s, $tag>;

            fn sort(self) -> Sort<'s> {
                $sort
            }
        }
    )*};
}

sorted_tags! {
    BoolS: Sort::BOOL,
    IntS: Sort::INT,
    RatS: Sort::RAT,
    CharS: Sort::CHAR,
    TimeS: Sort::TIME,
}

macro_rules! sorted_handles {
    ($($handle:ident: $tag:ident, $arm:ident),* $(,)?) => {$(
        impl Sealed for $handle<'_> {}
        impl<'s> SortHandle<'s> for $handle<'s> {
            type Made = Sx<'s, $tag>;

            fn handle(self, at: At) -> Sx<'s, $tag> {
                Sx::of(at.0, self.held())
            }
        }
        impl<'s> Sorted<'s> for $handle<'s> {
            type Term = Sx<'s, $tag>;

            fn sort(self) -> Sort<'s> {
                Sort(SortForm::$arm(self))
            }
        }
    )*};
}

sorted_handles! {
    FinSort: FinS, Fin,
    AnySort: AnyS, Any,
    SetSort: SetS, Set,
    SeqSort: SeqS, Seq,
    MapSort: MapS, Map,
}

macro_rules! sort_narrowed {
    ($($handle:ident: $arm:ident),* $(,)?) => {$(
        /// The sort as this kind, refused where it is of another.
        impl<'s> TryFrom<Sort<'s>> for $handle<'s> {
            type Error = WrongSort;

            fn try_from(sort: Sort<'s>) -> Result<$handle<'s>, WrongSort> {
                if let SortForm::$arm(of) = sort.0 {
                    Ok(of)
                } else {
                    Err(WrongSort::new())
                }
            }
        }
    )*};
}

sort_narrowed! {
    FinSort: Fin,
    AnySort: Any,
    SetSort: Set,
    SeqSort: Seq,
    MapSort: Map,
}

impl Sealed for Sort<'_> {}

impl<'s> From<FinSort<'s>> for Sort<'s> {
    fn from(sort: FinSort<'s>) -> Sort<'s> {
        Sort(SortForm::Fin(sort))
    }
}

impl<'s> From<AnySort<'s>> for Sort<'s> {
    fn from(sort: AnySort<'s>) -> Sort<'s> {
        Sort(SortForm::Any(sort))
    }
}

impl<'s> SortHandle<'s> for Sort<'s> {
    type Made = Term<'s>;

    fn handle(self, at: At) -> Term<'s> {
        Term::of(at.0, self.held())
    }
}

impl<'s> Sorted<'s> for Sort<'s> {
    type Term = Term<'s>;

    fn sort(self) -> Sort<'s> {
        self
    }
}

/// A finite sort: a count of values, told from every other finite sort.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FinSort<'s> {
    pub(crate) id: usize,
    pub(crate) size: NonZeroU32,
    of: Of<'s>,
}

impl<'s> FinSort<'s> {
    pub(crate) fn new(id: usize, size: NonZeroU32) -> FinSort<'s> {
        FinSort {
            id,
            size,
            of: PhantomData,
        }
    }

    pub(crate) fn held(self) -> held::FinSort {
        FinSort::new(self.id, self.size)
    }

    /// The value at `index`, or `None` where the sort has fewer values.
    #[must_use]
    pub fn value(self, index: u32) -> Option<FinValue<'s>> {
        (index < self.size.get()).then_some(FinValue { sort: self, index })
    }

    /// Each of the sort's values, in order.
    pub(crate) fn values(self) -> impl Iterator<Item = FinValue<'s>> {
        (0..self.size.get()).map(move |index| FinValue { sort: self, index })
    }
}

/// One value of a finite sort.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FinValue<'s> {
    pub(crate) sort: FinSort<'s>,
    pub(crate) index: u32,
}

impl FinValue<'_> {
    pub(crate) fn held(self) -> held::FinValue {
        FinValue {
            sort: self.sort.held(),
            index: self.index,
        }
    }

    /// The value's place among its sort's values.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn index(self) -> u32 {
        self.index
    }
}

macro_rules! numbered {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub struct $name<'s>(pub(crate) usize, Of<'s>);

        impl $name<'_> {
            pub(crate) fn new(at: usize) -> Self {
                $name(at, PhantomData)
            }

            pub(crate) fn held(self) -> held::$name {
                $name::new(self.0)
            }
        }
    )*};
}

numbered! {
    /// An opaque sort. Its values are only ever equal or not.
    AnySort,
    /// The sort of the finite sets of one member sort.
    SetSort,
    /// The sort of the sequences of one member sort.
    SeqSort,
    /// The sort of the finite maps of one key sort to one value sort.
    MapSort,
    /// A family of functions, one at each sorts it is applied at: what a
    /// law's trigger names, so the law matches an application at any sorts.
    Family,
}

/// An uninterpreted function whose result is of the sort `R` gives: of its
/// results only that equal arguments give equal results is known. A
/// function of a [`Sort`] gives a [`Term`], and one of a typed sort a
/// typed term.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FnSym<'s, R = Sort<'s>> {
    pub(crate) at: usize,
    result: R,
    of: Of<'s>,
}

impl<'s, R: Sorted<'s>> FnSym<'s, R> {
    pub(crate) fn new(at: usize, result: R) -> Self {
        FnSym {
            at,
            result,
            of: PhantomData,
        }
    }

    /// The sort the function gives.
    pub(crate) fn result(self) -> R {
        self.result
    }

    /// The function, as one of a [`Sort`].
    pub(crate) fn untyped(self) -> FnSym<'s> {
        FnSym::new(self.at, self.result.sort())
    }

    pub(crate) fn held(self) -> held::FnSym {
        FnSym::new(self.at, self.result.sort().held())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Is)]
#[is(on = Sort)]
pub(crate) enum SortForm<'s> {
    /// True or false.
    #[is(built)]
    Bool,
    /// A sort of numbers, which add, scale and compare by order.
    Num(NumSort),
    /// A finite sort.
    Fin(FinSort<'s>),
    /// An opaque sort.
    Any(AnySort<'s>),
    /// A sort of finite sets.
    Set(SetSort<'s>),
    /// The chars of texts. Each char written is unlike every other.
    #[is(built = "pub(crate)")]
    Char,
    /// A sort of sequences.
    Seq(SeqSort<'s>),
    /// A sort of finite maps.
    Map(MapSort<'s>),
    /// The time points, which difference logic holds apart by their gaps.
    #[is(built = "pub(crate)")]
    Time,
}

/// The sort of a term, as far as it is known when the term is built. A
/// caller reads it through its methods.
#[derive(Clone, Copy, Hash, Debug)]
pub struct Sort<'s>(pub(crate) SortForm<'s>);

impl Sort<'_> {
    /// The ints.
    pub const INT: Sort<'static> = Sort(SortForm::Num(NumSort::Int));
    /// The rationals.
    pub const RAT: Sort<'static> = Sort(SortForm::Num(NumSort::Rat));

    pub(crate) fn held(self) -> held::Sort {
        Sort(match self.0 {
            SortForm::Bool => SortForm::Bool,
            SortForm::Num(num) => SortForm::Num(num),
            SortForm::Fin(sort) => SortForm::Fin(sort.held()),
            SortForm::Any(sort) => SortForm::Any(sort.held()),
            SortForm::Set(sort) => SortForm::Set(sort.held()),
            SortForm::Char => SortForm::Char,
            SortForm::Time => SortForm::Time,
            SortForm::Seq(sort) => SortForm::Seq(sort.held()),
            SortForm::Map(sort) => SortForm::Map(sort.held()),
        })
    }
}

impl Sort<'_> {
    /// Whether a term of this sort stands where `want` is asked. An int
    /// stands for a rational.
    pub(crate) fn fits(self, want: Self) -> bool {
        self == want || (self == Sort::INT && want == Sort::RAT)
    }

    /// Whether terms of the two sorts meet at one sort: they are one sort,
    /// or both are numbers.
    #[must_use]
    pub(crate) fn meets(self, other: Self) -> bool {
        self.fits(other) || other.fits(self)
    }

    /// Whether it is a sort of numbers.
    pub(crate) fn is_num(self) -> bool {
        matches!(self.0, SortForm::Num(_))
    }
}

impl held::Sort {
    /// The sort two sorts that meet meet at: the rationals where one is.
    pub(crate) fn meet(self, other: held::Sort) -> held::Sort {
        if other.fits(self) { self } else { other }
    }

    /// The sort whose values this sort's terms take: ints are rationals.
    pub(crate) fn of_values(self) -> held::Sort {
        match self.0 {
            SortForm::Num(_) => Sort::RAT,
            SortForm::Bool
            | SortForm::Fin(_)
            | SortForm::Any(_)
            | SortForm::Set(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_)
            | SortForm::Time => self,
        }
    }

    /// The place of the sort among a law's sort parameters, where it is
    /// one of them.
    pub(crate) fn param_in(self, params: &[held::AnySort]) -> Option<usize> {
        let SortForm::Any(one) = self.0 else {
            return None;
        };
        params.iter().position(|p| *p == one)
    }

    /// Whether equality alone holds a term of this sort, or its own theory
    /// holds its values apart from its class too.
    pub(crate) fn alone(self) -> bool {
        match self.0 {
            SortForm::Fin(_)
            | SortForm::Any(_)
            | SortForm::Char
            | SortForm::Seq(_)
            | SortForm::Map(_) => true,
            SortForm::Bool | SortForm::Num(_) | SortForm::Set(_) | SortForm::Time => false,
        }
    }
}

/// The sorts as an engine holds them: of the scope that stands anywhere,
/// so what the engine hands out is of the scope of whoever asks. Only the
/// engine's own code names these.
pub(crate) mod held {
    pub(crate) type Sort = super::Sort<'static>;
    pub(crate) type FinSort = super::FinSort<'static>;
    pub(crate) type FinValue = super::FinValue<'static>;
    pub(crate) type AnySort = super::AnySort<'static>;
    pub(crate) type SetSort = super::SetSort<'static>;
    pub(crate) type SeqSort = super::SeqSort<'static>;
    pub(crate) type MapSort = super::MapSort<'static>;
    pub(crate) type Data = super::super::data::Data<'static>;
    pub(crate) type FnSym = super::FnSym<'static>;
    pub(crate) type Family = super::Family<'static>;
}
