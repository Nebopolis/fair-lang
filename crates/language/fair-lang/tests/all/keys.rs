//! The keys the new core gives a design's nodes: minted by fmt into the
//! ids table, and kept across a rename and an edit.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, NodeKey, RepoPath, TextFile, Word as _};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, NodeName, Notes, Part, PartKind, Query, Std, Taken,
    WrittenText, fixture,
};

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

/// Std loaded over the language's test kinds.
fn loaded() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

const JOBS: &str = "# fair\nrecord job { key: int, state: text }\nenum ev = go | stop\nmachine life over job.state on ev initial idle\n  idle on go\n    | key > 0 → busy\n    | else → stay\n  busy on stop → idle\n";

fn load(std: &Std, text: &str, ids: Option<DesignText>) -> Design {
    load_at(std, "jobs/x.fair", text, ids)
}

fn load_at(std: &Std, path: &str, text: &str, ids: Option<DesignText>) -> Design {
    let path = path.parse::<DesignPath>().expect("a design path");
    let fair = (DesignFile::fair(path), design_text(text));
    let ids = ids.map(|ids| (DesignFile::IDS, ids));
    Design::load(std, std::iter::once(fair).chain(ids).collect())
}

#[test]
fn a_folder_named_as_a_key_keeps_its_rows() {
    // `packages` is eight letters of a key's alphabet.
    let std = loaded();
    let ids = minted(&load_at(&std, "packages/x.fair", JOBS, None));
    let keyed = load_at(&std, "packages/x.fair", JOBS, ids);
    assert!(keyed.fmt(None).expect("it formats").is_empty());
    let checked = keyed.check(Vec::new());
    let codes = checked.findings().iter().map(|one| one.key().code);
    assert_eq!(
        codes
            .filter(|code| code.is_word(&fair_base::fixed!(fair_base::Name, "names")))
            .count(),
        0
    );
    assert!(key(&keyed, "packages.job").is_some());
}

fn key(design: &Design, name: &str) -> Option<fair_base::NodeKey> {
    let parsed: NodeName = name.parse().ok()?;
    design.resolve(&parsed).ok()
}

/// The ids table fmt mints for `design`.
fn minted(design: &Design) -> Option<DesignText> {
    let minted = design.minted(None).expect("it formats");
    minted.files().get(&TextFile::Ids).cloned().flatten()
}

#[test]
fn fmt_mints_a_key_for_each_node() {
    let std = loaded();
    let unkeyed = load(&std, JOBS, None);
    assert!(unkeyed.parts().iter().all(|part| part.as_node().is_none()));
    let formatted = unkeyed.fmt(None).expect("it formats");
    let keys: Vec<_> = formatted.files().keys().collect();
    assert_eq!(keys.len(), 1);
    assert!(keys[0].is_ids());
    let ids = minted(&unkeyed).expect("fmt writes the ids table");
    assert_eq!(minted(&unkeyed), Some(ids.clone()));
    // A design whose text differs elsewhere, as on another branch, mints the same node apart.
    let other = load(&std, &JOBS.replace("key > 0", "key > 1"), None);
    let other = other
        .keyed_whole(None)
        .expect("it formats")
        .expect("keys minted");

    let keyed = load_at(&std, "jobs/x.fair", JOBS, Some(ids.clone()));
    // A record, an enum, a machine, two transitions and two cases.
    let nodes = keyed.parts().iter().filter(|part| part.as_node().is_some());
    assert_eq!(nodes.count(), 7);
    assert!(keyed.fmt(None).expect("it formats").is_empty());

    // Each node as a reader is shown it, its cases' keys among them, reads back as that node.
    for node in keyed.parts().iter().filter_map(|part| part.as_node()) {
        let shown = keyed.shown(node.key).to_string();
        assert_eq!(key(&keyed, &shown), Some(node.key), "{shown}");
    }
    let job = key(&keyed, "jobs.job").expect("jobs.job has a key");
    assert_ne!(key(&other, "jobs.job"), Some(job));
}

const CALLS: &str = "\
# fair
fn below(left: int, right: int) → bool = match left ≤ 0 | true → 0 < right | false → below(left - 1, right - 1)
fn within(at: int, most: int) → bool = 0 < at ∧ ¬ below(most, at)
fn outside(at: int, most: int) → bool = ¬ within(at, most)
fn inside(at: int, most: int) → bool = within(at, most)
rule r_apart must then ∀ at ∈ int · ∀ most ∈ int · outside(at, most) ⇔ ¬ inside(at, most)
fn one(at: int) → int = at + 1
fn two(at: int) → int = at + 1
";

