//! What each term of a question means, over the values and truths of a
//! reading. A form with no meaning here gives any value of its sort.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::{Choice, Function, LoopKind, Over, Questions, Sort, Term};
use fair_lang_base::Rational;

use crate::candidate::Candidate;
use crate::facts::{Facts, Said};
use crate::leaves::Leaves;
use crate::numbers::Numbers;
use crate::search::Alike;
use crate::truths::{Stands, Truths};
use crate::values::{Form, Giver, Kind, LoopId, SOME, SortId, SortNames, Val, Values};

/// The most terms deep one is read, which is what the stack takes.
const NESTED: usize = 64;

/// The most members a collection the question writes has where it is read.
pub(crate) const WRITTEN: usize = 512;

/// How many calls of one function deep its body is read.
const DEEP: usize = 3;

/// The most members of a collection written out that are counted.
const COUNTED: usize = 40;

/// What the names a term reads stand for.
#[derive(Clone)]
pub(crate) struct Names<'q> {
    values: Option<Rc<Bound<'q>>>,
    pub(crate) sorts: Rc<SortNames>,
}

struct Bound<'q> {
    name: &'q str,
    value: Val,
    outer: Option<Rc<Bound<'q>>>,
}

impl<'q> Names<'q> {
    pub(crate) fn of(sorts: SortNames, values: impl IntoIterator<Item = (&'q str, Val)>) -> Self {
        todo!()
    }

    pub(crate) fn with(&self, name: &'q str, value: Val) -> Names<'q> {
        todo!()
    }

    fn get(&self, name: &str) -> Option<Val> {
        todo!()
    }
}

/// A term, with what its names stand for.
#[derive(Clone)]
pub(crate) struct Later<'q> {
    pub(crate) term: &'q Term,
    pub(crate) names: Names<'q>,
    /// How far from the question it was met.
    pub(crate) far: u32,
}

/// A loop, with what its names stand for.
#[derive(Clone)]
pub(crate) struct Loop<'q> {
    /// It, then for a claim of every value the loops right inside it.
    pub(crate) nest: Vec<LoopTerm<'q>>,
    pub(crate) names: Names<'q>,
}

/// A loop as the question writes it.
#[derive(Clone, Copy)]
pub(crate) struct LoopTerm<'q> {
    pub(crate) what: LoopKind,
    pub(crate) vars: &'q [fair_core::question::Named],
    pub(crate) over: &'q Over,
    pub(crate) when: &'q [Term],
    pub(crate) then: &'q [Term],
}

impl<'q> LoopTerm<'q> {
    pub(crate) const fn of(term: &'q Term) -> Option<LoopTerm<'q>> {
        todo!()
    }

    /// The one name it binds and what it gives, where both are one.
    pub(crate) const fn single(&self) -> Option<(&'q str, &'q Term)> {
        todo!()
    }
}

/// A term under the values of the names it reads, by which it is read once.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    term: *const Term,
    sorts: Rc<SortNames>,
    values: Vec<Option<Val>>,
}

/// A call, by which a body is read once.
type CallKey = (Rc<str>, Vec<SortId>, Rc<[Val]>);

/// What a call in a fact is of.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Called {
    Giver(Giver),
    /// This operation, of values of any sorts.
    Op(Rc<str>),
}

/// A call in a fact, with the place among the names it binds of each argument
/// that is one.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) of: Called,
    pub(crate) args: Vec<Option<usize>>,
}

/// Each call of something nothing computes, with what it gives.
pub(crate) type Calls = std::collections::BTreeMap<Giver, Vec<(Rc<[Val]>, Val)>>;

