//! What a design can state, held against what can make it false. Each cell of
//! the table takes one statement, one kind of step and one kind of place, and
//! composes them into small designs. Z3 says from the parts' own formulas in
//! which of them the statement is true, and the checker has to say the same.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod cell;
mod grammar;
mod pairs;
mod parts;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use fair_base::{DesignFile, Plainly, Severity};
use fair_form::{Format as _, Print, Printer, Whole};
use fair_lang::{Checked, Declarations, Design, DesignText, Std, fixture};
use fair_os::{Disk, Env, Processes, Run, Runner as _};

use cell::{Cell, Composed, NoDesign};
use parts::{Parts, Stand};

/// What the checker says of a design.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Said {
    /// It holds no error.
    True,
    /// The statement is false.
    False(String),
    /// Something else that it states is false.
    Other(String),
    /// It cannot tell.
    Undecided(String),
    /// It is no design to ask: an error of another kind.
    Refused(String),
}

impl Said {
    /// What `checked` says of the statement that stands at `stand`.
    fn of(checked: &Checked, stand: Stand) -> Said {
        let (mut statement, mut other, mut undecided, mut refused) = (None, None, None, None);
        for one in checked.findings() {
            let code = one.key().code.to_string();
            let text = Plainly(one.text()).to_string();
            let line = one.line().map_or(String::new(), |line| line.to_string());
            let said = format!("{line} {code}: {text}");
            // A rule is named `r`. A type and a record have no name of their own here.
            let is_named = match stand {
                Stand::Type | Stand::Record => true,
                _ => text.contains("`r`") || text.contains(".r`"),
            };
            let kind = if code.ends_with(".breaks") || code == "types.refinement" {
                if is_named { &mut statement } else { &mut other }
            } else if code.ends_with("undecided") {
                &mut undecided
            } else if one.severity() == Severity::Error && code != "names.no_row" {
                // The design has no table of keys.
                &mut refused
            } else {
                continue;
            };
            kind.get_or_insert(said);
        }
        (refused.map(Said::Refused))
            .or(statement.map(Said::False))
            .or(other.map(Said::Other))
            .or(undecided.map(Said::Undecided))
            .unwrap_or(Said::True)
    }

    /// How it differs from what the statement is, where it does.
    fn differs(&self, is_true: bool) -> Option<&'static str> {
        match (is_true, self) {
            // A statement that no step can change is true, since a run starts where it holds.
            (false, Said::False(said)) if said.ends_with("no step writes what it reads") => {
                Some("false-for-another-reason")
            }
            (true, Said::True) | (false, Said::False(_)) => None,
            (true, Said::False(_)) => Some("true-but-breaks"),
            (false, Said::True) => Some("false-but-silent"),
            (true, Said::Undecided(_)) => Some("true-but-undecided"),
            (false, Said::Undecided(_)) => Some("false-but-undecided"),
            (_, Said::Other(_)) => Some("other-breaks"),
            (_, Said::Refused(_)) => Some("refused"),
        }
    }
}

fn std() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

/// The design of `files`, each a path and its text, with no table of keys.
fn load<'f>(std: &Std, files: impl Iterator<Item = (&'f str, &'f str)>) -> Design {
    let files = files.map(|(path, text)| {
        let file: DesignFile = path.parse().expect("a design file's path");
        let text = DesignText::read_bytes(text.as_bytes()).expect("a design is text");
        (file, text)
    });
    Design::load(std, files.collect())
}

/// `of` each of `all`, several at once.
fn each<T: Sync, R: Send>(all: &[T], of: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, found) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let nth = next.fetch_add(1, Ordering::Relaxed);
                    let Some(one) = all.get(nth) else { break };
                    let is = of(one);
                    found.lock().expect("no worker fails").insert(nth, is);
                }
            });
        }
    });
    let found = found.into_inner().expect("no worker fails");
    found.into_values().collect()
}

