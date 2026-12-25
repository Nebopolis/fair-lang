//! Collections by the members and keys that come up: whether a value is a
//! member, what a map holds at a key, and which members are written out.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::Over;

use crate::equal::RATIO;
use crate::facts::Said;
use crate::read::{Names, Reader, WRITTEN};
use crate::values::{Form, Giver, Kind, LoopId, SortId, Val};

/// How many collections deep in one another a member is looked for.
const NESTED: usize = 12;

/// Members written out, each with whether it is one.
type Listed = [(Lit, Val)];

/// What was asked of the collections of a reading.
#[derive(Default)]
pub(crate) struct Members {
    is_in: HashMap<(Val, Val), Lit>,
    /// Of each collection, the values asked about.
    asked: HashMap<Val, Vec<(Val, Lit)>>,
    /// Of each collection nothing says the members of, the same.
    pub(crate) open: BTreeMap<Val, Vec<(Val, Lit)>>,
    at_key: HashMap<(Val, Val), (Lit, Val)>,
    /// Of each map, the keys asked about.
    keys: HashMap<Val, Vec<(Val, Lit)>>,
    /// Of each map nothing says the keys of, each with what it holds there.
    pub(crate) held: BTreeMap<Val, Vec<(Val, Lit, Val)>>,
    /// The values of each sort a fact about every one is read at.
    met: BTreeMap<SortId, Vec<Val>>,
    has_met: HashSet<Val>,
    /// The members of each collection asked for them, where they are written
    /// out.
    listed: HashMap<Val, Option<Rc<Listed>>>,
}

impl Members {
    pub(crate) fn meet(&mut self, sort: SortId, value: Val) {
        todo!()
    }

    pub(crate) fn met(&self, sort: SortId) -> &[Val] {
        todo!()
    }
}

impl<'q> Reader<'q> {
    fn meet(&mut self, value: Val) {
        todo!()
    }

    /// The sort of the members of `of`, a list or a set.
    pub(crate) fn member_sort(&self, of: Val) -> Option<SortId> {
        todo!()
    }

    /// The members of `of`, each with whether it is one, where they are
    /// written out and few enough. One may be there twice.
    pub(crate) fn listed(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        todo!()
    }

    fn lists(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        todo!()
    }

    /// Each of `each`, where `test` holds too.
    fn where_too(&mut self, test: Lit, each: Vec<(Lit, Val)>) -> Vec<(Lit, Val)> {
        todo!()
    }

    /// The keys of `map` with what it holds at each and whether it has it,
    /// each once, where they are written out.
    fn pairs(&mut self, map: Val) -> Option<Vec<(Lit, Val, Val)>> {
        todo!()
    }

    /// Whether every member of `a` is one of `b`.
    pub(crate) fn is_within(&mut self, a: Val, b: Val) -> Lit {
        todo!()
    }

    /// Whether `member` is one of `of`.
    pub(crate) fn is_member(&mut self, member: Val, of: Val) -> Lit {
        todo!()
    }

    /// Whether `member` is a whole number, with that number, where it is a
    /// ratio and `of` holds whole numbers alone: a fraction is no member.
    fn whole_member(&mut self, member: Val, of: Val) -> Option<(Lit, Val)> {
        todo!()
    }

    fn found_in(&mut self, member: Val, of: Val) -> Lit {
        todo!()
    }

    /// A literal that `member` is one of `of`, whose members nothing says.
    fn maybe_in(&mut self, member: Val, of: Val) -> Lit {
        todo!()
    }

    fn found_by(&mut self, op: &str, args: &[Val], member: Val) -> Option<Lit> {
        todo!()
    }

    fn found_by_loop(&mut self, at: LoopId, member: Val, of: Val) -> Lit {
        todo!()
    }

    /// Whether `value` is one of those `over` ranges over.
    pub(crate) fn ranges_over(&mut self, over: &'q Over, value: Val, names: &Names<'q>) -> Lit {
        todo!()
    }

    /// Whether `map` has `key`, and what it holds there, any value where it
    /// does not.
    pub(crate) fn held_at(&mut self, map: Val, key: Val) -> (Lit, Val) {
        todo!()
    }

    /// The members the candidate says `of` has, of those asked about and
    /// those it is made of.
    pub(crate) fn members_of(&mut self, of: Val) -> Vec<Val> {
        todo!()
    }

    fn add_members(&mut self, of: Val, deep: usize, found: &mut Vec<Val>) {
        todo!()
    }

    /// Adds what the loop `at` gives of the members the candidate says it
    /// ranges over.
    fn add_given(&mut self, at: LoopId, deep: usize, found: &mut Vec<Val>) {
        todo!()
    }

    /// The keys the candidate says `map` may have, of those asked about and
    /// those it is written with.
    pub(crate) fn keys_of(&self, map: Val) -> Vec<Val> {
        todo!()
    }

    /// The loop `at`, where it binds one name and gives one thing.
    fn single(&self, at: LoopId) -> Option<Loop1<'q>> {
        todo!()
    }
}

/// A loop that binds one name.
struct Loop1<'q> {
    name: &'q str,
    then: &'q fair_core::question::Term,
    names: Names<'q>,
    when: &'q [fair_core::question::Term],
    over: &'q Over,
}
