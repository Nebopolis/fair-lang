//! The candidate at hand: which values it takes as one, and what it says of
//! the truths it rests on.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};

use batsat::{Lit, Var};
use fair_lang_base::Rational;

use crate::leaves::Groups;
use crate::numbers::{Base, Sums};
use crate::read::Reader;
use crate::truths::Stands;
use crate::values::{Form, Val};

/// How many parts deep in one another a value is told from others.
const NESTED: usize = 12;

/// How many truths deep in one another one is settled.
const SETTLED: usize = 256;

/// What the candidate at hand makes of what was read.
#[derive(Default)]
pub(crate) struct Candidate {
    pub(crate) groups: Groups,
    pub(crate) sums: Sums,
    /// The literals it rests on.
    pub(crate) rests: HashSet<Var>,
    /// For each collection it takes as one with another, the first of them.
    pub(crate) collections: Groups,
    /// What it makes of each truth asked about.
    pub(crate) settled: HashMap<Var, Option<bool>>,
    /// The tests by which it takes the values that were looked at.
    pub(crate) looked_at: RefCell<BTreeSet<Lit>>,
    /// The tokens written since the reading began.
    pub(crate) work: Cell<usize>,
}

/// One word of how a candidate shows a value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Token {
    Truth(bool),
    Arm(usize),
    Number(Base, Rational),
    /// A value only compared, by the first it is one with.
    Leaf(Val),
    /// A part nothing read.
    Unread,
    /// A part too deep to tell.
    Deep,
}

