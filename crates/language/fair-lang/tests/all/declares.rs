//! What a design declares for a host to read: its deliverables with their
//! scopes and checks, the holds with what each selects, and the accepts read
//! against the declared codes.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{
    DeclaredCode, DesignFile, DesignHome, DesignPath, FolderPath, Located, RepoDir, StatedAt,
    StatedFinding, StatedSubject, TextFile,
};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{CheckName, CodeFolder, Declarations, Design, DesignText, Std, fixture};

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

/// The test's own words `text`, as a stating crate's.
fn stating(text: &str) -> fair_lang::FindingWords {
    fair_base::said!(text)
}

/// Std loaded over the language's test kinds and the kinds of finding `codes`.
fn std_with(codes: Vec<&'static [&'static DeclaredCode]>) -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, codes).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

/// The design of `files`, each a path under the design folder and its text, with
/// no ids table.
fn unkeyed(std: &Std, files: &[(&str, &str)]) -> Design {
    let fair = (files.iter()).map(|(path, text)| {
        let path = path.parse::<DesignPath>().expect("a design path");
        (DesignFile::fair(path), design_text(text))
    });
    Design::load(std, fair.collect())
}

/// The design of `files` with the ids table fmt mints for it, so each
/// deliverable has its key.
fn load(std: &Std, files: &[(&str, &str)]) -> Design {
    let unkeyed = unkeyed(std, files);
    let minted = unkeyed.minted(None).expect("it formats");
    let fair = (unkeyed.files().texts().iter())
        .filter(|(file, _)| file.as_fair().is_some())
        .map(|(file, text)| (DesignFile::from(file.clone()), text.clone()));
    let ids =
        (minted.files().get(&TextFile::Ids).cloned().flatten()).map(|ids| (DesignFile::IDS, ids));
    Design::load(std, fair.chain(ids).collect())
}

/// The codes of each finding the design's check gives, but for the ids table's.
fn codes(design: &Design) -> Vec<String> {
    let checked = design.check(Vec::new());
    let each = checked
        .findings()
        .iter()
        .map(|found| found.key().code.to_string());
    each.filter(|code| code != "names.no_row").collect()
}

/// The folder at `path` under the design folder.
fn folder(path: &str) -> FolderPath {
    path.parse::<FolderPath>().expect("a folder path")
}

#[test]
fn deliverables_resolve_on_their_folders_and_a_check_belongs_to_the_nearest() {
    let std = std_with(Vec::new());
    let design = load(
        &std,
        &[
            (
                "project.fair",
                "# fair 1.0\nvia deliver.workspace { path = \"..\", public = { lite } }\n\
                 deliver.check gate { program = \"sh\", args = [\"crates/gate.sh\"] }\n",
            ),
            (
                "lite/lite.fair",
                "# fair\nvia deliver.crate { path = \"../crates/lite\", ties_only = true }\n\
                 deliver.check test { program = \"cargo\", args = [\"test\"] }\n\
                 pub record job { key: text }\n",
            ),
            (
                "docs/docs.fair",
                "# fair\ndeliver.page guide { path = \"../docs/guide.md\", covers = { lite.job } }\n",
            ),
        ],
    );
    assert_eq!(codes(&design), Vec::<String>::new());
    let delivered = design.deliverables();
    let kinds: Vec<(String, FolderPath)> = (delivered.iter())
        .map(|one| (one.kind.to_string(), one.folder.clone()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("page".to_owned(), folder("docs")),
            ("crate".to_owned(), folder("lite")),
            ("workspace".to_owned(), folder("")),
        ]
    );
    let crate_kind = fair_base::fixed!(fair_lang::KindName, "crate");
    let lite = (delivered.iter()).find(|one| one.kind == crate_kind);
    let lite = lite.expect("the crate");
    assert!(lite.truth(&fixture::TIES_ONLY));
    let workspace = delivered.of(&fixture::WORKSPACE).next();
    let workspace = workspace.expect("the workspace");
    let members: std::collections::BTreeSet<FolderPath> = (delivered.members_of(workspace))
        .map(|member| member.deliverable().folder.clone())
        .collect();
    assert_eq!(&members, workspace.public());
    let owner = |name: &str| {
        let check = delivered.check(&name.parse::<CheckName>().expect("a check's name"));
        check.and_then(|check| check.of)
    };
    assert_eq!(owner("lite.test"), Some(lite.key));
    assert_eq!(owner("gate"), Some(workspace.deliverable().key));
}

