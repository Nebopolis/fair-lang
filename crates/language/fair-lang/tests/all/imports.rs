//! A project imported whole: its folders, what they export, and the check of
//! the parts another design rests on.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeSet;

use fair_base::{DesignFile, DesignPath, Name, NodePath};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TEAM: &str = "# fair
pub type rota = int where 4 ≤ self ∧ self ≤ 6
fn hidden(n: rota) → int = n
";

const REST: &str = "# fair
use team { rota }
pub fn spare(n: rota) → int = n - 4
  rule never_empty must then result ≥ 1
pub fn doubled(n: team.rota) → int = n + n
  rule grows must then result ≥ n
";

const LIBRARY: [(&str, &str); 3] = [
    ("project.fair", "# fair 1.0\n"),
    ("team/team.fair", TEAM),
    ("rest/rest.fair", REST),
];

fn std() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn people() -> Name {
    fair_base::fixed!(Name, "people")
}

fn path(text: &str) -> DesignPath {
    text.parse().expect("design path")
}

fn design(std: &Std, files: &[(&str, &str)]) -> Design {
    let read = |text: &str| DesignText::read_bytes(text.as_bytes()).expect("design text");
    let entries = (files.iter()).map(|(at, text)| (DesignFile::fair(path(at)), read(text)));
    let loaded = Design::load(std, entries.collect());
    (loaded.keyed_whole(None).expect("the design reads")).expect("fmt mints its keys")
}

fn importing(library: &[(&str, &str)], text: &str) -> Design {
    let std = std();
    let library = design(&std, library);
    let mounted = std.with_imports([(&people(), library.files())]);
    design(&mounted.expect("the import reads"), &[("app.fair", text)])
}

fn failing(design: &Design) -> Vec<String> {
    (design.check(Vec::new()).findings().iter())
        .filter(|found| found.severity().fails())
        .map(ToString::to_string)
        .collect()
}

fn named(paths: &[&str]) -> BTreeSet<NodePath> {
    (paths.iter())
        .map(|path| path.parse().expect("node path"))
        .collect()
}

#[test]
fn an_imported_project_keeps_its_folders_and_reads_its_own_names() {
    let app = importing(
        &LIBRARY,
        "# fair
use extra.people.team { rota }
use extra.people.rest { doubled }
fn both(n: rota) → int = doubled(n)
  rule at_least_eight must then result ≥ 8
",
    );
    assert_eq!(failing(&app), Vec::<String>::new());
    assert_eq!(
        app.rests_on(&people()),
        named(&["team.rota", "rest.doubled"])
    );
}

#[test]
fn a_node_an_imported_folder_does_not_export_is_not_seen() {
    let app = importing(
        &LIBRARY,
        "# fair
use extra.people.team { hidden }
fn read(n: int) → int = hidden(4)
",
    );
    assert!(
        failing(&app).iter().any(|line| line.contains("private")),
        "{:?}",
        failing(&app)
    );
}

#[test]
fn a_broken_claim_is_found_for_a_reader_of_its_node_alone() {
    let library = design(&std(), &LIBRARY);
    let on = |paths: &[&str]| -> Vec<String> {
        (library.findings_on(&named(paths)).expect("the paths name"))
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(on(&["rest.doubled"]), Vec::<String>::new());
    let broken = on(&["rest.spare"]);
    assert!(
        matches!(&broken[..], [one] if one.contains("rest.spare.never_empty")),
        "{broken:?}"
    );
}

#[test]
fn a_rule_that_states_an_open_function_is_checked_for_its_readers_alone() {
    let open = "# fair
pub fn guess(n: int) → int
pub fn around(n: int) → int = guess(n) + 1
rule never_both must then ∀ n ∈ int · guess(n) > 0 ∧ guess(n) < 0
";
    let library = design(&std(), &[LIBRARY[1], LIBRARY[2], ("open/open.fair", open)]);
    let states = |path: &str| {
        let found = (library.findings_on(&named(&[path]))).expect("the path names");
        (found.iter()).any(|one| one.to_string().contains("open.never_both"))
    };
    assert!(states("open.around"));
    assert!(!states("rest.doubled"));
}

#[test]
fn a_rule_over_the_model_of_an_imported_project_is_not_asked_of_the_importer() {
    let counts = "# fair
rule has_flows must then ∃ f ∈ flows · f.from ≠ f.to
";
    let library = [LIBRARY[1], LIBRARY[2], ("counts/counts.fair", counts)];
    let breaks = |found: Vec<String>| found.iter().any(|one| one.contains("counts.has_flows"));
    assert!(breaks(failing(&design(&std(), &library))));
    let app = "# fair
use extra.people.team { rota }
fn twice(n: rota) → int = n + n
  rule at_least_eight must then result ≥ 8
";
    assert_eq!(failing(&importing(&library, app)), Vec::<String>::new());
}

#[test]
fn a_false_law_is_found_for_every_reader() {
    let law = "# fair
pub fn small(a: int, b: int) → bool = a × b ≤ 5
  via law
";
    let library = design(&std(), &[LIBRARY[1], LIBRARY[2], ("laws/laws.fair", law)]);
    let found = (library.findings_on(&named(&["rest.doubled"]))).expect("the path names");
    assert!(
        found
            .iter()
            .any(|one| one.to_string().contains("laws.small")),
        "{found:?}"
    );
}