#[test]
fn a_renamed_node_keeps_its_key_whatever_its_text_loses_to_the_rename() {
    let std = loaded();
    let ids = minted(&load(&std, CALLS, None));
    let before = load(&std, CALLS, ids.clone());
    let all = [
        ("below", "x_1"),
        ("within", "x_2"),
        ("outside", "x_3"),
        ("inside", "x_4"),
        (
            "r_apart",
            "r_a_name_so_long_that_the_line_of_the_rule_no_longer_fits_the_page",
        ),
    ];
    let cases = [&all[..1], &all[1..2], &all[4..], &all[..2], &all[..]];
    for renames in cases {
        let mut text = CALLS.to_owned();
        for (from, to) in renames {
            text = text.replace(from, to);
        }
        let after = load(&std, &text, ids.clone());
        let after = (after.keyed_whole(Some(&before)).expect("it formats")).expect("a row moves");
        for (from, to) in renames {
            let was = key(&before, &format!("jobs.{from}"));
            assert!(was.is_some());
            assert_eq!(
                key(&after, &format!("jobs.{to}")),
                was,
                "{from} in {renames:?}"
            );
        }
    }
}

#[test]
fn a_node_renamed_and_written_anew_keeps_its_key_where_its_readers_name_it() {
    let std = loaded();
    let ids = minted(&load(&std, CALLS, None));
    let before = load(&std, CALLS, ids.clone());
    let anew = CALLS.replace("0 < at ∧ ¬ below(most, at)", "¬ (at ≤ 0 ∨ below(most, at))");
    assert_ne!(anew, CALLS);
    // Its readers keep their names, or lose them too.
    for renames in [
        &[("within", "x_1")][..],
        &[("within", "x_1"), ("outside", "x_2")],
    ] {
        let mut text = anew.clone();
        for (from, to) in renames {
            text = text.replace(from, to);
        }
        let after = load(&std, &text, ids.clone());
        let after = (after.keyed_whole(Some(&before)).expect("it formats")).expect("a row moves");
        for (from, to) in renames {
            let was = key(&before, &format!("jobs.{from}"));
            assert_eq!(
                key(&after, &format!("jobs.{to}")),
                was,
                "{from} in {renames:?}"
            );
        }
    }
    // A reader that now names another of the two new nodes says nothing of which is which.
    let text = (CALLS.replace(
        "fn within(at: int, most: int) → bool = 0 < at",
        "fn x_1(at: int, most: int) → bool = 1 < at",
    ))
    .replace("¬ within", "¬ x_1")
    .replace("bool = within", "bool = x_2")
        + "fn x_2(at: int, most: int) → bool = most < at\n";
    let after = load(&std, &text, ids);
    let after = (after.keyed_whole(Some(&before)).expect("it formats")).expect("a row is new");
    for name in ["jobs.x_1", "jobs.x_2"] {
        assert_ne!(key(&after, name), key(&before, "jobs.within"), "{name}");
    }
}

#[test]
fn a_node_that_reads_as_two_did_takes_the_key_of_neither() {
    let std = loaded();
    let ids = minted(&load(&std, CALLS, None));
    let before = load(&std, CALLS, ids.clone());
    let had = [key(&before, "jobs.one"), key(&before, "jobs.two")];
    let text = CALLS
        .replace("fn one", "fn x_1")
        .replace("fn two", "fn x_2");
    let after = load(&std, &text, ids);
    let after = after
        .keyed_whole(Some(&before))
        .expect("it formats")
        .unwrap_or(after);
    for name in ["jobs.x_1", "jobs.x_2"] {
        assert!(!had.contains(&key(&after, name)), "{name}");
    }
}

#[test]
fn a_blank_in_a_quoted_text_is_content_and_one_between_words_is_not() {
    let std = loaded();
    let text = "# fair\nconst mark: text = \"- \"\nconst least: int = 1\n";
    let ids = minted(&load(&std, text, None));
    let before = load(&std, text, ids.clone());
    let digests = |design: &Design| -> Vec<_> {
        (design
            .parts()
            .iter()
            .filter_map(|part| Some((part.as_node()?.key, part.digest))))
        .collect()
    };
    let spaced = load(&std, &text.replace("int = 1", "int   =  1"), ids.clone());
    assert_eq!(digests(&spaced), digests(&before));
    let edited = load(&std, &text.replace("\"- \"", "\"-\""), ids);
    let (was, now) = (digests(&before), digests(&edited));
    let changed = was.iter().zip(&now).filter(|(was, now)| was != now).count();
    assert_eq!(changed, 1);
    let lines: Vec<String> = (edited.changes(&before).iter())
        .flat_map(fair_lang::Described::lines)
        .map(|line| line.to_string())
        .collect();
    assert!(
        lines.iter().any(|line| line.starts_with("edited")),
        "{lines:#?}"
    );
}

