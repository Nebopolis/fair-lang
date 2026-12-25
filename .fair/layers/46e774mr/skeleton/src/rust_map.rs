//! Rust's standard map types shared by the code reader and the language.

/// A standard Rust map, by its type name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, crate::Variants)]
#[variants(spelled(what = "Rust map type"))]
pub enum RustMap {
    /// An ordered map.
    #[variants(name = "BTreeMap")]
    BTree,
    /// A hash table.
    #[variants(name = "HashMap")]
    Hash,
}
