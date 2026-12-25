//! Rules over the steps of machines, made at random and checked against every
//! run there is. Each design has two machines, of which one sends the other its
//! events, or one that runs over each of two jobs, or both a lone one and one
//! over the jobs, with an op that rules serve. A search written here walks every
//! state a run comes to where each rule holds before each step, and says which
//! steps break a rule. A step said to break one does, and the rule is said to
//! hold across each other.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// How many events that no step took yet a run is known to follow in order.
const WAITING: usize = 4;

/// Numbers that follow one another by a fixed rule.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        todo!()
    }
}

/// A condition on what holds in a state, each thing by its number.
enum Said {
    Is(usize),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
}

impl Said {
    /// One of at most `large` steps over what `of` numbers.
    fn any(dice: &mut Dice, of: &[usize], large: usize) -> Said {
        todo!()
    }

    fn shown(&self, names: &[String]) -> String {
        todo!()
    }

    /// Whether it reads what `of` numbers.
    fn reads(&self, of: usize) -> bool {
        todo!()
    }

    fn holds(&self, is: &dyn Fn(usize) -> bool) -> bool {
        todo!()
    }
}

/// Where a case of a transition goes.
#[derive(Clone, Copy)]
enum Goes {
    Stays,
    To(usize),
    Exits,
}

/// The bits a machine's effects set, by their number.
const BITS: [&str; 2] = ["x", "y"];

/// One case of a transition: where it goes, the bits it sets in turn, each to
/// what a condition gives, and the event it sends.
struct Case {
    goes: Goes,
    sets: Vec<(usize, Said)>,
    /// Whether one call sets its two bits, the first by a call it makes.
    as_one: bool,
    sends: Option<usize>,
}

impl Case {
    /// `state` once it set its bits, where `is` says what holds in one and `set`
    /// sets a bit of one.
    fn set<S: Clone>(
        &self,
        state: &S,
        is: impl Fn(&S, usize) -> bool,
        set: impl Fn(&mut S, usize, bool),
    ) -> S {
        todo!()
    }

    /// The calls that set its bits, of the effects of the machine whose states
    /// are `state`, each given `on` first.
    fn calls(&self, state: &str, on: &str, names: &[String]) -> Vec<String> {
        todo!()
    }
}

/// What a machine does in one state on one event: the first case where its
/// condition holds, and else the other.
struct Row {
    state: usize,
    event: usize,
    first: Option<(Said, Case)>,
    other: Case,
}

/// What a machine's cases are drawn from.
struct Drawn<'d> {
    states: usize,
    events: usize,
    bits: usize,
    /// What its conditions read, and what the values it sets do.
    guards: &'d [usize],
    values: &'d [usize],
    sends: usize,
    exits: bool,
}

impl Drawn<'_> {
    fn case(&self, dice: &mut Dice) -> Case {
        todo!()
    }

    fn rows(&self, dice: &mut Dice) -> Vec<Row> {
        todo!()
    }
}

/// How the rows of a machine are written.
struct Words<'w> {
    /// The enum of its states, and that of its events.
    state: &'w str,
    event: &'w str,
    /// The names what an event carries is given.
    carries: &'w str,
    /// What a condition reads, by its number.
    names: &'w [String],
    /// What each effect is given first.
    on: &'w str,
    /// The enum of what it sends.
    sent: &'w str,
}

impl Row {
    /// The case taken where `is` says what holds, by its number.
    fn takes(&self, is: &dyn Fn(usize) -> bool) -> (usize, &Case) {
        todo!()
    }

    /// Whether a case of it exits.
    fn exits(&self) -> bool {
        todo!()
    }

    /// Writes it after `text`.
    fn write(&self, text: &mut String, inset: &str, words: &Words<'_>) {
        todo!()
    }
}

/// A step, by its machine, its state, its event and its case.
type Step = (usize, usize, usize, usize);

/// A design made at random, whose runs a search walks.
trait Drawing {
    type State: Clone + Ord;

    /// Its text, with the 1-based line of each rule.
    fn write(&self) -> (String, Vec<usize>);

