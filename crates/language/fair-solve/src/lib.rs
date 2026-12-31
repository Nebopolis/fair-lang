//! The solver of the `.fair` core. A question is one boolean tree that
//! batsat searches. An engine keeps its terms. A question lowers the terms
//! it is given and its goal into a tree of its own, and drops it with what
//! it stated and learnt. A leaf of the tree that a theory owns is opaque to
//! the search, and the theory says at every step whether the leaves the
//! search holds true and false can hold together: equality with
//! uninterpreted functions, whose constants (truths, the values of finite
//! sorts and chars) are distinct values, linear arithmetic over ints and
//! rationals by the simplex, and gaps between time points, whose cycles
//! that sum below 0 no values meet. A conflict comes with its proof, which is
//! checked against the leaves' own terms before the search takes it.
//!
//! Of a full assignment the theories hold consistent, the search reads a
//! model: a value for each variable, a table for each function, the
//! members of each set, the elements of each sequence and the entries of
//! each map. Where the question's terms do not all evaluate to true in it,
//! the theories state facts that rule it out, each an instance of one of
//! their schemas, the tree takes them, and the search runs again with what
//! it learnt: a branch on an int that has a fraction, a tie of the two
//! views that equality and another theory hold of a pair of terms under one
//! function, a fact of a set, a product at the value of a factor, that two
//! values of a data sort that agree are one, an element of a sequence at a
//! place, that two maps that agree are one, and that an application of a
//! function the caller computes has the value the caller computes at its
//! arguments' values, which the check computes again. A goal is refuted
//! only by a model that passed that evaluation. Every search has a budget
//! of work, and a question it does not answer within it is unknown with
//! the limit named.
//!
//! A data family is a data sort at each list of sorts put for its
//! parameters, so a law over the parameters reads it at the sorts of each
//! instance.
//!
//! The crate knows no syntax and no design type. A caller maps its own
//! variables onto keys and its own types onto sorts. A sort, a term and a
//! value are read through their methods: a caller asks its own questions
//! of them through those, never by their forms.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod answer;
mod arith;
mod axiom;
mod build;
mod computed;
mod contradicts;
mod data;
mod decimal;
mod difference;
mod engine;
mod equal;
mod extensional;
mod generations;
mod laws;
mod linear;
mod maps;
mod model;
mod narrow;
mod profile;
mod proof;
#[cfg(test)]
mod questions_tests;
mod read_off;
mod relevant;
mod search;
mod sequences;
mod sets;
mod simplex;
mod store;
mod termed;
mod theory;
mod waits;

pub use answer::{Answer, Defect, Error, NotBuilt, Unanswered, Unknown, WrongSort};
pub use build::{
    Builds, Closed, Computes, Diagram, SeqCounted, SetFiltered, Stated, TimeUnit, Universe,
};
pub use engine::{Asks, Engine, Question};
pub use model::Model;
pub use profile::{SearchStats, SearchTrace};
pub use read_off::{ReadAs, ReadsOf};
pub use store::data::Data;
pub use store::handle::{Narrow, Term};
pub use store::node::Unfolds;
pub use store::sort::{
    AnyS, AnySort, BoolS, Choice, Collection, Family, FinS, FinSort, FinValue, FnSym, IntS, MapS,
    MapSort, Number, Operand, RatS, SeqS, SeqSort, SetS, SetSort, Sort, SortTag, Sorted, Sx, TimeS,
};
pub use store::value::{DataValue, Opaque, Value};
pub use termed::{Keys, ReadsLetters, Rest, Termed};
pub use theory::DEFAULT_BUDGET;