#[test]
fn a_key_holds_across_a_rename_and_an_edit_of_a_case() {
    let std = loaded();
    let ids = minted(&load(&std, JOBS, None));
    let before = load(&std, JOBS, ids.clone());
    let edited = JOBS
        .replace("record job {", "record work {")
        .replace("over job.state", "over work.state")
        .replace("key > 0", "key > 1");
    let after = load(&std, &edited, ids);
    assert_eq!(key(&after, "jobs.work"), key(&before, "jobs.job"));
    let keys = |design: &Design| -> Vec<String> {
        design
            .parts()
            .iter()
            .map(|part| part.key().word().to_string())
            .collect()
    };
    assert_eq!(keys(&after), keys(&before));
    let changes = after.changes(&before);
    let lines: Vec<String> = changes
        .iter()
        .flat_map(fair_lang::Described::lines)
        .map(|line| line.to_string())
        .collect();
    assert!(
        lines.contains(&"renamed jobs.job → jobs.work".to_owned()),
        "{lines:#?}"
    );
    assert!(
        lines.iter().any(|line| line.starts_with("edited case")),
        "{lines:#?}"
    );
}

#[test]
fn text_written_outside_the_language_keeps_its_keys_and_mints_by_the_seed_alone() {
    let std = loaded();
    let base = load(&std, JOBS, minted(&load(&std, JOBS, None)));
    let grown = format!("{JOBS}record extra {{ a: int }}\n");
    let path = "jobs/x.fair".parse::<DesignPath>().expect("a design path");

    // A writer's new node with no row gets the key fmt mints for it, and every other node keeps its own.
    let mut written = WrittenText::default();
    written.fair(path.clone(), Some(design_text(&grown)));
    let Taken::Edit(taken) = base.taken(&written).expect("the language takes it") else {
        panic!("expected taken edit");
    };
    let ids = taken
        .change()
        .files()
        .get(&TextFile::Ids)
        .cloned()
        .flatten();
    let after = load(&std, &grown, ids);
    assert_eq!(key(&after, "jobs.job"), key(&base, "jobs.job"));
    assert!(key(&after, "jobs.extra").is_some());

    // A table that keys each node anew gives the design's nodes their own keys back.
    let over = minted(&load(&std, JOBS, None));
    written.ids(over, minted(&load(&std, &grown, None)));
    let after = left_by(&std, &base, &grown, &written);
    assert_eq!(key(&after, "jobs.job"), key(&base, "jobs.job"));
    assert_eq!(key(&after, "jobs.job.key"), key(&base, "jobs.job.key"));
    assert!(key(&after, "jobs.extra").is_some());
}

#[test]
fn a_key_that_another_step_took_over_several_passes_stays_there() {
    let std = loaded();
    let base = load(&std, JOBS, minted(&load(&std, JOBS, None)));
    let grown = format!("{JOBS}  busy on go → stay\n");
    let (once, ids) = taken_text(&std, &base, &grown);
    let keys = |design: &Design| -> BTreeSet<NodeKey> {
        let nodes = design.parts().iter().filter_map(Part::as_node);
        nodes.map(|node| node.key).collect()
    };
    let had = keys(&base);
    let steps: Vec<NodeKey> = (once.parts().iter())
        .filter_map(Part::as_node)
        .filter(|node| node.kind == PartKind::Transition)
        .map(|node| node.key)
        .collect();
    let old = steps
        .iter()
        .rfind(|key| had.contains(key))
        .expect("a step kept");
    let new = steps
        .iter()
        .find(|key| !had.contains(key))
        .expect("a step added");

    // The writer's own passes gave the two steps each other's key.
    let ids = ids.expect("a table").text().to_owned();
    let swapped = (ids.replace(&old.to_string(), "swapped0"))
        .replace(&new.to_string(), &old.to_string())
        .replace("swapped0", &new.to_string());
    let mut written = WrittenText::default();
    let path = "jobs/x.fair".parse::<DesignPath>().expect("a design path");
    written.fair(path, Some(design_text(&grown)));
    written.ids(base.files().ids().cloned(), Some(design_text(&swapped)));
    let after = left_by(&std, &base, &grown, &written);
    assert_eq!(keys(&after), keys(&once));
}

/// The design that `written` leaves of `base`, whose one file it writes as `text`.
fn left_by(std: &Std, base: &Design, text: &str, written: &WrittenText) -> Design {
    let Taken::Edit(taken) = base.taken(written).expect("verdict") else {
        panic!("the language takes it");
    };
    let ids = (taken.change().files().get(&TextFile::Ids).cloned())
        .flatten()
        .or_else(|| base.files().ids().cloned());
    load(std, text, ids)
}

/// `base` with `text` written as its one file by the language, and the ids table it then holds.
fn taken_text(std: &Std, base: &Design, text: &str) -> (Design, Option<DesignText>) {
    let mut written = WrittenText::default();
    let path = "jobs/x.fair".parse::<DesignPath>().expect("a design path");
    written.fair(path, Some(design_text(text)));
    let Taken::Edit(taken) = base.taken(&written).expect("the language takes it") else {
        panic!("expected taken edit");
    };
    let ids = (taken.change().files().get(&TextFile::Ids).cloned())
        .flatten()
        .or_else(|| base.files().ids().cloned());
    (load(std, text, ids.clone()), ids)
}

