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
    written.places() == 0 && written.exponent().is_none()
}

/// `value × 10^by`.
fn scaled(value: u128, by: u32) -> Option<u128> {
    if value == 0 {
        Some(0)
    } else {
        value.checked_mul(10u128.checked_pow(by)?)
    }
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
        let den = NonZeroU128::new(d.unsigned_abs()).ok_or(NumError::DIVIDE_BY_ZERO)?;
        Ok(Rational::reduced(
            (n < 0) != (d < 0),
            n.unsigned_abs(),
            den,
        )?)
    }

    /// The sum.
    ///
    /// # Errors
    /// The sum over the least common denominator is out of `i128`. That is
    /// before a factor its two parts still share is taken out.
    pub fn checked_add(self, o: Rational) -> Result<Rational, OutOfRange> {
        self.sum(o, o.n < 0)
    }

    /// The difference.
    ///
    /// # Errors
    /// The difference over the least common denominator is out of `i128`.
    /// That is before a factor its two parts still share is taken out.
    pub fn checked_sub(self, o: Rational) -> Result<Rational, OutOfRange> {
        self.sum(o, o.n > 0)
    }

    /// The product.
    ///
    /// # Errors
    /// The product is out of `i128`.
    pub fn checked_mul(self, o: Rational) -> Result<Rational, OutOfRange> {
        Rational::product((self.n < 0) != (o.n < 0), self.parts(), o.parts())
    }

    /// The exact quotient.
    ///
    /// # Errors
    /// `o` is zero, or the quotient is out of `i128`.
    pub fn checked_div(self, o: Rational) -> Result<Rational, NumError> {
        let by = NonZeroU128::new(o.n.unsigned_abs()).ok_or(NumError::DIVIDE_BY_ZERO)?;
        let turned = (o.d.unsigned_abs().get(), by);
        Ok(Rational::product(
            (self.n < 0) != (o.n < 0),
            self.parts(),
            turned,
        )?)
    }

    /// The number with its sign turned.
    ///
    /// # Errors
    /// The numerator is the least `i128`.
    pub fn checked_neg(self) -> Result<Rational, OutOfRange> {
        match self.n.checked_neg() {
            Some(n) => Ok(Rational { n, d: self.d }),
            None => Err(OutOfRange),
        }
    }

    /// The value without its sign: negated with checked arithmetic where it
    /// is below zero.
    ///
    /// # Errors
    /// The negation leaves the range of `i128`.
    pub fn abs(self) -> Result<Rational, OutOfRange> {
        if self.n < 0 {
            self.checked_neg()
        } else {
            Ok(self)
        }
    }

    /// The int at or below.
    #[must_use]
    pub fn floor(self) -> i128 {
        // The denominator is positive, so the division cannot overflow.
        self.n.div_euclid(self.d.get())
    }

    /// The int at or above.
    #[must_use]
    pub fn ceil(self) -> i128 {
        // A number that is no int has a denominator of 2 or more, so its floor is below the greatest `i128`.
        self.floor()
            .saturating_add(i128::from(self.n.rem_euclid(self.d.get()) != 0))
    }

    /// The number as an int, where it is one.
    #[must_use]
    pub fn as_int(self) -> Option<i128> {
        (self.d == ONE).then_some(self.n)
    }

    /// The numerator of the reduced form, which carries the sign.
    #[must_use]
    pub const fn numer(self) -> i128 {
        self.n
    }

    /// The denominator of the reduced form, which is positive.
    #[must_use]
    pub const fn denom(self) -> i128 {
        self.d.get()
    }

    fn parts(self) -> Unsigned {
        (self.n.unsigned_abs(), self.d.unsigned_abs())
    }

    /// The one way to a rational from parts: `n / d` already reduced, below
    /// zero where `negative`.
    fn lowest(negative: bool, n: u128, d: NonZeroU128) -> Result<Rational, OutOfRange> {
        let n = if negative {
            0i128.checked_sub_unsigned(n)
        } else {
            i128::try_from(n).ok()
        };
        match (n, NonZeroI128::try_from(d)) {
            (Some(n), Ok(d)) => Ok(Rational { n, d }),
            _ => Err(OutOfRange),
        }
    }

    /// `n / d` with the factor they share taken out.
    fn reduced(negative: bool, n: u128, d: NonZeroU128) -> Result<Rational, OutOfRange> {
        let common = gcd(n, d);
        Rational::lowest(negative, n / common, divided(d, common))
    }

    /// `a × b`, each reduced. The factors they share crosswise go first, so
    /// the parts multiplied are the parts of the result.
    fn product(negative: bool, a: Unsigned, b: Unsigned) -> Result<Rational, OutOfRange> {
        let (left, right) = (gcd(a.0, b.1), gcd(b.0, a.1));
        let n = (a.0 / left).checked_mul(b.0 / right);
        let d = divided(a.1, right).checked_mul(divided(b.1, left));
        match (n, d) {
            (Some(n), Some(d)) => Rational::lowest(negative, n, d),
            _ => Err(OutOfRange),
        }
    }

    /// `self` plus `o`, with `o` read as below zero where `o_negative`. The
    /// shared denominator is the least one.
    fn sum(self, o: Rational, o_negative: bool) -> Result<Rational, OutOfRange> {
        let (a, b) = (self.parts(), o.parts());
        let shared = gcd(a.1.get(), b.1);
        let (a_up, b_up) = (divided(b.1, shared), divided(a.1, shared));
        let parts = (
            a.0.checked_mul(a_up.get()),
            b.0.checked_mul(b_up.get()),
            a.1.checked_mul(a_up),
        );
        let (Some(left), Some(right), Some(d)) = parts else {
            return Err(OutOfRange);
        };
        let negative = self.n < 0;
        if negative == o_negative {
            Rational::reduced(negative, left.checked_add(right).ok_or(OutOfRange)?, d)
        } else {
            // The greater side gives the sign.
            Rational::reduced(negative == (left >= right), left.abs_diff(right), d)
        }
    }
}

