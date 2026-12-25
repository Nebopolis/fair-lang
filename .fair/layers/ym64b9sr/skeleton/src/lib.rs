//! Deliverables: what a project ships, declared on the design's folders.
//!
//! A deliverable is a value of a record of the `deliver` module, which every
//! file sees without a `use`. It is a folder attribute, `via deliver.KIND {
//! ... }`, which covers its folder and each folder under it, less a folder
//! that declares one of the same kind; a covering kind's deliverable may
//! instead be a named value that names what it covers. The line that
//! declares it, the `via` line or the named value, is a node with its own
//! row in the ids table, and its key is the deliverable's identity, so what
//! is kept of it follows a rename of its folder.
//!
//! Each kind is one an output target declares: this crate holds the
//! language's part of a kind ([`KindDecl`], [`Kind`], [`Kinds`]), which
//! writes each kind's record into the `deliver` module `fair-std` holds,
//! each deliverable's scope resolved over the folder tree, and the
//! deliverables and checks a design declares ([`Deliverables`]), which
//! answer the facts the module's rules read. With the `fixture` feature,
//! `fixture` holds the language's own test kinds for its cases and tests,
//! which no shipped crate reads. It does no I/O.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// The checks a design declares, each with the deliverable it belongs to.
mod check;
/// The stage after modelling: a design's interpretation bound to its deliverables and selections.
mod delivered;
/// Every error fair-deliver returns.
mod error;
/// The `deliver` module's own fields its readers read, found when std loads.
mod fields;
#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
/// The kinds the targets in use declare, checked once, and the module they give.
mod kinds;
/// The names output targets give their kinds and layers.
mod plain;
/// Each deliverable's scope resolved over the folder tree, and the facts the rules read.
mod scope;
/// The type of a field a kind declares, sealed.
mod typed;
/// What a deliverable's field holds, sealed.
mod valued;
/// A finding's words: what they name, and the crate that states them.
mod words;

pub use check::{CheckName, DeclaredCheck, ReservedCheck, WrittenCheck};
pub use delivered::DeliveredDesign;
pub use error::Error;
pub use fields::{DeliverReads, declared};
pub(crate) use kinds::sealed::DeliverReach;
pub use kinds::{
    AnyDecl, CodeFolder, Covering, Form, Grouping, HeadedFile, HeadedPath, HeadedTarget, Kind,
    KindDecl, KindField, KindOf, Kinds, PlainFolder, Rule, deliver_module,
    deliver_module_with_unregistered, kind_record, words,
};
pub use plain::{Extension, KindName, LayerName};
pub use scope::UnreadDeliverable;
pub use scope::{
    Covered, DeclaredOn, DeliverLine, Deliverable, DeliverableOf, Deliverables, FailedLine,
    LeftOut, LeftOutCause, PartsOf, ReadDeliverable, Shipping, UnreadValue, WrittenDeliverable,
    left_out, read, reserved, resolve, unread,
};
pub use typed::FieldType;
pub use valued::FieldValue;
pub use words::{FindingCites, FindingWords};