/// A kind whose deliverables ship a folder ties name nothing of, derived from the parts of the design they cover.
static SUITE: fair_lang::KindDecl<fair_lang::PlainFolder, fair_lang::Covering> =
    fair_lang::KindDecl {
        name: fair_base::fixed!(fair_lang::KindName, "suite"),
        about: "a folder of files derived from the parts of the design it covers",
        fields: &[],
        scope: fair_lang::Covering,
        form: fair_lang::PlainFolder,
        codes: &[],
    };

#[test]
fn the_uncoded_entries_are_each_page_and_each_covering_plain_folder_not_ephemeral_and_an_ephemeral_page_stays()
 {
    let kinds = fair_lang::Kinds::new(vec![
        (&fixture::CRATE, Vec::new()),
        (&fixture::WORKSPACE, Vec::new()),
        (&fixture::PAGE, Vec::new()),
        (&SUITE, Vec::new()),
    ])
    .expect("the kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let design = load(
        &std,
        &[
            (
                "project.fair",
                "# fair 1.0\nvia deliver.workspace { path = \"..\", public = { lite } }\n\
                 deliver.suite derived { path = \"../suite\", covers = { lite.job } }\n\
                 deliver.suite scratch { path = \"../scratch\", covers = { lite.job }, ephemeral = true }\n",
            ),
            (
                "lite/lite.fair",
                "# fair\nvia deliver.crate { path = \"../crates/lite\" }\npub record job { key: text }\n",
            ),
            (
                "docs/docs.fair",
                "# fair\ndeliver.page guide { path = \"../docs/guide.md\", covers = { lite.job } }\n\
                 deliver.page notes { path = \"../docs/notes.md\", covers = { lite.job }, ephemeral = true }\n",
            ),
        ],
    );
    assert_eq!(codes(&design), Vec::<String>::new());
    let entries = design.deliverables().uncoded_entries();
    let file = |text: &str| fair_base::RepoEntry::File(text.parse().expect("a repository path"));
    let suite = "suite/".parse().expect("a repository folder");
    assert_eq!(
        entries,
        [
            file("docs/guide.md"),
            file("docs/notes.md"),
            fair_base::RepoEntry::Dir(suite)
        ]
    );
}

/// The codes a docs target states, as a target declares them.
#[derive(Clone, Copy, Debug, fair_base::Codes)]
#[codes(word = "docs")]
enum DocsCode {
    /// A page that states what its design no longer does.
    #[codes(code = "stale", severity = Warning)]
    Stale,
}

/// Each finding of the check of `files`, but for the ids table's, as its report line without its place, and whether any fails the check.
fn lines(files: &[(&str, &str)]) -> (Vec<String>, bool) {
    let design = load(&std_with(Vec::new()), files);
    let checked = design.check(Vec::new());
    let each: Vec<_> = (checked.findings().iter())
        .filter(|found| found.key().code.to_string() != "names.no_row")
        .collect();
    let fails = each.iter().any(|found| found.severity().fails());
    (
        each.into_iter().map(fair_lang::Finding::unplaced).collect(),
        fails,
    )
}

#[test]
fn a_stated_finding_with_an_undeclared_code_becomes_an_undeclared_finding() {
    let std = std_with(Vec::new());
    let design = load(
        &std,
        &[("project.fair", "# fair 1.0\nfn f(x: int) → int = x\n")],
    );
    let table = StatedAt::At(Located::whole(DesignFile::IDS));
    let finding = StatedFinding::new(
        DocsCode::Stale.declared(),
        table,
        StatedSubject::WHOLE,
        stating("stale"),
    );
    let checked = design.check(vec![finding]);
    let found: Vec<(String, bool)> = checked
        .findings()
        .iter()
        .map(|one| (one.key().code.to_string(), one.severity().is_error()))
        .collect();
    assert_eq!(found, [("std.undeclared".to_owned(), true)]);
}

