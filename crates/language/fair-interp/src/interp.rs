//! One interpretation of core terms over a domain. The interpreter states each
//! form's meaning once, through the traits of [`theory`]; a domain, the
//! evaluator or the solver, implements them. The session,
//! [`session::Interpreting`], holds what the interpreter keeps of one goal: one sort
//! per type, one value per const and declared value, one value per place
//! and moment, the calls a step makes and the laws given, so a domain is
//! never handed a key.

mod atom;
mod atoms;
mod binders;
mod calls;
pub mod case;
mod compared;
pub mod courses;
pub(crate) mod ends;
pub(crate) mod evaluate;
mod fold;
mod forms;
mod gave;
mod given;
pub mod handles;
pub mod interpreted;
mod kin;
pub(crate) mod laws;
pub mod machine;
mod outcome;
mod parts;
mod picks;
mod plan;
mod precondition;
pub mod readback;
pub mod recorded;
mod said;
pub mod session;
mod sorts;
mod step;
mod suits;
pub mod theory;
pub mod trial;
pub(crate) mod truths;
mod tuples;
mod turns;
