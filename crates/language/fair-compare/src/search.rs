//! The search for a candidate against a claim. Each round finds one all that
//! was read holds in, then reads what would break it: that leaves and
//! numbers are not one and two at once, a truth it rests on, that equal
//! values give equal things, or a fact at a value that came up.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use batsat::{Lit, Var};

use crate::candidate::Token;
use crate::facts::FactId;
use crate::read::Reader;
use crate::truths::Stands;
use crate::values::{Form, Val};

/// The most a round reads of facts, and of any one of them.
const READS: usize = 16;
const READS_OF_ONE: usize = 24;

/// The most a round says of equal values.
const PAIRS: usize = 256;

/// A round goes over all that was read, so one may add this share of it where
/// that is more, and a long search is a few long rounds.
const SHARE: usize = 4;

/// Facts are read in one of this many rounds that say more of equal values.
const TURN: usize = 4;

/// How many facts are read one after another to come to a value a fact is
/// still read at. A fact may name values it can be read at in turn, so all
/// that is near is read before anything further.
const NEAR: u32 = 2;
const FAR: u32 = 8;

/// The tokens written for one step.
const TOKENS_A_STEP: usize = 64;

/// How many truths a round goes over in the time it takes to write a token.
const TRUTHS_A_TOKEN: usize = 2;

/// What a search comes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Found {
    /// No candidate is left.
    Nothing,
    /// One is left that nothing more can be read against.
    Candidate,
    /// It took more steps than it may.
    Spent,
}

/// What a round comes to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    /// It read more, or ruled the candidate out.
    Broken,
    /// Nothing is left to read but at values too far from the question.
    Near,
    /// Nothing is left to read.
    Whole,
}

/// What a round is to read of a fact.
enum Reading {
    At(Rc<[Val]>),
    Failing,
}

