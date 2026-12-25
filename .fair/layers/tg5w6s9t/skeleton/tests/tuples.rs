//! End-to-end tests for first-class tuples across the full `.fair` stack:
//! syntax/formatting round-trip, type checking & diagnostics, solver proofs
//! and counterexample refutation, `fair-interp` evaluation & vector synthesis,
//! and stdlib `split_once`/`zip`/`sets.entries`.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "integration tests fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath, FolderPath, Plainly, TextFile};
use fair_edit::TextOfDesign as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

fn load_design(entries: &[(&str, &str)]) -> Design {
    todo!()
}

fn check_codes(design: &Design) -> Vec<(String, String)> {
    todo!()
}

#[test]
fn tuples_prove_structural_laws_and_refute_false_claims() {
    todo!()
}

#[test]
fn tuple_type_errors_and_exhaustiveness_are_rejected() {
    todo!()
}

const TUPLE_ORACLE_SRC: &str = "\
# fair 1.0
use std.sets

pub fn swap(p: (int, text)) → (text, int) = (p.1, p.0)

pub fn nested_read(n: ((int, text), bool)) → (int, bool) = (n.0.0, n.1)

pub fn split_kv(raw: text) → (text, text)? = split_once(raw, \":\")

pub fn pair_up(xs: list[int], ys: list[text]) → list[(int, text)] = zip(xs, ys)

pub fn as_entries(m: map[text, int]) → set[(text, int)] = sets.entries(m)

pub rule r_tuple_roundtrip must then (
  ∀ p ∈ (int, text)
  · (
    match swap(p)
    | (@s, @n) → s = p.1 ∧ n = p.0 ∧ nested_read(((n, s), true)) = (n, true)
  )
)

pub rule r_split_zip_entries must then (
  split_kv(\"a:b\") = (\"a\", \"b\")
  ∧ split_kv(\"none\") = none
  ∧ pair_up([1, 2], [\"x\", \"y\", \"z\"]) = [(1, \"x\"), (2, \"y\")]
  ∧ as_entries({ \"k\": 7 }) = { (\"k\", 7) }
)
";

#[test]
fn tuple_vectors_round_trip() {
    todo!()
}