#[test]
fn a_stated_row_finding_keeps_its_key_when_its_line_moves() {
    let std = std_with(vec![DocsCode::DECLARED]);
    let design = load(
        &std,
        &[("project.fair", "# fair 1.0\nfn f(x: int) → int = x\n")],
    );
    let at_line = |n| {
        StatedAt::At(Located {
            file: DesignFile::Ties,
            line: std::num::NonZeroU32::new(n),
        })
    };
    let row = fair_base::RowKey::of(&fair_base::fixed!(fair_base::Name, "row"));
    let row_a = StatedFinding::new(
        DocsCode::Stale.declared(),
        at_line(2),
        StatedSubject::row(row.clone()),
        stating("stale row"),
    );
    let row_b = StatedFinding::new(
        DocsCode::Stale.declared(),
        at_line(5),
        StatedSubject::row(row),
        stating("stale row"),
    );
    let whole_a = StatedFinding::new(
        DocsCode::Stale.declared(),
        at_line(2),
        StatedSubject::WHOLE,
        stating("stale line"),
    );
    let whole_b = StatedFinding::new(
        DocsCode::Stale.declared(),
        at_line(5),
        StatedSubject::WHOLE,
        stating("stale line"),
    );
    let placed = design.placed(vec![row_a, row_b, whole_a, whole_b]);
    assert_eq!(placed[0].key(), placed[1].key());
    assert_ne!(placed[0].to_string(), placed[1].to_string());
    assert_ne!(placed[2].key(), placed[3].key());
    assert_eq!(
        placed[2].key().without_line(),
        placed[3].key().without_line()
    );
}

#[test]
fn a_page_whose_path_names_no_markdown_file_is_left_out() {
    let std = std_with(Vec::new());
    let design = load(
        &std,
        &[
            (
                "project.fair",
                "# fair 1.0\ndeliver.page guide { path = \"../guide.txt\", covers = { run } }\nfn run(n: int) → int = n\n",
            ),
            (
                "docs/docs.fair",
                "# fair\nvia deliver.page { path = \"../README.md\" }\n",
            ),
        ],
    );
    assert_eq!(codes(&design), ["deliver.path"]);
    let files: Vec<String> = (design.deliverables().of(&fixture::PAGE))
        .map(|page| page.ships().to_string())
        .collect();
    assert_eq!(files, ["README.md"]);
}

#[test]
fn a_section_and_a_record_sharing_a_name_give_one_error_the_uses_rest_on() {
    let (lines, fails) = lines(&[(
        "a/x.fair",
        "# fair\nenum phase = idle | busy\nenum go_ev = go | stop\nenum tool = hammer | saw\n\
         section job\nrecord job { state: phase, pick: tool }\n\
         fn is_saw(j: job) = j.pick = tool.saw\n\
         component worker\n  var j: job\n  machine m over j.state on go_ev initial idle terminal busy otherwise stay\n    \
         idle on go → busy\n    rule r_saw must when go then state = idle\n",
    )]);
    assert!(fails);
    let twice = "`job` is declared twice: the section a.job has the name already";
    assert_eq!(
        lines,
        [
            "note[flows.unbrought] a.worker.m: nothing brings a.go_ev.go: no flow from the outside, send or timer raises it, and it carries no `via observed`".to_owned(),
            "note[flows.unbrought] a.worker.m: nothing brings a.go_ev.stop: no flow from the outside, send or timer raises it, and it carries no `via observed`".to_owned(),
            format!(
                "error[machines.undecided] a.worker.m: not asked, as it rests on an error: {twice}"
            ),
            format!("error[names.twice] a.job: {twice}"),
        ]
    );
}

#[test]
fn a_field_pattern_over_a_record_declared_twice_gives_no_missing_member() {
    let (lines, _) = lines(&[(
        "a/x.fair",
        "# fair\nsection job\nrecord job { n: int }\n\
         fn f(j: job) → int\n  | job { n = @k } → k\n",
    )]);
    assert_eq!(
        lines,
        [
            "error[names.twice] a.job: `job` is declared twice: the section a.job has the name already"
        ]
    );
}

