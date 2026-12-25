//! The key a design gives each of its nodes, and the short hash of a text
//! that the ids table and the ties table store.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use crate::{Digest, SavedWord, Unparsed};
use fair_derive::Leaf;
use fair_form::Ascii;

use crate::read::hex;

/// The letters a node key is spelled in: Crockford's base32, lower case.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// A node's key in its design: eight characters of lower-case Crockford
/// base32, from the design's ids table. It stays a node's own across a
/// rename, an edit and a move.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord, crate::TextSchema,
)]
pub struct NodeKey(Ascii<8>);

impl NodeKey {
    /// What marks a key where a reader is shown it beside paths and names.
    pub const MARK: char = '^';

    /// The key the low forty bits of `bits` spell, five to a character,
    /// the lowest first.
    fn of_bits(bits: u64) -> NodeKey {
        todo!()
    }

    /// Its eight characters.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        todo!()
    }
}

/// The one mint of node keys: a splitmix64 sequence from a seed, which
/// skips every key already taken.
#[derive(Clone, Debug)]
pub struct KeyMint {
    state: u64,
    taken: BTreeSet<NodeKey>,
}

impl KeyMint {
    /// The mint of `seed`, which mints none of `taken`.
    #[must_use]
    pub fn seeded(seed: Digest, taken: BTreeSet<NodeKey>) -> KeyMint {
        todo!()
    }

    /// The next key of the sequence that is not yet taken, which it takes.
    pub fn mint(&mut self) -> NodeKey {
        todo!()
    }
}

/// The key eight characters of the alphabet spell.
impl FromStr for NodeKey {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<NodeKey, Unparsed> {
        todo!()
    }
}

impl crate::Word for NodeKey {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

/// A 32-bit hash stored as eight lower-case hex digits in the ids table, ties table, and job hashes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct ShortHash(u32);

impl ShortHash {
    /// The hash of `bytes`, a text's or those of a file that is not text.
    #[must_use]
    pub fn of(bytes: impl AsRef<[u8]>) -> ShortHash {
        todo!()
    }

    /// The 128-bit FNV-1a hash of `text`, which spreads a long text's tokens
    /// further than [`ShortHash::of`], folded so that a change of any letter
    /// reaches it. The top bits alone do not hold the last letter.
    #[must_use]
    pub fn wide(text: &str) -> ShortHash {
        todo!()
    }

    /// The top 32 bits of `digest`, whose word is the first eight of the digest's hex digits.
    #[must_use]
    pub fn top(digest: Digest) -> ShortHash {
        todo!()
    }

    /// The top 32 bits of `digest` after `MurmurHash3`'s finalizer, so
    /// bytes that differ only at their end get unlike hashes.
    #[must_use]
    pub(crate) fn spread(digest: Digest) -> ShortHash {
        todo!()
    }

    /// The top 32 bits of `bits` after `MurmurHash3`'s finalizer, which every
    /// bit of them reaches.
    fn mixed(bits: u64) -> ShortHash {
        todo!()
    }
}

/// The hash eight lower-case hex digits spell, through the one hex reader.
impl FromStr for ShortHash {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<ShortHash, Unparsed> {
        todo!()
    }
}

impl crate::Word for ShortHash {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}
