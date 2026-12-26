//! What the built `fair` says where the machine it runs on lacks something.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fair_form::Whole;
use fair_os::{By, Disk, End, Exit, Processes, Run, Runner as _, Scratch, WholeFile as _};

const DESIGN: &str = "\
# fair 1.0
enum st = idle | busy
enum ev = go
record item { state: st }
var it: item
machine m over it.state on ev initial idle terminal busy otherwise refuse
  idle on go → busy
rule r for m must when state = busy then state ≠ idle
";

fn write(at: &Path, text: &str) {
    Disk::make_dir(at.parent().unwrap()).unwrap();
    at.write_whole(&Whole(text.to_owned())).unwrap();
}

/// A design folder below `scratch`.
fn design(scratch: &Scratch) -> PathBuf {
    let design = scratch.path().join("design");
    write(&design.join("x.fair"), DESIGN);
    design
}

fn ended(command: Command) -> End {
    let run = Run::new(command, Duration::from_mins(1));
    Processes.wait(run).unwrap()
}

/// The code its program exited with.
fn code(end: &End) -> Option<i32> {
    match end.by() {
        By::Exit(Exit::Code(code)) => Some(*code),
        _ => None,
    }
}

/// How `fair` ends with `words`, where the programs in the folder `path` are the only ones.
fn fair(words: &[&str], path: &Path) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fair"));
    command.args(words).env("PATH", path);
    let end = ended(command);
    let said = format!("{}{}", end.printed().out(), end.printed().err());
    (code(&end), said)
}

#[test]
fn an_emit_counts_each_script_it_keeps_for_z3() {
    let scratch = Scratch::new().unwrap();
    let design = design(&scratch).display().to_string();
    let programs = scratch.path().join("programs");
    let z3 = programs.join("z3");
    write(&z3, "#!/bin/sh\necho unsat\n");
    Disk::mark_shebang_executable(&z3).unwrap();
    let out = scratch.path().join("out");
    let named = out.display().to_string();
    let words = ["verify", &design, "--z3", "--emit", &named];
    let (_, said) = fair(&words, &programs);
    let kept = Disk::files_under(&out, |_| false).unwrap().len();
    assert!(
        kept > 2 && said.contains(&format!("emitted {kept} files into {named}")),
        "{kept}: {said}"
    );
}

#[test]
fn a_verify_stops_at_an_error_of_the_design() {
    let scratch = Scratch::new().unwrap();
    let far = "machine n over other.state on ev initial idle terminal busy otherwise refuse
  idle on go → busy
var other: item
";
    for (old, new, names) in [
        ("on go → busy", "on go → bussy", "`bussy`"),
        ("over it.state", "over that.state", "`that`"),
        ("state ≠ idle", "state ≠ idol", "`idol`"),
        ("var it: item", "var it: item\nvar it: item", "`it`"),
        (
            "rule r for m must when state = busy then state ≠ idle",
            "rule r must then it.state ≠ idol",
            "`idol`",
        ),
        ("var it", "fn far → int = nowhere\nvar it", "`nowhere`"),
    ] {
        let design = scratch.path().join("design");
        let text = DESIGN.replace(old, new) + far;
        write(&design.join("x.fair"), &text);
        let trace = scratch.path().join("trace.jsonl");
        let (design, named) = (design.display().to_string(), trace.display().to_string());
        let words = ["verify", &design, "--witnesses", &named];
        let (code, said) = fair(&words, scratch.path());
        assert_eq!(code, Some(2), "{said}");
        assert!(
            said.contains("error[")
                && said.contains(names)
                && said.contains("nothing is verified while the design has an error")
                && !said.contains("passed"),
            "{said}"
        );
        assert!(!Disk::exists(&trace), "{said}");
    }
}

/// `/dev/full` takes no byte.
#[cfg(target_os = "linux")]
#[test]
fn an_answer_that_cannot_be_written_does_not_pass() {
    let scratch = Scratch::new().unwrap();
    let design = design(&scratch).display().to_string();
    for words in [
        &["--version"][..],
        &["--help"],
        &["version"],
        &["reference"],
        &["surface", &design],
    ] {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "exec \"$0\" \"$@\" > /dev/full"])
            .arg(env!("CARGO_BIN_EXE_fair"))
            .args(words);
        assert_eq!(code(&ended(command)), Some(2), "{words:?}");
    }
}
