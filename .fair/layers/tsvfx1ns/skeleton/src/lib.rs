//! Std of the `.fair` language: every module's text, the core types' and
//! the library's, each a `.fair` text under `std/`. [`Std`] is std as
//! fair-lang reads it. Std fills each role kind the core reads with one of
//! its declarations, lists the functions whose values the run gives, and
//! computes the functions of its own enum and the core's `reach` and
//! `spell_wire`. The `deliver` module's text and its writer are here too:
//! [`DeliverModule`] is what the kinds in use write, and std is read with
//! it. A module, a role it fills or a function it gives is added here alone.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod deliver;
#[cfg(feature = "fixture")]
pub mod fixture;
mod natives;
mod read;
mod wire;

pub use deliver::{DeliverModule, KindRecord, ScopeRule};
pub use fair_extra::EXTRA_VERSION;
pub use natives::words;
pub use read::{Designed, Std};
pub use wire::wire_marks;
