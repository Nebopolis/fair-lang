//! The questions of each case design of the language, as a prover outside the
//! checker reads them: that each is written whole, and that Z3 finds of each
//! what the checker decides.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{DesignFile, Spelt};
use fair_core::question::{Asked, Question, Questions};
use fair_core::smt::Aim;
use fair_form::{Json, JsonLine, Printout};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std, fixture};
use fair_model::{Found, Stands, Z3};
use fair_os::{Disk, Processes, Run, Runner as _, Scratch, WholeFile as _};

/// Each goal Z3 answers otherwise than the checker, with why: its case, and
/// the words it is reported by.
const OTHERWISE: &[(&str, &str, &str)] = &[(
    "rules__set_laws_compose_contracts__01",
    "a/x.fair:15 a.take_a.j (meets)",
    "The contract of `any_of` promises a member of any set, the empty one too, so it cannot be \
     kept and anything follows from it. The checker does not find that (ML-6386).",
)];

/// Each question no script is written of, with why: its case and the reason.
const NOT_WRITTEN: &[(&str, &str)] = &[];

fn std() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

/// The folder of each case design, in order.
fn cases() -> Vec<PathBuf> {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../language/fair-lang/tests/cases-next");
    let mut cases: Vec<PathBuf> = Disk::list(&folder)
        .expect("the cases read")
        .expect("the cases are there")
        .iter()
        .map(|entry| entry.path().to_path_buf())
        .collect();
    cases.sort();
    cases
}

fn name(case: &Path) -> String {
    let name = case.file_name().map(|name| name.display().to_string());
    name.expect("a case has a name")
}

/// The design of `case`.
fn design(std: &Std, case: &Path) -> Design {
    let root = case.join("design");
    let mut files = DesignFiles::default();
    for at in Disk::files_under(&root, |_| false).expect("a design folder reads") {
        let from_root = at.as_path().strip_prefix(&root).expect("a path under it");
        let file = Spelt::<DesignFile>::of_os(from_root.as_os_str());
        if let Ok(file) = file
            && let Some(file) = file.as_text()
        {
            let text = Disk::read::<DesignText>(at.as_path()).expect("a design file reads");
            let text = text.present().expect("a design file is text");
            files.put(file, text.expect("a design file is text"));
        }
    }
    Design::load(std, files)
}

/// What `read` gives of each case, by its name, several at a time.
fn each_case<R: Send>(read: impl Fn(&Design) -> R + Sync) -> BTreeMap<String, R> {
    let (std, cases) = (std(), cases());
    let (next, all) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    let workers = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = read(&design(&std, case));
                    all.lock().expect("no reader fails").insert(name(case), one);
                }
            });
        }
    });
    all.into_inner().expect("no reader fails")
}

/// Each question of `questions`: of its goals, and of its machines' cases.
fn asked(questions: &Questions) -> impl Iterator<Item = &Question> {
    let goals = questions.goals.iter().filter_map(|goal| match &goal.asked {
        Asked::Questions { each } => Some(each.as_slice()),
        _ => None,
    });
    let guards = (questions.machines.iter()).flat_map(|machine| &machine.cases);
    goals.flatten().chain(guards.flat_map(|case| &case.guard))
}

