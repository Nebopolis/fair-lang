use std::path::Path;

use clap::{CommandFactory as _, Parser as _};
use fair_form::Whole;
use fair_os::{Scratch, WholeFile as _};

use super::{KeptChecks, Outcome, run};
use crate::cli::Cli;

/// Every command that reads a design, with `@` for the design folder.
const READERS: &[&[&str]] = &[
    &["check", "@"],
    &["fmt", "@"],
    &["fmt", "@", "--check"],
    &["check", "@", "--probes"],
    &["write-traces", "@", "traces-of-no-design.jsonl"],
    &["surface", "@"],
    &["questions", "@"],
    &["obligations", "@"],
    &["audit", "@"],
    &["show", "m", "--dir", "@"],
    &["refs", "m", "--dir", "@"],
    &["interface", "--dir", "@"],
    &["grants", "m", "--dir", "@"],
    &["shape", "@"],
    &["untyped", "@"],
    &["same", "@", "--base", "@"],
    &["poke", "@"],
    &["walk", "@"],
    &["map", "@"],
    &["map", "@", "--unproved"],
    &["blind", "@", "copy-of-no-design"],
    &["open", "@"],
    &["explain", "m", "--dir", "@"],
    &["profile", "--dir", "@"],
    &["render", "m", "--dir", "@"],
];

const NO_DESIGN_READ: &[&str] = &["reference", "version"];

const DESIGN: &str = "\
# fair 1.0
enum st = idle | busy
enum ev = go
record item { state: st }
var it: item
machine m over it.state on ev initial idle terminal busy otherwise refuse
  idle on go → busy
";

fn write(at: &Path, text: &str) {
    fair_os::Disk::make_dir(at.parent().unwrap()).unwrap();
    at.write_whole(&Whole(text.to_owned())).unwrap();
}

/// Whether the command passed, with what it printed, or why it did not run,
/// after what it said of that.
fn fair(words: &[&str], dir: &Path) -> Result<(bool, String), String> {
    fair_from(None, words, dir)
}

/// As [`fair`], with what earlier checks showed in `kept`.
fn fair_from(
    kept: Option<KeptChecks>,
    words: &[&str],
    dir: &Path,
) -> Result<(bool, String), String> {
    let dir = dir.display().to_string();
    let words = words.iter().map(|word| match *word {
        "@" => dir.as_str(),
        word => word,
    });
    let cli = Cli::try_parse_from(std::iter::once("fair").chain(words)).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    match run(cli.command, kept, &mut out, &mut err) {
        Ok(outcome) => {
            out.extend(err);
            let said = out.iter().map(|byte| char::from(*byte)).collect();
            Ok((matches!(outcome, Outcome::Pass), said))
        }
        Err(why) => {
            let said: String = err.iter().map(|byte| char::from(*byte)).collect();
            Err(format!("{said}{why}"))
        }
    }
}

#[test]
fn every_command_that_reads_a_design_refuses_a_folder_that_holds_none() {
    for command in Cli::command().get_subcommands() {
        let name = command.get_name();
        assert!(
            NO_DESIGN_READ.contains(&name) || READERS.iter().any(|words| words[0] == name),
            "`{name}` is in neither table"
        );
    }
    let scratch = Scratch::new().unwrap();
    let empty = scratch.path().join("empty");
    write(&empty.join("README.md"), "");
    let project = scratch.path().join("project");
    write(&project.join("design/x.fair"), DESIGN);
    for words in READERS {
        for (dir, said) in [
            (scratch.path().join("gone"), "the folder is not there"),
            (empty.clone(), "it holds no .fair file"),
            (project.clone(), "project/design"),
        ] {
            let why = fair(words, &dir).unwrap_err();
            assert!(
                why.starts_with("no design in ")
                    && why.contains(&dir.display().to_string())
                    && why.contains(said),
                "{words:?}: {why}"
            );
        }
    }
    assert!(!fair_os::Disk::exists(&project.join("meta")));
}

