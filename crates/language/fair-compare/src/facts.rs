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
        (0..self.each.len()).map(FactId)
    }

    pub(crate) fn lit(&self, fact: FactId) -> Lit {
        self.each[fact.0].lit
    }

    /// The values `fact` was read at.
    pub(crate) fn read_at(&self, fact: FactId) -> &HashSet<Rc<[Val]>> {
        &self.each[fact.0].read_at
    }

    /// Whether a value `fact` may fail of was named.
    pub(crate) fn has_failed(&self, fact: FactId) -> bool {
        self.each[fact.0].fails.is_some()
    }

    /// The literals a candidate that says `fact` `holds` takes it by.
    pub(crate) fn rests(&self, fact: FactId, holds: bool) -> Vec<Lit> {
        let fact = &self.each[fact.0];
        if holds {
            fact.says.clone()
        } else {
            fact.fails.into_iter().collect()
        }
    }
}

impl<'q> Reader<'q> {
    /// The literal that `said` holds of every value.
    pub(crate) fn fact(&mut self, said: Said) -> Lit {
        if let Some(at) = self.facts.at.get(&said) {
            return self.facts.lit(*at);
        }
        let Some((sorts, calls)) = self.fact_of(said) else {
            self.unread = true;
            return self.truths.open();
        };
        let lit = self.truths.open();
        let id = FactId(self.facts.each.len());
        self.truths.stands_for(lit.var(), Stands::Fact(id));
        self.facts.at.insert(said, id);
        self.facts.each.push(Fact {
            said,
            lit,
            sorts,
            calls,
            read_at: HashSet::new(),
            says: Vec::new(),
            fails: None,
            far: self.values.now,
        });
        lit
    }

    /// What `said` is of, none where that is not read.
    fn fact_of(&mut self, said: Said) -> Option<Of> {
        let one = match said {
            Said::SameSet(of, _)
            | Said::Within(of, _)
            | Said::NoMembers(of)
            | Said::InNone(of, _) => self.member_sort(of)?,
            Said::SameMap(map, _) | Said::NotHeld(map, _) => match self.values.kind_of(map) {
                Kind::Map(key, _) => *key,
                _ => return None,
            },
            Said::Every(at) | Said::None(at) | Said::NotGiven(at, _) | Said::NotInside(at, _) => {
                let Loop { nest, names } = self.loops.get(at.0)?.clone();
                let vars = nest.iter().flat_map(|one| one.vars);
                let sorts = (vars.clone())
                    .map(|var| self.values.read_sort(&var.sort, &names.sorts))
                    .collect();
                let calls = match said {
                    Said::Every(_) | Said::None(_) => {
                        let bound: Vec<&str> = vars.map(|var| var.name.as_str()).collect();
                        self.calls_in(*nest.last()?, &bound, &names.sorts)
                    }
                    _ => Vec::new(),
                };
                return Some((sorts, calls.into()));
            }
        };
        Some(([one].into(), [].into()))
    }

    /// How far from the question reading `fact` at `values` is.
    pub(crate) fn far(&self, fact: FactId, values: &[Val]) -> u32 {
        let values = values.iter().map(|value| self.values.far(*value));
        values.fold(self.facts.each[fact.0].far, u32::max)
    }

    /// Reads `fact` at `values`: where it holds, it says so of them.
    pub(crate) fn read_fact(&mut self, fact: FactId, values: Rc<[Val]>) {
        let Fact { said, lit, .. } = self.facts.each[fact.0];
        self.values.now = self.far(fact, &values) + 1;
        let says = self.said_of(said, &values);
        self.truths.state(&[!lit, says]);
        let fact = &mut self.facts.each[fact.0];
        fact.says.push(says);
        fact.read_at.insert(values);
    }

    /// Names values that `fact` fails of where it does not hold.
    pub(crate) fn fail_fact(&mut self, fact: FactId) {
        let Fact { said, lit, .. } = self.facts.each[fact.0];
        let sorts = Rc::clone(&self.facts.each[fact.0].sorts);
        self.values.now = self.far(fact, &[]) + 1;
        let mut values = Vec::with_capacity(sorts.len());
        for sort in &*sorts {
            let value = self.any(*sort);
            self.members.meet(*sort, value);
            values.push(value);
        }
        let says = self.said_of(said, &values);
        self.truths.state(&[lit, !says]);
        self.facts.each[fact.0].fails = Some(!says);
    }

