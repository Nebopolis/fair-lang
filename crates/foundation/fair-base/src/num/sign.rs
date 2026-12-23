//! The sign written on an exponent.

use fair_derive::Leaf;

/// The sign written on an exponent.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Leaf)]
pub enum Sign {
    /// `+`, or no sign.
    Plus,
    /// `-`.
    Minus,
}

impl Sign {
    /// The sign `text` starts with, `+`, `-` or none, and the text after it.
    #[must_use]
    pub fn split(text: &str) -> (Sign, &str) {
        match text.strip_prefix('-') {
            Some(rest) => (Sign::Minus, rest),
            None => (Sign::Plus, text.strip_prefix('+').unwrap_or(text)),
        }
    }

    /// Whether it negates.
    #[must_use]
    pub const fn negates(&self) -> bool {
        matches!(self, Sign::Minus)
    }
}