#[test]
fn a_field_read_by_an_effect_a_machine_of_a_failed_instance_reaches_rests_on_its_error() {
    let (lines, _) = lines(&[(
        "a/x.fair",
        "# fair\nenum go_ev = go | stop\nenum st = idle | busy\nrecord job { n: int, state: st }\n\
         effect bump writes n\n  rule r_b must then n' = n + 1\n\
         component c\n  var j: nosuch\n  machine m over j.state on go_ev initial idle\n    idle on go → idle do bump\n",
    )]);
    assert_eq!(
        lines,
        [
            "note[flows.unbrought] a.c.m: nothing brings a.go_ev.go: no flow from the outside, send or timer raises it, and it carries no `via observed`",
            "note[flows.unbrought] a.c.m: nothing brings a.go_ev.stop: no flow from the outside, send or timer raises it, and it carries no `via observed`",
            "error[machines.undecided] a.c.m: not asked, as it rests on an error: `nosuch` names nothing in scope",
            "error[names.unresolved] a.c.j: `nosuch` names nothing in scope",
        ]
    );
}

#[test]
fn a_keyword_where_a_name_reads_says_how_to_write_it_as_a_name() {
    let words = |text: &str| -> Vec<String> {
        let design = unkeyed(&std_with(Vec::new()), &[("a/x.fair", text)]);
        let checked = design.check(Vec::new());
        (checked.findings().iter())
            .map(fair_lang::Finding::unplaced)
            .collect()
    };
    assert_eq!(
        words("# fair\nrecord given { n: int }\n"),
        [
            "error[parse.syntax]: this does not read here: `given`, where a name reads: `given` is a keyword, and a name spelled so is written `` `given` ``"
        ]
    );
    assert_eq!(
        words("# fair\nfn f(x: int) → int = given\n"),
        [
            "error[parse.syntax]: this does not read here: `given`, where a name, a number, a number with its unit, a text, `each`, `count`, `sum`, `min` reads among others: `given` is a keyword, and a name spelled so is written `` `given` ``"
        ]
    );
}

#[test]
fn a_crate_path_climbing_above_the_repository_says_where_it_leads() {
    let (climbing, _) = lines(&[(
        "a/x.fair",
        "# fair\nvia deliver.crate { path = \"../../elsewhere\" }\n",
    )]);
    assert_eq!(
        climbing,
        [
            "error[deliver.path]: the path \"../../elsewhere\" of this crate is read from design/ and climbs above the repository's top to ../elsewhere, outside the repository"
        ]
    );
    let (absolute, _) = lines(&[(
        "a/x.fair",
        "# fair\nvia deliver.crate { path = \"/elsewhere\" }\n",
    )]);
    assert_eq!(
        absolute,
        [
            "error[deliver.path]: the path \"/elsewhere\" of this crate is read from design/ and starts at /, outside the repository"
        ]
    );
}

/// The design of `files` whose folder sits at `home`, with its report
/// lines, but for the ids table's, and the folder each crate ships, in path
/// order.
fn lying_at(home: &str, files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let std = std_with(Vec::new());
    let top = load(&std, files);
    let home = DesignHome::at(RepoDir::named(home).expect("a directory"));
    let lying = top.files().clone().lying_at(home);
    let design = Design::load(&std, lying);
    let checked = design.check(Vec::new());
    let lines = (checked.findings().iter())
        .filter(|found| found.key().code.to_string() != "names.no_row")
        .map(ToString::to_string)
        .collect();
    let mut ships: Vec<String> = (design.deliverables().shipping::<CodeFolder>())
        .map(|one| one.ships().path_text().to_owned())
        .collect();
    ships.sort();
    (lines, ships)
}

#[test]
fn a_deliverables_path_is_read_from_the_design_folder_wherever_it_sits() {
    for (home, up) in [
        ("design", ".."),
        ("models/design", "../.."),
        ("a/b/design", "../../.."),
    ] {
        let text = format!("# fair\nvia deliver.crate {{ path = \"{up}/crates/x\" }}\n");
        let (lines, ships) = lying_at(home, &[("a/x.fair", &text)]);
        assert_eq!(lines, Vec::<String>::new(), "{home}");
        assert_eq!(ships, ["crates/x"], "{home}");
    }
}

