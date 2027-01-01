//! The design tool's edits, made through `Design::edit` on a keyed design:
//! a rename and a move keep the node's key and rewrite every name of it,
//! a qualified one included, and a resolve of a hole const inlines it.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, Name, NodeKey, TextFile};
use fair_edit::{DesignTexts, TextOfDesign};
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, DoubtedTarget, Edit, EditRequest, NodeName, Std, Taken,
    fixture,
};

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

fn node_name(words: &str) -> NodeName {
    words.parse().expect("a name")
}

const JOBS: &str = "# fair
pub record job { key: int, state: text }
pub fn ready(j: job) → bool = j.key > 0
const most: int = ?
fn full(n: int) → bool = n ≥ most
";

const RUNS: &str = "# fair
use jobs { job }
fn start(j: job) → bool = jobs.ready(j)
fn named(j: jobs.job) → int = j.key
";

fn path(text: &str) -> DesignPath {
    text.parse::<DesignPath>().expect("a design path")
}

/// The two folders' files, keyed by fmt.
fn keyed() -> Design {
    keyed_of(&[("jobs/jobs.fair", JOBS), ("runs/runs.fair", RUNS)])
}

/// The files `fair`, a path and its text each, keyed by fmt.
fn keyed_of(fair: &[(&str, &str)]) -> Design {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let fair = fair
        .iter()
        .map(|(at, text)| (DesignFile::fair(path(at)), design_text(text)));
    let unkeyed = Design::load(&std, fair.collect());
    let keyed = unkeyed.keyed_whole(None).expect("it formats");
    keyed.expect("a key minted for each node")
}

fn key(design: &Design, name: &str) -> NodeKey {
    design
        .resolve(&node_name(name))
        .expect("the node has a key")
}

/// The edit `request` makes, which its check lets be written.
fn edited(design: &Design, request: &EditRequest) -> Edit {
    let edit = design.edit(request).expect("the edit is made");
    assert!(edit.checked(), "{:#?}", edit.compared().refused);
    edit
}

/// The text the edit gives the file `at`.
fn text<'e>(edit: &'e Edit, at: &str) -> &'e str {
    let file = TextFile::Fair(path(at));
    let written = edit
        .change()
        .files()
        .get(&file)
        .and_then(|text| text.as_ref().map(TextOfDesign::text));
    written.unwrap_or_else(|| panic!("{at} is written: {}", edit.diff()))
}

#[test]
fn a_rename_keeps_the_key_and_rewrites_every_name_of_the_node() {
    let design = keyed();
    let to = "work".parse::<Name>().expect("a name");
    let request = EditRequest::Rename {
        node: node_name("jobs.job"),
        to,
    };
    let edit = edited(&design, &request);
    assert_eq!(key(edit.after(), "jobs.work"), key(&design, "jobs.job"));
    let jobs = text(&edit, "jobs/jobs.fair");
    for line in [
        "pub record work { key: int, state: text }",
        "pub fn ready(j: work) → bool = j.key > 0",
    ] {
        assert!(
            jobs.lines().any(|written| written == line),
            "{line}\n{jobs}"
        );
    }
    let runs = text(&edit, "runs/runs.fair");
    for line in [
        "use jobs { work }",
        "fn start(j: work) → bool = jobs.ready(j)",
        "fn named(j: jobs.work) → int = j.key",
    ] {
        assert!(
            runs.lines().any(|written| written == line),
            "{line}\n{runs}"
        );
    }
}

#[test]
fn a_move_to_another_folder_keeps_the_key_and_spells_each_name_for_where_it_stands() {
    let design = keyed();
    let to = path("checks/checks.fair");
    let request = EditRequest::Move {
        node: node_name("jobs.ready"),
        to,
    };
    let edit = edited(&design, &request);
    assert_eq!(
        key(edit.after(), "checks.ready"),
        key(&design, "jobs.ready")
    );
    let checks = text(&edit, "checks/checks.fair");
    assert!(checks.contains("fn ready(j: "), "{checks}");
    assert!(!text(&edit, "jobs/jobs.fair").contains("fn ready"));
    let runs = text(&edit, "runs/runs.fair");
    for line in ["use checks { ready }", "fn start(j: job) → bool = ready(j)"] {
        assert!(
            runs.lines().any(|written| written == line),
            "{line}\n{runs}"
        );
    }
}