#[test]
fn each_question_a_case_asks_is_written_whole() {
    let found = each_case(|design| {
        let questions = design.questions().expect("the questions are recorded");
        let mut wrong: BTreeSet<String> = BTreeSet::new();
        // Two questions that read one name as two things cannot share a prover's table.
        wrong.extend(questions.clashes.iter().map(|one| format!("clash: {one}")));
        for one in asked(&questions) {
            for aim in [Aim::Fails, Aim::Holds, Aim::Given, Aim::GivenBare] {
                if let Err(why) = questions.script(one, aim) {
                    wrong.insert(why);
                }
            }
        }
        (questions.goals.len(), wrong)
    });
    let wrong: Vec<(&str, &str)> = (found.iter())
        .flat_map(|(case, (_, wrong))| wrong.iter().map(|why| (case.as_str(), why.as_str())))
        .collect();
    assert_eq!(wrong, NOT_WRITTEN);
    // A run that reads no design shows nothing.
    let goals: usize = found.values().map(|(goals, _)| goals).sum();
    assert!(goals > 3_000, "{goals} goals of {} cases", found.len());
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn z3_finds_of_each_goal_of_a_case_what_the_checker_decides() {
    // The cases run side by side, so each asks one script at a time.
    let z3 = Z3 {
        seconds: 2,
        std: false,
        at_once: 1,
    };
    let found = each_case(|design| {
        let questions = design
            .judged_questions()
            .expect("the questions are recorded");
        let crossing = z3.cross(&questions, None).expect("Z3 runs");
        let goals = crossing.goals.iter();
        let same = goals.clone().filter(|goal| goal.stands() == Stands::Same);
        let otherwise = goals.filter(|goal| goal.stands() == Stands::Otherwise);
        let otherwise: Vec<String> = otherwise.map(|goal| goal.goal.clone()).collect();
        (same.count(), otherwise)
    });
    let otherwise: Vec<(&str, &str)> = (found.iter())
        .flat_map(|(case, (_, goals))| goals.iter().map(|goal| (case.as_str(), goal.as_str())))
        .collect();
    let explained: Vec<(&str, &str)> = (OTHERWISE.iter())
        .map(|(case, goal, _)| (*case, *goal))
        .collect();
    assert_eq!(otherwise, explained);
    // How many it answers in time rests on the machine; that it answers most does not.
    let same: usize = found.values().map(|(same, _)| same).sum();
    assert!(same > 2_000, "Z3 agrees on {same} goals alone");
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn z3_gives_each_call_the_value_evaluation_does() {
    let z3 = Z3 {
        seconds: 2,
        std: false,
        at_once: 1,
    };
    let wrong = |questions: &Questions| -> (usize, Vec<String>) {
        let crossing = z3.cross(questions, None).expect("Z3 runs");
        let holds = crossing
            .goals
            .iter()
            .filter(|goal| goal.found == Found::Holds);
        let breaks = crossing
            .goals
            .iter()
            .filter(|goal| goal.found == Found::Breaks);
        let breaks: Vec<String> = breaks.map(|goal| goal.goal.clone()).collect();
        (holds.count(), breaks)
    };
    // Std's own functions are the same over any design.
    let any = Design::load(&std(), DesignFiles::default());
    let mut found = BTreeMap::from([("std".to_owned(), wrong(&any.known_questions(true, 12)))]);
    found.extend(each_case(|design| wrong(&design.known_questions(false, 6))));
    let breaks: Vec<(&str, &str)> = (found.iter())
        .flat_map(|(case, (_, goals))| goals.iter().map(|goal| (case.as_str(), goal.as_str())))
        .collect();
    assert_eq!(breaks, []);
    let holds: usize = found.values().map(|(holds, _)| holds).sum();
    assert!(
        holds > 200,
        "Z3 computes the calls of {holds} functions alone"
    );
}

#[test]
fn lean_is_given_the_laws_std_states() {
    let laws = Design::load(&std(), DesignFiles::default()).std_law_questions();
    assert!(
        matches!(&laws.goals[..], [goal] if matches!(goal.asked, Asked::Questions { .. })),
        "{:?}",
        laws.goals
    );
    let stated = Printout::of(&JsonLine(laws)).expect("the laws print");
    let given = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lean/std.json");
    let given = Disk::read::<Printout>(&given).expect("a file reads");
    let given = given.present().expect("a file is there").expect("it reads");
    assert!(
        given == stated,
        "std's laws are not those `lean/` proves: write them there with \
         `fair questions examples/todo/design --laws > lean/std.json`, and prove what changed"
    );
}

#[test]
#[ignore = "it runs the Lean model in `lean/`: CI builds that and runs the ignored tests"]
fn lean_gives_each_call_the_value_evaluation_does() {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/faircases");
    let scratch = Scratch::new().expect("a scratch folder");
    let keep = |name: &str, questions: &Questions| -> PathBuf {
        let path = scratch.path().join(format!("{name}.json"));
        path.write_whole(&Json(questions))
            .expect("the questions are written");
        path
    };
    let any = Design::load(&std(), DesignFiles::default());
    let mut files = vec![keep("std", &any.known_questions(true, 200))];
    let each = each_case(|design| design.known_questions(false, 40));
    files.extend(each.iter().map(|(case, questions)| keep(case, questions)));
    let bound = std::time::Duration::from_secs(600);
    let run = |files: &[PathBuf]| -> String {
        let mut command = std::process::Command::new(&model);
        command.args(files);
        let end = Processes.wait(Run::new(command, bound));
        end.expect("the Lean model runs")
            .printed()
            .out()
            .to_string()
    };
    let said: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = files
            .chunks(64)
            .map(|files| scope.spawn(|| run(files)))
            .collect();
        runs.into_iter()
            .map(|run| run.join().expect("a run ends"))
            .collect()
    });
    // The last line of each run: `64 read, 700 calls, 0 wrong, 9 rest on ...`.
    let numbers = |said: &String| -> Vec<usize> {
        let last = said.lines().last().unwrap_or("");
        let each = last
            .split(", ")
            .filter_map(|part| part.split(' ').next()?.parse().ok());
        each.collect()
    };
    let (mut read, mut calls) = (0, 0);
    for said in &said {
        let [files, ran, wrong, _] = numbers(said)[..] else {
            panic!("the Lean model does not end: {said}");
        };
        assert_eq!(wrong, 0, "{said}");
        (read, calls) = (read + files, calls + ran);
    }
    assert_eq!(read, files.len());
    assert!(calls > 9_000, "{calls} calls alone");
}