#[test]
fn a_table_written_over_one_design_keeps_the_keys_another_minted_since() {
    let std = loaded();
    let over = minted(&load(&std, JOBS, None));
    let base = load(&std, JOBS, over.clone());
    // The design the text is brought onto keyed a node since; the writer keyed another over the base.
    let (onto, _) = taken_text(&std, &base, &format!("{JOBS}record late {{ b: int }}\n"));
    let (wrote, table) = taken_text(&std, &base, &format!("{JOBS}record extra {{ a: int }}\n"));
    let both = format!("{JOBS}record late {{ b: int }}\nrecord extra {{ a: int }}\n");
    let mut written = WrittenText::default();
    let path = "jobs/x.fair".parse::<DesignPath>().expect("a design path");
    written.fair(path, Some(design_text(&both)));
    written.ids(over, table);
    let Taken::Edit(taken) = onto.taken(&written).expect("the language takes it") else {
        panic!("expected taken edit");
    };
    let ids = (taken.change().files().get(&TextFile::Ids).cloned()).flatten();
    let after = load(&std, &both, ids);
    for (name, from) in [
        ("jobs.late", &onto),
        ("jobs.extra", &wrote),
        ("jobs.job", &base),
    ] {
        assert_eq!(key(&after, name), key(from, name), "{name} keeps its key");
    }
}

#[test]
fn a_written_table_that_does_not_read_is_refused() {
    let std = loaded();
    let table = minted(&load(&std, JOBS, None)).expect("a table");
    let base = load(&std, JOBS, Some(table.clone()));
    let grown = format!("{JOBS}record extra {{ a: int }}\n");
    let path = "jobs/x.fair".parse::<DesignPath>().expect("a design path");
    let (header, rows) = table.text().split_once('\n').expect("a header");
    // A header a merge left its mark in, and a row with a cell gone.
    let bad = [
        format!("<<<<<<< ours\n{header}\n{rows}"),
        format!("{header}\n{}", rows.replacen('\t', " ", 1)),
    ];
    for bad in bad.map(|bad| design_text(&bad)) {
        for (over, text) in [(&table, &bad), (&bad, &table)] {
            let mut written = WrittenText::default();
            written.fair(path.clone(), Some(design_text(&grown)));
            written.ids(Some(over.clone()), Some(text.clone()));
            let Taken::Refused(refused) = base.taken(&written).expect("verdict") else {
                panic!("a table that does not read is refused");
            };
            assert_eq!(refused.paths(), [RepoPath::from(&DesignFile::IDS)]);
        }
    }
}

#[test]
fn an_unnamed_node_shows_one_key_form_across_review_trace_and_error() {
    let std = loaded();
    let before_text = "\
# fair
const limit: int = 1
record job { key: int, state: text }
enum ev = go | stop
machine life over job.state on ev initial idle
  idle on go
    | key > limit → busy
    | else → stay
  busy on stop → idle
";
    let after_text = before_text.replace("const limit: int = 1", "const limit: int = ?");
    let ids = minted(&load(&std, before_text, None));
    let before = load(&std, before_text, ids.clone());
    let after = load(&std, &after_text, ids);

    let case_key = after
        .parts()
        .iter()
        .filter_map(Part::as_node)
        .find(|node| node.kind.is_case() && node.label.path().is_none())
        .expect("an unnamed case node")
        .key;
    let bare = case_key.to_string();
    let marked = format!("^{case_key}");
    let notes = Notes::default();

    // Design change / review brief shows the newly provisional unnamed node with its bare key.
    let review = after.review(&before, &notes, &notes).to_string();
    let expected_review = format!("{bare}: provisional: rests on jobs.limit (hole)");
    assert!(review.contains(&expected_review), "{review}");
    assert!(!review.contains(&marked), "{review}");

    // Trace (node header and worded steps) shows the same bare key.
    let traced = after.trace(case_key, &notes);
    let traced_node = traced.node.to_string();
    assert!(traced_node.contains(&bare), "{traced_node}");
    assert!(!traced_node.contains(&marked), "{traced_node}");
    let traced_shown = traced.to_string();
    assert!(
        traced_shown.contains(&format!("break design {bare}: no rule reads it")),
        "{traced_shown}"
    );

    // NotComponent finding shows the same bare key.
    let err = after
        .ask(&Query::Grants(NodeName::from(case_key)), &notes)
        .expect_err("a case is no component")
        .to_string();
    assert_eq!(err, format!("`{bare}` is no component"));

    // Display keeps `^key` as the read-back form, and both read back to the same node.
    assert_eq!(after.shown(case_key).to_string(), marked);
    assert_eq!(after.shown(case_key).cited().to_string(), bare);
    assert_eq!(key(&after, &marked), Some(case_key));
    assert_eq!(key(&after, &bare), Some(case_key));
}

