//! Rules over every value of an endless type, made at random and checked: a
//! rule said to hold, or to hold up to a size, is true, and one said to break
//! is false. Texts that are only compared are told apart by what the rule
//! names and by which of them its set holds, so a few of each kind decide a
//! rule that nests two binders, which this counts out on its own. Numbers are
//! compared with those a term makes too.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::fmt::Write as _;
use std::num::NonZeroU64;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// How many binders a rule nests at most.
const DEEP: usize = 2;

/// How many sets of rules are drawn. A run of a hundred takes an hour.
const SEEDS: u64 = 1;

/// How many texts a rule names: a written one and two inputs.
const NAMED: usize = 3;

/// Numbers that follow one another by a fixed rule.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % count
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        let nth = self.below(u64::try_from(of.len()).expect("few"));
        of[usize::try_from(nth).expect("few")]
    }
}

/// A condition. A text is one of those named, then those bound, the outermost
/// first.
enum Said {
    Same(usize, usize),
    Held(usize),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
    Every(Box<Said>),
    Some(Box<Said>),
}

/// The names of the texts, in their order.
const TEXTS: [&str; NAMED + DEEP] = ["\"a\"", "t", "u", "k", "j"];

impl Said {
    /// A condition under `bound` binders, of at most `large` steps.
    fn any(dice: &mut Dice, bound: usize, large: u64) -> Said {
        let texts: Vec<usize> = (0..NAMED + bound).collect();
        if large == 0 {
            // What reads the text bound last tells more than what does not.
            let any = dice.one(&texts);
            let of = dice.one(&[NAMED + bound - 1, any]);
            return match dice.below(4) {
                0 => Said::Held(of),
                _ => Said::Same(of, dice.one(&texts)),
            };
        }
        let mut part = |bound| Box::new(Said::any(dice, bound, large - 1));
        match large {
            _ if bound < DEEP && large % 2 == 1 => {
                let part = part(bound + 1);
                match dice.below(2) {
                    0 => Said::Every(part),
                    _ => Said::Some(part),
                }
            }
            _ => {
                let (one, other) = (part(bound), part(bound));
                match dice.below(5) {
                    0 => Said::Not(one),
                    1 | 2 => Said::Both(one, other),
                    _ => Said::Either(one, other),
                }
            }
        }
    }

    /// It, as a design writes it under `bound` binders.
    fn shown(&self, bound: usize) -> String {
        let under = |of: &Said| of.shown(bound + 1);
        let of = TEXTS.get(NAMED + bound).copied().unwrap_or_default();
        match self {
            Said::Same(one, other) => format!("{} = {}", TEXTS[*one], TEXTS[*other]),
            Said::Held(one) => format!("{} ∈ ts", TEXTS[*one]),
            Said::Not(one) => format!("¬ ({})", one.shown(bound)),
            Said::Both(one, other) => {
                format!("({}) ∧ ({})", one.shown(bound), other.shown(bound))
            }
            Said::Either(one, other) => {
                format!("({}) ∨ ({})", one.shown(bound), other.shown(bound))
            }
            Said::Every(one) => format!("∀ {of} ∈ text · {}", under(one)),
            Said::Some(one) => format!("∃ {of} ∈ text · {}", under(one)),
        }
    }

    /// Whether it holds where the texts are `texts` of `all`, of which the set
    /// has those `held`.
    fn holds(&self, texts: &mut Vec<usize>, held: &[bool]) -> bool {
        let mut bound = |of: &Said, until: bool| {
            (0..held.len()).any(|text| {
                texts.push(text);
                let holds = of.holds(texts, held);
                texts.pop();
                holds == until
            })
        };
        match self {
            Said::Every(of) => !bound(of, false),
            Said::Some(of) => bound(of, true),
            Said::Same(one, other) => texts[*one] == texts[*other],
            Said::Held(one) => held[texts[*one]],
            Said::Not(one) => !one.holds(texts, held),
            Said::Both(one, other) => one.holds(texts, held) && other.holds(texts, held),
            Said::Either(one, other) => one.holds(texts, held) || other.holds(texts, held),
        }
    }