#[test]
fn a_move_of_a_node_that_reads_a_subset_keeps_the_import_of_the_enum_it_sits_under() {
    let states = "# fair
enum state = queued | done
  subset ended = done
record job { s: state }
fn finished(j: job) → bool = j.s is ended
";
    let design = keyed_of(&[
        ("jobs/jobs.fair", states),
        ("checks/checks.fair", "# fair\n"),
    ]);
    let request = EditRequest::Move {
        node: node_name("jobs.finished"),
        to: path("checks/checks.fair"),
    };
    let edit = design.edit(&request).expect("the edit is made");
    let checks = text(&edit, "checks/checks.fair");
    assert!(checks.contains("use jobs { job, state }"), "{checks}");
    assert!(checks.contains("fn finished(j: "), "{checks}");
}

#[test]
fn a_resolve_of_a_hole_const_inlines_its_value_and_removes_the_const() {
    let design = keyed();
    let hole = node_name("jobs.most");
    let request = EditRequest::Resolve {
        hole,
        value: "4".to_owned(),
    };
    let edit = edited(&design, &request);
    let jobs = text(&edit, "jobs/jobs.fair");
    assert!(
        jobs.lines()
            .any(|line| line == "fn full(n: int) → bool = n ≥ 4"),
        "{jobs}"
    );
    assert!(!jobs.contains("const most"), "{jobs}");
    assert_eq!(key(edit.after(), "jobs.full"), key(&design, "jobs.full"));
}

const SHOP: &str = "# fair
enum host = desktop | server | nowhere
const photo_copy: host = ? ∈ { desktop, server } interim server
const most: int = ? ∈ 1 .. 9 interim 3
const live: bool = ?
const high: int = ? where result > 3 interim 4
const top: int = ?
const open: int = ? ∈ 1 .. top interim 3
record keeps { days: int = ? ∈ { 1, 30 } interim 1 }
fn tries(n: int) → int = ? ∈ 1 .. 5 interim 3
fn stored(h: host) → bool = h = photo_copy
";

fn shop() -> Design {
    keyed_of(&[("shop/shop.fair", SHOP)])
}

fn set(node: &str, value: &str) -> EditRequest {
    EditRequest::Set {
        node: node_name(node),
        value: value.to_owned(),
    }
}

fn resolve(hole: &str, value: &str) -> EditRequest {
    EditRequest::Resolve {
        hole: node_name(hole),
        value: value.to_owned(),
    }
}

#[test]
fn a_set_fills_a_hole_and_keeps_the_const() {
    let design = shop();
    for (node, value, line) in [
        (
            "shop.photo_copy",
            "desktop",
            "const photo_copy: host = desktop",
        ),
        ("shop.most", "9", "const most: int = 9"),
        ("shop.live", "true", "const live: bool = true"),
        ("shop.high", "5", "const high: int = 5"),
        // The range names a const with no value, so nothing says 12 is outside it.
        ("shop.open", "12", "const open: int = 12"),
    ] {
        let edit = edited(&design, &set(node, value));
        let shop = text(&edit, "shop/shop.fair");
        assert!(
            shop.lines().any(|written| written == line),
            "{line}\n{shop}"
        );
        assert_eq!(key(edit.after(), node), key(&design, node));
    }
}

#[test]
fn a_value_outside_the_values_a_hole_names_is_refused() {
    let design = shop();
    for (node, value, takes) in [
        ("shop.photo_copy", "nowhere", "{ desktop, server }"),
        ("shop.most", "12", "1 .. 9"),
        ("shop.high", "2", "where result > 3"),
        ("shop.keeps", "7", "{ 1, 30 }"),
        ("shop.tries", "6", "1 .. 5"),
    ] {
        let mut requests = vec![resolve(node, value)];
        if !matches!(node, "shop.keeps" | "shop.tries") {
            requests.push(set(node, value));
        }
        for request in requests {
            let why = design.edit(&request).err().expect("refused").to_string();
            let words = [
                format!("`{value}` is none of the values that "),
                format!(" may take: `{takes}`"),
            ];
            assert!(
                words.iter().all(|one| why.contains(one.as_str())),
                "{request:?}: {why}"
            );
        }
    }
}