    /// Each state it starts in. What comes in any order is sure not to where
    /// `is_sure`, and else may.
    fn starts(&self) -> Vec<Self::State>;

    /// Each state an instance starts in, where a machine runs many: one the run
    /// starts in, or any that a step may add it in.
    fn comes(&self) -> Option<Vec<Self::State>> {
        todo!()
    }

    /// Whether to check it: where no start meets every rule, one in four, as
    /// little else is asked of it.
    fn is_drawn(&self, dice: &mut Dice) -> bool {
        todo!()
    }

    /// Each step from `state`, with the state it leads to.
    fn steps(&self, state: &Self::State, is_sure: bool) -> Vec<(Step, Self::State)>;

    /// Whether each rule holds in `state`.
    fn holds(&self, state: &Self::State) -> Vec<bool>;

    /// Whether `step` is asked to keep the rule `rule`, by its number.
    fn asks(&self, _rule: usize, _step: Step) -> bool {
        todo!()
    }

    /// Whether a rule that no step breaks may be left undecided.
    fn may_stay_open(&self) -> bool {
        todo!()
    }

    /// The steps that break each rule in some run where each rule holds before
    /// each step.
    fn broken(&self, is_sure: bool) -> Vec<BTreeSet<Step>> {
        todo!()
    }
}

/// Two machines, the first of which sends the second its events.
struct Two {
    left: Vec<Row>,
    right: Vec<Row>,
    rules: Vec<Said>,
}

/// Where two machines stand: the state and the bits of each, the events sent
/// that no step took yet, and whether each event was sent.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Stands {
    states: [usize; 2],
    bits: [[bool; 2]; 2],
    waits: Vec<usize>,
    sent: [bool; 2],
}

impl Two {
    fn any(dice: &mut Dice) -> Two {
        todo!()
    }

    fn is(state: &Stands, at: usize) -> bool {
        todo!()
    }

    fn names(left: &str, right: &str) -> Vec<String> {
        todo!()
    }

    /// Takes `row`, one of the machine `of`, from `state`.
    fn taken(of: usize, row: &Row, state: &Stands) -> (Step, Stands) {
        todo!()
    }
}

/// The effects that set the bits `bits` of `place`, of the machine whose states
/// are `state`, under `inset`, and those that set two, one by a call of another.
/// `takes` is what each takes first.
fn effects(state: &str, place: &str, bits: &[&str], takes: &str, inset: &str) -> String {
    todo!()
}

impl Drawing for Two {
    type State = Stands;

    fn write(&self) -> (String, Vec<usize>) {
        todo!()
    }

    fn starts(&self) -> Vec<Stands> {
        todo!()
    }

    fn steps(&self, state: &Stands, is_sure: bool) -> Vec<(Step, Stands)> {
        todo!()
    }

    fn holds(&self, state: &Stands) -> Vec<bool> {
        todo!()
    }
}

/// A rule over the jobs.
enum OverJobs {
    /// Of the one a machine runs over.
    Own(Said),
    /// Of each.
    Each(Said),
    /// Where one is as the first says, none is as the other.
    Never(Said, Said),
    /// Of each two that are not one.
    Apart(Said, Said),
}

/// A machine that runs over each of two jobs.
struct Many {
    rows: Vec<Row>,
    rules: Vec<OverJobs>,
}

/// The state and the bits of each job there is.
type Jobs = [Option<(usize, [bool; 2])>; 2];

impl Many {
    fn any(dice: &mut Dice) -> Many {
        todo!()
    }

    /// What is true of the job at `of`, or, from the fourth on, of any.
    fn is(jobs: &Jobs, of: usize, at: usize) -> bool {
        todo!()
    }

    fn names(of: &str) -> Vec<String> {
        todo!()
    }
}

impl Drawing for Many {
    type State = Jobs;

    fn write(&self) -> (String, Vec<usize>) {
        todo!()
    }

    fn starts(&self) -> Vec<Jobs> {
        todo!()
    }

    fn comes(&self) -> Option<Vec<Jobs>> {
        todo!()
    }

