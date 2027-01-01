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
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let count = u64::try_from(count).expect("few");
        usize::try_from(self.0 % count).expect("few")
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
        if large == 0 || dice.below(3) == 0 {
            return Said::Is(of[dice.below(of.len())]);
        }
        let mut part = || Box::new(Said::any(dice, of, large - 1));
        let (one, other) = (part(), part());
        match dice.below(3) {
            0 => Said::Not(one),
            1 => Said::Both(one, other),
            _ => Said::Either(one, other),
        }
    }

    fn shown(&self, names: &[String]) -> String {
        let part = |one: &Said| one.shown(names);
        match self {
            Said::Is(at) => names[*at].clone(),
            Said::Not(one) => format!("¬ ({})", part(one)),
            Said::Both(one, other) => format!("({}) ∧ ({})", part(one), part(other)),
            Said::Either(one, other) => format!("({}) ∨ ({})", part(one), part(other)),
        }
    }

    /// Whether it reads what `of` numbers.
    fn reads(&self, of: usize) -> bool {
        match self {
            Said::Is(at) => *at == of,
            Said::Not(one) => one.reads(of),
            Said::Both(one, other) | Said::Either(one, other) => one.reads(of) || other.reads(of),
        }
    }

    fn holds(&self, is: &dyn Fn(usize) -> bool) -> bool {
        match self {
            Said::Is(at) => is(*at),
            Said::Not(one) => !one.holds(is),
            Said::Both(one, other) => one.holds(is) && other.holds(is),
            Said::Either(one, other) => one.holds(is) || other.holds(is),
        }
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
        let mut after = state.clone();
        for (bit, value) in &self.sets {
            // What one call is given is read before it sets any.
            let read = if self.as_one { state } else { &after };
            let value = value.holds(&|at| is(read, at));
            set(&mut after, *bit, value);
        }
        after
    }

    /// The calls that set its bits, of the effects of the machine whose states
    /// are `state`, each given `on` first.
    fn calls(&self, state: &str, on: &str, names: &[String]) -> Vec<String> {
        if let ([(one, first), (other, then)], true) = (&self.sets[..], self.as_one) {
            let (one, other) = (BITS[*one], BITS[*other]);
            let (first, then) = (first.shown(names), then.shown(names));
            return vec![format!("set_{state}_{one}{other}({on}{first}, {then})")];
        }
        let each = self.sets.iter().map(|(bit, value)| {
            let value = value.shown(names);
            format!("set_{state}_{}({on}{value})", BITS[*bit])
        });
        each.collect()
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
        let goes = match dice.below(4) {
            0 => Goes::Stays,
            1 if self.exits && dice.below(3) == 0 => Goes::Exits,
            _ => Goes::To(dice.below(self.states)),
        };
        let sets: Vec<_> = (0..dice.below(3))
            .map(|_| (dice.below(self.bits), Said::any(dice, self.values, 1)))
            .collect();
        let are_two = matches!(&sets[..], [(one, _), (other, _)] if one != other);
        let as_one = are_two && dice.below(2) == 0;
        let sends = (self.sends > 0 && dice.below(3) == 0).then(|| dice.below(self.sends));
        Case {
            goes,
            sets,
            as_one,
            sends,
        }
    }

    fn rows(&self, dice: &mut Dice) -> Vec<Row> {
        let mut rows = Vec::new();
        for state in 0..self.states {
            for event in 0..self.events {
                let first = (dice.below(2) == 0)
                    .then(|| (Said::any(dice, self.guards, 1), self.case(dice)));
                rows.push(Row {
                    state,
                    event,
                    first,
                    other: self.case(dice),
                });
            }
        }
        rows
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
        match &self.first {
            Some((when, first)) if when.holds(is) => (0, first),
            _ => (1, &self.other),
        }
    }

    /// Whether a case of it exits.
    fn exits(&self) -> bool {
        let first = self.first.iter().map(|(_, case)| case);
        let mut each = first.chain([&self.other]);
        each.any(|case| matches!(case.goes, Goes::Exits))
    }

    /// Writes it after `text`.
    fn write(&self, text: &mut String, inset: &str, words: &Words<'_>) {
        let Words {
            state,
            event,
            carries,
            names,
            on,
            sent,
        } = words;
        let case = |case: &Case| {
            let mut line = match case.goes {
                Goes::Stays => "→ stay".to_owned(),
                Goes::To(to) => format!("→ {state}{to}"),
                Goes::Exits => "→ exit".to_owned(),
            };
            let mut calls = case.calls(state, on, names);
            let sends = case.sends.iter();
            calls.extend(sends.map(|sends| format!("send({sent}{sends})")));
            if !calls.is_empty() {
                write!(line, " do {}", calls.join(", ")).expect("a text is written");
            }
            line
        };
        let head = format!(
            "{inset}{state}{} on {event}{}{carries}",
            self.state, self.event
        );
        let written = match &self.first {
            None => writeln!(text, "{head} {}", case(&self.other)),
            Some((when, first)) => writeln!(
                text,
                "{head}\n{inset}  | {} {}\n{inset}  | else {}",
                when.shown(names),
                case(first),
                case(&self.other)
            ),
        };
        written.expect("a text is written");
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
        None
    }

    /// Whether to check it: where no start meets every rule, one in four, as
    /// little else is asked of it.
    fn is_drawn(&self, dice: &mut Dice) -> bool {
        let mut starts = self.starts().into_iter();
        starts.any(|state| !self.holds(&state).contains(&false)) || dice.below(4) == 0
    }

    /// Each step from `state`, with the state it leads to.
    fn steps(&self, state: &Self::State, is_sure: bool) -> Vec<(Step, Self::State)>;

    /// Whether each rule holds in `state`.
    fn holds(&self, state: &Self::State) -> Vec<bool>;

    /// Whether `step` is asked to keep the rule `rule`, by its number.
    fn asks(&self, _rule: usize, _step: Step) -> bool {
        true
    }

    /// Whether a rule that no step breaks may be left undecided.
    fn may_stay_open(&self) -> bool {
        false
    }

    /// The steps that break each rule in some run where each rule holds before
    /// each step.
    fn broken(&self, is_sure: bool) -> Vec<BTreeSet<Step>> {
        let mut broken = Vec::new();
        let mut next = self.starts();
        let mut seen: BTreeSet<Self::State> = next.iter().cloned().collect();
        while let Some(state) = next.pop() {
            let holds = self.holds(&state);
            broken.resize_with(holds.len(), BTreeSet::new);
            if holds.contains(&false) {
                continue;
            }
            for (step, after) in self.steps(&state, is_sure) {
                for (rule, holds) in self.holds(&after).into_iter().enumerate() {
                    if !holds && self.asks(rule, step) {
                        broken[rule].insert(step);
                    }
                }
                if seen.insert(after.clone()) {
                    next.push(after);
                }
            }
        }
        broken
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
        loop {
            let left = Drawn {
                states: 3,
                events: 2,
                bits: 2,
                guards: &[0, 1, 3, 4],
                values: &[1, 3, 4],
                sends: 2,
                exits: false,
            };
            let right = Drawn {
                states: 2,
                events: 2,
                bits: 1,
                guards: &[5, 7],
                values: &[7],
                sends: 0,
                exits: false,
            };
            let (left, right) = (left.rows(dice), right.rows(dice));
            let cases = |row: &Row| {
                let first = row.first.as_ref().and_then(|(_, case)| case.sends);
                [first, row.other.sends]
            };
            let sent: BTreeSet<usize> = left.iter().flat_map(cases).flatten().collect();
            // An event nothing sends is a question of its own.
            if sent.len() < 2 {
                continue;
            }
            let rules = (0..=dice.below(2))
                .map(|_| Said::any(dice, &[0, 1, 2, 3, 4, 5, 7], 2))
                .collect();
            let two = Two { left, right, rules };
            if two.is_drawn(dice) {
                return two;
            }
        }
    }

    fn is(state: &Stands, at: usize) -> bool {
        match at {
            0..=2 => state.states[0] == at,
            3 | 4 => state.bits[0][at - 3],
            5 | 6 => state.states[1] == at - 5,
            _ => state.bits[1][at - 7],
        }
    }

    fn names(left: &str, right: &str) -> Vec<String> {
        let own = ["a.s = st.st0", "a.s = st.st1", "a.s = st.st2", "a.x", "a.y"];
        let other = ["b.p = pt.pt0", "b.p = pt.pt1", "b.x"];
        let own = own.iter().map(|name| format!("{left}{name}"));
        own.chain(other.iter().map(|name| format!("{right}{name}")))
            .collect()
    }

    /// Takes `row`, one of the machine `of`, from `state`.
    fn taken(of: usize, row: &Row, state: &Stands) -> (Step, Stands) {
        let (nth, case) = row.takes(&|at| Two::is(state, at));
        let set = |state: &mut Stands, bit: usize, value| state.bits[of][bit] = value;
        let mut after = case.set(state, Two::is, set);
        if let Some(sends) = case.sends {
            after.waits.push(sends);
            after.sent[sends] = true;
        }
        if let Goes::To(to) = case.goes {
            after.states[of] = to;
        }
        ((of, row.state, row.event, nth), after)
    }
}

