//! Why a rational could not be made, sealed with its facts.

use fair_base::{Is, OutOfRange};

use crate::{Diagnosed, Leaf};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
#[is(on = NumError)]
pub(crate) enum Failed {
    /// The result is out of `i128`.
    OutOfRange,
    /// The denominator is zero.
    #[is(built)]
    DivideByZero,
}

/// Why a rational could not be made: its result is out of `i128`, or its
/// denominator is zero.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub struct NumError(pub(crate) Failed);

impl NumError {
    /// Whether the value is too large, which the lowering reports as an
    /// error of the value; a zero denominator is no such error.
    #[must_use]
    pub fn out_of_range(&self) -> bool {
        match self.0 {
            Failed::OutOfRange => true,
            Failed::DivideByZero => false,
        }
    }
}

impl From<OutOfRange> for NumError {
    fn from(_: OutOfRange) -> NumError {
        NumError(Failed::OutOfRange)
    }
}

// Why a rational could not be made.
fair_base::error!(NumError(Failed): fair_base::Uncited {
    Failed::OutOfRange => ["out of the range the check computes"],
    Failed::DivideByZero => ["division by zero"],
});
