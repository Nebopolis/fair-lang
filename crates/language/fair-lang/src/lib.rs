//! The compact `.fair` language: read, format, check, edit and view designs.
//!
//! This crate does no I/O, starts no process and reads no code. A caller
//! reads files and passes their text. [`Std`] is the language and std, read
//! once over the [`Declarations`] of the crates above it: the [`Kinds`] of
//! deliverable the output targets in use declare, and the codes declared
//! beside the table's. With the `fixture` feature, `fixture` holds the
//! language's own test kinds for its tests and cases. A [`Design`] is the `.fair` files under the design folder with the ids
//! table, read over it: each node keyed by the table, its parts, what
//! changed from another design, its holds and accepts, its check, its
//! edits, the [`Deliverables`] it declares with their scopes and checks,
//! and the views, with what a caller knows beside the design added through
//! [`Notes`].
//!
//! Every language check is `fair-check`'s, the deliverables' check is
//! `fair-deliver`'s, and what following the ids table finds is `fair-edit`'s;
//! this crate joins them, keys each finding, and applies the accepts. A caller
//! above it states a finding of a code it declares as a
//! [`fair_base::StatedFinding`], which the design's check places and checks against
//! its declarations, and never one of the language's. Every error it
//! returns is an [`Error`]. It re-exports each type of the language's own
//! crates that its signatures name; a caller names the foundation's from
//! `fair-base`.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![forbid(unsafe_code)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// The design tool's reads of a design alone, and the views.
mod ask;
/// A design without the names, comments and texts of its writer.
mod blind;
/// What a design's check finds and leaves open, each keyed by what it is about.
mod checked;
/// Sound semantic comparison of two designs' findings.
mod compare;
/// The values a design declares of a record, each read once.
mod declares;
/// The deliverables a design declares, read over the kinds.
mod delivered;
/// A design: its files read into trees over std, which answer questions.
mod design;
/// Structured item-level and diagram views for documentation targets.
mod docs;
/// The design tool's edits of a design.
mod edit;
/// Every error the crate returns.
mod error;
/// The core's check as the crate's values, each placed in its design.
mod found;
/// What names a goal of a design's check in each change of the design.
mod goals;
/// What a design rests on in the projects it imports.
mod imported;
/// Holding a step a trace records against the machine it is of.
mod judge;
/// What one check of a design showed, for the next to start from.
mod kept;
/// The language and std, read once over what the crates above declare.
mod language;
/// A design as one value for a program that shows it.
mod map;
/// Whether a folder given as a design folder holds a design to read.
mod no_design;
/// What a caller adds to a view from what it knows beside the design.
mod notes;
/// Each statement a design makes, and each of its machines as plain data.
mod obligations;
/// What kind of not-knowing an open item is.
mod open;
/// What a small change of each line of a design meets.
mod poke;
/// Concrete expressions elaborated in a folder's scope, through a copy of the design.
mod probes;
/// Text formatting for prover performance profile reports.
mod profile;
/// What a statement's terms reach of the code a scope must carry.
mod reach;
/// What a read of the design tool is asked over.
mod region;
/// Calls a reader of a design's questions is held to, with what evaluation gives.
mod same;
mod samples;
/// Reading the `[imports]` table of `meta/settings.toml`.
mod settings;
/// Each statement of a scope's set with what it names and its class.
mod sorted;
/// Deterministic read-only derived `surface` projection of a design.
mod surface;
/// A part of std's language reference.
mod topics;
/// What a node rests on, traced through what it reads.
mod trace;
/// Why the language takes none of the design text a writer wrote.
mod untaken;
mod uses;
/// Deterministic concrete verification vector synthesis from `.fair` declarations.
mod vectors;
/// What a design shows its readers beyond its parts.
mod views;
/// A design read from its entrypoints down, one layer at a time.
mod walk;
/// Where a reader finds what a check says.
mod wherein;