impl Reader<'_> {
    pub(crate) fn steps(&self) -> usize {
        self.truths.steps() + self.values.len() + self.candidate.work.get() / TOKENS_A_STEP
    }

    /// Searches for a candidate in at most `limit` steps.
    pub(crate) fn search(&mut self, limit: usize) -> Found {
        let (mut round, mut far) = (0, NEAR);
        loop {
            round += 1;
            // What holds of every candidate says nothing where a part of the
            // question is not read.
            if self.unread {
                return Found::Candidate;
            }
            let Some(left) = limit.checked_sub(self.steps()) else {
                return Found::Spent;
            };
            match self.truths.find(left) {
                Some(true) => {}
                Some(false) => return Found::Nothing,
                None => return Found::Spent,
            }
            let work = &self.candidate.work;
            work.set(work.get() + self.truths.stated() / TRUTHS_A_TOKEN);
            match self.round(round, limit, far) {
                Round::Broken => {}
                Round::Near if far < FAR => far += 1,
                Round::Near | Round::Whole => return Found::Candidate,
            }
        }
    }

    /// Reads what would break the candidate no further than `far` from the
    /// question, or rules it out.
    fn round(&mut self, nth: usize, limit: usize, far: u32) -> Round {
        // The tests by which it takes values matter where nothing else does.
        let mut tests: Vec<Lit> = Vec::new();
        loop {
            self.candidate.settled.clear();
            self.candidate.looked_at.take();
            self.candidate.rests = self.truths.rests_on(&tests, |fact| {
                let holds = self.truths.holds(self.facts.lit(fact));
                self.facts.rests(fact, holds)
            });
            if self.clashes() {
                return Round::Broken;
            }
            self.candidate.collections = self.collections();
            if self.read_later(limit) {
                return Round::Broken;
            }
            let equal = self.unlike();
            let (readings, is_whole) = if equal.is_empty() || nth.is_multiple_of(TURN) {
                self.readings(far)
            } else {
                (Vec::new(), true)
            };
            if equal.is_empty() && readings.is_empty() {
                let looked_at = self.candidate.looked_at.take();
                let before = tests.len();
                for test in looked_at {
                    if !tests.contains(&test) && self.truths.known(test).is_none() {
                        tests.push(test);
                    }
                }
                if tests.len() == before {
                    return if is_whole { Round::Whole } else { Round::Near };
                }
                continue;
            }
            for pair in equal {
                self.say_alike(&pair);
            }
            for (fact, reading) in readings {
                if self.steps() > limit {
                    break;
                }
                match reading {
                    Reading::At(values) => self.read_fact(fact, values),
                    Reading::Failing => self.fail_fact(fact),
                }
            }
            return Round::Broken;
        }
    }

    /// Whether what the candidate says of numbers and leaves cannot hold,
    /// which rules it out.
    fn clashes(&mut self) -> bool {
        let (truths, rests) = (&self.truths, &self.candidate.rests);
        let said = |lit: Lit| truths.meant(lit, rests);
        let sums = match self.numbers.sums(said) {
            Ok(sums) => sums,
            Err(clashes) => {
                for clash in clashes {
                    self.rule_out(clash);
                }
                return true;
            }
        };
        let untold = self.numbers.untold(&sums, said);
        self.candidate.sums = sums;
        if self.tell_apart(untold) {
            return true;
        }
        let (truths, rests) = (&self.truths, &self.candidate.rests);
        let said = |lit: Lit| truths.meant(lit, rests);
        let values = &self.values;
        let is_written = |value| matches!(values.form(value), Form::Written(_));
        match self.leaves.groups(said, is_written) {
            Ok(groups) => {
                self.candidate.groups = groups;
                false
            }
            Err(clauses) => {
                for clause in clauses {
                    self.truths.state(&clause);
                }
                true
            }
        }
    }

    /// Reads the truths left for later that the candidate rests on: whether
    /// there were any.
    fn read_later(&mut self, limit: usize) -> bool {
        let mut later: Vec<(Var, _)> = (self.candidate.rests.iter())
            .filter_map(|var| match self.truths.stands(*var) {
                Some(Stands::Later(later)) => Some((*var, later.clone())),
                _ => None,
            })
            .collect();
        later.sort_unstable_by_key(|(var, _)| *var);
        let any = !later.is_empty();
        for (var, later) in later {
            let itself = Lit::new(var, true);
            self.values.now = later.far;
            let holds = self.holds(later.term, &later.names);
            self.truths.state(&[!itself, holds]);
            self.truths.state(&[itself, !holds]);
            self.truths.stands_for(var, Stands::Same(holds));
            if self.steps() > limit {
                break;
            }
        }
        any
    }

    /// What the candidate says of facts it rests on that is to be read no
    /// further than `far` from the question, the oldest facts first, and
    /// whether there is nothing further.
    fn readings(&mut self, far: u32) -> (Vec<(FactId, Reading)>, bool) {
        let read = self.facts.ids().map(|fact| self.facts.read_at(fact).len());
        let most = READS.max(read.sum::<usize>() / SHARE);
        let mut readings = Vec::new();
        let is_whole = Cell::new(true);
        let is_near = |at: u32| {
            is_whole.set(is_whole.get() && at < far);
            at < far
        };
        for fact in self.facts.ids() {
            let lit = self.facts.lit(fact);
            if !self.candidate.rests.contains(&lit.var()) {
                continue;
            }
            if !self.truths.holds(lit) {
                if !self.facts.has_failed(fact) && is_near(self.far(fact, &[])) {
                    readings.push((fact, Reading::Failing));
                }
                continue;
            }
            let places = self.places(fact);
            let read_at = self.facts.read_at(fact);
            let mut shown: HashSet<Vec<Token>> =
                read_at.iter().map(|values| self.shown(values)).collect();
            let new = (places.into_iter())
                .filter(|values| !read_at.contains(values))
                .filter(|values| is_near(self.far(fact, values)))
                .filter(|values| shown.insert(self.shown(values)));
            let of_one = most.max(READS_OF_ONE);
            readings.extend(new.take(of_one).map(|at| (fact, Reading::At(at))));
            if readings.len() >= most {
                break;
            }
        }
        readings.truncate(most);
        (readings, is_whole.get())
    }

    /// Two calls, keys or members the candidate takes as one, or may, of
    /// which it says two things.
    fn unlike(&mut self) -> Vec<Alike> {
        let most = PAIRS.max(self.told.len() / SHARE);
        let mut found = Unlike {
            most,
            are: Vec::new(),
            may_be: Vec::new(),
        };
        for calls in self.calls.values() {
            let each: Vec<Entry<'_>> = (calls.iter())
                .map(|(args, value)| Entry {
                    at: args,
                    there: None,
                    holds: Some(*value),
                })
                .collect();
            self.unlike_of(&each, &mut found);
        }
        for keys in self.members.held.values() {
            let each: Vec<Entry<'_>> = (keys.iter())
                .map(|(key, there, held)| Entry {
                    at: std::slice::from_ref(key),
                    there: Some(*there),
                    holds: Some(*held),
                })
                .collect();
            self.unlike_of(&each, &mut found);
        }
        for asked in self.members.open.values() {
            let each: Vec<Entry<'_>> = (asked.iter())
                .map(|(member, is)| Entry {
                    at: std::slice::from_ref(member),
                    there: Some(*is),
                    holds: None,
                })
                .collect();
            self.unlike_of(&each, &mut found);
        }
        // Those the candidate takes as one come before those that only may be.
        let told = &mut self.told;
        (found.are.into_iter().chain(found.may_be))
            .filter(|alike| told.insert(alike.clone()))
            .take(most)
            .collect()
    }

    /// Adds those of `each`, as many as a round may say of them.
    fn unlike_of(&self, each: &[Entry<'_>], found: &mut Unlike) {
        let mut first: HashMap<Vec<Token>, usize> = HashMap::new();
        let differ = |a: &Entry<'_>, b: &Entry<'_>, found: &mut Vec<Alike>| {
            if self.says_two(a, b) {
                let alike = Alike {
                    at: a.at.iter().copied().zip(b.at.iter().copied()).collect(),
                    there: a.there.zip(b.there),
                    holds: a.holds.zip(b.holds),
                };
                if !self.told.contains(&alike) {
                    found.push(alike);
                }
            }
        };
        for (nth, one) in each.iter().enumerate() {
            if found.are.len() >= found.most {
                return;
            }
            let before = *first.entry(self.shown(one.at)).or_insert(nth);
            if before != nth {
                differ(one, &each[before], &mut found.are);
            }
        }
        // Collections no one compared yet may be one.
        let may_differ =
            (each.first()).is_some_and(|one| (one.at.iter()).any(|at| self.has_collection(*at)));
        if !may_differ {
            return;
        }
        for (nth, one) in each.iter().enumerate() {
            for other in &each[..nth] {
                if found.may_be.len() >= found.most {
                    return;
                }
                let mut is_open = false;
                let may = one.at.iter().zip(other.at).all(|(a, b)| {
                    let same = self.is_one(*a, *b);
                    is_open |= same.is_none();
                    same != Some(false)
                });
                if may && is_open {
                    differ(one, other, &mut found.may_be);
                }
            }
        }
    }

    fn has_collection(&self, value: Val) -> bool {
        self.values.has_collection(self.values.sort_of(value))
    }

    /// Whether the candidate says two things of `a` and `b`.
    fn says_two(&self, a: &Entry<'_>, b: &Entry<'_>) -> bool {
        let holds = |one: &Entry<'_>| one.there.is_none_or(|there| self.truths.holds(there));
        if holds(a) != holds(b) {
            return true;
        }
        let two = |(a, b): (Val, Val)| self.shown(&[a]) != self.shown(&[b]);
        holds(a) && a.holds.zip(b.holds).is_some_and(two)
    }

    /// Says that equal values give equal things, of one pair.
    fn say_alike(&mut self, pair: &Alike) {
        let all = pair.at.iter().chain(&pair.holds).flat_map(|(a, b)| [a, b]);
        self.values.now = all.map(|value| self.values.far(*value)).max().unwrap_or(0);
        let mut clause = Vec::with_capacity(pair.at.len() + 2);
        for (a, b) in &pair.at {
            clause.push(!self.same(*a, *b));
        }
        if let Some((a, b)) = pair.there {
            for (one, other) in [(!a, b), (a, !b)] {
                let mut clause = clause.clone();
                clause.extend([one, other]);
                self.truths.ask(clause);
            }
            clause.push(!a);
        }
        if let Some((a, b)) = pair.holds {
            clause.push(self.same(a, b));
            self.truths.ask(clause);
        }
    }
}

/// What a call, a map or a collection says at some values.
struct Entry<'a> {
    at: &'a [Val],
    /// Whether the map or the collection has it, none for a call.
    there: Option<Lit>,
    /// What the call or the map gives, none for a collection.
    holds: Option<Val>,
}

/// What a round is to say of equal values, of each kind no more than it may.
struct Unlike {
    most: usize,
    /// Those the candidate takes as one.
    are: Vec<Alike>,
    /// Those it may.
    may_be: Vec<Alike>,
}

/// Two entries of one call, map or collection, which are one where the
/// values they are at are.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Alike {
    at: Vec<(Val, Val)>,
    there: Option<(Lit, Lit)>,
    holds: Option<(Val, Val)>,
}
