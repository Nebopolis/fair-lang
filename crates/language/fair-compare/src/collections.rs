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
        if self.has_met.insert(value) {
            self.met.entry(sort).or_default().push(value);
        }
    }

    pub(crate) fn met(&self, sort: SortId) -> &[Val] {
        self.met.get(&sort).map_or(&[], Vec::as_slice)
    }
}

impl<'q> Reader<'q> {
    fn meet(&mut self, value: Val) {
        self.members.meet(self.values.sort_of(value), value);
    }

    /// The sort of the members of `of`, a list or a set.
    pub(crate) fn member_sort(&self, of: Val) -> Option<SortId> {
        match self.values.kind_of(of) {
            Kind::List(of) | Kind::Set(of) => Some(*of),
            _ => None,
        }
    }

    /// The members of `of`, each with whether it is one, where they are
    /// written out and few enough. One may be there twice.
    pub(crate) fn listed(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        if let Some(each) = self.members.listed.get(&of) {
            return each.as_deref().map(<[_]>::to_vec);
        }
        let each = self.lists(of).filter(|each| each.len() <= WRITTEN);
        let kept = each.as_deref().map(Rc::from);
        self.members.listed.insert(of, kept);
        each
    }

    fn lists(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        self.member_sort(of)?;
        let yes = self.truths.always(true);
        Some(match self.values.form(of).clone() {
            Form::Members(each) => each.iter().map(|member| (yes, *member)).collect(),
            Form::Either(test, then, other) => {
                let (then, other) = (self.listed(then)?, self.listed(other)?);
                let mut each = self.where_too(test, then);
                each.extend(self.where_too(!test, other));
                each
            }
            Form::Op(op, args) => match (&*op, &*args) {
                ("union" | "concat", [a, b]) => {
                    let mut each = self.listed(*a)?;
                    each.extend(self.listed(*b)?);
                    each
                }
                ("set_of" | "dedupe", [of]) => self.listed(*of)?,
                ("inter" | "without", [a, b]) => {
                    let each = self.listed(*a)?;
                    let keep = |(there, member)| {
                        let other = self.is_member(member, *b);
                        let other = if &*op == "inter" { other } else { !other };
                        (self.truths.and(there, other), member)
                    };
                    each.into_iter().map(keep).collect()
                }
                ("keys", [map]) => (self.pairs(*map)?.into_iter())
                    .map(|(there, key, _)| (there, key))
                    .collect(),
                ("values", [map]) => (self.pairs(*map)?.into_iter())
                    .map(|(there, _, held)| (there, held))
                    .collect(),
                ("union_all" | "flatten", [of]) => {
                    let mut each = Vec::new();
                    for (there, inner) in self.listed(*of)? {
                        let inner = self.listed(inner)?;
                        each.extend(self.where_too(there, inner));
                    }
                    each
                }
                _ => return None,
            },
            Form::Image(at) => {
                let Loop1 {
                    name,
                    then,
                    names,
                    when,
                    over,
                } = self.single(at)?;
                let Over::Members { of } = over else {
                    return None;
                };
                let over = self.eval(of, &names);
                let mut each = Vec::new();
                for (there, member) in self.listed(over)? {
                    let names = names.with(name, member);
                    let there = self.all_hold(there, when, &names);
                    if !self.truths.is_never(there) {
                        each.push((there, self.eval(then, &names)));
                    }
                }
                each
            }
            _ => return None,
        })
    }

    /// Each of `each`, where `test` holds too.
    fn where_too(&mut self, test: Lit, each: Vec<(Lit, Val)>) -> Vec<(Lit, Val)> {
        let both = |(there, member)| (self.truths.and(test, there), member);
        each.into_iter().map(both).collect()
    }