    /// Whether it holds of every text and set: at each way the named texts
    /// are the same or not, with each set of them and of up to [`DEEP`] more,
    /// and as many texts in none.
    fn is_true(&self) -> bool {
        (0..2).all(|t| {
            (0..NAMED).all(|u| {
                (0..1_usize << NAMED).all(|named| {
                    (0..=DEEP).all(|more| {
                        let mut held = vec![false; NAMED + 2 * DEEP];
                        for (at, one) in held.iter_mut().enumerate() {
                            *one = match at.checked_sub(NAMED) {
                                None => named & (1 << at) != 0,
                                Some(after) => after < more,
                            };
                        }
                        self.holds(&mut vec![0, t, u], &held)
                    })
                })
            })
        })
    }
}

/// A number: one named, one bound, or one a term makes of the named.
#[derive(Clone, Copy)]
enum Number {
    Read(usize),
    Made(usize),
}

/// The numbers made of the named ones, as a design writes them: each has at
/// most the size of a few of its parts.
const MADE: [&str; 5] = [
    "(m + 1)",
    "length([m, n])",
    "(m - n)",
    "7",
    "(count x ∈ { m, n, 2 } · x > 1)",
];

/// The names of the numbers, in their order.
const NUMBERS: [&str; 2 + DEEP] = ["m", "n", "k", "j"];

impl Number {
    fn any(dice: &mut Dice, bound: usize) -> Number {
        if dice.below(3) == 0 {
            Number::Made(dice.one(&[0, 1, 2, 3, 4]))
        } else {
            let each: Vec<usize> = (0..2 + bound).collect();
            Number::Read(dice.one(&each))
        }
    }

    fn shown(self) -> &'static str {
        match self {
            Number::Read(at) => NUMBERS[at],
            Number::Made(at) => MADE[at],
        }
    }

    fn value(self, each: &[i64]) -> i64 {
        let (m, n) = (each[0], each[1]);
        match self {
            Number::Read(at) => each[at],
            Number::Made(0) => m + 1,
            Number::Made(1) => 2,
            Number::Made(2) => m - n,
            Number::Made(3) => 7,
            Number::Made(_) => {
                let mut of = vec![m, n, 2];
                of.sort_unstable();
                of.dedup();
                i64::try_from(of.iter().filter(|x| **x > 1).count()).expect("few")
            }
        }
    }
}

/// A way to say that two numbers are the same.
#[derive(Clone, Copy)]
enum Way {
    Plain,
    /// By a function that compares them.
    Called,
    /// That one is among the others written.
    Among,
    /// As the one field of a record.
    Held,
    /// That one is in a range of the other alone.
    Ranged,
    /// That one is the key of a map of the other alone.
    Keyed,
}

/// What the ways to say it need.
const HELPERS: &str = "type wide = int where self ∈ -100 .. 100\n\
    record cell { n: int }\n\
    fn same(one: int, other: int) → bool = one = other\n\
    fn either_is(one: int, other: int) → bool = same(one, other) ∨ same(other, one)\n";

impl Way {
    fn any(dice: &mut Dice) -> Way {
        dice.one(&[
            Way::Plain,
            Way::Plain,
            Way::Called,
            Way::Among,
            Way::Held,
            Way::Ranged,
            Way::Keyed,
        ])
    }

    fn says(self, one: &str, other: &str) -> String {
        match self {
            Way::Plain => format!("{one} = {other}"),
            Way::Called => format!("either_is({one}, {other})"),
            Way::Among => format!("{one} ∈ {{ {other}, {other} }}"),
            Way::Held => format!("cell {{ n = {one} }} = cell {{ n = {other} }}"),
            Way::Ranged => format!("(∃ i ∈ {other} .. {other} · i = {one})"),
            Way::Keyed => format!("lookup({{ {other}: 1 }}, {one}) ≠ none"),
        }
    }
}

