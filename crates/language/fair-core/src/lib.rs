//! The questions the checks ask of a `.fair` design, as data: one small set
//! of term forms a prover outside the checker gives a meaning to once. The
//! interpretation says what each form of the language means; what is here
//! writes that down, so nothing is written for one rule or one design.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

pub mod question;
mod record;
pub mod smt;
mod write;

pub use record::{Place, Recorder};