/// One, the denominator of an int: any number to the power of zero.
const ONE: NonZeroI128 = NonZeroI128::MAX.saturating_pow(0);

/// `d / by` where `by` divides `d`, which leaves one or more.
fn divided(d: NonZeroU128, by: NonZeroU128) -> NonZeroU128 {
    NonZeroU128::new(d.get() / by).unwrap_or(NonZeroU128::MIN)
}

/// The greatest number that divides both. It divides `b` alone where `a` is
/// zero.
#[must_use]
pub fn gcd(a: u128, b: NonZeroU128) -> NonZeroU128 {
    let (mut a, mut b) = (a, b);
    loop {
        // Once both fit 64 bits every later step does, and is quicker there.
        if let (Ok(a), Ok(b)) = (u64::try_from(a), NonZeroU64::try_from(b)) {
            return NonZeroU128::from(gcd_64(a, b));
        }
        match NonZeroU128::new(a % b) {
            None => return b,
            Some(rest) => (a, b) = (b.get(), rest),
        }
    }
}

fn gcd_64(a: u64, b: NonZeroU64) -> NonZeroU64 {
    let (mut a, mut b) = (a, b);
    loop {
        match NonZeroU64::new(a % b) {
            None => return b,
            Some(rest) => (a, b) = (b.get(), rest),
        }
    }
}

impl From<i128> for Rational {
    fn from(n: i128) -> Rational {
        Rational { n, d: ONE }
    }
}

impl TryFrom<Decimal> for Rational {
    type Error = OutOfRange;

    fn try_from(written: Decimal) -> Result<Rational, OutOfRange> {
        let digits = written.digits();
        if digits == 0 {
            return Ok(Rational::from(0));
        }
        let shift = i64::from(written.exponent().unwrap_or(0)) - i64::from(written.places());
        let by = u32::try_from(shift.unsigned_abs()).map_err(|_| OutOfRange)?;
        let (n, d) = if shift >= 0 {
            (scaled(digits, by), Some(NonZeroU128::MIN))
        } else {
            // Only twos and fives can be shared with a power of ten, so taking them out reduces.
            let (mut n, mut twos, mut fives) = (digits, by, by);
            while twos > 0 && n % 2 == 0 {
                (n, twos) = (n / 2, twos - 1);
            }
            while fives > 0 && n % 5 == 0 {
                (n, fives) = (n / 5, fives - 1);
            }
            let (two, five) = (
                NonZeroU128::MIN.saturating_add(1),
                NonZeroU128::MIN.saturating_add(4),
            );
            let d = match (two.checked_pow(twos), five.checked_pow(fives)) {
                (Some(twos), Some(fives)) => twos.checked_mul(fives),
                _ => None,
            };
            (Some(n), d)
        };
        match (n, d) {
            (Some(n), Some(d)) => Rational::lowest(false, n, d),
            _ => Err(OutOfRange),
        }
    }
}

/// A number as a person reads it: a whole number as its digits, any other as
/// numerator/denominator.
impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_int() {
            Some(whole) => write!(f, "{whole}"),
            None => write!(f, "{}/{}", self.n, self.d),
        }
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Rational) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// By value, and total: whole parts first, then the rests by their
/// reciprocals, so no product is formed that could overflow.
impl Ord for Rational {
    fn cmp(&self, o: &Rational) -> Ordering {
        if self.d == o.d {
            return self.n.cmp(&o.n);
        }
        // Every divisor is positive: a denominator, then a rest that is not zero.
        let (mut left, mut right) = ((self.n, self.d.get()), (o.n, o.d.get()));
        let mut turned = false;
        loop {
            let whole = left.0.div_euclid(left.1).cmp(&right.0.div_euclid(right.1));
            let rests = (left.0.rem_euclid(left.1), right.0.rem_euclid(right.1));
            if whole == Ordering::Equal && rests.0 != 0 && rests.1 != 0 {
                (left, right) = ((left.1, rests.0), (right.1, rests.1));
                turned = !turned;
                continue;
            }
            let found = whole.then(rests.0.cmp(&rests.1));
            return if turned { found.reverse() } else { found };
        }
    }
}