    /// The keys of `map` with what it holds at each and whether it has it,
    /// each once, where they are written out.
    fn pairs(&mut self, map: Val) -> Option<Vec<(Lit, Val, Val)>> {
        let mut each = Vec::new();
        match self.values.form(map).clone() {
            Form::Members(written) => {
                let (pairs, _) = written.as_chunks::<2>();
                for (nth, [key, held]) in pairs.iter().enumerate() {
                    // The last of the pairs with one key is the one it holds.
                    let mut last = self.truths.always(true);
                    for [other, _] in &pairs[nth + 1..] {
                        let same = self.same(*key, *other);
                        last = self.truths.and(last, !same);
                    }
                    each.push((last, *key, *held));
                }
            }
            Form::Either(test, then, other) => {
                let (then, other) = (self.pairs(then)?, self.pairs(other)?);
                if then.len() + other.len() > WRITTEN {
                    return None;
                }
                for (test, pairs) in [(test, then), (!test, other)] {
                    for (there, key, held) in pairs {
                        each.push((self.truths.and(test, there), key, held));
                    }
                }
            }
            _ => return None,
        }
        Some(each)
    }

    /// Whether every member of `a` is one of `b`.
    pub(crate) fn is_within(&mut self, a: Val, b: Val) -> Lit {
        let Some(each) = self.listed(a) else {
            return self.fact(Said::Within(a, b));
        };
        let mut all = self.truths.always(true);
        for (there, member) in each {
            if !self.truths.is_never(there) {
                let is = self.is_member(member, b);
                let one = self.truths.implies(there, is);
                all = self.truths.and(all, one);
            }
        }
        all
    }

    /// Whether `member` is one of `of`.
    pub(crate) fn is_member(&mut self, member: Val, of: Val) -> Lit {
        if let Some(is) = self.members.is_in.get(&(member, of)) {
            return *is;
        }
        self.meet(member);
        let is = match self.whole_member(member, of) {
            Some((whole, read)) => {
                let is = if read == member {
                    self.found_in(member, of)
                } else {
                    self.is_member(read, of)
                };
                self.truths.and(whole, is)
            }
            None => self.found_in(member, of),
        };
        self.members.asked.entry(of).or_default().push((member, is));
        self.members.is_in.insert((member, of), is);
        is
    }

    /// Whether `member` is a whole number, with that number, where it is a
    /// ratio and `of` holds whole numbers alone: a fraction is no member.
    fn whole_member(&mut self, member: Val, of: Val) -> Option<(Lit, Val)> {
        let (Kind::Set(of) | Kind::List(of)) = *self.values.kind_of(of) else {
            return None;
        };
        if *self.values.kind(of) != Kind::Int || *self.values.kind_of(member) != Kind::Ratio {
            return None;
        }
        Some(match self.values.form(member).clone() {
            Form::Number(number) => {
                let whole = number.as_int().is_some();
                let read = if whole {
                    self.value(Form::Number(number), of)
                } else {
                    member
                };
                (self.truths.always(whole), read)
            }
            Form::Given(Giver::Op(op, _), args) if &*op == RATIO && args.len() == 1 => {
                (self.truths.always(true), args[0])
            }
            _ => (self.truths.open(), member),
        })
    }

    fn found_in(&mut self, member: Val, of: Val) -> Lit {
        match self.values.form(of).clone() {
            Form::Members(each) => {
                let each: Vec<Lit> = each.iter().map(|one| self.same(member, *one)).collect();
                self.truths.any(each)
            }
            Form::Either(test, then, other) => {
                let then = self.is_member(member, then);
                let other = self.is_member(member, other);
                self.truths.either(test, then, other)
            }
            Form::Op(op, args) => {
                (self.found_by(&op, &args, member)).unwrap_or_else(|| self.maybe_in(member, of))
            }
            Form::Image(at) => self.found_by_loop(at, member, of),
            _ => self.maybe_in(member, of),
        }
    }

    /// A literal that `member` is one of `of`, whose members nothing says.
    fn maybe_in(&mut self, member: Val, of: Val) -> Lit {
        let is = self.truths.open();
        self.members.open.entry(of).or_default().push((member, is));
        is
    }

