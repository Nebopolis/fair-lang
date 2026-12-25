//! Integration tests for `fair-base` invariants, formal design rules, and regression fixes.

#![deny(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests fail loudly on invariant violations"
)]

use std::collections::BTreeSet;
use std::fmt;

use fair_base::{
    All as _, BranchName, BySeverity, Cell, CheckEnd, Cited, CitedText, Clock, Codes, CommitId,
    CommitOrigin, ConflictMarker, CrateName, CrateWords, Decimal, DeclaredCode, DesignFile,
    DesignPath, Digest, Digits, EditKind, Fails as _, Failure, FileChanges, FileWrites, Files as _,
    FilesWrite as _, FindingKind, KeyMint, MemoryFiles, ModelName, NameWord, NoVerdict, NodeKey,
    NodePath, ObjectId, OutOfRange, PathChange, PlainPath, Plainly, RepoDir, RepoPath, ReportKind,
    RowKey, SaidFailure, SavedText, SentWords, Severity, ShortHash, Sign, Speaker, StatedAt,
    StatedFinding, StatedSubject, TextFile, Tier, Twice, Unparsed, Versioned, Weight, Word as _,
    closest, distance, fixed,
};
use fair_form::{FileOf, Format as _, Json, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "alpha")]
enum AlphaCode {
    /// Fixed error code.
    #[codes(code = "one", severity = Error)]
    One,
    /// Fixed warning code.
    #[codes(code = "two", severity = Warning)]
    Two,
    /// Fixed note code.
    #[codes(code = "three", severity = Note)]
    Three,
    /// Fixed gap code.
    #[codes(code = "four", severity = Gap)]
    Four,
    /// Graded code.
    #[codes(code = "graded", graded)]
    Graded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "alpha")]
enum DupWordCode {
    /// Another code reusing the `alpha` word.
    #[codes(code = "other", severity = Note)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "beta")]
enum BetaCode {
    /// Distinct code family.
    #[codes(code = "one", severity = Warning)]
    One,
}

struct HasConflict(bool);

impl fair_form::Format for HasConflict {
    type Fault = fair_form::Fault;
    fn read(raw: fair_form::Raw<'_>) -> Result<Self, Self::Fault> {
        todo!()
    }
}

struct Multiline(&'static str);

impl fair_base::Word for Multiline {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "unit-testing KeyMint::seeded directly in fair-base's own test suite"
)]
fn key_mint_skips_taken_keys_and_hashes_round_trip() {
    todo!()
}

#[test]
fn decimal_accepts_i32_min_exponent_and_sign_matches_negation() {
    todo!()
}

#[test]
fn severity_weight_and_declared_code_rules() {
    todo!()
}

#[test]
fn failure_taxonomy_and_check_verdicts() {
    todo!()
}

#[test]
fn versioned_clock_and_copy_on_write_semantics() {
    todo!()
}

#[test]
fn identifiers_enums_edit_distance_and_oid() {
    todo!()
}

#[test]
fn a_refused_path_says_why_it_is_refused() {
    todo!()
}

#[test]
fn commit_origin_design_files_repo_dir_resolve_and_memory_files() {
    todo!()
}

#[test]
fn words_deserialize_normalizes_pieces_and_row_key_strips_newlines() {
    todo!()
}
