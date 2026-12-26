//! End-to-end verification of `Design::synthesize_vectors` + `Design::eval_exprs_in`
//! and `Design::minted` (`design fmt`) for non-empty map literals, sets, and deep nested records.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

fn load_std() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn load_design(std: &Std, files: &[(&str, &str)]) -> Design {
    let entries = files.iter().map(|(path, text)| {
        let p = path.parse::<DesignPath>().expect("design path");
        let t = DesignText::read_bytes(text.as_bytes()).expect("design text");
        (DesignFile::fair(p), t)
    });
    let unkeyed = Design::load(std, entries.collect());
    let minted = unkeyed.minted(None).expect("design formats cleanly");
    let fair = (unkeyed.files().texts().iter())
        .filter(|(file, _)| file.as_fair().is_some())
        .map(|(file, text)| (DesignFile::from(file.clone()), text.clone()));
    let ids =
        (minted.files().get(&TextFile::Ids).cloned().flatten()).map(|ids| (DesignFile::IDS, ids));
    Design::load(std, fair.chain(ids).collect())
}

#[test]
fn design_fmt_idempotently_formats_map_literals_and_vectors_round_trip_via_eval_exprs_in() {
    let std = load_std();
    let files = [
        (
            "shared/types.fair",
            "# fair\n\
             pub type NodeKey = text where length(self) = 8\n\
             pub record FileAt { deliverable: NodeKey, path: (text where self ≠ \"\") }\n",
        ),
        (
            "ties/ties.fair",
            "# fair\n\
             use std.sets\n\
             use shared { FileAt, NodeKey }\n\
             pub type NonEmpty = text where self ≠ \"\"\n\
             pub enum Role = carries | tests\n\
             pub record CodeAt { file: FileAt, item: NonEmpty? }\n\
             pub enum LinkShape = code { role: Role, at: CodeAt } | no_code\n\
             pub record Link { inner: LinkShape }\n\
             pub record Row { node: NodeKey, file: FileAt, link: Link }\n\
             pub record Table { rows: map[NodeKey, Row] }\n\
             pub const sample_map: map[text, int] = {\"a\":1,\"b\":2}\n\
             pub fn merge_tables(base: Table, ours: Table, theirs: Table) → list[int] = [\n  \
               length(sets.keys(base.rows)),\n  \
               length(sets.keys(ours.rows)),\n  \
               length(sets.keys(theirs.rows)),\n  \
               length(sets.keys(ours.rows) ∩ sets.keys(theirs.rows))\n\
             ]\n",
        ),
    ];

    let design = load_design(&std, &files);
    // Verify design fmt formats map literals canonically and is idempotent on the second pass.
    let fmt_once = design.fmt(None).expect("first fmt pass");
    let ties_path = TextFile::Fair("ties/ties.fair".parse::<DesignPath>().expect("path"));
    let once_text = fmt_once
        .files()
        .get(&ties_path)
        .and_then(Option::as_ref)
        .expect("ties.fair reformatted on first pass");
    assert!(
        once_text
            .text()
            .contains("pub const sample_map: map[text, int] = { \"a\": 1, \"b\": 2 }"),
        "formatted file must produce canonical map literal:\n{}",
        once_text.text()
    );
    let formatted_design = load_design(&std, &[files[0], ("ties/ties.fair", once_text.text())]);
    let fmt_twice = formatted_design.fmt(None).expect("second fmt pass");
    assert!(
        fmt_twice.files().get(&ties_path).is_none(),
        "second fmt pass must be idempotent for canonical map literal"
    );

    let vectors = formatted_design.synthesize_vectors();
    let merge_vecs: Vec<_> = vectors
        .iter()
        .filter(|v| v.call.node == "ties.merge_tables")
        .collect();
    assert!(
        merge_vecs.len() >= 4,
        "expected >= 4 covering vectors for cross-folder nested Table merge, got {}: {merge_vecs:#?}",
        merge_vecs.len()
    );
    assert!(
        merge_vecs
            .iter()
            .any(|v| v.call.uses.iter().any(|u| u.contains("use shared"))),
        "cross-folder record args must emit required `use shared {{ ... }}` import: {merge_vecs:#?}"
    );

    // Round-trip EVERY emitted vector through Design::eval_exprs_in (exact verify-target path).
    for v in &vectors {
        let results =
            formatted_design.eval_exprs_in(&v.call.folder, &v.call.uses, &[v.call.expr.as_str()]);
        let actual = results
            .into_iter()
            .next()
            .expect("one result")
            .unwrap_or_else(|err| {
                panic!(
                    "eval_exprs_in failed for {} (`{}`): {err}",
                    v.call.id, v.call.expr
                )
            });
        assert_eq!(
            actual, v.expected,
            "round-trip eval_exprs_in mismatch for {} (`{}`)",
            v.call.id, v.call.expr
        );
    }
}