/// One reading of a question.
pub(crate) struct Reader<'q> {
    functions: HashMap<&'q str, &'q Function>,
    pub(crate) values: Values<'q>,
    pub(crate) truths: Truths<'q>,
    pub(crate) numbers: Numbers,
    pub(crate) leaves: Leaves,
    pub(crate) facts: Facts,
    pub(crate) loops: Vec<Loop<'q>>,
    pub(crate) calls: Calls,
    /// The truth each call that gives one is.
    said: HashMap<(Giver, Rc<[Val]>), Val>,
    pub(crate) equal: HashMap<(Val, Val), Lit>,
    /// Whether the one number is under the other, and whether a value is at
    /// an arm, of each pair asked about that a choice is in.
    pub(crate) under: HashMap<(Val, Val), Lit>,
    pub(crate) at_arm: HashMap<(Val, usize), Lit>,
    /// Each whole number read as a ratio.
    ratios: HashMap<Val, Val>,
    /// The sorts of the data being compared, each inside the last.
    pub(crate) comparing: Vec<SortId>,
    /// The parts and the arms read of data nothing builds.
    pub(crate) parts: HashMap<(Val, usize, usize), Val>,
    pub(crate) arms: HashMap<Val, Rc<[Lit]>>,
    pub(crate) members: crate::collections::Members,
    pub(crate) candidate: Candidate,
    /// What was said already of equal values.
    pub(crate) told: HashSet<Alike>,
    /// The terms read, and the truths left for later.
    read: HashMap<Key, Val>,
    later: HashMap<Key, Lit>,
    loop_at: HashMap<Key, LoopId>,
    called: HashMap<CallKey, Val>,
    deep: HashMap<Rc<str>, usize>,
    /// The names each term reads from around it, and whether it calls a body
    /// or holds a loop.
    free: HashMap<*const Term, Rc<[&'q str]>>,
    heavy: HashMap<*const Term, bool>,
    /// How many terms deep the one being read is.
    nested: usize,
    /// Whether a term was met that has no sort to give a value of, or that is
    /// too deep to read.
    pub(crate) unread: bool,
    /// The most steps the reading takes.
    most: usize,
}