#[test]
fn a_command_that_leaves_a_file_out_names_it_and_does_not_pass() {
    let scratch = Scratch::new().unwrap();
    let design = scratch.path().join("design");
    write(&design.join("x.fair"), DESIGN);
    fair(&["fmt", "@"], &design).unwrap();
    write(&design.join("broken.fair"), "# fair\nfn (\n");
    for words in READERS {
        let said = match fair(words, &design) {
            Ok((passed, said)) => {
                assert!(!passed, "{words:?} passed: {said}");
                said
            }
            Err(why) => why,
        };
        assert!(said.contains("broken.fair"), "{words:?}: {said}");
    }
}

#[test]
fn a_check_starts_from_what_an_earlier_one_of_nearly_the_same_text_showed() {
    let scratch = Scratch::new().unwrap();
    let records = scratch.path().join("kept");
    let check = |words: &[&str], dir: &Path| {
        let kept = KeptChecks::in_dir(records.clone()).unwrap();
        fair_from(kept, words, dir).unwrap()
    };
    let rules = |second: &str| {
        format!(
            "# fair\nrule r_order must then ∀ a, b ∈ int · a < b ⇒ ¬ (b < a)\n\
             rule r_most must then ∀ n ∈ int · n > 2 ⇒ {second}\n"
        )
    };
    let [first, copy] = ["one", "two"].map(|dir| scratch.path().join(dir));
    write(&first.join("x.fair"), &rules("n > 1"));
    fair(&["fmt", "@"], &first).unwrap();
    let ids = fair_os::Disk::read::<Whole>(&first.join("meta/ids.tsv")).unwrap();
    let Whole(ids) = ids.present().unwrap().unwrap();
    write(&copy.join("meta/ids.tsv"), &ids);
    write(&copy.join("x.fair"), &rules("n > 5"));
    let taken = "goals stand as an earlier check found";

    let (passed, said) = check(&["check", "@"], &first);
    assert!(passed && !said.contains(taken), "{said}");
    let (passed, said) = check(&["check", "@"], &copy);
    assert!(!passed && said.contains(taken), "{said}");
    assert!(said.contains("\n1 of "), "{said}");
    let (_, fresh) = check(&["check", "@", "--fresh"], &copy);
    assert!(said.starts_with(&fresh), "{fresh}{said}");
    let (_, limited) = check(&["check", "@", "--work-limit", "1000"], &first);
    assert!(!limited.contains(taken), "{limited}");

    for record in fair_os::Disk::list(&records).unwrap().unwrap() {
        write(&record.path().join("shown.json"), "{");
    }
    write(&records.join("stray"), "");
    let (passed, said) = check(&["check", "@"], &first);
    assert!(passed && said.contains("every goal is asked"), "{said}");
    let (_, said) = check(&["check", "@"], &first);
    assert!(said.contains("\n2 of "), "{said}");
    // The record of the copy goes once a check meets it.
    let (_, said) = check(&["check", "@"], &copy);
    assert!(said.contains("every goal is asked"), "{said}");
    let (_, said) = check(&["check", "@"], &copy);
    assert!(said.contains("\n1 of "), "{said}");
}

#[test]
fn the_parts_of_a_check_find_each_broken_goal_once_between_them_and_keep_nothing() {
    let scratch = Scratch::new().unwrap();
    let records = scratch.path().join("kept");
    let design = scratch.path().join("design");
    let rules = (0..7).map(|n| {
        let least = if n % 3 == 0 { n + 1 } else { n - 1 };
        format!("rule r_{n} must then ∀ a ∈ int · a > {n} ⇒ a > {least}\n")
    });
    let text: Vec<String> = std::iter::once("# fair\n".to_owned())
        .chain(rules)
        .collect();
    write(&design.join("x.fair"), &text.concat());
    fair(&["fmt", "@"], &design).unwrap();
    let broken = |words: &[&str]| {
        let kept = KeptChecks::in_dir(records.clone()).unwrap();
        let (passed, said) = fair_from(kept, words, &design).unwrap();
        let lines = said.lines().filter(|line| line.starts_with("error["));
        let found: Vec<String> = lines.map(str::to_owned).collect();
        assert_eq!(passed, found.is_empty(), "{words:?}: {said}");
        found
    };
    for count in 1..=8 {
        let parts = (1..=count).map(|nth| format!("{nth}/{count}"));
        let mut found: Vec<String> = parts
            .flat_map(|part| broken(&["check", "@", "--part", &part]))
            .collect();
        assert!(!fair_os::Disk::exists(&records), "{count}");
        found.sort();
        let mut whole = broken(&["check", "@", "--fresh"]);
        whole.sort();
        assert_eq!(whole.len(), 3, "{whole:?}");
        assert_eq!(found, whole, "{count}");
    }
    for part in ["0/4", "5/4", "1/0", "4", "a/4"] {
        let words = ["fair", "check", "design", "--part", part];
        assert!(Cli::try_parse_from(words).is_err(), "{part}");
    }
}

