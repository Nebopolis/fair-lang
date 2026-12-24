//! When two values are one, and the arms and parts data is compared by.

use std::rc::Rc;

use batsat::Lit;

use crate::facts::Said;
use crate::numbers::{Base, Clash, Edge, Gap, Place, Read};
use crate::read::Reader;
use crate::values::{Form, Giver, Kind, SortId, Val};

/// The operation that reads a whole number as a ratio.
pub(crate) const RATIO: &str = "as a ratio";

impl Reader<'_> {
    /// Whether `value` is at `arm` of its family.
    pub(crate) fn is_at(&mut self, value: Val, arm: usize) -> Lit {
        match *self.values.form(value) {
            Form::Made(made, _) => return self.truths.always(made == arm),
            Form::Either(test, then, other) => {
                if let Some(is) = self.at_arm.get(&(value, arm)) {
                    return *is;
                }
                let (then, other) = (self.is_at(then, arm), self.is_at(other, arm));
                let is = self.truths.either(test, then, other);
                self.at_arm.insert((value, arm), is);
                return is;
            }
            _ => {}
        }
        let arms = self.values.arms(self.values.sort_of(value));
        if arm >= arms {
            self.unread = true;
            return self.truths.open();
        }
        if arms == 1 {
            return self.truths.always(true);
        }
        if let Some(each) = self.arms.get(&value) {
            return each[arm];
        }
        let each: Rc<[Lit]> = (0..arms).map(|_| self.truths.open()).collect();
        self.truths.state(&each);
        for (nth, one) in each.iter().enumerate() {
            for other in &each[..nth] {
                self.truths.state(&[!*one, !*other]);
            }
        }
        let is = each[arm];
        self.arms.insert(value, each);
        is
    }

    /// The part `nth` of `value` at `arm`, any value where it is at another:
    /// none where the arm has no such part.
    pub(crate) fn part(&mut self, value: Val, arm: usize, nth: usize) -> Option<Val> {
        if let Some(part) = self.parts.get(&(value, arm, nth)) {
            return Some(*part);
        }
        match self.values.form(value).clone() {
            Form::Made(made, parts) if made == arm => return parts.get(nth).copied(),
            Form::Either(test, then, other) => {
                let then = self.part(then, arm, nth)?;
                let other = self.part(other, arm, nth)?;
                let part = self.either(test, then, other);
                self.parts.insert((value, arm, nth), part);
                return Some(part);
            }
            _ => {}
        }
        let sorts = self.values.part_sorts(self.values.sort_of(value), arm);
        let part = self.any(*sorts.get(nth)?);
        self.parts.insert((value, arm, nth), part);
        Some(part)
    }

    /// Whether `a` and `b` are one value.
    pub(crate) fn same(&mut self, a: Val, b: Val) -> Lit {
        let (a, b) = self.alike(a, b);
        if a == b {
            return self.truths.always(true);
        }
        let key = (a.min(b), a.max(b));
        if let Some(same) = self.equal.get(&key) {
            return *same;
        }
        let same = self.compared(key.0, key.1);
        self.equal.insert(key, same);
        same
    }

    fn compared(&mut self, a: Val, b: Val) -> Lit {
        let sort = self.values.sort_of(a);
        if sort != self.values.sort_of(b) {
            return self.truths.open();
        }
        match (self.values.form(a).clone(), self.values.form(b).clone()) {
            (Form::Truth(a), Form::Truth(b)) => return self.truths.iff(a, b),
            (Form::Either(test, then, other), _) => {
                let (then, other) = (self.same(then, b), self.same(other, b));
                return self.truths.either(test, then, other);
            }
            (_, Form::Either(test, then, other)) => {
                let (then, other) = (self.same(a, then), self.same(a, other));
                return self.truths.either(test, then, other);
            }
            // The two are not one value, so they are not written alike.
            (Form::Written(_), Form::Written(_)) => return self.truths.always(false),
            _ => {}
        }
        match self.values.kind(sort).clone() {
            Kind::Int | Kind::Ratio => {
                let (a, b) = (self.place(a), self.place(b));
                let read = Gap::same(a, b, |base| self.is_whole(base));
                self.gap(read)
            }
            Kind::Truth | Kind::Text | Kind::Opaque(_) => self.leaf(sort, a, b),
            Kind::Data(..) => {
                // Data inside data of its own sort is only compared.
                if self.comparing.contains(&sort) {
                    return self.leaf(sort, a, b);
                }
                self.comparing.push(sort);
                let same = self.same_data(sort, a, b);
                self.comparing.pop();
                same
            }
            Kind::Set(_) => {
                if self.listed(a).is_some() || self.listed(b).is_some() {
                    let (there, back) = (self.is_within(a, b), self.is_within(b, a));
                    self.truths.and(there, back)
                } else {
                    self.fact(Said::SameSet(a, b))
                }
            }
            Kind::Map(..) => self.fact(Said::SameMap(a, b)),
            Kind::List(_) => self.same_list(sort, a, b),
        }
    }

    /// The literal that `a` and `b`, which are only compared, are one.
    fn leaf(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        let same = self.truths.open();
        self.leaves.compare(sort, a, b, same);
        same
    }

    fn same_data(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        let made = |value| match self.values.form(value) {
            Form::Made(arm, _) => Some(*arm),
            _ => None,
        };
        let arms = match made(a).or_else(|| made(b)) {
            Some(arm) => arm..arm + 1,
            None => 0..self.values.arms(sort),
        };
        if self.values.arms(sort) == 0 {
            self.unread = true;
        }
        let mut any = self.truths.always(false);
        for arm in arms {
            let (left, right) = (self.is_at(a, arm), self.is_at(b, arm));
            let mut same = self.truths.and(left, right);
            for nth in 0..self.values.parts(sort, arm).len() {
                if self.truths.is_never(same) {
                    break;
                }
                let parts = self.part(a, arm, nth).zip(self.part(b, arm, nth));
                let one = match parts {
                    Some((a, b)) => self.same(a, b),
                    None => self.truths.open(),
                };
                same = self.truths.and(same, one);
            }
            any = self.truths.or(any, same);
        }
        any
    }

    fn same_list(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        match (self.values.form(a).clone(), self.values.form(b).clone()) {
            (Form::Members(a), Form::Members(b)) => {
                if a.len() != b.len() {
                    return self.truths.always(false);
                }
                let each: Vec<Lit> = (a.iter().zip(&*b))
                    .map(|(a, b)| self.same(*a, *b))
                    .collect();
                self.truths.all(each)
            }
            (Form::Members(none), _) if none.is_empty() => self.fact(Said::NoMembers(b)),
            (_, Form::Members(none)) if none.is_empty() => self.fact(Said::NoMembers(a)),
            _ => self.leaf(sort, a, b),
        }
    }

    /// Whether the number `a` is under `b`, both of one sort.
    pub(crate) fn is_under(&mut self, a: Val, b: Val) -> Lit {
        if let Some(is) = self.under.get(&(a, b)) {
            return *is;
        }
        let split = match (self.values.form(a), self.values.form(b)) {
            (Form::Either(test, then, other), _) => Some((*test, (*then, b), (*other, b))),
            (_, Form::Either(test, then, other)) => Some((*test, (a, *then), (a, *other))),
            _ => None,
        };
        if let Some((test, then, other)) = split {
            let (then, other) = (
                self.is_under(then.0, then.1),
                self.is_under(other.0, other.1),
            );
            let is = self.truths.either(test, then, other);
            self.under.insert((a, b), is);
            return is;
        }
        let (a, b) = (self.place(a), self.place(b));
        let read = Gap::under(a, b, |base| self.is_whole(base));
        self.gap(read)
    }

    /// The number `value`, by how far it is from one nothing computes.
    pub(crate) fn place(&self, value: Val) -> Place {
        self.moved(value).unwrap_or(Place::itself(value))
    }

    fn moved(&self, value: Val) -> Option<Place> {
        let (giver, args) = match self.values.form(value) {
            Form::Number(number) => return Some(Place::number(*number)),
            Form::Given(giver, args) => (giver, args),
            _ => return None,
        };
        let Giver::Op(op, _) = giver else {
            return None;
        };
        match (&**op, &**args) {
            (RATIO, [whole]) => Some(self.place(*whole)),
            ("add", [a, b]) => self.place(*a).plus(self.place(*b)),
            ("sub", [a, b]) => self.place(*a).less(self.place(*b)),
            _ => None,
        }
    }

    pub(crate) fn is_whole(&self, base: Base) -> bool {
        base.is_none_or(|value| *self.values.kind_of(value) == Kind::Int)
    }

    fn gap(&mut self, read: Read) -> Lit {
        match read {
            Read::Known(holds) => self.truths.always(holds),
            Read::Unread => self.truths.open(),
            Read::Gap(gap, holds) => {
                let lit = self.numbers.lit(gap, || self.truths.open());
                if holds { lit } else { !lit }
            }
        }
    }

    /// Says that what the candidate says of numbers cannot hold.
    pub(crate) fn rule_out(&mut self, clash: Clash) {
        let clause = match clash {
            Clash::Circle(mut circle) => {
                let last = circle.pop();
                let mut clause = self.unless(&circle);
                clause.extend(last.map(|edge| !edge.why));
                clause
            }
            Clash::Apart([there, back], just) => {
                let mut clause = self.unless(&there);
                clause.extend(self.unless(&back));
                clause.push(just);
                clause
            }
        };
        self.truths.state(&clause);
    }

    /// The literals one of which holds where the bounds of `line` do not all
    /// hold. Each number on it is bounded by the first, from link to link:
    /// lines that share links are then not each ruled out alone.
    fn unless(&mut self, line: &[Edge]) -> Vec<Lit> {
        let Some((first, rest)) = line.split_first() else {
            return Vec::new();
        };
        let mut so_far = *first;
        for next in rest {
            let gap = so_far.then(*next, |base| self.is_whole(base));
            let Some((gap, (kept, holds))) = gap.and_then(|gap| Some((gap, gap.as_kept()?))) else {
                return line.iter().map(|edge| !edge.why).collect();
            };
            let why = self.gap(Read::Gap(kept, holds));
            self.truths.state(&[!so_far.why, !next.why, why]);
            let Some(bound) = gap.bound(why) else {
                return line.iter().map(|edge| !edge.why).collect();
            };
            so_far = bound;
        }
        vec![!so_far.why]
    }

    /// Says of two whole numbers just so far apart or not, which the
    /// candidate says are not and yet puts so, that one is under the other.
    /// Whether there were any.
    pub(crate) fn tell_apart(&mut self, untold: Vec<(Gap, Lit)>) -> bool {
        let any = !untold.is_empty();
        for (gap, just) in untold {
            // Past the numbers that are read, the two are left as they are.
            let sides = (gap.sides()).and_then(|[a, b]| Some([a.as_kept()?, b.as_kept()?]));
            let Some(sides) = sides else {
                continue;
            };
            let mut clause = vec![just];
            clause.extend(sides.map(|(side, holds)| self.gap(Read::Gap(side, holds))));
            self.truths.state(&clause);
        }
        any
    }
}