/// A binder over every int, or over those from -100 to 100.
#[derive(Clone, Copy)]
struct Binds {
    is_every: bool,
    is_wide: bool,
}

/// A condition on numbers: that two are the same or not, joined by `∧` or
/// `∨`, under binders over many ints.
struct OfNumbers {
    /// Each binder, the outermost first.
    binders: Vec<Binds>,
    /// Whether its parts are joined by `∧`.
    both: bool,
    /// Each part: two numbers, whether they are the same, and how that is
    /// said.
    parts: Vec<(Number, Number, bool, Way)>,
}

impl OfNumbers {
    fn any(dice: &mut Dice) -> OfNumbers {
        let bound = 1 + usize::from(dice.below(3) == 0);
        let parts = (0..2 + dice.below(2)).map(|_| {
            let last = Number::Read(1 + bound);
            let one = dice.one(&[last, Number::Read(bound)]);
            let (one, other) = (one, Number::any(dice, bound));
            (one, other, dice.below(2) == 0, Way::any(dice))
        });
        let parts = parts.collect();
        let binders = (0..bound).map(|_| Binds {
            is_every: dice.below(2) == 0,
            is_wide: dice.below(4) == 0,
        });
        OfNumbers {
            binders: binders.collect(),
            both: dice.below(2) == 0,
            parts,
        }
    }

    fn shown(&self) -> String {
        let binders = self.binders.iter().zip(&NUMBERS[2..]).map(|(binds, of)| {
            let quant = if binds.is_every { "∀" } else { "∃" };
            let ty = if binds.is_wide { "wide" } else { "int" };
            format!("{quant} {of} ∈ {ty} · ")
        });
        let parts = self.parts.iter().map(|(one, other, same, way)| {
            let says = way.says(one.shown(), other.shown());
            let is = if *same { "" } else { "¬ " };
            format!("{is}({says})")
        });
        let joined = if self.both { " ∧ " } else { " ∨ " };
        binders.collect::<String>() + &parts.collect::<Vec<_>>().join(joined)
    }

    /// Whether it holds where the numbers are `each`: a binder's number is
    /// one of those it may be compared with, or another.
    fn holds(&self, each: &mut Vec<i64>) -> bool {
        if let Some(binds) = self.binders.get(each.len() - 2) {
            let mut tried: Vec<i64> = each.clone();
            tried.extend((0..5).map(|made| Number::Made(made).value(each)));
            // One of twelve is none of those.
            tried.extend(40..52);
            tried.retain(|one| !binds.is_wide || (-100..=100).contains(one));
            let found = tried.into_iter().any(|one| {
                each.push(one);
                let holds = self.holds(each);
                each.pop();
                holds != binds.is_every
            });
            return found != binds.is_every;
        }
        let mut parts = self.parts.iter();
        let part = |(one, other, same, _): &(Number, Number, bool, Way)| {
            (one.value(each) == other.value(each)) == *same
        };
        if self.both {
            parts.all(part)
        } else {
            parts.any(part)
        }
    }

    /// Whether it holds of every two inputs from `-size` to `size`.
    fn is_true(&self, size: i64) -> bool {
        (-size..=size).all(|m| (-size..=size).all(|n| self.holds(&mut vec![m, n])))
    }

    /// Whether it holds of every two inputs: those to 8, and those by an end
    /// of the ints a binder may be over, have one of each that it tells apart.
    fn is_true_of_all(&self) -> bool {
        let far = [-250, -101, -100, -99, 99, 100, 101, 250];
        let tried: Vec<i64> = (-8..=8).chain(far).collect();
        (tried.iter()).all(|m| tried.iter().all(|n| self.holds(&mut vec![*m, *n])))
    }
}