    /// What a fact says of `values`.
    fn said_of(&mut self, said: Said, values: &[Val]) -> Lit {
        let Some(first) = values.first().copied() else {
            return self.loop_said_of(said, values);
        };
        match said {
            Said::SameSet(a, b) => {
                let (a, b) = (self.is_member(first, a), self.is_member(first, b));
                self.truths.iff(a, b)
            }
            Said::Within(a, b) => {
                let (a, b) = (self.is_member(first, a), self.is_member(first, b));
                self.truths.implies(a, b)
            }
            Said::NoMembers(of) => !self.is_member(first, of),
            Said::SameMap(a, b) => {
                let ((a, held), (b, other)) = (self.held_at(a, first), self.held_at(b, first));
                let both = self.truths.iff(a, b);
                let same = self.same(held, other);
                let same = self.truths.implies(a, same);
                self.truths.and(both, same)
            }
            Said::NotHeld(map, value) => {
                let (there, held) = self.held_at(map, first);
                let same = self.same(held, value);
                !self.truths.and(there, same)
            }
            Said::InNone(of, value) => {
                let there = self.is_member(first, of);
                let holds = self.is_member(value, first);
                !self.truths.and(there, holds)
            }
            Said::Every(_) | Said::None(_) | Said::NotGiven(..) | Said::NotInside(..) => {
                self.loop_said_of(said, values)
            }
        }
    }

    fn loop_said_of(&mut self, said: Said, values: &[Val]) -> Lit {
        let (Said::Every(at) | Said::None(at) | Said::NotGiven(at, _) | Said::NotInside(at, _)) =
            said
        else {
            self.unread = true;
            return self.truths.open();
        };
        let yes = self.truths.always(true);
        let Some(Loop { nest, mut names }) = self.loops.get(at.0).cloned() else {
            return yes;
        };
        let is_claim = matches!(said, Said::Every(_) | Said::None(_));
        let mut there = yes;
        let mut values = values.iter().copied();
        for one in &nest {
            let around = names.clone();
            for (var, value) in one.vars.iter().zip(values.by_ref()) {
                let is = self.ranges_over(one.over, value, &around);
                there = self.truths.and(there, is);
                names = names.with(&var.name, value);
            }
            for when in one.when {
                if self.truths.is_never(there) {
                    return yes;
                }
                let when = if is_claim {
                    self.holds_later(when, &names)
                } else {
                    self.holds(when, &names)
                };
                there = self.truths.and(there, when);
            }
        }
        let then = nest.last().and_then(|last| last.then.first());
        let Some(then) = then.filter(|_| !self.truths.is_never(there)) else {
            return yes;
        };
        let fails = match said {
            Said::Every(_) => !self.holds_later(then, &names),
            Said::None(_) => self.holds_later(then, &names),
            Said::NotInside(_, value) => {
                let gives = self.eval(then, &names);
                self.is_member(value, gives)
            }
            Said::NotGiven(_, value)
            | Said::NotHeld(_, value)
            | Said::SameSet(_, value)
            | Said::SameMap(_, value)
            | Said::Within(_, value)
            | Said::InNone(_, value)
            | Said::NoMembers(value) => {
                let gives = self.eval(then, &names);
                self.same(gives, value)
            }
        };
        !self.truths.and(there, fails)
    }

    /// The values that come up in the candidate which `fact` is of.
    pub(crate) fn places(&mut self, fact: FactId) -> Vec<Rc<[Val]>> {
        let one = |each: Vec<Val>| each.into_iter().map(|value| [value].into()).collect();
        match self.facts.each[fact.0].said {
            Said::SameSet(a, b) => {
                let mut each = self.members_of(a);
                each.extend(self.members_of(b));
                one(each)
            }
            Said::Within(of, _) | Said::NoMembers(of) | Said::InNone(of, _) => {
                one(self.members_of(of))
            }
            Said::SameMap(a, b) => {
                let mut each = self.keys_of(a);
                each.extend(self.keys_of(b));
                one(each)
            }
            Said::NotHeld(map, _) => one(self.keys_of(map)),
            Said::Every(at) | Said::None(at) | Said::NotGiven(at, _) | Said::NotInside(at, _) => {
                self.loop_places(fact, at)
            }
        }
    }

