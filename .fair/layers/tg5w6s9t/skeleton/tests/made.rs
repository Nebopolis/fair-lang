//! Lines a tool makes without text, added to a design, read back as the
//! nodes they declare, leave the design's own text as it was, and check
//! with no error.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{
    DesignFile, DesignHome, DesignPath, FolderPath, Name, NodePath, RepoDir, TextFile,
};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    BlockerKind, ConstLiteral, Declarations, Design, DesignText, EvidenceKind, FieldValue,
    MadeCall, MadeLine, MadeOp, MadeType, MadeValue, NodeName, PartKind, RowOutcome, Std, fixture,
};

fn design_text(text: &str) -> DesignText {
    todo!()
}

fn name(text: &str) -> Name {
    todo!()
}

fn path(words: &[&str]) -> NodePath {
    todo!()
}

fn named(words: &[&str]) -> MadeType {
    todo!()
}

fn design_path(text: &str) -> DesignPath {
    todo!()
}

#[test]
fn made_lines_read_back_as_their_nodes_after_the_held_text_and_check() {
    todo!()
}

#[test]
fn const_stated_evaluates_computed_constants() {
    todo!()
}

/// One line of each form the language makes for a tool.
fn lines(std: &Std) -> Vec<MadeLine> {
    todo!()
}

/// Interfaces with an include and ops.
fn interfaces() -> Vec<MadeLine> {
    todo!()
}

/// An effect that calls an effect, and calls it where it returns `ok`, with an
/// assumed rule beside it.
fn calling() -> Vec<MadeLine> {
    todo!()
}

#[test]
fn explain_and_step_findings_name_each_step() {
    todo!()
}

#[test]
fn explain_of_a_call_rule_shows_the_step_goal_undecided_and_not_holds() {
    todo!()
}

#[test]
fn a_rule_the_design_only_states_is_not_proved() {
    todo!()
}

fn std_loaded() -> Std {
    todo!()
}

#[test]
fn each_rule_has_an_outcome_and_one_nothing_is_asked_of_says_so() {
    todo!()
}

#[test]
fn a_machine_that_takes_events_names_their_type() {
    todo!()
}

#[test]
fn explain_and_profile_respect_limit_overrides_and_trace_halted_searches() {
    todo!()
}

#[test]
fn forall_send_is_undecided_naming_call_and_send_collection_checks_clean() {
    todo!()
}

#[test]
fn ledger_rows_expose_evidence_blocker_assumed_and_node() {
    todo!()
}