#[test]
fn record_and_enum_member_changes_report_added_removed_and_rewritten() {
    let std = loaded();
    // Fields and variants are written in non-alphabetical order to test written-order handling.
    let before_text = "\
# fair
record job { z: int, a: text, m: bool }
enum ev = stop | go | wait { code: int }
";
    let after_text = "\
# fair
record job { z: text, m: bool, b: int }
enum ev = stop { why: text } | wait { code: text } | done
";
    let ids = minted(&load(&std, before_text, None));
    let before = load(&std, before_text, ids.clone());
    let after = load(&std, after_text, ids);

    let lines: Vec<String> = after
        .changes(&before)
        .iter()
        .flat_map(fair_lang::Described::lines)
        .map(|line| line.to_string())
        .collect();

    for expected in [
        "member of record jobs.job: z: int ⇒ z: text",
        "member removed from record jobs.job: a: text",
        "member added to record jobs.job: b: int",
        "member of enum jobs.ev: stop ⇒ stop { why: text }",
        "member removed from enum jobs.ev: go",
        "member of enum jobs.ev: wait { code: int } ⇒ wait { code: text }",
        "member added to enum jobs.ev: done",
    ] {
        assert!(
            lines.iter().any(|line| line == expected),
            "missing `{expected}` in:\n{lines:#?}"
        );
    }

    // Fields under an enum variant belong to the variant, never directly to the enum.
    for line in &lines {
        assert!(
            !line.contains("enum jobs.ev: code:") && !line.contains("enum jobs.ev: why:"),
            "variant field reported as enum member: {line}"
        );
    }
}

#[test]
fn bulk_minting_keeps_moved_child_under_new_parent_and_stays_idempotent() {
    use std::fmt::Write as _;

    let std = loaded();
    let mut initial = String::from("# fair\ninterface old_box\n  op carried(int) → int\n");
    for i in 0..20 {
        let _ = writeln!(initial, "record stale_{i} {{ old_{i}: int }}");
    }
    let initial_ids = minted(&load(&std, &initial, None));
    let before = load(&std, &initial, initial_ids.clone());
    let carried_before = key(&before, "jobs.old_box.carried").expect("carried key before");

    // Replace stale records with 1,000 new records and move `carried` into a brand-new interface.
    let mut grown = String::from("# fair\ninterface fresh_box\n  op carried(int) → int\n");
    for i in 0..1000 {
        let _ = writeln!(grown, "record item_{i} {{ fresh_{i}: int }}");
    }
    let after_ids = minted(&load(&std, &grown, initial_ids));
    let after = load(&std, &grown, after_ids);
    assert_eq!(key(&after, "jobs.fresh_box.carried"), Some(carried_before));
    let node_count = (after.parts().iter())
        .filter(|part| part.as_node().is_some())
        .count();
    assert_eq!(node_count, 1002);
    assert!(after.fmt(None).expect("formats").is_empty());
}

#[test]
fn ids_table_requires_exact_version_header_and_blocks_fmt_overwrite() {
    let std = loaded();
    let fair = "# fair\nconst c: int = 1\n";
    let ok_ids = minted(&load(&std, fair, None)).expect("minted ids table");
    let ok_text = ok_ids.text();
    assert!(ok_text.starts_with("# fair-ids 1\n"), "{ok_text}");

    let unversioned = ok_text
        .strip_prefix("# fair-ids 1\n")
        .expect("header present");
    let design = load(&std, fair, Some(design_text(unversioned)));
    assert!(design.fmt(None).is_err());

    let mismatched = ok_text.replacen("# fair-ids 1", "# fair-ids 2", 1);
    let design = load(&std, fair, Some(design_text(&mismatched)));
    assert!(design.fmt(None).is_err());
    let checked = design.check(Vec::new());
    let shown: Vec<String> = checked.findings().iter().map(ToString::to_string).collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].contains("# fair-ids 1"), "{shown:?}");
}

