//! The language workspace's own base, below `fair-solve` and `fair-syntax`:
//! file ids, typed ids with their arena and the values noted beside one,
//! source spans, diagnostics with the [`Reported`] error a node holds,
//! compile-time [`ErrorCode`]s, table and versioned-form id maps, and exact
//! [`Rational`] arithmetic with [`NumError`]. It exports `Diagnosed`,
//! `MapParts`, and the language `Leaf` derive beside its own traits.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

// The derives name this crate's traits as `::fair_lang_base::...`, here too.
extern crate self as fair_lang_base;

#[cfg(test)]
mod base_tests;
mod diag;
mod error_code;
mod id;
mod noted;
mod num;
mod parts;
mod span;
mod walk;

pub use diag::{Diag, Diagnosed, Diags, Message, Reported};
pub use error_code::ErrorCode;
pub use fair_lang_derive::{Diagnosed, Leaf, MapParts};
pub use id::{Arena, FileId, Id};
pub use noted::Noted;
pub use num::{NumError, Rational, gcd, is_whole_decimal};
pub use parts::{Carried, Fixed, MapAll, MapParts, MapVar, Table};
pub use span::Span;