#[test]
fn a_kept_check_stands_for_each_program_of_its_source_alone() {
    let scratch = Scratch::new().unwrap();
    let (records, design) = (scratch.path().join("kept"), scratch.path().join("design"));
    write(
        &design.join("x.fair"),
        "# fair\nrule r_order must then ∀ a, b ∈ int · a < b ⇒ ¬ (b < a)\n",
    );
    fair(&["fmt", "@"], &design).unwrap();
    let starts_from_kept = |kept: Option<KeptChecks>| {
        let (passed, said) = fair_from(kept, &["check", "@"], &design).unwrap();
        assert!(passed, "{said}");
        said.contains("goals stand as an earlier check found")
    };
    let of_source = |source: &str| Some(KeptChecks::of_source(records.clone(), source));
    let of_program = || KeptChecks::in_dir(records.clone()).unwrap();

    assert!(!starts_from_kept(of_source("one")));
    assert!(starts_from_kept(of_source("one")));
    assert!(!starts_from_kept(of_source("two")));
    assert!(!starts_from_kept(of_program()));
    assert!(starts_from_kept(of_program()));
}

#[test]
fn a_command_that_read_a_design_says_how_much() {
    let scratch = Scratch::new().unwrap();
    let design = scratch.path().join("design");
    write(&design.join("x.fair"), DESIGN);
    for (words, said) in [
        (&["fmt", "@"][..], "read 1 .fair files, "),
        (
            &["fmt", "@", "--check"],
            "read 1 .fair files, 0 files to change",
        ),
        (&["check", "@"], " notes in 1 .fair files"),
        (&["check", "@", "--json"], "\"files\":1"),
        (&["same", "@", "--base", "@"], "summary: 0 nodes changed"),
    ] {
        let (passed, printed) = fair(words, &design).unwrap();
        assert!(passed && printed.contains(said), "{words:?}: {printed}");
    }
}

#[test]
fn an_argument_that_matches_nothing_is_refused() {
    let scratch = Scratch::new().unwrap();
    let design = scratch.path().join("design");
    write(&design.join("x.fair"), DESIGN);
    let trace = scratch.path().join("empty.jsonl");
    write(&trace, "# fair-trace 1\n");
    let trace = trace.display().to_string();
    for (words, said) in [
        (&["check", "@", "nope"][..], "`nope` names no node"),
        (&["profile", "nope", "--dir", "@"], "`nope` matches "),
        (&["render", "--dir", "@"], "no node or folder is named"),
        (&["check", "@", "--probes"], "no probe in "),
        (&["check", "@", "--traces", &trace], "no trace event in "),
    ] {
        let why = fair(words, &design).unwrap_err();
        assert!(why.contains(said), "{words:?}: {why}");
    }
}

/// A design in a folder of its own that adds `more` to [`DESIGN`], with the folder that holds it.
fn design_with(more: &str) -> (Scratch, std::path::PathBuf) {
    let scratch = Scratch::new().unwrap();
    let design = scratch.path().join("design");
    write(&design.join("x.fair"), &format!("{DESIGN}{more}"));
    (scratch, design)
}

#[test]
fn a_check_that_rejects_unregistered_deliverables_fails_on_one() {
    let (_scratch, design) = design_with("deliver.service api { path = \"../api\" }\n");
    fair(&["fmt", "@"], &design).unwrap();
    let (passed, said) = fair(&["check", "@"], &design).unwrap();
    assert!(passed, "{said}");
    let (passed, said) = fair(&["check", "@", "--strict-deliverables"], &design).unwrap();
    assert!(
        !passed && said.contains("`service` names nothing"),
        "{said}"
    );
}