/// The effects that set the bits `bits` of `place`, of the machine whose states
/// are `state`, under `inset`, and those that set two, one by a call of another:
/// each that `rows`, its rows as written, call. `takes` is what each takes first.
fn effects(
    state: &str,
    place: &str,
    bits: &[&str],
    takes: &str,
    (inset, rows): (&str, &str),
) -> String {
    let is_called = |bits: &str| rows.contains(&format!("set_{state}_{bits}("));
    let sets = |one: &str| {
        let mut both = bits.iter().map(|other| format!("{one}{other}"));
        is_called(one) || both.any(|both| is_called(&both))
    };
    let each = bits.iter().filter(|bit| sets(bit)).map(|bit| {
        format!(
            "{inset}effect set_{state}_{bit}({takes}v: bool) writes {place}.{bit}\n\
             {inset}  rule r_{state}_{bit} must then {place}.{bit}' := v\n"
        )
    });
    let first = takes.split_once(':').map(|(name, _)| format!("{name}, "));
    let first = first.unwrap_or_default();
    let two = bits
        .iter()
        .flat_map(|one| bits.iter().map(move |other| (one, other)));
    let two = two.filter(|(one, other)| one != other && is_called(&format!("{one}{other}")));
    let two = two.map(|(one, other)| {
        format!(
            "{inset}effect set_{state}_{one}{other}({takes}v: bool, w: bool) \
             writes {place}.{one}, {place}.{other} do set_{state}_{one}({first}v)\n\
             {inset}  rule r_{state}_{one}{other} must then {place}.{other}' := w\n"
        )
    });
    each.chain(two).collect()
}

