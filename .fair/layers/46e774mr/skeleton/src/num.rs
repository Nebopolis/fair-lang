//! Written decimal numbers: a literal as it is written, built from the digits
//! each reader of a text form gives. No operation wraps or panics on overflow.

use std::fmt;
use std::num::NonZeroU128;

use fair_derive::Leaf;

/// A number that `u128` digit arithmetic or `i32` exponent arithmetic cannot hold.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Leaf)]
pub struct OutOfRange;

mod sign;

pub use sign::Sign;

/// A run of one or more digits, without the `_` that may part them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Leaf)]
pub struct Digits {
    value: u128,
    count: u32,
}

impl Digits {
    /// The run of one decimal digit `c`, or `None` where `c` is not `0`..=`9`.
    #[must_use]
    pub fn start(c: char) -> Option<Digits> {
        todo!()
    }

    /// The run with decimal digit `c` after it, or `None` where `c` is not `0`..=`9`.
    ///
    /// # Errors
    /// Inside: the run is longer than a number can hold.
    #[must_use]
    pub fn then(self, c: char) -> Option<Result<Digits, OutOfRange>> {
        todo!()
    }

    /// The run `text` writes, where it is one or more of `0` to `9` and
    /// nothing else: the one reader of a run of digit text.
    ///
    /// # Errors
    /// Inside: the run is longer than a number can hold.
    #[must_use]
    pub fn read(text: &str) -> Option<Result<Digits, OutOfRange>> {
        todo!()
    }
}

/// A number as written, exact, in one normal form: the value of its digits,
/// how many of them follow the point, and the value of its exponent where
/// one is written. Two are equal when they print alike. `_`, leading zeros
/// of the whole part, and the sign and leading zeros of an exponent do not
/// tell two apart, so `007` is `7` and `1e+0` is `1e-0`. A point, a zero
/// after it and an exponent do, so `1`, `1.0`, `1.00` and `1e0` are four
/// numbers here.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Leaf)]
pub struct Decimal {
    digits: u128,
    places: u32,
    exponent: Option<i32>,
}

impl Decimal {
    /// The number written as `whole`, then a point and `fraction`, then `e`
    /// and `exponent`: the one way to a decimal, from the parts each reader
    /// of a text form gives.
    ///
    /// # Errors
    /// The digits or the exponent are more than a number can hold.
    pub fn written(
        whole: Digits,
        fraction: Option<Digits>,
        exponent: Option<(Sign, Digits)>,
    ) -> Result<Decimal, OutOfRange> {
        todo!()
    }

    /// The whole number `value`, written with no point and no exponent.
    #[must_use]
    pub const fn whole(value: u128) -> Decimal {
        todo!()
    }

    /// The significant digits, without decimal point.
    #[must_use]
    pub const fn digits(self) -> u128 {
        todo!()
    }

    /// How many digits follow the decimal point.
    #[must_use]
    pub const fn places(self) -> u32 {
        todo!()
    }

    /// The written exponent, if any.
    #[must_use]
    pub const fn exponent(self) -> Option<i32> {
        todo!()
    }
}

/// `value × 10^by`.
fn scaled(value: u128, by: u32) -> Option<u128> {
    todo!()
}

/// How many decimal digits `value` has.
fn digit_count(value: u128) -> u32 {
    todo!()
}

/// The number as a design file writes it, without `_` and leading zeros.
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