#[test]
fn resolve_accepts_provided_op_paths_and_leaves_ambiguous_provisions_keyed() {
    let std = loaded();
    let fair = "\
# fair
interface Named
  op label(text) → text
interface Tag[T]
  op value() → T
record First { raw: text }
  provides Named
    op label
      | \"\" → \"empty\"
      | _ → this.raw
      rule label_nonempty must then length(result) > 0
enum Kind = alpha | beta
  provides jobs.Named
    op label = \"kind\"
  provides Tag[int]
    op value = 1
type Code
  provides std.Word
    op word = \"code\"
record Dual { raw: text }
  provides Tag[int]
    op value = 1
      rule v_check must then result > 0
  provides Tag[text]
    op value = this.raw
      rule v_check must then length(result) ≥ 0
";
    let ids = minted(&load(&std, fair, None)).expect("minted ids table");
    // Provision and provided rows stay unnamed in ids.tsv so existing tables keep their keys.
    for row in ids.text().lines().skip(1) {
        let cells: Vec<&str> = row.split('\t').collect();
        if matches!(cells.get(1).copied(), Some("provision" | "provided")) {
            assert_eq!(
                cells.get(4).copied(),
                Some(""),
                "row should stay unnamed: {row}"
            );
        }
    }

    let keyed = load(&std, fair, Some(ids));
    assert!(keyed.fmt(None).expect("formats").is_empty());

    let iface_named = key(&keyed, "jobs.Named").expect("interface Named");
    let iface_label = key(&keyed, "jobs.Named.label").expect("interface Named.label");
    let first_prov = key(&keyed, "jobs.First.Named").expect("First.Named resolves");
    let first_op = key(&keyed, "jobs.First.Named.label").expect("First.Named.label resolves");
    let first_rule = key(&keyed, "jobs.First.Named.label.label_nonempty")
        .expect("rule under provided op resolves");
    let kind_prov = key(&keyed, "jobs.Kind.Named").expect("enum qualified Kind.Named resolves");
    let kind_op = key(&keyed, "jobs.Kind.Named.label").expect("enum Kind.Named.label resolves");
    let kind_tag_op = key(&keyed, "jobs.Kind.Tag.value").expect("generic Kind.Tag.value resolves");
    let code_word_op = key(&keyed, "jobs.Code.Word.word").expect("type std.Word.word resolves");
    assert_ne!(first_prov, kind_prov);
    assert_ne!(first_op, kind_op);
    assert_eq!(
        keyed.node(first_op).and_then(|n| n.parent),
        Some(first_prov)
    );
    assert_eq!(
        keyed.node(first_rule).and_then(|n| n.parent),
        Some(first_op)
    );
    assert_eq!(keyed.node(kind_op).and_then(|n| n.parent), Some(kind_prov));
    assert!(keyed.node(kind_tag_op).is_some());
    assert!(keyed.node(code_word_op).is_some());

    // Bare short names still resolve declared interfaces/ops and never bind to provisions.
    assert_eq!(key(&keyed, "Named"), Some(iface_named));
    assert_eq!(key(&keyed, "label"), Some(iface_label));
    assert_eq!(key(&keyed, "Word"), None);
    assert_eq!(key(&keyed, "word"), None);
    assert_eq!(key(&keyed, "label_nonempty"), Some(first_rule));

    // A case arm under a unique provided op anchors at the provided op's path.
    let case_node = (keyed.parts().iter())
        .filter_map(Part::as_node)
        .find(|n| n.kind.is_case() && n.parent == Some(first_op))
        .expect("case under First.Named.label");
    assert!(
        case_node
            .label
            .to_string()
            .starts_with("jobs.First.Named.label "),
        "{}",
        case_node.label
    );

    // Duplicate `provides Tag[...]` on Dual keeps unnamed labels (including nested rules).
    assert_eq!(key(&keyed, "jobs.Dual.Tag"), None);
    assert_eq!(key(&keyed, "jobs.Dual.Tag.value"), None);
    assert_eq!(key(&keyed, "jobs.Dual.Tag.value.v_check"), None);

    // Every node's `shown` name round-trips back through `Design::resolve`.
    for node in keyed.parts().iter().filter_map(Part::as_node) {
        let shown = keyed.shown(node.key).to_string();
        assert_eq!(key(&keyed, &shown), Some(node.key), "{shown}");
    }
}

#[test]
fn provided_edge_cases_keep_unnamed_labels_and_report_edits_without_renames() {
    let std = loaded();
    // Cross-module leaf collision (`provides a.I` + `provides b.I`) and malformed `provides` heads
    // stay unnamed without panicking.
    let edge_cases = "\
# fair
record Both { raw: text }
  provides a.Same
    op get = 1
  provides b.Same
    op get = 2
record Bad { raw: text }
  provides (int, text)
    op get = 1
record InherentClash { raw: text }
  op Named(self) → text = this.raw
  provides Named
    op label = this.raw
";
    let edge_ids = minted(&load(&std, edge_cases, None)).expect("edge ids");
    let edge = load(&std, edge_cases, Some(edge_ids));
    assert_eq!(key(&edge, "jobs.Both.Same"), None);
    assert_eq!(key(&edge, "jobs.Both.Same.get"), None);
    let inherent = key(&edge, "jobs.InherentClash.Named").expect("inherent op keeps path");
    assert_eq!(
        edge.node(inherent).map(|n| n.kind),
        Some(fair_lang::PartKind::Op)
    );
    assert_eq!(key(&edge, "jobs.InherentClash.Named.label"), None);
    for node in edge.parts().iter().filter_map(Part::as_node) {
        let shown = edge.shown(node.key).to_string();
        assert_eq!(key(&edge, &shown), Some(node.key), "{shown}");
    }

    // Changing a provided interface emits `Edited`, not a spurious `Renamed`.
    let before_fair = "\
# fair
interface Alpha
  op get() → int
interface Beta
  op get() → int
record Box { n: int }
  provides Alpha
    op get = this.n
";
    let after_fair = before_fair.replace("provides Alpha", "provides Beta");
    let base_ids = minted(&load(&std, before_fair, None)).expect("base ids");
    let before = load(&std, before_fair, Some(base_ids.clone()));
    let after = load(&std, &after_fair, Some(base_ids));
    let changes: Vec<String> = after
        .changes(&before)
        .iter()
        .flat_map(fair_lang::Described::lines)
        .map(|line| line.to_string())
        .collect();
    assert!(
        changes.iter().all(|line| !line.starts_with("renamed ")),
        "changing a provides target should not report a rename: {changes:#?}"
    );
    assert!(
        changes.iter().any(|line| line.contains("provides Alpha")),
        "expected edit line for provides change: {changes:#?}"
    );
}