    fn steps(&self, jobs: &Jobs, _: bool) -> Vec<(Step, Jobs)> {
        todo!()
    }

    fn holds(&self, jobs: &Jobs) -> Vec<bool> {
        todo!()
    }
}

/// A lone machine beside one that runs over each of two jobs. The two write one
/// bit, what each event carries is read, either machine may exit, and an op
/// that rules serve writes another bit or the jobs.
struct Mixed {
    lone: Vec<Row>,
    jobs: Vec<Row>,
    /// Whether the machine over the jobs serves the op.
    by_jobs: bool,
    does: Does,
    /// Where the op is refused.
    refuses: Said,
    rules: Vec<(Under, Said)>,
}

/// What a rule stands under.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Under {
    Design,
    Lone,
    Jobs,
}

/// What the op does where it is not refused.
#[derive(Clone, Copy)]
enum Does {
    Sets,
    Clears,
    Leaves,
}

/// Where the two stand. A lone machine that is gone is in a state nothing says.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Mix {
    lone: usize,
    gone: bool,
    bits: [bool; 2],
    jobs: [Option<usize>; 2],
    /// What the function with no body gives at each value.
    known: [bool; 2],
}

/// The number of the condition that what an event carries is, and of what the
/// function with no body gives.
const CARRIES: usize = 6;
const KNOWN: usize = 7;

/// The number of the condition that the job a rule is of is busy.
const BUSY: usize = 8;

impl Mixed {
    fn any(dice: &mut Dice) -> Mixed {
        todo!()
    }

    fn is(state: &Mix, carries: bool, at: usize) -> bool {
        todo!()
    }

    fn names(of: &str, carries: &str) -> Vec<String> {
        todo!()
    }

    /// Takes `row`, one of the machine `of`, from `state`, where its event
    /// carries `carries`, with where it goes left for the machine to say.
    fn taken(of: usize, row: &Row, state: &Mix, carries: bool) -> (Step, Goes, Mix) {
        todo!()
    }

    /// Each step on the op, which carries `carries`.
    fn serves(&self, state: &Mix, carries: bool) -> Vec<(Step, Mix)> {
        todo!()
    }
}

impl Drawing for Mixed {
    type State = Mix;

    fn write(&self) -> (String, Vec<usize>) {
        todo!()
    }

    fn starts(&self) -> Vec<Mix> {
        todo!()
    }

    fn comes(&self) -> Option<Vec<Mix>> {
        todo!()
    }

    fn steps(&self, state: &Mix, is_sure: bool) -> Vec<(Step, Mix)> {
        todo!()
    }

    fn holds(&self, state: &Mix) -> Vec<bool> {
        todo!()
    }

    /// One whose instance exits is asked to keep no rule that reads it.
    fn asks(&self, rule: usize, (of, state, event, nth): Step) -> bool {
        todo!()
    }

    /// What a function with no body gives is never every result.
    fn may_stay_open(&self) -> bool {
        todo!()
    }
}

/// Writes `rules` after `text`, each held where the first of the two says, and
/// gives the 1-based line of each.
fn write_rules<'r>(
    text: &mut String,
    rules: impl Iterator<Item = (&'r str, String)>,
) -> Vec<usize> {
    todo!()
}

/// What a finding says of a rule that leaves its machine no state to start in,
/// and of one that is false of what no step writes.
const NEVER: [&str; 2] = ["is false in each state", "and no step writes what it reads"];

/// Checks `design`, and says each answer that is wrong. `tally` counts them.
fn check(std: &Std, design: &impl Drawing, tally: &mut BTreeMap<String, usize>) -> Vec<String> {
    todo!()
}

/// Checks each of the `count` designs `any` draws.
fn check_each<D: Drawing>(seed: u64, any: impl Fn(&mut Dice) -> D, count: usize) {
    todo!()
}

#[test]
fn what_is_said_of_two_machines_is_right() {
    todo!()
}

#[test]
fn what_is_said_of_a_machine_over_many_is_right() {
    todo!()
}

#[test]
fn what_is_said_of_a_machine_beside_one_over_many_is_right() {
    todo!()
}