#[test]
fn coverage_is_required_only_of_what_can_cover() {
    let parsed = |more: &[&str]| {
        let words = ["fair", "check", "design", "--require-coverage"];
        Cli::try_parse_from(words.iter().chain(more)).map(|_| ())
    };
    let why = parsed(&[]).unwrap_err().to_string();
    assert!(
        why.contains("--traces") && why.contains("--probes"),
        "{why}"
    );
    for covers in [
        &["--traces", "t.jsonl"][..],
        &["--probes"],
        &["--probes-dir", "probes"],
        &["--write-probes"],
    ] {
        assert!(parsed(covers).is_ok(), "{covers:?}");
    }
}

#[test]
fn a_probe_that_did_not_run_covers_no_node() {
    let (scratch, design) = design_with(
        "use std.observed { observed, outside }\ncomponent host\n  via outside\n\
         fn seen → int ∈ int where self ≥ 1\n  via observed { of = host }\n",
    );
    fair(&["fmt", "@"], &design).unwrap();
    let probe = |command: &str| {
        write(
            &scratch.path().join("verify/probes/one.toml"),
            &format!(
                "name = \"p\"\nnode = \"seen\"\nmetric = \"m\"\n\
                 command = \"{command}\"\nallow_unavailable = true\n"
            ),
        );
        fair(&["check", "@", "--probes", "--require-coverage"], &design).unwrap()
    };
    let (passed, said) = probe("true");
    assert!(passed && said.contains("grounded 1/1"), "{said}");
    for absent in ["no-such-program", "false"] {
        let (passed, said) = probe(absent);
        let uncovered = said.contains("uncovered observed node `seen`");
        assert!(!passed && uncovered, "{absent}: {said}");
    }
}

/// The trace of the one step [`DESIGN`] allows, which leaves `next`.
fn trace_to(scratch: &Scratch, next: &str) -> String {
    let trace = scratch.path().join("trace.jsonl");
    let step = "{\"machine\":\"m\",\"state\":\"idle\",\"event\":\"go\",\"next\":";
    write(&trace, &format!("# fair-trace 1\n{step}\"{next}\"}}\n"));
    trace.display().to_string()
}

#[test]
fn a_step_that_departs_fails_the_check_and_is_no_finding_of_the_design() {
    let (scratch, design) = design_with("");
    fair(&["fmt", "@"], &design).unwrap();
    let clean = "summary: 0 errors, 0 warnings";
    for (next, passes, ends) in [
        ("busy", true, "conformant"),
        ("idle", false, "departs from the design on 1 lines"),
    ] {
        let trace = trace_to(&scratch, next);
        let (passed, said) = fair(&["check", "@", "--traces", &trace], &design).unwrap();
        assert!(passed == passes && said.contains(clean), "{next}: {said}");
        let (findings, compared) = said.split_once(clean).unwrap();
        assert!(compared.contains(ends), "{next}: {said}");
        assert!(!findings.contains("[trace]"), "{next}: {said}");
    }
}

#[test]
fn a_design_with_an_error_is_compared_with_nothing_and_fails_even_where_the_scope_is_clean() {
    let (scratch, design) = design_with("");
    write(
        &design.join("jobs/jobs.fair"),
        "# fair\nconst n: int = missing\n",
    );
    fair(&["fmt", "@"], &design).unwrap();
    let trace = trace_to(&scratch, "idle");
    for scope in [&[][..], &["m"]] {
        let words = [&["check", "@"], scope, &["--traces", &trace]].concat();
        let (passed, said) = fair(&words, &design).unwrap();
        let refused = said.contains("nothing is compared while the design has an error");
        assert!(!passed && refused, "{scope:?}: {said}");
        assert!(!said.contains("departs"), "{scope:?}: {said}");
    }
}

