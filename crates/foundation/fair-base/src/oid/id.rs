//! An object's id, which the crate's root alone names.

use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

use crate::read::hex;
use crate::{Parts, SavedWord, Unparsed};

use super::{Blob, Commit, DIGEST, Object, ObjectKind, Tree};

/// A kind of git object an id may name.
pub trait IdKind {
    /// The kind its ids name, or `None` for an id of any kind.
    const KIND: Option<ObjectKind>;
}

/// The id of one git object of the kind `K`: a whole SHA-1 digest, so two
/// ids of one object are equal.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, SavedWord)]
pub struct Oid<K> {
    digits: [u8; DIGEST],
    kind: PhantomData<K>,
}

/// A commit's id.
pub type CommitId = Oid<Commit>;
/// A tree's id.
pub type TreeId = Oid<Tree>;
/// A blob's id.
pub type BlobId = Oid<Blob>;
/// The id of an object of any kind.
pub type ObjectId = Oid<Object>;

/// The id `text` spells, its 40 lower-case hex digits read through the one
/// hex reader.
impl<K> FromStr for Oid<K> {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<Self, Unparsed> {
        hex(text)
            .map(Oid::from_bytes)
            .ok_or_else(|| Unparsed::new("git object id", text))
    }
}

/// An id git prints, which a reader reads with `Spelt` or `OneLine`.
impl<K> fair_form::Spells for Oid<K> {}

impl<K> Oid<K> {
    /// The id whose digest is `digits`.
    #[must_use]
    pub fn from_bytes(digits: [u8; DIGEST]) -> Self {
        Oid {
            digits,
            kind: PhantomData,
        }
    }

    /// Its digest's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; DIGEST] {
        &self.digits
    }

    /// The object it names, whatever its kind.
    #[must_use]
    pub fn object(&self) -> ObjectId {
        Oid::from_bytes(self.digits)
    }
}

/// Bytes shown as their lower-case hex digits.
struct Hex<'a>(&'a [u8]);

impl fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// An id's word is its whole hex digits.
impl<K> crate::Word for Oid<K> {
    fn word(&self) -> impl fmt::Display + '_ {
        Hex(&self.digits)
    }
}

impl<K> fmt::Debug for Oid<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Oid({self})")
    }
}

/// Every id is an object a value names, which the walk of what a caller
/// holds from gc gives.
impl<K> Parts<ObjectId> for Oid<K> {
    fn parts(&self, each: &mut dyn FnMut(ObjectId)) {
        each(self.object());
    }
}