impl Drawing for Two {
    type State = Stands;

    fn write(&self) -> (String, Vec<usize>) {
        let mut text = "# fair\nuse std.observed\nenum st = st0 | st1 | st2\nenum ev = ev0 | ev1\n\
             enum pt = pt0 | pt1\nenum pv = pv0 | pv1\nrecord one { s: st, x: bool, y: bool }\n\
             record two { p: pt, x: bool }\ncomponent left\n  var a: one\n"
            .to_owned();
        let names = Two::names("", "");
        let words = |state, event, sent| Words {
            state,
            event,
            carries: "",
            names: &names,
            on: "",
            sent,
        };
        let mut rows = String::new();
        for row in &self.left {
            let (state, event, sent) = ("st", "ev", "pv");
            row.write(&mut rows, "    ", &words(state, event, sent));
        }
        text += &effects("st", "a", &BITS, "", ("  ", &rows));
        text += "  machine lm over a.s on ev initial st0\n";
        text += &rows;
        text += "component right\n  var b: two\n";
        rows.clear();
        for row in &self.right {
            row.write(&mut rows, "    ", &words("pt", "pv", ""));
        }
        text += &effects("pt", "b", &["x"], "", ("  ", &rows));
        text += "  machine rm over b.p on pv initial pt0\n";
        text += &rows;
        text += "component outer\n  via observed.outside\nflow outer → left { ev0, ev1 }\n\
             flow left → right { pv0, pv1 }\n";
        let names = Two::names("left.", "right.");
        let rules = self.rules.iter().map(|rule| ("", rule.shown(&names)));
        let lines = write_rules(&mut text, rules);
        (text, lines)
    }

    fn starts(&self) -> Vec<Stands> {
        let start = |nth: usize| Stands {
            states: [0, 0],
            bits: [[nth & 1 > 0, nth & 2 > 0], [nth & 4 > 0, false]],
            waits: Vec::new(),
            sent: [false, false],
        };
        (0..8).map(start).collect()
    }

