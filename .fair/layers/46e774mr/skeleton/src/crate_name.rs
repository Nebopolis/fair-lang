//! A crate's name, as a manifest writes it and as Rust spells it.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use crate::{SavedWord, Unparsed};

/// A crate's name as a manifest, a path or the compiler writes it, compared, ordered and shown in Rust's spelling, each dash an underscore. Read by `FromStr` (an empty name does not read), saved as its Rust spelling.
#[derive(Clone, Debug, SavedWord)]
pub struct CrateName {
    written: Cow<'static, str>,
    rust: Cow<'static, str>,
}

impl CrateName {
    /// A name the program writes as a literal with no dash, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(name: &'static str) -> CrateName {
        todo!()
    }

    /// The name in Rust's spelling, as code names the crate.
    #[must_use]
    pub fn as_str(&self) -> &str {
        todo!()
    }

    /// The name as it was written, which a manifest matches a path dependency's key to.
    #[must_use]
    pub fn written(&self) -> &str {
        todo!()
    }

    /// Whether it is a crate of Rust's own library, which every Rust file may name with no manifest declaring it.
    #[must_use]
    pub fn own(&self) -> bool {
        todo!()
    }

    /// The crates of Rust's own library.
    pub fn own_library() -> impl Iterator<Item = CrateName> {
        todo!()
    }
}

/// The crates of Rust's own library.
const OWN_LIBRARY: [CrateName; 3] = [
    fair_base::fixed!(CrateName, "std"),
    fair_base::fixed!(CrateName, "core"),
    fair_base::fixed!(CrateName, "alloc"),
];

impl FromStr for CrateName {
    type Err = Unparsed;

    fn from_str(name: &str) -> Result<CrateName, Unparsed> {
        todo!()
    }
}

/// Equal, ordered and hashed by its Rust spelling.
impl PartialEq for CrateName {
    fn eq(&self, other: &CrateName) -> bool {
        todo!()
    }
}

impl Eq for CrateName {}

impl PartialOrd for CrateName {
    fn partial_cmp(&self, other: &CrateName) -> Option<Ordering> {
        todo!()
    }
}

impl Ord for CrateName {
    fn cmp(&self, other: &CrateName) -> Ordering {
        todo!()
    }
}

impl Hash for CrateName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        todo!()
    }
}

impl crate::Word for CrateName {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}
