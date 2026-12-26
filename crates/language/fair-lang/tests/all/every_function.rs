//! Rules over functions with no body, made at random and checked against every
//! function there is. Each group states something of two functions over three
//! values, by their contracts and by rules outside them, and asks a rule of a
//! function that calls them. A rule said to hold does under each pair of
//! functions that meets all that is stated, one said to break breaks under one
//! of them, and a stated rule said to fit leaves one.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::num::NonZeroU64;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// How many values the type of each group has.
const VALUES: usize = 3;

/// How many sets of rules are drawn. A run of a hundred takes an hour.
const SEEDS: u64 = 1;

/// What a function gives at each value.
type Gives = [usize; VALUES];

/// Numbers that follow one another by a fixed rule.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let count = u64::try_from(count).expect("few");
        usize::try_from(self.0 % count).expect("few")
    }
}

/// The type of a group's values, and how a design writes it.
#[derive(Clone, Copy)]
enum Kind {
    /// An enum of three.
    Hue,
    /// The ints from 0 to 2.
    Few,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Hue => "hue",
            Kind::Few => "few",
        }
    }

    fn value(self, nth: usize) -> &'static str {
        match self {
            Kind::Hue => ["hue.red", "hue.green", "hue.blue"][nth],
            Kind::Few => ["0", "1", "2"][nth],
        }
    }
}

/// A value: a variable, one written, what a function gives, or what the
/// function under which it is stated gives.
enum Term {
    Read(usize),
    Written(usize),
    Call(usize, Box<Term>),
    Given,
}

/// How two values compare.
#[derive(Clone, Copy)]
enum Compared {
    Same,
    Other,
    Less,
}

/// A condition on values.
enum Said {
    Compares(Term, Compared, Term),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
    Follows(Box<Said>, Box<Said>),
}

/// What a condition may read, and how it is written.
#[derive(Clone, Copy)]
struct Names {
    kind: Kind,
    /// The number of the group, which its functions' names have.
    group: usize,
    /// How many variables it has.
    vars: usize,
    /// What a contract calls the value given, where it is one.
    given: Option<&'static str>,
    /// Which of the two functions it may call.
    calls: [bool; 2],
}

impl Term {
    fn any(dice: &mut Dice, names: Names, deep: usize) -> Term {
        let of = dice.below(2);
        if deep > 0 && names.calls[of] && dice.below(3) > 0 {
            return Term::Call(of, Box::new(Term::any(dice, names, deep - 1)));
        }
        if dice.below(4) == 0 {
            Term::Written(dice.below(VALUES))
        } else {
            Term::Read(dice.below(names.vars))
        }
    }

    fn shown(&self, names: Names) -> String {
        match self {
            Term::Read(at) => ["x", "y"][*at].to_owned(),
            Term::Written(nth) => names.kind.value(*nth).to_owned(),
            Term::Call(of, at) => {
                format!("{}{}({})", ["f", "g"][*of], names.group, at.shown(names))
            }
            Term::Given => names.given.expect("a contract gives a value").to_owned(),
        }
    }

    /// Whether it reads each function, and the value given last.
    fn reads(&self) -> [bool; 3] {
        match self {
            Term::Read(_) | Term::Written(_) => [false; 3],
            Term::Call(of, at) => {
                let mut reads = at.reads();
                reads[*of] = true;
                reads
            }
            Term::Given => [false, false, true],
        }
    }

    fn value(&self, vars: &[usize], given: usize, functions: &[Gives; 2]) -> usize {
        match self {
            Term::Read(at) => vars[*at],
            Term::Written(nth) => *nth,
            Term::Call(of, at) => functions[*of][at.value(vars, given, functions)],
            Term::Given => given,
        }
    }
}

impl Said {
    /// A condition of at most `large` steps.
    fn any(dice: &mut Dice, names: Names, large: usize) -> Said {
        if large == 0 || dice.below(3) == 0 {
            let one = match names.given {
                Some(_) if dice.below(4) > 0 => Term::Given,
                _ => Term::any(dice, names, 2),
            };
            let how = match (names.kind, dice.below(4)) {
                (Kind::Few, 0) => Compared::Less,
                (_, 0 | 1) => Compared::Other,
                _ => Compared::Same,
            };
            return Said::Compares(one, how, Term::any(dice, names, 1));
        }
        let mut part = || Box::new(Said::any(dice, names, large - 1));
        let (one, other) = (part(), part());
        match dice.below(4) {
            0 => Said::Not(one),
            1 => Said::Both(one, other),
            2 => Said::Either(one, other),
            _ => Said::Follows(one, other),
        }
    }

