//! What each name of a `.fair` design names. The files of std and of a
//! design, read into trees, are declared into symbols: one for each
//! declaration and each member that has a name. Scopes say where a name is
//! looked up, one resolver looks every name up, and what each name written
//! names is settled once per layer, over a lower layer's open fact only.
//! Layouts say what a record, an interface and an enum hold. The marks name
//! the roles std fills, and the language's own enums are declared from their
//! Rust variants.
//!
//! Its container is `DeclaredFiles`: std's is read from `StdFiles`, and a
//! design's stands on std's last names layer (`NamesGround`). The stages
//! above take it by value and ask it their questions.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

// The `Group`, `Role` and `OwnEnum` derives name this crate's items by its
// name.
extern crate self as fair_names;

pub mod codes;
pub mod cycle;
pub mod declare;
pub mod language;
pub mod layer;
pub mod layout;
pub mod marks;
pub mod path_at;
mod resolve;
pub mod scope;
pub mod standard;
pub mod symbols;

/// Unconstructible capability token required to mint or unwrap stage ids in
/// `fair-names`.
#[derive(Clone, Copy)]
pub struct NamesMint(());

impl NamesMint {
    pub(crate) const TOKEN: NamesMint = NamesMint(());
}
