//! A project imported whole: its folders, what they export, and the check of
//! the parts another design rests on.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignFile, DesignPath, Name, NodePath};
use fair_form::{FileOf, Format as _, LinedToml};
use fair_lang::{
    Declarations, Design, DesignText, ImportFile, ImportsFile, ImportsTable, LanguageVersion,
    Libraries, Std, TextSums, fixture, read_imports,
};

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

#[test]
fn design_check_reports_imports_broken_only_for_library_nodes_rested_on() {
    let broken_app = importing(
        &LIBRARY,
        "# fair
use extra.people.team { rota }
use extra.people.rest { spare }
fn use_spare(n: rota) → int = spare(n)
",
    );
    let errors = failing(&broken_app);
    assert!(
        errors.iter().any(|line| {
            line.contains("error[imports.broken]")
                && line.contains("people")
                && line.contains("rest.spare.never_empty")
        }),
        "{errors:?}"
    );
}

#[test]
fn transitive_library_check_follows_only_nodes_the_design_rests_on() {
    let std = std();
    let base_name = fair_base::fixed!(Name, "base");
    let mid_name = fair_base::fixed!(Name, "mid");
    let base = design(
        &std,
        &[
            ("project.fair", "# fair 1.0\n"),
            (
                "nums/nums.fair",
                "# fair
pub fn ok(n: int) → int = n + 1
  rule grows must then result > n
pub fn bad(n: int) → int = n - 1
  rule never_shrinks must then result ≥ n
",
            ),
        ],
    );
    let mid_std = std
        .with_imports([(&base_name, base.files())])
        .expect("base mounts");
    let mid = design(
        &mid_std,
        &[
            ("project.fair", "# fair 1.0\n"),
            (
                "wrap/wrap.fair",
                "# fair
use extra.base.nums { ok, bad }
pub fn good_wrap(n: int) → int = ok(n)
pub fn bad_wrap(n: int) → int = bad(n)
",
            ),
        ],
    );
    let mut libs = Libraries::new();
    libs.insert(base_name.clone(), base.files().clone(), BTreeSet::new());
    libs.insert(
        mid_name.clone(),
        mid.files().clone(),
        BTreeSet::from([base_name.clone()]),
    );
    let app_std = std.with_libraries(&libs).expect("libs mount");

    let clean_app = design(
        &app_std,
        &[(
            "app.fair",
            "# fair
use extra.mid.wrap { good_wrap }
fn use_good(n: int) → int = good_wrap(n)
",
        )],
    );
    assert_eq!(failing(&clean_app), Vec::<String>::new());

    let broken_app = design(
        &app_std,
        &[(
            "app.fair",
            "# fair
use extra.mid.wrap { bad_wrap }
fn use_bad(n: int) → int = bad_wrap(n)
",
        )],
    );
    let errors = failing(&broken_app);
    assert!(
        errors.iter().any(|line| {
            line.contains("error[imports.broken]")
                && line.contains("`base`")
                && line.contains("nums.bad.never_shrinks")
        }),
        "{errors:?}"
    );
}

#[test]
fn settings_reader_parses_imports_and_embeds_in_strict_caller_settings() {
    #[derive(serde::Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct ToolSettings {
        #[expect(
            dead_code,
            reason = "verified deserialization of caller field beside imports"
        )]
        mode: Option<String>,
        #[serde(default)]
        imports: ImportsTable,
    }
    let raw = FileOf::from(ImportsFile::read_bytes(
        b"mode = \"tooled\"\n\
          scratch_branch = \"fair/scratch\"\n\
          [models]\n\
          bodies = \"opus\"\n\
          [imports.people]\n\
          path = \"../people/design\"\n\
          version = \"1.0\"\n",
    ));
    let ok = read_imports(raw, &ImportFile::design()).expect("valid imports beside other keys");
    let spec = ok.get(&people()).expect("people entry");
    assert_eq!(spec.path(), std::path::Path::new("../people/design"));
    assert_eq!(spec.version(), LanguageVersion::CURRENT);
    assert_eq!(spec.path_line(), Some(6));
    assert_eq!(spec.version_line(), Some(7));

    let tool_toml = "mode = \"native\"\n[imports.people]\npath = \"../p\"\nversion = \"1.0\"\n";
    let lined = LinedToml::<ToolSettings>::read_bytes(tool_toml.as_bytes()).expect("reads");
    let (tool, line_at) = lined.parts();
    let embedded: BTreeMap<_, _> = tool
        .imports
        .read(&ImportFile::design(), line_at)
        .expect("ok");
    assert_eq!(embedded.len(), 1);
    assert!(LinedToml::<ToolSettings>::read_bytes(b"bogus = true\n").is_err());
}

