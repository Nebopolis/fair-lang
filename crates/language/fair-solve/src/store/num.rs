//! A sort of numbers, which only the store's relations of a sort and a
//! value tell apart.

use super::sort::{Number, Sx, TermId};

/// The ints or the rationals.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum NumSort {
    /// The ints.
    Int,
    /// The rationals.
    Rat,
}

impl NumSort {
    /// The sort a product of terms of the two is of: the ints where both
    /// are.
    pub(crate) fn meet(self, other: NumSort) -> NumSort {
        match (self, other) {
            (NumSort::Int, NumSort::Int) => NumSort::Int,
            (NumSort::Rat, _) | (_, NumSort::Rat) => NumSort::Rat,
        }
    }

    /// The number handle of the term `id`, which is of this sort.
    pub(crate) fn number<'s>(self, id: TermId) -> Number<'s> {
        match self {
            NumSort::Int => Number::Int(Sx::new(id)),
            NumSort::Rat => Number::Rat(Sx::new(id)),
        }
    }
}
