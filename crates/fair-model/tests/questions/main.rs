//! The questions of each case design of the language, as a prover outside the
//! checker reads them: that each is written whole, and that Z3 finds of each
//! what the checker decides. The checker asks Z3 nothing, and what asks it is
//! here alone.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod random;
mod small;
mod smt;
mod z3;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{DesignFile, Spelt};
use fair_core::question::{Asked, Fact, Goal, Question, Questions, Term};
use fair_form::{Format as _, Json, JsonLine, Printout};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std, fixture};
use fair_os::{Disk, Env, Processes, Run, Runner as _, Scratch, WholeFile as _};

use smt::Aim;
use z3::{Found, Stands, Z3};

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
    each_named_case(|_, design| read(design))
}

/// As [`each_case`], with the name of the case.
fn each_named_case<R: Send>(read: impl Fn(&str, &Design) -> R + Sync) -> BTreeMap<String, R> {
    let (std, cases) = (std(), cases());
    let (next, all) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    let workers = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = name(case);
                    let one = read(&name, &design(&std, case));
                    all.lock().expect("no reader fails").insert(name, one);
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
            for aim in [Aim::Fails, Aim::Holds, Aim::Given, Aim::HoldsBare] {
                if let Err(why) = smt::script(&questions, one, aim) {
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

/// The variable that names a folder to keep each script Z3 is asked in, for a
/// person who looks into one: a folder in it for each case.
const SCRIPTS: &str = "FAIR_Z3_SCRIPTS";

/// The folder the scripts of the case `name` are kept in, where one is asked for.
fn scripts_of(name: &str) -> Option<PathBuf> {
    let folder = Env::read::<PathBuf>(SCRIPTS);
    let folder = folder.present().expect("the folder reads")?.join(name);
    Disk::make_dir(&folder).expect("the folder is made");
    Some(folder)
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn z3_finds_of_each_goal_of_a_case_what_the_checker_decides() {
    let found = each_named_case(|name, design| {
        let questions = design
            .judged_questions()
            .expect("the questions are recorded");
        let keep = scripts_of(name);
        let z3 = Z3 {
            seconds: 2,
            keep: keep.as_deref(),
        };
        let goals = z3.cross(&questions).expect("Z3 runs");
        let of = |stands| goals.iter().filter(move |goal| goal.stands() == stands);
        let otherwise: Vec<String> = of(Stands::Otherwise).map(|one| one.goal.clone()).collect();
        (of(Stands::Same).count(), otherwise)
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
        keep: None,
    };
    let wrong = |questions: &Questions| -> (usize, Vec<String>) {
        let goals = z3.cross(questions).expect("Z3 runs");
        let holds = goals.iter().filter(|goal| goal.found == Found::Holds);
        let breaks = goals.iter().filter(|goal| goal.found == Found::Breaks);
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

/// The steps a comparing takes at most here: enough for each case.
const STEPS: usize = 40_000;

fn is_shown(questions: &Questions, question: &Question) -> bool {
    let answer = fair_compare::read(questions, question, STEPS);
    matches!(answer, fair_compare::Answer::Holds(_))
}

/// The questions of each goal of `questions` that asks some.
fn goals(questions: &Questions) -> impl Iterator<Item = (&Goal, &[Question])> {
    (questions.goals.iter()).filter_map(|goal| match &goal.asked {
        Asked::Questions { each } if !each.is_empty() => Some((goal, each.as_slice())),
        _ => None,
    })
}

#[test]
#[ignore = "it decides every goal of every case again: CI runs the ignored tests"]
fn comparing_shows_goals_of_the_cases_and_none_the_checker_breaks() {
    let found = each_case(|design| {
        let questions = design
            .judged_questions()
            .expect("the questions are recorded");
        let shown = goals(&questions).filter(|(_, each)| {
            let mut each = each.iter();
            each.all(|question| is_shown(&questions, question))
        });
        let shown: Vec<(String, bool)> = shown
            .map(|(goal, _)| {
                let breaks = goal.verdict.iter().any(|one| one == "breaks");
                (format!("{} {}", goal.at, goal.about), breaks)
            })
            .collect();
        shown
    });
    let wrong: Vec<(&str, &str)> = (found.iter())
        .flat_map(|(case, goals)| goals.iter().map(|goal| (case.as_str(), goal)))
        .filter(|(_, (_, breaks))| *breaks)
        .map(|(case, (goal, _))| (case, goal.as_str()))
        .collect();
    assert_eq!(wrong, []);
    let shown: usize = found.values().map(Vec::len).sum();
    assert!(shown > 700, "comparing shows {shown} goals alone");
}

#[test]
fn comparing_never_shows_that_a_call_does_not_give_what_evaluation_does() {
    let wrong = |questions: &Questions| -> (usize, Vec<String>) {
        let each =
            goals(questions).flat_map(|(goal, each)| each.iter().map(move |one| (goal, one)));
        let mut shown = 0;
        let mut wrong = Vec::new();
        for (goal, question) in each {
            shown += usize::from(is_shown(questions, question));
            let mut denied = question.clone();
            denied.claim = Term::Op {
                op: "not".to_owned(),
                args: vec![denied.claim],
            };
            if is_shown(questions, &denied) {
                wrong.push(goal.about.clone());
            }
        }
        (shown, wrong)
    };
    let any = Design::load(&std(), DesignFiles::default());
    let mut found = BTreeMap::from([("std".to_owned(), wrong(&any.known_questions(true, 12)))]);
    found.extend(each_case(|design| wrong(&design.known_questions(false, 6))));
    let denied: Vec<(&str, &str)> = (found.iter())
        .flat_map(|(case, (_, goals))| goals.iter().map(|goal| (case.as_str(), goal.as_str())))
        .collect();
    assert_eq!(denied, []);
    let shown: usize = found.values().map(|(shown, _)| shown).sum();
    assert!(shown > 200, "comparing computes {shown} calls alone");
}

/// The questions of the design `text`, the folder `zz`.
fn questions_of(text: &str) -> Questions {
    let path = "zz/x.fair".parse().expect("a path of a design");
    let text = DesignText::read_bytes(text.as_bytes()).expect("a design is text");
    let files = [(DesignFile::fair(path), text)].into_iter().collect();
    let questions = Design::load(&std(), files).questions();
    questions.expect("the questions are recorded")
}

/// A rule of an order, beside a contract whose terms call a body that reads a
/// value nothing states.
const BESIDE_AN_UNWRITTEN_BODY: &str = r"# fair
use std.sets

section orders

fn ahead(a: text, b: text) → bool ∈ bool where (
  (self ⇒ a ≠ b ∧ ¬ ahead(b, a)) ∧ (∀ c ∈ text · self ∧ ahead(b, c) ⇒ ahead(a, c))
)

rule r_follows_on must then ∀ a, b, c ∈ text · ahead(a, b) ∧ ahead(b, c) ⇒ ahead(a, c)

fn in_order(all: set[text]) → list[text] ∈ list[text] where (
  ∀ a, b ∈ all · sets.precedes(self, a, b) ⇔ ahead(a, b)
)

fn told(held: map[text, text], from: text?) → list[text] = (
  match (from, lookup(held, from))
  | (@key, @own) when key ≠ none ∧ own ≠ none → in_order({ key, own })
  | (_, _) → []
)

fn each_told(held: map[text, text]) → map[text, list[text]] ∈ map[text, list[text]] where (
  ∀ key ∈ sets.keys(held) · lookup(self, key) = told(held, key)
)
";

#[test]
fn a_body_no_question_writes_is_left_out_and_the_rest_is_asked() {
    let questions = questions_of(BESIDE_AN_UNWRITTEN_BODY);
    assert_eq!(questions.clashes, [""; 0]);
    let goal = (questions.goals.iter()).find(|goal| goal.about == "zz.r_follows_on");
    let Asked::Questions { each } = &goal.expect("the rule is asked").asked else {
        panic!("the rule has questions, not {goal:?}");
    };
    assert!(!each.is_empty(), "the rule asks something");
    for one in each {
        let lacks = "the body of zz.told, which reads unstated value";
        assert_eq!(one.lacks, [lacks]);
        let told = one.functions.iter().find(|of| of.name == "zz.told");
        assert_eq!(told.map(|of| of.is.len()), Some(0), "{:?}", one.functions);
        let read = fair_compare::read(&questions, one, 100_000);
        assert!(matches!(read, fair_compare::Answer::Holds(_)), "{read:?}");
        for aim in [Aim::Fails, Aim::Holds] {
            smt::script(&questions, one, aim).expect("a script is written");
        }
    }
}

/// An op of an interface met at two types, and an effect a step calls with two.
const CALLED_AT_TWO_TYPES: &str = r#"# fair
interface held[T]
  op at(n: int) → T
rule r_met must then ∀ names ∈ held[text] · ∀ ids ∈ held[int] · names.at(1) = "a" ∧ ids.at(1) = 2 ⇒ ids.at(1) > 1
rule r_not_met must then ∀ names ∈ held[text] · ∀ ids ∈ held[int] · names.at(1) = "a" ⇒ ids.at(1) > 1

enum ev = go
enum st = idle | busy
enum bought = order { id: int }
enum sold = refund { name: text }
effect tell[E](e: E)
record till { n: int, st: st }
effect settle(t: till)
  rule r_settle must then tell(bought.order { id = t.n }) ∧ tell(sold.refund { name = "a" })
component shop
  var t: till
  machine m over t.st on ev initial idle otherwise stay
    idle on go → busy do settle(t)
    rule r_told must when settle(t) then tell(bought.order { id = t.n }) ∧ tell(sold.refund { name = "a" })
    rule r_not_told must when settle(t) then tell(bought.order { id = t.n }) ∧ tell(sold.refund { name = "b" })
"#;

#[test]
fn what_is_called_at_two_types_is_asked_as_a_function_for_each() {
    let questions = questions_of(CALLED_AT_TWO_TYPES);
    assert_eq!(questions.clashes, [""; 0]);
    let is_shown = |rule: &str| {
        let mut of_rule = goals(&questions).filter(|(goal, _)| goal.about.ends_with(rule));
        let first = of_rule.next().expect("the rule is asked by questions");
        let mut each = std::iter::once(first).chain(of_rule);
        each.all(|(_, each)| each.iter().all(|one| is_shown(&questions, one)))
    };
    assert!(is_shown(".r_met"));
    assert!(!is_shown(".r_not_met"));
    assert!(is_shown(".r_told"));
    assert!(!is_shown(".r_not_told"));
}

/// Functions that test for their types: one called at two types in turn, and one that calls
/// itself at a type that grows each time.
const TESTS_FOR_ITS_TYPES: &str = r"# fair
type small = int where self ≤ 10
type big = int where self ≥ 5
fn tells[T, U](x: (T ∪ U)) → bool ∈ bool where self ⇒ x ∈ T
fn same(x: (small ∪ big)) → bool = tells[small, big](x) = tells[big, small](x)
  rule r_same must then result
fn both(x: (small ∪ big)) → bool = tells[small, big](x) ∧ tells[big, small](x)
  rule r_both must then result ⇒ x ∈ small ∧ x ∈ big

fn level(n: int) → int ∈ int
fn deep[T](x: T, n: int) → bool ∈ bool where self ⇒ x ∈ T ∧ level(n) ≥ 0 ∧ deep([x], n)
fn claims(n: int) → int = level(n)
  rule r_level must then result ≥ 0 ∨ result < 5
";

#[test]
fn a_function_that_tests_for_its_types_is_asked_as_another_at_each() {
    let questions = questions_of(TESTS_FOR_ITS_TYPES);
    assert_eq!(questions.clashes, [""; 0]);
    let is_shown = |of: &str| {
        let mut of_it = goals(&questions).filter(|(goal, _)| goal.about == of);
        let (_, each) = of_it.next().expect("the rule is asked by questions");
        each.iter().all(|one| is_shown(&questions, one))
    };
    assert!(!is_shown("zz.same"));
    assert!(is_shown("zz.both"));
    assert!(is_shown("zz.claims"));
}

/// Claims of any values: what they are of, one that holds, and one much like
/// it that does not.
const CLAIMS: &[(&str, &str, &str)] = &[
    (
        "a, b, c ∈ int",
        "a ≤ b ∧ b ≤ c ∧ c ≤ a ⇒ a = c",
        "a ≤ b ∧ b ≤ c ∧ c ≤ a + 1 ⇒ a = c",
    ),
    (
        "a, b, c, d ∈ int",
        "a < b ∧ b < c ∧ c < d ⇒ a + 3 ≤ d",
        "a < b ∧ b < c ∧ c < d ⇒ a + 4 ≤ d",
    ),
    (
        "a, b, c, d ∈ ratio",
        "a < b ∧ b < c ∧ c < d ⇒ a < d",
        "a < b ∧ b < c ∧ c < d ⇒ a + 3 ≤ d",
    ),
    (
        "a, b, c, d ∈ ratio",
        "a < b ∧ b ≤ c ∧ c ≤ d ⇒ a ≠ d",
        "a ≤ b ∧ b ≤ c ∧ c ≤ d ⇒ a ≠ d",
    ),
    (
        "x, y ∈ ratio",
        "(match y > 3 | true → 1 | false → x) = 0.5 ⇒ y ≤ 3",
        "(match y > 3 | true → 1 | false → x) ≠ 0.5",
    ),
    (
        "xs ∈ set[int] · ∀ ys ∈ set[ratio]",
        "xs = {} ∧ (∀ y ∈ ys · y = 0.5) ∧ ys = {} ⇒ length(xs ∪ ys) = 0",
        "xs = {} ∧ (∀ y ∈ ys · y = 0.5) ⇒ length(xs ∪ ys) = 0",
    ),
    ("xs ∈ list[text]", "length(xs) ≥ 0", "length(xs) ≥ 1"),
    (
        "xs ∈ set[text]",
        "length(xs) = 0 ⇔ xs = {}",
        "length(xs) = 1 ⇔ xs = {}",
    ),
    (
        "a ∈ text",
        "length(sets.dedupe([a, a])) = 1",
        "length(sets.dedupe([a, a])) = 2",
    ),
    (
        "a, b ∈ map[text, int]",
        "(∀ k ∈ text · lookup(a, k) = lookup(b, k)) ⇒ a = b",
        "(∀ k ∈ sets.keys(a) · lookup(a, k) = lookup(b, k)) ⇒ a = b",
    ),
    (
        "a, b ∈ text",
        "{ { a, b }, { b } } = { { b }, { b, a } }",
        "{ { a, b }, { b } } = { { b }, { a } }",
    ),
    (
        "xs, ys ∈ set[text]",
        "(∀ x ∈ xs · x ∈ ys) ∧ (∀ y ∈ ys · y ∈ xs) ⇒ xs = ys",
        "(∀ x ∈ xs · x ∈ ys) ⇒ xs = ys",
    ),
    (
        "xs ∈ set[text]",
        "(each x ∈ xs where x ≠ \"\" · x) ∪ (each x ∈ xs where x = \"\" · x) = xs",
        "(each x ∈ xs where x ≠ \"\" · x) = xs",
    ),
];

#[test]
fn comparing_shows_what_holds_at_any_size_and_no_false_twin() {
    let rules = CLAIMS.iter().enumerate().map(|(nth, (of, holds, fails))| {
        format!(
            "rule t_{nth} must then ∀ {of} · ({holds})\nrule f_{nth} must then ∀ {of} · ({fails})\n"
        )
    });
    let text = format!("# fair\nuse std.sets\n{}", rules.collect::<String>());
    let merge = include_str!("merge.fair");
    for (text, twins) in [(text.as_str(), CLAIMS.len()), (merge, 3)] {
        let questions = questions_of(text);
        let of = |start: &str| -> Vec<(&str, bool)> {
            let named = goals(&questions).filter(|(goal, _)| goal.about.starts_with(start));
            let shown = named.map(|(goal, each)| {
                let mut each = each.iter();
                let all = each.all(|question| is_shown(&questions, question));
                (goal.about.as_str(), all)
            });
            shown.collect()
        };
        let (holds, fails) = (of("zz.t_"), of("zz.f_"));
        assert_eq!((holds.len(), fails.len()), (twins, twins));
        assert!(holds.iter().all(|(_, shown)| *shown), "{holds:?}");
        assert!(!fails.iter().any(|(_, shown)| *shown), "{fails:?}");
    }
}

#[test]
fn comparing_names_each_fact_a_claim_rests_on() {
    let text = "# fair\nfn ok(n: int) → bool ∈ bool\nfn base → set[int] ∈ set[int]\n\
        rule r_all must then ∀ x ∈ base() · ok(x)\n\
        rule r_one must then 3 ∈ base() ⇒ ok(3)\n";
    let questions = questions_of(text);
    let of = |name: &str| -> &Question {
        let mut goals = goals(&questions).filter(|(goal, _)| goal.about == name);
        let (_, each) = goals.next().expect("the rule is asked");
        &each[0]
    };
    let all = Fact {
        from: "zz.r_all".to_owned(),
        footing: "stated".to_owned(),
        of_call: false,
        sorts: Vec::new(),
        holds: of("zz.r_all").claim.clone(),
    };
    // A claim given word for word is shown with no value read of either.
    for name in ["zz.r_one", "zz.r_all"] {
        let mut question = of(name).clone();
        assert!(!is_shown(&questions, &question), "{name}");
        question.given = vec![all.clone()];
        let answer = fair_compare::read(&questions, &question, STEPS);
        let rests_on = BTreeSet::from(["zz.r_all".to_owned()]);
        assert_eq!(answer, fair_compare::Answer::Holds(rests_on), "{name}");
    }
}

#[test]
fn no_small_values_break_a_random_claim_comparing_shows() {
    let questions = random::questions(1, 40_000);
    let mut dice = random::Dice(1);
    let (mut shown, mut met) = (0, 0);
    for (goal, each) in goals(&questions) {
        let question = &each[0];
        if !is_shown(&questions, question) {
            continue;
        }
        shown += 1;
        for _ in 0..100 {
            let mut at = small::Small::of(&questions, question, &mut dice);
            if question.given.iter().all(|fact| at.holds(&fact.holds)) {
                met += 1;
                assert!(at.holds(&question.claim), "{goal:?} fails at {at:?}");
            }
        }
    }
    // Claims no values meet what they are given would show nothing.
    assert!(shown > 8_000, "{shown} claims are shown");
    assert!(met > 300_000, "{met} values meet what they are given");
}

#[test]
fn lean_is_given_the_laws_and_promises_std_states() {
    let laws = Design::load(&std(), DesignFiles::default()).std_law_questions();
    let is_written = |goal: &Goal| matches!(goal.asked, Asked::Questions { .. });
    assert!(laws.goals.iter().all(is_written), "{:?}", laws.goals);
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
fn each_known_call_of_std_is_written() {
    let known = Design::load(&std(), DesignFiles::default()).known_questions(true, 8);
    let is_written = |goal: &Goal| matches!(goal.asked, Asked::Questions { .. });
    let gaps: Vec<&Goal> = (known.goals.iter())
        .filter(|goal| !is_written(goal))
        .collect();
    assert!(gaps.is_empty(), "{gaps:?}");
    // One with type parameters.
    assert!(
        (known.goals.iter()).any(|goal| goal.about == "std.sets.values"),
        "no call of `std.sets.values`"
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