    fn loop_places(&mut self, fact: FactId, at: LoopId) -> Vec<Rc<[Val]>> {
        let sorts = Rc::clone(&self.facts.each[fact.0].sorts);
        let calls = Rc::clone(&self.facts.each[fact.0].calls);
        let start = vec![vec![None; sorts.len()]];
        let names_all = |call: &&Named| (0..sorts.len()).all(|nth| call.args.contains(&Some(nth)));
        // A call that names every value says alone where to read the fact.
        let whole: Vec<&Named> = calls.iter().filter(names_all).collect();
        let ways: Vec<Vec<Option<Val>>> = if whole.is_empty() {
            let mut ways = start;
            let mut named = vec![false; sorts.len()];
            for call in &*calls {
                let new = |nth: &usize| !named[*nth];
                if call.args.iter().flatten().any(new) {
                    ways = self.by_calls(&ways, call, &sorts);
                    for nth in call.args.iter().flatten() {
                        named[*nth] = true;
                    }
                }
            }
            self.by_ranges(at, ways, &named, &sorts)
        } else {
            (whole.into_iter())
                .flat_map(|call| self.by_calls(&start, call, &sorts))
                .collect()
        };
        (ways.into_iter())
            .filter_map(|way| way.into_iter().collect::<Option<Rc<[Val]>>>())
            .collect()
    }

    /// Each of `ways` with the values `call` names, as each call made gives
    /// them.
    fn by_calls(
        &self,
        ways: &[Vec<Option<Val>>],
        call: &Named,
        sorts: &[SortId],
    ) -> Vec<Vec<Option<Val>>> {
        let is_of = |giver: &Giver| match (&call.of, giver) {
            (Called::Giver(of), giver) => of == giver,
            (Called::Op(op), Giver::Op(of, _)) => op == of,
            (Called::Op(_), Giver::Function(..)) => false,
        };
        let made: Vec<&[Val]> = (self.calls.iter())
            .filter(|(giver, _)| is_of(giver))
            .flat_map(|(_, made)| made.iter().map(|(args, _)| &**args))
            .collect();
        let mut next = Vec::new();
        for way in ways {
            for args in &made {
                let mut way = way.clone();
                let fits = args.iter().zip(&call.args).all(|(arg, name)| {
                    name.is_none_or(|nth| {
                        self.values.sort_of(*arg) == sorts[nth]
                            && *way[nth].get_or_insert(*arg) == *arg
                    })
                });
                if fits {
                    next.push(way);
                }
            }
            if next.len() > WAYS {
                break;
            }
        }
        next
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
        let Some(Loop { nest, names }) = self.loops.get(at.0).cloned() else {
            return Vec::new();
        };
        let vars: Vec<&'q str> = (nest.iter())
            .flat_map(|one| one.vars)
            .map(|var| var.name.as_str())
            .collect();
        let mut first = 0;
        for one in &nest {
            let last = first + one.vars.len();
            for nth in (first..last).filter(|nth| !named[*nth]) {
                let mut next = Vec::new();
                for way in &ways {
                    let each = match one.over {
                        Over::Members { of } => {
                            let around = bind(&names, &vars[..first], way);
                            let of = self.eval(of, &around);
                            self.members_of(of)
                        }
                        Over::Values { .. } | Over::Range { .. } => {
                            self.members.met(sorts[nth]).to_vec()
                        }
                    };
                    for value in each {
                        let mut way = way.clone();
                        way[nth] = Some(value);
                        next.push(way);
                    }
                    if next.len() > WAYS {
                        break;
                    }
                }
                ways = next;
            }
            first = last;
        }
        ways
    }

    /// Whether the search read what `lit`, which was given, says.
    pub(crate) fn was_read(&self, lit: Lit) -> bool {
        let mut todo = vec![lit.var()];
        while let Some(var) = todo.pop() {
            match self.truths.stands(var) {
                Some(Stands::Both(a, b)) => todo.extend([a.var(), b.var()]),
                Some(Stands::Later(_)) => {}
                Some(Stands::Fact(fact)) => {
                    let fact = &self.facts.each[fact.0];
                    if !fact.says.is_empty() || fact.fails.is_some() {
                        return true;
                    }
                }
                Some(Stands::Same(_)) | None => return true,
            }
        }
        false
    }
}

/// `names`, with each of `vars` that `way` has a value for.
fn bind<'q>(names: &Names<'q>, vars: &[&'q str], way: &[Option<Val>]) -> Names<'q> {
    (vars.iter().zip(way)).fold(names.clone(), |names, (var, value)| match value {
        Some(value) => names.with(var, *value),
        None => names,
    })
}