    fn found_by(&mut self, op: &str, args: &[Val], member: Val) -> Option<Lit> {
        Some(match (op, args) {
            ("union" | "concat", [a, b]) => {
                let (a, b) = (self.is_member(member, *a), self.is_member(member, *b));
                self.truths.or(a, b)
            }
            ("inter" | "without", [a, b]) => {
                let (a, b) = (self.is_member(member, *a), self.is_member(member, *b));
                self.truths.and(a, if op == "inter" { b } else { !b })
            }
            ("set_of" | "dedupe", [of]) => self.is_member(member, *of),
            ("keys", [map]) => self.held_at(*map, member).0,
            ("values", [map]) => !self.fact(Said::NotHeld(*map, member)),
            ("entries", [map]) => {
                let (key, value) = self.part(member, 0, 0).zip(self.part(member, 0, 1))?;
                let (there, held) = self.held_at(*map, key);
                let same = self.same(held, value);
                self.truths.and(there, same)
            }
            ("union_all" | "flatten", [of]) => {
                if let Some(each) = self.listed(*of) {
                    let mut any = self.truths.always(false);
                    for (there, inner) in each {
                        let is = self.is_member(member, inner);
                        let is = self.truths.and(there, is);
                        any = self.truths.or(any, is);
                    }
                    any
                } else if let Form::Image(at) = *self.values.form(*of) {
                    // What a loop gives need not be read as a collection of
                    // its own.
                    !self.fact(Said::NotInside(at, member))
                } else {
                    !self.fact(Said::InNone(*of, member))
                }
            }
            _ => return None,
        })
    }

    fn found_by_loop(&mut self, at: LoopId, member: Val, of: Val) -> Lit {
        if let Some(Loop1 {
            name,
            then,
            names,
            when,
            over,
        }) = self.single(at)
            && matches!(then, fair_core::question::Term::Var { name: given } if given == name)
        {
            // A loop that gives each value as it is only leaves some out.
            let there = self.ranges_over(over, member, &names);
            return self.all_hold(there, when, &names.with(name, member));
        }
        if let Some(each) = self.listed(of) {
            let mut any = self.truths.always(false);
            for (there, one) in each {
                let same = self.same(member, one);
                let is = self.truths.and(there, same);
                any = self.truths.or(any, is);
            }
            return any;
        }
        !self.fact(Said::NotGiven(at, member))
    }

    /// Whether `value` is one of those `over` ranges over.
    pub(crate) fn ranges_over(&mut self, over: &'q Over, value: Val, names: &Names<'q>) -> Lit {
        match over {
            Over::Members { of } => {
                let of = self.eval(of, names);
                self.is_member(value, of)
            }
            Over::Values { value: name, holds } => {
                self.holds_later(holds, &names.with(&name.name, value))
            }
            Over::Range { low, high } => {
                let (low, high) = (self.eval(low, names), self.eval(high, names));
                let (under, over) = (self.is_under(value, low), self.is_under(high, value));
                self.truths.and(!under, !over)
            }
        }
    }

    /// Whether `map` has `key`, and what it holds there, any value where it
    /// does not.
    pub(crate) fn held_at(&mut self, map: Val, key: Val) -> (Lit, Val) {
        if let Some(at) = self.members.at_key.get(&(map, key)) {
            return *at;
        }
        self.meet(key);
        let Kind::Map(_, held) = *self.values.kind_of(map) else {
            self.unread = true;
            return (self.truths.open(), key);
        };
        let at = match self.values.form(map).clone() {
            Form::Members(written) => {
                let (mut there, mut value) = (self.truths.always(false), self.any(held));
                for [one, held] in written.as_chunks::<2>().0 {
                    let same = self.same(key, *one);
                    there = self.truths.or(there, same);
                    value = self.either(same, *held, value);
                }
                (there, value)
            }
            Form::Either(test, then, other) => {
                let (then, a) = self.held_at(then, key);
                let (other, b) = self.held_at(other, key);
                (
                    self.truths.either(test, then, other),
                    self.either(test, a, b),
                )
            }
            _ => {
                let (there, value) = (self.truths.open(), self.any(held));
                self.meet(value);
                let keys = self.members.held.entry(map).or_default();
                keys.push((key, there, value));
                (there, value)
            }
        };
        self.members.keys.entry(map).or_default().push((key, at.0));
        self.members.at_key.insert((map, key), at);
        at
    }

