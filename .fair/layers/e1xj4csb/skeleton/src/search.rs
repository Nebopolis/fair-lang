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
        todo!()
    }

    /// Searches for a candidate in at most `limit` steps.
    pub(crate) fn search(&mut self, limit: usize) -> Found {
        todo!()
    }

    /// Reads what would break the candidate no further than `far` from the
    /// question, or rules it out.
    fn round(&mut self, nth: usize, limit: usize, far: u32) -> Round {
        todo!()
    }

    /// Whether what the candidate says of numbers and leaves cannot hold,
    /// which rules it out.
    fn clashes(&mut self) -> bool {
        todo!()
    }

    /// Reads the truths left for later that the candidate rests on: whether
    /// there were any.
    fn read_later(&mut self, limit: usize) -> bool {
        todo!()
    }

    /// What the candidate says of facts it rests on that is to be read no
    /// further than `far` from the question, the oldest facts first, and
    /// whether there is nothing further.
    fn readings(&mut self, far: u32) -> (Vec<(FactId, Reading)>, bool) {
        todo!()
    }

    /// Two calls, keys or members the candidate takes as one, or may, of
    /// which it says two things.
    fn unlike(&mut self) -> Vec<Alike> {
        todo!()
    }

    /// Adds those of `each`, each with whether it only may be one.
    fn unlike_of(&self, each: &[Entry<'_>], found: &mut Vec<(bool, Alike)>) {
        todo!()
    }

    fn has_collection(&self, value: Val) -> bool {
        todo!()
    }

    /// Whether the candidate says two things of `a` and `b`.
    fn says_two(&self, a: &Entry<'_>, b: &Entry<'_>) -> bool {
        todo!()
    }

    /// Says that equal values give equal things, of one pair.
    fn say_alike(&mut self, pair: &Alike) {
        todo!()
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

/// Two entries of one call, map or collection, which are one where the
/// values they are at are.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Alike {
    at: Vec<(Val, Val)>,
    there: Option<(Lit, Lit)>,
    holds: Option<(Val, Val)>,
}
