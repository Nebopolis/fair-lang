//! What is said of every value of a sort, read at the values that come up,
//! or, where a candidate takes it as false, at one value it fails of.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::Over;

use crate::read::{Called, Loop, Named, Names, Reader};
use crate::truths::Stands;
use crate::values::{Giver, Kind, LoopId, SortId, Val};

/// The most ways the values of a fact are put together at once.
const WAYS: usize = 4096;

/// What is said of every value, by its place among those of a reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct FactId(usize);

/// What a fact says of each value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Said {
    /// What the loop says of it holds.
    Every(LoopId),
    /// What the loop says of it does not hold.
    None(LoopId),
    /// It is in both sets or in neither.
    SameSet(Val, Val),
    /// It is a key of both maps, which hold the same there, or of neither.
    SameMap(Val, Val),
    /// It is in the second collection where it is in the first.
    Within(Val, Val),
    /// It is not in the collection.
    NoMembers(Val),
    /// The map does not hold the value at it.
    NotHeld(Val, Val),
    /// It is not in the collection, or does not hold the value.
    InNone(Val, Val),
    /// The loop does not give the value of it.
    NotGiven(LoopId, Val),
    /// What the loop gives of it does not hold the value.
    NotInside(LoopId, Val),
}

struct Fact {
    said: Said,
    lit: Lit,
    /// The sorts of the values it is of.
    sorts: Rc<[SortId]>,
    /// The calls that say which values to read it at.
    calls: Rc<[Named]>,
    read_at: HashSet<Rc<[Val]>>,
    /// What it says of each.
    says: Vec<Lit>,
    /// That it fails of a value named for that.
    fails: Option<Lit>,
    /// How far from the question it was met.
    far: u32,
}

/// The sorts of the values a fact is of, and the calls that name them.
type Of = (Rc<[SortId]>, Rc<[Named]>);

/// The facts of one reading.
#[derive(Default)]
pub(crate) struct Facts {
    each: Vec<Fact>,
    at: HashMap<Said, FactId>,
}

impl Facts {
    pub(crate) fn ids(&self) -> impl Iterator<Item = FactId> + use<> {
        todo!()
    }

    pub(crate) fn lit(&self, fact: FactId) -> Lit {
        todo!()
    }

    /// The values `fact` was read at.
    pub(crate) fn read_at(&self, fact: FactId) -> &HashSet<Rc<[Val]>> {
        todo!()
    }

    /// Whether a value `fact` may fail of was named.
    pub(crate) fn has_failed(&self, fact: FactId) -> bool {
        todo!()
    }

    /// The literals a candidate that says `fact` `holds` takes it by.
    pub(crate) fn rests(&self, fact: FactId, holds: bool) -> Vec<Lit> {
        todo!()
    }
}

impl<'q> Reader<'q> {
    /// The literal that `said` holds of every value.
    pub(crate) fn fact(&mut self, said: Said) -> Lit {
        todo!()
    }

    /// What `said` is of, none where that is not read.
    fn fact_of(&mut self, said: Said) -> Option<Of> {
        todo!()
    }

    /// How far from the question reading `fact` at `values` is.
    pub(crate) fn far(&self, fact: FactId, values: &[Val]) -> u32 {
        todo!()
    }

    /// Reads `fact` at `values`: where it holds, it says so of them.
    pub(crate) fn read_fact(&mut self, fact: FactId, values: Rc<[Val]>) {
        todo!()
    }

    /// Names values that `fact` fails of where it does not hold.
    pub(crate) fn fail_fact(&mut self, fact: FactId) {
        todo!()
    }

    /// What a fact says of `values`.
    fn said_of(&mut self, said: Said, values: &[Val]) -> Lit {
        todo!()
    }

    fn loop_said_of(&mut self, said: Said, values: &[Val]) -> Lit {
        todo!()
    }

    /// The values that come up in the candidate which `fact` is of.
    pub(crate) fn places(&mut self, fact: FactId) -> Vec<Rc<[Val]>> {
        todo!()
    }

    fn loop_places(&mut self, fact: FactId, at: LoopId) -> Vec<Rc<[Val]>> {
        todo!()
    }

    /// Each of `ways` with the values `call` names, as each call made gives
    /// them.
    fn by_calls(
        &self,
        ways: &[Vec<Option<Val>>],
        call: &Named,
        sorts: &[SortId],
    ) -> Vec<Vec<Option<Val>>> {
        todo!()
    }

    /// Each of `ways` with the values not `named` yet, each one its loop
    /// ranges over.
    fn by_ranges(
        &mut self,
        at: LoopId,
        mut ways: Vec<Vec<Option<Val>>>,
        named: &[bool],
        sorts: &[SortId],
    ) -> Vec<Vec<Option<Val>>> {
        todo!()
    }

    /// Whether the search read what `lit`, which was given, says.
    pub(crate) fn was_read(&self, lit: Lit) -> bool {
        todo!()
    }
}

/// `names`, with each of `vars` that `way` has a value for.
fn bind<'q>(names: &Names<'q>, vars: &[&'q str], way: &[Option<Val>]) -> Names<'q> {
    todo!()
}
