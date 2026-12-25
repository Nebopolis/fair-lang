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
        let mut key = [0; 8];
        for (i, byte) in key.iter_mut().enumerate() {
            let five = (bits >> (5 * i)) & 31;
            *byte = ALPHABET[usize::try_from(five).unwrap_or_default()];
        }
        NodeKey(Ascii::new(key).unwrap_or_default())
    }

    /// Its eight characters.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        self.0.as_str()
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
        KeyMint {
            state: seed.bits(),
            taken,
        }
    }

    /// The next key of the sequence that is not yet taken, which it takes.
    pub fn mint(&mut self) -> NodeKey {
        loop {
            self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let id = NodeKey::of_bits(z ^ (z >> 31));
            if self.taken.insert(id) {
                return id;
            }
        }
    }
}

/// The key eight characters of the alphabet spell.
impl FromStr for NodeKey {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<NodeKey, Unparsed> {
        let key: Option<[u8; 8]> = text.as_bytes().try_into().ok();
        key.filter(|key| key.iter().all(|byte| ALPHABET.contains(byte)))
            .and_then(Ascii::new)
            .map(NodeKey)
            .ok_or_else(|| Unparsed::new("node key", text))
    }
}

impl crate::Word for NodeKey {
    fn word(&self) -> impl fmt::Display + '_ {
        self.as_str()
    }
}

/// A 32-bit hash stored as eight lower-case hex digits in the ids table, ties table, and job hashes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct ShortHash(u32);

impl ShortHash {
    /// The hash of `bytes`, a text's or those of a file that is not text.
    #[must_use]
    pub fn of(bytes: impl AsRef<[u8]>) -> ShortHash {
        let bytes = bytes.as_ref().iter().copied();
        ShortHash(bytes.fold(0x811c_9dc5, |hash: u32, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        }))
    }

    /// The 128-bit FNV-1a hash of `text`, which spreads a long text's tokens
    /// further than [`ShortHash::of`], folded so that a change of any letter
    /// reaches it. The top bits alone do not hold the last letter.
    #[must_use]
    pub fn wide(text: &str) -> ShortHash {
        const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
        const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
        let hash = (text.bytes()).fold(OFFSET, |hash, byte| {
            (hash ^ u128::from(byte)).wrapping_mul(PRIME)
        });
        let folded = (hash >> 64) ^ (hash & u128::from(u64::MAX));
        ShortHash::mixed(u64::try_from(folded).unwrap_or_default())
    }

    /// The top 32 bits of `digest`, whose word is the first eight of the digest's hex digits.
    #[must_use]
    pub fn top(digest: Digest) -> ShortHash {
        ShortHash(u32::try_from(digest.bits() >> 32).unwrap_or_default())
    }

    /// The top 32 bits of `digest` after `MurmurHash3`'s finalizer, so
    /// bytes that differ only at their end get unlike hashes.
    #[must_use]
    pub(crate) fn spread(digest: Digest) -> ShortHash {
        ShortHash::mixed(digest.bits())
    }

    /// The top 32 bits of `bits` after `MurmurHash3`'s finalizer, which every
    /// bit of them reaches.
    fn mixed(bits: u64) -> ShortHash {
        let mut h = bits;
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        h ^= h >> 33;
        ShortHash(u32::try_from(h >> 32).unwrap_or_default())
    }
}

/// The hash eight lower-case hex digits spell, through the one hex reader.
impl FromStr for ShortHash {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<ShortHash, Unparsed> {
        hex(text)
            .map(|bytes| ShortHash(u32::from_be_bytes(bytes)))
            .ok_or_else(|| Unparsed::new("short hash", text))
    }
}

impl crate::Word for ShortHash {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| write!(f, "{:08x}", self.0))
    }
}