#[test]
fn a_finding_of_a_design_below_the_top_names_its_file_from_the_top() {
    for (home, up, named) in [
        ("design", "../..", ""),
        ("models/design", "../../..", "models/design/"),
        ("a/b/design", "../../../..", "a/b/design/"),
    ] {
        let text = format!("# fair\nvia deliver.crate {{ path = \"{up}/elsewhere\" }}\n");
        let (lines, ships) = lying_at(home, &[("a/x.fair", &text)]);
        assert_eq!(
            lines,
            [format!(
                "error[deliver.path] {named}a/x.fair:2: the path \"{up}/elsewhere\" of this crate is read from {home}/ and climbs above the repository's top to ../elsewhere, outside the repository"
            )]
        );
        assert_eq!(ships, Vec::<String>::new());
    }
}

#[test]
fn a_findings_design_file_has_its_path_from_the_top() {
    let std = std_with(Vec::new());
    let text = "# fair\nvia deliver.crate { path = \"/elsewhere\" }\n";
    let files = load(&std, &[("a/x.fair", text)]).files().clone();
    for (home, path) in [
        ("design", "design/a/x.fair"),
        ("models/design", "models/design/a/x.fair"),
    ] {
        let home = DesignHome::at(RepoDir::named(home).expect("a directory"));
        let design = Design::load(&std, files.clone().lying_at(home));
        let checked = design.check(Vec::new());
        let found = (checked.findings().iter())
            .find(|found| found.key().code.to_string() == "deliver.path")
            .expect("the path is left out");
        let held = found.repository_path().expect("a design file");
        assert_eq!(held.as_str(), path);
    }
}

#[test]
fn a_deliverable_in_its_designs_own_folder_below_the_top_is_left_out() {
    let files = [("a/x.fair", "# fair\nvia deliver.crate { path = \"src\" }\n")];
    let (lines, ships) = lying_at("models/design", &files);
    assert_eq!(
        lines,
        [
            "error[deliver.path] models/design/a/x.fair:2: the path \"src\" of this crate lies in models/design/, the design's own folder: a deliverable's path lies outside it"
        ]
    );
    assert_eq!(ships, Vec::<String>::new());
}

#[test]
fn an_edit_of_a_design_below_the_top_keeps_its_folder() {
    let std = std_with(Vec::new());
    let text = "# fair\nvia deliver.crate { path = \"../../crates/x\" }\n";
    let home = DesignHome::at(RepoDir::named("models/design").expect("a directory"));
    let files = load(&std, &[("a/x.fair", text)]).files().clone();
    let design = Design::load(&std, files.lying_at(home.clone()));
    let y = RepoDir::named("crates/y").expect("a folder");
    let line = (std.kinds().declared(&fixture::CRATE))
        .expect("the crate kind")
        .line(&home, &y, &[]);
    let path = "b/y.fair".parse::<DesignPath>().expect("a design path");
    let edit = design
        .add_lines(&BTreeMap::from([(path, vec![line])]))
        .expect("the line is added");
    assert_eq!(edit.after().files().home(), &home);
    assert!(
        (edit.after().deliverables().shipping::<CodeFolder>()).any(|one| *one.ships() == y),
        "the line made reads back as its folder"
    );
}

#[test]
fn named_code_deliverables_split_one_conceptual_folder() {
    let std = std_with(Vec::new());
    let design = load(
        &std,
        &[
            (
                "project.fair",
                "# fair 1.0\n\
                 deliver.crate pkg_a { path = \"../crates/a\", reach = internals, covers = { domain.alpha } }\n\
                 deliver.crate pkg_b { path = \"../crates/b\", reach = internals, covers = { domain.beta } }\n",
            ),
            (
                "domain/domain.fair",
                "# fair\n\
                 section alpha\n\
                 pub fn a_fn(x: int) → int = x + 1\n\
                 section beta\n\
                 pub fn b_fn(x: int) → int = x + 2\n",
            ),
        ],
    );
    assert_eq!(codes(&design), Vec::<String>::new());
    let delivered = design.deliverables();
    let crates: Vec<_> = delivered.of(&fixture::CRATE).collect();
    assert_eq!(crates.len(), 2);
    let pkg_a = crates
        .iter()
        .find(|c| c.ships().to_string() == "crates/a/")
        .expect("pkg_a");
    let pkg_b = crates
        .iter()
        .find(|c| c.ships().to_string() == "crates/b/")
        .expect("pkg_b");
    let a_fn = design
        .resolve(&"domain.a_fn".parse().expect("a_fn"))
        .expect("a_fn key");
    let b_fn = design
        .resolve(&"domain.b_fn".parse().expect("b_fn"))
        .expect("b_fn key");
    assert!(
        design.holds_part(
            pkg_a.deliverable(),
            design
                .part(&fair_base::PartKey::Section(a_fn))
                .expect("part")
        )
    );
    assert!(
        !design.holds_part(
            pkg_a.deliverable(),
            design
                .part(&fair_base::PartKey::Section(b_fn))
                .expect("part")
        )
    );
    assert!(
        design.holds_part(
            pkg_b.deliverable(),
            design
                .part(&fair_base::PartKey::Section(b_fn))
                .expect("part")
        )
    );
    assert!(
        !design.holds_part(
            pkg_b.deliverable(),
            design
                .part(&fair_base::PartKey::Section(a_fn))
                .expect("part")
        )
    );
}