#[test]
fn a_resolve_of_a_value_its_hole_takes_inlines_it() {
    let edit = edited(&shop(), &resolve("shop.photo_copy", "desktop"));
    let shop = text(&edit, "shop/shop.fair");
    assert!(
        shop.lines()
            .any(|line| line == "fn stored(h: host) → bool = h = desktop"),
        "{shop}"
    );
    assert!(!shop.contains("photo_copy"), "{shop}");
}

#[test]
fn a_resolve_of_a_hole_const_named_by_another_folder_keeps_the_const_and_its_row() {
    let jobs = "# fair
pub const most: int = ?
fn full(n: int) → bool = n ≥ most
";
    let runs = "# fair
use jobs { most }
fn capped(n: int) → bool = n ≤ most
";
    let design = keyed_of(&[("jobs/jobs.fair", jobs), ("runs/runs.fair", runs)]);
    let before_key = key(&design, "jobs.most");
    let request = EditRequest::Resolve {
        hole: node_name("jobs.most"),
        value: "4".to_owned(),
    };
    let edit = edited(&design, &request);
    let jobs_after = text(&edit, "jobs/jobs.fair");
    assert!(
        jobs_after
            .lines()
            .any(|line| line == "pub const most: int = 4"),
        "{jobs_after}"
    );
    assert!(
        jobs_after
            .lines()
            .any(|line| line == "fn full(n: int) → bool = n ≥ most"),
        "{jobs_after}"
    );
    assert_eq!(key(edit.after(), "jobs.most"), before_key);
    assert!(
        !edit
            .change()
            .files()
            .contains_key(&TextFile::Fair(path("runs/runs.fair"))),
        "the importing folder's use and hold lines stay untouched"
    );
    let checked = edit.after().check(Vec::new());
    let names_errors: Vec<_> = (checked.findings().iter())
        .filter(|f| {
            f.severity().is_error()
                && f.key()
                    .code
                    .is_word(&fair_base::fixed!(fair_base::Name, "names"))
        })
        .collect();
    assert!(names_errors.is_empty(), "{names_errors:#?}");
}

fn ambiguous_count(design: &Design) -> usize {
    design
        .check(Vec::new())
        .findings()
        .iter()
        .filter(|f| f.key().code.to_string() == "names.row_ambiguous")
        .count()
}

fn settle_one(design: &Design, target: &str, row: Option<NodeKey>) -> Edit {
    let target: DoubtedTarget = target.parse().expect("doubted target");
    let (file, line) = design.doubted(&target).expect("node in doubt");
    edited(design, &EditRequest::Settle { file, line, row })
}

