//! The checks of the `.fair` core. A check reads a design's model through a
//! bound that names what it may read, and writes findings of its own kind
//! or goals for fair-prove's prover. Every goal gets one row in the ledger,
//! and the ledger renders the rows as findings and open items. A finding is
//! held under its code, its node and what within the node it is about, and
//! its sentence is made from its typed parts when it is shown. A row
//! answers what became of its goal typed, in [`Became`]. Every check of the
//! language is here: the prose a node owes is one of the suite's, and
//! [`interfaces`] checks a design's folders against a base design's.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod any_size;
mod asking;
mod at;
mod attrs;
mod awaiting;
mod check;
mod codes;
mod compose;
mod cost;
mod deliver;
mod finding;
mod flows;
mod functions;
mod interfaces;
mod items;
mod journeys;
mod layer;
mod ledger;
mod levels;
mod load;
mod machines;
mod model;
mod oblige;
mod owed;
mod refinement;
mod routines;
mod run;
mod shapes;
mod skipped;
mod steps;
mod suite;
mod surface;
mod unread;
mod views;
mod within;
mod world;

#[cfg(test)]
mod tests;

pub use asking::{AskedGoal, Asking, goals};
pub use at::PlacesOf;
pub use awaiting::Awaits;
pub use check::{
    HoldsDelivered, HoldsModel, ModelCheck, ModelFindings, ShownFinding, ShownOpen, ShownRow,
};
pub use codes::{KINDS, is_proved_code};
pub use cost::{Breach, CommandCost, CostGrade, Regime, Weighed};
pub use fair_prove::{GoalProfile, ProverLimits};
pub use interfaces::Interfaces;
pub use interfaces::{Paired, interfaces};
pub use items::{declared, words};
pub use ledger::{Became, HeldBy, RowOutcome};
pub use run::{
    EachBelow, GoalSelection, ImpactSelection, check, check_profiled, check_with_limits, costs,
    findings_selected, one_by_one, staged,
};
pub use shapes::RuleShape;
pub use within::Subject;
