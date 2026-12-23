//! A short stable digest of some bytes.

use std::fmt;
use std::str::FromStr;

use crate::{SavedWord, Unparsed};
use fair_derive::Leaf;

use crate::read::hex;

/// A short stable digest of some bytes: their 64-bit FNV-1a, shown as
/// sixteen hex digits. It is stable across runs and builds, so what it
/// digests can be stored and compared later. A unit's digest is of what it
/// derives from, and the unit is stale when the carry record holds another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Leaf, SavedWord)]
pub struct Digest(u64);

/// The digest of an input, such as a path the system gives, read in place.
impl fair_form::Format for Digest {
    type Fault = fair_form::Fault;

    fn read(raw: fair_form::Raw<'_>) -> Result<Digest, fair_form::Fault> {
        Ok(Digest::of(raw.bytes()))
    }
}

impl Digest {
    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Digest {
        Digest(bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        }))
    }

    /// The digest of the saved text `text`, as a key or a record compares it.
    #[must_use]
    pub fn of_saved(text: &crate::SavedText) -> Digest {
        Digest::of(text.text().as_bytes())
    }

    /// Its 64 bits, as a seed is read from them.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.0
    }
}

/// The digest sixteen lower-case hex digits spell, through the one hex
/// reader.
impl FromStr for Digest {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<Digest, Unparsed> {
        hex(text)
            .map(|bytes| Digest(u64::from_be_bytes(bytes)))
            .ok_or_else(|| Unparsed::new("digest", text))
    }
}

/// Sixteen hex digits.
impl crate::Word for Digest {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| write!(f, "{:016x}", self.0))
    }
}