/// Two consts, and a function with three case lines.
const PAIRS: &str = "# fair
const one: int = 1
const two: int = 1
enum Kind = item | file | page
fn weighs(kind: Kind) → int
  | Kind.item → 1
  | Kind.file → 2
  | _ → 0
";

/// Edits of `PAIRS` that leave rows no one node alone could take.
const EDITS: &[(&str, &str)] = &[
    (
        "const one: int = 1\nconst two: int = 1\n",
        "const uno: int = 1\n",
    ),
    (
        "  | Kind.item → 1\n  | Kind.file → 2\n",
        "  | Kind.page → 5\n  | Kind.file → 6\n  | Kind.item → 7\n",
    ),
];

#[test]
fn rows_in_doubt_go_where_nothing_knows_them_by_their_keys() {
    let std = loaded();
    let before = load(&std, PAIRS, None);
    let before = load(&std, PAIRS, minted(&before));
    let before_ids = before.files().ids().cloned();
    let rows: BTreeSet<NodeKey> = (before.parts().iter())
        .filter_map(|part| Some(part.as_node()?.key))
        .collect();
    for (from, to) in EDITS {
        assert!(PAIRS.contains(from), "{from}");
        let after = load(&std, &PAIRS.replace(from, to), before_ids.clone());
        let known = |named: &BTreeSet<NodeKey>| {
            let change = after.fmt_known(Some(&before), named).expect("it formats");
            (after.doubts_after(&change), change)
        };
        let (doubts, change) = known(&BTreeSet::new());
        assert_eq!(doubts.len(), 0, "{to}: {doubts:?}");
        let ids = change.files().get(&TextFile::Ids).cloned().flatten();
        let keyed = load(&std, &PAIRS.replace(from, to), ids);
        assert!(keyed.fmt(None).expect("it formats").is_empty(), "{to}");

        // Each row left could be the one a tie names, so none goes.
        let (doubts, change) = known(&rows);
        assert_eq!(doubts.len(), 1, "{to}: {doubts:?}");
        assert_eq!(after.fmt(Some(&before)).expect("it formats"), change);
    }
}

/// The files `fair`, a path and its text each, read over the table `ids`.
fn design_of(std: &Std, fair: &[(&str, &str)], ids: Option<DesignText>) -> Design {
    let fair = fair.iter().map(|(at, text)| {
        let path = at.parse::<DesignPath>().expect("a design path");
        (DesignFile::fair(path), design_text(text))
    });
    let ids = ids.map(|ids| (DesignFile::IDS, ids));
    Design::load(std, fair.chain(ids).collect())
}

/// `fair` keyed by fmt, and its ids table.
fn keyed_first(std: &Std, fair: &[(&str, &str)]) -> (Design, DesignText) {
    let ids = minted(&design_of(std, fair, None)).expect("fmt writes the ids table");
    (design_of(std, fair, Some(ids.clone())), ids)
}

/// `fair` over the table `ids` as fmt writes it, with the count of nodes it leaves in doubt
/// where `named` are the keys something names.
fn followed(
    std: &Std,
    fair: &[(&str, &str)],
    ids: &DesignText,
    named: Option<&BTreeSet<NodeKey>>,
) -> (Design, usize) {
    let read = design_of(std, fair, Some(ids.clone()));
    let change = match named {
        Some(named) => read.fmt_known(None, named),
        None => read.fmt(None),
    }
    .expect("it formats");
    let table = (change.files().get(&TextFile::Ids).cloned()).flatten();
    let doubts = read.doubts_after(&change).len();
    (
        design_of(std, fair, Some(table.unwrap_or_else(|| ids.clone()))),
        doubts,
    )
}

/// The key of the node written at `at`, a file and a line.
fn key_at(design: &Design, at: &str) -> Option<NodeKey> {
    let mut parts = design.parts().iter();
    parts.find_map(|part| {
        let node = part.as_node()?;
        (part.at().to_string() == at).then_some(node.key)
    })
}