impl<'q> Reader<'q> {
    /// A reading of a question that calls `functions` besides the design's.
    pub(crate) fn new(design: &'q Questions, functions: &'q [Function], most: usize) -> Reader<'q> {
        todo!()
    }

    // Values.

    pub(crate) fn value(&mut self, form: Form, sort: SortId) -> Val {
        todo!()
    }

    pub(crate) fn truth(&mut self, lit: Lit) -> Val {
        todo!()
    }

    /// Any value of `sort`, which has to have one.
    pub(crate) fn any(&mut self, sort: SortId) -> Val {
        todo!()
    }

    /// Any value, where the question asks what no value of its sorts can.
    fn lost(&mut self) -> Val {
        todo!()
    }

    pub(crate) fn lit(&mut self, value: Val) -> Lit {
        todo!()
    }

    /// `then` where `test` holds, else `other`.
    pub(crate) fn either(&mut self, test: Lit, then: Val, other: Val) -> Val {
        todo!()
    }

    /// What `giver` gives of `args`, a value of `sort`.
    fn given(&mut self, giver: Giver, args: Rc<[Val]>, sort: SortId) -> Val {
        todo!()
    }

    fn op_gives(&mut self, op: &str, args: &[Val], sort: SortId) -> Val {
        todo!()
    }

    // Terms.

    /// The names `term` reads from around it.
    fn free(&mut self, term: &'q Term) -> Rc<[&'q str]> {
        todo!()
    }

    fn key(&mut self, term: &'q Term, names: &Names<'q>) -> Key {
        todo!()
    }

    /// The value of `term`.
    pub(crate) fn eval(&mut self, term: &'q Term, names: &Names<'q>) -> Val {
        todo!()
    }

    /// The truth `term` is.
    pub(crate) fn holds(&mut self, term: &'q Term, names: &Names<'q>) -> Lit {
        todo!()
    }

    /// The truth `term` is, which is read where a candidate rests on it.
    pub(crate) fn holds_later(&mut self, term: &'q Term, names: &Names<'q>) -> Lit {
        todo!()
    }

    /// Whether reading `term` reads a body or a loop.
    fn is_heavy(&mut self, term: &'q Term) -> bool {
        todo!()
    }

    fn has_body(&self, function: &str) -> bool {
        todo!()
    }

    /// The loop `term` is, under `names`, one with the loops right inside it
    /// where it says a thing `of_every` value.
    fn loop_of(
        &mut self,
        term: &'q Term,
        first: LoopTerm<'q>,
        names: &Names<'q>,
        of_every: bool,
    ) -> LoopId {
        todo!()
    }

    fn reads(&mut self, term: &'q Term, names: &Names<'q>) -> Val {
        todo!()
    }

    fn number(&mut self, written: &str) -> Val {
        todo!()
    }

    /// The first of `cases` whose test holds, any value where none does.
    fn choose(&mut self, cases: &'q [Choice], names: &Names<'q>) -> Val {
        todo!()
    }

    /// Whether `term` is a truth, by its form alone.
    fn says_truth(&self, term: &Term) -> bool {
        todo!()
    }

    fn call(&mut self, of: &str, sorts: Vec<SortId>, args: Rc<[Val]>) -> Val {
        todo!()
    }

    // Loops.

    fn loops(&mut self, term: &'q Term, one: LoopTerm<'q>, names: &Names<'q>) -> Val {
        todo!()
    }

    /// Whether what `one` says holds of every value, or of some.
    fn quantified(&mut self, term: &'q Term, one: LoopTerm<'q>, names: &Names<'q>) -> Lit {
        todo!()
    }

    /// `there`, and each of `when` too.
    pub(crate) fn all_hold(&mut self, there: Lit, when: &'q [Term], names: &Names<'q>) -> Lit {
        todo!()
    }

    /// How many of the members of what `one` ranges over it counts, where
    /// they are written out.
    fn count(&mut self, one: LoopTerm<'q>, names: &Names<'q>) -> Option<Val> {
        todo!()
    }

    /// The members of `of` with where each is one, as often as `of` has it,
    /// where they are written out and few.
    fn counted(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        todo!()
    }

    /// Whether a list written out as `of` is has each member as often as it
    /// is written.
    fn repeats(&self, of: Val) -> bool {
        todo!()
    }

    /// Says that `many`, which is how many things there are, is not under
    /// nought: whether that is new of it.
    fn is_tally(&mut self, many: Val) -> bool {
        todo!()
    }

    /// How many of `each` hold.
    fn how_many(&mut self, each: &[Lit]) -> Val {
        todo!()
    }

    /// The sort of what `one` gives of each value.
    fn gives(&mut self, one: LoopTerm<'q>, names: &Names<'q>) -> Option<SortId> {
        todo!()
    }

    /// What the loop `one` comes to, of which only that it is one value of
    /// `sort` is known.
    fn comes_to(
        &mut self,
        term: &'q Term,
        one: LoopTerm<'q>,
        names: &Names<'q>,
        sort: SortId,
    ) -> Val {
        todo!()
    }

    // Operations.

    fn op(&mut self, op: &str, args: &'q [Term], names: &Names<'q>) -> Val {
        todo!()
    }

    /// The truth `op` is of `args`, where it is one that is read.
    fn says(&mut self, op: &str, args: &[Val]) -> Option<Lit> {
        todo!()
    }

    fn is_number(&self, value: Val) -> bool {
        todo!()
    }

    /// The value `op` makes of `args`, where it is one read by its parts or
    /// its members.
    fn makes(&mut self, op: &str, args: &[Val]) -> Option<Val> {
        todo!()
    }

    /// Two values of one sort: a whole number is read as a ratio where the
    /// other is one.
    pub(crate) fn alike(&mut self, a: Val, b: Val) -> (Val, Val) {
        todo!()
    }

    /// `value`, read as a ratio where it is a whole number that stands for
    /// one of `sort`.
    pub(crate) fn as_sort(&mut self, value: Val, sort: SortId) -> Val {
        todo!()
    }

    /// The sort of what `op` gives of `args`, of which nothing else is read.
    fn op_sort(&mut self, op: &str, args: &[Val]) -> Option<SortId> {
        todo!()
    }

    /// The calls in what `one` says whose arguments are names it binds, by
    /// which of `bound` each is: those of functions with no body, and where
    /// `one` is of any value of a sort those of operations nothing is read of.
    pub(crate) fn calls_in(
        &mut self,
        one: LoopTerm<'q>,
        bound: &[&'q str],
        sorts: &SortNames,
    ) -> Vec<Named> {
        todo!()
    }
}

/// Whether `op` gives a value of which nothing is read but what it is of.
fn is_open(op: &str) -> bool {
    todo!()
}
