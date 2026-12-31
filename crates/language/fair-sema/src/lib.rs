//! What a `.fair` design means, read over what `fair-names`, `fair-types`,
//! `fair-terms` and `fair-elab` produce of it: the elaborated bodies and
//! forms, the call graph, flow lines, the model of its components, machines
//! and data flow, and the words of its places.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

// The `Role` derive's `find` names this crate's `Modelled` by its name.
extern crate self as fair_sema;

pub mod calls;
mod circles;
pub mod codes;
mod conditions;
pub mod elaborated;
pub mod flow;
pub mod form;
pub mod model;
mod names;
pub mod route;
pub mod std_items;
pub mod term;

#[cfg(test)]
mod tests;

/// A layer that has types: it hands out the table of its types, signatures,
/// records and relation, once, as fair-types' [`SignedFiles`].
pub(crate) trait HasTypes {
    /// The layer's types and the names under them.
    fn signed(&self) -> &fair_types::SignedFiles;
}