    fn steps(&self, state: &Stands, is_sure: bool) -> Vec<(Step, Stands)> {
        let own = self.left.iter().filter(|row| row.state == state.states[0]);
        let mut steps: Vec<_> = own.map(|row| Two::taken(0, row, state)).collect();
        for event in 0..2 {
            let mut state = state.clone();
            if is_sure {
                if state.waits.first() != Some(&event) {
                    continue;
                }
                state.waits.remove(0);
            } else if !state.sent[event] {
                continue;
            }
            let mut rows = self.right.iter();
            let row = rows.find(|row| (row.state, row.event) == (state.states[1], event));
            steps.push(Two::taken(1, row.expect("each pair has one"), &state));
        }
        if is_sure {
            steps.retain(|(_, after)| after.waits.len() <= WAITING);
        } else {
            for (_, after) in &mut steps {
                after.waits.clear();
            }
        }
        steps
    }

    fn holds(&self, state: &Stands) -> Vec<bool> {
        let each = self.rules.iter();
        each.map(|rule| rule.holds(&|at| Two::is(state, at)))
            .collect()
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
        let rows = Drawn {
            states: 2,
            events: 2,
            bits: 2,
            guards: &[2, 3, 4, 5],
            values: &[2, 3],
            sends: 0,
            exits: true,
        };
        let rows = rows.rows(dice);
        let own = [0, 1, 2, 3];
        let rules = (0..=dice.below(2)).map(|_| match dice.below(4) {
            3 => OverJobs::Own(Said::any(dice, &[0, 1, 2, 3, 4, 5], 2)),
            0 => OverJobs::Each(Said::any(dice, &own, 2)),
            1 => OverJobs::Never(Said::any(dice, &own, 1), Said::any(dice, &own, 1)),
            _ => OverJobs::Apart(Said::any(dice, &own, 1), Said::any(dice, &own, 1)),
        });
        let rules = rules.collect();
        let many = Many { rows, rules };
        if many.is_drawn(dice) {
            many
        } else {
            Many::any(dice)
        }
    }

    /// What is true of the job at `of`, or, from the fourth on, of any.
    fn is(jobs: &Jobs, of: usize, at: usize) -> bool {
        let own = |(state, bits): (usize, [bool; 2])| match at {
            0 | 1 => state == at,
            2 | 3 => bits[at - 2],
            4 => state == 1,
            _ => bits[0],
        };
        if at < 4 {
            jobs[of].is_some_and(own)
        } else {
            jobs.iter().flatten().any(|job| own(*job))
        }
    }

    fn names(of: &str) -> Vec<String> {
        let own = ["s = st.st0", "s = st.st1", "x", "y"];
        let any = ["(∃ o ∈ jobs · o.s = st.st1)", "(∃ o ∈ jobs · o.x)"];
        let own = own.iter().map(|name| format!("{of}{name}"));
        own.chain(any.iter().map(|&name| name.to_owned())).collect()
    }
}

impl Drawing for Many {
    type State = Jobs;

    fn write(&self) -> (String, Vec<usize>) {
        let mut text = "# fair\nenum st = st0 | st1\nenum ev = ev0 | ev1\nenum id = one | two\n\
             record job { key: id via unique, s: st, x: bool, y: bool }\nvar jobs: set[job]\n"
            .to_owned();
        let names = Many::names("t.");
        let mut rows = String::new();
        for row in &self.rows {
            let words = Words {
                state: "st",
                event: "ev",
                carries: "",
                names: &names,
                on: "t, ",
                sent: "",
            };
            row.write(&mut rows, "  ", &words);
        }
        text += &effects("st", "j", &BITS, "j: job, ", ("", &rows));
        text += "machine m over job.s on ev initial st0 for t ∈ jobs\n";
        text += &rows;
        let (one, other) = (Many::names("a."), Many::names("b."));
        let own = Many::names("");
        let rules = self.rules.iter().map(|rule| match rule {
            OverJobs::Own(said) => said.shown(&own),
            OverJobs::Each(said) => format!("∀ a ∈ jobs · {}", said.shown(&one)),
            OverJobs::Never(first, then) => format!(
                "(∃ a ∈ jobs · {}) ⇒ (∀ b ∈ jobs · ¬ ({}))",
                first.shown(&one),
                then.shown(&other)
            ),
            OverJobs::Apart(first, then) => format!(
                "∀ a, b ∈ jobs · a.key ≠ b.key ⇒ ({}) ∨ ({})",
                first.shown(&one),
                then.shown(&other)
            ),
        });
        let rules = rules.map(|rule| ("for m ", rule));
        let lines = write_rules(&mut text, rules);
        (text, lines)
    }

    fn starts(&self) -> Vec<Jobs> {
        let job = |nth: usize| (nth > 0).then_some((0, [nth & 1 > 0, nth > 2]));
        (0..25).map(|nth| [job(nth % 5), job(nth / 5)]).collect()
    }