/// A rule to check.
struct Asked {
    inputs: &'static str,
    says: String,
    /// Whether it holds of every input from size 0 to this one, for each size
    /// to 8.
    is_true: [bool; 9],
    /// Whether it holds of every input.
    is_true_of_all: bool,
}

/// Checks `rules` with `work` for each, and gives how many were said to hold
/// up to a size.
fn check(std: &Std, rules: &[Asked], work: u64) -> usize {
    let mut text = format!("# fair\n{HELPERS}");
    let above = text.lines().count();
    for (nth, Asked { inputs, says, .. }) in rules.iter().enumerate() {
        writeln!(text, "fn f{nth}({inputs}) → bool = {says}").expect("a text is written");
        writeln!(text, "  rule r{nth} must then result").expect("a text is written");
    }
    let file: DesignFile = "a.fair".parse().expect("a design file's path");
    let read = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
    let limits =
        ProverLimits::defaults().with_work_budget(NonZeroU64::new(work).expect("some work"));
    let design = Design::load(std, [(file, read)].into_iter().collect());
    let checked = design.check_with_limits(None, Vec::new(), limits);
    let (mut sized, mut wrong) = (0, Vec::new());
    for (nth, asked) in rules.iter().enumerate() {
        let Asked {
            says,
            is_true,
            is_true_of_all,
            ..
        } = asked;
        // Two lines of each rule, the second its own.
        let line = above + 2 * nth + 2;
        let found = (checked.findings().iter())
            .filter(|found| {
                found
                    .line()
                    .is_some_and(|at| usize::try_from(at.get()) == Ok(line))
            })
            .find(|found| !found.key().code.to_string().starts_with("open."));
        let code = found.map(|found| found.key().code.to_string());
        let words = found.map(|found| Plainly(found.text()).to_string());
        let words = words.unwrap_or_default();
        let size = (words.split_once("it holds at every value up to size "))
            .and_then(|(_, rest)| rest.split(',').next()?.parse::<usize>().ok());
        sized += usize::from(size.is_some());
        let right = match code.as_deref() {
            None => *is_true_of_all,
            Some("steps.breaks") => !is_true_of_all,
            Some("steps.undecided") => size.is_none_or(|size| is_true[size]),
            Some(_) => false,
        };
        if !right {
            wrong.push(format!("{says}: {code:?} {words}"));
        }
    }
    let count = rules.len();
    assert!(wrong.is_empty(), "{} of {count}: {wrong:#?}", wrong.len());
    sized
}

/// Asks the rules `any` makes with little work, so more is left to the small
/// values, and with more: some are said to hold up to a size.
fn are_right(any: impl Fn(&mut Dice, usize) -> Asked) {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let mut sized = 0;
    for seed in 1..=SEEDS {
        let mut dice = Dice(0x9e37_79b9 * seed);
        for work in [20_000, 200_000, 2_000_000] {
            let rules: Vec<_> = (0..150).map(|nth| any(&mut dice, nth)).collect();
            sized += check(&std, &rules, work);
        }
    }
    assert!(sized > 10, "only {sized} were computed at small values");
}

#[test]
fn what_is_said_of_every_text_is_right() {
    are_right(|dice, nth| {
        let said = Said::any(dice, 0, 3 + u64::from(nth % 3 == 0));
        Asked {
            inputs: "t: text, u: text, ts: set[text]",
            says: said.shown(0),
            is_true: [said.is_true(); 9],
            is_true_of_all: said.is_true(),
        }
    });
}

#[test]
fn what_is_said_of_every_int_beside_those_a_term_makes_is_right() {
    are_right(|dice, _| {
        let said = OfNumbers::any(dice);
        Asked {
            inputs: "m: int, n: int",
            says: said.shown(),
            is_true: std::array::from_fn(|size| said.is_true(i64::try_from(size).expect("few"))),
            is_true_of_all: said.is_true_of_all(),
        }
    });
}