/// Holds the differences that were `found` to those of the file `list` that were asked.
///
/// # Panics
/// A difference that it has not, and one of it that is no more.
fn hold_to(list: &str, found: &BTreeSet<String>, is_asked: impl Fn(&str) -> bool) {
    let read = Disk::read::<Whole>(&parts::folder().join(list)).expect("the list reads");
    let Ok(Some(Whole(text))) = read.present() else {
        panic!("{list} is there");
    };
    let known: BTreeSet<String> = (text.lines())
        .filter(|line| !line.is_empty() && !line.starts_with('#') && is_asked(line))
        .map(str::to_owned)
        .collect();
    let new: Vec<_> = found.difference(&known).collect();
    let gone: Vec<_> = known.difference(found).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "{list} says where the checker differs. It lacks {new:#?}, and these are no more: {gone:#?}"
    );
}

/// How the checker differs where the guide does not settle which of the two is right.
const UNCLEAR: &str = "guide-unclear";

/// The text of a script.
struct Script<'a>(&'a str);

impl Print for Script<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        use std::io::Write as _;
        to.write_all(self.0.as_bytes())
    }
}

/// Whether the statement of each design is true in it, as Z3 says.
fn truths(designs: &[(Cell<'_>, Composed)]) -> Vec<bool> {
    let mut script = "(declare-sort Value)\n(declare-const a Value)\n(declare-const b Value)\n\
                      (declare-const first Value)\n(assert (distinct a b first))\n\
                      (declare-const now Value)\n(declare-const next Value)\n"
        .to_owned();
    for (_, design) in designs {
        script.push_str(&design.asks);
    }
    let mut command = std::process::Command::new("z3");
    command.args(["-T:60", "-in"]);
    let end = Run::new(command, Duration::from_secs(65))
        .stdin(&Script(&script))
        .and_then(|run| Processes.wait(run))
        .expect("Z3 is on PATH");
    let printed = end.printed().out().to_string();
    let answers: Vec<&str> = printed.lines().collect();
    assert_eq!(
        answers.len(),
        designs.len(),
        "Z3 answers each question: {printed}"
    );
    let truths = answers
        .iter()
        .zip(designs)
        .map(|(answer, (cell, _))| match *answer {
            "unsat" => true,
            "sat" => false,
            _ => panic!("Z3 says {answer} of {}", cell.name()),
        });
    truths.collect()
}

/// The cells to ask, as the variable `TABLE` says.
#[derive(Clone, PartialEq, Eq)]
enum Asked {
    /// Those with a plain part: a plain rule, step or place shows a fault of any other two.
    Plain,
    /// Every one.
    All,
    /// Those whose names hold each of these words, which are then shown whole.
    Named(String),
}

impl Asked {
    fn read() -> Asked {
        let words = Env::read::<Whole>("TABLE").present();
        match words.expect("the variable reads") {
            None => Asked::Plain,
            Some(Whole(words)) if words == "all" => Asked::All,
            Some(Whole(words)) => Asked::Named(words),
        }
    }

    fn has(&self, cell: &Cell<'_>) -> bool {
        match self {
            Asked::Plain => {
                let (statement, step, place) = (cell.statement.0, cell.step.0, cell.place.0);
                statement == "state" || step == "transition" || place == "var"
            }
            Asked::All => true,
            Asked::Named(words) => {
                let name = cell.name();
                let mut words = words.split(' ');
                words.all(|word| name.split(' ').any(|one| one == word))
            }
        }
    }
}

/// The share of the cells that this run asks the checker about, as the variable
/// `TABLE_PART` says: `2/5` is the second of five.
struct Share {
    nth: usize,
    of: usize,
}

impl Share {
    fn read() -> Share {
        let part = Env::read::<Whole>("TABLE_PART").present();
        let Some(Whole(part)) = part.expect("the variable reads") else {
            return Share { nth: 1, of: 1 };
        };
        let (nth, of) = part.split_once('/').expect("a part is as `2/5`");
        let [nth, of] = [nth, of].map(|one| one.parse().expect("a part is as `2/5`"));
        assert!((1..=of).contains(&nth), "{nth} is one of {of}");
        Share { nth, of }
    }

    /// Whether it has the cells of these three names, in this order: place, step, statement.
    fn has<'n>(&self, names: impl IntoIterator<Item = &'n str>) -> bool {
        let bytes = names.into_iter().flat_map(str::bytes);
        bytes.map(usize::from).sum::<usize>() % self.of + 1 == self.nth
    }
}

/// Each design of `cells`, and how many cells have none for each reason.
///
/// # Panics
/// A part that leaves something out without a reason.
fn composed<'p>(
    parts: &Parts,
    cells: &[Cell<'p>],
) -> (Vec<(Cell<'p>, Composed)>, BTreeMap<String, usize>) {
    let (mut designs, mut cannot, mut faulty) = (Vec::new(), BTreeMap::new(), BTreeSet::new());
    for cell in cells {
        match parts.designs(cell) {
            Ok(of) => designs.extend(of.into_iter().map(|one| (*cell, one))),
            Err(NoDesign::Cannot(why)) => *cannot.entry(why).or_insert(0) += 1,
            Err(NoDesign::Faulty(why)) => {
                faulty.insert(format!("{}: {why}", cell.name()));
            }
        }
    }
    assert!(
        faulty.is_empty(),
        "each part says why it leaves something out: {faulty:#?}"
    );
    (designs, cannot)
}

#[test]
fn each_cell_has_designs_or_a_reason_for_none() {
    let parts = Parts::read();
    composed(&parts, &parts.cells());
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn the_checker_says_of_each_statement_whether_it_is_true() {
    let (parts, asked, share) = (Parts::read(), Asked::read(), Share::read());
    let is_shown = matches!(asked, Asked::Named(_));
    let cells: Vec<Cell<'_>> = (parts.cells().into_iter())
        .filter(|cell| asked.has(cell))
        .collect();
    let (designs, cannot) = composed(&parts, &cells);
    let truths = truths(&designs);
    let mut both: BTreeMap<(&str, &str), BTreeSet<bool>> = BTreeMap::new();
    for ((cell, _), is_true) in designs.iter().zip(&truths) {
        let of = (cell.statement.0, cell.place.0);
        both.entry(of).or_default().insert(*is_true);
    }
    let mut mine: Vec<_> = designs.iter().zip(truths).collect();
    mine.retain(|((cell, _), _)| share.has([cell.place.0, cell.step.0, cell.statement.0]));
    let std = std();
    let found = each(&mine, |((cell, design), _)| {
        let files = std::iter::once(("a.fair", design.text.as_str()));
        Said::of(&load(&std, files).check(Vec::new()), cell.stand)
    });
    let (mut report, mut counts) = (String::new(), BTreeMap::new());
    let mut differing: BTreeMap<_, (Vec<&str>, Said)> = BTreeMap::new();
    for (((cell, design), is_true), said) in mine.iter().zip(found) {
        let (statement, step, place) = (cell.statement.0, cell.step.0, cell.place.0);
        let writes = design.writes.word();
        let mut differs = said.differs(*is_true);
        if differs.is_some() && cell.step.1.unclear.is_some() {
            differs = Some(UNCLEAR);
        }
        *counts
            .entry(differs.unwrap_or("the same"))
            .or_insert(0_usize) += 1;
        if is_shown {
            let name = cell.name();
            let _ = writeln!(
                report,
                "== {name} {writes}: {is_true}\n{}-- {said:?}",
                design.text
            );
        } else if let Some(how) = differs {
            let group = (how, place, step, statement, writes);
            let (stands, _) = differing.entry(group).or_insert((Vec::new(), said));
            stands.push(cell.stand.word());
        }
    }
    let mut lines = BTreeSet::new();
    for ((how, place, step, statement, writes), (stands, said)) in differing {
        let stands = stands.join(",");
        let line = format!("{how}\t{place}\t{step}\t{statement}\t{stands}\t{writes}");
        let _ = writeln!(report, "{line}\t{said:?}");
        lines.insert(line);
    }
    println!(
        "{report}{} cells, and no design has the parts of {cannot:#?}",
        cells.len()
    );
    println!("{} designs: {counts:#?}", mine.len());
    if !is_shown {
        both.retain(|_, truths| truths.len() < 2);
        assert!(
            both.is_empty(),
            "each statement is true of a place and false of it: {both:?}"
        );
    }
    if asked == Asked::Plain {
        hold_to("known_cells.tsv", &lines, |line| {
            share.has(line.split('\t').skip(1).take(3))
        });
    }
}