    fn comes(&self) -> Option<Vec<Jobs>> {
        let mut each = self.starts();
        each.retain(|jobs| jobs.iter().any(Option::is_some));
        Some(each)
    }

    fn steps(&self, jobs: &Jobs, _: bool) -> Vec<(Step, Jobs)> {
        let mut steps = Vec::new();
        for (of, job) in jobs.iter().enumerate() {
            let Some((state, _)) = job else { continue };
            for row in self.rows.iter().filter(|row| row.state == *state) {
                let (nth, case) = row.takes(&|at| Many::is(jobs, of, at));
                let set = |jobs: &mut Jobs, bit: usize, value| {
                    if let Some((_, bits)) = &mut jobs[of] {
                        bits[bit] = value;
                    }
                };
                let mut after = case.set(jobs, |jobs, at| Many::is(jobs, of, at), set);
                match (case.goes, &mut after[of]) {
                    (Goes::To(to), Some((state, _))) => *state = to,
                    (Goes::Exits, own) => *own = None,
                    _ => {}
                }
                steps.push(((0, row.state, row.event, nth), after));
            }
        }
        steps
    }

    fn holds(&self, jobs: &Jobs) -> Vec<bool> {
        let there = || (0..2).filter(|of| jobs[*of].is_some());
        let is = |said: &Said, of: usize| said.holds(&|at| Many::is(jobs, of, at));
        let each = self.rules.iter().map(|rule| match rule {
            OverJobs::Own(said) if !(0..4).any(|at| said.reads(at)) => is(said, 0),
            OverJobs::Own(said) | OverJobs::Each(said) => there().all(|of| is(said, of)),
            OverJobs::Never(first, then) => {
                !there().any(|of| is(first, of)) || there().all(|of| !is(then, of))
            }
            OverJobs::Apart(first, then) => {
                let mut two = there().flat_map(|a| there().map(move |b| (a, b)));
                two.all(|(a, b)| a == b || is(first, a) || is(then, b))
            }
        });
        each.collect()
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
        loop {
            // Few read the function, as each of its results is a run of its own.
            let is_read = dice.below(4) == 0;
            let some = |all: &'static [usize]| &all[..all.len() - usize::from(!is_read)];
            let lone = Drawn {
                states: 3,
                events: 2,
                bits: 1,
                guards: some(&[3, 4, 5, CARRIES, KNOWN]),
                values: some(&[3, 4, CARRIES, KNOWN]),
                sends: 0,
                exits: true,
            };
            let jobs = Drawn {
                states: 2,
                guards: some(&[0, 1, 3, 4, 5, CARRIES, KNOWN]),
                ..lone
            };
            let mixed = Mixed {
                lone: lone.rows(dice),
                jobs: jobs.rows(dice),
                by_jobs: dice.below(2) == 0,
                does: [Does::Sets, Does::Clears, Does::Leaves][dice.below(3)],
                refuses: Said::any(dice, some(&[0, 1, 2, 3, 4, 5, CARRIES, KNOWN]), 1),
                rules: (0..=dice.below(2))
                    .map(|_| {
                        let under = [Under::Design, Under::Lone, Under::Jobs][dice.below(3)];
                        let reads: &[usize] = match under {
                            Under::Design | Under::Lone => some(&[0, 1, 2, 3, 4, 5, KNOWN]),
                            Under::Jobs => some(&[0, 1, 3, 4, 5, BUSY, BUSY, KNOWN]),
                        };
                        (under, Said::any(dice, reads, 2))
                    })
                    .collect(),
            };
            if mixed.is_drawn(dice) {
                return mixed;
            }
        }
    }

    fn is(state: &Mix, carries: bool, at: usize) -> bool {
        match at {
            0..=2 => state.lone == at,
            3 | 4 => state.bits[at - 3],
            5 => state.jobs.contains(&Some(1)),
            CARRIES => carries,
            BUSY => false,
            _ => state.known[usize::from(state.bits[0])],
        }
    }

    fn names(of: &str, carries: &str) -> Vec<String> {
        let own = ["g.s = gs.gs0", "g.s = gs.gs1", "g.s = gs.gs2", "b.x", "b.y"];
        let own = own.iter().map(|name| format!("{of}{name}"));
        let any = format!("(∃ o ∈ {of}jobs · o.s = js.js1)");
        let known = format!("known({of}b.x)");
        own.chain([any, carries.to_owned(), known, "s = js.js1".to_owned()])
            .collect()
    }

