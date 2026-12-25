//! Exact rational arithmetic and written number forms for the language.
//! No operation wraps or panics on overflow.

use std::cmp::Ordering;
use std::fmt;
use std::num::{NonZeroI128, NonZeroU64, NonZeroU128};

use fair_base::{Decimal, OutOfRange};

use crate::{Diagnosed, Leaf};

mod failed;

pub use failed::NumError;

/// Whether a written decimal has no fractional point or exponent, which the
/// language types as an integer.
#[must_use]
pub fn is_whole_decimal(written: Decimal) -> bool {
    todo!()
}

/// `value × 10^by`.
fn scaled(value: u128, by: u32) -> Option<u128> {
    todo!()
}

/// An exact rational, reduced, with a positive denominator, so two are equal
/// when their values are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct Rational {
    n: i128,
    d: NonZeroI128,
}

/// A numerator without its sign, over a denominator.
type Unsigned = (u128, NonZeroU128);

impl Rational {
    /// `n / d`, reduced.
    ///
    /// # Errors
    /// `d` is zero, or the reduced parts are out of `i128`.
    pub fn of(n: i128, d: i128) -> Result<Rational, NumError> {
        todo!()
    }

    /// The sum.
    ///
    /// # Errors
    /// The sum over the least common denominator is out of `i128`. That is
    /// before a factor its two parts still share is taken out.
    pub fn checked_add(self, o: Rational) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// The difference.
    ///
    /// # Errors
    /// The difference over the least common denominator is out of `i128`.
    /// That is before a factor its two parts still share is taken out.
    pub fn checked_sub(self, o: Rational) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// The product.
    ///
    /// # Errors
    /// The product is out of `i128`.
    pub fn checked_mul(self, o: Rational) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// The exact quotient.
    ///
    /// # Errors
    /// `o` is zero, or the quotient is out of `i128`.
    pub fn checked_div(self, o: Rational) -> Result<Rational, NumError> {
        todo!()
    }

    /// The number with its sign turned.
    ///
    /// # Errors
    /// The numerator is the least `i128`.
    pub fn checked_neg(self) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// The value without its sign: negated with checked arithmetic where it
    /// is below zero.
    ///
    /// # Errors
    /// The negation leaves the range of `i128`.
    pub fn abs(self) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// The int at or below.
    #[must_use]
    pub fn floor(self) -> i128 {
        todo!()
    }

    /// The int at or above.
    #[must_use]
    pub fn ceil(self) -> i128 {
        todo!()
    }

    /// The number as an int, where it is one.
    #[must_use]
    pub fn as_int(self) -> Option<i128> {
        todo!()
    }

    /// The numerator of the reduced form, which carries the sign.
    #[must_use]
    pub const fn numer(self) -> i128 {
        todo!()
    }

    /// The denominator of the reduced form, which is positive.
    #[must_use]
    pub const fn denom(self) -> i128 {
        todo!()
    }

    fn parts(self) -> Unsigned {
        todo!()
    }

    /// The one way to a rational from parts: `n / d` already reduced, below
    /// zero where `negative`.
    fn lowest(negative: bool, n: u128, d: NonZeroU128) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// `n / d` with the factor they share taken out.
    fn reduced(negative: bool, n: u128, d: NonZeroU128) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// `a × b`, each reduced. The factors they share crosswise go first, so
    /// the parts multiplied are the parts of the result.
    fn product(negative: bool, a: Unsigned, b: Unsigned) -> Result<Rational, OutOfRange> {
        todo!()
    }

    /// `self` plus `o`, with `o` read as below zero where `o_negative`. The
    /// shared denominator is the least one.
    fn sum(self, o: Rational, o_negative: bool) -> Result<Rational, OutOfRange> {
        todo!()
    }
}

/// One, the denominator of an int: any number to the power of zero.
const ONE: NonZeroI128 = NonZeroI128::MAX.saturating_pow(0);

/// `d / by` where `by` divides `d`, which leaves one or more.
fn divided(d: NonZeroU128, by: NonZeroU128) -> NonZeroU128 {
    todo!()
}

/// The greatest number that divides both. It divides `b` alone where `a` is
/// zero.
#[must_use]
pub fn gcd(a: u128, b: NonZeroU128) -> NonZeroU128 {
    todo!()
}

fn gcd_64(a: u64, b: NonZeroU64) -> NonZeroU64 {
    todo!()
}

impl From<i128> for Rational {
    fn from(n: i128) -> Rational {
        todo!()
    }
}

impl TryFrom<Decimal> for Rational {
    type Error = OutOfRange;

    fn try_from(written: Decimal) -> Result<Rational, OutOfRange> {
        todo!()
    }
}

/// A number as a person reads it: a whole number as its digits, any other as
/// numerator/denominator.
impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Rational) -> Option<Ordering> {
        todo!()
    }
}

/// By value, and total: whole parts first, then the rests by their
/// reciprocals, so no product is formed that could overflow.
impl Ord for Rational {
    fn cmp(&self, o: &Rational) -> Ordering {
        todo!()
    }
}
