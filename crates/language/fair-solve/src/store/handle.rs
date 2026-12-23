//! A term of any sort: a caller that knows the sort it takes narrows it
//! to that sort's handle, never reading its forms.

use fair_base::Is;

use crate::answer::WrongSort;

use super::sort::sealed::{At, FromTerm, Handle, Like, Made, Sealed, SortKind};
use super::sort::{
    AnyS, BoolS, CharS, Choice, Collection, FinS, IntS, MapS, Number, RatS, SeqS, SetS, SortForm,
    SortTag, Sx, TermId, TimeS, held,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Is)]
#[is(on = Term)]
pub(crate) enum Typed<'s> {
    /// A bool term.
    Bool(Sx<'s, BoolS>),
    /// An int term.
    Int(Sx<'s, IntS>),
    /// A rational term.
    Rat(Sx<'s, RatS>),
    /// A term of a finite sort.
    Fin(Sx<'s, FinS>),
    /// A term of an opaque sort.
    Any(Sx<'s, AnyS>),
    /// A sequence or a set term.
    Collection(Collection<'s>),
    /// A char term.
    Char(Sx<'s, CharS>),
    /// A map term.
    Map(Sx<'s, MapS>),
    /// A time point.
    Time(Sx<'s, TimeS>),
}

/// A term of any sort, where a place takes more than one: an argument, a
/// member, a result. A caller that takes a term of one sort, a number or a
/// collection narrows it with [`Term::narrow`], refused where it is of another.
#[derive(Clone, Copy, Hash, Debug)]
pub struct Term<'s>(pub(crate) Typed<'s>);

impl<'s> Term<'s> {
    pub(crate) fn of(id: TermId, sort: held::Sort) -> Term<'s> {
        Term(match sort.0 {
            SortForm::Bool => Typed::Bool(Sx::new(id)),
            SortForm::Num(num) => return Term::from(num.number(id)),
            SortForm::Fin(of) => Typed::Fin(Sx::of(id, of)),
            SortForm::Any(of) => Typed::Any(Sx::of(id, of)),
            SortForm::Set(of) => Typed::Collection(Collection::Set(Sx::of(id, of))),
            SortForm::Char => Typed::Char(Sx::new(id)),
            SortForm::Seq(of) => Typed::Collection(Collection::Seq(Sx::of(id, of))),
            SortForm::Map(of) => Typed::Map(Sx::of(id, of)),
            SortForm::Time => Typed::Time(Sx::new(id)),
        })
    }

    pub(crate) fn id(self) -> TermId {
        self.at().0
    }
}

impl Like for Term<'_> {
    fn like(self, made: Made) -> Self {
        Term::of(made.id, made.sort)
    }
}

impl Sealed for Term<'_> {}
impl<'s> Choice<'s> for Term<'s> {}

impl Handle for Term<'_> {
    fn at(self) -> At {
        At(match self.0 {
            Typed::Bool(t) => t.id(),
            Typed::Int(t) => t.id(),
            Typed::Rat(t) => t.id(),
            Typed::Fin(t) => t.id(),
            Typed::Any(t) => t.id(),
            Typed::Collection(Collection::Set(t)) => t.id(),
            Typed::Char(t) => t.id(),
            Typed::Collection(Collection::Seq(t)) => t.id(),
            Typed::Map(t) => t.id(),
            Typed::Time(t) => t.id(),
        })
    }
}

/// The term of a typed handle.
impl<'s, S: SortTag> From<Sx<'s, S>> for Term<'s> {
    fn from(t: Sx<'s, S>) -> Term<'s> {
        <S as SortKind>::term(t)
    }
}

impl<'s> From<Number<'s>> for Term<'s> {
    fn from(number: Number<'s>) -> Term<'s> {
        Term(match number {
            Number::Int(int) => Typed::Int(int),
            Number::Rat(rat) => Typed::Rat(rat),
        })
    }
}

/// What a term narrows to: one sort's handle, a number or a collection.
/// Only this crate implements it.
pub trait Narrow<'s>: Sealed + FromTerm<'s> {}

impl<'s> Term<'s> {
    /// The term as the handle `T`, refused where it is of another sort.
    ///
    /// # Errors
    /// `WrongSort` where the term is not of the sort `T` is.
    pub fn narrow<T: Narrow<'s>>(self) -> Result<T, WrongSort> {
        T::from_term(self)
    }
}

macro_rules! narrowed {
    ($($handle:ty: $pat:pat => $out:expr),* $(,)?) => {$(
        impl<'s> Narrow<'s> for $handle {}
        impl<'s> FromTerm<'s> for $handle {
            fn from_term(term: Term<'s>) -> Result<$handle, WrongSort> {
                if let $pat = term.0 { Ok($out) } else { Err(WrongSort::new()) }
            }
        }
    )*};
}

narrowed! {
    Sx<'s, BoolS>: Typed::Bool(t) => t,
    Sx<'s, IntS>: Typed::Int(t) => t,
    Sx<'s, RatS>: Typed::Rat(t) => t,
    Sx<'s, FinS>: Typed::Fin(t) => t,
    Sx<'s, AnyS>: Typed::Any(t) => t,
    Sx<'s, SetS>: Typed::Collection(Collection::Set(t)) => t,
    Sx<'s, SeqS>: Typed::Collection(Collection::Seq(t)) => t,
    Sx<'s, MapS>: Typed::Map(t) => t,
    Sx<'s, TimeS>: Typed::Time(t) => t,
    Collection<'s>: Typed::Collection(of) => of,
}

impl<'s> Narrow<'s> for Number<'s> {}

impl<'s> FromTerm<'s> for Number<'s> {
    fn from_term(term: Term<'s>) -> Result<Number<'s>, WrongSort> {
        match term.0 {
            Typed::Int(int) => Ok(Number::Int(int)),
            Typed::Rat(rat) => Ok(Number::Rat(rat)),
            Typed::Bool(_)
            | Typed::Fin(_)
            | Typed::Any(_)
            | Typed::Collection(_)
            | Typed::Char(_)
            | Typed::Map(_)
            | Typed::Time(_) => Err(WrongSort::new()),
        }
    }
}
