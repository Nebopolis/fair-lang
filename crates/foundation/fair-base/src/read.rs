//! Reading a value from text. Every type here that is read from text
//! implements `FromStr` with [`Unparsed`] as its error, reading the
//! [`Word`](crate::Word) it is saved as, so one word reads and saves each
//! of them. The lower-case hex digits that digests and object ids are
//! spelled in are read here once.

use std::fmt;

/// Text that spells no value of a type: what it was read as, in words, and
/// the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unparsed {
    what: &'static str,
    text: Box<str>,
}

impl Unparsed {
    /// That `text` spells no `what`, such as "repository path" or "layer".
    #[must_use]
    pub fn new(what: &'static str, text: &str) -> Unparsed {
        Unparsed {
            what,
            text: text.into(),
        }
    }
}

// What it was read as and the text: ``no repository path `a/../b` ``.
crate::error!(Unparsed: crate::Uncited {
    Unparsed { what, text } => ["no ", text(what), " `", text(text), "`"],
});

impl crate::Fails for Unparsed {
    fn failure(&self) -> crate::Failure {
        crate::Failure::INVALID
    }
}

/// An id that is a number of its kind, spelled as its prefix and the
/// number's digits, as `c3`. `#[derive(Numbered)]` on a struct of one
/// unsigned field, with `#[numbered(prefix = "c", what = "change")]`,
/// writes its word, its `Display`, its `FromStr` with [`Unparsed`] as its
/// error, its serde form and this trait, from that one prefix and the
/// field's number, so the word it saves is the word it reads. Only the
/// derive implements the hidden seal it takes, so every id's prefix passes
/// the derive's one check and its word is the derive's.
/// `fair_base::__derived` is the derives' alone, as serde's `__private` is
/// serde's.
pub trait Numbered:
    crate::__derived::NumberedSeal + Copy + crate::Word + std::str::FromStr<Err = Unparsed>
{
    /// The lower-case letters before its digits, none for a bare number.
    const PREFIX: &'static str;

    /// Its number, which its digits spell.
    fn number(&self) -> u64;

    /// The digits `text` spells after the prefix: one digit or more, with
    /// no sign and no leading zero but the number zero's own.
    #[must_use]
    fn digits(text: &str) -> Option<&str> {
        let digits = text.strip_prefix(Self::PREFIX)?;
        let plain = !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0'));
        plain.then_some(digits)
    }
}

/// A list of values of one type, spelled as each value's own text apart by
/// `SEP`, and nothing for no value: the one spelling of a list, so the text
/// it shows is the text it reads. No value's text holds `SEP`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, crate::SavedWord)]
pub struct Separated<T, const SEP: char>(Vec<T>);

impl<T, const SEP: char> Separated<T, SEP> {
    /// The values, in order.
    #[must_use]
    pub fn values(&self) -> &[T] {
        &self.0
    }
}

impl<T, const SEP: char> FromIterator<T> for Separated<T, SEP> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Separated<T, SEP> {
        Separated(values.into_iter().collect())
    }
}

impl<T, const SEP: char> IntoIterator for Separated<T, SEP> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Each value's word, apart by `SEP`.
impl<T: crate::Word, const SEP: char> crate::Word for Separated<T, SEP> {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| {
            for (at, value) in self.0.iter().enumerate() {
                if at > 0 {
                    write!(f, "{SEP}")?;
                }
                fmt::Display::fmt(&value.word(), f)?;
            }
            Ok(())
        })
    }
}

/// The values its word spells, each read through its own `FromStr`.
impl<T: std::str::FromStr, const SEP: char> std::str::FromStr for Separated<T, SEP> {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<Separated<T, SEP>, Unparsed> {
        if text.is_empty() {
            return Ok(Separated(Vec::new()));
        }
        (text.split(SEP))
            .map(|value| value.parse().map_err(|_| Unparsed::new("list", text)))
            .collect()
    }
}

/// An unsigned number a [`Numbered`] id holds, which no sign spells: only
/// the unsigned integers have one, so the derive refuses a signed field.
pub trait IdNumber: Copy + fmt::Display + std::str::FromStr {
    /// The number as a `u64`.
    fn wide(self) -> u64;
}

/// One impl per unsigned type an id holds, each widened without loss, and
/// whose word is its digits.
macro_rules! unsigned {
    ($($ty:ty => $wide:expr;)*) => {$(
        impl IdNumber for $ty {
            fn wide(self) -> u64 {
                let wide: fn($ty) -> u64 = $wide;
                wide(self)
            }
        }

        impl crate::Word for $ty {
            fn word(&self) -> impl fmt::Display + '_ {
                *self
            }
        }
    )*};
}

unsigned! {
    u32 => u64::from;
    u64 => |n| n;
    std::num::NonZeroU64 => u64::from;
    // No target this crate builds for has a `usize` wider than 64 bits.
    usize => |n| n as u64;
}

/// The `N` bytes that `text`'s `2 × N` lower-case hex digits spell, two to a
/// byte, or `None`.
pub(crate) fn hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if pairs.len() != N || !rest.is_empty() {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = (digit(*high)? << 4) | digit(*low)?;
    }
    Some(bytes)
}

/// The values another program spells, such as a path git or the system gives or a branch's name, which a reader reads with `Spelt`.
macro_rules! spelled {
    ($($spelled:ty),* $(,)?) => {$(
        impl fair_form::Spells for $spelled {}
    )*};
}

spelled!(
    crate::RepoPath,
    crate::RepoDir,
    crate::DesignFile,
    crate::DesignPath,
    crate::BranchName,
);