#[test]
fn settle_resolves_row_ambiguous_on_four_edited_flows_by_pairing_and_minting() {
    let before = "# fair
use std.clock
interface Api
  op A(text) → int
  op B(text) → int
  op C(text) → int
  op D(text) → int
component client
component server
flow client → server { Api.A }
flow client → server { Api.B }
flow client → server { Api.C }
flow client → server { Api.D }
";
    let initial = keyed_of(&[("a/x.fair", before)]);
    let initial_ids = initial.files().ids().expect("ids table").clone();
    let flow_rows: Vec<NodeKey> = initial_ids
        .text()
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let id = cells.next()?;
            (cells.next()? == "flow").then(|| id.parse::<NodeKey>().expect("row key"))
        })
        .collect();
    assert_eq!(flow_rows.len(), 4, "{}", initial_ids.text());

    let edited_text = before
        .lines()
        .flat_map(|line| {
            let extra = line
                .starts_with("flow ")
                .then_some("  via clock.limit { most = 5s }");
            std::iter::once(line).chain(extra)
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let loaded = Design::load(
        initial.std(),
        [
            (
                DesignFile::fair(path("a/x.fair")),
                design_text(&edited_text),
            ),
            (DesignFile::IDS, initial_ids),
        ]
        .into_iter()
        .collect(),
    );
    let after_fmt = loaded
        .keyed_whole(None)
        .expect("fmt succeeds")
        .unwrap_or(loaded);
    assert_eq!(ambiguous_count(&after_fmt), 1);

    // Pair flows 1 and 2, mint a fresh row for flow 3, and pair flow 4.
    let step1 = settle_one(&after_fmt, "a/x.fair:10", Some(flow_rows[0]));
    assert_eq!(ambiguous_count(step1.after()), 1);
    let step2 = settle_one(step1.after(), "a/x.fair:12", Some(flow_rows[1]));
    assert_eq!(ambiguous_count(step2.after()), 1);
    let step3 = settle_one(step2.after(), "a/x.fair:14", None);
    assert_eq!(ambiguous_count(step3.after()), 1);
    let step4 = settle_one(step3.after(), "a/x.fair:16", Some(flow_rows[3]));
    assert_eq!(ambiguous_count(step4.after()), 0);

    let final_ids = step4.after().files().ids().expect("ids table").text();
    assert!(final_ids.contains(&flow_rows[0].to_string()), "{final_ids}");
    assert!(final_ids.contains(&flow_rows[1].to_string()), "{final_ids}");
    assert!(
        !final_ids.contains(&flow_rows[2].to_string()),
        "{final_ids}"
    );
    assert!(final_ids.contains(&flow_rows[3].to_string()), "{final_ids}");
    let settled_flows = final_ids
        .lines()
        .filter(|line| line.split('\t').nth(1) == Some("flow"))
        .count();
    assert_eq!(settled_flows, 4, "{final_ids}");
    let settled_target: DoubtedTarget = "a/x.fair:10".parse().expect("target");
    assert!(step4.after().doubted(&settled_target).is_err());
}

#[test]
fn settle_resolves_a_named_doubted_node_by_name_and_refuses_invalid_rows() {
    let initial = keyed_of(&[(
        "a/x.fair",
        "# fair\nconst one: int = 1\nconst two: int = 1\n",
    )]);
    let ids = "# fair\nconst uno: int = 1\n";
    let table = initial.files().ids().expect("ids table").clone();
    let rows: Vec<NodeKey> = table
        .text()
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            line.split('\t')
                .next()
                .expect("key")
                .parse::<NodeKey>()
                .expect("valid key")
        })
        .collect();
    assert_eq!(rows.len(), 2, "{}", table.text());
    let doubted = Design::load(
        initial.std(),
        [
            (DesignFile::fair(path("a/x.fair")), design_text(ids)),
            (DesignFile::IDS, table),
        ]
        .into_iter()
        .collect(),
    );
    let uno: DoubtedTarget = "a.uno".parse().expect("target");
    let (file, line) = doubted.doubted(&uno).expect("named node in doubt");
    assert_eq!(file, path("a/x.fair"));
    assert_eq!(line.get(), 2);

    // Unknown row key is refused.
    let missing: NodeKey = "00000000".parse().expect("a key");
    assert!(
        doubted
            .edit(&EditRequest::Settle {
                file: file.clone(),
                line,
                row: Some(missing),
            })
            .is_err()
    );

    // Pairing with rows[0] clears ambiguity and keeps rows[0].
    let settled = edited(
        &doubted,
        &EditRequest::Settle {
            file,
            line,
            row: Some(rows[0]),
        },
    );
    assert_eq!(key(settled.after(), "a.uno"), rows[0]);
    assert!(
        !settled
            .after()
            .check(Vec::new())
            .findings()
            .iter()
            .any(|f| f.key().code.to_string() == "names.row_ambiguous")
    );
}

/// The key of the node written at `at`, a file and a line.
fn key_at(design: &Design, at: &str) -> Option<NodeKey> {
    let mut parts = design.parts().iter();
    parts.find_map(|part| {
        let node = part.as_node()?;
        (part.at().to_string() == at).then_some(node.key)
    })
}

