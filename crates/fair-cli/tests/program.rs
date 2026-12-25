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
fn a_verify_that_asks_tlc_fails_where_tlc_does_not_run() {
    let scratch = Scratch::new().unwrap();
    let design = design(&scratch).display().to_string();
    let (code, said) = fair(&["verify", &design, "--tlc"], scratch.path());
    assert_eq!(code, Some(2), "{said}");
    assert!(
        said.contains("[builtin-bfs] m: passed") && said.contains("error: [tlc] m: "),
        "{said}"
    );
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