#[test]
fn a_check_field_reads_the_kinds_and_codes_it_names() {
    let std = std_with(Vec::new());
    let page = |codes: &str| {
        format!(
            "# fair 1.0\ndeliver.page guide {{ path = \"../guide.md\", covers = {{ run }}, findings = {{ {codes} }} }}\nfn run(n: int) → int = n\n"
        )
    };
    let design = load(&std, &[("project.fair", &page("steps.breaks, steps"))]);
    assert_eq!(codes(&design), Vec::<String>::new());
    let delivered = design.deliverables();
    let guide = delivered.of(&fixture::PAGE).next().expect("the page");
    let mut named: Vec<String> = (guide.deliverable().checks(&fixture::FINDINGS).iter())
        .map(ToString::to_string)
        .collect();
    named.sort();
    assert_eq!(named, ["steps", "steps.breaks"]);
}

#[test]
fn a_check_field_entry_that_names_no_check_is_a_names_check_finding() {
    let std = std_with(Vec::new());
    let text = "# fair 1.0\ndeliver.page guide { path = \"../guide.md\", covers = { run }, findings = { nosuch.code } }\nfn run(n: int) → int = n\n";
    let design = unkeyed(&std, &[("project.fair", text)]);
    let found = codes(&design);
    assert_eq!(
        found.iter().filter(|code| *code == "names.check").count(),
        1
    );
}

#[test]
fn a_check_whose_program_does_not_compute_is_not_dropped_in_silence() {
    // `len(l)` stops at the depth of calls, and the check is named `design`.
    let members = vec!["1"; 100].join(", ");
    let text = format!(
        "# fair 1.0\nconst l: list[int] = [{members}]\n\
         fn len(xs: list[int]) → int\n  | [] → 0\n  | [_, ...@r] → 1 + len(r)\n\
         fn program(n: int) → text\n  | _ when len(l) < 100 → \"make\"\n  | _ → \"cargo\"\n\
         deliver.check design {{ program = program(0), args = [\"test\"] }}\n"
    );
    let std = std_with(Vec::new());
    let design = load(&std, &[("project.fair", &text)]);
    let found = codes(&design);
    assert_eq!(found, ["deliver.undecided"]);
}

#[test]
fn project_fair_requires_exact_language_version_and_child_files_stay_plain() {
    let std = std_with(Vec::new());
    let ok = load(
        &std,
        &[
            ("project.fair", "# fair 1.0\n"),
            ("sub/sub.fair", "# fair\npub const x: int = 1\n"),
        ],
    );
    assert_eq!(codes(&ok), Vec::<String>::new());
    assert_eq!(ok.version(), Some(fair_lang::LanguageVersion::CURRENT));

    let missing = unkeyed(&std, &[("project.fair", "# fair\nconst x: int = 1\n")]);
    assert_eq!(codes(&missing), ["parse.version"]);
    assert_eq!(missing.version(), None);

    let mismatched = unkeyed(&std, &[("project.fair", "# fair 2.0\nconst x: int = 1\n")]);
    assert_eq!(codes(&mismatched), ["parse.version"]);
    assert_eq!(mismatched.version(), None);
}