const PORTS: &str = "# fair
pub interface Api
  op A(text) → int
  op B(text) → int
pub component client
pub component server
flow client → server { Api.A }
flow client → server { Api.B }
";

#[test]
fn a_move_keeps_the_key_of_a_node_without_a_name() {
    // The target folder holds nothing, or a flow of its own.
    for held in [
        "# fair\nconst n: int = 1\n",
        "# fair\nuse a { Api, client, server }\nflow server → client { Api.B }\n",
    ] {
        let design = keyed_of(&[("a/x.fair", PORTS), ("b/y.fair", held)]);
        let moved = key_at(&design, "a/x.fair:7").expect("the flow has a key");
        let stayed = [key_at(&design, "a/x.fair:8"), key_at(&design, "b/y.fair:3")];
        let request = EditRequest::Move {
            node: NodeName::from(moved),
            to: path("b/y.fair"),
        };
        let after = design.edit(&request).expect("the edit is made");
        let now = (after.after().parts().iter())
            .find(|part| part.as_node().is_some_and(|node| node.key == moved))
            .expect("the flow keeps its key");
        assert_eq!(now.file, path("b/y.fair"));
        assert_eq!(key_at(after.after(), "a/x.fair:7"), stayed[0]);
        if stayed[1].is_some() {
            assert_eq!(key_at(after.after(), "b/y.fair:3"), stayed[1]);
        }
    }
}

#[test]
fn an_edit_onto_a_name_in_use_leaves_each_node_its_own_key() {
    let (one, two) = ("const one: int = 1\n", "const two: int = 2\n");
    let design = keyed_of(&[
        ("p/x.fair", &format!("# fair\n{one}{two}")),
        ("q/x.fair", "# fair\nconst one: int = 3\n"),
    ]);
    let (own, beside, other) = (
        key(&design, "p.one"),
        key(&design, "p.two"),
        key(&design, "q.one"),
    );

    let moved = EditRequest::Move {
        node: NodeName::from(own),
        to: path("q/x.fair"),
    };
    let after = design.edit(&moved).expect("the edit is made");
    assert_eq!(key_at(after.after(), "q/x.fair:2"), Some(other));
    assert_eq!(key_at(after.after(), "q/x.fair:3"), Some(own));

    let renamed = EditRequest::Rename {
        node: NodeName::from(own),
        to: "two".parse().expect("a name"),
    };
    let after = design.edit(&renamed).expect("the edit is made");
    assert_eq!(key_at(after.after(), "p/x.fair:2"), Some(own));
    assert_eq!(key_at(after.after(), "p/x.fair:3"), Some(beside));
}

#[test]
fn settle_gives_the_row_to_the_node_asked_for_or_refuses() {
    let design = keyed_of(&[("a/x.fair", PORTS)]);
    let ids = design.files().ids().expect("ids table").clone();
    let rows = ["a/x.fair:7", "a/x.fair:8"].map(|at| key_at(&design, at).expect("a key"));
    let doubted = |text: &str| {
        let files = [
            (DesignFile::fair(path("a/x.fair")), design_text(text)),
            (DesignFile::IDS, ids.clone()),
        ];
        Design::load(design.std(), files.into_iter().collect())
    };
    let ask = |design: &Design, line: &str, row| {
        let target: DoubtedTarget = line.parse().expect("target");
        let (file, line) = design.doubted(&target).expect("node in doubt");
        design.edit(&EditRequest::Settle { file, line, row })
    };

    // Both flows were edited to one text, so no row can say which of the two it is of.
    let twins = doubted(
        &PORTS
            .replace("Api.B }", "Api.A }")
            .replace("{ Api.A }", "{ Api.A, Api.B }"),
    );
    let mut given = 0;
    for (at, row) in [
        ("a/x.fair:7", rows[0]),
        ("a/x.fair:7", rows[1]),
        ("a/x.fair:8", rows[0]),
        ("a/x.fair:8", rows[1]),
    ] {
        match ask(&twins, at, Some(row)) {
            Ok(edit) => {
                assert_eq!(key_at(edit.after(), at), Some(row), "{at}");
                given += 1;
            }
            Err(why) => assert!(why.to_string().contains("reads as another"), "{why}"),
        }
    }
    assert!(given > 0, "a node of the two can be settled");

    // Two flows edited apart: each takes the row asked for.
    let apart = doubted(
        &PORTS
            .replace("{ Api.A }", "{ Api.A, Api.B }")
            .replace("{ Api.B }", "{ Api.B, Api.A }"),
    );
    for (at, row) in [("a/x.fair:7", rows[1]), ("a/x.fair:8", rows[0])] {
        let edit = ask(&apart, at, Some(row)).expect("the row is given");
        assert_eq!(key_at(edit.after(), at), Some(row), "{at}");
    }
}