pub(crate) use ask::StdModule;
pub use ask::{Exports, Listed, NodeAt, NodeVia, Query, ReadAnswer, ScopeHygiene, Scoped, View};
pub use blind::{BlindName, Blinded};
pub use region::Region;
pub use topics::{Topic, TopicWord};

pub use checked::FindingKey;
pub(crate) use checked::FindingPlace;
pub use checked::Ledger;
pub use checked::LedgerRow;
pub(crate) use checked::Offset;
pub use checked::OpenItem;
pub(crate) use checked::Spanned;
pub(crate) use checked::SubjectKey;
pub(crate) use checked::Unkeyed;
pub use checked::{Checked, Finding};
pub use fair_check::{Became, CheckPart, EachBelow, NoSuchPart, ProverLimits, RowOutcome};
pub use fair_prove::{BlockerKind, EvidenceKind};
pub use kept::{KeepsChecks, Shown, TextSums};
pub use map::DesignMap;
pub use open::OpenKind;
pub use poke::{Met, Poked, Pokes, Poking};
pub use same::{SameNode, Sameness};
pub use walk::Walk;
pub use wherein::Whereabouts;

#[cfg(feature = "fixture")]
pub use compare::ComparePath;
pub use design::{ConstLiteral, ConstStated, Design};
pub use docs::{DocConst, DocDiagrams, DocFlowEdge, DocItem, DocMachine, DocTypeRelation};
pub use edit::{
    Bringing, Brought, Compared, DesignChange, Edit, EditReach, EditSummary, Taken, WrittenText,
};
pub use error::Error;
#[cfg(feature = "fixture")]
pub use fair_deliver::fixture;
pub use fair_deliver::{
    AnyDecl, CheckName, CodeFolder, Covered, Covering, DeclaredCheck, Deliverable, DeliverableOf,
    Deliverables, Error as KindError, Extension, FieldType, FieldValue, FindingCites, FindingWords,
    Form, Grouping, HeadedFile, HeadedPath, HeadedTarget, Kind, KindDecl, KindField, KindName,
    KindOf, Kinds, LayerName, PlainFolder, Rule,
};
pub use fair_names::codes::CheckCode;
pub use fair_sema::model::fixed::{Unfixed, Unknown};
pub use fair_std::wire_marks;
pub use imported::{Libraries, MountedLibrary};
pub use settings::{
    ImportError, ImportFile, ImportSpec, ImportsFile, ImportsSection, ImportsTable,
    project_version, read_imports,
};
pub use untaken::Untaken;

pub(crate) use fair_edit::Labelled;
pub use fair_edit::{
    ChangeLine, Described, DesignFiles, DesignText, DoubtedTarget, EditRequest, IdsMeeting,
    IdsMerged, IdsMet, IdsTable, IdsUnread, NodeLabel, NodeName, NodePart, Part, Presence, Rebound,
    Unbrought,
};
pub use fair_syntax::{DeclSurface, LanguageVersion, PartKind, part_kind};

pub use fair_syntax::{MadeCall, MadeLine, MadeOp, MadeSlot, MadeType, MadeValue, MadeVia};

pub use judge::{
    Judge, Judged, RunFound, RunStep, Runs, StepFit, StepGap, StepRecord, Written, WrongValue,
    goes_by,
};
pub use language::StdModuleNames;
pub use language::{Declarations, ReferencePart, Std};
pub use no_design::NoDesign;
pub use notes::{Notes, Section};
pub use obligations::inventory::RuleInventory;
pub use obligations::{
    DerivedNegative, DerivedObligation, DerivedRestriction, DesignAudit, MachineSpec,
    MachineTransition, Obligation, ObligationDischarge, ObligationKind, ObligationStatus,
    StateNodes,
};
pub use sorted::{Class, Named, Sorted, Standing};
pub use trace::{Traced, TracedStep};
pub use vectors::{CandidateCall, DesignRatio, FixedValue, SynthesizedVector, ValueForm};
pub use views::ReviewBrief;

pub(crate) use fair_edit::{DesignParts, Formatted, Sheet};
pub(crate) use fair_sema::model::Modelled;
