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
        let digit = c.to_digit(10)?;
        Some(Digits {
            value: u128::from(digit),
            count: 1,
        })
    }

    /// The run with decimal digit `c` after it, or `None` where `c` is not `0`..=`9`.
    ///
    /// # Errors
    /// Inside: the run is longer than a number can hold.
    #[must_use]
    pub fn then(self, c: char) -> Option<Result<Digits, OutOfRange>> {
        let digit = c.to_digit(10)?;
        let value = self
            .value
            .checked_mul(10)
            .and_then(|v| v.checked_add(u128::from(digit)));
        Some(match (value, self.count.checked_add(1)) {
            (Some(value), Some(count)) => Ok(Digits { value, count }),
            _ => Err(OutOfRange),
        })
    }

    /// The run `text` writes, where it is one or more of `0` to `9` and
    /// nothing else: the one reader of a run of digit text.
    ///
    /// # Errors
    /// Inside: the run is longer than a number can hold.
    #[must_use]
    pub fn read(text: &str) -> Option<Result<Digits, OutOfRange>> {
        let mut each = text.chars();
        let mut run = Ok(Digits::start(each.next()?)?);
        for c in each {
            run = if let Ok(held) = run {
                held.then(c)?
            } else {
                c.to_digit(10)?;
                Err(OutOfRange)
            };
        }
        Some(run)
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
        let (digits, places) = match fraction {
            None => (whole.value, 0),
            Some(f) => {
                let digits = scaled(whole.value, f.count).and_then(|w| w.checked_add(f.value));
                (digits.ok_or(OutOfRange)?, f.count)
            }
        };
        let exponent = match exponent {
            None => None,
            Some((sign, e)) => Some(if sign.negates() {
                if e.value == u128::from(i32::MIN.unsigned_abs()) {
                    i32::MIN
                } else {
                    -i32::try_from(e.value).map_err(|_| OutOfRange)?
                }
            } else {
                i32::try_from(e.value).map_err(|_| OutOfRange)?
            }),
        };
        Ok(Decimal {
            digits,
            places,
            exponent,
        })
    }

    /// The whole number `value`, written with no point and no exponent.
    #[must_use]
    pub const fn whole(value: u128) -> Decimal {
        Decimal {
            digits: value,
            places: 0,
            exponent: None,
        }
    }

    /// The significant digits, without decimal point.
    #[must_use]
    pub const fn digits(self) -> u128 {
        self.digits
    }

    /// How many digits follow the decimal point.
    #[must_use]
    pub const fn places(self) -> u32 {
        self.places
    }

    /// The written exponent, if any.
    #[must_use]
    pub const fn exponent(self) -> Option<i32> {
        self.exponent
    }
}

/// `value × 10^by`.
fn scaled(value: u128, by: u32) -> Option<u128> {
    if value == 0 {
        Some(0)
    } else {
        value.checked_mul(10u128.checked_pow(by)?)
    }
}

/// How many decimal digits `value` has.
fn digit_count(value: u128) -> u32 {
    value
        .checked_ilog10()
        .map_or(1, |log| log.saturating_add(1))
}

/// The number as a design file writes it, without `_` and leading zeros.
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Digits past the point that the digits do not reach are zeros.
        let split = 10u128
            .checked_pow(self.places)
            .and_then(NonZeroU128::new)
            .filter(|_| self.places > 0);
        match (split, self.places) {
            (_, 0) => write!(f, "{}", self.digits)?,
            (Some(point), places) => {
                let (whole, rest) = (self.digits / point, self.digits % point);
                write!(f, "{whole}.")?;
                for _ in digit_count(rest)..places {
                    f.write_str("0")?;
                }
                write!(f, "{rest}")?;
            }
            (None, places) => {
                f.write_str("0.")?;
                for _ in digit_count(self.digits)..places {
                    f.write_str("0")?;
                }
                write!(f, "{}", self.digits)?;
            }
        }
        match self.exponent {
            Some(e) => write!(f, "e{e}"),
            None => Ok(()),
        }
    }
}