#[test]
fn a_removal_takes_the_node_with_its_lines_and_its_ids_row() {
    let design = keyed();
    let full = key(&design, "jobs.full");
    let edit = edited(&design, &EditRequest::Remove(NodeName::from(full)));
    let jobs = text(&edit, "jobs/jobs.fair");
    assert!(!jobs.contains("fn full"), "{jobs}");
    let ids = (edit.change().files())
        .get(&TextFile::Ids)
        .and_then(|text| text.as_ref().map(TextOfDesign::text));
    let ids = ids.expect("the ids table is written");
    assert!(!ids.contains(&full.to_string()), "{ids}");
    assert_eq!(key(edit.after(), "jobs.ready"), key(&design, "jobs.ready"));
}

#[test]
fn edits_round_trip_through_files_write_and_incremental_reload() {
    use fair_base::{FileWrites, Files as _, FilesWrite as _, MemoryFiles, PathChange, RepoPath};
    use fair_form::Whole;

    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");

    let mut seed = FileWrites::new();
    let jobs_path = fair_base::fixed!(RepoPath, "design/jobs/jobs.fair");
    let runs_path = fair_base::fixed!(RepoPath, "design/runs/runs.fair");
    let ids_path = fair_base::fixed!(RepoPath, "design/meta/ids.tsv");
    let note_path = fair_base::fixed!(RepoPath, "README.md");
    seed.write(jobs_path.clone(), &Whole(JOBS.to_owned()))
        .expect("jobs writes");
    seed.write(runs_path.clone(), &Whole(RUNS.to_owned()))
        .expect("runs writes");
    seed.write(note_path.clone(), &Whole("notes".to_owned()))
        .expect("note writes");

    let rev0 = MemoryFiles::new().write_files(&seed).expect("seed commits");
    let unkeyed = Design::read(&std, &rev0).expect("design reads from Files");
    let minted = unkeyed.minted(None).expect("minted formats");
    let rev1 = minted.write_to(&rev0).expect("minted writes");
    assert_eq!(
        rev1.changes().expect("rev1 has changes").get(&ids_path),
        Some(PathChange::Added)
    );

    let design = unkeyed.reload(&rev1).expect("reloads ids");
    let job_key = key(&design, "jobs.job");

    // Unrelated file write leaves design untouched on reload.
    let mut unrelated = FileWrites::new();
    unrelated
        .write(note_path.clone(), &Whole("updated notes".to_owned()))
        .expect("note writes");
    let rev2 = rev1.write_files(&unrelated).expect("unrelated commits");
    let same = design.reload(&rev2).expect("unrelated reload succeeds");
    assert_eq!(same.files(), design.files());

    // Design edit writes through FilesWrite and comes back up on reload with exact FileChanges.
    let edit = edited(
        &same,
        &EditRequest::Rename {
            node: node_name("jobs.job"),
            to: fair_base::fixed!(Name, "work"),
        },
    );
    let rev3 = edit.change().write_to(&rev2).expect("edit writes");
    let changes = rev3.changes().expect("rev3 has changes");
    assert_eq!(changes.get(&jobs_path), Some(PathChange::Changed));
    assert_eq!(changes.get(&runs_path), Some(PathChange::Changed));

    let reloaded = same.reload(&rev3).expect("reloads edited files");
    assert_eq!(key(&reloaded, "jobs.work"), job_key);
    assert!(reloaded.resolve(&node_name("jobs.job")).is_err());
}