#[test]
fn what_reads_a_machine_is_refused_where_there_is_none() {
    let scratch = Scratch::new().unwrap();
    let still = scratch.path().join("design");
    write(&still.join("x.fair"), "# fair 1.0\nenum st = idle | busy\n");
    let file = scratch.path().join("w.jsonl");
    let named = file.display().to_string();
    for words in [
        &["check", "@", "--traces", &named][..],
        &["write-traces", "@", &named],
    ] {
        let why = fair(words, &still).unwrap_err();
        assert!(
            why.contains("declares no state machine"),
            "{words:?}: {why}"
        );
    }
    assert!(!fair_os::Disk::exists(&file));
}

#[test]
fn the_traces_a_design_writes_take_each_step_and_depart_from_it_nowhere() {
    let (scratch, design) = design_with("");
    fair(&["fmt", "@"], &design).unwrap();
    let file = scratch.path().join("w.jsonl").display().to_string();
    let (passed, said) = fair(&["write-traces", "@", &file], &design).unwrap();
    assert!(passed && said.contains(" events into "), "{said}");
    let words = ["check", "@", "--traces", &file, "--require-coverage"];
    let (passed, said) = fair(&words, &design).unwrap();
    assert!(passed && said.contains("transitions 1/1"), "{said}");
}

#[test]
fn a_scoped_check_fails_on_what_lies_below_its_folder_and_on_a_file_left_out() {
    let (_scratch, design) = design_with("");
    write(
        &design.join("jobs/jobs.fair"),
        "# fair\nenum a = one | two\n",
    );
    write(
        &design.join("jobs/runners/r.fair"),
        "# fair\nconst n: int = missing\n",
    );
    fair(&["fmt", "@"], &design).unwrap();
    let (passed, said) = fair(&["check", "@", "jobs"], &design).unwrap();
    assert!(!passed && said.contains("missing"), "{said}");
    let (passed, said) = fair(&["check", "@", "m"], &design).unwrap();
    assert!(passed, "{said}");
    write(&design.join("jobs/runners/r.fair"), "# fair\nfn (\n");
    let (passed, said) = fair(&["check", "@", "m"], &design).unwrap();
    assert!(!passed && said.contains("r.fair"), "{said}");
}

#[test]
fn a_row_of_the_ids_table_that_does_not_read_is_neither_lost_nor_passed_over() {
    let (_scratch, design) = design_with("");
    fair(&["fmt", "@"], &design).unwrap();
    let ids = design.join("meta/ids.tsv");
    let read = || {
        let Whole(text) = fair_os::Disk::read::<Whole>(&ids)
            .unwrap()
            .present()
            .unwrap()
            .unwrap();
        text
    };
    let broken = read().replacen("\trecord\t", "\trecrod\t", 1);
    write(&ids, &broken);
    for words in [
        &["fmt", "@"][..],
        &["fmt", "@", "--check"],
        &["check", "@", "m"],
    ] {
        let (passed, said) = fair(words, &design).unwrap();
        assert!(!passed && said.contains("ids.tsv"), "{words:?}: {said}");
    }
    assert_eq!(read(), broken);
}