    /// The members the candidate says `of` has, of those asked about and
    /// those it is made of.
    pub(crate) fn members_of(&mut self, of: Val) -> Vec<Val> {
        let mut found = Vec::new();
        self.add_members(of, 0, &mut found);
        found.sort_unstable();
        found.dedup();
        found
    }

    fn add_members(&mut self, of: Val, deep: usize, found: &mut Vec<Val>) {
        let asked = self.members.asked.get(&of).into_iter().flatten();
        found.extend(
            asked
                .filter(|(_, is)| self.truths.holds(*is))
                .map(|(one, _)| *one),
        );
        if deep > NESTED {
            return;
        }
        match self.values.form(of).clone() {
            Form::Members(each) => found.extend(each.iter()),
            Form::Either(test, then, other) => {
                let taken = if self.truths.holds(test) { then } else { other };
                self.add_members(taken, deep + 1, found);
            }
            Form::Op(op, args) => match (&*op, &*args) {
                ("union" | "concat", [a, b]) => {
                    self.add_members(*a, deep + 1, found);
                    self.add_members(*b, deep + 1, found);
                }
                ("inter" | "without" | "set_of" | "dedupe" | "take" | "drop", [of, ..]) => {
                    self.add_members(*of, deep + 1, found);
                }
                ("keys", [map]) => found.extend(self.keys_of(*map)),
                ("values", [map]) => {
                    for key in self.keys_of(*map) {
                        found.push(self.held_at(*map, key).1);
                    }
                }
                ("union_all" | "flatten", [of]) => {
                    let mut inner = Vec::new();
                    self.add_members(*of, deep + 1, &mut inner);
                    for of in inner {
                        self.add_members(of, deep + 1, found);
                    }
                }
                _ => {}
            },
            Form::Image(at) => self.add_given(at, deep, found),
            _ => {}
        }
    }

    /// Adds what the loop `at` gives of the members the candidate says it
    /// ranges over.
    fn add_given(&mut self, at: LoopId, deep: usize, found: &mut Vec<Val>) {
        let Some(Loop1 {
            name,
            then,
            names,
            when,
            over: Over::Members { of },
        }) = self.single(at)
        else {
            return;
        };
        let over = self.eval(of, &names);
        let mut members = Vec::new();
        self.add_members(over, deep + 1, &mut members);
        for member in members {
            let names = names.with(name, member);
            // One not read yet may hold.
            let may = when.iter().all(|one| {
                let one = self.holds_later(one, &names);
                self.settled(one) != Some(false)
            });
            if may {
                found.push(self.eval(then, &names));
            }
        }
    }

    /// The keys the candidate says `map` may have, of those asked about and
    /// those it is written with.
    pub(crate) fn keys_of(&self, map: Val) -> Vec<Val> {
        let asked = self.members.keys.get(&map).into_iter().flatten();
        let may = asked.filter(|(_, there)| self.truths.said(*there) != Some(false));
        let mut keys: Vec<Val> = may.map(|(key, _)| *key).collect();
        match self.values.form(map) {
            Form::Members(written) => keys.extend(written.iter().step_by(2)),
            Form::Either(test, then, other) => {
                let taken = if self.truths.holds(*test) {
                    then
                } else {
                    other
                };
                keys.extend(self.keys_of(*taken));
            }
            _ => {}
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// The loop `at`, where it binds one name and gives one thing.
    fn single(&self, at: LoopId) -> Option<Loop1<'q>> {
        let held = self.loops.get(at.0)?;
        let one = held.nest.first()?;
        let (name, then) = one.single()?;
        Some(Loop1 {
            name,
            then,
            names: held.names.clone(),
            when: one.when,
            over: one.over,
        })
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