/// A second code-folder kind, to test two deliverables on one folder sharing a place form.
static OTHER_CRATE: fair_lang::KindDecl<CodeFolder, fair_lang::Covering> = fair_lang::KindDecl {
    name: fair_base::fixed!(fair_lang::KindName, "other_crate"),
    about: "another code-folder kind",
    fields: &[],
    scope: fair_lang::Covering,
    form: CodeFolder,
    codes: &[],
};

#[test]
fn deliverables_check_reports_place_path_check_and_import() {
    let kinds = fair_lang::Kinds::new(vec![
        (&fixture::CRATE, Vec::new()),
        (&OTHER_CRATE, Vec::new()),
        (&fixture::WORKSPACE, Vec::new()),
        (&fixture::PAGE, Vec::new()),
    ])
    .expect("kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("unique codes");
    let std = Std::load(&declarations).expect("std loads");

    // 1. deliver.place: two code-folder deliverables on one folder.
    let place = load(
        &std,
        &[(
            "pkg/pkg.fair",
            "# fair\nvia deliver.crate { path = \"../crates/a\" }\n\
             via deliver.other_crate { path = \"../crates/b\" }\n",
        )],
    );
    assert_eq!(codes(&place), ["deliver.place"]);

    // 2. deliver.path: path outside repository.
    let bad_path = load(
        &std,
        &[(
            "pkg/pkg.fair",
            "# fair\nvia deliver.crate { path = \"/abs\" }\n",
        )],
    );
    assert_eq!(codes(&bad_path), ["deliver.path"]);

    // 3. deliver.check: check taking the design check's name `design`.
    let bad_check = load(
        &std,
        &[(
            "project.fair",
            "# fair 1.0\ndeliver.check design { program = \"cargo\", args = [\"test\"] }\n",
        )],
    );
    assert_eq!(codes(&bad_check), ["deliver.check"]);

    // 4. deliver.import: importing a private member of another group fails and names
    // the importing folder, the imported folder, and the group at the `use` line.
    let private_import = load(
        &std,
        &[
            (
                "ws/ws.fair",
                "# fair\nvia deliver.workspace { path = \"../crates/ws\", public = {} }\n",
            ),
            (
                "ws/priv_crate/lib.fair",
                "# fair\nvia deliver.crate { path = \"../crates/priv\" }\npub const v: int = 1\n",
            ),
            ("ok/ok.fair", "# fair\npub const u: int = 0\n"),
            (
                "caller/caller.fair",
                "# fair\nuse ok { u }\nuse ws.priv_crate { v }\npub const c: int = u + v\n",
            ),
        ],
    );
    let checked = private_import.check(Vec::new());
    let import_findings: Vec<_> = checked
        .findings()
        .iter()
        .filter(|f| f.key().code.to_string() != "names.no_row")
        .collect();
    assert_eq!(import_findings.len(), 1, "{import_findings:#?}");
    assert_eq!(import_findings[0].key().code.to_string(), "deliver.import");
    let rendered = import_findings[0].to_string();
    assert!(
        rendered.contains("caller/caller.fair:3"),
        "expected finding on the `use` line: {rendered}"
    );
    assert!(
        rendered.contains("design/caller/")
            && rendered.contains("design/ws/priv_crate/")
            && rendered.contains("design/ws/"),
        "expected importing folder, imported folder, and group in: {rendered}"
    );

    // Allowed when the workspace names the member in `public`, or inside the same group.
    let public_import = load(
        &std,
        &[
            (
                "ws/ws.fair",
                "# fair\nvia deliver.workspace { path = \"../crates/ws\", public = { priv_crate } }\n",
            ),
            (
                "ws/priv_crate/lib.fair",
                "# fair\nvia deliver.crate { path = \"../crates/priv\" }\npub const v: int = 1\n",
            ),
            (
                "ws/peer/lib.fair",
                "# fair\nvia deliver.crate { path = \"../crates/peer\" }\nuse ws.priv_crate { v }\npub const p: int = v\n",
            ),
            (
                "caller/caller.fair",
                "# fair\nuse ws.priv_crate { v }\npub const c: int = v\n",
            ),
        ],
    );
    assert_eq!(codes(&public_import), Vec::<String>::new());
}