impl Reader<'_> {
    /// `values` as the candidate has them: two shown alike are one.
    pub(crate) fn shown(&self, values: &[Val]) -> Vec<Token> {
        let mut out = Vec::new();
        for value in values {
            self.show(*value, 0, &mut out);
        }
        let work = &self.candidate.work;
        work.set(work.get() + out.len());
        out
    }

    fn show(&self, value: Val, deep: usize, out: &mut Vec<Token>) {
        if deep > NESTED {
            out.push(Token::Deep);
            return;
        }
        let value = self.taken(value);
        if let Form::Truth(lit) = self.values.form(value) {
            out.push(Token::Truth(self.truths.holds(*lit)));
            return;
        }
        if let Some((arm, parts)) = self.taken_parts(value) {
            out.push(Token::Arm(arm));
            for part in parts {
                match part {
                    Some(part) => self.show(part, deep + 1, out),
                    None => out.push(Token::Unread),
                }
            }
            return;
        }
        let kind = self.values.kind_of(value);
        out.push(if kind.is_number() {
            let place = self.place(value);
            let first = self.candidate.sums.place(place.from);
            match first.above.checked_add(place.above) {
                Ok(above) => Token::Number(first.from, above),
                Err(_) => Token::Leaf(value),
            }
        } else {
            let groups = if kind.is_collection() {
                &self.candidate.collections
            } else {
                &self.candidate.groups
            };
            Token::Leaf(groups.get(&value).copied().unwrap_or(value))
        });
    }

    /// `value`, past each choice the candidate makes.
    fn taken(&self, mut value: Val) -> Val {
        while let Form::Either(test, then, other) = self.values.form(value) {
            let holds = self.truths.holds(*test);
            let mut looked_at = self.candidate.looked_at.borrow_mut();
            looked_at.insert(if holds { *test } else { !*test });
            value = if holds { *then } else { *other };
        }
        value
    }

    /// The arm the candidate has `value` at, with the parts read of it there,
    /// where it is data.
    fn taken_parts(&self, value: Val) -> Option<(usize, Vec<Option<Val>>)> {
        if let Form::Made(arm, parts) = self.values.form(value) {
            return Some((*arm, parts.iter().copied().map(Some).collect()));
        }
        let sort = self.values.sort_of(value);
        if self.values.arms(sort) == 0 {
            return None;
        }
        let arms = self.arms.get(&value).map_or(&[][..], |arms| &**arms);
        let arm = (arms.iter().position(|arm| self.truths.holds(*arm))).unwrap_or(0);
        let parts = (0..self.values.parts(sort, arm).len())
            .map(|nth| self.parts.get(&(value, arm, nth)).copied())
            .collect();
        Some((arm, parts))
    }

    /// Whether the candidate takes `a` and `b` as one, none where they hold
    /// collections it was not asked to compare.
    pub(crate) fn is_one(&self, a: Val, b: Val) -> Option<bool> {
        let (a, b) = (self.taken(a), self.taken(b));
        if a == b {
            return Some(true);
        }
        if self.values.kind_of(a).is_collection() {
            let same = self.equal.get(&(a.min(b), a.max(b)))?;
            return if self.is_meant(*same) {
                self.truths.said(*same)
            } else {
                None
            };
        }
        let (Some((arm, left)), Some((also, right))) = (self.taken_parts(a), self.taken_parts(b))
        else {
            return Some(self.shown(&[a]) == self.shown(&[b]));
        };
        if arm != also {
            return Some(false);
        }
        let mut one = Some(true);
        for pair in left.into_iter().zip(right) {
            // What was read of one alone may differ in the other.
            let (Some(a), Some(b)) = pair else {
                return Some(false);
            };
            match self.is_one(a, b) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => one = None,
            }
        }
        one
    }

    /// Whether what the candidate says of `lit` means anything: it rests on
    /// it, or the literal says all it stands for.
    fn is_meant(&self, lit: Lit) -> bool {
        let var = lit.var();
        self.candidate.rests.contains(&var)
            || !matches!(
                self.truths.stands(var),
                Some(Stands::Fact(_) | Stands::Later(_))
            )
    }

    /// The first of each group of collections the candidate takes as one.
    pub(crate) fn collections(&self) -> Groups {
        let mut up = Groups::new();
        let first = |up: &Groups, mut value: Val| {
            while let Some(before) = up.get(&value) {
                value = *before;
            }
            value
        };
        for ((a, b), same) in &self.equal {
            let is_one = self.values.kind_of(*a).is_collection()
                && self.truths.holds(*same)
                && self.is_meant(*same);
            let (a, b) = (first(&up, *a), first(&up, *b));
            if is_one && a != b {
                // The least is the first, whatever order the pairs come in.
                up.insert(a.max(b), a.min(b));
            }
        }
        up.keys()
            .map(|value| (*value, first(&up, *value)))
            .collect()
    }

    /// What the candidate makes of `lit`, none where it rests on a truth not
    /// read yet.
    pub(crate) fn settled(&mut self, lit: Lit) -> Option<bool> {
        self.settled_in(lit, 0)
    }

    fn settled_in(&mut self, lit: Lit, deep: usize) -> Option<bool> {
        if let Some(known) = self.truths.known(lit) {
            return Some(known);
        }
        // One past what the stack takes is not known.
        if deep > SETTLED {
            return None;
        }
        let var = lit.var();
        let known = self.candidate.settled.get(&var).copied();
        let settled = known.unwrap_or_else(|| {
            let settled = self.settles(var, deep + 1);
            self.candidate.settled.insert(var, settled);
            settled
        });
        settled.map(|holds| holds == lit.sign())
    }

    fn settles(&mut self, var: Var, deep: usize) -> Option<bool> {
        let itself = Lit::new(var, true);
        match self.truths.stands(var).cloned() {
            Some(Stands::Both(a, b)) => {
                match (self.settled_in(a, deep), self.settled_in(b, deep)) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                }
            }
            Some(Stands::Same(other)) => self.settled_in(other, deep),
            Some(Stands::Later(_)) => None,
            Some(Stands::Fact(_)) if !self.candidate.rests.contains(&var) => None,
            Some(Stands::Fact(_)) | None => self.truths.said(itself),
        }
    }
}
