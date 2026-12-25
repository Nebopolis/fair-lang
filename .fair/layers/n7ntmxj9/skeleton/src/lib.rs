//! The one interpretation and concrete evaluation of `.fair` core terms over
//! a domain: sessions, the natives contract, `Interpreted`, `Eval`, `ReadBack`
//! and declared-range evaluation.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

pub mod cost;
pub(crate) mod env;
pub mod eval;
pub mod growth;
pub mod interp;
pub mod library;
pub mod limit;
pub(crate) mod moment;
pub mod range;
pub mod vectors;
