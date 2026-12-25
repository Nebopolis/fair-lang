//! End-to-end verification of `Design::synthesize_vectors` + `Design::eval_exprs_in`
//! and `Design::minted` (`design fmt`) for non-empty map literals, sets, and deep nested records.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

fn load_std() -> Std {
    todo!()
}

fn load_design(std: &Std, files: &[(&str, &str)]) -> Design {
    todo!()
}

#[test]
fn design_fmt_idempotently_formats_map_literals_and_vectors_round_trip_via_eval_exprs_in() {
    todo!()
}

#[test]
fn inherent_op_vectors_round_trip_cross_folder_via_eval_exprs_in() {
    todo!()
}

#[test]
fn a_vector_is_named_by_its_node_and_the_hash_of_its_call() {
    todo!()
}