    /// Takes `row`, one of the machine `of`, from `state`, where its event
    /// carries `carries`, with where it goes left for the machine to say.
    fn taken(of: usize, row: &Row, state: &Mix, carries: bool) -> (Step, Goes, Mix) {
        let (nth, case) = row.takes(&|at| Mixed::is(state, carries, at));
        let set = |state: &mut Mix, bit: usize, value| state.bits[bit] = value;
        let after = case.set(state, |state, at| Mixed::is(state, carries, at), set);
        ((of, row.state, row.event, nth), case.goes, after)
    }

    /// Each step on the op, which carries `carries`.
    fn serves(&self, state: &Mix, carries: bool) -> Vec<(Step, Mix)> {
        let step = (usize::from(self.by_jobs), usize::MAX, 0, 0);
        let mut each = vec![(step, state.clone())];
        if !self.refuses.holds(&|at| Mixed::is(state, carries, at)) {
            let mut after = state.clone();
            match self.does {
                Does::Sets => after.bits[1] = carries,
                Does::Clears => after.jobs = [None, None],
                Does::Leaves => after.jobs = [None, Some(1)],
            }
            each.push((step, after));
        }
        each
    }
}

impl Drawing for Mixed {
    type State = Mix;

    fn write(&self) -> (String, Vec<usize>) {
        let mut text = "# fair\nuse std.observed\nenum gs = gs0 | gs1 | gs2\nenum js = js0 | js1\n\
             enum gv = gv0 { v: bool, w: why } | gv1 { v: bool, w: why }\n\
             enum jv = jv0 { v: bool, w: why } | jv1 { v: bool, w: why }\nenum id = one | two\nenum why = full | early\n\
             record job { hurt: bool, key: id via unique, s: js }\nrecord lone { s: gs }\n\
             record bits { x: bool, y: bool }\nrecord put { v: bool }\nrecord done { at: why }\n\
             fn known(v: bool) → bool ∈ bool\ninterface Srv\n\
             \x20 op Put(put) → done | refused { why: why }\ncomponent server\n  var g: lone\n\
             \x20 var b: bits\n  var jobs: set[job]\n"
            .to_owned();
        let names = Mixed::names("", "v");
        let words = |state, event| Words {
            state,
            event,
            carries: "{@v}",
            names: &names,
            on: "",
            sent: "",
        };
        let (mut lone, mut jobs) = (String::new(), String::new());
        for row in &self.lone {
            row.write(&mut lone, "    ", &words("gs", "gv"));
        }
        for row in &self.jobs {
            row.write(&mut jobs, "    ", &words("js", "jv"));
        }
        text += &effects("gs", "b", &["x"], "", ("  ", &lone));
        text += &effects("js", "b", &["x"], "", ("  ", &jobs));
        text += "  machine gm over g.s on gv initial gs0\n";
        text += &lone;
        text += "  machine cm over job.s on jv initial js0 for t ∈ jobs\n";
        text += &jobs;
        text += "component outer\n  via observed.outside\n\
             flow outer → server { gv0, gv1, jv0, jv1, Srv.Put }\n";
        let (place, value) = match self.does {
            Does::Sets => ("b.y", "input.v"),
            Does::Clears => ("jobs", "{}"),
            Does::Leaves => ("jobs", "{ job { hurt = false, key = two, s = js1 } }"),
        };
        let by = if self.by_jobs { "cm" } else { "gm" };
        let refuses = self.refuses.shown(&Mixed::names("server.", "input.v"));
        write!(
            text,
            "rule r_no for server.{by} must when Srv.Put ∧ ({refuses}) then answer := refused {{ why = full }}\n\
             rule r_put for server.{by} must when Srv.Put ∧ ¬ (answer is refused) then server.{place}' := {value}\n\
             rule r_keep for server.{by} must when Srv.Put ∧ answer is refused then server.{place}' := server.{place}\n"
        )
        .expect("a text is written");
        let names = Mixed::names("server.", "");
        let rules = self.rules.iter().map(|(under, rule)| {
            let over = match under {
                Under::Design => "",
                Under::Lone => "for server.gm ",
                Under::Jobs => "for server.cm ",
            };
            (over, rule.shown(&names))
        });
        let lines = write_rules(&mut text, rules);
        (text, lines)
    }