#[test]
fn settings_reader_reports_exact_file_line_and_library_for_invalid_entries() {
    let parse = |text: &str| {
        let raw = FileOf::from(ImportsFile::read_bytes(text.as_bytes()));
        read_imports(raw, &ImportFile::design())
    };
    for (toml, expected_line, expected_parts) in [
        (
            "[imports.people]\npath = \"../p\"\nversion = \"1.0\"\nextra_key = true\n",
            Some(4),
            &["`design/meta/settings.toml`:4:", "people", "extra_key"][..],
        ),
        (
            "\n[imports.people]\npath = \"../p\"\n",
            Some(2),
            &[
                "`design/meta/settings.toml`:2:",
                "people",
                "missing `version`",
            ],
        ),
        (
            "[imports.people]\nversion = \"1.0\"\n",
            Some(1),
            &["`design/meta/settings.toml`:1:", "people", "missing `path`"],
        ),
        (
            "[imports.people]\npath = \"   \"\nversion = \"1.0\"\n",
            Some(2),
            &["`design/meta/settings.toml`:2:", "people", "empty path"],
        ),
        (
            "[imports.people]\npath = \"../p\"\nversion = \"one\"\n",
            Some(3),
            &["`design/meta/settings.toml`:3:", "people", "MAJOR.MINOR"],
        ),
        (
            "[imports.people]\npath = \"../p\"\nversion = 1.0\n",
            Some(3),
            &[
                "`design/meta/settings.toml`:3:",
                "people",
                "must be a string",
            ],
        ),
        (
            "[imports.\"bad-name\"]\npath = \"../p\"\nversion = \"1.0\"\n",
            Some(1),
            &["`design/meta/settings.toml`:1:", "bad-name"],
        ),
        (
            "[imports]\npeople = \"not-a-table\"\n",
            Some(2),
            &[
                "`design/meta/settings.toml`:2:",
                "people",
                "must be a table",
            ],
        ),
    ] {
        let err = parse(toml).expect_err(toml);
        assert_eq!(err.line(), expected_line, "{err}");
        let text = err.to_string();
        for part in expected_parts {
            assert!(text.contains(part), "expected `{part}` in `{text}`");
        }
    }
}

#[test]
fn text_sums_do_not_match_when_an_imported_library_changes() {
    let std = std();
    let app_for = |bound: &str| {
        let lib = design(
            &std,
            &[
                ("project.fair", "# fair 1.0\n"),
                (
                    "t/t.fair",
                    &format!("# fair\npub const limit: int = {bound}\n"),
                ),
            ],
        );
        let mounted = std
            .with_imports([(&people(), lib.files())])
            .expect("mounts");
        design(
            &mounted,
            &[(
                "app.fair",
                "# fair\nuse extra.people.t { limit }\nconst x: int = limit\n",
            )],
        )
    };
    let a = app_for("10");
    let a_same = app_for("10");
    let b = app_for("20");
    assert!(TextSums::of(&a).alike(&TextSums::of(&a_same)) > 0);
    assert_eq!(TextSums::of(&a).alike(&TextSums::of(&b)), 0);
}