#[test]
fn fn_body_changes_model_neither_design() {
    let before = keyed_of(&[("jobs/jobs.fair", JOBS)]);
    let ids = before
        .files()
        .ids()
        .expect("keyed design has an ids table")
        .clone();
    let updated_jobs = JOBS.replace("j.key > 0", "j.key > 1");
    let after = Design::load(
        before.std(),
        [
            (
                DesignFile::fair(path("jobs/jobs.fair")),
                design_text(&updated_jobs),
            ),
            (DesignFile::IDS, ids),
        ]
        .into_iter()
        .collect(),
    );
    assert!(!before.is_modelled());
    assert!(!after.is_modelled());

    let changes = after.changes(&before);
    assert_eq!(changes.len(), 1);
    assert!(
        !before.is_modelled(),
        "fn body diff should not model before design"
    );
    assert!(
        !after.is_modelled(),
        "fn body diff should not model after design"
    );
}

#[test]
fn record_field_change_lists_the_member_change() {
    let before = keyed_of(&[("jobs/jobs.fair", JOBS)]);
    let ids = before
        .files()
        .ids()
        .expect("keyed design has an ids table")
        .clone();
    let updated_jobs = JOBS.replace(
        "pub record job { key: int, state: text }",
        "pub record job { key: int, state: int }",
    );
    let after = Design::load(
        before.std(),
        [
            (
                DesignFile::fair(path("jobs/jobs.fair")),
                design_text(&updated_jobs),
            ),
            (DesignFile::IDS, ids),
        ]
        .into_iter()
        .collect(),
    );

    let lines: Vec<String> = after
        .changes(&before)
        .iter()
        .flat_map(fair_lang::Described::lines)
        .map(|line| line.to_string())
        .collect();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("member of") && line.contains("state: text ⇒ state: int")),
        "expected member change line in {lines:#?}"
    );
}

#[test]
fn taken_over_unreadable_base_refuses_only_files_the_writer_wrote() {
    use fair_lang::WrittenText;

    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let base = Design::load(
        &std,
        [
            (
                DesignFile::fair(path("broken/bad.fair")),
                design_text("# fair\nfn broken(\n"),
            ),
            (DesignFile::fair(path("jobs/jobs.fair")), design_text(JOBS)),
        ]
        .into_iter()
        .collect(),
    );
    assert_eq!(base.unread(), &[path("broken/bad.fair")]);

    // Writing a valid file over a base with an unreadable file succeeds.
    let mut valid = WrittenText::default();
    valid.fair(
        path("jobs/jobs.fair"),
        Some(design_text("# fair\n\npub record job { key: int }\n")),
    );
    let Taken::Edit(edit) = base
        .taken(&valid)
        .expect("valid write over unreadable base succeeds")
    else {
        panic!("expected taken edit");
    };
    assert!(
        edit.files()
            .texts()
            .contains_key(&TextFile::Fair(path("broken/bad.fair")))
    );

    // Writing an unreadable file refuses naming only the file the writer wrote, not the base's.
    let mut invalid = WrittenText::default();
    invalid.fair(
        path("jobs/jobs.fair"),
        Some(design_text("# fair\nfn still_broken(\n")),
    );
    let Taken::Refused(untaken) = base.taken(&invalid).expect("verdict") else {
        panic!("unreadable write refuses");
    };
    assert_eq!(
        untaken.paths(),
        vec![fair_base::RepoPath::from(&path("jobs/jobs.fair"))]
    );
}

#[test]
fn rename_member_sharing_provided_interface_name_succeeds_and_provision_edits_refuse() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let fair = "\
# fair
interface Named
  op label() → text
enum Token = Word | Num
  provides std.Word
    op word = \"tok\"
  provides Named
    op label = \"tok\"