    fn starts(&self) -> Vec<Mix> {
        let is = |nth: usize, bit: usize| nth & (1 << bit) > 0;
        let start = |nth: usize| Mix {
            lone: 0,
            gone: false,
            bits: [is(nth, 0), is(nth, 1)],
            jobs: [is(nth, 2).then_some(0), is(nth, 3).then_some(0)],
            known: [is(nth, 4), is(nth, 5)],
        };
        (0..64).map(start).collect()
    }

    fn comes(&self) -> Option<Vec<Mix>> {
        let mut each = self.starts();
        if matches!(self.does, Does::Clears | Does::Leaves) {
            let ends = self.lone.iter().any(Row::exits);
            let stands = (0..3).flat_map(|lone| [(lone, false), (lone, ends)]);
            let any = stands.flat_map(|(lone, gone)| {
                each.iter().map(move |state| Mix {
                    lone,
                    gone,
                    ..state.clone()
                })
            });
            // The instance beside the one that comes is in any state.
            let beside = any.flat_map(|state| {
                [None, Some(0), Some(1)].map(|other| Mix {
                    jobs: [Some(0), other],
                    ..state.clone()
                })
            });
            each = beside.collect();
        }
        each.retain(|state| state.jobs.contains(&Some(0)));
        Some(each)
    }

    fn steps(&self, state: &Mix, is_sure: bool) -> Vec<(Step, Mix)> {
        let mut steps = Vec::new();
        // A machine that exited is in any state after, so nothing is sure there.
        if is_sure && state.gone {
            return steps;
        }
        for carries in [false, true] {
            let own = self.lone.iter().filter(|row| row.state == state.lone);
            for row in own.filter(|_| !state.gone) {
                let (step, goes, after) = Mixed::taken(0, row, state, carries);
                match goes {
                    Goes::Stays => steps.push((step, after)),
                    Goes::To(lone) => steps.push((step, Mix { lone, ..after })),
                    Goes::Exits => steps.extend((0..3).map(|lone| {
                        let gone = true;
                        let after = after.clone();
                        (
                            step,
                            Mix {
                                lone,
                                gone,
                                ..after
                            },
                        )
                    })),
                }
            }
            for (of, job) in state.jobs.iter().enumerate() {
                for row in self.jobs.iter().filter(|row| Some(row.state) == *job) {
                    let (step, goes, mut after) = Mixed::taken(1, row, state, carries);
                    match goes {
                        Goes::Stays => {}
                        Goes::To(to) => after.jobs[of] = Some(to),
                        Goes::Exits => after.jobs[of] = None,
                    }
                    steps.push((step, after));
                }
            }
            if self.by_jobs || !state.gone {
                steps.extend(self.serves(state, carries));
            }
        }
        steps
    }

    fn holds(&self, state: &Mix) -> Vec<bool> {
        let each = self.rules.iter().map(|(under, rule)| {
            let of = |is_busy: bool| {
                rule.holds(&|at| {
                    if at == BUSY {
                        is_busy
                    } else {
                        Mixed::is(state, false, at)
                    }
                })
            };
            match under {
                Under::Lone if state.gone => true,
                Under::Jobs if rule.reads(BUSY) => {
                    state.jobs.iter().flatten().all(|job| of(*job == 1))
                }
                Under::Design | Under::Lone | Under::Jobs => of(false),
            }
        });
        each.collect()
    }

    /// One whose instance exits is asked to keep no rule that reads it.
    fn asks(&self, rule: usize, (of, state, event, nth): Step) -> bool {
        let mut rows = self.lone.iter();
        let row = rows.find(|row| (of, row.state, row.event) == (0, state, event));
        let exits = row.is_some_and(|row| {
            let first = row.first.as_ref().filter(|_| nth == 0);
            matches!(first.map_or(&row.other, |(_, case)| case).goes, Goes::Exits)
        });
        !(exits && (0..3).any(|at| self.rules[rule].1.reads(at)))
    }

    /// What a function with no body gives is never every result.
    fn may_stay_open(&self) -> bool {
        self.write().0.matches("known(").count() > 1
    }
}

/// Writes `rules` after `text`, each held where the first of the two says, and
/// gives the 1-based line of each.
fn write_rules<'r>(
    text: &mut String,
    rules: impl Iterator<Item = (&'r str, String)>,
) -> Vec<usize> {
    let line = |(nth, (over, rule)): (usize, (&str, String))| {
        writeln!(text, "rule r{nth} {over}must then {rule}").expect("a text is written");
        text.lines().count()
    };
    rules.enumerate().map(line).collect()
}