    fn shown(&self, names: Names) -> String {
        match self {
            Said::Compares(one, how, other) => {
                let how = match how {
                    Compared::Same => "=",
                    Compared::Other => "≠",
                    Compared::Less => "<",
                };
                format!("{} {how} {}", one.shown(names), other.shown(names))
            }
            Said::Not(one) => format!("¬ ({})", one.shown(names)),
            Said::Both(one, other) => {
                format!("({}) ∧ ({})", one.shown(names), other.shown(names))
            }
            Said::Either(one, other) => {
                format!("({}) ∨ ({})", one.shown(names), other.shown(names))
            }
            Said::Follows(one, other) => {
                format!("({}) ⇒ ({})", one.shown(names), other.shown(names))
            }
        }
    }

    /// Whether it reads each function, and the value given last.
    fn reads(&self) -> [bool; 3] {
        let either = |one: [bool; 3], other: [bool; 3]| [0, 1, 2].map(|at| one[at] || other[at]);
        match self {
            Said::Compares(one, _, other) => either(one.reads(), other.reads()),
            Said::Not(one) => one.reads(),
            Said::Both(one, other) | Said::Either(one, other) | Said::Follows(one, other) => {
                either(one.reads(), other.reads())
            }
        }
    }

    /// One that reads something of `of`, made as [`Said::any`] does.
    fn reading(dice: &mut Dice, names: Names, large: usize, of: &[usize]) -> Said {
        loop {
            let said = Said::any(dice, names, large);
            if of.iter().any(|at| said.reads()[*at]) {
                return said;
            }
        }
    }

    fn holds(&self, vars: &[usize], given: usize, functions: &[Gives; 2]) -> bool {
        let part = |one: &Said| one.holds(vars, given, functions);
        match self {
            Said::Compares(one, how, other) => {
                let one = one.value(vars, given, functions);
                let other = other.value(vars, given, functions);
                match how {
                    Compared::Same => one == other,
                    Compared::Other => one != other,
                    Compared::Less => one < other,
                }
            }
            Said::Not(one) => !part(one),
            Said::Both(one, other) => part(one) && part(other),
            Said::Either(one, other) => part(one) || part(other),
            Said::Follows(one, other) => !part(one) || part(other),
        }
    }

    /// Whether it holds at every two values.
    fn holds_at_each(&self, functions: &[Gives; 2]) -> bool {
        let each = 0..VALUES * VALUES;
        { each }.all(|at| self.holds(&[at % VALUES, at / VALUES], 0, functions))
    }
}

/// How a contract is written.
#[derive(Clone, Copy)]
enum Contract {
    /// In the type of what it gives.
    Typed,
    /// In a rule under the function.
    Ruled,
}

/// A group: what is stated of two functions, and a rule that rests on it.
struct Group {
    names: Names,
    contracts: [Option<(Contract, Said)>; 2],
    /// Each rule outside them, and whether it is a fact of the outside world.
    stated: Vec<(Said, bool)>,
    asked: Said,
}

impl Group {
    /// One whose contracts some two of `every` functions meet.
    fn any(dice: &mut Dice, group: usize, every: &[[Gives; 2]]) -> Group {
        loop {
            let mut group = Group::made(dice, group);
            let stated = std::mem::take(&mut group.stated);
            if every.iter().any(|two| group.meets(two, [true, true], None)) {
                group.stated = stated;
                return group;
            }
        }
    }