#[test]
fn a_key_with_two_takers_goes_to_neither_and_both_are_told() {
    let std = loaded();
    let kept = "# fair\nconst kept: int = 5\n";
    let (before, ids) = keyed_first(&std, &[("a/x.fair", kept), ("a/y.fair", "# fair\n")]);
    let was = key(&before, "a.kept");
    assert!(was.is_some());
    let pasted = [("b/x.fair", kept), ("c/x.fair", kept)];

    let (after, doubts) = followed(&std, &pasted, &ids, None);
    assert_eq!(doubts, 2, "each copy is told");
    for name in ["b.kept", "c.kept"] {
        assert_eq!(key(&after, name), None, "{name} waits to be settled");
    }
    let table = after.files().ids().expect("a table").text();
    assert!(
        table.contains(&was.expect("a key").to_string()),
        "no tie loses its key: {table}"
    );

    // Where nothing names the key, no copy takes it either, and none is in doubt.
    let (after, doubts) = followed(&std, &pasted, &ids, Some(&BTreeSet::new()));
    assert_eq!(doubts, 0);
    for name in ["b.kept", "c.kept"] {
        assert!(key(&after, name).is_some(), "{name}");
        assert_ne!(key(&after, name), was, "{name}");
    }
}

#[test]
fn a_node_that_moves_with_the_node_above_it_keeps_its_key_from_a_copy() {
    let std = loaded();
    let op = "  op carry(self) → int = self.n\n    rule c must then result = self.n\n";
    let plain = |name: &str| format!("record {name} {{ n: int }}\n");
    let other = "  op w(self) → int = self.n\n";
    let copy = "    rule c must then result = self.n\n";
    let text = format!(
        "# fair\n{}{op}{}{}{other}",
        plain("q"),
        plain("s"),
        plain("u")
    );
    let (before, ids) = keyed_first(&std, &[("jobs/x.fair", &text)]);
    let (op_key, rule_key) = (key(&before, "jobs.q.carry"), key(&before, "jobs.q.carry.c"));
    assert!(op_key.is_some() && rule_key.is_some());

    // The copy stands before the node that moved, and after it.
    for text in [
        format!("# fair\n{}{op}{}{other}{copy}", plain("s"), plain("u")),
        format!("# fair\n{}{other}{copy}{}{op}", plain("u"), plain("s")),
    ] {
        let (after, doubts) = followed(&std, &[("jobs/x.fair", &text)], &ids, None);
        assert_eq!(doubts, 0, "{text}");
        assert_eq!(key(&after, "jobs.s.carry"), op_key, "{text}");
        assert_eq!(key(&after, "jobs.s.carry.c"), rule_key, "{text}");
        assert!(key(&after, "jobs.u.w.c").is_some(), "{text}");
    }

    // The rule is edited as it moves, and the copy reads as it did. The op is edited too, in the
    // second, and in the third it stays and has another name.
    let edited = op.replace("then result = self.n", "then result ≥ self.n");
    let both = edited.replace("int = self.n", "int = self.n + 0");
    for (first, op, name) in [
        (plain("s"), edited, "jobs.s.carry"),
        (plain("s"), both.clone(), "jobs.s.carry"),
        (plain("q"), both.replace("carry", "carry2"), "jobs.q.carry2"),
    ] {
        let text = format!("# fair\n{}{other}{copy}{first}{op}", plain("u"));
        let (after, doubts) = followed(&std, &[("jobs/x.fair", &text)], &ids, None);
        assert_eq!(doubts, 0, "{text}");
        assert_eq!(key(&after, name), op_key, "{text}");
        assert_eq!(key(&after, &format!("{name}.c")), rule_key, "{text}");
    }
}

#[test]
fn a_node_moved_beside_one_of_its_name_leaves_each_its_own_key() {
    let std = loaded();
    let (one, other) = ("const one: int = 1\n", "const one: int = 2\n");
    let (p, q) = (format!("# fair\n{one}"), format!("# fair\n{other}"));
    let (before, ids) = keyed_first(&std, &[("p/x.fair", &p), ("q/x.fair", &q)]);
    let (moved, stayed) = (key(&before, "p.one"), key(&before, "q.one"));
    assert!(moved.is_some() && stayed.is_some());

    let edited = "const one: int = 3\n";
    // The last pair edits the one that stayed too: the one that moved as it was still takes its own.
    for (first, second, keys) in [
        (one, other, [moved, stayed]),
        (other, one, [stayed, moved]),
        (edited, one, [stayed, moved]),
    ] {
        let text = format!("# fair\n{first}{second}");
        let (after, doubts) = followed(&std, &[("q/x.fair", &text)], &ids, None);
        assert_eq!(doubts, 0, "{text}");
        let now = ["q/x.fair:2", "q/x.fair:3"].map(|at| key_at(&after, at));
        assert_eq!(now, keys, "{text}");
    }
}