#[test]
fn inherent_op_vectors_round_trip_cross_folder_via_eval_exprs_in() {
    let std = load_std();
    let files = [
        (
            "shared/types.fair",
            "# fair\n\
             pub type NodeKey = text where length(self) = 8\n\
             pub record FileAt { deliverable: NodeKey, path: (text where self ≠ \"\") }\n",
        ),
        (
            "ties/ties.fair",
            r#"# fair
use std.sets
use shared { FileAt, NodeKey }
pub type NonEmpty = text where self ≠ ""
pub enum Role = carries | tests
  pub op weight(self) → int
    | carries → 1
    | tests → 2
pub record CodeAt { file: FileAt, item: NonEmpty? }
pub enum LinkShape = code { role: Role, at: CodeAt } | no_code
pub record Link { inner: LinkShape }
pub record Row { node: NodeKey, file: FileAt, link: Link }
pub record Table { rows: map[NodeKey, Row] }
  pub op empty() → Table = Table { rows = {} }
  pub op merged(self, ours: Table, theirs: Table) → list[int] = [
    length(sets.keys(self.rows)),
    length(sets.keys(ours.rows)),
    length(sets.keys(theirs.rows)),
    length(sets.keys(ours.rows) ∩ sets.keys(theirs.rows))
  ]
"#,
        ),
    ];

    let design = load_design(&std, &files);
    let vectors = design.synthesize_vectors();

    let empty_vecs: Vec<_> = vectors
        .iter()
        .filter(|v| v.call.node == "ties.Table.empty")
        .collect();
    assert_eq!(
        empty_vecs.len(),
        1,
        "expected 1 vector for ties.Table.empty"
    );
    assert_eq!(empty_vecs[0].call.expr, "Table.empty()");
    assert!(
        empty_vecs[0].call.key.is_some(),
        "minted design must populate stable NodeKey on inherent op vector"
    );

    let merge_vecs: Vec<_> = vectors
        .iter()
        .filter(|v| v.call.node == "ties.Table.merged")
        .collect();
    assert!(
        merge_vecs.len() >= 4,
        "expected >= 4 covering vectors for ties.Table.merged, got {}: {merge_vecs:#?}",
        merge_vecs.len()
    );
    assert!(
        merge_vecs
            .iter()
            .any(|v| v.call.uses.iter().any(|u| u.contains("use shared"))),
        "cross-folder nested args in inherent op must emit `use shared {{ ... }}`: {merge_vecs:#?}"
    );

    let role_vecs: Vec<_> = vectors
        .iter()
        .filter(|v| v.call.node == "ties.Role.weight")
        .collect();
    assert_eq!(
        role_vecs.len(),
        2,
        "expected 2 covering vectors for ties.Role.weight: {role_vecs:#?}"
    );

    // Round-trip EVERY emitted vector through Design::eval_exprs_in (exact verify-target path).
    for v in &vectors {
        let results = design.eval_exprs_in(&v.call.folder, &v.call.uses, &[v.call.expr.as_str()]);
        let actual = results
            .into_iter()
            .next()
            .expect("one result")
            .unwrap_or_else(|err| {
                panic!(
                    "eval_exprs_in failed for {} (`{}`): {err}",
                    v.call.id, v.call.expr
                )
            });
        assert_eq!(
            actual, v.expected,
            "round-trip eval_exprs_in mismatch for {} (`{}`)",
            v.call.id, v.call.expr
        );
    }
}

#[test]
fn a_vector_is_named_by_its_node_and_the_hash_of_its_call() {
    let std = load_std();
    let design = load_design(
        &std,
        &[(
            "a/a.fair",
            "# fair\npub fn grade(n: int) → int = match n > 10 | true → 2 | false → 1\n",
        )],
    );
    let vectors = design.synthesize_vectors();
    assert!(!vectors.is_empty(), "grade has vectors");
    for v in &vectors {
        let hash = fair_base::ShortHash::of(v.call.expr.as_bytes());
        assert_eq!(v.call.id, format!("{}#{hash}", v.call.node), "{v:?}");
    }
}
