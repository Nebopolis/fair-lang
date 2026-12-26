//! Tests for `HeadedTarget` (unified file/folder docs deliverables), `FieldType::names()`,
//! `Design::covered_items` (item-level extraction decoupled from `.fair` sections), and
//! `Design::doc_diagrams` (state machines, type relations, and interaction flows).

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, Name, PartKey, RepoDir, RepoPath, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{
    Covering, Declarations, Design, DesignText, Extension, FieldType, HeadedPath, HeadedTarget,
    KindDecl, KindField, KindName, Kinds, LayerName, Notes, PartKind, Std,
};

static EXCLUDE: KindField = KindField {
    name: fair_base::fixed!(Name, "exclude"),
    ty: FieldType::names(),
    about: "design items excluded from this doc",
};

static INDEXES: KindField = KindField {
    name: fair_base::fixed!(Name, "indexes"),
    ty: FieldType::names(),
    about: "sibling doc deliverables indexed here",
};

static DOC_TARGET: KindDecl<HeadedTarget, Covering> = KindDecl {
    name: fair_base::fixed!(KindName, "page"),
    about: "a Markdown file or folder of Markdown files",
    fields: &[&EXCLUDE, &INDEXES],
    scope: Covering,
    form: HeadedTarget {
        extensions: &[fair_base::fixed!(Extension, "md")],
    },
    codes: &[],
};

fn doc_std() -> Std {
    todo!()
}

fn load_minted(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

#[test]
fn headed_target_accepts_markdown_files_and_folders_and_rejects_wrong_extensions() {
    todo!()
}

#[test]
fn names_field_resolves_exclude_and_indexes_and_covered_items_decouples_from_sections() {
    todo!()
}

#[test]
fn doc_diagrams_extracts_machines_type_relations_and_flows() {
    todo!()
}

#[test]
fn a_page_marks_what_rests_on_a_hole() {
    todo!()
}
