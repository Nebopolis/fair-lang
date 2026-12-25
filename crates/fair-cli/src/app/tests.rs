use std::path::Path;

use clap::{CommandFactory as _, Parser as _};
use fair_form::Whole;
use fair_os::{Scratch, WholeFile as _};

use super::{Outcome, run};
use crate::cli::Cli;

/// Every command that reads a design, with `@` for the design folder.
const READERS: &[&[&str]] = &[
    &["check", "@"],
    &["fmt", "@"],
    &["fmt", "@", "--check"],
    &["verify", "@"],
    &["surface", "@"],
    &["questions", "@"],
    &["obligations", "@"],
    &["audit", "@"],
    &["view", "v", "-", "--dir", "@"],
    &["costs", "@"],
    &["show", "m", "--dir", "@"],
    &["refs", "m", "--dir", "@"],
    &["interface", "--dir", "@"],
    &["grants", "m", "--dir", "@"],
    &["shape", "@"],
    &["untyped", "@"],
    &["same", "@", "--base", "@"],
    &["poke", "@"],
    &["walk", "@"],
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
    let dir = dir.display().to_string();
    let words = words.iter().map(|word| match *word {
        "@" => dir.as_str(),
        word => word,
    });
    let cli = Cli::try_parse_from(std::iter::once("fair").chain(words)).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    match run(cli.command, &mut out, &mut err) {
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
        (&["verify", "@"], "checked 1 machines in 1 .fair files"),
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
    write(
        &scratch.path().join("still/x.fair"),
        "# fair 1.0\nenum st = idle | busy\n",
    );
    let trace = scratch.path().join("empty.jsonl");
    write(&trace, "# fair-trace 1\n");
    let trace = trace.display().to_string();
    for (words, said) in [
        (&["check", "@", "nope"][..], "`nope` names no node"),
        (&["profile", "nope", "--dir", "@"], "`nope` matches "),
        (&["render", "--dir", "@"], "no node or folder is named"),
        (&["verify", "@", "--probes"], "no probe in "),
        (&["verify", "@", "--traces", &trace], "no trace event in "),
    ] {
        let why = fair(words, &design).unwrap_err();
        assert!(why.contains(said), "{words:?}: {why}");
    }
    let why = fair(&["verify", "@"], &scratch.path().join("still")).unwrap_err();
    assert!(why.contains("declares no state machine"), "{why}");
}