#[test]
fn commands_read_libraries_from_settings_fmt_never_writes_in_library_and_check_reports_broken_imports()
 {
    let scratch = Scratch::new().unwrap();
    let lib = scratch.path().join("people/design");
    let app = scratch.path().join("app/design");

    let lib_project = "# fair 1.0\nvia deliver.code { path = \"../crates/people\", lang = rust }\n";
    let lib_team = "#fair\npub type rota = int where 4 ≤ self ∧ self ≤ 6\n";
    let lib_rest = "# fair\nuse team { rota }\n\
        pub fn doubled(n: rota) → int = n + n\n  rule grows must then result ≥ n\n\
        pub fn spare(n: rota) → int = n - 4\n  rule never_empty must then result ≥ 1\n";
    write(&lib.join("project.fair"), lib_project);
    write(&lib.join("team/team.fair"), lib_team);
    write(&lib.join("rest/rest.fair"), lib_rest);

    write(
        &app.join("meta/settings.toml"),
        "mode = \"tooled\"\n\
         [imports.people]\n\
         path = \"../../people/design\"\n\
         version = \"1.0\"\n",
    );
    write(
        &app.join("app.fair"),
        "# fair 1.0\n\
         use extra.people.team { rota }\n\
         use extra.people.rest { doubled }\n\
         fn both(n: rota) → int = doubled(n)\n  \
           rule at_least_eight must then result ≥ 8\n",
    );

    // `fair fmt` formats `app` and writes nothing in `lib` (not even `meta/ids.tsv` or reformatting `#fair`).
    let (passed, said) = fair(&["fmt", "@"], &app).unwrap();
    assert!(passed, "{said}");
    assert!(!fair_os::Disk::exists(&lib.join("meta/ids.tsv")));
    let Whole(after_team) = fair_os::Disk::read::<Whole>(&lib.join("team/team.fair"))
        .unwrap()
        .present()
        .unwrap()
        .unwrap();
    assert_eq!(after_team, lib_team);

    // Format `lib` itself so its nodes have keys, then every reader command works on `app`.
    let (passed, said) = fair(&["fmt", "@"], &lib).unwrap();
    assert!(passed, "{said}");
    for words in [
        &["check", "@"][..],
        &["fmt", "@", "--check"],
        &["show", "both", "--dir", "@"],
        &["walk", "@"],
        &["audit", "@"],
        &["surface", "@"],
        &["questions", "@"],
        &["obligations", "@"],
        &["map", "@", "--unproved"],
    ] {
        let (passed, said) = fair(words, &app).unwrap();
        assert!(passed, "{words:?}: {said}");
    }

    // Resting on a broken library node fails `fair check` with `imports.broken` (and once across `--part`).
    write(
        &app.join("app.fair"),
        "# fair 1.0\n\
         use extra.people.team { rota }\n\
         use extra.people.rest { spare }\n\
         fn use_spare(n: rota) → int = spare(n)\n",
    );
    let (passed, said) = fair(&["fmt", "@"], &app).unwrap();
    assert!(passed, "{said}");
    let (passed, said) = fair(&["check", "@"], &app).unwrap();
    assert!(
        !passed
            && said.contains("error[imports.broken]")
            && said.contains("rest.spare.never_empty"),
        "{said}"
    );
    let mut part_hits = 0usize;
    for part in ["1/3", "2/3", "3/3"] {
        let (_, said) = fair(&["check", "@", "--part", part], &app).unwrap();
        part_hits += said.matches("error[imports.broken]").count();
    }
    assert_eq!(part_hits, 1);
}

#[test]
fn kept_check_is_not_used_when_an_imported_library_changes() {
    let scratch = Scratch::new().unwrap();
    let records = scratch.path().join("kept");
    let lib = scratch.path().join("people/design");
    let app = scratch.path().join("app/design");

    let write_lib = |limit: &str| {
        write(&lib.join("project.fair"), "# fair 1.0\n");
        write(
            &lib.join("limits/limits.fair"),
            &format!("# fair\npub const floor: int = {limit}\n"),
        );
        let (passed, said) = fair(&["fmt", "@"], &lib).unwrap();
        assert!(passed, "{said}");
    };
    write_lib("10");
    write(
        &app.join("meta/settings.toml"),
        "[imports.people]\npath = \"../../people/design\"\nversion = \"1.0\"\n",
    );
    write(
        &app.join("app.fair"),
        "# fair 1.0\n\
         use extra.people.limits { floor }\n\
         rule r_above must then ∀ n ∈ int · n > floor ⇒ n > 5\n",
    );
    let (passed, said) = fair(&["fmt", "@"], &app).unwrap();
    assert!(passed, "{said}");

    let check = || {
        let kept = KeptChecks::in_dir(records.clone()).unwrap();
        fair_from(kept, &["check", "@"], &app).unwrap()
    };
    let taken = "goals stand as an earlier check found";

    let (passed, said) = check();
    assert!(passed && !said.contains(taken), "{said}");
    let (passed, said) = check();
    assert!(passed && said.contains(taken), "{said}");

    // Change the library without touching `app`: kept check must not be reused.
    write_lib("2");
    let (passed, said) = check();
    assert!(!passed && !said.contains(taken), "{said}");
}