    fn made(dice: &mut Dice, group: usize) -> Group {
        let kind = [Kind::Hue, Kind::Few][dice.below(2)];
        let names = Names {
            kind,
            group,
            vars: 2,
            given: None,
            calls: [true, true],
        };
        let mut contract = |own: usize| {
            let how = match dice.below(3) {
                0 => return None,
                1 => (Contract::Typed, "self"),
                _ => (Contract::Ruled, "result"),
            };
            // One in three says something of the other function.
            let others = dice.below(3) == 0;
            let names = Names {
                vars: 1,
                given: Some(how.1),
                calls: [others && own == 1, others && own == 0],
                ..names
            };
            Some((how.0, Said::reading(dice, names, 1, &[2])))
        };
        let contracts = [contract(0), contract(1)];
        let stated = (0..dice.below(3))
            .map(|_| (Said::reading(dice, names, 1, &[0, 1]), dice.below(4) == 0))
            .collect();
        Group {
            names,
            contracts,
            stated,
            asked: Said::reading(dice, names, 2, &[0, 1]),
        }
    }

    /// Writes it after `text`, and gives the 1-based line of each stated rule,
    /// then of the one asked.
    fn write(&self, text: &mut String) -> Vec<usize> {
        let of = self.names.group;
        let ty = self.names.kind.name();
        let mut lines = Vec::new();
        let line = |text: &mut String, says: &str| {
            writeln!(text, "{says}").expect("a text is written");
            text.lines().count()
        };
        for (contract, name) in self.contracts.iter().zip(["f", "g"]) {
            let given = |given| Names {
                given: Some(given),
                ..self.names
            };
            let silent = format!("fn {name}{of}(x: {ty}) → {ty}");
            let head = format!("{silent} ∈ {ty}");
            match contract {
                Some((Contract::Typed, said)) => {
                    let said = said.shown(given("self"));
                    line(text, &format!("{head} where {said}"));
                }
                Some((Contract::Ruled, said)) => {
                    let said = said.shown(given("result"));
                    line(text, &silent);
                    line(text, &format!("  rule c_{name}{of} must then {said}"));
                }
                None => {
                    line(text, &head);
                }
            }
        }
        for (nth, (said, is_assumed)) in self.stated.iter().enumerate() {
            let said = said.shown(self.names);
            lines.push(line(
                text,
                &format!("rule l{of}_{nth} must then ∀ x, y ∈ {ty} · {said}"),
            ));
            if *is_assumed {
                line(text, "  via fact { of = world, source = \"its manual\" }");
            }
        }
        let asked = self.asked.shown(self.names);
        line(
            text,
            &format!("fn h{of}(x: {ty}, y: {ty}) → bool = {asked}"),
        );
        lines.push(line(text, &format!("  rule r{of} must then result")));
        lines
    }

    /// Which functions what is stated of one that `said` reads rests on.
    fn linked(&self, said: &Said) -> [bool; 2] {
        let both = |[f, g, _]: [bool; 3]| f && g;
        let own = [[true, false, false], [false, true, false]];
        let contracts = self.contracts.iter().zip(own).any(|(said, own)| {
            let reads = said.as_ref().map_or([false; 3], |(_, said)| said.reads());
            both([0, 1, 2].map(|at| own[at] || reads[at]))
        });
        let [f, g, _] = said.reads();
        if contracts || self.stated.iter().any(|(said, _)| both(said.reads())) {
            [true, true]
        } else {
            [f, g]
        }
    }

    /// Whether `functions` meet each contract of one `of` them, and each rule
    /// outside them that reads one of those, but the one at `but`.
    fn meets(&self, functions: &[Gives; 2], of: [bool; 2], but: Option<usize>) -> bool {
        let contracts = self.contracts.iter().zip(functions).zip(of);
        let mut contracts = contracts.filter(|(_, is_of)| *is_of);
        let contracts = contracts.all(|((said, gives), _)| {
            said.as_ref()
                .is_none_or(|(_, said)| (0..VALUES).all(|x| said.holds(&[x], gives[x], functions)))
        });
        let stated = self.stated.iter().enumerate().filter(|(at, (said, _))| {
            let [f, g, _] = said.reads();
            Some(*at) != but && (f && of[0] || g && of[1])
        });
        contracts && { stated }.all(|(_, (said, _))| said.holds_at_each(functions))
    }
}

/// Every two functions.
fn every_two() -> Vec<[Gives; 2]> {
    let gives = |nth: usize| [nth % 3, nth / 3 % 3, nth / 9 % 3];
    let count = VALUES.pow(3);
    (0..count * count)
        .map(|nth| [gives(nth % count), gives(nth / count)])
        .collect()
}