";
    let unkeyed = Design::load(
        &std,
        std::iter::once((DesignFile::fair(path("a/x.fair")), design_text(fair))).collect(),
    );
    let design = unkeyed
        .keyed_whole(None)
        .expect("formats")
        .expect("mints ids");

    // Renaming variant `Token.Word` still finds the enum variant despite `provides std.Word`.
    let edit = edited(
        &design,
        &EditRequest::Rename {
            node: "a.Token.Word".parse().expect("node name"),
            to: "TextWord".parse().expect("name"),
        },
    );
    let written = text(&edit, "a/x.fair");
    assert!(written.contains("enum Token = TextWord | Num"), "{written}");

    // Renaming, moving, or removing a provision or provided op itself is refused.
    for target in ["a.Token.Named", "a.Token.Named.label"] {
        let node: NodeName = target.parse().expect("node name");
        assert!(
            design
                .edit(&EditRequest::Rename {
                    node: node.clone(),
                    to: "Other".parse().expect("name"),
                })
                .is_err(),
            "rename should refuse {target}"
        );
        assert!(
            design
                .edit(&EditRequest::Move {
                    node: node.clone(),
                    to: path("a/other.fair"),
                })
                .is_err(),
            "move should refuse {target}"
        );
        assert!(
            design.edit(&EditRequest::Remove(node)).is_err(),
            "remove should refuse {target}"
        );
    }
}

const STEPS: &str = "# fair
enum kind = small | large
section weights
fn weight(k: kind) → int
  | small → 1
  | large → 2
  rule never_zero must then result > 0
fn doubled(k: kind) → int
  | small → 2
  | large → 2 × weight(large)
fn load(k: kind) → int = doubled(k) + 1
fn alone(n: int) → int = n
  rule beside must then weight(small) > 0
fn other(n: int) → int = n + 1
";

/// The nodes the change of `STEPS` that puts `new` for `old` reaches, each as its name without the folder.
fn reached_by(old: &str, new: &str) -> Vec<String> {
    let before = keyed_of(&[("steps/steps.fair", STEPS)]);
    let ids = before.files().ids().expect("an ids table").clone();
    assert!(STEPS.contains(old), "{old}");
    let steps = DesignFile::fair(path("steps/steps.fair"));
    let files = [
        (steps, design_text(&STEPS.replace(old, new))),
        (DesignFile::IDS, ids),
    ];
    let after = Design::load(before.std(), files.into_iter().collect());
    let keyed = after.keyed_whole(Some(&before)).expect("it formats");
    let after = keyed.unwrap_or(after);
    let shown = after.reach(&before).nodes;
    let named = |name: &str| {
        shown.iter().any(|node| {
            let node = node.to_string();
            node.split(' ').nth(1) == Some(&format!("steps.{name}"))
        })
    };
    [
        "weight",
        "weight.never_zero",
        "doubled",
        "load",
        "alone",
        "alone.beside",
        "other",
        "weights",
    ]
    .into_iter()
    .filter(|name| named(name))
    .map(str::to_owned)
    .collect()
}

#[test]
fn a_changed_case_reaches_its_function_and_each_function_that_rests_on_it() {
    // `doubled` reads `weight` in a case, so `load` is reached through that case.
    let callers = ["weight", "doubled", "load", "alone.beside"];
    for (old, new) in [
        ("| small → 1", "| small → 3"),
        ("| small → 1\n  | large → 2", "| _ → 2"),
        (
            "| small → 1",
            "| small when weight(large) > 9 → 4\n  | small → 1",
        ),
    ] {
        let reached = reached_by(old, new);
        for caller in callers {
            assert!(
                reached.iter().any(|name| name == caller),
                "{caller}: {new}: {reached:?}"
            );
        }
        // A rule that reads the function leaves the function it is under as it is.
        for left in ["alone", "other", "weights"] {
            assert!(
                !reached.iter().any(|name| name == left),
                "{left}: {new}: {reached:?}"
            );
        }
    }
}

#[test]
fn a_changed_rule_reaches_the_function_it_is_under_and_its_callers() {
    let reached = reached_by("must then result > 0", "must then result > 1");
    let expected = [
        "weight",
        "weight.never_zero",
        "doubled",
        "load",
        "alone.beside",
    ];
    assert_eq!(reached, expected);
}
