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
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    let files: BTreeMap<DesignFile, DesignText> = entries
        .iter()
        .map(|(path, text)| {
            let dp: DesignPath = path.parse().expect("design path");
            let dt = DesignText::read_bytes(text.as_bytes()).expect("design text");
            (DesignFile::fair(dp), dt)
        })
        .collect();
    Design::load(&std, files.into_iter().collect())
}

fn check_codes(design: &Design) -> Vec<(String, String)> {
    let target = match design.keyed_whole(None) {
        Ok(Some(minted)) => minted,
        Ok(None) | Err(_) => design.clone(),
    };
    let checked = target.check(None, Vec::new());
    checked
        .findings()
        .iter()
        .map(|f| (f.key().code.to_string(), Plainly(f.text()).to_string()))
        .collect()
}

#[test]
fn tuples_prove_structural_laws_and_refute_false_claims() {
    let valid = "\
# fair 1.0
use std.sets

pub fn swap[A, B](p: (A, B)) → (B, A) = (p.1, p.0)

pub fn nested_first(n: ((int, text), bool)) → int = n.0.0

pub fn unwrap_pair(opt: (int, text)?) → int = (
  match opt
  | (@a, _) → a
  | none → 0
)

pub const sample_pair: (text, text) = (\"k\", \"v\")

pub fn split_kv(raw: text) → (text, text)? = split_once(raw, \"=\")

pub fn pair_up(xs: list[int], ys: list[text]) → list[(int, text)] = zip(xs, ys)

pub fn map_entries(m: map[text, int]) → set[(text, int)] = sets.entries(m)

pub rule r_eta must then ∀ p ∈ (int, text) · (p.0, p.1) = p

pub rule r_swap_involution must then ∀ p ∈ (int, text) · swap(swap(p)) = p

pub rule r_injective must then ∀ a, b ∈ (int, int) · a = b ⇔ a.0 = b.0 ∧ a.1 = b.1

pub rule r_nested_proj must then ∀ n ∈ ((int, text), bool) · n.0.0 = (match n | ((@x, _), _) → x)

pub rule r_refined_elem must then ∀ p ∈ ((int where self ≥ 0), text) · p.0 ≥ 0

pub rule r_opt_tuple_match must then (
  ∀ x ∈ int · ∀ s ∈ text · unwrap_pair((x, s)) = x ∧ unwrap_pair(none) = 0
)

pub rule r_stdlib_tuple_ops must then (
  split_kv(sample_pair.0 ++ \"=\" ++ sample_pair.1) = sample_pair
  ∧ split_kv(sample_pair.0) = none
  ∧ pair_up([1, 2, 3], [sample_pair.0, sample_pair.1]) = [(1, sample_pair.0), (2, sample_pair.1)]
  ∧ map_entries({ sample_pair.0: 1, sample_pair.1: 2 }) = { (sample_pair.0, 1), (sample_pair.1, 2) }
)
";
    let design = load_design(&[("project.fair", valid)]);
    let findings = check_codes(&design);
    assert!(
        findings.is_empty(),
        "valid tuple design must check clean: {findings:?}"
    );

    // Formatting must be idempotent on tuple types, literals, .0.1 projections, and patterns.
    let fmt1 = design.fmt(None).expect("fmt pass 1");
    let proj_file = TextFile::Fair("project.fair".parse::<DesignPath>().expect("path"));
    let formatted_src = fmt1
        .files()
        .get(&proj_file)
        .and_then(Option::as_ref)
        .map_or(valid, |text| text.text());
    let once = load_design(&[("project.fair", formatted_src)]);
    let fmt2 = once.fmt(None).expect("fmt pass 2");
    assert!(
        fmt2.files().get(&proj_file).is_none(),
        "second fmt pass must be idempotent on tuple syntax"
    );

    // False law: equal first components do NOT imply equal tuples.
    let invalid = "\
# fair 1.0
rule r_false_tuple_eq must then ∀ a, b ∈ (int, int) · a.0 = b.0 ⇒ a = b
";
    let bad = load_design(&[("project.fair", invalid)]);
    let bad_findings = check_codes(&bad);
    assert!(
        bad_findings.iter().any(|(code, _)| code == "steps.breaks"),
        "false tuple equality claim must be refuted with steps.breaks: {bad_findings:?}"
    );
    assert!(
        !bad_findings
            .iter()
            .any(|(code, _)| code == "steps.undecided"),
        "false tuple equality must not be undecided: {bad_findings:?}"
    );
}

#[test]
fn tuple_type_errors_and_exhaustiveness_are_rejected() {
    let oob = "\
# fair 1.0
fn bad(p: (int, text)) → int = p.2
";
    let oob_findings = check_codes(&load_design(&[("project.fair", oob)]));
    assert!(
        oob_findings
            .iter()
            .any(|(code, msg)| code == "types.field" && msg.contains("out of bounds")),
        "out-of-bounds tuple index must fail with types.field: {oob_findings:?}"
    );

    let on_opt = "\
# fair 1.0
fn bad(p: (int, text)?) → int = p.0
";
    let on_opt_findings = check_codes(&load_design(&[("project.fair", on_opt)]));
    assert!(
        on_opt_findings
            .iter()
            .any(|(code, msg)| code == "types.field" && msg.contains("optional")),
        "tuple index on optional tuple must fail with types.field: {on_opt_findings:?}"
    );

    let non_tuple = "\
# fair 1.0
fn bad(x: int) → int = x.0
";
    let non_tuple_findings = check_codes(&load_design(&[("project.fair", non_tuple)]));
    assert!(
        non_tuple_findings
            .iter()
            .any(|(code, _)| code == "types.field"),
        "tuple index on non-tuple must fail with types.field: {non_tuple_findings:?}"
    );

    let wrong_arity = "\
# fair 1.0
fn bad(p: (int, text)) → int = match p | (@a, _, _) → a | _ → 0
";
    let arity_findings = check_codes(&load_design(&[("project.fair", wrong_arity)]));
    assert!(
        !arity_findings.is_empty(),
        "tuple pattern with wrong arity must produce a type error"
    );

    let non_exhaustive = "\
# fair 1.0
fn bad(p: (bool, bool)) → int = match p | (true, true) → 1 | (false, _) → 0
";
    let exhaust_findings = check_codes(&load_design(&[("project.fair", non_exhaustive)]));
    assert!(
        exhaust_findings
            .iter()
            .any(|(code, msg)| code == "matches.uncovered" && msg.contains("(true, false)")),
        "non-exhaustive tuple match must fail with matches.uncovered naming (true, false): {exhaust_findings:?}"
    );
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
    let design = load_design(&[("project.fair", TUPLE_ORACLE_SRC)]);
    let design = design
        .keyed_whole(None)
        .expect("keyed_whole")
        .unwrap_or(design);

    let vectors = design.synthesize_vectors();
    for expected_fn in ["swap", "nested_read", "split_kv"] {
        assert!(
            vectors.iter().any(|v| v.call.node.ends_with(expected_fn)),
            "expected synthesized vectors for `{expected_fn}`, got {vectors:?}"
        );
    }
    let exprs: Vec<&str> = vectors.iter().map(|v| v.call.expr.as_str()).collect();
    let results = design.eval_exprs_in(&FolderPath::top(), &[], &exprs);
    for (vec_item, actual) in vectors.iter().zip(results) {
        let rendered = actual.expect("vector expression must evaluate cleanly");
        assert_eq!(
            rendered, vec_item.expected,
            "vector {} expression `{}` mismatch",
            vec_item.call.id, vec_item.call.expr
        );
    }
}