/// How often each kind of rule had each answer.
type Tally = BTreeMap<(&'static str, String), usize>;

/// Checks `groups` with `work` for each goal, and counts the answers.
fn check(std: &Std, every: &[[Gives; 2]], groups: &[Group], work: u64, tally: &mut Tally) {
    let mut text = "# fair\nuse std.observed { fact, outside }\ncomponent world\n  via outside\n\
                    enum hue = red | green | blue\n"
        .to_owned();
    text += "type few = int where self ∈ 0 .. 2\n";
    let lines: Vec<_> = groups.iter().map(|group| group.write(&mut text)).collect();
    let file: DesignFile = "a.fair".parse().expect("a design file's path");
    let read = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
    let limits =
        ProverLimits::defaults().with_work_budget(NonZeroU64::new(work).expect("some work"));
    let design = Design::load(std, [(file, read)].into_iter().collect());
    let checked = design.check_with_limits(Vec::new(), limits);
    let said = |line: usize| {
        let mut found = checked
            .findings()
            .iter()
            .filter(|found| (found.line()).is_some_and(|at| usize::try_from(at.get()) == Ok(line)));
        let families = ["steps.", "composition.", "types.", "checker.", "model."];
        let found = found.find(|found| {
            let code = found.key().code.to_string();
            families.iter().any(|family| code.starts_with(family))
        });
        found.map_or(("holds".to_owned(), String::new()), |found| {
            let code = found.key().code.to_string();
            (code, Plainly(found.text()).to_string())
        })
    };
    let mut wrong = Vec::new();
    for (group, lines) in groups.iter().zip(&lines) {
        let meets = |of, but| every.iter().filter(move |two| group.meets(two, of, but));
        let both = [true, true];
        let some = meets(both, None).next().is_some();
        let (asked, stated) = lines.split_last().expect("one asked");
        let mut judge = |kind, line: usize, (code, words): (String, String), right: bool| {
            if !right {
                let mut from = String::new();
                group.write(&mut from);
                wrong.push(format!("line {line}: {code} {words}\n{from}"));
            }
            *tally.entry((kind, code)).or_default() += 1;
        };
        for (nth, line) in stated.iter().enumerate() {
            let (code, words) = said(*line);
            let assumed = group.stated[nth].1;
            let implied =
                || meets(both, Some(nth)).all(|two| group.stated[nth].0.holds_at_each(two));
            let linked = group.linked(&group.stated[nth].0);
            let fits = meets(linked, None).next().is_some();
            let right = match code.as_str() {
                "holds" => fits || implied(),
                "steps.breaks" => !fits,
                "steps.stated_undecided" | "steps.undecided" => true,
                _ => false,
            };
            let kind = match (assumed, fits) {
                (true, true) => "outside, can hold",
                (true, false) => "outside, cannot hold",
                (false, true) => "of the design, can hold",
                (false, false) => "of the design, cannot hold",
            };
            judge(kind, *line, (code, words), right);
        }
        let (code, words) = said(*asked);
        let is_true = meets(both, None).all(|two| group.asked.holds_at_each(two));
        let right = match code.as_str() {
            "holds" => is_true,
            // What is stated can hold of the calls it names, if of no others.
            "steps.breaks" => !is_true || !some,
            "steps.undecided" => true,
            _ => false,
        };
        let kind = match (some, is_true) {
            (false, _) => "asked of none",
            (true, true) => "asked, true",
            (true, false) => "asked, false",
        };
        judge(kind, *asked, (code, words), right);
    }
    let count = groups.len();
    assert!(
        wrong.is_empty(),
        "{} of {count}: {}",
        wrong.len(),
        wrong.join("\n\n")
    );
}

#[test]
fn what_is_said_of_functions_with_no_body_is_right() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let mut tally = Tally::new();
    let every = every_two();
    for seed in 1..=SEEDS {
        let mut dice = Dice(0x9e37_79b9 * seed);
        for work in [20_000, 200_000, 2_000_000] {
            let groups: Vec<_> = (0..100)
                .map(|nth| Group::any(&mut dice, nth, &every))
                .collect();
            check(&std, &every, &groups, work, &mut tally);
        }
    }
    eprintln!("{tally:#?}");
}