/// What a finding says of a rule that leaves its machine no state to start in,
/// and of one that is false of what no step writes.
const NEVER: [&str; 2] = ["is false in each state", "and no step writes what it reads"];

/// Checks `design`, and says each answer that is wrong. `tally` counts them.
fn check(std: &Std, design: &impl Drawing, tally: &mut BTreeMap<String, usize>) -> Vec<String> {
    let (text, lines) = design.write();
    let file: DesignFile = "a.fair".parse().expect("a design file's path");
    let read = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
    let loaded = Design::load(std, [(file, read)].into_iter().collect());
    let checked = loaded.check_with_limits(Vec::new(), ProverLimits::defaults());
    let (sure, may) = (design.broken(true), design.broken(false));
    let unread = ["parse.", "names.", "types.", "form."];
    for found in checked.findings() {
        let code = found.key().code.to_string();
        let is_read = !unread.iter().any(|family| code.starts_with(family));
        let said = Plainly(found.text()).to_string();
        assert!(is_read || code == "names.no_row", "{code}: {said}\n{text}");
    }
    let mut wrong = Vec::new();
    let keeps_all = |state: &_| !design.holds(state).contains(&false);
    let starts: Vec<_> = { design.starts().into_iter() }.filter(keeps_all).collect();
    let never: Vec<String> = (checked.findings().iter())
        .filter(|found| found.key().code.to_string() == "steps.breaks")
        .map(|found| Plainly(found.text()).to_string())
        .filter(|words| NEVER.iter().any(|never| words.contains(never)))
        .collect();
    let comes = design.comes();
    let is_never = starts.is_empty() || comes.is_some_and(|each| !each.iter().any(keeps_all));
    if is_never {
        *tally.entry("never starts".to_owned()).or_default() += 1;
    }
    if never.is_empty() == is_never {
        wrong.push(format!("never starts: {is_never}, said {never:#?}\n{text}"));
    }
    // Where no run starts, no step breaks a rule in one.
    if starts.is_empty() {
        return wrong;
    }
    let families = ["steps.", "composition.breaks", "composition.undecided"];
    for ((line, sure), may) in lines.iter().zip(&sure).zip(&may) {
        let mut said: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for found in checked.findings() {
            let code = found.key().code.to_string();
            let is_here = found
                .line()
                .is_some_and(|at| usize::try_from(at.get()) == Ok(*line));
            let words = Plainly(found.text()).to_string();
            let is_step = families.iter().any(|family| code.starts_with(family));
            if is_here && is_step && !never.contains(&words) {
                said.entry(code).or_default().push(words);
            }
        }
        let count = |code: &str| said.get(code).map_or(0, Vec::len);
        let breaks = count("steps.breaks") + count("composition.breaks");
        let open = count("steps.undecided") + count("composition.undecided");
        let is_near = sure.len() <= breaks && breaks + open <= may.len();
        let is_open = design.may_stay_open() && sure.len() <= breaks + open;
        let is_right = breaks <= may.len()
            && (is_near || is_open)
            && said.values().map(Vec::len).sum::<usize>() == breaks + open;
        let kind = match (sure.is_empty(), may.is_empty()) {
            (false, _) => "breaks",
            (true, false) => "may break",
            (true, true) => "holds",
        };
        *tally.entry(kind.to_owned()).or_default() += 1;
        *tally.entry(format!("{kind}: undecided steps")).or_default() += open;
        if !is_right {
            wrong.push(format!(
                "line {line}: sure {sure:?}, may {may:?}, said {said:#?}\n{text}"
            ));
        }
    }
    wrong
}

/// Checks each of the `count` designs `any` draws.
fn check_each<D: Drawing>(seed: u64, any: impl Fn(&mut Dice) -> D, count: usize) {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let (mut dice, mut tally) = (Dice(seed), BTreeMap::new());
    let designs = (0..count).map(|_| any(&mut dice));
    let wrong: Vec<String> = designs
        .flat_map(|design| check(&std, &design, &mut tally))
        .collect();
    eprintln!("{tally:#?}");
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n\n"));
}

#[test]
fn what_is_said_of_two_machines_is_right() {
    check_each(0x9e37_79b9, Two::any, 60);
}

#[test]
fn what_is_said_of_a_machine_over_many_is_right() {
    check_each(0x7f4a_7c15, Many::any, 60);
}

#[test]
fn what_is_said_of_a_machine_beside_one_over_many_is_right() {
    check_each(0x1656_67b1, Mixed::any, 12);
}
