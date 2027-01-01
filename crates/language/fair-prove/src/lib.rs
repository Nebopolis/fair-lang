//! Goals in, verdicts out. A [`Goal`] is what a check asks to be shown of
//! a design's model. The [`Prover`] decides it by fair-interp's interpretation of
//! the design, run as the solver's domain, and gives a [`Decided`].

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod asked;
mod goal;
mod lower;
mod profile;
mod progress;
mod prover;
mod small;
mod timeline;
mod verdict;

pub use asked::{Asks, AtState, Case, Followed, Part, Question, Reach, Stated, follow};
pub use goal::{
    Answers, CanGive, CanTake, CaseTaken, Describes, Disjoint, EndWithin, Ends, ForInputs, Goal,
    Holds, Instances, Keeps, KeepsAlone, KeepsEnd, Leaves, LeftWithin, Meets, Narrows,
    OverDeclared, OverModel, PairCovered, Posed, Reached, Starts, StillMeets, Taken,
};
pub use profile::{AttemptProfile, GoalProfile, SearchStats, SizeProfile};
pub use prover::{MayBe, Prover, ProverLimits, Shows};
pub use verdict::{BlockerKind, Decided, Decision, EvidenceKind, ModelBindings, Ruling};
